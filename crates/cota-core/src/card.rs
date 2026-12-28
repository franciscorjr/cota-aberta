//! What the image of a deputy's use of the quota says, and the texts that go with it.

use crate::period::Date;
use crate::ranking::MIN_EXERCISE_DAYS;
use crate::timeline::{Month, Period};

/// The same sentences are in `resources/js/lib/texts.ts`, and a test keeps them equal.
pub const OVER_QUOTA: &str = "Passar de 100% não indica irregularidade. Alguns cargos dão direito a um valor adicional, que não está nesta conta. O gasto também pode passar do limite, e o excedente é descontado da remuneração do deputado.";
pub const OVER_QUOTA_SHORT: &str = "Passar de 100% não indica irregularidade.";
pub const MORE_IS_NOT_WRONG: &str = "Usar mais não indica irregularidade.";
pub const LESS_IS_NOT_BETTER: &str = "Usar menos não significa trabalhar melhor.";
pub const SUBJECT: &str = "Uso da cota parlamentar";
pub const SETTLED: &str = "Dados consolidados.";
pub const ONLY_SETTLED: &str = "Só meses consolidados.";

pub const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// To send and to save.
    Card,
    /// What the social networks show next to a link.
    Preview,
}

impl Format {
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Card, Self::Preview]
            .into_iter()
            .find(|format| format.code() == code)
    }

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Card => "cartao",
            Self::Preview => "previa",
        }
    }

    /// The width and the height, in pixels.
    #[must_use]
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Card => (1080, 1350),
            Self::Preview => (1200, 630),
        }
    }
}

/// The use of the quota in the settled months of a period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub party: String,
    pub state: String,
    /// Such as `da Bahia`.
    pub of_state: String,
    pub period: Period,
    /// The first and the last settled month of the period.
    pub settled: (Month, Month),
    /// Whether every month of the period is settled.
    pub is_closed: bool,
    /// In tenths of a percentage point.
    pub share: i64,
    pub used_cents: i64,
    pub base_quota_cents: i64,
    pub exercise_days: i64,
    pub verified_on: Date,
    pub site_name: String,
    /// The address of the site, without `https://`.
    pub host: String,
}

impl Card {
    /// Such as `PEX, Goiás`.
    #[must_use]
    pub fn mandate(&self) -> String {
        format!("{}, {}", self.party, self.state)
    }

    /// Such as `Em 2025, usou`.
    #[must_use]
    pub fn opening(&self) -> String {
        let when = self.when();
        let (first, rest) = when.split_at(1);

        format!("{}{rest}, usou", first.to_uppercase())
    }

    /// Such as `em 2025` or `de janeiro a agosto de 2026`.
    #[must_use]
    pub fn when(&self) -> String {
        let (first, last) = self.settled;

        if self.is_closed && self.period.is_year() {
            format!("em {}", first.0)
        } else if first == last {
            format!("em {}", months_text(first, last))
        } else {
            format!("de {}", months_text(first, last))
        }
    }

    #[must_use]
    pub fn percentage(&self) -> String {
        percent(self.share)
    }

    #[must_use]
    pub fn of_quota(&self) -> String {
        format!("da cota-base {}", self.of_state)
    }

    /// Whether the share, as shown, is above 100.0%.
    #[must_use]
    pub fn is_above_quota(&self) -> bool {
        self.share > 1000
    }

    #[must_use]
    pub fn status(&self) -> String {
        let status = if self.is_closed { SETTLED } else { ONLY_SETTLED };

        join([Some(status.to_owned()), self.few_days()])
    }

    /// Whoever was in office for too few days to be in the ranking has them in every text.
    #[must_use]
    pub fn few_days(&self) -> Option<String> {
        match self.exercise_days {
            1 => Some("Ficou 1 dia no cargo.".into()),
            days if days < MIN_EXERCISE_DAYS => Some(format!("Ficou {days} dias no cargo.")),
            _ => None,
        }
    }

    #[must_use]
    pub fn warning(&self, format: Format) -> String {
        match (self.is_above_quota(), format) {
            (true, Format::Card) => OVER_QUOTA.into(),
            (true, Format::Preview) => format!("{OVER_QUOTA_SHORT} Entenda no site."),
            (false, _) => format!("{MORE_IS_NOT_WRONG} {LESS_IS_NOT_BETTER}"),
        }
    }

    #[must_use]
    pub fn source(&self, format: Format) -> String {
        let day = date(self.verified_on);

        match format {
            Format::Card => format!("Dados oficiais da Câmara, verificados em {day}."),
            Format::Preview => format!("Fonte: Câmara, verificada em {day}."),
        }
    }

    #[must_use]
    pub fn site(&self) -> String {
        format!("{} · confira em {}", self.site_name, self.host)
    }

    /// Everything the image says, for whoever can't see it.
    #[must_use]
    pub fn alternative_text(&self, format: Format) -> String {
        format!(
            "{SUBJECT}. {}. {}. {} {} {}: {} de {}. {} {} {} {}",
            self.name,
            self.mandate(),
            self.opening(),
            self.percentage(),
            self.of_quota(),
            money(self.used_cents),
            money(self.base_quota_cents),
            self.warning(format),
            self.status(),
            self.source(format),
            self.site(),
        )
    }

    /// What the social networks show under the title of the deputy's page.
    #[must_use]
    pub fn description(&self) -> String {
        join([
            Some(format!(
                "Usou {} {} {}: {} de {}.",
                self.percentage(),
                self.of_quota(),
                self.when(),
                money(self.used_cents),
                money(self.base_quota_cents)
            )),
            self.few_days(),
            Some(self.source(Format::Card)),
            Some(self.short_warning().into()),
        ])
    }

    /// What goes with the link that a visitor sends.
    #[must_use]
    pub fn message(&self) -> String {
        join([
            Some(format!(
                "{SUBJECT} de {} {}: {} {}.",
                self.name,
                self.when(),
                self.percentage(),
                self.of_quota()
            )),
            self.few_days(),
            Some(format!("Dados da Câmara, verificados em {}.", date(self.verified_on))),
            self.is_above_quota().then(|| OVER_QUOTA_SHORT.into()),
        ])
    }

    fn short_warning(&self) -> &'static str {
        if self.is_above_quota() {
            OVER_QUOTA_SHORT
        } else {
            MORE_IS_NOT_WRONG
        }
    }
}

/// Such as `março a julho de 2025`, or `março de 2025` for a single month.
#[must_use]
pub fn months_text(first: Month, last: Month) -> String {
    let name = |month: u8| MONTHS[usize::from(month) - 1];
    let end = format!("{} de {}", name(last.1), last.0);

    if first == last {
        end
    } else if first.0 == last.0 {
        format!("{} a {end}", name(first.1))
    } else {
        format!("{} de {} a {end}", name(first.1), first.0)
    }
}

fn join<const N: usize>(sentences: [Option<String>; N]) -> String {
    sentences.into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// Formats tenths of a percentage point as the pages do, such as `108,3%`.
#[must_use]
pub fn percent(tenths: i64) -> String {
    let absolute = tenths.unsigned_abs();

    format!("{}{},{}%", sign(tenths), grouped(absolute / 10), absolute % 10)
}

/// Formats integer cents as the pages do, such as `R$ 1.234,56`.
#[must_use]
pub fn money(cents: i64) -> String {
    let absolute = cents.unsigned_abs();

    format!(
        "{}R$\u{a0}{},{:02}",
        sign(cents),
        grouped(absolute / 100),
        absolute % 100
    )
}

/// Formats a date as the pages do, such as `23/12/2026`.
#[must_use]
pub fn date(day: Date) -> String {
    let number = if day.day == 1 {
        "1º".into()
    } else {
        day.day.to_string()
    };

    format!("{number}/{}/{}", day.month, day.year)
}

fn sign(value: i64) -> &'static str {
    if value < 0 { "−" } else { "" }
}

fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }

    text
}

#[cfg(test)]
mod tests {
    use super::{Card, Format, OVER_QUOTA, date, money, percent};
    use crate::period::Date;
    use crate::timeline::{Month, Period};

    fn card() -> Card {
        Card {
            name: "Marina Exemplo".into(),
            party: "PEX".into(),
            state: "Goiás".into(),
            of_state: "de Goiás".into(),
            period: Period::Year(2025),
            settled: ((2025, 1), (2025, 12)),
            is_closed: true,
            share: 754,
            used_cents: 37_360_000,
            base_quota_cents: 49_561_032,
            exercise_days: 365,
            verified_on: Date::new(2026, 12, 23),
            site_name: "Linceu Parlamentar".into(),
            host: "exemplo.com.br".into(),
        }
    }

    #[test]
    fn every_kind_of_period_is_named_by_its_settled_months() {
        let of = |period, settled: (Month, Month), is_closed| Card {
            period,
            settled,
            is_closed,
            ..card()
        };

        for (card, opening) in [
            (card(), "Em 2025, usou"),
            (of(Period::Year(2023), ((2023, 2), (2023, 12)), true), "Em 2023, usou"),
            (
                of(Period::Year(2026), ((2026, 1), (2026, 8)), false),
                "De janeiro a agosto de 2026, usou",
            ),
            (
                of(Period::Year(2028), ((2028, 1), (2028, 1)), false),
                "Em janeiro de 2028, usou",
            ),
            (
                of(Period::Legislature(57), ((2023, 2), (2026, 8)), false),
                "De fevereiro de 2023 a agosto de 2026, usou",
            ),
            (
                of(Period::Legislature(57), ((2023, 2), (2027, 1)), true),
                "De fevereiro de 2023 a janeiro de 2027, usou",
            ),
            (
                of(Period::Legislature(58), ((2027, 2), (2027, 6)), false),
                "De fevereiro a junho de 2027, usou",
            ),
        ] {
            assert_eq!(card.opening(), opening);
        }
    }

    #[test]
    fn the_status_has_the_days_of_who_was_in_office_for_less_than_90() {
        let of = |is_closed, exercise_days| Card {
            is_closed,
            exercise_days,
            ..card()
        };

        assert_eq!(of(true, 90).status(), "Dados consolidados.");
        assert_eq!(of(true, 89).status(), "Dados consolidados. Ficou 89 dias no cargo.");
        assert_eq!(of(false, 1).status(), "Só meses consolidados. Ficou 1 dia no cargo.");
        assert!(of(true, 13).description().contains(" Ficou 13 dias no cargo. "));
        assert!(of(true, 13).message().contains(" Ficou 13 dias no cargo. "));
    }

    #[test]
    fn only_a_share_shown_above_100_is_explained() {
        let of = |share| Card { share, ..card() };

        for (share, card, preview) in [
            (
                1000,
                "Usar mais não indica irregularidade. Usar menos não significa trabalhar melhor.",
                "Usar mais não indica irregularidade. Usar menos não significa trabalhar melhor.",
            ),
            (
                1001,
                OVER_QUOTA,
                "Passar de 100% não indica irregularidade. Entenda no site.",
            ),
        ] {
            assert_eq!(of(share).warning(Format::Card), card);
            assert_eq!(of(share).warning(Format::Preview), preview);
        }
        assert!(
            of(1000)
                .description()
                .ends_with(" Usar mais não indica irregularidade.")
        );
        assert!(
            of(1001)
                .description()
                .ends_with(" Passar de 100% não indica irregularidade.")
        );
        assert!(!of(1000).message().contains("irregularidade"));
        assert!(
            of(1001)
                .message()
                .ends_with(" Passar de 100% não indica irregularidade.")
        );
    }

    #[test]
    fn the_texts_that_go_with_the_image_have_its_numbers() {
        assert_eq!(
            card().description().replace('\u{a0}', " "),
            "Usou 75,4% da cota-base de Goiás em 2025: R$ 373.600,00 de R$ 495.610,32. Dados oficiais da Câmara, verificados em 23/12/2026. Usar mais não indica irregularidade."
        );
        assert_eq!(
            card().message(),
            "Uso da cota parlamentar de Marina Exemplo em 2025: 75,4% da cota-base de Goiás. Dados da Câmara, verificados em 23/12/2026."
        );
        assert_eq!(
            card().alternative_text(Format::Preview).replace('\u{a0}', " "),
            "Uso da cota parlamentar. Marina Exemplo. PEX, Goiás. Em 2025, usou 75,4% da cota-base de Goiás: R$ 373.600,00 de R$ 495.610,32. Usar mais não indica irregularidade. Usar menos não significa trabalhar melhor. Dados consolidados. Fonte: Câmara, verificada em 23/12/2026. Linceu Parlamentar · confira em exemplo.com.br"
        );
    }

    #[test]
    fn numbers_are_written_as_in_the_pages() {
        for (tenths, text) in [
            (754, "75,4%"),
            (0, "0,0%"),
            (5, "0,5%"),
            (12_345, "1.234,5%"),
            (-1138, "−113,8%"),
        ] {
            assert_eq!(percent(tenths), text);
        }
        for (cents, text) in [
            (0, "R$\u{a0}0,00"),
            (123_456_705, "R$\u{a0}1.234.567,05"),
            (-100_000, "−R$\u{a0}1.000,00"),
        ] {
            assert_eq!(money(cents), text);
        }
        assert_eq!(date(Date::new(2027, 2, 1)), "1º/2/2027");
        assert_eq!(date(Date::new(2027, 2, 21)), "21/2/2027");
    }
}

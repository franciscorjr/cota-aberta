use cota_core::category::Category;
use cota_core::ranking::{Direction, Measure};
use cota_core::timeline::{Month, Period, Span, Timeline};

use super::people::{plain, used_in};
use super::profile::category_label;
use super::states;
use crate::support::encode;

/// The ranking's URL parameters, as the visitor sent them.
#[laravel::query]
#[derive(Clone, Debug, Default)]
pub struct RankingQuery {
    pub periodo: Option<String>,
    pub de: Option<String>,
    pub ate: Option<String>,
    pub ordem: Option<String>,
    pub sentido: Option<String>,
    pub uf: Option<String>,
    pub partido: Option<String>,
    pub despesa: Option<String>,
    pub nome: Option<String>,
    pub pagina: Option<String>,
}

/// The six kinds of expense the ranking can be made of. Flights include the ones of official
/// missions, which very few deputies have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpenseFilter {
    pub code: &'static str,
    pub label: &'static str,
    pub categories: &'static [Category],
}

impl ExpenseFilter {
    pub fn used_cents(&self, category_cents: &[i64; Category::ALL.len()]) -> i64 {
        used_in(self.categories, category_cents)
    }

    /// The same kind in the expenses of a deputy, where the flights of official missions are apart
    /// unless both are asked for.
    pub fn in_expenses(self) -> Self {
        DEPUTY_EXPENSES
            .into_iter()
            .find(|filter| filter.categories == self.categories)
            .unwrap_or(self)
    }
}

pub const EXPENSE_FILTERS: [ExpenseFilter; 6] = [
    ExpenseFilter {
        code: "passagens",
        label: "Passagens aéreas",
        categories: &[Category::AirTravel, Category::OfficialMissionTravel],
    },
    ExpenseFilter {
        code: "divulgacao",
        label: "Divulgação do mandato",
        categories: &[Category::Publicity],
    },
    ExpenseFilter {
        code: "escritorio",
        label: "Escritório de apoio",
        categories: &[Category::SupportOffice],
    },
    ExpenseFilter {
        code: "veiculos",
        label: "Aluguel de veículos",
        categories: &[Category::VehicleRental],
    },
    ExpenseFilter {
        code: "combustiveis",
        label: "Combustíveis",
        categories: &[Category::Fuel],
    },
    ExpenseFilter {
        code: "outras",
        label: "Outras despesas",
        categories: &[Category::Other],
    },
];

pub const MEASURES: [(&str, &str, Measure); 3] = [
    ("percentual", "Percentual da cota-base", Measure::QuotaShare),
    ("total", "Total usado", Measure::TotalUsed),
    ("media", "Média por mês no cargo", Measure::MonthlyAverage),
];

pub const DIRECTIONS: [(&str, &str, Direction); 2] = [
    ("maior", "Maior uso", Direction::HighestUse),
    ("menor", "Menor uso", Direction::LowestUse),
];

/// More bytes than any party has. The party is part of the key of a cached page, which has a limit.
const MAX_PARTY: usize = 30;

/// Valid filters. Only the party and the page still depend on the data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankingFilters {
    pub span: Span,
    pub measure: Measure,
    pub direction: Direction,
    pub state: Option<&'static str>,
    pub party: Option<String>,
    pub expense: Option<ExpenseFilter>,
    /// As the visitor typed it, without repeated spaces.
    pub name: Option<String>,
    pub page: usize,
}

impl RankingFilters {
    pub fn new(span: impl Into<Span>) -> Self {
        let span = span.into();

        Self {
            span,
            measure: default_measure(span),
            direction: Direction::HighestUse,
            state: None,
            party: None,
            expense: None,
            name: None,
            page: 1,
        }
    }

    /// Drops every invalid value, which leaves the default in its place.
    pub fn read(query: RankingQuery, timeline: &Timeline) -> Self {
        let of = |value: Option<String>| value.unwrap_or_default();
        let (ordem, direction, state, expense) = (of(query.ordem), of(query.sentido), of(query.uf), of(query.despesa));
        let range = read_range(query.de.as_deref(), query.ate.as_deref(), timeline);
        // The months of a closed year become the year, but were still asked for as months...
        let default_measure = if range.is_some() {
            Measure::TotalUsed
        } else {
            Measure::QuotaShare
        };

        Self {
            span: range.unwrap_or_else(|| {
                read_period(query.periodo.as_deref(), timeline)
                    .unwrap_or(timeline.default_period())
                    .into()
            }),
            measure: MEASURES
                .iter()
                .find(|(code, _, measure)| *code == ordem && (range.is_none() || *measure != Measure::QuotaShare))
                .map_or(default_measure, |(.., measure)| *measure),
            direction: DIRECTIONS
                .iter()
                .find(|(code, ..)| *code == direction)
                .map_or(Direction::HighestUse, |(.., direction)| *direction),
            state: states::STATES
                .iter()
                .map(|(code, ..)| *code)
                .find(|code| *code == state),
            party: query.partido.filter(|party| party.len() <= MAX_PARTY),
            expense: EXPENSE_FILTERS.into_iter().find(|filter| filter.code == expense),
            name: query.nome.as_deref().and_then(read_name),
            page: read_page(query.pagina.as_deref()),
        }
    }

    /// The only URL of these filters. Values equal to the default are left out.
    pub fn url(&self, timeline: &Timeline) -> String {
        url_with("/ranking", self.parameters(timeline))
    }

    /// The address with the period even when it is the default. The default changes, and the address
    /// must go on showing the same.
    pub fn lasting_url(&self, timeline: &Timeline) -> String {
        let mut parameters = self.parameters(timeline);
        parameters[0] = span_parameters(self.span)[0].clone();

        url_with("/ranking", parameters)
    }

    /// Changes the months. The measure stays, unless it was only the default one or has no meaning in
    /// a range.
    pub fn set_span(&mut self, span: impl Into<Span>) {
        let span = span.into();
        if self.measure == default_measure(self.span) || (span.is_range() && self.measure == Measure::QuotaShare) {
            self.measure = default_measure(span);
        }
        self.span = span;
    }

    /// The measures to choose from. A range has no share.
    pub fn measures(&self) -> &'static [(&'static str, &'static str, Measure)] {
        if self.span.is_range() {
            &MEASURES[1..]
        } else {
            &MEASURES
        }
    }

    /// What a form that searches for a name sends with it to keep the other filters.
    pub fn fields_without_name(&self, timeline: &Timeline) -> Vec<(&'static str, String)> {
        self.fields_without(&["nome"], timeline)
    }

    /// The same, in the form that chooses the months.
    pub fn fields_without_months(&self, timeline: &Timeline) -> Vec<(&'static str, String)> {
        self.fields_without(&["periodo", "de", "ate"], timeline)
    }

    fn fields_without(&self, names: &[&str], timeline: &Timeline) -> Vec<(&'static str, String)> {
        let first_page = Self {
            page: 1,
            ..self.clone()
        };

        first_page
            .parameters(timeline)
            .into_iter()
            .filter(|(name, _)| !names.contains(name))
            .filter_map(|(name, value)| Some((name, value?)))
            .collect()
    }

    fn parameters(&self, timeline: &Timeline) -> [(&'static str, Option<String>); 10] {
        let measure = MEASURES.iter().find(|(.., measure)| *measure == self.measure);
        let direction = DIRECTIONS.iter().find(|(.., direction)| *direction == self.direction);

        let [(name, period), from, to] = span_parameters(self.span);
        let is_default = self.span == timeline.default_period().into();

        [
            (name, period.filter(|_| !is_default)),
            from,
            to,
            (
                "ordem",
                measure
                    .filter(|_| !self.has_default_measure())
                    .map(|(code, ..)| (*code).into()),
            ),
            (
                "sentido",
                direction
                    .filter(|_| self.direction != Direction::HighestUse)
                    .map(|(code, ..)| (*code).into()),
            ),
            ("uf", self.state.map(Into::into)),
            ("partido", self.party.clone()),
            ("despesa", self.expense.map(|filter| filter.code.into())),
            ("nome", self.name.clone()),
            ("pagina", (self.page > 1).then(|| self.page.to_string())),
        ]
    }

    pub fn has_default_measure(&self) -> bool {
        self.measure == default_measure(self.span)
    }

    /// How many of the state, the party and the kind of expense are chosen.
    pub fn count(&self) -> usize {
        usize::from(self.state.is_some()) + usize::from(self.party.is_some()) + usize::from(self.expense.is_some())
    }
}

fn default_measure(span: Span) -> Measure {
    if span.is_range() {
        Measure::TotalUsed
    } else {
        Measure::QuotaShare
    }
}

/// The parameters with the months of any page, of which only one or two have a value.
pub fn span_parameters(span: Span) -> [(&'static str, Option<String>); 3] {
    let (period, months) = match span {
        Span::Period(period) => (Some(period.to_string()), None),
        Span::Months(first, last) => (None, Some((month_code(first), month_code(last)))),
    };
    let (from, to) = months.unzip();

    [("periodo", period), ("de", from), ("ate", to)]
}

/// The kinds of expense of a deputy's expenses. As in the deputy's page, the flights of official
/// missions are apart, but there is also the sum of both, which is what the ranking shows.
pub const DEPUTY_EXPENSES: [ExpenseFilter; 8] = [
    ExpenseFilter {
        code: "passagens",
        label: category_label(Category::AirTravel),
        categories: &[Category::AirTravel],
    },
    ExpenseFilter {
        code: "missao-oficial",
        label: category_label(Category::OfficialMissionTravel),
        categories: &[Category::OfficialMissionTravel],
    },
    ExpenseFilter {
        code: "passagens-e-missao",
        label: "Passagens aéreas e missão oficial",
        categories: EXPENSE_FILTERS[0].categories,
    },
    EXPENSE_FILTERS[1],
    EXPENSE_FILTERS[2],
    EXPENSE_FILTERS[3],
    EXPENSE_FILTERS[4],
    EXPENSE_FILTERS[5],
];

/// Valid filters of a deputy's expenses. Only the page still depends on the data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpenseFilters {
    pub span: Span,
    /// Only in a period.
    pub month: Option<Month>,
    pub expense: Option<ExpenseFilter>,
    /// The CNPJ of a company with a page.
    pub supplier: Option<String>,
    pub page: usize,
}

impl ExpenseFilters {
    pub fn new(span: impl Into<Span>) -> Self {
        Self {
            span: span.into(),
            month: None,
            expense: None,
            supplier: None,
            page: 1,
        }
    }
}

/// Reads a month such as `2025-03`.
pub fn read_month(value: Option<&str>) -> Option<Month> {
    let (year, month) = value?.split_once('-')?;
    let is_number = |text: &str, length| text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number(year, 4) || !is_number(month, 2) {
        return None;
    }

    let month = month.parse().ok().filter(|month| (1..=12).contains(month))?;

    Some((year.parse().ok()?, month))
}

/// Reads the months of a range, which needs both.
pub fn read_range(first: Option<&str>, last: Option<&str>, timeline: &Timeline) -> Option<Span> {
    timeline.range(read_month(first)?, read_month(last)?).ok()
}

pub fn month_code((year, month): Month) -> String {
    format!("{year}-{month:02}")
}

/// Reads a period the site has.
pub fn read_period(value: Option<&str>, timeline: &Timeline) -> Option<Period> {
    Period::parse(value?).filter(|period| timeline.has(*period))
}

/// Reads a name to search for, which needs from 2 to 60 characters and something besides symbols.
pub fn read_name(value: &str) -> Option<String> {
    let name = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let is_valid =
        (2..=60).contains(&name.chars().count()) && name.contains(char::is_alphanumeric) && !plain(&name).is_empty();

    is_valid.then_some(name)
}

pub fn read_page(value: Option<&str>) -> usize {
    value
        .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|text| text.parse().ok())
        .filter(|page| *page > 0)
        .unwrap_or(1)
}

/// A path with the parameters that have a value, in the given order.
pub fn url_with<const N: usize>(path: &str, parameters: [(&str, Option<String>); N]) -> String {
    let query: Vec<_> = parameters
        .into_iter()
        .filter_map(|(name, value)| Some(format!("{name}={}", encode(&value?))))
        .collect();

    if query.is_empty() {
        path.into()
    } else {
        format!("{path}?{}", query.join("&"))
    }
}

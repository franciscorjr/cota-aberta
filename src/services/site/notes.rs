//! What a page or an answer has to say about the months it adds up.

use cota_core::card::{self, months_text};
use cota_core::period::Date;
use cota_core::timeline::{Span, Timeline};

pub const NO_SHARE_IN_RANGE: &str = "Um intervalo de meses não tem percentual da cota-base. A sobra de um mês pode ser usada nos seguintes do mesmo ano, então o percentual de parte do ano poderia enganar.";
pub const SINGLE_MONTH: &str = "Um mês isolado pode concentrar despesas de vários meses.";

/// Why the newest months aren't in the site, while it doesn't have their base quota.
pub fn withheld(timeline: &Timeline) -> Option<String> {
    let first = timeline.withheld_from?;

    Some(format!(
        "Os dados a partir de {} aparecem depois que incluirmos os novos valores da cota, definidos pela Câmara.",
        months_text(first, first)
    ))
}

/// Why the last expenses of someone aren't compared, once the Chamber stops listing them.
pub fn unlisted(name: &str, last_listed_on: Date, later_cents: i64) -> String {
    let days = format!(
        "A Câmara deixou de listar {name}. Os dias no cargo contam até {}, a última verificação com esse nome na lista.",
        card::date(last_listed_on)
    );
    if later_cents == 0 {
        return days;
    }

    format!(
        "{days} As despesas dos meses seguintes somam {}. Elas entram no total, mas não no percentual, na média nem na posição.",
        card::money(later_cents).replace('\u{a0}', " ")
    )
}

/// Why nobody is compared in a period that is too short yet.
pub fn too_few_days(timeline: &Timeline, span: Span) -> Option<String> {
    let min_days = timeline.min_exercise_days(span);
    let days = timeline.settled_days(span).filter(|days| *days < min_days)?;

    Some(format!(
        "É preciso ter pelo menos {min_days} dias no cargo em meses consolidados, e até agora esse período só tem {days}."
    ))
}

/// The months that count, such as `março a julho de 2025`. Without a settled one, the asked ones.
pub fn range_label(timeline: &Timeline, span: Span) -> String {
    let (first, last) = timeline.settled(span).unwrap_or(span.months());

    months_text(first, last)
}

/// Why a range has fewer months than it was asked for, or none.
pub fn cut_range(timeline: &Timeline, span: Span) -> Option<String> {
    if !span.is_range() || timeline.is_closed(span) {
        return None;
    }
    let (_, asked) = span.months();
    let Some(last) = timeline.settled_until else {
        return Some("Ainda não há nenhum mês com dados completos.".into());
    };
    let last = months_text(last, last);

    Some(if timeline.settled(span).is_some() {
        format!(
            "Os dados completos vão até {last}, e a conta para nesse mês. O pedido ia até {}.",
            months_text(asked, asked)
        )
    } else {
        format!("Ainda não há dados completos para esses meses. O último mês consolidado é {last}.")
    })
}

/// What limits the reading of any range.
pub fn about_range(timeline: &Timeline, span: Span) -> Vec<&'static str> {
    if !span.is_range() {
        return Vec::new();
    }
    let is_single = timeline.settled(span).is_some_and(|(first, last)| first == last);

    std::iter::once(NO_SHARE_IN_RANGE)
        .chain(is_single.then_some(SINGLE_MONTH))
        .collect()
}

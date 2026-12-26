//! What a page or an answer has to say about the months it adds up.

use cota_core::card::months_text;
use cota_core::timeline::{Span, Timeline};

pub const NO_SHARE_IN_RANGE: &str = "Um intervalo de meses não tem percentual da cota-base. A sobra de um mês pode ser usada nos seguintes do mesmo ano, então o percentual de parte do ano poderia enganar.";
pub const SINGLE_MONTH: &str = "Um mês isolado pode concentrar despesas de vários meses.";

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

//! Questions about every deputy together.

use cota_core::card::{LESS_IS_NOT_BETTER, MORE_IS_NOT_WRONG, OVER_QUOTA, percent};
use cota_core::ranking::{Measure, share_tenths};
use cota_core::timeline::Span;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Amount, Answer, Context, Result, money, question, read_expense, read_state};
use crate::services::site::filters::{DIRECTIONS, EXPENSE_FILTERS, MEASURES, RankingFilters};
use crate::services::site::people::plain;
use crate::services::site::ranking::{Line, Ranking, build};
use crate::services::site::{notes, overview, people};

/// How the warning about the ties that don't fit starts.
pub const TIES_LEFT_OUT: &str = "Há mais deputados empatados na posição";
const DEFAULT_LINES: usize = 10;
const MAX_LINES: usize = 50;

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RankDeputies {
    #[schemars(description = "Ano, como 2025, ou legislatura, como 57. Sem período nem meses, usa o padrão do site")]
    pub periodo: Option<String>,
    #[schemars(description = "Primeiro mês do intervalo, como 2025-03. Exige ate e dispensa periodo")]
    pub de: Option<String>,
    #[schemars(description = "Último mês do intervalo, incluído na conta, como 2025-07")]
    pub ate: Option<String>,
    #[schemars(
        description = "percentual da cota-base do estado, total usado ou media por mês no cargo. Em um ano ou legislatura, o padrão é percentual. Em um intervalo de meses, é total, e não existe percentual. Para saber quem gastou mais em reais, use total",
        extend("enum" = ["percentual", "total", "media"])
    )]
    pub medida: Option<String>,
    #[schemars(description = "Começa pelo maior uso, que é o padrão, ou pelo menor", extend("enum" = ["maior", "menor"]))]
    pub sentido: Option<String>,
    #[schemars(
        description = "Compara só este tipo de despesa. passagens inclui as de missão oficial",
        extend("enum" = ["passagens", "divulgacao", "escritorio", "veiculos", "combustiveis", "outras"])
    )]
    pub despesa: Option<String>,
    #[schemars(description = "Mostra só este estado, pela sigla, como SP. A posição continua a do país")]
    pub uf: Option<String>,
    #[schemars(description = "Mostra só este partido, pela sigla, como PT. A posição continua a do país")]
    pub partido: Option<String>,
    #[schemars(
        description = "Quantos deputados mostrar, de 1 a 50. O padrão é 10",
        range(min = 1, max = 50)
    )]
    pub quantidade: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Ranked {
    pub medida: String,
    pub sentido: String,
    pub despesa: String,
    /// In the whole country, whatever the state and the party.
    pub deputados_comparados: usize,
    /// In the state and the party that were asked for.
    pub deputados_na_selecao: usize,
    pub deputados: Vec<Position>,
    /// How many share the first position shown, even the ones that don't fit. Only for the site's own
    /// questions: other AIs neither receive it nor see it in the schema.
    #[serde(skip)]
    pub first: usize,
    /// Of every deputy, compared or not. Missing with a state or a party.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_de_todos_os_deputados: Option<Amount>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Position {
    pub posicao: usize,
    pub id: i32,
    pub nome: String,
    pub partido: String,
    pub estado: String,
    pub total: Amount,
    pub media_por_mes_no_cargo: Amount,
    /// Missing in a range of months.
    pub percentual_da_cota_base: Option<String>,
    /// Whether the percentage, as shown, is above 100%. Only for the site's own questions.
    #[serde(skip)]
    pub is_above_quota: bool,
}

impl From<&Line> for Position {
    fn from(line: &Line) -> Self {
        Self {
            posicao: line.position,
            id: line.id,
            nome: line.name.clone(),
            partido: line.party.clone(),
            estado: line.state.into(),
            total: line.used_cents.into(),
            media_por_mes_no_cargo: line.average_cents.into(),
            percentual_da_cota_base: line.share.map(percent),
            is_above_quota: line.share.is_some_and(|share| share > 1000),
        }
    }
}

pub async fn rank(input: RankDeputies) -> Result<Answer<Ranked>> {
    let context = Context::current().await?;
    let timeline = &context.timeline;
    let asked = context.asked(
        input.periodo.as_deref(),
        (input.de.as_deref(), input.ate.as_deref()),
        timeline.default_period(),
    )?;
    let count = input.quantidade.unwrap_or(DEFAULT_LINES);
    if !(1..=MAX_LINES).contains(&count) {
        return question(format!("A quantidade vai de 1 a {MAX_LINES}."));
    }
    let mut filters = RankingFilters::new(asked.settled);
    // The months of a closed year are the year, but the total is still what a range compares...
    if input.de.is_some() {
        filters.measure = Measure::TotalUsed;
    }
    if let Some(code) = input.medida.as_deref() {
        let Some((.., measure)) = MEASURES.iter().find(|(measure, ..)| *measure == code.trim()) else {
            return question("Medida desconhecida. Use percentual, total ou media.");
        };
        if *measure != Measure::QuotaShare || !asked.span.is_range() {
            filters.measure = *measure;
        }
    }
    if let Some(code) = input.sentido.as_deref() {
        let Some((.., direction)) = DIRECTIONS.iter().find(|(direction, ..)| *direction == code.trim()) else {
            return question("Sentido desconhecido. Use maior ou menor.");
        };
        filters.direction = *direction;
    }
    filters.expense = read_expense(input.despesa.as_deref())?;
    filters.state = read_state(input.uf.as_deref())?;
    let months = context.settled(asked)?;

    let people = people::in_office(&context.version, asked.settled).await?;
    if let Some(party) = input.partido.as_deref().map(plain) {
        let Some(person) = people.iter().find(|person| plain(&person.party) == party) else {
            return question("Nenhum deputado estava nesse partido no fim do período. Use a sigla, como PT.");
        };
        filters.party = Some(person.party.clone());
    }
    let min_days = timeline.min_exercise_days(asked.settled);
    let ranking = build(&people, filters.clone(), min_days);
    let shown = with_ties(&ranking.lines, count);

    let mut warnings = context.notes(asked);
    warnings.push(format!("{MORE_IS_NOT_WRONG} {LESS_IS_NOT_BETTER}"));
    if shown.iter().any(|line| line.share.is_some_and(|share| share > 1000)) {
        warnings.push(OVER_QUOTA.into());
    }
    if let Some(ties) = ties_left_out(&people, &ranking, &filters, shown, min_days) {
        warnings.push(ties);
    }
    let too_few_days = notes::too_few_days(timeline, asked.settled);
    warnings.push(if let Some(reason) = too_few_days {
        reason
    } else if min_days == cota_core::ranking::MIN_EXERCISE_DAYS {
        format!("Compara só quem ficou pelo menos {min_days} dias no cargo no período.")
    } else {
        format!("Compara só quem ficou no cargo em todos os {min_days} dias do intervalo.")
    });
    warnings.extend(ranking.above.iter().map(|person| {
        format!(
            "{} usou {}, mais que o primeiro colocado, mas ficou só {} dias no cargo e está fora da comparação.",
            person.name,
            money(person.used_cents),
            person.days
        )
    }));

    let is_scoped = filters.state.is_some() || filters.party.is_some();
    let total = if is_scoped {
        None
    } else {
        overview::totals(&context.version, asked.settled).await?.map(|totals| {
            let expense = filters.expense;

            expense.map_or(totals.iter().sum(), |expense| expense.used_cents(&totals))
        })
    };
    let label = |choices: &[(&str, &str)], code: &str| {
        choices
            .iter()
            .find(|(other, _)| *other == code)
            .map_or_else(String::new, |(_, label)| (*label).to_owned())
    };
    let measures = MEASURES.map(|(code, label, _)| (code, label));
    let measure = MEASURES.iter().find(|(.., measure)| *measure == filters.measure);
    let direction = DIRECTIONS
        .iter()
        .find(|(.., direction)| *direction == filters.direction);
    let answer = Ranked {
        medida: label(&measures, measure.map_or("", |(code, ..)| code)),
        sentido: direction.map_or("", |(_, label, _)| label).into(),
        despesa: filters
            .expense
            .map_or("Todas as despesas", |expense| expense.label)
            .into(),
        deputados_comparados: ranking.compared,
        deputados_na_selecao: ranking.shown,
        deputados: shown.iter().map(Into::into).collect(),
        first: ranking.first,
        total_de_todos_os_deputados: total.map(Into::into),
    };
    let proof = context.proof("Ranking", &filters.lasting_url(timeline));

    Ok(context.answer(answer, Some(months), warnings, vec![proof]))
}

/// The first lines, and the ones that share the last position, as far as an answer goes.
fn with_ties(lines: &[Line], count: usize) -> &[Line] {
    let Some(last) = lines.get(count - 1) else {
        return lines;
    };
    let end = lines.partition_point(|line| line.position <= last.position);

    &lines[..end]
}

/// Whether the last position goes on in the next page.
fn ties_left_out(
    people: &[people::Person],
    ranking: &Ranking,
    filters: &RankingFilters,
    shown: &[Line],
    min_days: i64,
) -> Option<String> {
    if shown.len() < ranking.lines.len() || ranking.pages == 1 {
        return None;
    }
    let next = build(
        people,
        RankingFilters {
            page: 2,
            ..filters.clone()
        },
        min_days,
    );
    let position = shown.last()?.position;

    (next.lines.first()?.position == position)
        .then(|| format!("{TIES_LEFT_OUT} {position}, que não cabem nesta resposta. A tela mostra todos."))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddEveryone {
    #[schemars(description = "Ano, como 2025, ou legislatura, como 57. Sem período nem meses, usa o padrão do site")]
    pub periodo: Option<String>,
    #[schemars(description = "Primeiro mês do intervalo, como 2025-03. Exige ate e dispensa periodo")]
    pub de: Option<String>,
    #[schemars(description = "Último mês do intervalo, incluído na conta, como 2025-07")]
    pub ate: Option<String>,
    #[schemars(
        description = "Soma só este tipo de despesa. passagens inclui as de missão oficial",
        extend("enum" = ["passagens", "divulgacao", "escritorio", "veiculos", "combustiveis", "outras"])
    )]
    pub despesa: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Everyone {
    pub despesa: String,
    pub total: Amount,
    pub tipos_de_despesa: Vec<Kind>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Kind {
    pub tipo: String,
    pub total: Amount,
    pub parte_do_total: Option<String>,
    /// The ranking of this kind, which has the same total.
    pub comprovacao: String,
}

pub async fn total(input: AddEveryone) -> Result<Answer<Everyone>> {
    let context = Context::current().await?;
    let asked = context.asked(
        input.periodo.as_deref(),
        (input.de.as_deref(), input.ate.as_deref()),
        context.timeline.default_period(),
    )?;
    let expense = read_expense(input.despesa.as_deref())?;
    let months = context.settled(asked)?;
    let totals = overview::totals(&context.version, asked.settled)
        .await?
        .unwrap_or_default();
    let url = |expense| {
        let mut filters = RankingFilters::new(asked.settled);
        filters.expense = expense;

        filters.lasting_url(&context.timeline)
    };
    let used_cents = expense.map_or(totals.iter().sum(), |expense| expense.used_cents(&totals));
    let mut kinds: Vec<_> = EXPENSE_FILTERS
        .into_iter()
        .filter(|filter| expense.is_none_or(|expense| expense == *filter))
        .map(|filter| (filter.used_cents(&totals), filter))
        .collect();
    kinds.sort_by_key(|(used_cents, _)| std::cmp::Reverse(*used_cents));

    let mut warnings = vec![
        "Soma de todos os deputados, inclusive os que ficaram fora do ranking por terem poucos dias no cargo."
            .to_owned(),
        MORE_IS_NOT_WRONG.into(),
    ];
    if asked.span.is_range() && matches!(asked.settled, Span::Months(first, last) if first == last) {
        warnings.push(crate::services::site::notes::SINGLE_MONTH.into());
    }
    let answer = Everyone {
        despesa: expense.map_or("Todas as despesas", |expense| expense.label).into(),
        total: used_cents.into(),
        tipos_de_despesa: kinds
            .into_iter()
            .map(|(cents, filter)| Kind {
                tipo: filter.label.into(),
                total: cents.into(),
                parte_do_total: share_tenths(cents, used_cents).map(percent),
                comprovacao: context.site.absolute(&url(Some(filter))),
            })
            .collect(),
    };
    let proof = context.proof("Ranking, na linha com o total de todos os deputados", &url(expense));

    Ok(context.answer(answer, Some(months), warnings, vec![proof]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(positions: &[usize]) -> Vec<Line> {
        positions
            .iter()
            .map(|position| Line {
                id: 1,
                position: *position,
                name: String::new(),
                url: String::new(),
                party: String::new(),
                state: "",
                share: None,
                used_cents: 0,
                average_cents: 0,
                exercise_days: 0,
            })
            .collect()
    }

    #[test]
    fn ties_in_the_last_position_are_never_split() {
        let lines = lines(&[1, 2, 2, 2, 5]);

        for (count, shown) in [(1, 1), (2, 4), (3, 4), (4, 4), (5, 5), (50, 5)] {
            assert_eq!(with_ties(&lines, count).len(), shown, "{count}");
        }
        assert!(with_ties(&[], 10).is_empty());
    }
}

//! Questions about one, two or three deputies.

use cota_core::card::{LESS_IS_NOT_BETTER, MORE_IS_NOT_WRONG, OVER_QUOTA, percent};
use cota_core::category::Category;
use cota_core::ranking::{Direction, Measure, rank, share_tenths};
use cota_core::timeline::Span;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Amount, Answer, Asked, Context, Problem, Result, months, question, read_expense, read_state, state_name};
use crate::services::registry::content::date;
use crate::services::site::comparison::{Choices, MAX_COMPARED, MIN_COMPARED};
use crate::services::site::expenses::{self, ExpenseScope};
use crate::services::site::filters::{ExpenseFilter, RankingFilters, read_name, url_with};
use crate::services::site::notes;
use crate::services::site::people::{self, Listed, Person, expenses_url, plain, used_in};
use crate::services::site::profile::{Record, category_label};
use crate::services::site::search;

const MAX_FOUND: usize = 10;
const TOP_SUPPLIERS: usize = 5;
const PER_PAGE: usize = 50;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindDeputies {
    #[schemars(description = "Nome ou parte do nome, com pelo menos 2 letras")]
    pub nome: String,
    #[schemars(description = "Sigla do estado, como SP")]
    pub uf: Option<String>,
    #[schemars(description = "Sigla do partido, como PT")]
    pub partido: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FoundDeputies {
    pub encontrados: usize,
    pub deputados: Vec<Deputy>,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Deputy {
    pub id: i32,
    pub nome: String,
    pub partido: String,
    pub uf: String,
    pub estado: String,
}

impl Deputy {
    fn new(deputy: &Listed) -> Self {
        Self {
            id: deputy.id,
            nome: deputy.name.clone(),
            partido: deputy.party.clone(),
            uf: deputy.state.clone(),
            estado: state_name(&deputy.state),
        }
    }

    /// With the party of the period, which may not be the newest.
    fn in_office(listed: &Listed, person: Option<&Person>) -> Self {
        let mut deputy = Self::new(listed);
        if let Some(person) = person {
            (deputy.partido, deputy.uf) = (person.party.clone(), person.state.clone());
            deputy.estado = state_name(&person.state);
        }

        deputy
    }
}

pub async fn find(input: FindDeputies) -> Result<Answer<FoundDeputies>> {
    let context = Context::current().await?;
    let Some(name) = read_name(&input.nome) else {
        return question("O nome precisa ter de 2 a 60 caracteres.");
    };
    let state = read_state(input.uf.as_deref())?;
    let mut everyone = people::everyone(&context.version).await?;
    let party = match input.partido.as_deref().map(plain) {
        Some(party) => match everyone.iter().find(|deputy| plain(&deputy.party) == party) {
            Some(deputy) => Some(deputy.party.clone()),
            None => return question("Nenhum deputado do site está nesse partido. Use a sigla, como PT."),
        },
        None => None,
    };
    everyone.retain(|deputy| {
        state.is_none_or(|state| deputy.state == state) && party.as_ref().is_none_or(|party| deputy.party == *party)
    });
    let found = search::find(&everyone, &name, MAX_FOUND);

    let mut warnings = vec!["O partido é o mais recente de cada pessoa.".to_owned()];
    match found.count {
        0 => warnings.push(
            "Ninguém com esse nome exerceu o cargo desde fevereiro de 2023, ou o nome está escrito de outra forma."
                .into(),
        ),
        1 => {}
        _ => warnings
            .push("Mais de uma pessoa combina com a busca. Na dúvida, pergunte de quem se trata, sem escolher.".into()),
    }
    let words = [Some(name), state.map(Into::into), party].into_iter().flatten();
    let proof = context.proof(
        "Busca da página inicial",
        &url_with("/", [("busca", Some(words.collect::<Vec<_>>().join(" ")))]),
    );
    let answer = FoundDeputies {
        encontrados: found.count,
        deputados: found.deputies.into_iter().map(Deputy::new).collect(),
    };

    Ok(context.answer(answer, None, warnings, vec![proof]))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UseOfDeputy {
    #[schemars(description = "Identificador do deputado, dado por buscar_deputados ou por ranking")]
    pub id: i32,
    #[schemars(description = "Ano, como 2025, ou legislatura, como 57. Sem período nem meses, usa o padrão do site")]
    pub periodo: Option<String>,
    #[schemars(description = "Primeiro mês do intervalo, como 2025-03. Exige ate e dispensa periodo")]
    pub de: Option<String>,
    #[schemars(description = "Último mês do intervalo, incluído na conta, como 2025-07")]
    pub ate: Option<String>,
    #[schemars(
        description = "Conta só este tipo de despesa. passagens inclui as de missão oficial",
        extend("enum" = ["passagens", "divulgacao", "escritorio", "veiculos", "combustiveis", "outras"])
    )]
    pub despesa: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Use {
    pub deputado: Deputy,
    /// The kind of expense the amounts are made of.
    pub despesa: String,
    /// Missing when there is neither time in office nor an expense.
    pub total: Option<Amount>,
    /// The rest is missing for who wasn't in office in the settled months.
    pub percentual_da_cota_base: Option<String>,
    /// Whether the percentage, as shown, is above 100%. Only for the site's own questions.
    #[serde(skip)]
    pub is_above_quota: bool,
    pub cota_base: Option<Amount>,
    pub media_por_mes_no_cargo: Option<Amount>,
    pub dias_no_cargo: i64,
    /// From the largest use, by the share in a period and by the total in a range.
    pub posicao: Option<usize>,
    pub posicao_medida_por: String,
    pub deputados_comparados: usize,
    pub tipos_de_despesa: Vec<Part>,
    pub principais_fornecedores: Vec<Supplier>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Part {
    pub tipo: String,
    pub total: Amount,
    /// Missing when the whole isn't positive.
    pub parte_do_total: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Supplier {
    pub nome: String,
    pub cnpj: Option<String>,
    pub total: Amount,
}

pub async fn use_of_deputy(input: UseOfDeputy) -> Result<Answer<Use>> {
    let context = Context::current().await?;
    let record = record(&context, input.id).await?;
    let asked = context.asked(
        input.periodo.as_deref(),
        (input.de.as_deref(), input.ate.as_deref()),
        record.default_period(&context.timeline),
    )?;
    let expense = read_expense(input.despesa.as_deref())?;
    let months = context.settled(asked)?;
    let listed = listed(&context, &[input.id]).await?;
    let mut warnings = context.notes(asked);
    let used = uses(&context, &listed, asked, expense, &mut warnings).await?.remove(0);

    let mut ranking = RankingFilters::new(asked.settled);
    ranking.expense = expense;
    let mut proofs = vec![match (asked.settled, expense) {
        (Span::Period(period), None) => context.proof("Perfil do deputado", &record.shared_url(period)),
        (span, _) => context.proof("Despesas do deputado", &expenses_url(&record.path(), span, expense, 1)),
    }];
    if used.posicao.is_some() {
        proofs.push(context.proof("Ranking, com a posição", &ranking.lasting_url(&context.timeline)));
    }

    Ok(context.answer(used, Some(months), warnings, proofs))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareDeputies {
    #[schemars(
        description = "Identificadores de 2 ou 3 deputados diferentes",
        length(min = 2, max = 3)
    )]
    pub ids: Vec<i32>,
    #[schemars(description = "Ano, como 2025, ou legislatura, como 57. Sem período nem meses, usa o padrão do site")]
    pub periodo: Option<String>,
    #[schemars(description = "Primeiro mês do intervalo, como 2025-03. Exige ate e dispensa periodo")]
    pub de: Option<String>,
    #[schemars(description = "Último mês do intervalo, incluído na conta, como 2025-07")]
    pub ate: Option<String>,
    #[schemars(
        description = "Conta só este tipo de despesa. passagens inclui as de missão oficial",
        extend("enum" = ["passagens", "divulgacao", "escritorio", "veiculos", "combustiveis", "outras"])
    )]
    pub despesa: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Comparison {
    pub deputados: Vec<Use>,
}

pub async fn compare(input: CompareDeputies) -> Result<Answer<Comparison>> {
    let context = Context::current().await?;
    let mut ids = input.ids.clone();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != input.ids.len() || !(MIN_COMPARED..=MAX_COMPARED).contains(&ids.len()) {
        return question("Compare 2 ou 3 deputados diferentes.");
    }
    let asked = context.asked(
        input.periodo.as_deref(),
        (input.de.as_deref(), input.ate.as_deref()),
        context.timeline.default_period(),
    )?;
    let expense = read_expense(input.despesa.as_deref())?;
    let months = context.settled(asked)?;
    let listed = listed(&context, &input.ids).await?;
    let mut warnings = context.notes(asked);
    let uses = uses(&context, &listed, asked, expense, &mut warnings).await?;

    // Only a whole period, with every expense, has a page with all of them...
    let proofs = match (asked.settled, expense) {
        (Span::Period(period), None) => {
            let choices = Choices {
                ids: input.ids,
                period,
                search: None,
            };

            vec![context.proof("Comparador", &choices.lasting_url())]
        }
        (span, _) => listed
            .iter()
            .map(|deputy| {
                context.proof(
                    format!("Despesas de {}", deputy.name),
                    &expenses_url(&deputy.path(), span, expense, 1),
                )
            })
            .collect(),
    };

    Ok(context.answer(Comparison { deputados: uses }, Some(months), warnings, proofs))
}

/// What each deputy used, in the given order, and what has to be said about it.
async fn uses(
    context: &Context,
    deputies: &[Listed],
    asked: Asked,
    expense: Option<ExpenseFilter>,
    warnings: &mut Vec<String>,
) -> Result<Vec<Use>> {
    let (version, span) = (&context.version, asked.settled);
    let everyone = people::in_office(version, span).await?;
    let categories = expense.map(|expense| expense.categories);
    let period_uses: Vec<_> = everyone.iter().map(|person| person.period_use(categories)).collect();
    let min_days = context.timeline.min_exercise_days(span);
    let (measure, measured_by) = if span.is_range() {
        (Measure::TotalUsed, "total usado")
    } else {
        (Measure::QuotaShare, "percentual da cota-base")
    };
    let positions = rank(&period_uses, measure, Direction::HighestUse, min_days);
    let unlisted = people::unlisted(version, span).await?;

    let mut uses = Vec::new();
    let mut is_above_quota = false;
    for deputy in deputies {
        let scope = scope(context, deputy.id, span, expense);
        let index = everyone.iter().position(|person| person.id == deputy.id);
        let person = index.map(|index| &everyone[index]);
        let totals = index.map(|index| &period_uses[index]);
        let later = unlisted.iter().find(|later| later.id == deputy.id);
        let later_cents = later.map_or(0, |later| {
            categories.map_or(later.used_cents, |categories| {
                used_in(categories, &later.category_cents)
            })
        });
        let used_cents = match totals {
            Some(totals) => Some(totals.used_cents + later_cents),
            // There may be expenses of an older time in office...
            None => Some(expenses::totals(scope, &context.timeline).await?)
                .filter(|totals| totals.count > 0)
                .map(|totals| totals.settled_cents),
        };
        let share = totals
            .filter(|_| !span.is_range())
            .and_then(|totals| totals.share_tenths());
        is_above_quota |= share.is_some_and(|share| share > 1000);
        let position = positions
            .iter()
            .find(|position| position.deputy_id == deputy.id)
            .map(|position| position.position);
        let days = totals.map_or(0, |totals| totals.exercise_days);
        if days == 0 {
            warnings.push(format!(
                "{} não exerceu o cargo em meses consolidados desse período.",
                deputy.name
            ));
        } else if position.is_none() {
            warnings.push(format!(
                "{} ficou {days} {} no cargo, menos que o mínimo de {min_days}, e por isso não tem posição.",
                deputy.name,
                if days == 1 { "dia" } else { "dias" }
            ));
        }

        if let Some(later) = later {
            warnings.push(notes::unlisted(&deputy.name, date(later.last_listed_on), later_cents));
        }

        uses.push(Use {
            deputado: Deputy::in_office(deputy, person),
            despesa: expense.map_or("Todas as despesas", |expense| expense.label).into(),
            total: used_cents.map(Into::into),
            percentual_da_cota_base: share.map(percent),
            is_above_quota: share.is_some_and(|share| share > 1000),
            cota_base: totals
                .filter(|_| !span.is_range())
                .map(|totals| totals.base_quota_cents.into()),
            media_por_mes_no_cargo: totals.and_then(|totals| totals.monthly_average_cents()).map(Into::into),
            dias_no_cargo: days,
            posicao: position,
            posicao_medida_por: measured_by.into(),
            deputados_comparados: positions.len(),
            tipos_de_despesa: person.map_or_else(Vec::new, |person| {
                parts(person, later.map(|later| later.category_cents), categories)
            }),
            principais_fornecedores: expenses::top_suppliers(scope, TOP_SUPPLIERS)
                .await?
                .into_iter()
                .map(|supplier| Supplier {
                    nome: supplier_name(&supplier.name, supplier.document.as_deref()),
                    cnpj: company(supplier.document),
                    total: supplier.used_cents.into(),
                })
                .collect(),
        });
    }

    warnings.push(format!("{MORE_IS_NOT_WRONG} {LESS_IS_NOT_BETTER}"));
    if is_above_quota {
        warnings.push(OVER_QUOTA.into());
    }

    Ok(uses)
}

/// From the most to the least used, without the ones that add up to nothing.
fn parts(person: &Person, later: Option<[i64; Category::ALL.len()]>, categories: Option<&[Category]>) -> Vec<Part> {
    let mut used: Vec<_> = Category::ALL
        .into_iter()
        .filter(|category| categories.is_none_or(|categories| categories.contains(category)))
        .map(|category| {
            (
                category,
                person.category_cents[category as usize] + later.unwrap_or_default()[category as usize],
            )
        })
        .filter(|(_, used_cents)| *used_cents != 0)
        .collect();
    let whole = used.iter().map(|(_, used_cents)| used_cents).sum();
    used.sort_by_key(|(category, used_cents)| (std::cmp::Reverse(*used_cents), category.as_str()));

    used.into_iter()
        .map(|(category, used_cents)| Part {
            tipo: category_label(category).into(),
            total: used_cents.into(),
            parte_do_total: share_tenths(used_cents, whole).map(percent),
        })
        .collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExpensesOfDeputy {
    #[schemars(description = "Identificador do deputado, dado por buscar_deputados ou por ranking")]
    pub id: i32,
    #[schemars(description = "Ano, como 2025, ou legislatura, como 57. Sem período nem meses, usa o padrão do site")]
    pub periodo: Option<String>,
    #[schemars(description = "Primeiro mês do intervalo, como 2025-03. Exige ate e dispensa periodo")]
    pub de: Option<String>,
    #[schemars(description = "Último mês do intervalo, incluído na conta, como 2025-07")]
    pub ate: Option<String>,
    #[schemars(
        description = "Conta só este tipo de despesa. passagens inclui as de missão oficial",
        extend("enum" = ["passagens", "divulgacao", "escritorio", "veiculos", "combustiveis", "outras"])
    )]
    pub despesa: Option<String>,
    #[schemars(description = "Página, a partir de 1, com até 50 despesas cada", range(min = 1))]
    pub pagina: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Expenses {
    pub deputado: Deputy,
    pub quantidade: usize,
    pub total_dos_meses_consolidados: Amount,
    /// Only in a period, whose newest months may still receive invoices.
    pub total_dos_meses_parciais: Amount,
    pub pagina: usize,
    pub paginas: usize,
    pub despesas: Vec<Expense>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Expense {
    pub tipo: String,
    pub fornecedor: String,
    pub cnpj: Option<String>,
    /// The month the Chamber counts it in, such as `2025-03`.
    pub mes: String,
    pub data_da_nota: Option<String>,
    pub total: Amount,
    pub mes_parcial: bool,
    pub nota: Option<String>,
}

pub async fn expenses_of_deputy(input: ExpensesOfDeputy) -> Result<Answer<Expenses>> {
    let context = Context::current().await?;
    let record = record(&context, input.id).await?;
    let asked = context.asked(
        input.periodo.as_deref(),
        (input.de.as_deref(), input.ate.as_deref()),
        record.default_period(&context.timeline),
    )?;
    let expense = read_expense(input.despesa.as_deref())?;
    // The page of a period also lists its partial months...
    let shown = if asked.span.is_range() {
        context.settled(asked)?
    } else {
        months(asked, context.timeline.started(asked.span), false, None)
    };
    let mut scope = scope(&context, input.id, asked.settled, expense);
    if !asked.span.is_range() {
        (scope.first, scope.last) = context.timeline.started(asked.span);
    }
    let totals = expenses::totals(scope, &context.timeline).await?;
    let pages = totals.count.div_ceil(PER_PAGE).max(1);
    let page = input.pagina.unwrap_or(1);
    if !(1..=pages).contains(&page) {
        return question(format!("Essa página não existe. A última é a {pages}."));
    }
    let expenses = expenses::list(scope, &context.timeline, PER_PAGE, (page - 1) * PER_PAGE).await?;

    let mut warnings = Vec::new();
    if expenses.iter().any(|expense| expense.is_partial) || totals.partial_cents != 0 {
        warnings.push("Meses parciais ainda podem receber notas e não entram no ranking nem no percentual.".into());
    }
    if expenses.iter().any(|expense| expense.used_cents < 0) {
        warnings.push("Valor negativo é um crédito, como o de uma passagem cancelada.".into());
    }
    warnings.push("Uma despesa na lista não indica irregularidade.".into());
    let listed = listed(&context, &[input.id]).await?.remove(0);
    let everyone = people::in_office(&context.version, asked.settled).await?;
    let proof = context.proof(
        "Despesas do deputado",
        &expenses_url(&record.path(), asked.settled, expense, page),
    );
    let answer = Expenses {
        deputado: Deputy::in_office(&listed, everyone.iter().find(|person| person.id == input.id)),
        quantidade: totals.count,
        total_dos_meses_consolidados: totals.settled_cents.into(),
        total_dos_meses_parciais: totals.partial_cents.into(),
        pagina: page,
        paginas: pages,
        despesas: expenses
            .into_iter()
            .map(|expense| Expense {
                tipo: expense.kind,
                fornecedor: supplier_name(&expense.supplier, expense.document.as_deref()),
                cnpj: company(expense.document),
                mes: format!("{}-{:02}", expense.year, expense.month),
                data_da_nota: expense.issued_on.map(|day| day.to_string()),
                total: expense.used_cents.into(),
                mes_parcial: expense.is_partial,
                nota: expense.invoice_url,
            })
            .collect(),
    };

    Ok(context.answer(answer, Some(shown), warnings, vec![proof]))
}

/// The expenses of a deputy in settled months.
fn scope(context: &Context, id: i32, span: Span, expense: Option<ExpenseFilter>) -> ExpenseScope<'static> {
    // A period may only have partial months, which the caller then asks for...
    let (first, last) = context
        .timeline
        .settled(span)
        .unwrap_or_else(|| context.timeline.started(span));

    ExpenseScope {
        snapshot_id: context.version.snapshot_id,
        deputy_id: id,
        period: span.period(),
        first,
        last,
        categories: expense.map(|expense| expense.categories),
        supplier: None,
    }
}

async fn record(context: &Context, id: i32) -> Result<Record> {
    Record::find(&context.version, id).await?.ok_or_else(|| unknown(id))
}

/// The deputies in the given order, all of them known.
async fn listed(context: &Context, ids: &[i32]) -> Result<Vec<Listed>> {
    let everyone = people::everyone(&context.version).await?;

    ids.iter()
        .map(|id| {
            everyone
                .iter()
                .find(|deputy| deputy.id == *id)
                .cloned()
                .ok_or_else(|| unknown(*id))
        })
        .collect()
}

fn unknown(id: i32) -> Problem {
    Problem::Question(format!(
        "Nenhum deputado do site tem o identificador {id}. Use buscar_deputados para descobrir o certo."
    ))
}

/// The document of a company. A masked CPF never leaves in an answer.
pub(super) fn company(document: Option<String>) -> Option<String> {
    document.filter(|document| !document.contains('*'))
}

/// The name of a supplier, unless it is of a person or has a CPF.
pub(super) fn supplier_name(name: &str, document: Option<&str>) -> String {
    if document.is_some_and(|document| document.contains('*')) {
        "Pessoa física, com o nome omitido".into()
    } else if name.contains("***") {
        "Nome omitido por conter um CPF".into()
    } else if name.trim().is_empty() {
        "Não informado".into()
    } else {
        name.into()
    }
}

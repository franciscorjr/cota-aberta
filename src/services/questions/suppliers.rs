//! Questions about companies, always by CNPJ or by a name that many deputies paid.

use cota_core::card::percent;
use cota_core::supplier::readable;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::deputies::{company, supplier_name};
use super::{Amount, Answer, Context, Result, question};
use crate::services::site::people::{NameSearch, plain};
use crate::services::site::supplier::{self, MIN_DEPUTIES, Searchable};

const MAX_FOUND: usize = 10;
const MIN_LETTERS: usize = 3;
const MAX_CHARACTERS: usize = 60;
const TOP_PAYERS: usize = 10;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindSuppliers {
    #[schemars(
        description = "Nome da empresa ou parte dele, com pelo menos 3 letras, ou o CNPJ completo, com ou sem pontuação"
    )]
    pub nome_ou_cnpj: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FoundSuppliers {
    pub encontrados: usize,
    pub empresas: Vec<Company>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Company {
    pub nome: String,
    pub cnpj: Option<String>,
    pub comprovacao: String,
}

/// The rule of the search, which is the same whether or not the company exists.
fn rule() -> String {
    format!(
        "A busca por nome só encontra empresas pagas por pelo menos {MIN_DEPUTIES} deputados diferentes em uma \
         legislatura, em meses consolidados, e sem CPF no nome. As outras só são encontradas pelo CNPJ completo. \
         Não encontrar não quer dizer que a empresa não recebeu."
    )
}

pub async fn find(input: FindSuppliers) -> Result<Answer<FoundSuppliers>> {
    let context = Context::current().await?;
    let text = input.nome_ou_cnpj.trim();
    let (count, companies) = match supplier::read_cnpj(text) {
        Some(cnpj) => match supplier::find(&context.version, &cnpj).await? {
            Some(found) => (1, vec![(found.cnpj, found.name)]),
            None => (0, Vec::new()),
        },
        None => {
            let letters = text.chars().filter(|char| char.is_alphabetic()).count();
            if letters < MIN_LETTERS || text.chars().count() > MAX_CHARACTERS {
                return question(format!(
                    "Use de {MIN_LETTERS} letras a {MAX_CHARACTERS} caracteres do nome, ou o CNPJ completo. {}",
                    rule()
                ));
            }
            let found = by_name(supplier::searchable(&context.version).await?, text);

            (
                found.len(),
                found
                    .into_iter()
                    .take(MAX_FOUND)
                    .map(|company| (company.cnpj, company.name))
                    .collect(),
            )
        }
    };

    let mut warnings = vec!["Receber da cota não indica irregularidade.".to_owned()];
    if count == 0 {
        warnings.push(rule());
    } else if count > companies.len() {
        warnings.push(format!(
            "São as {MAX_FOUND} primeiras. Escreva mais do nome para achar as outras."
        ));
    }
    let companies: Vec<_> = companies
        .into_iter()
        .map(|(cnpj, name)| Company {
            nome: supplier_name(&name, None),
            comprovacao: context.site.absolute(&supplier::path(&cnpj)),
            cnpj: company(readable(&cnpj)),
        })
        .collect();
    let answer = FoundSuppliers {
        encontrados: count,
        empresas: companies,
    };

    Ok(context.answer(answer, None, warnings, Vec::new()))
}

/// The names that start with the text come first, and then the ones that more deputies paid.
fn by_name(companies: Vec<Searchable>, text: &str) -> Vec<Searchable> {
    let (search, start) = (NameSearch::new(text), plain(text));
    let mut found: Vec<_> = companies
        .into_iter()
        .filter(|company| search.matches(&company.name))
        .collect();
    found.sort_by_cached_key(|company| {
        let name = plain(&company.name);

        (
            !name.starts_with(&start),
            std::cmp::Reverse(company.deputies),
            name,
            company.cnpj.clone(),
        )
    });

    found
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SupplierInPeriod {
    #[schemars(description = "CNPJ completo, com ou sem pontuação")]
    pub cnpj: String,
    #[schemars(
        description = "Ano, como 2025, ou legislatura, como 57. Sem ele, usa a última legislatura em que a empresa recebeu"
    )]
    pub periodo: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SupplierUse {
    pub nome: String,
    pub cnpj: Option<String>,
    pub outros_nomes: Vec<String>,
    /// Missing when nothing was received in settled months.
    pub total_recebido: Option<Amount>,
    pub deputados_que_pagaram: usize,
    /// When there is only one.
    pub unico_tipo_de_despesa: Option<String>,
    pub quem_mais_pagou: Vec<Payer>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Payer {
    pub id: i32,
    pub nome: String,
    pub partido: String,
    pub estado: String,
    pub total: Amount,
    pub parte_do_total: Option<String>,
    pub comprovacao: String,
}

pub async fn supplier(input: SupplierInPeriod) -> Result<Answer<SupplierUse>> {
    let context = Context::current().await?;
    let Some(cnpj) = supplier::read_cnpj(&input.cnpj) else {
        return question(
            "O CNPJ precisa estar completo, com 14 caracteres. Para achar pelo nome, use buscar_fornecedores.",
        );
    };
    let Some(found) = supplier::find(&context.version, &cnpj).await? else {
        return question("Nenhum deputado do site pagou a uma empresa com esse CNPJ. Confira os números.");
    };
    let default = found.default_period(&context.version).await?;
    let asked = context.asked(input.periodo.as_deref(), (None, None), default)?;
    let months = context.settled(asked)?;
    let period = asked.span.period();
    let page = supplier::build(&context.version, found, (period, default), 1).await?;

    let mut warnings = vec!["Receber da cota não indica irregularidade.".to_owned()];
    if page.received.is_none() {
        warnings.push("A empresa não recebeu em meses consolidados desse período.".into());
    }
    let proof = context.proof(
        "Página do fornecedor",
        &format!("{}?periodo={period}", supplier::path(&cnpj)),
    );
    let answer = SupplierUse {
        nome: supplier_name(&page.name, None),
        cnpj: company(page.cnpj),
        outros_nomes: page
            .other_names
            .into_iter()
            .filter(|name| !name.contains("***"))
            .collect(),
        deputados_que_pagaram: page.received.as_ref().map_or(0, |received| received.deputies),
        unico_tipo_de_despesa: page
            .received
            .as_ref()
            .and_then(|received| received.only_category)
            .map(Into::into),
        total_recebido: page.received.map(|received| received.used_cents.into()),
        quem_mais_pagou: page
            .payers
            .into_iter()
            .take(TOP_PAYERS)
            .map(|payer| Payer {
                id: payer.id,
                nome: payer.name,
                partido: payer.party,
                estado: payer.state.into(),
                total: payer.used_cents.into(),
                parte_do_total: payer.share.map(percent),
                comprovacao: context.site.absolute(&payer.expenses_url),
            })
            .collect(),
    };

    Ok(context.answer(answer, Some(months), warnings, vec![proof]))
}

//! What the MCP server offers. Each description also says what the tool doesn't answer, so that an AI
//! doesn't look for it there.

use std::any::Any;
use std::sync::LazyLock;

use rmcp::handler::server::tool::{schema_for_input, schema_for_output};
use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::services::questions::deputies::{
    CompareDeputies, Comparison, Expenses, ExpensesOfDeputy, FindDeputies, FoundDeputies, Use, UseOfDeputy,
};
use crate::services::questions::methodology::{ExplainSubject, Explanation};
use crate::services::questions::rankings::{AddEveryone, Everyone, RankDeputies, Ranked};
use crate::services::questions::suppliers::{FindSuppliers, FoundSuppliers, SupplierInPeriod, SupplierUse};
use crate::services::questions::{Answer, Problem, Result, deputies, methodology, rankings, suppliers};

static TOOLS: LazyLock<Vec<Tool>> = LazyLock::new(|| {
    vec![
        tool::<FindDeputies, FoundDeputies>(
            "buscar_deputados",
            "Buscar deputados",
            "Encontra deputados federais que exerceram o cargo desde fevereiro de 2023, pelo nome, e dá o identificador \
             que as outras ferramentas pedem. Não encontra senadores, deputados estaduais nem quem só exerceu o cargo \
             antes disso, e não traz valores.",
        ),
        tool::<RankDeputies, Ranked>(
            "ranking",
            "Ranking de deputados",
            "Compara quanto os deputados usaram da cota parlamentar em um ano, em uma legislatura ou em um intervalo de \
             meses, no total ou em um tipo de despesa. Responde quem usou mais ou menos. Não avalia o mandato, não \
             compara partidos nem estados entre si e não inclui salário, verba de gabinete nem emendas.",
        ),
        tool::<UseOfDeputy, Use>(
            "uso_do_deputado",
            "Uso de um deputado",
            "Mostra quanto um deputado usou da cota em um período: total, percentual da cota-base, média por mês, \
             posição, tipos de despesa e principais fornecedores. Não diz se o uso foi correto e não lista cada nota, \
             que está em despesas_do_deputado.",
        ),
        tool::<CompareDeputies, Comparison>(
            "comparar_deputados",
            "Comparar deputados",
            "Põe lado a lado os números de 2 ou 3 deputados no mesmo período. Não diz quem é melhor. Para mais pessoas, \
             use ranking.",
        ),
        tool::<ExpensesOfDeputy, Expenses>(
            "despesas_do_deputado",
            "Despesas de um deputado",
            "Lista as despesas de um deputado, da mais nova para a mais antiga, com o fornecedor e o link da nota na \
             Câmara. Não procura texto dentro das notas e não mostra nomes de passageiros nem de pessoas físicas. Para \
             somar, use uso_do_deputado.",
        ),
        tool::<AddEveryone, Everyone>(
            "total_geral",
            "Total de todos os deputados",
            "Soma o que todos os deputados usaram da cota em um período, com a divisão por tipo de despesa. Não soma só \
             um partido ou estado e não inclui as despesas das lideranças partidárias.",
        ),
        tool::<FindSuppliers, FoundSuppliers>(
            "buscar_fornecedores",
            "Buscar fornecedores",
            "Encontra empresas que receberam da cota. Pelo nome, só as pagas por pelo menos 20 deputados diferentes em \
             uma legislatura. As outras, só pelo CNPJ completo. Não encontra pessoas físicas e não traz valores, que \
             estão em fornecedor.",
        ),
        tool::<SupplierInPeriod, SupplierUse>(
            "fornecedor",
            "Quanto um fornecedor recebeu",
            "Mostra quanto uma empresa recebeu da cota em um ano ou legislatura, e quem mais pagou. Não aceita intervalo \
             de meses, não compara empresas e não tem outros contratos públicos dela.",
        ),
        tool::<ExplainSubject, Explanation>(
            "metodologia",
            "Como as contas são feitas",
            "Explica as regras do site: o que é a cota, como o percentual é calculado, quem entra no ranking e de onde \
             vêm os dados. Não responde perguntas sobre pessoas ou valores.",
        ),
    ]
});

pub fn all() -> Vec<Tool> {
    TOOLS.clone()
}

pub fn names() -> Vec<&'static str> {
    TOOLS.iter().map(|tool| tool.name.as_ref()).collect()
}

pub fn exists(name: &str) -> bool {
    TOOLS.iter().any(|tool| tool.name == name)
}

pub async fn call(name: &str, arguments: JsonObject) -> Result<Value> {
    match name {
        "buscar_deputados" => run(arguments, deputies::find).await,
        "ranking" => run(arguments, rankings::rank).await,
        "uso_do_deputado" => run(arguments, deputies::use_of_deputy).await,
        "comparar_deputados" => run(arguments, deputies::compare).await,
        "despesas_do_deputado" => run(arguments, deputies::expenses_of_deputy).await,
        "total_geral" => run(arguments, rankings::total).await,
        "buscar_fornecedores" => run(arguments, suppliers::find).await,
        "fornecedor" => run(arguments, suppliers::supplier).await,
        "metodologia" => run(arguments, methodology::explain).await,
        _ => Err(laravel::Error::msg("a listed tool has no question").into()),
    }
}

fn tool<Input: JsonSchema + Any, Output: JsonSchema + Any>(
    name: &'static str,
    title: &'static str,
    description: &'static str,
) -> Tool {
    let input = schema_for_input::<Input>().expect("the input of a tool is an object");
    let mut annotations = ToolAnnotations::with_title(title).read_only(true);
    // The data are the ones of the site, and asking twice changes nothing...
    annotations = annotations.destructive(false).idempotent(true).open_world(false);

    Tool::new(name, description, input)
        .with_title(title)
        .with_raw_output_schema(schema_for_output::<Answer<Output>>())
        .with_annotations(annotations)
}

async fn run<Input: DeserializeOwned, Output: Serialize>(
    arguments: JsonObject,
    question: impl AsyncFnOnce(Input) -> Result<Answer<Output>>,
) -> Result<Value> {
    let input = serde_json::from_value(Value::Object(arguments))
        .map_err(|error| Problem::Question(format!("Entrada inválida: {}.", in_portuguese(&error.to_string()))))?;
    let answer = question(input).await?;

    Ok(serde_json::to_value(answer).map_err(laravel::Error::from)?)
}

/// The parser explains itself in English and repeats what it was given, so only what it expected is
/// kept.
fn in_portuguese(error: &str) -> String {
    let expected = error.rsplit_once("expected ").map_or("", |(_, expected)| expected);
    let expected = expected
        .strip_prefix("one of ")
        .unwrap_or(expected)
        .replace(" or ", " ou ");

    if error.starts_with("unknown field") {
        format!("há um campo que não existe. Os campos são {expected}")
    } else if let Some(field) = error.strip_prefix("missing field ") {
        format!("falta o campo {field}")
    } else if error.starts_with("invalid value") {
        "há um número fora do limite".into()
    } else {
        let expected = match expected.as_str() {
            "a string" => "um texto",
            "a sequence" => "uma lista",
            _ => "um número inteiro",
        };

        format!("há um campo com o tipo errado. O certo é {expected}")
    }
}

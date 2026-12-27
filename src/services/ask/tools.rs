//! The tools the AI chooses from. They only describe a question: none of them runs anything.
//!
//! The schemas are written by hand because the API refuses some of what `schemars` writes, such as
//! limits of length. The required fields come first: the model can't go back to one it skipped.

use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::services::questions::methodology::SUBJECTS;
use crate::services::site::filters::{DIRECTIONS, EXPENSE_FILTERS, MEASURES};
use crate::services::site::states::STATES;

pub const MISSING: [&str; 4] = ["assunto", "nomes", "nomes_demais", "periodo"];
pub const REFUSALS: [&str; 5] = ["julgamento", "grupo", "dados_pessoais", "genero", "outro_assunto"];

pub static TOOLS: LazyLock<Value> = LazyLock::new(|| {
    json!([
        tool(
            "ranking",
            "Compara os deputados entre si e mostra quem usou mais ou menos a cota, no total ou em um tipo de despesa. \
             Serve para quem mais gastou, quem menos usou, maiores gastos, quem passou de 100% e ranking, também dentro \
             de um estado ou partido. Não serve para somar um grupo nem para comparar partidos ou estados.",
            &[],
            json!({
                "periodo": period(), "de": first_month(), "ate": last_month(),
                "medida": {
                    "type": "string",
                    "enum": MEASURES.map(|(code, ..)| code),
                    "description": "percentual da cota-base, total em reais ou media por mês. Vazio se nada indicar"
                },
                "sentido": {
                    "type": "string",
                    "enum": DIRECTIONS.map(|(code, ..)| code),
                    "description": "maior para quem mais usou, menor para quem menos usou"
                },
                "despesa": expense(),
                "uf": {
                    "type": "string",
                    "enum": STATES.map(|(code, ..)| code),
                    "description": "Só os deputados deste estado"
                },
                "partido": {"type": "string", "description": "Só os deputados deste partido, pela sigla da lista"}
            }),
        ),
        tool(
            "deputado",
            "Mostra os números de uma pessoa: total, percentual, posição, partido, tipos de despesa, fornecedores e \
             notas. Serve para qualquer pergunta sobre a cota de um deputado citado pelo nome, ou só o nome dele. Não \
             serve para julgar a pessoa nem para o que não é da cota.",
            &["nome"],
            json!({
                "nome": {"type": "string", "description": "O nome como está na pergunta, sem título"},
                "periodo": period(), "de": first_month(), "ate": last_month(), "despesa": expense()
            }),
        ),
        tool(
            "comparar",
            "Põe lado a lado duas ou três pessoas citadas pelo nome. Serve também para quem gastou mais entre elas. Com \
             um nome só, ou com quatro ou mais, use falta_informacao.",
            &["nomes"],
            json!({
                "nomes": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "Os dois ou três nomes, na ordem da pergunta, sem título"
                },
                "periodo": period(), "de": first_month(), "ate": last_month(), "despesa": expense()
            }),
        ),
        tool(
            "total",
            "Soma o que todos os deputados juntos usaram, com a divisão por tipo de despesa. Serve para quanto a Câmara \
             gastou e para com o que os deputados mais gastam. Não serve para a soma de um partido ou de um estado.",
            &[],
            json!({"periodo": period(), "de": first_month(), "ate": last_month(), "despesa": expense()}),
        ),
        tool(
            "fornecedor",
            "Mostra quanto uma empresa recebeu da cota e quem mais pagou a ela. Serve para perguntas sobre uma empresa \
             citada pelo nome ou pelo CNPJ. Para os fornecedores de um deputado, use deputado.",
            &["fornecedor"],
            json!({
                "fornecedor": {"type": "string", "description": "O nome ou o CNPJ como está na pergunta"},
                "periodo": period(), "de": first_month(), "ate": last_month()
            }),
        ),
        tool(
            "explicar",
            "Explica as regras do site, sem falar de uma pessoa. cota: o que ela é e o que paga. conta: como o \
             percentual é calculado. acima-de-100: por que alguém passa de 100%. fontes: de onde vêm os dados. cota-base: por que o valor muda conforme o estado. consolidados: por que os meses \
             recentes não aparecem. quem-entra: quem está no ranking. correcao: como avisar de um erro. privacidade: o \
             que o site guarda. negativo: meses com valor negativo. fornecedores: quem recebe e por que há nomes \
             ocultos. limites: o que o site não faz.",
            &["assunto"],
            json!({"assunto": {"type": "string", "enum": SUBJECTS.map(|(subject, _)| subject)}}),
        ),
        tool(
            "falta_informacao",
            "Usada quando não dá para saber o que consultar. assunto: a pergunta depende de uma anterior que não existe, \
             ou não diz sobre o que é. nomes: quer comparar, mas falta um nome. nomes_demais: quatro nomes ou mais. \
             periodo: o período é citado, mas não dá para saber qual é.",
            &["o_que"],
            json!({"o_que": {"type": "string", "enum": MISSING}}),
        ),
        tool(
            "nao_responde",
            "Usada quando o site não responde a esse tipo de pergunta, mesmo que ela cite um deputado. Veja os motivos \
             nas instruções.",
            &["motivo"],
            json!({"motivo": {"type": "string", "enum": REFUSALS}}),
        ),
    ])
});

fn tool(name: &str, description: &str, required: &[&str], properties: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "strict": true,
        "input_schema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        }
    })
}

fn period() -> Value {
    json!({"type": "string", "description": "Ano, como 2025, ou legislatura, como 57"})
}

fn first_month() -> Value {
    json!({"type": "string", "description": "Primeiro mês, como 2025-03, junto com ate"})
}

fn last_month() -> Value {
    json!({"type": "string", "description": "Último mês, como 2025-07, junto com de"})
}

fn expense() -> Value {
    json!({
        "type": "string",
        "enum": EXPENSE_FILTERS.map(|filter| filter.code),
        "description": "Só este tipo de despesa"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::ask::interpretation::Interpretation;

    /// What the API refuses in a strict tool, or takes without obeying.
    const REFUSED: [&str; 9] = [
        "minLength",
        "maxLength",
        "minItems",
        "maxItems",
        "minimum",
        "maximum",
        "$schema",
        "title",
        "format",
    ];

    fn tools() -> &'static Vec<Value> {
        TOOLS.as_array().unwrap()
    }

    #[test]
    fn the_schemas_are_inside_the_limits_of_the_strict_mode() {
        let mut optional = 0;
        for tool in tools() {
            let schema = &tool["input_schema"];
            let required = schema["required"].as_array().unwrap();
            let properties = schema["properties"].as_object().unwrap();

            assert_eq!(tool["strict"], true);
            assert_eq!(schema["additionalProperties"], false);
            optional += properties.len() - required.len();
            // Written in the order of the schema, or one of them could be lost...
            for (name, property) in required.iter().zip(properties.keys()) {
                assert_eq!(name, property);
            }
        }
        let text = TOOLS.to_string();

        assert_eq!(tools().len(), 8);
        assert_eq!(optional, 23);
        assert!(!text.contains("anyOf") && !text.contains("null"));
        for keyword in REFUSED {
            assert!(!text.contains(&format!("\"{keyword}\":")), "{keyword}");
        }
    }

    #[test]
    fn every_field_of_a_tool_is_one_that_the_code_reads() {
        for tool in tools() {
            let name = tool["name"].as_str().unwrap();
            let input: serde_json::Map<_, _> = tool["input_schema"]["properties"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(field, property)| {
                    let value = if property["type"] == "array" {
                        json!(["a"])
                    } else {
                        json!("a")
                    };

                    (field.clone(), value)
                })
                .collect();

            assert!(
                Interpretation::from_call(name, Value::Object(input)).is_some(),
                "{name}"
            );
        }
    }
}

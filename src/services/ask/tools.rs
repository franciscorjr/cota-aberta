//! The tools the AI chooses from. They only describe a question: none of them runs anything.
//!
//! The schemas are written by hand because the API refuses some of what `schemars` writes, such as
//! limits of length. Every field is required: the model writes them in this order, and can't go back to
//! an optional one that it skipped.

use std::sync::LazyLock;

use serde_json::{Value, json};

use super::interpretation::NOTHING;
use crate::services::questions::methodology::SUBJECTS;
use crate::services::site::filters::{DIRECTIONS, EXPENSE_FILTERS, MEASURES};
use crate::services::site::states::STATES;

pub const MISSING: [&str; 4] = ["assunto", "nomes", "nomes_demais", "periodo"];
pub const REFUSALS: [&str; 5] = ["julgamento", "grupo", "dados_pessoais", "genero", "outro_assunto"];

pub static TOOLS: LazyLock<Value> = LazyLock::new(|| {
    json!([
        tool(
            "ranking",
            "Compara os deputados entre si e os põe em ordem de uso da cota, no geral ou em um tipo de despesa. Serve \
             para achar os primeiros ou os últimos da lista, ou os que passaram da cota-base, também dentro de um estado \
             ou partido. Nunca com o nome de uma pessoa. Não serve para somar um grupo nem para comparar partidos ou estados.",
            json!({
                "periodo": period(), "de": first_month(), "ate": last_month(),
                "medida": optional(
                    &MEASURES.map(|(code, ..)| code),
                    "percentual da cota-base, total em reais ou media por mês. nenhum, se nada indicar",
                ),
                "sentido": optional(
                    &DIRECTIONS.map(|(code, ..)| code),
                    "maior: começa pelo uso mais alto. menor: começa pelo mais baixo. nenhum, se nada indicar",
                ),
                "despesa": expense(),
                "uf": optional(
                    &STATES.map(|(code, ..)| code),
                    "Só os deputados deste estado. nenhum, sem estado",
                ),
                "partido": {
                    "type": "string",
                    "description": "Só os deputados deste partido, pela sigla da lista. nenhum, sem partido"
                }
            }),
        ),
        tool(
            "deputado",
            "Mostra os números de uma pessoa: total, percentual, posição, partido, tipos de despesa, fornecedores e \
             notas. Serve para qualquer pergunta sobre a cota de um deputado citado pelo nome, ou só o nome dele, inclusive o percentual, o limite e as empresas que ele pagou. Não \
             serve para julgar a pessoa nem para o que não é da cota.",
            json!({
                "nome": {"type": "string", "description": "O nome como está na pergunta, sem título"},
                "periodo": period(), "de": first_month(), "ate": last_month(), "despesa": expense()
            }),
        ),
        tool(
            "comparar",
            "Põe lado a lado duas ou três pessoas citadas pelo nome, nunca partidos ou estados. Serve também para saber qual delas usou mais. Com \
             um nome só, ou com quatro ou mais, use falta_informacao.",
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
            "Soma o que todos os deputados juntos usaram, com a divisão por tipo de despesa, ou em um tipo só. Serve para a \
             soma da Câmara inteira e para o peso de cada tipo de despesa. Não serve para a soma de um partido ou de um \
             estado.",
            json!({"periodo": period(), "de": first_month(), "ate": last_month(), "despesa": expense()}),
        ),
        tool(
            "fornecedor",
            "Mostra quanto uma empresa recebeu da cota e os deputados que pagaram. Serve para perguntas sobre uma empresa \
             citada pelo nome ou pelo CNPJ. Para os fornecedores de um deputado, use deputado.",
            json!({
                "fornecedor": {"type": "string", "description": "O nome ou o CNPJ como está na pergunta"},
                "periodo": period(), "de": first_month(), "ate": last_month()
            }),
        ),
        tool(
            "explicar",
            "Explica as regras do site, sem falar de uma pessoa. cota: definição e despesas que ela cobre. conta: \
             cálculo do percentual. acima-de-100: uso maior que a cota-base. fontes: origem dos dados. cota-base: \
             diferença de valor entre os estados. consolidados: prazo das notas e meses que ainda não contam. quem-entra: \
             critério para participar do ranking. correcao: contato para corrigir um dado. privacidade: o que o site \
             guarda de quem visita. negativo: créditos e totais abaixo de zero. fornecedores: empresas e pessoas pagas, e \
             nomes ocultos. limites: o que o próprio site não \
             faz.",
            json!({"assunto": {"type": "string", "enum": SUBJECTS.map(|(subject, _)| subject)}}),
        ),
        tool(
            "falta_informacao",
            "Usada só quando não dá para saber o que consultar. assunto: a pergunta depende de uma anterior que não existe, \
             ou não diz sobre o que é. nomes: quer comparar, mas falta um nome. nomes_demais: quatro nomes ou mais. \
             periodo: o período é citado, mas não dá para saber qual é.",
            json!({"o_que": {"type": "string", "enum": MISSING}}),
        ),
        tool(
            "nao_responde",
            "Usada quando o site não responde a esse tipo de pergunta, mesmo que ela cite um deputado. Veja os motivos \
             nas instruções.",
            json!({"motivo": {"type": "string", "enum": REFUSALS}}),
        ),
    ])
});

fn tool(name: &str, description: &str, properties: Value) -> Value {
    let required: Vec<_> = properties
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.keys().cloned())
        .collect();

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

/// One of these values, or the one that stands for none of them.
fn optional(codes: &[&str], description: &str) -> Value {
    let codes: Vec<_> = codes.iter().copied().chain([NOTHING]).collect();

    json!({"type": "string", "enum": codes, "description": description})
}

fn period() -> Value {
    json!({
        "type": "string",
        "description": "Ano, com quatro dígitos, ou o número da legislatura. nenhum, sem período ou com meses"
    })
}

fn first_month() -> Value {
    json!({"type": "string", "description": "Primeiro mês, no formato AAAA-MM, junto com ate. nenhum, sem meses"})
}

fn last_month() -> Value {
    json!({"type": "string", "description": "Último mês, no formato AAAA-MM, junto com de. nenhum, sem meses"})
}

fn expense() -> Value {
    optional(
        &EXPENSE_FILTERS.map(|filter| filter.code),
        "Só este tipo de despesa. nenhum, sem tipo",
    )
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
        for tool in tools() {
            let schema = &tool["input_schema"];
            let properties = schema["properties"].as_object().unwrap();
            let fields: Vec<_> = properties.keys().collect();

            assert_eq!(tool["strict"], true);
            assert_eq!(schema["additionalProperties"], false);
            // An optional field could be skipped, and the model can't go back to it...
            assert_eq!(schema["required"], json!(fields));
            // Nor two types in one field, which are also limited.
            assert!(properties.values().all(|property| property["type"].is_string()));
        }
        let text = TOOLS.to_string();

        assert_eq!(tools().len(), 8);
        assert!(!text.contains("anyOf") && !text.contains("null"));
        for keyword in REFUSED {
            assert!(!text.contains(&format!("\"{keyword}\":")), "{keyword}");
        }
    }

    #[test]
    fn every_filter_can_be_nothing() {
        for tool in tools() {
            let properties = tool["input_schema"]["properties"].as_object().unwrap();
            for (name, property) in properties {
                let is_filter = !["nome", "nomes", "fornecedor", "assunto", "o_que", "motivo"].contains(&name.as_str());
                let options = property["enum"].as_array();

                assert!(
                    options.is_none_or(|options| options.contains(&json!(NOTHING)) == is_filter),
                    "{name}"
                );
            }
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

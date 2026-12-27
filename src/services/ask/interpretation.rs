//! What a question asks for, as the AI or the browser says it. Nothing here is trusted before
//! [`super::validation`] checks it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The field that tells the interpretations apart, whose values are the names of the tools.
const TOOL: &str = "ferramenta";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ferramenta", rename_all = "snake_case")]
pub enum Interpretation {
    Ranking(Ranking),
    Deputado(Deputy),
    Comparar(Comparison),
    Total(Total),
    Fornecedor(Supplier),
    Explicar(Explanation),
    FaltaInformacao(Missing),
    NaoResponde(Refusal),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ranking {
    pub periodo: Option<String>,
    pub de: Option<String>,
    pub ate: Option<String>,
    pub medida: Option<String>,
    pub sentido: Option<String>,
    pub despesa: Option<String>,
    pub uf: Option<String>,
    pub partido: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deputy {
    pub nome: String,
    /// Who was already chosen. Only the browser sends it, never the AI.
    #[serde(default)]
    pub id: Option<i32>,
    #[serde(default)]
    pub periodo: Option<String>,
    #[serde(default)]
    pub de: Option<String>,
    #[serde(default)]
    pub ate: Option<String>,
    #[serde(default)]
    pub despesa: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub nomes: Vec<String>,
    /// In the order of the names, for the ones already chosen. Only the browser sends them.
    #[serde(default)]
    pub ids: Vec<Option<i32>>,
    #[serde(default)]
    pub periodo: Option<String>,
    #[serde(default)]
    pub de: Option<String>,
    #[serde(default)]
    pub ate: Option<String>,
    #[serde(default)]
    pub despesa: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Total {
    pub periodo: Option<String>,
    pub de: Option<String>,
    pub ate: Option<String>,
    pub despesa: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Supplier {
    /// The name or the CNPJ.
    pub fornecedor: String,
    #[serde(default)]
    pub periodo: Option<String>,
    /// The site has no months of a supplier. They are read only to say so.
    #[serde(default)]
    pub de: Option<String>,
    #[serde(default)]
    pub ate: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explanation {
    pub assunto: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Missing {
    pub o_que: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    pub motivo: String,
}

impl Interpretation {
    /// The call of a tool, or `None` when it isn't exactly what the tool takes. The API promises that
    /// it always is, but the site doesn't depend on it.
    pub fn from_call(tool: &str, input: Value) -> Option<Self> {
        let Value::Object(mut fields) = input else {
            return None;
        };
        // An identifier of the AI would be made up...
        if [TOOL, "id", "ids"].iter().any(|name| fields.contains_key(*name)) {
            return None;
        }
        fields.insert(TOOL.into(), tool.into());

        serde_json::from_value(Value::Object(fields)).ok()
    }

    /// The name of its tool.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Ranking(_) => "ranking",
            Self::Deputado(_) => "deputado",
            Self::Comparar(_) => "comparar",
            Self::Total(_) => "total",
            Self::Fornecedor(_) => "fornecedor",
            Self::Explicar(_) => "explicar",
            Self::FaltaInformacao(_) => "falta_informacao",
            Self::NaoResponde(_) => "nao_responde",
        }
    }

    /// What the AI reads of the question before: only what the tools take, without the empty fields.
    pub fn for_the_ai(&self) -> String {
        let mut fields = match serde_json::to_value(self) {
            Ok(Value::Object(fields)) => fields,
            _ => Map::new(),
        };
        fields.retain(|name, value| !value.is_null() && name != "id" && name != "ids");

        Value::Object(fields).to_string()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_tool_becomes_its_interpretation() {
        for (tool, input) in [
            ("ranking", json!({"periodo": "2025", "uf": "AM"})),
            ("deputado", json!({"nome": "Marina Exemplo"})),
            (
                "comparar",
                json!({"nomes": ["Marina", "João"], "de": "2025-01", "ate": "2025-02"}),
            ),
            ("total", json!({})),
            ("fornecedor", json!({"fornecedor": "LATAM", "periodo": "57"})),
            ("explicar", json!({"assunto": "cota"})),
            ("falta_informacao", json!({"o_que": "periodo"})),
            ("nao_responde", json!({"motivo": "grupo"})),
        ] {
            let interpretation = Interpretation::from_call(tool, input.clone()).expect(tool);

            assert_eq!(interpretation.kind(), tool);
            let mut read: Value = serde_json::from_str(&interpretation.for_the_ai()).unwrap();
            assert_eq!(read.as_object_mut().unwrap().remove(TOOL), Some(tool.into()));
            assert_eq!(read, input);
        }
    }

    #[test]
    fn a_call_that_is_not_exactly_a_tool_is_dropped() {
        for (tool, input) in [
            ("outra", json!({})),
            ("ranking", json!({"quantidade": 3})),
            ("ranking", json!({"periodo": 2025})),
            ("ranking", json!([])),
            ("total", json!({"ferramenta": "ranking"})),
            ("deputado", json!({})),
            ("deputado", json!({"nome": "Marina", "id": 1})),
            ("comparar", json!({"nomes": ["Marina"], "ids": [1]})),
            ("explicar", json!({"assunto": null})),
        ] {
            assert_eq!(Interpretation::from_call(tool, input.clone()), None, "{tool} {input}");
        }
    }

    #[test]
    fn the_ai_never_reads_an_identifier() {
        let interpretation = Interpretation::Deputado(Deputy {
            nome: "Marina".into(),
            id: Some(204_379),
            ..Deputy::default()
        });

        assert_eq!(
            interpretation.for_the_ai(),
            r#"{"ferramenta":"deputado","nome":"Marina"}"#
        );
    }
}

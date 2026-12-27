//! What the visitor sees. Every text is the site's own: none comes from the AI.

use serde::Serialize;

use super::interpretation::Interpretation;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Numbers, or a rule of the site.
    Answer,
    /// A question back, a refusal or an explanation of why there is no number.
    #[default]
    Message,
    NotUnderstood,
    /// The question had personal data and wasn't sent. The page doesn't repeat it.
    Unsent,
    /// The visitor asked too much in a short time.
    Limited,
    Unavailable,
}

impl Kind {
    /// How the record of the questions calls it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Answer => "answer",
            Self::Message => "message",
            Self::NotUnderstood => "not_understood",
            Self::Unsent => "unsent",
            Self::Limited => "limited",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub kind: Kind,
    /// What was really looked up, such as `passagens aéreas, 2025, maior total`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub understood: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    pub texts: Vec<String>,
    pub rows: Vec<Row>,
    pub parts: Vec<Part>,
    pub choices: Vec<Suggestion>,
    pub notes: Vec<String>,
    /// The pages of the site that show the same.
    pub links: Vec<Link>,
    pub suggestions: Vec<Suggestion>,
    /// What the browser sends with the next question. Missing when there is no result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpretation: Option<Interpretation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<usize>,
    pub name: String,
    pub url: String,
    /// Such as `PEX, Goiás`.
    pub detail: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub name: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// A question that is already interpreted, so it doesn't use the AI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub question: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub interpretation: Interpretation,
}

const RANKING: &str = "/ranking";

impl Reply {
    pub fn message(text: impl Into<String>) -> Self {
        Self {
            texts: vec![text.into()],
            ..Self::default()
        }
    }

    pub fn unsent() -> Self {
        Self {
            kind: Kind::Unsent,
            ..Self::message(
                "Ela parecia ter um dado pessoal, como CPF, telefone ou e-mail. Tire esse dado e pergunte de novo.",
            )
        }
    }

    pub fn limited() -> Self {
        Self {
            kind: Kind::Limited,
            ..Self::message(
                "Você fez muitas perguntas em pouco tempo. Tente de novo mais tarde. A busca e o ranking continuam funcionando.",
            )
        }
        .with_ranking()
    }

    pub fn unavailable() -> Self {
        Self {
            kind: Kind::Unavailable,
            ..Self::message("As perguntas estão indisponíveis agora. A busca e o ranking continuam funcionando.")
        }
        .with_ranking()
    }

    pub fn not_understood(examples: Vec<Suggestion>) -> Self {
        Self {
            kind: Kind::NotUnderstood,
            suggestions: examples,
            ..Self::message(
                "Não entendi a pergunta. Tente dizer um nome, um período ou um tipo de despesa. Por exemplo:",
            )
        }
    }

    pub fn missing(what: &str) -> Self {
        Self::message(match what {
            "nomes" => "Quem você quer comparar? Escreva dois ou três nomes.",
            "nomes_demais" => "Dá para comparar até três deputados por vez.",
            "periodo" => "De qual período? Por exemplo: 2025, ou de março a julho de 2025.",
            _ => "Sobre o que é a pergunta? Diga um nome, um período ou um tipo de despesa.",
        })
    }

    /// Never repeats who was named, or what of.
    pub fn refusal(reason: &str) -> Self {
        match reason {
            "julgamento" => Self::message(
                "O site mostra quanto cada deputado usou da cota, mas não avalia pessoas nem diz se uma despesa é legal. Usar mais não indica irregularidade.",
            ),
            "grupo" => Self::message(
                "Não comparamos partidos nem estados. Você pode ver os deputados de um estado ou partido no ranking.",
            )
            .with_ranking(),
            "dados_pessoais" => Self::message("Não mostramos dados pessoais, como CPF ou nome de passageiros."),
            "genero" => Self::message("Não temos essa informação nos dados que usamos."),
            _ => Self::message(
                "Só respondemos sobre a cota parlamentar dos deputados federais, a partir de fevereiro de 2023.",
            ),
        }
    }

    /// The same for a page without a conversation, where nothing can go on from it.
    pub fn alone(self) -> Self {
        Self {
            suggestions: match self.kind {
                Kind::NotUnderstood => self.suggestions,
                _ => Vec::new(),
            },
            interpretation: None,
            ..self
        }
    }

    fn with_ranking(mut self) -> Self {
        self.links.push(Link {
            label: "Abrir o ranking".into(),
            url: RANKING.into(),
        });

        self
    }
}

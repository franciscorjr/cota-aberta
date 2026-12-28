//! The rules of the site, in the words of the methodology page.

use cota_core::card::OVER_QUOTA;
use cota_core::period::SETTLED_AFTER_DAYS;
use cota_core::ranking::MIN_EXERCISE_DAYS;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config::ask::Mode;

use super::{Answer, Context, Result, question};
use crate::services::site::sharing::Site;

const METHODOLOGY: &str = include_str!("../../../resources/methodology.json");

/// Each subject, and the part of the page it is in. An entry with the name of the subject answers it
/// alone, and otherwise the whole part does.
pub const SUBJECTS: [(&str, &str); 12] = [
    ("cota", "conta"),
    ("conta", "conta"),
    ("acima-de-100", "casos"),
    ("fontes", "fontes"),
    ("cota-base", "cota-base"),
    ("consolidados", "numeros"),
    ("quem-entra", "ranking"),
    ("correcao", "correcao"),
    ("privacidade", "privacidade"),
    ("negativo", "casos"),
    ("fornecedores", "casos"),
    ("limites", "limites"),
];

#[derive(Debug, Deserialize)]
struct Section {
    id: String,
    title: String,
    entries: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    topic: Option<String>,
    term: Option<String>,
    text: String,
    url: Option<String>,
    /// Only while the site answers questions.
    #[serde(default)]
    asks: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExplainSubject {
    #[schemars(
        description = "cota: o que ela paga. conta: como o percentual é calculado. limites: o que o site não faz",
        extend("enum" = [
            "cota", "conta", "acima-de-100", "fontes", "cota-base", "consolidados", "quem-entra", "correcao",
            "privacidade", "negativo", "fornecedores", "limites"
        ])
    )]
    pub assunto: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Explanation {
    pub titulo: String,
    pub textos: Vec<String>,
}

pub async fn explain(input: ExplainSubject) -> Result<Answer<Explanation>> {
    let context = Context::current().await?;
    let subject = input.assunto.trim();
    let Some((_, id)) = SUBJECTS.iter().find(|(name, _)| *name == subject) else {
        return question(format!(
            "Assunto desconhecido. Use um destes: {}.",
            SUBJECTS.map(|(name, _)| name).join(", ")
        ));
    };
    let section = sections()?
        .into_iter()
        .find(|section| section.id == *id)
        .ok_or_else(|| laravel::Error::msg(format!("the methodology has no part {id}")))?;
    let proof = context.proof("Metodologia", &format!("/metodologia#{id}"));

    Ok(context.answer(
        explanation(section, subject, Mode::current(), &Site::current().name),
        None,
        Vec::new(),
        vec![proof],
    ))
}

fn sections() -> laravel::Result<Vec<Section>> {
    Ok(serde_json::from_str(METHODOLOGY)?)
}

fn explanation(section: Section, subject: &str, mode: Mode, site: &str) -> Explanation {
    let alone = section
        .entries
        .iter()
        .any(|entry| entry.topic.as_deref() == Some(subject));

    Explanation {
        titulo: section.title,
        textos: section
            .entries
            .into_iter()
            .filter(|entry| mode.answers() || !entry.asks)
            .filter(|entry| !alone || entry.topic.as_deref() == Some(subject))
            .map(|entry| {
                let text = fill(&entry.text, site);
                let text = match entry.term {
                    Some(term) => format!("{term}: {text}"),
                    None => text,
                };

                match entry.url {
                    Some(url) => format!("{text}: {url}"),
                    None => text,
                }
            })
            .collect(),
    }
}

/// The page fills in the same name and numbers.
fn fill(text: &str, site: &str) -> String {
    text.replace("{siteName}", site)
        .replace("{settledAfterDays}", &SETTLED_AFTER_DAYS.to_string())
        .replace("{minExerciseDays}", &MIN_EXERCISE_DAYS.to_string())
        .replace("{overQuota}", OVER_QUOTA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_subject_has_a_text_without_blanks() {
        for (subject, id) in SUBJECTS {
            let section = sections()
                .unwrap()
                .into_iter()
                .find(|section| section.id == id)
                .unwrap();
            let explanation = explanation(section, subject, Mode::On, "Site Inventado");

            assert!(!explanation.textos.is_empty(), "{subject}");
            assert!(
                explanation.textos.iter().all(|text| !text.contains(['{', '}'])),
                "{subject}"
            );
        }
    }

    #[test]
    fn a_subject_with_its_own_text_gives_only_it() {
        let casos = sections()
            .unwrap()
            .into_iter()
            .find(|section| section.id == "casos")
            .unwrap();
        let explanation = explanation(casos, "acima-de-100", Mode::Off, "Site Inventado");

        assert_eq!(explanation.textos, [format!("Uso acima de 100%: {OVER_QUOTA}")]);
    }
}

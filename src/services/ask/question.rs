//! The question as the visitor wrote it, which is never stored, logged or repeated.

use std::fmt;

use super::names::words;
use super::personal_data::has_personal_data;

pub const MIN_CHARACTERS: usize = 2;
pub const MAX_CHARACTERS: usize = 300;

/// A question that can go to the AI.
#[derive(Clone)]
pub struct Question(String);

/// Why a question isn't sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsent {
    /// Too short or too long.
    Length,
    PersonalData,
}

impl Question {
    pub fn read(text: &str) -> Result<Self, Unsent> {
        let text = text.trim();
        if !(MIN_CHARACTERS..=MAX_CHARACTERS).contains(&text.chars().count()) {
            return Err(Unsent::Length);
        }
        if has_personal_data(text) {
            return Err(Unsent::PersonalData);
        }

        Ok(Self(text.into()))
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    /// Whether it has a word for a percentage, also in the plural or in its other spellings.
    pub fn asks_for_share(&self) -> bool {
        const STARTS: [&str; 5] = ["percentua", "porcentua", "porcentage", "percentage", "porcento"];
        let words = words(&self.0);

        self.0.contains('%')
            || words.windows(2).any(|pair| pair == ["por", "cento"])
            || words
                .iter()
                .any(|word| STARTS.iter().any(|start| word.starts_with(start)))
    }
}

impl fmt::Debug for Question {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Question(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_has_from_2_to_300_characters() {
        assert_eq!(Question::read("  é? ").unwrap().text(), "é?");
        assert!(Question::read(&"ã".repeat(300)).is_ok());
        for text in ["", " a ", &"ã".repeat(301)] {
            assert_eq!(Question::read(text).unwrap_err(), Unsent::Length);
        }
    }

    #[test]
    fn a_question_with_personal_data_is_not_one() {
        assert_eq!(
            Question::read("o CPF 123.456.789-09 é de quem?").unwrap_err(),
            Unsent::PersonalData
        );
    }

    #[test]
    fn a_question_may_ask_for_a_percentage() {
        for text in [
            "maior percentual",
            "os PERCENTUAIS",
            "que porcentagem usou",
            "quantos por cento?",
            "quantos por  Cento",
            "passou de 50%",
        ] {
            assert!(Question::read(text).unwrap().asks_for_share(), "{text}");
        }
        for text in [
            "quem mais gastou",
            "cento e dez por mês",
            "por centos",
            "quem passou do limite",
        ] {
            assert!(!Question::read(text).unwrap().asks_for_share(), "{text}");
        }
    }

    #[test]
    fn a_question_is_never_shown_by_debug() {
        assert_eq!(
            format!("{:?}", Question::read("texto secreto").unwrap()),
            "Question(***)"
        );
    }
}

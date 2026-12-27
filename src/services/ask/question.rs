//! The question as the visitor wrote it, which is never stored, logged or repeated.

use std::fmt;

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
    fn a_question_is_never_shown_by_debug() {
        assert_eq!(
            format!("{:?}", Question::read("texto secreto").unwrap()),
            "Question(***)"
        );
    }
}

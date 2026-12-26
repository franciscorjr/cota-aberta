//! Finds deputies by name, state or party.

use std::collections::HashSet;

use super::people::{Listed, plain};
use super::states::{self, STATES};

/// How many deputies a search of the pages shows.
pub const MAX_FOUND: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub struct Found<'a> {
    pub count: usize,
    /// The first ones. The names that start with the text come before the others.
    pub deputies: Vec<&'a Listed>,
}

/// A word that is the abbreviation of a state or of a party only finds it whole. Otherwise, "pa" would
/// also find everyone whose name merely has these letters.
enum Word<'a> {
    Abbreviation(&'a str),
    Part(&'a str),
}

pub fn find<'a>(everyone: &'a [Listed], text: &str, limit: usize) -> Found<'a> {
    let text = plain(text);
    let parties: HashSet<String> = everyone.iter().map(|deputy| plain(&deputy.party)).collect();
    let is_abbreviation =
        |word: &str| parties.contains(word) || STATES.iter().any(|(code, ..)| code.eq_ignore_ascii_case(word));
    let words: Vec<_> = text
        .split('-')
        .filter(|word| !word.is_empty())
        .map(|word| {
            if is_abbreviation(word) {
                Word::Abbreviation(word)
            } else {
                Word::Part(word)
            }
        })
        .collect();
    if words.is_empty() {
        return Found {
            count: 0,
            deputies: Vec::new(),
        };
    }

    let mut found: Vec<_> = everyone
        .iter()
        .map(|deputy| (plain(&deputy.name), deputy))
        .filter(|(name, deputy)| words.iter().all(|word| word.matches(name, deputy)))
        .collect();
    found.sort_by(|(left, one), (right, other)| {
        (!left.starts_with(&text), left, one.id).cmp(&(!right.starts_with(&text), right, other.id))
    });

    Found {
        count: found.len(),
        deputies: found.into_iter().take(limit).map(|(_, deputy)| deputy).collect(),
    }
}

impl Word<'_> {
    fn matches(&self, name: &str, deputy: &Listed) -> bool {
        match self {
            Self::Abbreviation(word) => {
                deputy.state.eq_ignore_ascii_case(word)
                    || plain(&deputy.party) == *word
                    || name.split('-').any(|part| part == *word)
            }
            Self::Part(word) => {
                name.contains(word) || states::name(&deputy.state).is_some_and(|state| plain(state).contains(word))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everyone() -> Vec<Listed> {
        [
            ("Alice Quimera", "SP", "PEX"),
            ("Natália Inventada", "AL", "PFI"),
            ("Zé Al Quimera", "RJ", "PFI"),
            ("Maria Inventada", "SP", "PEX"),
            ("Ana Maria Fictícia", "SP", "PFI"),
            ("Maria Quimera", "AL", "PEX"),
            ("Apex Fictício", "PA", "UNIÃO"),
            ("Bruno d'Ávila", "PB", "PEX"),
        ]
        .into_iter()
        .zip(1..)
        .map(|((name, state, party), id)| Listed {
            id,
            name: name.into(),
            state: state.into(),
            party: party.into(),
        })
        .collect()
    }

    fn names(text: &str) -> Vec<String> {
        let everyone = everyone();

        find(&everyone, text, MAX_FOUND)
            .deputies
            .iter()
            .map(|deputy| deputy.name.clone())
            .collect()
    }

    #[test]
    fn an_abbreviation_is_only_found_whole() {
        assert_eq!(names("al"), ["Maria Quimera", "Natália Inventada", "Zé Al Quimera"]);
        assert_eq!(names("AL"), names("al"));
        // "Apex" has the letters of the party, but isn't in it.
        assert_eq!(
            names("pex"),
            ["Alice Quimera", "Bruno d'Ávila", "Maria Inventada", "Maria Quimera"]
        );
        assert_eq!(names("uniao"), ["Apex Fictício"]);
    }

    #[test]
    fn a_longer_word_is_part_of_the_name_again() {
        assert_eq!(names("ali"), ["Alice Quimera", "Natália Inventada"]);
        assert_eq!(names("ale"), [""; 0]);
    }

    #[test]
    fn every_word_must_be_found() {
        assert_eq!(names("sp maria"), ["Ana Maria Fictícia", "Maria Inventada"]);
        assert_eq!(names("maria pfi"), ["Ana Maria Fictícia"]);
        assert_eq!(names("são paulo quimera"), ["Alice Quimera"]);
        assert_eq!(names("maria ninguém"), [""; 0]);
    }

    #[test]
    fn a_state_is_found_by_part_of_its_name() {
        assert_eq!(names("alago"), ["Maria Quimera", "Natália Inventada"]);
        assert_eq!(names("PARÁ"), ["Apex Fictício", "Bruno d'Ávila"]);
    }

    #[test]
    fn names_that_start_with_the_text_come_first() {
        assert_eq!(names("maria")[..2], ["Maria Inventada", "Maria Quimera"]);
        assert_eq!(names("maria")[2], "Ana Maria Fictícia");
        assert_eq!(names("d'avila"), names("d avila"));
    }

    #[test]
    fn only_eight_are_shown() {
        let mut everyone = everyone();
        everyone.extend(everyone.clone());
        let found = find(&everyone, "in", MAX_FOUND);

        assert_eq!((found.count, found.deputies.len()), (4, 4));
        let found = find(&everyone, "a", MAX_FOUND);
        assert_eq!((found.count, found.deputies.len()), (16, 8));
        assert_eq!(find(&everyone, "!?", MAX_FOUND).count, 0);
    }
}

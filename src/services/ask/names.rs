//! Finds who a name in a question belongs to. Unlike the search of the pages, it only looks at names,
//! and never in the middle of a word: "Ana" isn't "Luciana".

use crate::services::site::people::plain;

/// How many options an answer shows.
pub const MAX_CHOICES: usize = 5;

#[derive(Debug, PartialEq, Eq)]
pub enum Found<T> {
    None,
    One(T),
    /// Up to [`MAX_CHOICES`], in the given order.
    Several(Vec<T>),
    TooMany(Vec<T>),
}

/// The words of a text, without accents, capitals or punctuation.
pub fn words(text: &str) -> Vec<String> {
    let text: String = text
        .chars()
        .filter(|char| !matches!(char, '\u{300}'..='\u{36f}'))
        .collect();

    text.split(|char: char| !char.is_alphanumeric())
        .map(plain)
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whoever has all of the words. Only when nobody does, whoever has words that start with them.
pub fn find<T: Clone>(all: &[T], text: &str, name: impl Fn(&T) -> &str) -> Found<T> {
    let wanted = words(text);
    if wanted.is_empty() {
        return Found::None;
    }
    let names: Vec<_> = all.iter().map(|item| (words(name(item)), item)).collect();
    let matching = |is_same: fn(&str, &str) -> bool| -> Vec<_> {
        names
            .iter()
            .filter(|(words, _)| {
                wanted
                    .iter()
                    .all(|wanted| words.iter().any(|word| is_same(word, wanted)))
            })
            .collect()
    };
    let mut found = matching(|word, wanted| word == wanted);
    if found.is_empty() {
        found = matching(|word, wanted| word.starts_with(wanted));
    }
    let exact: Vec<_> = found.iter().filter(|(words, _)| *words == wanted).collect();

    match (found.as_slice(), exact.as_slice()) {
        ([], _) => Found::None,
        ([(_, one)], _) | (_, [(_, one)]) => Found::One((*one).clone()),
        _ => {
            let is_too_many = found.len() > MAX_CHOICES;
            let found = found.into_iter().map(|(_, item)| (*item).clone()).collect();

            if is_too_many {
                Found::TooMany(found)
            } else {
                Found::Several(found)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEOPLE: [&str; 9] = [
        "Ana Exemplo",
        "Luciana Amostra",
        "Mariana d'Ávila",
        "João da Amostra",
        "João Fictício",
        "Joana Modelo",
        "José Modelo",
        "José Modelo Filho",
        "Ana Exemplo Prado",
    ];

    fn search(text: &str) -> Found<&'static str> {
        find(&PEOPLE, text, |name| name)
    }

    #[test]
    fn a_name_is_never_found_in_the_middle_of_a_word() {
        assert_eq!(search("ana"), Found::Several(vec!["Ana Exemplo", "Ana Exemplo Prado"]));
        assert_eq!(search("ciana"), Found::None);
        assert_eq!(search("Mostra"), Found::None);
    }

    #[test]
    fn whole_words_come_before_the_ones_that_only_start_the_same() {
        // "Joana" also starts with it, but there are people called exactly that.
        assert_eq!(search("joão"), Found::Several(vec!["João da Amostra", "João Fictício"]));
        assert_eq!(
            search("jo"),
            Found::Several(vec![
                "João da Amostra",
                "João Fictício",
                "Joana Modelo",
                "José Modelo",
                "José Modelo Filho"
            ])
        );
        assert_eq!(search("luci"), Found::One("Luciana Amostra"));
    }

    #[test]
    fn accents_capitals_order_and_punctuation_do_not_matter() {
        for text in [
            "JOAO AMOSTRA",
            "amostra, joão",
            "joa\u{303}o da amostra",
            "João-Amostra",
        ] {
            assert_eq!(search(text), Found::One("João da Amostra"), "{text}");
        }
        assert_eq!(search("mariana d avila"), Found::One("Mariana d'Ávila"));
    }

    #[test]
    fn every_word_is_needed() {
        assert_eq!(search("Ana Ninguém"), Found::None);
        assert_eq!(search("João Modelo"), Found::None);
        assert_eq!(search("?!"), Found::None);
    }

    #[test]
    fn a_whole_name_is_chosen_among_several() {
        assert_eq!(search("josé modelo"), Found::One("José Modelo"));
        assert_eq!(search("Ana Exemplo"), Found::One("Ana Exemplo"));
        let twins = ["Ana Exemplo", "Ana Exemplo", "Ana Exemplo Prado"];
        assert_eq!(find(&twins, "ana exemplo", |name| name), Found::Several(twins.to_vec()));
    }

    #[test]
    fn more_than_five_are_only_counted() {
        let people: Vec<_> = (0..6).map(|number| format!("Ana {number}")).collect();

        assert_eq!(find(&people, "ana", String::as_str), Found::TooMany(people.clone()));
    }
}

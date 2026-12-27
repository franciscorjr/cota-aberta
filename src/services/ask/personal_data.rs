//! Finds a CPF, a phone number or an e-mail address, so that a question with one is never sent.
//!
//! In doubt between two readings, a number is taken as personal data, unless it is something that a
//! question about expenses has: a CNPJ, a year, a date or an amount of money.

use std::ops::Range;

use cota_core::privacy::is_valid_cpf;

const CPF_DIGITS: usize = 11;
const CNPJ_DIGITS: usize = 14;
/// The longest run of separators inside of a number, as in `(92) 9`.
const MAX_SEPARATOR: usize = 3;

pub fn has_personal_data(text: &str) -> bool {
    let text = clean(text);

    has_email(&text) || runs(&text).iter().any(|run| run.is_personal())
}

/// Common digits in place of the wide ones, and without the characters nobody sees.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|char| !matches!(char, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'))
        .map(|char| match char {
            '\u{ff10}'..='\u{ff19}' => {
                char::from_digit(char as u32 - 0xff10, 10).expect("the range has the ten digits")
            }
            '\u{ff20}' => '@',
            char => char,
        })
        .collect()
}

/// Something before the `@`, and an address with a dot after it, even with a space around it.
fn has_email(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        let (before, after) = (&text[..at], text[at + 1..].trim_start());
        let domain = after.split(char::is_whitespace).next().unwrap_or_default();

        before.trim_end().ends_with(|char: char| char.is_alphanumeric())
            && domain
                .split_once('.')
                .is_some_and(|(name, end)| !name.is_empty() && end.starts_with(char::is_alphanumeric))
    })
}

/// Digits that are close enough to be a single number.
struct Run<'a> {
    text: &'a str,
    groups: Vec<Range<usize>>,
}

fn runs(text: &str) -> Vec<Run<'_>> {
    let mut groups: Vec<Range<usize>> = Vec::new();
    for (index, _) in text.char_indices().filter(|(_, char)| char.is_ascii_digit()) {
        match groups.last_mut() {
            Some(group) if group.end == index => group.end += 1,
            _ => groups.push(index..index + 1),
        }
    }

    let mut runs: Vec<Run<'_>> = Vec::new();
    for group in groups {
        match runs.last_mut() {
            Some(run) if run.continues(&group) => run.groups.push(group),
            _ => runs.push(Run {
                text,
                groups: vec![group],
            }),
        }
    }

    runs
}

impl Run<'_> {
    fn continues(&self, group: &Range<usize>) -> bool {
        let between = &self.text[self.groups[self.groups.len() - 1].end..group.start];

        between.chars().count() <= MAX_SEPARATOR
            && between
                .chars()
                .all(|char| char.is_whitespace() || (char.is_ascii_punctuation() && char != '$') || is_dash(char))
    }

    fn is_personal(&self) -> bool {
        // What is left on each side of a CNPJ is read alone...
        if let Some(cnpj) = self.cnpj() {
            return [&self.groups[..cnpj.start], &self.groups[cnpj.end..]]
                .into_iter()
                .any(|groups| {
                    Run {
                        text: self.text,
                        groups: groups.to_vec(),
                    }
                    .is_personal()
                });
        }
        if self.groups.is_empty() || self.is_money() {
            return false;
        }

        self.has_cpf() || self.has_phone()
    }

    fn digits(&self, groups: &[Range<usize>]) -> String {
        groups.iter().map(|group| &self.text[group.clone()]).collect()
    }

    fn separator(&self, before: usize) -> &str {
        &self.text[self.groups[before].end..self.groups[before + 1].start]
    }

    /// The groups of a CNPJ. One with the wrong check digits may hide a CPF, so it only counts when no
    /// part of it is one.
    fn cnpj(&self) -> Option<Range<usize>> {
        (0..self.groups.len()).find_map(|start| {
            let lengths: Vec<_> = self.groups[start..].iter().map(Range::len).collect();
            let format = [&[14][..], &[2, 3, 3, 4, 2], &[8, 4, 2], &[3, 3, 3, 4, 1], &[12, 2]]
                .into_iter()
                .find(|format| lengths.starts_with(format))?;
            let groups = start..start + format.len();
            let digits = self.digits(&self.groups[groups.clone()]);

            (is_valid_cnpj(&digits) || !hides_cpf(&digits)).then_some(groups)
        })
    }

    /// An amount in reais, as `R$ 1.234.567,89`, or any number with cents that isn't a CPF.
    fn is_money(&self) -> bool {
        let digits = self.digits(&self.groups);
        let is_cpf = is_valid_cpf(&digits);
        let last = self.groups.len() - 1;
        let has_cents = last > 0 && self.separator(last - 1) == "," && self.groups[last].len() <= 2;
        let whole = if has_cents { last } else { last + 1 };
        let is_grouped = (1..whole).all(|index| self.separator(index - 1) == "." && self.groups[index].len() == 3)
            && (whole == 1 || self.groups[0].len() <= 3);
        let has_symbol = self.text[..self.groups[0].start].trim_end().ends_with("R$");

        is_grouped && ((has_symbol && !(is_cpf && self.groups.len() == 1)) || (has_cents && !is_cpf))
    }

    fn has_cpf(&self) -> bool {
        let is_written_as_cpf = (0..self.groups.len()).any(|start| {
            let mut length = 0;

            self.groups[start..]
                .iter()
                .map(|group| {
                    length += group.len();
                    length
                })
                .take_while(|length| matches!(*length, 3 | 6 | 9 | CPF_DIGITS))
                .any(|length| length == CPF_DIGITS)
        });
        // Years and dates one after the other could have the right digits by chance...
        let has_year = self.groups.iter().any(|group| is_year(&self.text[group.clone()]));

        is_written_as_cpf || (!has_year && hides_cpf(&self.digits(&self.groups)))
    }

    fn has_phone(&self) -> bool {
        let alone = self
            .groups
            .iter()
            .any(|group| is_whole_phone(&self.text[group.clone()]));
        let in_two = (1..self.groups.len()).any(|index| {
            let start = &self.text[self.groups[index - 1].clone()];
            let end = &self.text[self.groups[index].clone()];
            let is_joined = self.separator(index - 1).chars().count() <= 1;

            is_joined
                && end.len() == 4
                && match start.len() {
                    4 => {
                        matches!(start.as_bytes()[0], b'2'..=b'9')
                            && !(is_year(start) && (is_year(end) || self.separator(index - 1) == " "))
                    }
                    5 => start.starts_with('9'),
                    // With the area code, and perhaps the one of the country...
                    6 | 7 | 9 => true,
                    _ => false,
                }
        });
        let with_area = (1..self.groups.len()).any(|index| {
            let number = &self.text[self.groups[index].clone()];

            self.groups[index - 1].len() == 2 && number.len() == 8 && is_local(number)
        });
        let in_three = self.groups.windows(3).enumerate().any(|(index, groups)| {
            groups.iter().all(|group| group.len() == 3)
                && self.text[groups[0].clone()].starts_with('9')
                && self.separator(index) != "."
        });

        alone || in_two || with_area || in_three
    }
}

fn is_dash(char: char) -> bool {
    matches!(char, '\u{2010}'..='\u{2015}' | '\u{2212}')
}

fn is_year(digits: &str) -> bool {
    digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20"))
}

/// A number without any punctuation. Round ones are amounts, such as `50000000`.
fn is_whole_phone(digits: &str) -> bool {
    match digits.len() {
        8 => is_local(digits),
        9 => digits.starts_with('9') && !is_round(digits),
        10 | 11 => !is_round(digits),
        12 | 13 => digits.starts_with("55"),
        _ => false,
    }
}

fn is_local(digits: &str) -> bool {
    let is_day =
        is_year(&digits[..4]) && ("01"..="12").contains(&&digits[4..6]) && ("01"..="31").contains(&&digits[6..]);

    matches!(digits.as_bytes()[0], b'2'..=b'9') && !is_round(digits) && !is_day
}

fn is_round(digits: &str) -> bool {
    digits.ends_with("000")
}

/// Whether any 11 digits in a row are a valid CPF.
fn hides_cpf(digits: &str) -> bool {
    (0..=digits.len().saturating_sub(CPF_DIGITS))
        .filter_map(|start| digits.get(start..start + CPF_DIGITS))
        .any(is_valid_cpf)
}

fn is_valid_cnpj(digits: &str) -> bool {
    let digits: Vec<u32> = digits.chars().filter_map(|char| char.to_digit(10)).collect();

    digits.len() == CNPJ_DIGITS
        && [12, 13].into_iter().all(|position| {
            let sum: u32 = digits[..position]
                .iter()
                .rev()
                .zip((2..=9).cycle())
                .map(|(digit, weight)| digit * weight)
                .sum();

            (sum * 10 % 11) % 10 == digits[position]
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_data_are_found_in_any_format() {
        for text in [
            "cpf 123.456.789-09",
            "cpf 12345678909",
            "123 456 789 09",
            "123.456.789/09",
            "123,456,789,09",
            "123456789-09",
            "1 2 3 4 5 6 7 8 9 0 9",
            "１２３.４５６.７８９-０９",
            "123.456\u{200b}.789-09",
            // With wrong check digits it can be a typing mistake...
            "111.222.333-44",
            "11122233344",
            // Inside of a larger number...
            "1234567890912",
            "0012345678909",
            "123.456.789-091",
            "12345678909000",
            "02.012.862/0001-60 123.456.789-09",
            "R$ 12345678909",
            "ligue 99999-9999",
            "999999999",
            "(92) 99999-9999",
            "92 9 9999-9999",
            "92999999999",
            "+55 92 99999-9999",
            "5592999999999",
            "92999999-9999",
            "3215-5000",
            "3215 5000",
            "(61) 32155001",
            "6132155001",
            "999 999 999",
            "fulana@example.com",
            "fulana @ example.com.br",
            "FULANA.X+1@EXAMPLE.COM",
            "fulana＠example.com",
        ] {
            assert!(has_personal_data(text), "{text}");
        }
    }

    #[test]
    fn what_a_question_about_expenses_has_is_let_through() {
        for text in [
            "",
            "quem mais gastou?",
            "CNPJ 02.012.862/0001-60 recebeu quanto em 2024?",
            "02012862000160",
            "02012862/0001-60",
            "02 012 862 0001 60",
            // The Chamber has companies with wrong check digits.
            "11.222.333/0001-80",
            "12.ABC.345/01DE-35",
            "02.012.862/0001-60 em 2024 e 2025",
            "2023, 2024 e 2025",
            "2023 2024 2025",
            "2023/2024/2025/2026",
            "2024-2025",
            "de 2025-03 a 2025-07",
            "01/03/2025 a 31/07/2025",
            "01/03/2025-31/07/2025",
            "20250301",
            "abril/25",
            "R$ 171.676.613,90",
            "171.676.613,90",
            "R$ 1.234.567.890",
            "mais de 50000000",
            "mais de R$ 32155001",
            "R$ 32155001,10",
            "passou de 1.000.000",
            "top 10 de 513",
            "100% da cota em 2025",
            "em 2023 5000 reais",
            "@fulana",
            "a@b",
        ] {
            assert!(!has_personal_data(text), "{text}");
        }
    }
}

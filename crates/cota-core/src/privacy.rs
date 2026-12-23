use std::ops::Range;

const CPF_DIGITS: usize = 11;
const CNPJ_DIGITS: usize = 14;
/// Longest run of separators between two parts of the same document.
const MAX_SEPARATOR: usize = 3;

/// The supplier's document as it may be stored: the digits of a CNPJ, or a masked CPF. Returns
/// `None` when the text is neither.
#[must_use]
pub fn supplier_document(text: &str) -> Option<String> {
    if !text.chars().all(|char| char.is_ascii_digit() || is_separator(char)) {
        return None;
    }

    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    match digits.len() {
        CNPJ_DIGITS => Some(digits),
        CPF_DIGITS => Some(mask(&digits)),
        _ => None,
    }
}

/// Masks every sequence of 11 digits, valid CPF or not, with or without punctuation. Individual
/// companies carry their owner's CPF in the name.
#[must_use]
pub fn mask_sequences(text: &str) -> String {
    mask_where(text, |_| true)
}

/// Masks the sequences of 11 digits that are valid CPFs. Many invoice numbers also have 11 digits.
#[must_use]
pub fn mask_valid_cpfs(text: &str) -> String {
    mask_where(text, |sequence| {
        sequence.is_punctuated_as_cpf() && is_valid_cpf(&sequence.digits)
    })
}

/// Counts the sequences that [`mask_valid_cpfs`] would mask.
#[must_use]
pub fn count_valid_cpfs(text: &str) -> usize {
    find(text, |sequence| {
        sequence.is_punctuated_as_cpf() && is_valid_cpf(&sequence.digits)
    })
    .len()
}

/// Whether 11 digits carry the right CPF check digits.
#[must_use]
pub fn is_valid_cpf(digits: &str) -> bool {
    let digits: Vec<u32> = digits.chars().filter_map(|char| char.to_digit(10)).collect();
    if digits.len() != CPF_DIGITS || digits.iter().all(|digit| *digit == digits[0]) {
        return false;
    }

    [9, 10].into_iter().all(|position| {
        let sum: u32 = digits[..position]
            .iter()
            .zip((2..=position as u32 + 1).rev())
            .map(|(digit, weight)| digit * weight)
            .sum();

        sum * 10 % 11 % 10 == digits[position]
    })
}

struct Sequence {
    range: Range<usize>,
    digits: String,
    /// How many digits each part between separators has.
    parts: Vec<usize>,
}

impl Sequence {
    /// Whether separators appear only where a CPF has them, as in `123.456.789-01`.
    fn is_punctuated_as_cpf(&self) -> bool {
        self.parts
            .iter()
            .scan(0, |digits, part| {
                *digits += part;
                Some(*digits)
            })
            .all(|digits| matches!(digits, 3 | 6 | 9 | CPF_DIGITS))
    }

    /// The likeliest CPF comes first, so an overlapping sequence can't leave part of it readable.
    fn priority(&self) -> u8 {
        match (is_valid_cpf(&self.digits), self.is_punctuated_as_cpf()) {
            (true, true) => 0,
            (false, true) => 1,
            (true, false) => 2,
            (false, false) => 3,
        }
    }
}

fn mask_where(text: &str, wanted: impl Fn(&Sequence) -> bool) -> String {
    let mut masked = text.to_owned();
    for sequence in find(text, wanted).into_iter().rev() {
        masked.replace_range(sequence.range, &mask(&sequence.digits));
    }

    masked
}

/// Finds the wanted sequences of 11 digits, in order and without overlaps, outside any CNPJ.
fn find(text: &str, wanted: impl Fn(&Sequence) -> bool) -> Vec<Sequence> {
    let parts = digit_parts(text);
    let mut taken: Vec<Range<usize>> = (0..parts.len())
        .filter_map(|start| cnpj_at(text, &parts[start..]))
        .collect();

    let mut sequences: Vec<Sequence> = (0..parts.len())
        .filter_map(|start| sequence_at(text, &parts[start..]))
        .filter(wanted)
        .collect();
    sequences.sort_by_key(|sequence| (sequence.priority(), sequence.range.start));

    let mut found = Vec::new();
    for sequence in sequences {
        if taken
            .iter()
            .all(|range| range.end <= sequence.range.start || sequence.range.end <= range.start)
        {
            taken.push(sequence.range.clone());
            found.push(sequence);
        }
    }
    found.sort_by_key(|sequence| sequence.range.start);

    found
}

fn digit_parts(text: &str) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    for (index, _) in text.char_indices().filter(|(_, char)| char.is_ascii_digit()) {
        match parts.last_mut() {
            Some(part) if part.end == index => part.end += 1,
            _ => parts.push(index..index + 1),
        }
    }

    parts
}

/// A CNPJ is recognised only in its known formats, so that a CPF followed by a few other digits is
/// never mistaken for one. The Chamber also writes it as `123.456.789/0123-4`.
fn cnpj_at(text: &str, parts: &[Range<usize>]) -> Option<Range<usize>> {
    [&[14][..], &[2, 3, 3, 4, 2], &[3, 3, 3, 4, 1]]
        .into_iter()
        .find(|format| {
            parts.len() >= format.len()
                && parts.iter().zip(*format).all(|(part, digits)| part.len() == *digits)
                && parts[..format.len()].windows(2).all(|pair| are_joined(text, pair))
        })
        .map(|format| parts[0].start..parts[format.len() - 1].end)
}

fn sequence_at(text: &str, parts: &[Range<usize>]) -> Option<Sequence> {
    let mut digits = String::new();
    let mut lengths = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 && !are_joined(text, &parts[index - 1..=index]) {
            return None;
        }
        digits.push_str(&text[part.clone()]);
        lengths.push(part.len());

        if digits.len() == CPF_DIGITS {
            return Some(Sequence {
                range: parts[0].start..part.end,
                digits,
                parts: lengths,
            });
        }
        if digits.len() > CPF_DIGITS {
            return None;
        }
    }

    None
}

fn are_joined(text: &str, pair: &[Range<usize>]) -> bool {
    let between = &text[pair[0].end..pair[1].start];

    between.len() <= MAX_SEPARATOR && between.chars().all(is_separator)
}

fn is_separator(char: char) -> bool {
    matches!(char, '.' | '-' | '/' | ' ')
}

fn mask(digits: &str) -> String {
    format!("***.{}.{}-**", &digits[3..6], &digits[6..9])
}

#[cfg(test)]
mod tests {
    use super::{count_valid_cpfs, is_valid_cpf, mask_sequences, mask_valid_cpfs, supplier_document};

    // Invented: a well-known example with valid check digits, and one with invalid ones.
    const VALID: &str = "12345678909";
    const INVALID: &str = "12345678900";

    #[test]
    fn check_digits_are_verified() {
        assert!(is_valid_cpf(VALID));
        assert!(!is_valid_cpf(INVALID));
        assert!(!is_valid_cpf("11111111111"));
        assert!(!is_valid_cpf("1234567890"));
    }

    #[test]
    fn supplier_documents_keep_only_what_may_be_stored() {
        for cpf in [VALID, INVALID] {
            assert_eq!(supplier_document(cpf).as_deref(), Some("***.456.789-**"));
        }
        assert_eq!(
            supplier_document("123.456.789/09  -").as_deref(),
            Some("***.456.789-**")
        );
        assert_eq!(
            supplier_document("123.456.780/0019-5").as_deref(),
            Some("12345678000195")
        );
        assert_eq!(
            supplier_document("12.345.678/0001-95").as_deref(),
            Some("12345678000195")
        );
        for text in ["", "123", "123456789012", "1234567890A", "12ABC34501DE35"] {
            assert_eq!(supplier_document(text), None);
        }
    }

    #[test]
    fn every_sequence_in_a_supplier_name_is_masked() {
        for cpf in [
            "12345678909",
            "12345678900",
            "123.456.789-00",
            "123 456 789 00",
            "123.456.789/00",
            "123456789-00",
        ] {
            assert_eq!(
                mask_sequences(&format!("FULANO INVENTADO {cpf} ME")),
                "FULANO INVENTADO ***.456.789-** ME"
            );
        }
        assert_eq!(
            mask_sequences("A 12345678909 B 12345678900"),
            "A ***.456.789-** B ***.456.789-**"
        );
    }

    #[test]
    fn nearby_digits_never_leave_a_cpf_readable() {
        assert_eq!(mask_sequences("123.456.789-09 123"), "***.456.789-** 123");
        assert_eq!(mask_sequences("12 345 123.456.789-09"), "12 345 ***.456.789-**");
        assert_eq!(
            mask_sequences("99 123456789 12345678909"),
            "***.234.567-** ***.456.789-**"
        );
        assert_eq!(
            mask_sequences("12.345.678/0001-95 12345678909"),
            "12.345.678/0001-95 ***.456.789-**"
        );
    }

    #[test]
    fn cnpjs_and_other_numbers_are_kept() {
        for text in [
            "EMPRESA 12345678000195",
            "EMPRESA 12.345.678/0001-95",
            "EMPRESA 123.456.780/0019-5",
            "POSTO 1234567890",
            "POSTO 123456789012",
            "AÇAÍ & CIA 2025",
            "",
        ] {
            assert_eq!(mask_sequences(text), text);
            assert_eq!(mask_valid_cpfs(text), text);
        }
    }

    #[test]
    fn invoice_numbers_are_masked_only_when_they_are_cpfs() {
        assert_eq!(mask_valid_cpfs(VALID), "***.456.789-**");
        assert_eq!(mask_valid_cpfs("NF 123.456.789-09/2"), "NF ***.456.789-**/2");
        for number in [INVALID, "123.456.789-00", "1234 5678909", "012345678909"] {
            assert_eq!(mask_valid_cpfs(number), number);
        }
    }

    #[test]
    fn masked_text_has_nothing_left_to_mask() {
        let text = format!("{VALID} e 123.456.789-09");

        assert_eq!(count_valid_cpfs(&text), 2);
        assert_eq!(count_valid_cpfs(&mask_valid_cpfs(&text)), 0);
        assert_eq!(count_valid_cpfs(&mask_sequences(&text)), 0);
    }
}

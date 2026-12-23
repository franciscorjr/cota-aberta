use std::fmt;

/// The text isn't an amount the Chamber publishes. It never carries the text itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidAmount;

impl fmt::Display for InvalidAmount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid amount")
    }
}

impl std::error::Error for InvalidAmount {}

/// Reads an amount such as `-1234.5` as integer cents. An empty text is a missing amount, not zero.
pub fn parse_cents(text: &str) -> Result<Option<i64>, InvalidAmount> {
    if text.is_empty() {
        return Ok(None);
    }

    let (sign, digits) = match text.as_bytes()[0] {
        b'-' => (-1, &text[1..]),
        b'+' => (1, &text[1..]),
        _ => (1, text),
    };
    let (units, decimals) = digits.split_once('.').ok_or(InvalidAmount)?;
    if units.is_empty() || !matches!(decimals.len(), 1 | 2) {
        return Err(InvalidAmount);
    }

    let mut cents: i64 = 0;
    for byte in units.bytes().chain(decimals.bytes()) {
        if !byte.is_ascii_digit() {
            return Err(InvalidAmount);
        }
        cents = cents
            .checked_mul(10)
            .and_then(|cents| cents.checked_add(i64::from(byte - b'0')))
            .ok_or(InvalidAmount)?;
    }
    if decimals.len() == 1 {
        cents = cents.checked_mul(10).ok_or(InvalidAmount)?;
    }

    Ok(Some(sign * cents))
}

/// Writes cents as an amount with two decimals, such as `-1234.50`.
#[must_use]
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();

    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

#[cfg(test)]
mod tests {
    use super::{InvalidAmount, format_cents, parse_cents};

    #[test]
    fn cents_are_written_with_two_decimals() {
        for (cents, text) in [(-123_450, "-1234.50"), (7, "0.07"), (-7, "-0.07"), (0, "0.00")] {
            assert_eq!(format_cents(cents), text);
        }
    }

    #[test]
    fn amounts_become_integer_cents() {
        assert_eq!(parse_cents("-1234.5"), Ok(Some(-123_450)));
        assert_eq!(parse_cents("1234.56"), Ok(Some(123_456)));
        assert_eq!(parse_cents("+0.07"), Ok(Some(7)));
        assert_eq!(parse_cents("0.0"), Ok(Some(0)));
    }

    #[test]
    fn an_empty_amount_is_missing_rather_than_zero() {
        assert_eq!(parse_cents(""), Ok(None));
    }

    #[test]
    fn anything_else_is_rejected() {
        for text in [
            "1.234,50",
            "1e3",
            "1.005",
            "12",
            "12.",
            ".5",
            "-",
            "-.5",
            "--1.0",
            " 1.0",
            "1.0 ",
            "1,50",
            "R$ 1.00",
            "NaN",
            "1.0.0",
            "٣.٥",
            "99999999999999999999.00",
        ] {
            assert_eq!(parse_cents(text), Err(InvalidAmount), "{text}");
        }
    }
}

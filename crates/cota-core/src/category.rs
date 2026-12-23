/// Every expense code the specification assigns to a category.
const KNOWN_CODES: [i32; 22] = [
    1, 3, 4, 5, 8, 9, 10, 11, 12, 13, 14, 40, 119, 120, 121, 122, 123, 137, 145, 996, 998, 999,
];

/// Whether the code has a category. The Chamber may create new ones, which count as other expenses.
#[must_use]
pub fn is_known(code: i32) -> bool {
    KNOWN_CODES.contains(&code)
}

#[cfg(test)]
mod tests {
    use super::is_known;

    #[test]
    fn only_the_listed_codes_are_known() {
        assert!([1, 3, 5, 9, 120, 145, 996, 998, 999].into_iter().all(is_known));
        assert!(![0, 2, 997, 1000].into_iter().any(is_known));
    }
}

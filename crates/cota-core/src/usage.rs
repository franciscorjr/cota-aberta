/// The amount that counts towards the quota. The document's sign decides whether it adds or
/// subtracts, because the sign of the net amount changes with the form of payment.
#[must_use]
pub fn used_cents(document: i64, net: i64) -> i64 {
    document.signum() * net.abs()
}

#[cfg(test)]
mod tests {
    use super::used_cents;

    #[test]
    fn follows_the_sign_of_the_document() {
        assert_eq!(used_cents(10_000, -10_000), 10_000); // reimbursed expense
        assert_eq!(used_cents(74_210, 74_210), 74_210); // ticket issued by the Chamber
        assert_eq!(used_cents(-51_830, -51_830), -51_830); // cancelled ticket
    }

    #[test]
    fn unusual_entries_follow_the_same_rule() {
        assert_eq!(used_cents(-51_830, 51_830), -51_830);
        assert_eq!(used_cents(10_000, -7_500), 7_500); // partly disallowed
        assert_eq!(used_cents(10_000, 0), 0);
    }
}

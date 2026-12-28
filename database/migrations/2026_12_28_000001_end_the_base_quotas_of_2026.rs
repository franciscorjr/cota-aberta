use laravel::db::Transaction;

/// The Ato da Mesa 281/2026 corrects the quota for inflation in February 2027, by amounts that the
/// Chamber hasn't published yet. Without an end, the table of 2026 would go on being used.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("UPDATE base_quotas SET valid_until = '2027-01-31' WHERE valid_from = '2026-03-01' AND valid_until IS NULL")
        .update()
        .await?;

    Ok(())
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The importer creates the same index on each new table before attaching it...
    tx.query(
        "CREATE INDEX expenses_supplier_document_date_index
         ON expenses (supplier_document, year DESC, month DESC, issued_at DESC NULLS LAST)",
    )
    .statement()
    .await?;
    // Only this blocks the site's reads, so it comes at the end...
    tx.query("DROP INDEX expenses_supplier_document_index")
        .statement()
        .await?;

    Ok(())
}

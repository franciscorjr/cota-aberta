use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("missing_deputies", |table| {
            table.id();
            table.integer("deputy_id");
            table.date("last_listed_on");
            table.text("reason");
            table.timestamp("accepted_at");
            table.timestamp("returned_at").nullable();
        })
        .await?;
    // Someone who comes back and disappears again needs another check...
    tx.query("CREATE UNIQUE INDEX missing_deputies_active_unique ON missing_deputies (deputy_id) WHERE returned_at IS NULL")
        .statement()
        .await?;

    // Empty for everyone the Chamber still lists...
    tx.schema()
        .alter("deputies", |table| {
            table.date("last_listed_on").nullable();
        })
        .await
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Months that started without a base quota stay out of a version. Empty when there are none...
    tx.schema()
        .alter("snapshots", |table| {
            table.date("covered_until").nullable();
        })
        .await
}

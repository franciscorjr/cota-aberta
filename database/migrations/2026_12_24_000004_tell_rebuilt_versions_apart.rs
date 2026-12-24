use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("ingestion_runs", |table| {
            table.boolean("is_rebuild").default(false);
        })
        .await?;

    // The day a version's rules apply to used to be the one of its run, but a rebuilt version keeps the
    // day of the one it replaces...
    tx.schema()
        .alter("snapshots", |table| {
            table.date("calculated_on").nullable();
        })
        .await?;
    for statement in [
        "UPDATE snapshots SET calculated_on = started_at::date
         FROM ingestion_runs WHERE ingestion_runs.id = snapshots.run_id",
        "ALTER TABLE snapshots ALTER COLUMN calculated_on SET NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}

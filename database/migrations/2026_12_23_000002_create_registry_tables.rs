use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("registry_imports", |table| {
            table.id();
            table.string("sha256").length(64);
            table.integer("deputy_count");
            table.integer("event_count");
            table.text("archive_path");
            table.enumeration("status", ["ready", "rejected", "pruned"]);
            table.text("reason").nullable();
            table.timestamp("collected_at");
        })
        .await?;
    tx.query("CREATE UNIQUE INDEX registry_imports_ready_unique ON registry_imports (sha256) WHERE status = 'ready'")
        .statement()
        .await?;

    // Part 0 is the list of deputies, and the others are their histories...
    tx.schema()
        .create("registry_parts", |table| {
            table.foreign_id("run_id").references("ingestion_runs");
            table.integer("part");
            table.text("content");

            table.primary(["run_id", "part"]);
        })
        .await?;
    tx.schema()
        .alter("ingestion_runs", |table| {
            table.foreign_id("registry_import_id").nullable().constrained();
        })
        .await?;

    tx.schema()
        .create("deputies", |table| {
            table.foreign_id("registry_import_id").constrained();
            table.integer("deputy_id");
            table.text("name");
            table.text("photo_url").nullable();

            table.primary(["registry_import_id", "deputy_id"]);
        })
        .await?;

    tx.schema()
        .create("deputy_events", |table| {
            table.foreign_id("registry_import_id").constrained();
            table.integer("deputy_id");
            table.integer("position");
            table.date_time("occurred_at"); // As the Chamber publishes it, in Brasília's time.
            table.text("situation").nullable();
            table.text("condition").nullable();
            table.text("description").nullable();
            table.text("party");
            table.text("state");
            table.integer("legislature");

            table.primary(["registry_import_id", "deputy_id", "position"]);
        })
        .await?;

    // Two terms may start on the same day, so they are numbered...
    tx.schema()
        .create("deputy_terms", |table| {
            table.foreign_id("registry_import_id").constrained();
            table.integer("deputy_id");
            table.integer("legislature");
            table.integer("position");
            table.text("state");
            table.date("first_day");
            table.date("last_day").nullable();

            table.primary(["registry_import_id", "deputy_id", "legislature", "position"]);
        })
        .await?;

    tx.schema()
        .create("deputy_parties", |table| {
            table.foreign_id("registry_import_id").constrained();
            table.integer("deputy_id");
            table.text("party");
            table.date("first_day");
            table.date("last_day").nullable();

            table.primary(["registry_import_id", "deputy_id", "first_day"]);
        })
        .await?;

    Ok(())
}

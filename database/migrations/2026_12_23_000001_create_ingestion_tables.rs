use laravel::db::{Transaction, raw};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ingestion_runs", |table| {
            table.id();
            table.enumeration("status", ["running", "unchanged", "published", "rejected", "failed"]);
            table.timestamp("started_at");
            table.timestamp("finished_at").nullable();
            table.text("reason").nullable();
            table.jsonb("alerts").default("[]");
            table.integer("accepted_year").nullable();
            table.text("accepted_reason").nullable();
            table.string("accepted_csv_sha256").length(64).nullable();
        })
        .await?;

    // Only one run at a time...
    tx.query("CREATE UNIQUE INDEX ingestion_runs_running_unique ON ingestion_runs (status) WHERE status = 'running'")
        .statement()
        .await?;

    tx.schema()
        .create("imports", |table| {
            table.id();
            table.integer("year");
            table.string("zip_sha256").length(64);
            table.string("csv_sha256").length(64).nullable();
            table.big_integer("zip_bytes");
            table.big_integer("csv_bytes").nullable();
            table.integer("row_count").nullable();
            table.big_integer("used_cents").nullable();
            table.text("archive_path").nullable();
            table.enumeration("status", ["ready", "rejected", "pruned"]);
            table.string("rejected_rule").nullable();
            table.text("reason").nullable();
            table.timestamp("collected_at");

            table.index(["year", "status"]);
        })
        .await?;
    tx.query("CREATE UNIQUE INDEX imports_ready_unique ON imports (year, csv_sha256) WHERE status = 'ready'")
        .statement()
        .await?;

    tx.schema()
        .create("ingestion_run_imports", |table| {
            table.foreign_id("run_id").references("ingestion_runs");
            table.integer("year");
            table.foreign_id("import_id").constrained();

            table.primary(["run_id", "year"]);
        })
        .await?;

    // The primary key keeps identical entries apart, because the Chamber counts each of them...
    tx.query(
        "CREATE TABLE expenses (
            import_id bigint NOT NULL,
            row_number integer NOT NULL,
            deputy_id integer,
            holder_name text NOT NULL,
            state text NOT NULL,
            party text NOT NULL,
            year smallint NOT NULL,
            month smallint NOT NULL,
            category_code integer NOT NULL,
            category_name text NOT NULL,
            subcategory_code integer NOT NULL,
            subcategory_name text NOT NULL,
            supplier_name text NOT NULL,
            supplier_document text NOT NULL,
            document_number text NOT NULL,
            document_type smallint NOT NULL,
            issued_at timestamp,
            document_cents bigint NOT NULL,
            rejected_cents bigint,
            net_cents bigint NOT NULL,
            refunded_cents bigint,
            used_cents bigint NOT NULL,
            route text NOT NULL,
            source_document_id text,
            source_url text,
            PRIMARY KEY (import_id, row_number)
        ) PARTITION BY LIST (import_id)",
    )
    .statement()
    .await?;
    tx.schema()
        .alter("expenses", |table| {
            table.index(["deputy_id", "year", "month"]);
            table.index("supplier_document");
        })
        .await?;

    tx.schema()
        .create("snapshots", |table| {
            table.id();
            table.foreign_id("run_id").references("ingestion_runs");
            table.timestamp("published_at");
        })
        .await?;

    tx.schema()
        .create("snapshot_imports", |table| {
            table.foreign_id("snapshot_id").constrained();
            table.integer("year");
            table.foreign_id("import_id").constrained();

            table.primary(["snapshot_id", "year"]);
        })
        .await?;

    // Its only row always exists, so publishing can lock it before the first version...
    tx.schema()
        .create("current_snapshot", |table| {
            table.boolean("id").default(true).primary();
            table.foreign_id("snapshot_id").nullable().constrained();

            table.check("current_snapshot_single_row", raw!("id"));
        })
        .await?;
    tx.query("INSERT INTO current_snapshot DEFAULT VALUES").insert().await?;

    Ok(())
}

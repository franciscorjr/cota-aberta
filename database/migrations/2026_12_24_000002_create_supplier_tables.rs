use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Versions published before the suppliers existed have no number, so the next run replaces them...
    tx.schema()
        .alter("snapshots", |table| {
            table.integer("calculation").nullable();
        })
        .await?;

    tx.schema()
        .create("suppliers", |table| {
            table.foreign_id("snapshot_id").constrained();
            table.string("cnpj").length(14);
            table.text("name");
            table.jsonb("other_names");
            table.integer("other_name_count");

            table.primary(["snapshot_id", "cnpj"]);
        })
        .await?;

    tx.schema()
        .create("supplier_totals", |table| {
            table.foreign_id("snapshot_id").constrained();
            table.string("cnpj").length(14);
            table.integer("legislature");
            table.small_integer("year");
            table.integer("deputy_id");
            table.enumeration(
                "category",
                [
                    "publicity",
                    "air_travel",
                    "official_mission_travel",
                    "vehicle_rental",
                    "support_office",
                    "fuel",
                    "other",
                ],
            );
            table.big_integer("used_cents");
            table.integer("entry_count");

            table.primary(["snapshot_id", "cnpj", "legislature", "year", "deputy_id", "category"]);
        })
        .await?;

    Ok(())
}

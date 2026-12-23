use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Versions published before these columns existed have no registry...
    tx.schema()
        .alter("snapshots", |table| {
            table.foreign_id("registry_import_id").nullable().constrained();
            table.date("settled_until").nullable();
            table.string("base_quotas_sha256").length(64).nullable();
        })
        .await?;

    tx.schema()
        .create("deputy_months", |table| {
            table.foreign_id("snapshot_id").constrained();
            table.integer("deputy_id");
            table.small_integer("year");
            table.small_integer("month");
            table.small_integer("exercise_days");
            table.big_integer("base_quota_cents");
            table.big_integer("used_cents");

            table.primary(["snapshot_id", "deputy_id", "year", "month"]);
        })
        .await?;

    tx.schema()
        .create("category_months", |table| {
            table.foreign_id("snapshot_id").constrained();
            table.integer("deputy_id");
            table.small_integer("year");
            table.small_integer("month");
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

            table.primary(["snapshot_id", "deputy_id", "year", "month", "category"]);
        })
        .await?;

    Ok(())
}

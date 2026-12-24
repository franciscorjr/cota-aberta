use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("deputy_roles", |table| {
            table.foreign_id("registry_import_id").constrained();
            table.integer("deputy_id");
            table.integer("position");
            table.enumeration(
                "role",
                [
                    "leader",
                    "vice_leader",
                    "first_vice_leader",
                    "representative",
                    "chair",
                    "vice_chair",
                    "first_vice_chair",
                    "second_vice_chair",
                    "third_vice_chair",
                    "first_substitute_secretary",
                    "second_substitute_secretary",
                    "third_substitute_secretary",
                    "fourth_substitute_secretary",
                ],
            );
            // A party and a bloc may have the same name...
            table.enumeration(
                "body_type",
                [
                    "party",
                    "bloc",
                    "majority",
                    "minority",
                    "government",
                    "opposition",
                    "committee",
                    "board",
                ],
            );
            table.text("body");
            table.date("first_day");
            table.date("last_day").nullable();

            table.primary(["registry_import_id", "deputy_id", "position"]);
        })
        .await?;

    Ok(())
}

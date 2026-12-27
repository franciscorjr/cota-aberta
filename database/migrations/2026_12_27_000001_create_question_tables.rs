use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // How many questions were asked. Nothing here can tell who asked or what...
    tx.schema()
        .create("question_usage", |table| {
            table.date("day");
            table.string("tool");
            table.string("outcome");
            table.big_integer("questions").default(0);
            table.big_integer("input_tokens").default(0);
            table.big_integer("output_tokens").default(0);
            // The time the AI took, in milliseconds...
            table.big_integer("waited").default(0);

            table.primary(["day", "tool", "outcome"]);
        })
        .await?;

    // What a day (2026-12-26) or a month (2026-12) already used of the limits of the whole site. The
    // cost is in billionths of a dollar...
    tx.schema()
        .create("question_budgets", |table| {
            table.string("period").primary();
            table.big_integer("questions").default(0);
            table.big_integer("cost").default(0);
        })
        .await?;

    Ok(())
}

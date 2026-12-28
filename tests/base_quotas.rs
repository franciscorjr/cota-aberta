use std::collections::BTreeMap;

use laravel::db;
use laravel::testing::prelude::*;

/// The table of section 6 of the specification, in cents.
fn specified() -> BTreeMap<String, Vec<i64>> {
    let cents = |text: &str| -> i64 { text.replace(['.', ','], "").parse().unwrap() };

    include_str!("../docs/spec.md")
        .split("## 6. Cota-base mensal")
        .nth(1)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            match cells[..] {
                [_, state, first, second, _] if state.len() == 2 && state != "UF" => {
                    Some((state.into(), vec![cents(first), cents(second)]))
                }
                _ => None,
            }
        })
        .collect()
}

#[laravel::test]
async fn the_stored_quotas_are_the_specified_ones(app: Application) -> laravel::Result<()> {
    let rows: Vec<(String, i64)> =
        db::query!("SELECT state, monthly_cents FROM base_quotas ORDER BY state, valid_from")
            .select_as()
            .await?;
    let mut stored: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for (state, cents) in rows {
        stored.entry(state).or_default().push(cents);
    }

    assert_eq!(stored.len(), 27);
    assert_eq!(stored, specified());
    for (from, until) in [("2023-02-01", Some("2026-02-28")), ("2026-03-01", Some("2027-01-31"))] {
        app.assert_database_has(
            "base_quotas",
            json!({ "state": "GO", "valid_from": from, "valid_until": until }),
        )
        .await;
    }

    Ok(())
}

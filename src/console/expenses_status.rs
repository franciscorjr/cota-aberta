use cota_core::money::format_cents;
use laravel::console::{Console, command};

use crate::services::ingestion::{runs, snapshots};
use crate::services::registry::missing;

/// Show the published version, its imports and the last ingestion run.
#[command("expenses:status")]
pub async fn expenses_status(console: &mut Console) -> laravel::Result<()> {
    match snapshots::current().await? {
        Some(version) => {
            console.line(format!(
                "Version {}, published at {}.",
                version.id, version.published_at
            ));
            if let Some((registry, settled_until)) = version.registry_import_id.zip(version.settled_until) {
                console.line(format!(
                    "Registry import {registry}. Settled until {}.",
                    settled_until.strftime("%Y-%m")
                ));
            }
            let imports = snapshots::published_imports(version.id).await?;
            console.table(
                [
                    "Year",
                    "Import",
                    "Rows",
                    "Total used (R$)",
                    "CSV SHA-256",
                    "Collected at",
                ],
                imports.iter().map(|import| {
                    [
                        import.year.to_string(),
                        import.import_id.to_string(),
                        import.rows.to_string(),
                        format_cents(import.used_cents),
                        import.csv_sha256.clone(),
                        import.collected_at.to_string(),
                    ]
                }),
            );
        }
        None => console.line("No version has been published yet."),
    }
    for accepted in missing::accepted().await? {
        console.line(format!(
            "Deputy {} is kept without being listed since {}: {}",
            accepted.deputy_id, accepted.last_listed_on, accepted.reason
        ));
    }

    let Some(run) = runs::last().await? else {
        console.line("No ingestion run yet.");
        return Ok(());
    };
    console.new_line();
    let kind = if run.is_rebuild { ", rebuild" } else { "" };
    console.line(format!("Last run: {} ({}{kind}).", run.id, run.status.as_str()));
    console.line(format!("Started at {}.", run.started_at));
    if let Some(finished_at) = run.finished_at {
        console.line(format!("Finished at {finished_at}."));
    }
    if let Some(reason) = run.reason {
        console.line(format!("Reason: {reason}"));
    }
    if let Some((year, reason)) = run.accepted_year.zip(run.accepted_reason) {
        console.line(format!("Accepted variation of {year}: {reason}"));
    }
    for alert in run.alerts {
        console.line(format!("Alert: {alert}"));
    }

    Ok(())
}

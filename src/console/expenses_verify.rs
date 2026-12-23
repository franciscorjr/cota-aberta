use laravel::console::{Console, command};

use crate::services::ingestion::{official, snapshots};

/// Compare the published version with the Chamber's official totals.
#[command("expenses:verify")]
pub async fn expenses_verify(console: &mut Console) -> laravel::Result<u8> {
    let Some(version) = snapshots::current().await? else {
        console.error("No version has been published yet.");
        return Ok(1);
    };

    let checks = official::compare(&official::official_months()?, &official::published(&version).await?);
    console.line(format!(
        "Version {}, published at {}.",
        version.id, version.published_at
    ));
    for check in &checks {
        let result = match (check.passed, check.source_changed) {
            (true, _) => "OK",
            (false, true) => "SOURCE CHANGED",
            (false, false) => "FAILED",
        };
        console.line(format!("[{result}] {}: {}", check.name, check.detail));
    }

    if checks.iter().any(official::Check::failed) {
        console.error("The published version differs from the official totals.");
        return Ok(1);
    }
    console.success("Nothing differs from the reference files.");

    Ok(0)
}

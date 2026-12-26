use laravel::console::{Console, command};

use crate::services::ingestion::snapshots;
use crate::services::reference::{self, Outcome};
use crate::services::site::version;

/// Compare the published calculation with the Chamber's limits and the reference files.
#[command("quota:verify")]
pub async fn quota_verify(console: &mut Console) -> laravel::Result<u8> {
    let Some(version) = snapshots::current().await? else {
        console.error("No version has been published yet.");
        return Ok(1);
    };
    let Some(registry_import_id) = version.registry_import_id else {
        console.error("The published version has no registry. Run expenses:import first.");
        return Ok(1);
    };

    let published = reference::published(version.id).await?;
    let mut checks = reference::compare(
        &reference::official_limits()?,
        &reference::reference_rows()?,
        &published,
    );
    checks.extend(reference::compare_ranking(&reference::ranking_rows()?, &published));
    checks.extend(reference::compare_categories(&reference::category_rows()?, &published));
    checks.extend(reference::compare_suppliers(
        &reference::supplier_rows()?,
        &reference::published_suppliers(&version).await?,
    ));
    if let Some(version) = version::refresh().await? {
        let rows = reference::range_rows()?;
        let ranges = reference::published_ranges(&version, &rows).await?;
        checks.extend(reference::compare_ranges(&rows, &ranges));
    }
    console.line(format!(
        "Version {}, published at {}.",
        version.id, version.published_at
    ));
    for check in &checks {
        let outcome = match check.outcome {
            Outcome::Passed => "OK",
            Outcome::Warning => "WARNING",
            Outcome::Different => "DIFFERENT",
            Outcome::SourceChanged => "SOURCE CHANGED",
            Outcome::Failed => "FAILED",
        };
        console.line(format!("[{outcome}] {}", check.text));
    }
    if let Some([(fewest_on, fewest), (most_on, most)]) =
        reference::seats_range(registry_import_id, version.calculated_on).await?
    {
        console.line(format!(
            "Deputies in office by day: from {fewest} on {fewest_on} to {most} on {most_on}."
        ));
    }

    if checks.iter().any(|check| check.outcome == Outcome::Failed) {
        console.error("The base quota differs from the limits the Chamber publishes.");
        return Ok(1);
    }
    if checks.iter().all(|check| check.outcome == Outcome::Passed) {
        console.success("Nothing differs from the references.");
    } else {
        console.warn("Some differences need checking, but none is an error.");
    }

    Ok(0)
}

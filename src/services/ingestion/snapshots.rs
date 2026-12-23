use std::ops::RangeInclusive;

use cota_core::period::Date;
use laravel::db::{self, AssertSqlSafe};
use laravel::time::Timestamp;

use super::importer::{LOCK_TIMEOUT, partition_name};
use super::runs::{self, Alert, Run, RunStatus};
use super::validation::Totals;

const FIRST_YEAR: i32 = 2023;
/// Published versions whose rows stay in the database.
const KEPT_VERSIONS: i64 = 3;

#[derive(Debug, thiserror::Error)]
#[error("{0}: no validated import to publish")]
pub struct YearNotImported(pub i32);

#[derive(Debug, PartialEq, db::FromRow)]
pub struct YearImport {
    pub year: i32,
    pub import_id: i64,
}

#[derive(Debug, db::FromRow)]
pub struct Version {
    pub id: i64,
    pub published_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
pub struct PublishedImport {
    pub year: i32,
    pub import_id: i64,
    pub csv_sha256: String,
    pub rows: i32,
    pub used_cents: i64,
    pub collected_at: Timestamp,
}

/// The version on the air.
pub async fn current() -> laravel::Result<Option<Version>> {
    db::query!("SELECT id, published_at FROM snapshots WHERE id = (SELECT snapshot_id FROM current_snapshot)")
        .select_one_as()
        .await
}

pub async fn published_imports(snapshot_id: i64) -> laravel::Result<Vec<PublishedImport>> {
    db::query!(
        "SELECT chosen.year, chosen.import_id, csv_sha256, row_count AS rows, used_cents, collected_at
         FROM snapshot_imports chosen JOIN imports ON imports.id = chosen.import_id
         WHERE chosen.snapshot_id = {snapshot_id} ORDER BY chosen.year"
    )
    .select_as()
    .await
}

/// The years a version is made of.
pub fn expected_years(date: Date) -> RangeInclusive<i32> {
    FIRST_YEAR..=date.year
}

/// The current version's totals of a year, if it has that year.
pub async fn current_totals(year: i32) -> laravel::Result<Option<Totals>> {
    db::query!(
        "SELECT row_count AS rows, used_cents FROM imports
         WHERE id = (SELECT import_id FROM snapshot_imports
                     WHERE year = {year} AND snapshot_id = (SELECT snapshot_id FROM current_snapshot))"
    )
    .select_one_as()
    .await
}

/// Whether a version may go without this year: only in January, and never if it was already
/// published, so that a passing failure can't take it off the air.
pub async fn may_lack(run: &Run, year: i32) -> laravel::Result<bool> {
    Ok(run.is_new_year(year) && current_totals(year).await?.is_none())
}

/// Publishes what the run validated, unless it is what is already on the air. Rows of versions
/// that are too old are removed afterwards.
pub async fn publish(run_id: i64) -> laravel::Result<()> {
    // The queue may repeat a job that already ended...
    if !matches!(
        runs::find(run_id).await?.status,
        RunStatus::Published | RunStatus::Unchanged
    ) {
        let status = switch_version(run_id).await?;
        tracing::info!(run_id, ?status, "Ingestion run finished");
    }

    prune(run_id).await
}

async fn switch_version(run_id: i64) -> laravel::Result<RunStatus> {
    db::transaction(async |_| {
        let run = runs::lock_active(run_id).await?;
        let current: Option<i64> = db::query!("SELECT snapshot_id FROM current_snapshot FOR UPDATE")
            .select_one_as::<Option<i64>>()
            .await?
            .flatten();

        let imports: Vec<YearImport> = db::query!(
            "SELECT chosen.year, chosen.import_id FROM ingestion_run_imports chosen
             JOIN imports ON imports.id = chosen.import_id
             WHERE chosen.run_id = {run_id} AND imports.status = 'ready'
             ORDER BY chosen.year
             FOR SHARE OF imports"
        )
        .select_as()
        .await?;
        for year in expected_years(run.date()) {
            if !imports.iter().any(|import| import.year == year) && !may_lack(&run, year).await? {
                return Err(YearNotImported(year).into());
            }
        }

        let status = if imports == imports_of(current).await? {
            RunStatus::Unchanged
        } else {
            create_version(run_id, &imports).await?;
            RunStatus::Published
        };
        runs::finish(run_id, status, None).await?;

        Ok(status)
    })
    .await
}

pub async fn imports_of(snapshot_id: Option<i64>) -> laravel::Result<Vec<YearImport>> {
    db::query!("SELECT year, import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id} ORDER BY year")
        .select_as()
        .await
}

async fn create_version(run_id: i64, imports: &[YearImport]) -> laravel::Result<()> {
    let published_at = laravel::now().timestamp();
    let snapshot_id: Option<i64> =
        db::query!("INSERT INTO snapshots (run_id, published_at) VALUES ({run_id}, {published_at}) RETURNING id")
            .insert_returning_id()
            .await?;
    for YearImport { year, import_id } in imports {
        db::query!(
            "INSERT INTO snapshot_imports (snapshot_id, year, import_id) VALUES ({snapshot_id}, {year}, {import_id})"
        )
        .insert()
        .await?;
    }
    db::query!("UPDATE current_snapshot SET snapshot_id = {snapshot_id}")
        .update()
        .await?;

    Ok(())
}

/// Removes the rows of imports outside the last versions. The originals always stay archived. A
/// failure never affects the published version, and the next run tries again.
async fn prune(run_id: i64) -> laravel::Result<()> {
    let old: Vec<i64> = db::query!(
        "SELECT id FROM imports
         WHERE status = 'ready'
           AND id NOT IN (SELECT import_id FROM snapshot_imports WHERE snapshot_id IN
                             (SELECT id FROM snapshots ORDER BY id DESC LIMIT {KEPT_VERSIONS}))
           AND id NOT IN (SELECT import_id FROM ingestion_run_imports
                          JOIN ingestion_runs ON ingestion_runs.id = run_id
                          WHERE ingestion_runs.status = 'running')
         ORDER BY id"
    )
    .select_as()
    .await?;

    for import_id in old {
        if let Err(error) = remove_rows(import_id).await {
            tracing::warn!(run_id, import_id, %error, "Old expenses could not be removed");
            runs::alert(run_id, &Alert::CleanupFailed { import_id }).await?;
        }
    }

    Ok(())
}

async fn remove_rows(import_id: i64) -> laravel::Result<()> {
    db::transaction(async |tx| {
        tx.query(AssertSqlSafe(format!("SET LOCAL lock_timeout = '{LOCK_TIMEOUT}'")))
            .statement()
            .await?;
        db::query!("UPDATE imports SET status = 'pruned' WHERE id = {import_id}")
            .update()
            .await?;
        tx.query(AssertSqlSafe(format!("DROP TABLE {}", partition_name(import_id))))
            .statement()
            .await?;

        Ok(())
    })
    .await
}

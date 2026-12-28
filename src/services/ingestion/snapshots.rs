use std::ops::RangeInclusive;

use cota_core::period::Date;
use laravel::db::{self, AssertSqlSafe};
use laravel::time::Timestamp;
use laravel::time::civil;

use super::importer::{LOCK_TIMEOUT, partition_name};
use super::limits::limit_statements;
use super::runs::{self, Alert, Run, RunStatus};
use super::validation::{Content, Totals};
use crate::services::calculation::{self, BaseQuotas, Reach};
use crate::services::registry::content::{civil_date, date};
use crate::services::site::{overview, people, supplier, version};
use crate::services::suppliers;

const FIRST_YEAR: i32 = 2023;
/// Published versions whose rows stay in the database.
const KEPT_VERSIONS: i64 = 3;

/// Must grow whenever the same data would give other results, so that the next run replaces the version
/// on the air.
const CALCULATION: i32 = 1;

#[derive(Debug, thiserror::Error)]
#[error("{0}: no validated import to publish")]
pub struct YearNotImported(pub i32);

#[derive(Debug, thiserror::Error)]
#[error("no validated registry to publish")]
pub struct RegistryNotImported;

#[derive(Debug, thiserror::Error)]
#[error("there is no version with a registry to rebuild")]
pub struct NothingToRebuild;

/// What a version is made of, besides its expenses. Versions older than the registry have none.
#[derive(Debug, Default, PartialEq, db::FromRow)]
struct Basis {
    registry_import_id: Option<i64>,
    /// The first day of the last settled month, which changes as days go by.
    settled_until: Option<civil::Date>,
    /// The first day of the last month with a base quota, only while newer months wait for theirs.
    covered_until: Option<civil::Date>,
    base_quotas_sha256: Option<String>,
    calculation: Option<i32>,
}

impl Basis {
    fn new(registry_import_id: i64, quotas: &BaseQuotas, reach: Reach) -> Self {
        Self {
            registry_import_id: Some(registry_import_id),
            settled_until: reach.settled_until().map(civil_date),
            covered_until: reach
                .covered_until
                .map(|(year, month)| civil_date(Date::first_of_month(year, month))),
            base_quotas_sha256: Some(quotas.sha256.clone()),
            calculation: Some(CALCULATION),
        }
    }
}

#[derive(Debug, PartialEq, db::FromRow)]
pub struct YearImport {
    pub year: i32,
    pub import_id: i64,
}

#[derive(Debug, db::FromRow)]
pub struct Version {
    pub id: i64,
    pub published_at: Timestamp,
    pub registry_import_id: Option<i64>,
    pub settled_until: Option<civil::Date>,
    pub covered_until: Option<civil::Date>,
    /// The day its rules apply to.
    pub calculated_on: civil::Date,
}

impl Version {
    pub fn reach(&self) -> Reach {
        Reach {
            day: date(self.calculated_on),
            covered_until: self.covered_until.map(date).map(|day| (day.year, day.month)),
        }
    }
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
    db::query!(
        "SELECT id, published_at, registry_import_id, settled_until, covered_until, calculated_on FROM snapshots
         WHERE id = (SELECT snapshot_id FROM current_snapshot)"
    )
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

/// What the current version has of a year, if it has that year.
pub async fn current_content(year: i32) -> laravel::Result<Option<Content>> {
    let Some(totals) = current_totals(year).await? else {
        return Ok(None);
    };
    let types: Vec<(i32, i64)> = db::query!(
        "SELECT category_code, count(*) FROM expenses
         WHERE import_id = (SELECT import_id FROM snapshot_imports
                            WHERE year = {year} AND snapshot_id = (SELECT snapshot_id FROM current_snapshot))
         GROUP BY category_code"
    )
    .select_as()
    .await?;

    Ok(Some(Content {
        totals,
        types: types.into_iter().collect(),
    }))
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
        announce(run_id, status).await;
    }

    prune(run_id).await
}

/// Whether the version on the air was calculated by older rules.
pub async fn is_outdated() -> laravel::Result<bool> {
    let version = current().await?.ok_or(NothingToRebuild)?;
    if version.registry_import_id.is_none() {
        return Err(NothingToRebuild.into());
    }

    Ok(basis_of(Some(version.id)).await?.calculation != Some(CALCULATION))
}

/// Calculates the version on the air again, from the same imports and registry and for the same day,
/// so that no month settles without new files.
pub async fn rebuild(run_id: i64) -> laravel::Result<()> {
    db::transaction(async |_| {
        limit_statements().await?;
        runs::lock_active(run_id).await?;
        let current = lock_current().await?;
        let version = self::current().await?.ok_or(NothingToRebuild)?;
        let registry_import_id = ready_registry(version.registry_import_id).await?;
        let imports = imports_of(current).await?;
        let quotas = BaseQuotas::load().await?;

        put_on_air(
            run_id,
            &imports,
            registry_import_id,
            &quotas,
            date(version.calculated_on),
        )
        .await?;
        runs::finish(run_id, RunStatus::Published, None).await
    })
    .await?;
    announce(run_id, RunStatus::Published).await;

    prune(run_id).await
}

async fn announce(run_id: i64, status: RunStatus) {
    tracing::info!(run_id, ?status, "Ingestion run finished");
    // The version is already on the air, with or without the cache...
    if let Err(error) = update_cache(status).await {
        tracing::warn!(run_id, %error, "The cache could not be updated");
    }
}

async fn update_cache(status: RunStatus) -> laravel::Result<()> {
    let version = version::refresh().await?;
    if status == RunStatus::Published
        && let Some(version) = version
    {
        people::warm(&version).await?;
        overview::warm(&version).await?;
        supplier::searchable(&version).await?;
    }

    Ok(())
}

async fn switch_version(run_id: i64) -> laravel::Result<RunStatus> {
    db::transaction(async |_| {
        limit_statements().await?;
        let run = runs::lock_active(run_id).await?;
        let current = lock_current().await?;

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

        let registry_import_id = ready_registry(run.registry_import_id).await?;
        let quotas = BaseQuotas::load().await?;
        let reach = quotas.reach(run.date());
        let basis = Basis::new(registry_import_id, &quotas, reach);
        if let Some((year, month)) = reach.missing_from() {
            let alert = Alert::MissingBaseQuota { year, month };
            tracing::warn!(run_id, ?alert, "The newest months stay out");
            runs::alert(run_id, &alert).await?;
        }

        let status = if imports == imports_of(current).await? && basis == basis_of(current).await? {
            RunStatus::Unchanged
        } else {
            put_on_air(run_id, &imports, registry_import_id, &quotas, run.date()).await?;
            RunStatus::Published
        };
        runs::finish(run_id, status, None).await?;

        Ok(status)
    })
    .await
}

async fn lock_current() -> laravel::Result<Option<i64>> {
    Ok(db::query!("SELECT snapshot_id FROM current_snapshot FOR UPDATE")
        .select_one_as::<Option<i64>>()
        .await?
        .flatten())
}

/// Creates and calculates a version by the rules of a day, and makes it the current one.
async fn put_on_air(
    run_id: i64,
    imports: &[YearImport],
    registry_import_id: i64,
    quotas: &BaseQuotas,
    day: Date,
) -> laravel::Result<()> {
    let reach = quotas.reach(day);
    let basis = Basis::new(registry_import_id, quotas, reach);
    let snapshot_id = create_version(run_id, imports, &basis, day).await?;
    for alert in calculation::calculate(snapshot_id, registry_import_id, quotas, reach).await? {
        tracing::warn!(run_id, ?alert, "The calculation needs attention");
        runs::alert(run_id, &alert).await?;
    }
    suppliers::calculate(snapshot_id, registry_import_id, reach).await?;
    db::query!("UPDATE current_snapshot SET snapshot_id = {snapshot_id}")
        .update()
        .await?;

    Ok(())
}

pub async fn imports_of(snapshot_id: Option<i64>) -> laravel::Result<Vec<YearImport>> {
    db::query!("SELECT year, import_id FROM snapshot_imports WHERE snapshot_id = {snapshot_id} ORDER BY year")
        .select_as()
        .await
}

/// Locks a validated registry, so that it can't be removed before the version uses it.
async fn ready_registry(registry_import_id: Option<i64>) -> laravel::Result<i64> {
    db::query!("SELECT id FROM registry_imports WHERE id = {registry_import_id} AND status = 'ready' FOR SHARE")
        .select_one_as::<i64>()
        .await?
        .ok_or_else(|| RegistryNotImported.into())
}

async fn basis_of(snapshot_id: Option<i64>) -> laravel::Result<Basis> {
    let basis = db::query!(
        "SELECT registry_import_id, settled_until, covered_until, base_quotas_sha256, calculation FROM snapshots
         WHERE id = {snapshot_id}"
    )
    .select_one_as()
    .await?;

    Ok(basis.unwrap_or_default())
}

async fn create_version(run_id: i64, imports: &[YearImport], basis: &Basis, day: Date) -> laravel::Result<i64> {
    let published_at = laravel::now().timestamp();
    let calculated_on = civil_date(day);
    let snapshot_id: i64 = db::query!(
        "INSERT INTO snapshots (run_id, published_at, registry_import_id, settled_until, covered_until,
                                base_quotas_sha256, calculation, calculated_on)
         VALUES ({run_id}, {published_at}, {basis.registry_import_id}, {basis.settled_until},
                 {basis.covered_until}, {basis.base_quotas_sha256}, {basis.calculation}, {calculated_on})
         RETURNING id"
    )
    .insert_returning_id()
    .await?
    .ok_or_else(|| laravel::Error::msg("the version has no ID"))?;
    for YearImport { year, import_id } in imports {
        db::query!(
            "INSERT INTO snapshot_imports (snapshot_id, year, import_id) VALUES ({snapshot_id}, {year}, {import_id})"
        )
        .insert()
        .await?;
    }

    Ok(snapshot_id)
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
    if let Err(error) = remove_old_registries().await {
        tracing::warn!(run_id, %error, "The old registry and calculation could not be removed");
        runs::alert(run_id, &Alert::RegistryCleanupFailed).await?;
    }

    Ok(())
}

async fn remove_old_registries() -> laravel::Result<()> {
    db::transaction(async |_| {
        limit_statements().await?;
        db::query!(
            "DELETE FROM registry_parts WHERE run_id NOT IN (SELECT id FROM ingestion_runs WHERE status = 'running')"
        )
        .delete()
        .await?;
        for table in ["deputy_months", "category_months", "supplier_totals", "suppliers"] {
            db::default_connection()?
                .query(AssertSqlSafe(format!(
                    "DELETE FROM {table} WHERE snapshot_id NOT IN
                         (SELECT id FROM snapshots ORDER BY id DESC LIMIT {KEPT_VERSIONS})"
                )))
                .delete()
                .await?;
        }

        let old: Vec<i64> = db::query!(
            "UPDATE registry_imports SET status = 'pruned'
             WHERE status = 'ready'
               AND id NOT IN (SELECT registry_import_id FROM
                                 (SELECT registry_import_id FROM snapshots ORDER BY id DESC LIMIT {KEPT_VERSIONS}) kept
                              WHERE registry_import_id IS NOT NULL)
               AND id NOT IN (SELECT registry_import_id FROM ingestion_runs
                              WHERE status = 'running' AND registry_import_id IS NOT NULL)
             RETURNING id"
        )
        .select_as()
        .await?;
        for import_id in old {
            for table in [
                "deputy_roles",
                "deputy_parties",
                "deputy_terms",
                "deputy_events",
                "deputies",
            ] {
                db::default_connection()?
                    .query(AssertSqlSafe(format!(
                        "DELETE FROM {table} WHERE registry_import_id = {import_id}"
                    )))
                    .delete()
                    .await?;
            }
        }

        Ok(())
    })
    .await
}

async fn remove_rows(import_id: i64) -> laravel::Result<()> {
    db::transaction(async |tx| {
        limit_statements().await?;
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

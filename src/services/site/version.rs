use std::time::Duration;

use cota_core::timeline::{Month, Timeline};
use laravel::time::Timestamp;
use laravel::time::civil;
use laravel::time::tz::{self, TimeZone};
use laravel::{cache, context, db};
use serde::{Deserialize, Serialize};

use crate::services::registry::content::date;
use crate::services::registry::parts::FIRST_LEGISLATURE;

/// The version on the air, with the last run that checked it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub snapshot_id: i64,
    pub registry_import_id: i64,
    /// The last run that published a version or found nothing new.
    pub run_id: i64,
    /// The day of that run, in Brasília.
    pub verified_on: civil::Date,
    /// The day the version's rules apply to.
    pub calculated_on: civil::Date,
    pub settled_until: Option<civil::Date>,
}

#[derive(db::FromRow)]
struct Row {
    snapshot_id: i64,
    registry_import_id: i64,
    settled_until: Option<civil::Date>,
    calculated_at: Timestamp,
    run_id: i64,
    verified_at: Timestamp,
}

const KEY: &str = "snapshot:current";
const LIFETIME: Duration = Duration::from_secs(5 * 60);

/// The version on the air, which is the same during the whole request.
pub async fn current() -> laravel::Result<Option<Version>> {
    if let Some(version) = context::get_hidden(KEY) {
        return Ok(Some(version));
    }

    let version = match cache::get(KEY).await {
        Ok(Some(version)) => Some(version),
        Ok(None) => refresh().await?,
        Err(error) => {
            laravel::report(error);
            find().await?
        }
    };
    if let Some(version) = &version {
        context::add_hidden(KEY, version);
    }

    Ok(version)
}

/// Replaces the version in the cache. The absence of one is never stored.
pub async fn refresh() -> laravel::Result<Option<Version>> {
    let version = find().await?;
    if let Some(version) = &version
        && let Err(error) = cache::put(KEY, version, LIFETIME).await
    {
        laravel::report(error);
    }

    Ok(version)
}

/// Versions older than the registry can't fill the pages, so they count as none.
async fn find() -> laravel::Result<Option<Version>> {
    let row: Option<Row> = db::query!(
        "SELECT snapshots.id AS snapshot_id, snapshots.registry_import_id, settled_until,
                calculated.started_at AS calculated_at, verified.id AS run_id, verified.finished_at AS verified_at
         FROM snapshots
         JOIN ingestion_runs calculated ON calculated.id = snapshots.run_id
         JOIN ingestion_runs verified ON verified.id =
              (SELECT max(id) FROM ingestion_runs WHERE status IN ('published', 'unchanged'))
         WHERE snapshots.id = (SELECT snapshot_id FROM current_snapshot)
           AND snapshots.registry_import_id IS NOT NULL"
    )
    .select_one_as()
    .await?;

    Ok(row.map(|row| Version {
        snapshot_id: row.snapshot_id,
        registry_import_id: row.registry_import_id,
        run_id: row.run_id,
        verified_on: day_in_brasilia(row.verified_at),
        calculated_on: row.calculated_at.to_zoned_datetime(TimeZone::UTC).date(),
        settled_until: row.settled_until,
    }))
}

impl Version {
    pub fn timeline(&self) -> Timeline {
        Timeline::new(
            FIRST_LEGISLATURE,
            date(self.calculated_on),
            self.settled_until.map(month),
        )
    }
}

/// Brasília is three hours behind UTC, and has no daylight saving time.
fn day_in_brasilia(time: Timestamp) -> civil::Date {
    time.to_zoned_datetime(TimeZone::fixed(tz::offset(-3))).date()
}

fn month(day: civil::Date) -> Month {
    let day = date(day);

    (day.year, day.month)
}

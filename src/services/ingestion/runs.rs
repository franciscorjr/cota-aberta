use std::fmt;

use cota_core::period::Date;
use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// A run that takes longer has lost its worker.
pub const STALE_AFTER_MINUTES: i64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Unchanged,
    Published,
    Rejected,
    Failed,
}

#[derive(Debug, thiserror::Error)]
#[error("the ingestion run {0} is no longer running")]
pub struct RunNotActive(pub i64);

#[derive(Debug, db::FromRow)]
pub struct Run {
    pub id: i64,
    pub status: RunStatus,
    pub started_at: Timestamp,
    pub finished_at: Option<Timestamp>,
    pub reason: Option<String>,
    #[db(json)]
    pub alerts: Vec<Alert>,
    pub accepted_year: Option<i32>,
    pub accepted_reason: Option<String>,
    pub accepted_csv_sha256: Option<String>,
    pub registry_import_id: Option<i64>,
    /// Whether it only calculated the version on the air again, without checking the Chamber.
    pub is_rebuild: bool,
}

impl Run {
    /// The date the run's rules apply to. It never changes, even if the run crosses into a new year.
    pub fn date(&self) -> Date {
        let date = self
            .started_at
            .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
            .date();

        Date::new(i32::from(date.year()), date.month() as u8, date.day() as u8)
    }

    /// The Chamber may take until February to publish a new year's file, or its first entry.
    pub fn is_new_year(&self, year: i32) -> bool {
        let date = self.date();

        date.year == year && date.month == 1
    }

    pub fn accepts_variation_of(&self, year: i32, csv_sha256: &str) -> bool {
        self.accepted_year == Some(year) && self.accepted_csv_sha256.as_deref() == Some(csv_sha256)
    }
}

impl RunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Unchanged => "unchanged",
            Self::Published => "published",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
        }
    }
}

/// Something worth checking that doesn't stop a version from being published.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Alert {
    UnknownCategories {
        year: i32,
        codes: Vec<i32>,
    },
    /// An expense type with so few rows that it may be gone by itself.
    MissingType {
        year: i32,
        code: i32,
        rows: i64,
    },
    MissingFile {
        year: i32,
    },
    EmptyFile {
        year: i32,
    },
    CleanupFailed {
        import_id: i64,
    },
    EmptyList {
        legislature: i32,
    },
    EmptyRoles {
        source: String,
        legislature: i32,
    },
    /// Leadership titles in neither list of the specification.
    UnknownTitles {
        titles: Vec<String>,
    },
    /// People with a role who aren't in the registry.
    RolesOfOthers {
        deputies: Vec<i32>,
    },
    HealthLeave {
        deputies: Vec<i32>,
    },
    SettledDaysChanged {
        deputies: Vec<i32>,
    },
    /// Each item of `days` is the first and the last day of a stretch.
    UnusualSeats {
        days: Vec<(String, String)>,
        fewest: usize,
        most: usize,
    },
    WithoutExercise {
        deputies: Vec<i32>,
    },
    RegistryCleanupFailed,
    /// The first month that started without a base quota. The version goes until the one before it.
    MissingBaseQuota {
        year: i32,
        month: u8,
    },
}

impl fmt::Display for Alert {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCategories { year, codes } => write!(formatter, "{year}: unknown categories {codes:?}"),
            Self::MissingType { year, code, rows } => {
                write!(formatter, "{year}: type {code} fell from {rows} to 0 rows")
            }
            Self::MissingFile { year } => write!(formatter, "{year}: the file doesn't exist yet"),
            Self::EmptyFile { year } => write!(formatter, "{year}: the file has no rows yet"),
            Self::CleanupFailed { import_id } => {
                write!(formatter, "the old rows of import {import_id} could not be removed")
            }
            Self::EmptyList { legislature } => {
                write!(
                    formatter,
                    "the Chamber doesn't list any deputy of legislature {legislature} yet"
                )
            }
            Self::EmptyRoles { source, legislature } => {
                write!(
                    formatter,
                    "the Chamber doesn't list any {source} of legislature {legislature} yet"
                )
            }
            Self::UnknownTitles { titles } => {
                write!(
                    formatter,
                    "leadership titles that aren't shown, to be checked: {}",
                    titles.join(", ")
                )
            }
            Self::RolesOfOthers { deputies } => {
                write!(formatter, "roles of people who aren't in the registry: {deputies:?}")
            }
            Self::HealthLeave { deputies } => {
                write!(
                    formatter,
                    "health leaves that started in office, to be checked: {deputies:?}"
                )
            }
            Self::SettledDaysChanged { deputies } => {
                write!(formatter, "the days in office of settled months changed: {deputies:?}")
            }
            Self::UnusualSeats { days, fewest, most } => {
                let days: Vec<_> = days
                    .iter()
                    .map(|(first, last)| {
                        if first == last {
                            first.clone()
                        } else {
                            format!("{first} to {last}")
                        }
                    })
                    .collect();
                write!(
                    formatter,
                    "from {fewest} to {most} deputies in office on {}, in months that aren't settled",
                    days.join(", ")
                )
            }
            Self::WithoutExercise { deputies } => {
                write!(formatter, "expenses of people who were not in office: {deputies:?}")
            }
            Self::RegistryCleanupFailed => {
                formatter.write_str("the old rows of the registry and the calculation could not be removed")
            }
            Self::MissingBaseQuota { year, month } => write!(
                formatter,
                "there is no base quota from {year}-{month:02} on, so those months aren't published"
            ),
        }
    }
}

/// A file whose drop or variation was checked by a person.
#[derive(Clone, Debug)]
pub struct AcceptedVariation {
    pub year: i32,
    pub reason: String,
    pub csv_sha256: String,
}

/// Starts a run and returns its ID, or `None` while another one is active.
pub async fn start(accepted: Option<AcceptedVariation>) -> laravel::Result<Option<i64>> {
    begin(accepted, false).await
}

/// Starts a run that downloads nothing. The rules are the ones of [`start`].
pub async fn start_rebuild() -> laravel::Result<Option<i64>> {
    begin(None, true).await
}

async fn begin(accepted: Option<AcceptedVariation>, is_rebuild: bool) -> laravel::Result<Option<i64>> {
    let now = laravel::now();
    let stale_before = now.minus(STALE_AFTER_MINUTES.minutes()).timestamp();
    let started_at = now.timestamp();
    let (year, reason, csv_sha256) = match accepted {
        Some(accepted) => (Some(accepted.year), Some(accepted.reason), Some(accepted.csv_sha256)),
        None => (None, None, None),
    };

    db::transaction(async |_| {
        db::query!(
            "UPDATE ingestion_runs
             SET status = 'failed', finished_at = {started_at}, reason = 'the run stopped responding'
             WHERE status = 'running' AND started_at < {stale_before}"
        )
        .update()
        .await?;

        db::query!(
            "INSERT INTO ingestion_runs (status, started_at, accepted_year, accepted_reason, accepted_csv_sha256,
                                         is_rebuild)
             VALUES ('running', {started_at}, {year}, {reason}, {csv_sha256}, {is_rebuild})
             ON CONFLICT DO NOTHING
             RETURNING id"
        )
        .insert_returning_id()
        .await
    })
    .await
}

pub async fn find(run_id: i64) -> laravel::Result<Run> {
    db::query!("SELECT * FROM ingestion_runs WHERE id = {run_id}")
        .select_one_as::<Run>()
        .await?
        .ok_or_else(|| RunNotActive(run_id).into())
}

pub async fn last() -> laravel::Result<Option<Run>> {
    db::query!("SELECT * FROM ingestion_runs ORDER BY id DESC LIMIT 1")
        .select_one_as()
        .await
}

/// Locks the run until the transaction ends, so that it can't expire before the caller commits.
/// Fails unless the run is still active.
pub async fn lock_active(run_id: i64) -> laravel::Result<Run> {
    db::query!("SELECT * FROM ingestion_runs WHERE id = {run_id} AND status = 'running' FOR UPDATE")
        .select_one_as::<Run>()
        .await?
        .ok_or_else(|| RunNotActive(run_id).into())
}

/// Ends the run and returns whether it was still active. An ended run is never changed.
pub async fn finish(run_id: i64, status: RunStatus, reason: Option<&str>) -> laravel::Result<bool> {
    let finished_at = laravel::now().timestamp();
    let updated = db::query!(
        "UPDATE ingestion_runs SET status = {status}, finished_at = {finished_at}, reason = {reason}
         WHERE id = {run_id} AND status = 'running'"
    )
    .update()
    .await?;

    Ok(updated == 1)
}

pub async fn alert(run_id: i64, alert: &Alert) -> laravel::Result<()> {
    let alerts = vec![alert.clone()];
    db::query!("UPDATE ingestion_runs SET alerts = alerts || {alerts}::jsonb WHERE id = {run_id}")
        .update()
        .await?;

    Ok(())
}

//! Collects the roles that may add to a deputy's quota.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use cota_core::period::legislature_days;
use cota_core::role::{self, BodyType, Leadership, Role};
use laravel::stream::{self, StreamExt, TryStreamExt};
use laravel::time::civil;
use serde::{Deserialize, Serialize};

use super::api;
use super::content::{Registry, RolePeriod, civil_date, date};
use super::errors::RegistryError;
use super::parts::{CONCURRENT_REQUESTS, FIRST_LEGISLATURE};
use crate::services::ingestion::runs::Alert;

const BOARD: &str = "Mesa Diretora";

/// What the Chamber answered, already without what the site doesn't use.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Collected {
    roles: BTreeSet<Held>,
    empty: Vec<(String, i32)>,
    unknown_titles: BTreeSet<String>,
}

/// A role as the Chamber records it, which may be split in many records.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Held {
    deputy_id: i32,
    body_type: String,
    body: String,
    role: String,
    first_day: civil::Date,
    last_day: Option<civil::Date>,
}

/// The records of each deputy, by type of body, body and role.
type Places = BTreeMap<i32, BTreeMap<(String, String, String), Vec<role::Days>>>;

/// Reads every source of these legislatures. Only the current one may have an empty source.
pub async fn collect(legislatures: RangeInclusive<i32>) -> Result<Collected, RegistryError> {
    let committees: BTreeMap<i32, String> = api::permanent_committees().await?.into_iter().collect();
    if committees.is_empty() {
        return Err(RegistryError::Incomplete(
            "the list of permanent committees is empty".into(),
        ));
    }

    let current = *legislatures.end();
    let mut collected = Collected::default();
    for legislature in legislatures {
        let leaders = leaders(legislature).await?;
        let board = api::board(legislature).await?;
        let members = api::committee_members(legislature).await?;

        for (source, is_empty) in [
            ("leaders", leaders.is_empty()),
            ("board", board.is_empty()),
            ("committee members", members.is_empty()),
        ] {
            if !is_empty {
                continue;
            }
            if legislature != current {
                return Err(RegistryError::Incomplete(format!(
                    "the {source} of legislature {legislature} are empty"
                )));
            }
            collected.empty.push((source.into(), legislature));
        }

        collected.add_leaders(leaders);
        collected.add_board(board);
        collected.add_committees(members, &committees);
    }

    Ok(collected)
}

async fn leaders(legislature: i32) -> Result<Vec<api::Leader>, RegistryError> {
    let (mut leaders, pages) = api::leaders(legislature, 1).await?;
    let others: Vec<Vec<api::Leader>> = stream::iter(2..=pages)
        .map(async |page| Ok::<_, RegistryError>(api::leaders(legislature, page).await?.0))
        .buffered(CONCURRENT_REQUESTS)
        .try_collect()
        .await?;
    leaders.extend(others.into_iter().flatten());

    Ok(leaders)
}

impl Collected {
    fn add_leaders(&mut self, leaders: Vec<api::Leader>) {
        for leader in leaders {
            match role::leadership(&leader.title, &leader.group_type) {
                Leadership::Counts(role, body_type) => {
                    self.add(leader.deputy_id, role, body_type, leader.group, leader.days);
                }
                Leadership::Excluded => {}
                Leadership::Unknown => {
                    self.unknown_titles
                        .insert(format!("{} ({})", leader.title, leader.group_type));
                }
            }
        }
    }

    fn add_board(&mut self, members: Vec<api::Member>) {
        for member in members {
            if let Some(role) = role::board_role(&member.title) {
                self.add(member.deputy_id, role, BodyType::Board, BOARD.into(), member.days);
            }
        }
    }

    /// The name comes from the list of permanent committees, because a renamed one is still the same.
    fn add_committees(&mut self, members: Vec<(i32, api::Member)>, committees: &BTreeMap<i32, String>) {
        for (committee_id, member) in members {
            if let Some(name) = committees.get(&committee_id)
                && let Some(role) = role::committee_role(&member.title)
            {
                self.add(member.deputy_id, role, BodyType::Committee, name.clone(), member.days);
            }
        }
    }

    fn add(&mut self, deputy_id: i32, role: Role, body_type: BodyType, body: String, days: api::Days) {
        let (first_day, last_day) = days;
        // A file may repeat the records of older legislatures...
        if last_day.is_some_and(|day| day < civil_date(legislature_days(FIRST_LEGISLATURE).0)) {
            return;
        }
        self.roles.insert(Held {
            deputy_id,
            body_type: body_type.as_str().into(),
            body,
            role: role.as_str().into(),
            first_day,
            last_day,
        });
    }

    /// Gives each deputy of the registry their roles, and returns what is worth looking at.
    pub fn assign_to(self, registry: &mut Registry) -> Vec<Alert> {
        let mut places = Places::new();
        for held in self.roles {
            places
                .entry(held.deputy_id)
                .or_default()
                .entry((held.body_type, held.body, held.role))
                .or_default()
                .push((date(held.first_day), held.last_day.map(date)));
        }

        for deputy in &mut registry.deputies {
            deputy.roles = places
                .remove(&deputy.id)
                .into_iter()
                .flatten()
                .flat_map(|((body_type, body, role), days)| {
                    role::merge(days)
                        .into_iter()
                        .map(move |(first_day, last_day)| RolePeriod {
                            first_day: civil_date(first_day),
                            last_day: last_day.map(civil_date),
                            role: role.clone(),
                            body_type: body_type.clone(),
                            body: body.clone(),
                        })
                })
                .collect();
            deputy.roles.sort_unstable();
        }

        let mut alerts: Vec<Alert> = self
            .empty
            .into_iter()
            .map(|(source, legislature)| Alert::EmptyRoles { source, legislature })
            .collect();
        if !self.unknown_titles.is_empty() {
            alerts.push(Alert::UnknownTitles {
                titles: self.unknown_titles.into_iter().collect(),
            });
        }
        if !places.is_empty() {
            alerts.push(Alert::RolesOfOthers {
                deputies: places.into_keys().collect(),
            });
        }

        alerts
    }
}

use std::collections::{BTreeMap, BTreeSet};

use cota_core::exercise::{self, Exercise, Situation};
use cota_core::period::{Date, legislature_days};
use laravel::time::civil::{self, DateTime};
use serde::{Deserialize, Serialize};

use super::errors::RegistryError;

const HEALTH_LEAVE: &str = "Licença para Tratamento de Saúde";
const IN_EXERCISE: &str = "Exercício";

/// A row of the Chamber's list, without the party, which comes from the events.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ListedDeputy {
    pub id: i32,
    pub legislature: i32,
    pub name: Option<String>,
    pub state: Option<String>,
    pub photo_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Event {
    pub legislature: i32,
    pub occurred_at: DateTime,
    pub situation: Option<String>,
    pub condition: Option<String>,
    pub description: Option<String>,
    pub name: Option<String>,
    pub party: String,
    pub state: Option<String>,
}

/// Everything the site keeps about the deputies, always in the same order, so that equal data has
/// the same SHA-256.
#[derive(Debug, Serialize, Deserialize)]
pub struct Registry {
    pub deputies: Vec<Deputy>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Deputy {
    pub id: i32,
    pub listed: Vec<ListedDeputy>,
    pub events: Vec<Event>,
    pub roles: Vec<RolePeriod>,
    /// Only of who the Chamber stopped listing. Without it, the content is the same as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_listed_on: Option<civil::Date>,
}

/// A role that may add to the quota, with the codes of [`cota_core::role`]. The fields are in the
/// order roles are sorted by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RolePeriod {
    pub first_day: civil::Date,
    pub last_day: Option<civil::Date>,
    pub role: String,
    pub body_type: String,
    pub body: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PartyPeriod {
    pub party: String,
    pub first_day: Date,
    pub last_day: Option<Date>,
}

impl Registry {
    /// Joins the lists and the histories. Events of older legislatures are left out, because the
    /// rules don't describe them.
    pub fn new(
        listed: Vec<ListedDeputy>,
        mut histories: BTreeMap<i32, Vec<Event>>,
        first_legislature: i32,
        last_legislature: i32,
    ) -> Result<Self, RegistryError> {
        let mut deputies: BTreeMap<i32, BTreeSet<ListedDeputy>> = BTreeMap::new();
        for row in listed {
            deputies.entry(row.id).or_default().insert(row);
        }

        let deputies = deputies
            .into_iter()
            .map(|(id, listed)| {
                let mut events = histories
                    .remove(&id)
                    .ok_or_else(|| RegistryError::Incomplete(format!("deputy {id} has no history")))?;
                events.retain(|event| (first_legislature..=last_legislature).contains(&event.legislature));
                // At the same time, the entry in office comes last...
                events.sort_by(|left, right| {
                    let key = |event: &Event| {
                        (
                            event.legislature,
                            event.occurred_at,
                            event.situation.as_deref() == Some(IN_EXERCISE),
                        )
                    };
                    key(left).cmp(&key(right)).then_with(|| left.cmp(right))
                });

                Ok(Deputy {
                    id,
                    listed: listed.into_iter().collect(),
                    events,
                    roles: Vec::new(),
                    last_listed_on: None,
                })
            })
            .collect::<Result<_, RegistryError>>()?;

        Ok(Self { deputies })
    }

    pub fn role_count(&self) -> usize {
        self.deputies.iter().map(|deputy| deputy.roles.len()).sum()
    }

    pub fn event_count(&self) -> usize {
        self.deputies.iter().map(|deputy| deputy.events.len()).sum()
    }
}

impl Deputy {
    /// The electoral name in the most recent event. Events have it in capitals, so the spelling of
    /// the list is used when it is the same name. A deputy without events has only the list's name.
    pub fn name(&self) -> Option<&str> {
        if self.events.is_empty() {
            return self
                .listed
                .iter()
                .max_by_key(|row| row.legislature)
                .and_then(|row| row.name.as_deref())
                .filter(|name| !name.is_empty());
        }
        let latest = self
            .events
            .iter()
            .rev()
            .find_map(|event| event.name.as_deref())
            .filter(|name| !name.is_empty())?;

        self.listed
            .iter()
            .filter_map(|row| row.name.as_deref())
            .find(|name| name.to_uppercase() == latest.to_uppercase())
            .or(Some(latest))
    }

    pub fn photo_url(&self) -> Option<&str> {
        self.listed
            .iter()
            .max_by_key(|row| row.legislature)
            .and_then(|row| row.photo_url.as_deref())
    }

    pub fn legislatures(&self) -> BTreeSet<i32> {
        let listed = self.listed.iter().map(|row| row.legislature);

        listed
            .chain(self.events.iter().map(|event| event.legislature))
            .collect()
    }

    /// Every state the Chamber gives the deputy in a legislature. There must be exactly one.
    pub fn states(&self, legislature: i32) -> BTreeSet<Option<&str>> {
        let listed = self
            .listed
            .iter()
            .filter(|row| row.legislature == legislature)
            .map(|row| &row.state);
        let events = self
            .events
            .iter()
            .filter(|event| event.legislature == legislature)
            .map(|event| &event.state);

        listed
            .chain(events)
            .map(|state| state.as_deref().filter(|state| !state.is_empty()))
            .collect()
    }

    pub fn exercise(&self, legislature: i32) -> Result<Exercise, RegistryError> {
        let events = self
            .events
            .iter()
            .filter(|event| event.legislature == legislature)
            .filter_map(|event| {
                let text = event.situation.as_deref()?;

                Some(
                    Situation::parse(text)
                        .map(|situation| exercise::Event {
                            date: date(event.occurred_at.date()),
                            minute_of_day: event.occurred_at.hour() as u16 * 60 + event.occurred_at.minute() as u16,
                            situation,
                            is_health_leave: event
                                .description
                                .as_deref()
                                .is_some_and(|text| text.contains(HEALTH_LEAVE)),
                        })
                        .ok_or_else(|| {
                            RegistryError::Rejected(format!(
                                "deputy {} has an event with an unknown situation",
                                self.id
                            ))
                        }),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;

        let mut exercise = exercise::exercise(legislature, &events);
        if let Some(last_day) = self.last_listed_on {
            exercise.end_on(date(last_day).min(legislature_days(legislature).1));
        }

        Ok(exercise)
    }

    /// The parties of the deputy, one after the other. Only the last one of each day counts.
    pub fn parties(&self) -> Vec<PartyPeriod> {
        let mut periods: Vec<PartyPeriod> = Vec::new();
        for event in &self.events {
            let first_day = date(event.occurred_at.date()).max(legislature_days(event.legislature).0);
            if periods.last().is_some_and(|last| last.first_day == first_day) {
                periods.pop();
            }
            if periods.last().is_some_and(|last| last.party == event.party) {
                continue;
            }
            periods.push(PartyPeriod {
                party: event.party.clone(),
                first_day,
                last_day: None,
            });
        }
        for index in 1..periods.len() {
            periods[index - 1].last_day = Some(periods[index].first_day.previous());
        }

        periods
    }
}

pub fn date(date: civil::Date) -> Date {
    Date::new(i32::from(date.year()), date.month() as u8, date.day() as u8)
}

pub fn civil_date(date: Date) -> civil::Date {
    civil::date(date.year as i16, date.month as i8, date.day as i8)
}

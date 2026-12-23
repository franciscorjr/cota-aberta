use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
pub enum Period {
    #[default]
    #[serde(rename = "2025")]
    Y2025,
    #[serde(rename = "2026")]
    Y2026,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Maior,
    Menor,
}

#[laravel::query]
pub struct RankingFilters {
    #[default]
    pub periodo: Period,
    #[default]
    pub sentido: Direction,
}

impl RankingFilters {
    /// The ranking's URL with every filter, always in the same order.
    pub fn url(&self) -> String {
        let period = match self.periodo {
            Period::Y2025 => "2025",
            Period::Y2026 => "2026",
        };
        let direction = match self.sentido {
            Direction::Maior => "maior",
            Direction::Menor => "menor",
        };

        format!("/ranking?periodo={period}&sentido={direction}")
    }
}

#[derive(Serialize)]
struct Deputy {
    name: &'static str,
    used_cents: i64,
}

pub async fn index(Query(filters): Query<RankingFilters>) -> Page {
    head::merge(Head::new().title("Ranking"));

    inertia::render(
        "Ranking",
        props! {
            periodo => filters.periodo,
            sentido => filters.sentido,
            deputies => ranked(filters.periodo, filters.sentido),
        },
    )
}

fn ranked(period: Period, direction: Direction) -> Vec<Deputy> {
    let mut deputies: Vec<_> = FICTITIOUS_DEPUTIES
        .iter()
        .map(|&(name, cents_2025, cents_2026)| Deputy {
            name,
            used_cents: match period {
                Period::Y2025 => cents_2025,
                Period::Y2026 => cents_2026,
            },
        })
        .collect();

    deputies.sort_by_key(|deputy| deputy.used_cents);
    if direction == Direction::Maior {
        deputies.reverse();
    }

    deputies
}

// Phase 0 shows made-up people and amounts, in cents for 2025 and 2026...
const FICTITIOUS_DEPUTIES: [(&str, i64, i64); 12] = [
    ("Exemplo Alfa", 48_210_035, 21_904_410),
    ("Exemplo Beta", 45_377_290, 30_118_025),
    ("Exemplo Gama", 41_052_780, 27_640_390),
    ("Exemplo Delta", 39_800_115, 12_455_870),
    ("Exemplo Épsilon", 36_494_560, 29_071_245),
    ("Exemplo Zeta", 33_120_905, 18_336_700),
    ("Exemplo Eta", 28_765_430, 25_902_115),
    ("Exemplo Teta", 24_018_875, 9_187_640),
    ("Exemplo Iota", 19_643_220, 16_520_985),
    ("Exemplo Capa", 12_307_665, 14_098_330),
    ("Exemplo Lambda", 7_951_010, 3_276_555),
    ("Exemplo Mi", 0, 6_743_200),
];

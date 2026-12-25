use std::fs;

use app::services::card::svg::SITE_LINES;
use app::services::site::error_titles::{ERROR_TITLES, OTHER_ERROR_TITLE};
use cota_core::card::{
    LESS_IS_NOT_BETTER, MONTHS, MORE_IS_NOT_WRONG, ONLY_SETTLED, OVER_QUOTA, OVER_QUOTA_SHORT, SETTLED, SUBJECT,
};

fn script(name: &str) -> String {
    fs::read_to_string(format!("{}/resources/js/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn sentences_in_both_languages_are_the_same() {
    let texts = script("lib/texts.ts");
    assert!(texts.contains(&format!("'{OVER_QUOTA}'")));
    assert!(texts.contains(&format!("'{LESS_IS_NOT_BETTER} {MORE_IS_NOT_WRONG}'")));
    assert!(OVER_QUOTA.starts_with(OVER_QUOTA_SHORT));

    let format = script("lib/format.ts");
    assert!(format.contains(&format!("'{SETTLED}'")));
    assert!(format.contains(&MONTHS.map(|month| format!("    '{month}',\n")).concat()));

    let error = script("pages/Error.tsx");
    for (status, title) in ERROR_TITLES {
        assert!(error.contains(&format!("    {status}: '{title}',\n")));
    }
    assert!(error.contains(&format!("?? '{OTHER_ERROR_TITLE}'")));

    let home = script("pages/Home.tsx");
    assert!(home.contains(&SITE_LINES.join(" ")));
    assert!(home.contains(ONLY_SETTLED));

    let profile = script("pages/Profile.tsx");
    assert!(profile.contains(SUBJECT));
    assert!(profile.contains(">da cota-base {ofState}<"));
}

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

/// The properties of the pages that have addresses of other sites.
pub const EXTERNAL_PROPERTIES: [&str; 3] = ["chamberUrl", "invoiceUrl", "whatsappUrl"];

/// Every React file, with its path.
pub fn components() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/js"), &mut found);

    found
}

fn collect(folder: &Path, found: &mut Vec<(PathBuf, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "tsx") {
            let source = fs::read_to_string(&path).unwrap();
            found.push((path, source));
        }
    }
}

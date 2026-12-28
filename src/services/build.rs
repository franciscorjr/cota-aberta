use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;

use laravel::config::Section;
use laravel::config::app::App;
use laravel::container::singleton;
use sha2::{Digest, Sha256};

use crate::config::ask::Ask;
use crate::config::mcp::Mcp;
use crate::config::site::Site;
use crate::support::hex;

/// Identifies the deployed code, assets and settings, so cached HTML never outlives them.
pub struct Build {
    pub id: String,
}

impl Build {
    /// Hashes every setting and file in order. A missing file counts as absent rather than as empty.
    pub fn new(settings: &[String], paths: &[PathBuf]) -> io::Result<Self> {
        let mut hasher = Sha256::new();

        for setting in settings {
            hasher.update(Sha256::digest(setting));
        }

        for path in paths {
            match File::open(path) {
                Ok(file) => {
                    hasher.update([1]);
                    hasher.update(digest(file)?);
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => hasher.update([0]),
                Err(error) => return Err(error),
            }
        }

        Ok(Self {
            id: hex(&hasher.finalize()[..8]),
        })
    }
}

#[singleton]
async fn build(app: Section<App>, site: Section<Site>, ask: Section<Ask>, mcp: Section<Mcp>) -> laravel::Result<Build> {
    // Settings that appear in the HTML...
    let settings = [
        app.name.clone(),
        app.locale.clone(),
        app.url.clone(),
        site.owner().unwrap_or_default().to_owned(),
        site.contact_email().unwrap_or_default().to_owned(),
        format!("{:?}", ask.mode),
        mcp.enabled.to_string(),
    ];
    let paths = [
        app.public_path("build/manifest.json"),
        std::env::current_exe()?,
        app.resource_path("views/app.html"),
        app.base_path.join("bootstrap/ssr/app.js"),
    ];

    Ok(laravel::task::spawn_blocking(move || Build::new(&settings, &paths)).await??)
}

fn digest(mut file: File) -> io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];

    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hasher.finalize().into());
        }
        hasher.update(&buffer[..read]);
    }
}

use laravel::console::{Console, command};

use crate::jobs::probe_chamber_file::ProbeChamberFile;

/// Queue a test download of the Chamber's expense file for a year.
#[command("chamber:probe")]
pub async fn chamber_probe(
    /// The year of the file.
    #[arg(value_parser = clap::value_parser!(u16).range(2023..=2027))]
    year: u16,
    console: &mut Console,
) -> laravel::Result<()> {
    ProbeChamberFile { year }.dispatch().await?;
    console.info(format!("Queued the download of {year}."));

    Ok(())
}

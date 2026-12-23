use laravel::console::{Console, command};

use crate::services::ingestion::pipeline;

/// Import the Chamber's expense files and publish them if they changed.
#[command("expenses:import")]
pub async fn expenses_import(
    /// Accept the checked drop or variation of the last file rejected for this year.
    #[arg(long, value_name = "YEAR", requires = "reason")]
    accept_variation: Option<i32>,
    /// Why the variation is right. It is stored with the run.
    #[arg(long, requires = "accept_variation", value_parser = clap::builder::NonEmptyStringValueParser::new())]
    reason: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let accepted = match accept_variation.zip(reason) {
        Some((year, reason)) => Some(pipeline::accept_variation(year, reason).await?),
        None => None,
    };
    let run_id = pipeline::start(accepted).await?;
    console.info(format!("Started ingestion run {run_id}."));

    Ok(())
}

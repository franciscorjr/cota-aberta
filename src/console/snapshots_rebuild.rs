use laravel::console::{Console, command};

use crate::services::ingestion::pipeline;

/// Calculate the published version again by the current rules, without downloading anything.
#[command("snapshots:rebuild")]
pub async fn snapshots_rebuild(console: &mut Console) -> laravel::Result<u8> {
    match pipeline::rebuild().await {
        Ok(Some(run_id)) => console.success(format!("Run {run_id} published a rebuilt version.")),
        Ok(None) => console.info("The published version already follows the current rules."),
        Err(error) => {
            console.error(format!("Nothing was published: {}.", pipeline::reason(&error)));
            return Ok(1);
        }
    }

    Ok(0)
}

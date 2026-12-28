use cota_core::money::format_cents;
use laravel::console::{Console, command};

use crate::services::registry::missing;

/// Keep a deputy the Chamber stopped listing, after checking the case. Only shows the data without --confirm.
#[command("registry:accept-missing")]
pub async fn registry_accept_missing(
    /// The Chamber's identifier, as in the reason of the rejected run.
    deputy_id: i32,
    /// Why the absence is right. It is stored.
    #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
    reason: String,
    /// Record it.
    #[arg(long)]
    confirm: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let missing = missing::find(deputy_id).await?;
    console.line(format!("Deputy {deputy_id}: {}.", missing.name));
    console.line(format!("Last listed by the Chamber on {}.", missing.last_listed_on));
    console.line(format!("Days in office until then: {}.", missing.exercise_days));
    console.line(format!(
        "Expenses: R$ {}, of which R$ {} in later months.",
        format_cents(missing.used_cents),
        format_cents(missing.later_cents)
    ));
    if !confirm {
        console.info("Nothing was recorded. Check the case, and repeat the command with --confirm.");
        return Ok(());
    }

    missing::accept(&missing, &reason).await?;
    console.success("Recorded. Run expenses:import to publish.");

    Ok(())
}

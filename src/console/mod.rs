use laravel::schedule::{self, Schedule};

pub mod expenses_import;
pub mod expenses_status;
pub mod expenses_verify;
pub mod questions_evaluate;
pub mod questions_usage;
pub mod quota_verify;
pub mod registry_accept_missing;
pub mod snapshots_rebuild;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // The scheduler runs in UTC. This is 6:00 in Brasília, which has no daylight saving time...
    schedule.command("expenses:import").daily_at("09:00").on_one_runner();
}

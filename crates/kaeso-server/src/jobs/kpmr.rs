use crate::jobs::{JobError, Ran};
use crate::services::kpmr::{self, Synced};
use crate::state::AppState;

pub async fn run(state: AppState) -> Result<Ran, JobError> {
    match kpmr::sync_if_due(&state).await? {
        None => Ok(Ran::idle("not due")),
        Some(Synced::Unchanged) => Ok(Ran::idle("unchanged")),
        Some(Synced::Applied(a)) => Ok(Ran::worked(format!(
            "applied: {} price changes, {} delisted, {} listed again",
            a.price_changes, a.delisted, a.relisted
        ))),
    }
}

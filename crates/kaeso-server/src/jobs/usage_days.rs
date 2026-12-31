use std::time::Duration;

use kaeso_core::calendar::Zone;
use kaeso_store::pg::zone_days::{self, Step};

use crate::jobs::{JobError, Ran};
use crate::state::AppState;

/// How long writes of usage and everything else go first between two steps.
const PAUSE: Duration = Duration::from_millis(25);

/// Counts usage by day of the instance's time zone, after an update or a change of the zone. Read
/// afresh before each step, a zone that changes on the way starts it anew.
pub async fn run(state: AppState) -> Result<Ran, JobError> {
    let mut steps = 0_u32;
    loop {
        let zone = kaeso_store::pg::instance::time_zone(&state.pg).await?;
        let step = zone_days::step(
            &state.pg,
            &state.usage_days_tidied,
            &Zone::new(&zone),
            state.clock.now(),
        )
        .await?;
        match step {
            Step::Going => steps += 1,
            Step::Shown => {
                return Ok(Ran::worked(format!(
                    "usage is counted by day of {zone}, in {steps} steps"
                )));
            }
            Step::Settled => {
                return Ok(Ran::of(format!("tidied up in {steps} steps"), steps > 0));
            }
        }
        tokio::time::sleep(PAUSE).await;
    }
}

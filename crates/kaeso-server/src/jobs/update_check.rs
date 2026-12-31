use crate::jobs::{JobError, Ran};
use crate::services::updates::{self, Auto, Checked, Trigger};
use crate::services::usage_report::Sent;
use crate::state::AppState;

pub async fn run(state: AppState) -> Result<Ran, JobError> {
    let reconciled = updates::reconcile_running(&state).await?;
    let mut worked = reconciled.is_some();
    let job = match reconciled {
        Some(job) => format!("update {} is {}; ", job.to_version, job.state),
        None => String::new(),
    };
    let mut reported = "";
    let mut reached = false;
    let checked = if updates::due(&state).await? {
        let before = newest(&state).await?;
        match updates::check(&state, Trigger::Schedule).await? {
            Checked::Unchanged => {
                reached = true;
                reported = report(&state).await?;
                worked |= !reported.is_empty();
                "releases unchanged"
            }
            Checked::Changed => {
                reached = true;
                reported = report(&state).await?;
                if let Some(version) = newest(&state).await?
                    // Not an older one, which is the newest again once a release is withdrawn.
                    && before.is_none_or(|before| version > before)
                {
                    crate::services::notifications::system::update_available(
                        &state,
                        &version.to_string(),
                    )
                    .await;
                }
                worked = true;
                "release list fetched"
            }
            Checked::Failed(_) => {
                worked = true;
                "check failed"
            }
        }
    } else {
        "check not due"
    };
    updates::report_available(&state).await;
    let auto = updates::auto_update(&state).await?;
    // A release that waits for an admin is found again every minute of the window, and a failed check warns by itself.
    worked |= !matches!(
        auto,
        Auto::Off
            | Auto::NotDue
            | Auto::UpToDate
            | Auto::Manual
            | Auto::BrokeBefore(_)
            | Auto::CheckFailed
    );
    // Last, so no update waits for it, and by a clock that is right: it decides which have ended.
    if reached && super::clock_doubt(&state).await.is_none() {
        crate::services::announcements::refresh(&state).await;
    }
    let summary = match auto {
        Auto::Off => format!("{job}{checked}{reported}"),
        auto => format!("{job}{checked}{reported}; {}", auto.summary()),
    };
    Ok(Ran::of(summary, worked))
}

// Right after a check that reached the release server, over the same connection.
async fn report(state: &AppState) -> Result<&'static str, JobError> {
    Ok(
        match crate::services::usage_report::send_if_due(state).await? {
            Sent::Not => "",
            Sent::Sent => "; usage report sent",
            Sent::Failed(_) => "; usage report not taken",
        },
    )
}

async fn newest(state: &AppState) -> Result<Option<kaeso_update::Version>, JobError> {
    let settings = kaeso_store::pg::updates::settings(&state.pg).await?;
    let releases = updates::known(kaeso_store::pg::updates::releases(&state.pg).await?);
    Ok(updates::plan(&settings, &releases).map(|p| p.target.version.clone()))
}

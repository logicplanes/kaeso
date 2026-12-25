//! What a job that deletes for good asks first: whether it is really that late.

use time::Duration;

use crate::state::AppState;

// The shortest time anything is kept that can't be made again is days long.
const TOLERATED: Duration = Duration::days(1);

/// The jobs that delete what was kept for its time, which a clock that is ahead ends too early.
const DELETE: [&str; 2] = ["cleanup", "org_deletion"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Doubt {
    /// How far this server's clock is ahead of another's, negative when it is behind.
    Off(&'static str, Duration),
    /// No other server has said the time since the start.
    Unchecked,
}

/// Why `job` must not run now; `None` for one that deletes nothing and while the clock is right.
/// PostgreSQL often runs on the same server, so its clock alone proves nothing.
pub(super) async fn doubt(state: &AppState, job: &str) -> Option<Doubt> {
    if !DELETE.contains(&job) {
        return None;
    }
    if let Ok(theirs) = kaeso_store::pg::now(&state.pg).await {
        let off = state.clock.now() - theirs;
        if off.abs() > TOLERATED {
            return Some(Doubt::Off("PostgreSQL", off));
        }
    }
    if let Some(off) = state.server_clock.off().filter(|o| o.abs() > TOLERATED) {
        return Some(Doubt::Off("other servers", off));
    }
    (!state.server_clock.was_checked()).then_some(Doubt::Unchecked)
}

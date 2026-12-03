//! Running requests across the gateways of one install. A gateway never sends its requests
//! anywhere unless a console on another gateway watches their project: the console's gateway
//! marks the project watched in Valkey, and every gateway with requests in that project writes
//! them beside the others twice a second. Without Valkey a console still sees its own gateway's.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use kaeso_store::valkey::Valkey;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{Running, Snap};
use crate::state::AppState;

pub const EVERY: Duration = Duration::from_millis(500);
/// How long a console's mark keeps a project watched; its gateway renews it well before.
pub const WATCH_FOR: Duration = Duration::from_secs(6);
// A gateway's requests count only while it writes them: one that stopped (or went away without
// clearing them) drops out after this.
const FRESH_FOR: Duration = Duration::from_secs(2);
// Valkey drops the whole list once no gateway writes it any more.
const KEPT_FOR: Duration = Duration::from_secs(3);
const DEADLINE: Duration = Duration::from_millis(400);
// A gateway with requests in more projects than this writes the first ones only.
const MOST_PROJECTS: usize = 1000;

fn watch_key(valkey: &Valkey, project: Uuid) -> String {
    valkey.key(&format!("live:w:{project}"))
}

fn running_key(valkey: &Valkey, project: Uuid) -> String {
    valkey.key(&format!("live:r:{project}"))
}

fn millis(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

fn ms(d: Duration) -> i64 {
    i64::try_from(d.as_millis()).unwrap_or(i64::MAX)
}

#[derive(Debug, Serialize, Deserialize)]
struct Written {
    at_ms: i64,
    snaps: Vec<Snap>,
}

#[derive(Debug, thiserror::Error)]
pub enum Unreachable {
    #[error("Valkey did not answer in time")]
    TimedOut,
    #[error(transparent)]
    Valkey(#[from] redis::RedisError),
}

async fn query<T: redis::FromRedisValue>(
    valkey: &Valkey,
    pipe: &redis::Pipeline,
) -> Result<T, Unreachable> {
    let mut conn = valkey.bulk();
    tokio::time::timeout(DEADLINE, pipe.query_async(&mut conn))
        .await
        .map_err(|_| Unreachable::TimedOut)?
        .map_err(Unreachable::from)
}

/// Marks the project watched by a console on this gateway, for [`WATCH_FOR`].
pub async fn mark_watched(
    valkey: &Valkey,
    running: &Running,
    project: Uuid,
    now: OffsetDateTime,
) -> Result<(), Unreachable> {
    let key = watch_key(valkey, project);
    let mut pipe = redis::pipe();
    pipe.cmd("HSET")
        .arg(&key)
        .arg(running.replica().to_string())
        .arg(millis(now) + ms(WATCH_FOR))
        .ignore()
        .cmd("PEXPIRE")
        .arg(&key)
        .arg(ms(WATCH_FOR))
        .ignore();
    query(valkey, &pipe).await
}

/// The project's running and recently ended requests on the install's other gateways.
pub async fn others(
    valkey: &Valkey,
    running: &Running,
    org: Uuid,
    project: Uuid,
    now: OffsetDateTime,
) -> Result<Vec<Snap>, Unreachable> {
    let mut pipe = redis::pipe();
    pipe.cmd("HGETALL").arg(running_key(valkey, project));
    let (written,): (HashMap<String, String>,) = query(valkey, &pipe).await?;
    let own = running.replica().to_string();
    let now = millis(now);
    let mut snaps = Vec::new();
    for (replica, value) in written {
        if replica == own {
            continue;
        }
        let Ok(w) = serde_json::from_str::<Written>(&value) else {
            continue;
        };
        if now.saturating_sub(w.at_ms) > ms(FRESH_FOR) {
            continue;
        }
        let since = u64::try_from(now.saturating_sub(w.at_ms)).unwrap_or(0);
        snaps.extend(
            w.snaps
                .into_iter()
                // Org ids come from the authenticated console; a project id names one project.
                .filter(|s| s.org == org && s.project == project)
                .map(|mut s| {
                    if !s.ended() {
                        s.elapsed_ms = s.elapsed_ms.saturating_add(since);
                    }
                    s
                }),
        );
    }
    Ok(snaps)
}

/// One round of writing this gateway's requests for the projects a console elsewhere watches.
/// `published` holds the projects written last round, whose lists are cleared once nobody
/// watches them or they have nothing left.
pub async fn publish_once(
    valkey: &Valkey,
    running: &Running,
    published: &mut HashSet<(Uuid, Uuid)>,
    now: OffsetDateTime,
    at: Instant,
) -> Result<(), Unreachable> {
    let mut projects: Vec<(Uuid, Uuid)> = running.projects(at).into_iter().collect();
    if projects.is_empty() && published.is_empty() {
        running.watched_elsewhere(false);
        return Ok(());
    }
    projects.sort_unstable();
    projects.truncate(MOST_PROJECTS);
    let own = running.replica().to_string();
    let mut watched = HashSet::new();
    if !projects.is_empty() {
        let mut pipe = redis::pipe();
        for (_, project) in &projects {
            pipe.cmd("HGETALL").arg(watch_key(valkey, *project));
        }
        let marks: Vec<HashMap<String, i64>> = query(valkey, &pipe).await?;
        let now = millis(now);
        for (p, marks) in projects.iter().zip(marks) {
            if marks.iter().any(|(r, until)| *r != own && *until > now) {
                watched.insert(*p);
            }
        }
    }
    running.watched_elsewhere(!watched.is_empty());
    let mut pipe = redis::pipe();
    for (org, project) in &watched {
        let w = Written {
            at_ms: millis(now),
            snaps: running.project(*org, *project, at),
        };
        let Ok(json) = serde_json::to_string(&w) else {
            continue;
        };
        let key = running_key(valkey, *project);
        pipe.cmd("HSET")
            .arg(&key)
            .arg(&own)
            .arg(json)
            .ignore()
            .cmd("PEXPIRE")
            .arg(&key)
            .arg(ms(KEPT_FOR))
            .ignore();
    }
    for (_, project) in published.difference(&watched) {
        pipe.cmd("HDEL")
            .arg(running_key(valkey, *project))
            .arg(&own)
            .ignore();
    }
    if !watched.is_empty() || !published.is_empty() {
        query::<()>(valkey, &pipe).await?;
    }
    *published = watched;
    Ok(())
}

/// Writes this gateway's requests for consoles on other gateways until shutdown, then clears
/// what it wrote.
pub fn spawn(state: AppState, shutdown: CancellationToken) {
    tokio::spawn(async move {
        let mut published = HashSet::new();
        let mut every = tokio::time::interval(EVERY);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => break,
                _ = every.tick() => {}
            }
            let now = state.clock.now();
            if let Err(e) = publish_once(
                &state.valkey,
                &state.running,
                &mut published,
                now,
                Instant::now(),
            )
            .await
            {
                tracing::debug!(error = %e, "cannot share running requests with the other gateways");
            }
        }
        if !published.is_empty() {
            let mut pipe = redis::pipe();
            let own = state.running.replica().to_string();
            for (_, project) in &published {
                pipe.cmd("HDEL")
                    .arg(running_key(&state.valkey, *project))
                    .arg(&own)
                    .ignore();
            }
            let _ = query::<()>(&state.valkey, &pipe).await;
        }
    });
}

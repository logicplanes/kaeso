//! Spike alerts: every quarter hour, the hour that just ended of each organization, project,
//! member and key against its own usual hour ([`kaeso_core::spikes`]). It reads the usage Kaeso
//! keeps by quarter hour anyway, so the request path pays nothing for it.

use std::collections::{BTreeMap, HashMap};

use kaeso_core::spikes::{self, FACTOR, HOURS, Metric, QUIET_MINUTES};
use kaeso_store::pg::spikes::{self as store, Used, Who};
use rust_decimal::prelude::ToPrimitive;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::jobs::{JobError, Ran};
use crate::services::notifications::system::{Spike, spiked};
use crate::state::AppState;

fn value(u: &Used, metric: Metric) -> f64 {
    match metric {
        Metric::Spend => u.cost.to_f64().unwrap_or_default(),
        Metric::Tokens => u.tokens as f64,
        Metric::Requests => u.requests as f64,
        Metric::Errors => u.errors as f64,
    }
}

/// The hour a run looks at: the four quarter hours that ended last.
pub fn hour_before(now: OffsetDateTime) -> (OffsetDateTime, OffsetDateTime) {
    let quarter = 15 * 60;
    let to =
        OffsetDateTime::from_unix_timestamp(now.unix_timestamp().div_euclid(quarter) * quarter)
            .unwrap_or(now);
    (to - Duration::hours(1), to)
}

// Every gateway runs the job; the first to start a quarter hour's run takes it, the others skip it.
async fn first_for(state: &AppState, to: OffsetDateTime) -> bool {
    let mut conn = state.valkey.conn();
    let set: Result<Option<String>, _> = redis::cmd("SET")
        .arg(
            state
                .valkey
                .key(&format!("spikes:ran:{}", to.unix_timestamp())),
        )
        .arg(1)
        .arg("NX")
        .arg("EX")
        .arg(7200)
        .query_async(&mut conn)
        .await;
    // Without Valkey every gateway runs it; `spike_incidents` still sends each spike once.
    set.map_or(true, |s| s.is_some())
}

pub async fn run(state: &AppState) -> Result<Ran, JobError> {
    let (from, to) = hour_before(state.clock.now());
    if !first_for(state, to).await {
        return Ok(Ran::idle("another gateway ran this quarter hour"));
    }
    let all = store::used_by_all(&state.pg, from, to).await?;
    // Only an hour above a floor can spike, so only the organizations with one read their week.
    let mut candidates: BTreeMap<(Uuid, Who), Vec<(Metric, f64)>> = BTreeMap::new();
    for (org, who, used) in &all {
        for metric in Metric::ALL {
            let v = value(used, metric);
            if v >= metric.floor() {
                candidates
                    .entry((*org, *who))
                    .or_default()
                    .push((metric, v));
            }
        }
    }
    let looked = candidates.len();
    let orgs: Vec<Uuid> = candidates
        .keys()
        .map(|(o, _)| *o)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    // One scan of their week, for every subject at once.
    let mut past: HashMap<(Uuid, Who), Vec<Used>> = HashMap::new();
    if !orgs.is_empty() {
        for (org, who, k, used) in store::used_by_hour(&state.pg, &orgs, from, HOURS).await? {
            if candidates.contains_key(&(org, who))
                && let Some(slot) = past
                    .entry((org, who))
                    .or_insert_with(|| vec![Used::default(); HOURS])
                    .get_mut(k)
            {
                *slot = used;
            }
        }
    }
    // A subject made a day before the hour has a past, even one quiet for a week: a key leaked
    // after days unused spikes from nothing. A member counts from their project.
    let subjects = if orgs.is_empty() {
        Vec::new()
    } else {
        store::made(&state.pg, &orgs).await?
    };
    let made: HashMap<(Uuid, Who), OffsetDateTime> = subjects
        .iter()
        .map(|(org, who, at, _)| ((*org, *who), *at))
        .collect();
    // The user or service account each key belongs to.
    let owner: HashMap<Who, Uuid> = subjects
        .iter()
        .filter_map(|(_, who, _, owner)| Some((*who, (*owner)?)))
        .collect();
    let old = |org: Uuid, who: Who| {
        let of = match who {
            Who::User(p, _) => Who::Project(p),
            w => w,
        };
        made.get(&(org, of))
            .is_some_and(|at| *at <= from - Duration::days(1))
    };
    let empty = vec![Used::default(); HOURS];
    // Each subject's spikes, the first metric of each family only: spend before tokens before
    // requests, as `Metric::ALL` orders them.
    let mut found: BTreeMap<(Uuid, Who, &'static str), (Metric, f64, f64)> = BTreeMap::new();
    for ((org, who), metrics) in candidates {
        let week = past.get(&(org, who)).unwrap_or(&empty);
        let had_past = week.iter().skip(23).any(|u| u.requests > 0) || old(org, who);
        for (metric, now) in metrics {
            let hours: Vec<f64> = week.iter().map(|u| value(u, metric)).collect();
            let Some(usual) = spikes::usual(&hours, had_past) else {
                continue;
            };
            if spikes::spikes(metric, now, &usual) {
                found
                    .entry((org, who, metric.family()))
                    .or_insert((metric, now, usual.value()));
            }
        }
    }
    // One alert per spike: when a key or member spikes, its project's and organization's
    // spike is the same one, so only the narrowest subjects alert. A member's spike is their key's
    // only when the key is theirs.
    let narrower = |org: Uuid, who: Who, family: &str| {
        found.keys().any(|(o, w, f)| {
            *o == org
                && *f == family
                && match (who, w) {
                    (Who::Org, w) => *w != Who::Org,
                    (
                        Who::Project(p),
                        Who::User(q, _) | Who::ServiceAccount(q, _) | Who::Key(q, _),
                    ) => p == *q,
                    (Who::User(p, m) | Who::ServiceAccount(p, m), Who::Key(q, _)) => {
                        p == *q && owner.get(w) == Some(&m)
                    }
                    _ => false,
                }
        })
    };
    let mut alerted = 0;
    for (&(org, who, family), &(metric, now, usual)) in &found {
        // Every spike is noted, so one that goes on after its narrower ones ended doesn't alert.
        let new = store::spiking(&state.pg, (org, who), family, to, QUIET_MINUTES)
            .await?
            .is_some();
        if !new || narrower(org, who, family) {
            continue;
        }
        metrics::counter!(crate::metrics::SPIKES, "metric" => metric.as_str()).increment(1);
        spiked(
            state,
            &Spike {
                org,
                who,
                metric,
                now,
                usual,
                from,
                to,
            },
        )
        .await;
        alerted += 1;
    }
    store::forget_before(&state.pg, to - Duration::days(30)).await?;
    Ok(Ran::of(
        format!("{alerted} spikes of {looked} subjects over the floor (×{FACTOR})"),
        alerted > 0,
    ))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::hour_before;

    #[test]
    fn a_run_looks_at_the_four_quarters_that_ended_last() {
        assert_eq!(
            hour_before(datetime!(2026-12-20 10:07:31 UTC)),
            (
                datetime!(2026-12-20 09:00 UTC),
                datetime!(2026-12-20 10:00 UTC)
            )
        );
        assert_eq!(
            hour_before(datetime!(2026-12-20 10:15 UTC)),
            (
                datetime!(2026-12-20 09:15 UTC),
                datetime!(2026-12-20 10:15 UTC)
            )
        );
    }
}

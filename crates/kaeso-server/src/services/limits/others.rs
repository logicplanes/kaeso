//! What the other gateways have counted but not written yet, for a counter built from PostgreSQL.
//!
//! The gateway that builds a counter first marks it (`MARK`), so charges that find it missing are
//! kept beside the mark under the write their usage goes out with. Then it asks the others, on a
//! channel of their own, to write what they hold. Their answers name the writes PostgreSQL has by
//! then; the statement that sums the usage says which of those it holds, and the kept charges of
//! every other write are added. So each request counts once, whichever gateway it ended on.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures::future::{BoxFuture, FutureExt, Shared};
use kaeso_store::valkey::Invalidation;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::state::AppState;

/// The channel the gateways ask each other on. A release that doesn't know it isn't counted among
/// those who heard a question, so nobody waits for it. It is not the invalidations' channel, where
/// such a release would drop its caches at a message it can't read.
pub const CHANNEL: &str = "usage-asks";

// A request that needs the counter waits this long at most. A write normally takes milliseconds.
const PATIENCE: Duration = Duration::from_secs(1);
// How long a gateway that didn't answer isn't waited for again.
const SILENCE: Duration = Duration::from_secs(30);

/// What the others said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    /// Writes of theirs that PostgreSQL has.
    pub written: Vec<Uuid>,
    /// Gateways whose last seconds may be missing: they didn't answer in time, couldn't write or
    /// are of a release that doesn't know the question.
    pub missing: usize,
}

#[derive(Debug)]
pub struct Others {
    me: Uuid,
    listening: AtomicBool,
    asks: Mutex<HashMap<Uuid, mpsc::UnboundedSender<Option<Vec<Uuid>>>>>,
    // How many gateways didn't answer lately, and until when they aren't waited for.
    silent: Mutex<Option<(usize, Instant)>>,
    // The last question, out or answered.
    latest: Mutex<Option<Question>>,
    marking: tokio::sync::Mutex<()>,
}

impl Default for Others {
    fn default() -> Others {
        Others {
            me: Uuid::now_v7(),
            listening: AtomicBool::new(false),
            asks: Mutex::default(),
            silent: Mutex::default(),
            latest: Mutex::default(),
            marking: tokio::sync::Mutex::default(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Others {
    /// What this gateway marks counters with.
    pub(super) fn mark(&self) -> String {
        self.me.to_string()
    }

    pub fn is_listening(&self) -> bool {
        self.listening.load(Ordering::Acquire)
    }

    fn silent(&self) -> usize {
        let mut silent = lock(&self.silent);
        match *silent {
            Some((n, until)) if Instant::now() < until => n,
            _ => {
                *silent = None;
                0
            }
        }
    }
}

// Forgets a question however its asker ends, also one whose request was dropped.
struct Asked<'a>(&'a Others, Uuid);

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        lock(&self.0.asks).remove(&self.1);
    }
}

type Question = Shared<BoxFuture<'static, Heard>>;

/// Held from marking counters until their question is noted, so a request that finds this
/// gateway's mark never takes the answer to a question from before it.
pub(super) struct Marking<'a> {
    state: &'a AppState,
    _turn: tokio::sync::MutexGuard<'a, ()>,
}

pub(super) async fn marking(state: &AppState) -> Marking<'_> {
    Marking {
        state,
        _turn: state.others.marking.lock().await,
    }
}

impl Marking<'_> {
    /// Has the other gateways write what they counted, for counters that were just marked or that
    /// another gateway has marked.
    pub(super) fn ask(self) -> Question {
        let state = self.state.clone();
        // On its own task, so a request that is dropped doesn't end a question others share.
        let asked = tokio::spawn(async move { put(&state).await });
        let question = asked.map(Result::unwrap_or_default).boxed().shared();
        *lock(&self.state.others.latest) = Some(question.clone());
        question
    }

    /// This gateway's latest question, for counters it had marked before: it went out after their
    /// marks, so they need none of their own.
    pub(super) fn latest(self) -> Question {
        let latest = lock(&self.state.others.latest).clone();
        latest.unwrap_or_else(|| self.ask())
    }
}

// Asks, and waits for the answers for `PATIENCE` at most.
async fn put(state: &AppState) -> Heard {
    let others = &state.others;
    let nonce = Uuid::now_v7();
    let (tx, mut rx) = mpsc::unbounded_channel();
    lock(&others.asks).insert(nonce, tx);
    let _asked = Asked(others, nonce);
    let began = Instant::now();
    let message = format!("ask:{}:{nonce}", others.me);
    let (heard, unaware) = match state.valkey.ask(CHANNEL, &message).await {
        Ok((heard, all)) => (
            heard.saturating_sub(usize::from(others.is_listening())),
            all.saturating_sub(heard),
        ),
        Err(e) => {
            tracing::warn!(error = %e, "cannot ask the other gateways for the usage they haven't written");
            return Heard::default();
        }
    };
    let mut out = Heard {
        missing: unaware,
        ..Heard::default()
    };
    if heard == 0 {
        return out;
    }
    let awaited = heard.saturating_sub(others.silent());
    let mut answers = 0;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while answers < awaited {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(answer)) => {
                answers += 1;
                match answer {
                    Some(written) => out.written.extend(written),
                    None => out.missing += 1,
                }
            }
            Ok(None) | Err(_) => break,
        }
    }
    let quiet = heard - answers.min(heard);
    out.missing += quiet;
    if answers < awaited {
        *lock(&others.silent) = Some((quiet, Instant::now() + SILENCE));
        tracing::warn!(
            gateways = heard,
            silent = quiet,
            "another gateway did not say in time what usage it holds; the budgets rebuilt now may lack its last seconds for a moment"
        );
    }
    tracing::debug!(
        gateways = heard,
        missing = out.missing,
        took_us = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX),
        "asked the other gateways for their usage"
    );
    out
}

// Writes what this gateway holds and names its latest writes, or says that it couldn't.
async fn answer(state: AppState, asker: String) {
    let said = match tokio::time::timeout(PATIENCE, crate::services::usage::flush(&state)).await {
        Ok(Ok(_)) => {
            let ids = state.usage.latest_writes();
            let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
            format!("wrote:{asker}:{}", ids.join(","))
        }
        Ok(Err(_)) | Err(_) => format!("failed:{asker}"),
    };
    if let Err(e) = state.valkey.ask(CHANNEL, &said).await {
        tracing::warn!(error = %e, "cannot answer another gateway");
    }
}

/// Listens for questions and answers until the gateway stops.
pub fn listen(state: &AppState) {
    let mut rx = state.valkey.subscribe(CHANNEL);
    let state = state.clone();
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            let message = match event {
                Invalidation::Connected => {
                    state.others.listening.store(true, Ordering::Release);
                    continue;
                }
                Invalidation::Disconnected => {
                    state.others.listening.store(false, Ordering::Release);
                    continue;
                }
                Invalidation::Message(m) => m,
            };
            let mut parts = message.splitn(3, ':');
            let (kind, id) = (parts.next(), parts.next().and_then(|id| id.parse().ok()));
            match (kind, id, parts.next()) {
                (Some("ask"), Some(asker), Some(nonce)) if asker != state.others.me => {
                    tokio::spawn(answer(state.clone(), nonce.to_owned()));
                }
                (Some("wrote"), Some(nonce), Some(ids)) => {
                    let ids = ids.split(',').filter_map(|id| id.parse().ok()).collect();
                    tell(&state, nonce, Some(ids));
                }
                (Some("failed"), Some(nonce), None) => tell(&state, nonce, None),
                _ => {}
            }
        }
    });
}

fn tell(state: &AppState, nonce: Uuid, answer: Option<Vec<Uuid>>) {
    if let Some(tx) = lock(&state.others.asks).get(&nonce) {
        let _ = tx.send(answer);
    }
}

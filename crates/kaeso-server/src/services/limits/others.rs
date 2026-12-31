//! What the other gateways have counted but not written yet, for counters built from PostgreSQL.
//!
//! A gateway that needs counters built marks them first (`MARK`), so charges that find them missing
//! are kept beside the mark under the write their usage goes out with. Then it asks the others, on
//! a channel of their own, to write what they hold. Their answers name the writes PostgreSQL has by
//! then; the statement that sums the usage says which of those it holds, and the kept charges of
//! every other write are added. So each request counts once, whichever gateway it ended on.
//!
//! When a day begins, every budget's counter is missing at once. So a gateway has one question out
//! at a time, and whoever needs one meanwhile shares the next; and a gateway that is asked several
//! times before a write begins answers them all with that one.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures::future::{BoxFuture, FutureExt, Shared};
use kaeso_core::limits::Limit;
use kaeso_store::valkey::Invalidation;
use time::OffsetDateTime;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use uuid::Uuid;

use super::valkey::ValkeyCounters;
use crate::state::AppState;

/// The channel the gateways ask each other on. A release that doesn't know it isn't counted among
/// those who heard a question, so nobody waits for it. It is not the invalidations' channel, where
/// such a release would drop its caches at a message it can't read.
pub const CHANNEL: &str = "usage-asks";

// A request that needs the counter waits this long at most. A write normally takes milliseconds.
const PATIENCE: Duration = Duration::from_secs(1);
// How long a gateway that didn't answer isn't waited for again.
const SILENCE: Duration = Duration::from_secs(30);
// Counters a question marks in one script, so none of them keeps Valkey from others for long.
const MARKED_AT_ONCE: usize = 500;

/// What the others said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    /// Writes of theirs that PostgreSQL has.
    pub written: Vec<Uuid>,
    /// Gateways whose last seconds may be missing: they didn't answer in time, couldn't write or
    /// are of a release that doesn't know the question.
    pub missing: usize,
}

impl Heard {
    /// The question couldn't be put, so what the others hold is unknown.
    pub(super) fn unknown() -> Heard {
        Heard {
            missing: 1,
            ..Heard::default()
        }
    }
}

#[derive(Debug)]
pub struct Others {
    me: Uuid,
    listening: AtomicBool,
    asks: Mutex<HashMap<Uuid, mpsc::UnboundedSender<Option<Vec<Uuid>>>>>,
    // How many gateways didn't answer lately, and until when they aren't waited for.
    silent: Mutex<Option<(usize, Instant)>>,
    rounds: Mutex<Rounds>,
    // Held by the question that is out.
    turn: tokio::sync::Mutex<()>,
    // The questions of others this gateway hasn't begun a write for.
    asked: Mutex<Vec<String>>,
    raises: Mutex<Raises>,
}

#[derive(Debug, Default)]
struct Rounds {
    out: Option<Round>,
    next: Option<Round>,
}

// A question with the counters it marks before it goes out.
#[derive(Debug)]
struct Round {
    counters: HashSet<String>,
    question: Question,
}

type Question = Shared<BoxFuture<'static, Heard>>;

#[derive(Debug, Default)]
struct Raises {
    waiting: VecDeque<Raise>,
    worker: Option<JoinHandle<()>>,
}

// A counter that was built without what some gateway held, to be compared once more.
#[derive(Debug)]
struct Raise {
    due: tokio::time::Instant,
    project: Uuid,
    limit: Limit,
    at: OffsetDateTime,
    tries: u8,
}

impl Default for Others {
    fn default() -> Others {
        Others {
            me: Uuid::now_v7(),
            listening: AtomicBool::new(false),
            asks: Mutex::default(),
            silent: Mutex::default(),
            rounds: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
            asked: Mutex::default(),
            raises: Mutex::default(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Others {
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

/// Marks `counters`, which are missing, and has the other gateways write what they hold.
pub(super) async fn hear(from: &ValkeyCounters, counters: Vec<String>) -> Heard {
    question_for(from, counters).await
}

fn question_for(from: &ValkeyCounters, counters: Vec<String>) -> Question {
    let mut rounds = lock(&from.others.rounds);
    // The question that is out marks them too, so its answer is as good for this caller.
    if let Some(out) = &rounds.out
        && counters.iter().all(|c| out.counters.contains(c))
    {
        return out.question.clone();
    }
    let next = rounds.next.get_or_insert_with(|| {
        let from = from.clone();
        // On its own task, so a request that is dropped doesn't end a question others share.
        let put = tokio::spawn(async move { put_next(&from).await });
        Round {
            counters: HashSet::new(),
            question: put
                .map(|heard| heard.unwrap_or_else(|_| Heard::unknown()))
                .boxed()
                .shared(),
        }
    });
    next.counters.extend(counters);
    next.question.clone()
}

// The question that is out is over, however its task ends.
struct Out<'a>(&'a Others);

impl Drop for Out<'_> {
    fn drop(&mut self) {
        lock(&self.0.rounds).out = None;
    }
}

async fn put_next(from: &ValkeyCounters) -> Heard {
    let others = &from.others;
    let _turn = others.turn.lock().await;
    let counters: Vec<String> = {
        let mut rounds = lock(&others.rounds);
        rounds.out = rounds.next.take();
        let out = rounds.out.as_ref();
        out.map_or_else(Vec::new, |r| r.counters.iter().cloned().collect())
    };
    let _out = Out(others);
    for some in counters.chunks(MARKED_AT_ONCE) {
        if let Err(e) = from.mark(some).await {
            tracing::warn!(error = %e, "cannot mark the budgets that are being rebuilt");
            return Heard::unknown();
        }
    }
    put(from).await
}

// Asks, and waits for the answers for `PATIENCE` at most.
async fn put(from: &ValkeyCounters) -> Heard {
    let others = &from.others;
    let nonce = Uuid::now_v7();
    let (tx, mut rx) = mpsc::unbounded_channel();
    lock(&others.asks).insert(nonce, tx);
    let _asked = Asked(others, nonce);
    let began = Instant::now();
    let message = format!("ask:{}:{nonce}", others.me);
    let asking = from.valkey.ask(CHANNEL, &message);
    let (heard, unaware) = match tokio::time::timeout(super::valkey::VALKEY_DEADLINE, asking).await
    {
        Ok(Ok((heard, all))) => (
            heard.saturating_sub(usize::from(others.is_listening())),
            all.saturating_sub(heard),
        ),
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "cannot ask the other gateways for the usage they haven't written");
            return Heard::unknown();
        }
        Err(_) => {
            tracing::warn!(
                "cannot ask the other gateways for the usage they haven't written: Valkey did not answer in time"
            );
            return Heard::unknown();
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

// Writes what this gateway holds and names its latest writes, or says that it couldn't. Every
// question that came before the write begins is answered with it, so those that wait for their turn
// behind it find nothing left to do.
async fn answer(state: AppState, nonce: String) {
    let asked = || std::mem::take(&mut *lock(&state.others.asked));
    let mut answers = Vec::new();
    let writing = crate::services::usage::flush_if(&state, || {
        answers = asked();
        !answers.is_empty()
    });
    let wrote = match tokio::time::timeout(PATIENCE, writing).await {
        Ok(Ok(None)) => return,
        Ok(Ok(Some(_))) => true,
        Ok(Err(_)) | Err(_) => false,
    };
    // The write before it took too long. Another may have taken the question along by now, and an
    // answer more would pass for another gateway's.
    if answers.is_empty() {
        let mut asked = lock(&state.others.asked);
        let Some(at) = asked.iter().position(|n| *n == nonce) else {
            return;
        };
        answers.push(asked.swap_remove(at));
    }
    let asked = answers.join(",");
    let said = if wrote {
        let ids = state.usage.latest_writes();
        let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
        format!("wrote:{asked}:{}", ids.join(","))
    } else {
        format!("failed:{asked}")
    };
    if let Err(e) = state.valkey.ask(CHANNEL, &said).await {
        tracing::warn!(error = %e, "cannot answer another gateway");
    }
}

// How often a comparison that failed is made again, and how many are made at once.
const RAISE_TRIES: u8 = 40;
const RAISED_AT_ONCE: usize = 4;

/// Compares a counter that was built without an answer of every gateway once more, when those have
/// written. One worker goes through all that wait, so a day's first minutes don't end in thousands
/// of comparisons at one moment.
pub(super) fn raise_later(from: &ValkeyCounters, project: Uuid, limit: &Limit, at: OffsetDateTime) {
    enqueue(
        from,
        Raise {
            due: tokio::time::Instant::now() + super::valkey::RAISED_AFTER,
            project,
            limit: limit.clone(),
            at,
            tries: 1,
        },
    );
}

fn enqueue(from: &ValkeyCounters, raise: Raise) {
    let mut raises = lock(&from.others.raises);
    raises.waiting.push_back(raise);
    if raises.worker.as_ref().is_none_or(JoinHandle::is_finished) {
        raises.worker = Some(tokio::spawn(raise_all(from.clone())));
    }
}

async fn raise_all(from: ValkeyCounters) {
    loop {
        let next = {
            let mut raises = lock(&from.others.raises);
            let Some(first) = raises.waiting.front() else {
                raises.worker = None;
                return;
            };
            first.due
        };
        tokio::time::sleep_until(next).await;
        let now = tokio::time::Instant::now();
        let due: Vec<Raise> = {
            let waiting = &mut lock(&from.others.raises).waiting;
            let n = waiting.iter().take_while(|r| r.due <= now).count();
            waiting.drain(..n.min(RAISED_AT_ONCE)).collect()
        };
        let raised = due.into_iter().map(|r| {
            let from = &from;
            async move {
                let done = from.raise(r.project, &r.limit, r.at).await;
                (r, done.err())
            }
        });
        for (raise, failed) in futures::future::join_all(raised).await {
            let Some(e) = failed else { continue };
            if raise.tries < RAISE_TRIES {
                enqueue(
                    &from,
                    Raise {
                        due: now + super::valkey::RAISED_AFTER,
                        tries: raise.tries + 1,
                        ..raise
                    },
                );
            } else {
                tracing::warn!(error = %e, limit = %raise.limit.id, "cannot read again what a budget used");
            }
        }
    }
}

/// Listens for questions and answers until the gateway stops.
pub fn listen(state: &AppState) {
    let mut rx = state.valkey.subscribe(CHANNEL);
    let (state, me) = (state.clone(), state.others.me.to_string());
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
            match (parts.next(), parts.next(), parts.next()) {
                (Some("ask"), Some(asker), Some(nonce)) if asker != me => {
                    lock(&state.others.asked).push(nonce.to_owned());
                    tokio::spawn(answer(state.clone(), nonce.to_owned()));
                }
                (Some("wrote"), Some(asked), Some(ids)) => {
                    let ids = ids.split(',').filter_map(|id| id.parse().ok()).collect();
                    tell(&state, asked, Some(ids));
                }
                (Some("failed"), Some(asked), None) => tell(&state, asked, None),
                _ => {}
            }
        }
    });
}

fn tell(state: &AppState, asked: &str, answer: Option<Vec<Uuid>>) {
    let asks = lock(&state.others.asks);
    for nonce in asked.split(',').filter_map(|n| n.parse().ok()) {
        if let Some(tx) = asks.get(&nonce) {
            let _ = tx.send(answer.clone());
        }
    }
}

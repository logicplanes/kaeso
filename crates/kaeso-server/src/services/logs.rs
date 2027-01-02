use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use futures::future::BoxFuture;
use kaeso_codecs::gemini::GeminiAction;
use kaeso_core::id::RequestId;
use kaeso_kpp::{DialectId, Reply, RequestKind, Response};
use kaeso_store::StoreError;
use kaeso_store::clickhouse::logs::{self as ch, ContentRow, LogRow};
use kaeso_store::clickhouse::parts::{self as ch_parts, PartRow};
use kaeso_store::clickhouse::tool_calls::{self, ToolCallContentRow, ToolCallRow};
use kaeso_store::pg::log_jobs::{self, LogSettings};
use rust_decimal::Decimal;
use time::OffsetDateTime;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::model_api::hooks::{Outcome, Sink};
use crate::reads::PgReads;
use crate::services::feedback::Scored;
use crate::services::log_media::{self, Keep};
use crate::services::log_parts::{self, Cuts};
use crate::services::usage::{Price, Priced};
use crate::state::{AppState, CoreState};

const WRITE_RETRY_WAIT: Duration = Duration::from_secs(2);
// At shutdown, between two looks at rows that wait for their project's settings.
const LAST_LOOK_WAIT: Duration = Duration::from_millis(100);
const FULL_WARNED_EVERY: Duration = Duration::from_secs(60);
// ClickHouse's client sets no timeouts of its own, so a stalled server would hold the writer, and
// the batch it took, until the gateway restarts.
const WRITE_DEADLINE: Duration = Duration::from_secs(60);

struct Entry {
    seq: u64,
    log: Option<Box<LogRow>>,
    content: Option<Box<ContentRow>>,
    parts: Vec<PartRow>,
    call: Option<Box<ToolCallRow>>,
    call_content: Option<Box<ToolCallContentRow>>,
    size: u64,
    // A write took it before and failed or ran out of time, after ClickHouse may have stored it.
    retried: bool,
}

impl Entry {
    fn holds_any(&self) -> bool {
        self.log.is_some()
            || self.content.is_some()
            || !self.parts.is_empty()
            || self.call.is_some()
            || self.call_content.is_some()
    }
}

// A finished request or tool call whose project's log settings can't be read right now. They say
// whether it is logged and what of it, so it waits as it came until PostgreSQL answers again.
enum Finished {
    Request {
        outcome: Box<Outcome>,
        body: Option<Bytes>,
        cuts: Cuts,
    },
    Call {
        row: Box<ToolCallRow>,
        content: Option<(String, String)>,
    },
}

struct Undecided {
    what: Finished,
    size: u64,
}

struct Counted(u64);

impl std::io::Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn json_bytes(value: &impl serde::Serialize) -> u64 {
    let mut counted = Counted(0);
    // Only the count is wanted, and nothing here can fail to be written.
    let _ = serde_json::to_writer(&mut counted, value);
    counted.0
}

impl Finished {
    fn size(&self) -> u64 {
        match self {
            Finished::Request { outcome, body, .. } => {
                held::<Undecided>()
                    + held::<Outcome>()
                    + body.as_ref().map_or(0, Bytes::len) as u64
                    + outcome
                        .prompt
                        .as_ref()
                        .and_then(|p| p.variables.as_ref())
                        .map_or(0, String::len) as u64
                    + outcome.reply.as_ref().map_or(0, json_bytes)
                    + outcome.media_reply.as_ref().map_or(0, json_bytes)
                    + outcome.media_reply_logged.as_ref().map_or(0, String::len) as u64
            }
            Finished::Call { row, content } => {
                let content = content.as_ref().map_or(0, |(a, r)| a.len() + r.len());
                held::<Undecided>()
                    + held::<ToolCallRow>()
                    + (content + row.error_message.len()) as u64
            }
        }
    }
}

// Every finished request lands here, so the queue is split per worker thread; rows carry a
// sequence number so taking and trimming still go oldest first across all shards.
const SHARDS: usize = 16;

type PartKey = (Uuid, ch_parts::Hash);

// The text of a part that entries wait or are written with: an agent resends its whole history
// each turn, so until a part is written, every request that names it would hold a copy of its own.
struct Waiting {
    body: Arc<str>,
    queued: usize,
}

#[derive(Default)]
pub struct Buffer {
    shards: [Mutex<VecDeque<Entry>>; SHARDS],
    // Locked with nothing else locked after it.
    parts: Mutex<HashMap<PartKey, Waiting>>,
    next: AtomicU64,
    rows: AtomicUsize,
    bytes: AtomicU64,
    dropped: AtomicU64,
    failing: std::sync::atomic::AtomicBool,
    disk_full: std::sync::atomic::AtomicBool,
    wake: Notify,
    // Held by the background writer from taking a batch until the batch is written or queued
    // again: once the queues are empty, the last flush at shutdown waits here for that write.
    writing: tokio::sync::Mutex<()>,
    // The rows taken by writes still under way.
    in_write: AtomicUsize,
    undecided: Mutex<VecDeque<Undecided>>,
    // Those in `undecided` and the ones being looked at again.
    waiting_for_settings: AtomicUsize,
    // The log entries of writes under way, by sequence number, until their insert returns or
    // they are queued again. Taking a batch, queuing it again and looking an entry up all hold
    // this lock, so a lookup sees each entry queued, here, or (once released) in ClickHouse.
    being_written: Mutex<HashMap<u64, Scored>>,
}

impl std::fmt::Debug for Buffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Buffer")
            .field("bytes", &self.bytes.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

enum Left {
    // For a write, which holds the parts until it ends, for the entries that arrive meanwhile.
    ToWrite,
    Dropped,
}

fn part_bytes(body: &str) -> u64 {
    body.len() as u64 + held::<(PartKey, Waiting)>()
}

type Shard<'a> = MutexGuard<'a, VecDeque<Entry>>;

fn oldest(shards: &mut [Shard<'_>]) -> Option<Entry> {
    let mut queues: Vec<&mut VecDeque<Entry>> = shards.iter_mut().map(|q| &mut **q).collect();
    oldest_of(&mut queues)
}

fn oldest_of<Q: std::borrow::BorrowMut<VecDeque<Entry>>>(queues: &mut [Q]) -> Option<Entry> {
    let mut first: Option<(u64, usize)> = None;
    for (i, q) in queues.iter().enumerate() {
        if let Some(e) = q.borrow().front()
            && first.is_none_or(|(seq, _)| e.seq < seq)
        {
            first = Some((e.seq, i));
        }
    }
    first
        .and_then(|(_, i)| queues.get_mut(i))
        .and_then(|q| q.borrow_mut().pop_front())
}

impl Buffer {
    fn lock_all(&self) -> Vec<Shard<'_>> {
        self.shards
            .iter()
            .map(|q| q.lock().unwrap_or_else(PoisonError::into_inner))
            .collect()
    }

    // The counters grow before a row is queued and shrink after it leaves, so they never
    // fall below what the queues hold. A part counts once, however many rows wait with it.
    fn counted(&self, e: &mut Entry) {
        self.rows.fetch_add(1, Ordering::Relaxed);
        self.bytes
            .fetch_add(e.size + self.parts_queued(&mut e.parts), Ordering::Relaxed);
    }

    fn uncounted(&self, e: &Entry, then: Left) {
        self.rows.fetch_sub(1, Ordering::Relaxed);
        self.bytes
            .fetch_sub(e.size + self.parts_left(&e.parts, then), Ordering::Relaxed);
    }

    fn lock_parts(&self) -> MutexGuard<'_, HashMap<PartKey, Waiting>> {
        self.parts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // Returns the bytes of the parts no queued row held before.
    fn parts_queued(&self, rows: &mut [PartRow]) -> u64 {
        if rows.is_empty() {
            return 0;
        }
        let mut waiting = self.lock_parts();
        let mut added = 0;
        for row in rows {
            let part = waiting
                .entry((row.project_id, row.hash))
                .or_insert_with(|| Waiting {
                    body: row.body.clone(),
                    queued: 0,
                });
            row.body = part.body.clone();
            if part.queued == 0 {
                added += part_bytes(&part.body);
            }
            part.queued += 1;
        }
        added
    }

    // Returns the bytes of the parts no queued row holds any more.
    fn parts_left(&self, rows: &[PartRow], then: Left) -> u64 {
        if rows.is_empty() {
            return 0;
        }
        let mut waiting = self.lock_parts();
        let mut freed = 0;
        for row in rows {
            let key = (row.project_id, row.hash);
            let Some(part) = waiting.get_mut(&key) else {
                continue;
            };
            part.queued = part.queued.saturating_sub(1);
            if part.queued == 0 {
                freed += part_bytes(&part.body);
                if matches!(then, Left::Dropped) {
                    waiting.remove(&key);
                }
            }
        }
        freed
    }

    // The parts of a write that ended, but for those that rows wait with again.
    fn release_parts(&self, keys: &[PartKey]) {
        if keys.is_empty() {
            return;
        }
        let mut waiting = self.lock_parts();
        for key in keys {
            if waiting.get(key).is_some_and(|part| part.queued == 0) {
                waiting.remove(key);
            }
        }
    }

    // Texts of `body` to keep, each the one that other entries hold already where there is one.
    fn shared(
        &self,
        project: Uuid,
        body: &[u8],
        parts: &[(ch_parts::Hash, Range<usize>)],
    ) -> Vec<Arc<str>> {
        let held: Vec<Option<Arc<str>>> = {
            let waiting = self.lock_parts();
            parts
                .iter()
                .map(|(hash, _)| waiting.get(&(project, *hash)).map(|p| p.body.clone()))
                .collect()
        };
        parts
            .iter()
            .zip(held)
            .map(|((_, at), held)| {
                held.unwrap_or_else(|| {
                    Arc::from(String::from_utf8_lossy(
                        body.get(at.clone()).unwrap_or_default(),
                    ))
                })
            })
            .collect()
    }

    fn push(&self, mut entry: Entry, cap: u64, flush_rows: usize) {
        entry.seq = self.next.fetch_add(1, Ordering::Relaxed);
        self.counted(&mut entry);
        let shard = crate::shard::of_this_thread(SHARDS);
        if let Some(q) = self.shards.get(shard) {
            q.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_back(entry);
        }
        if self.bytes.load(Ordering::Relaxed) > cap {
            self.trim(&mut self.lock_all(), cap);
        }
        let rows = self.len();
        self.gauges(rows);
        if rows >= flush_rows {
            self.wake.notify_one();
        }
    }

    // What waits for its project's settings goes first: the others may be written right away.
    fn trim(&self, shards: &mut [Shard<'_>], cap: u64) {
        while self.bytes.load(Ordering::Relaxed) > cap {
            let undecided = self.lock_undecided().pop_front();
            if let Some(old) = undecided {
                self.bytes.fetch_sub(old.size, Ordering::Relaxed);
                self.waiting_for_settings.fetch_sub(1, Ordering::SeqCst);
            } else if let Some(old) = oldest(shards) {
                self.uncounted(&old, Left::Dropped);
            } else {
                break;
            }
            self.dropped.fetch_add(1, Ordering::Relaxed);
            metrics::counter!(crate::metrics::LOG_ROWS_DROPPED).increment(1);
        }
    }

    fn lock_undecided(&self) -> MutexGuard<'_, VecDeque<Undecided>> {
        self.undecided
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_for_settings(&self, what: Finished, cap: u64) {
        let size = what.size();
        self.waiting_for_settings.fetch_add(1, Ordering::SeqCst);
        self.bytes.fetch_add(size, Ordering::Relaxed);
        self.lock_undecided().push_back(Undecided { what, size });
        if self.bytes.load(Ordering::Relaxed) > cap {
            self.trim(&mut self.lock_all(), cap);
        }
        self.gauges(self.len());
    }

    fn gauges(&self, rows: usize) {
        metrics::gauge!(crate::metrics::LOG_BUFFER_ROWS).set(rows as f64);
        metrics::gauge!(crate::metrics::LOG_BUFFER_BYTES)
            .set(self.bytes.load(Ordering::Relaxed) as f64);
    }

    // Each shard's queue is swapped out under its lock, and the oldest rows across them are merged
    // with no queue locked: a request that finishes meanwhile never waits for the merge.
    fn take(&self, max: usize) -> Vec<Entry> {
        let mut being_written = self.lock_being_written();
        let mut queues: Vec<VecDeque<Entry>> = self
            .shards
            .iter()
            .map(|q| std::mem::take(&mut *q.lock().unwrap_or_else(PoisonError::into_inner)))
            .collect();
        let held: usize = queues.iter().map(VecDeque::len).sum();
        let mut batch = Vec::with_capacity(max.min(held));
        while batch.len() < max {
            let Some(e) = oldest_of(&mut queues) else {
                break;
            };
            batch.push(e);
        }
        for (q, mut rest) in self.shards.iter().zip(queues) {
            if rest.is_empty() {
                continue;
            }
            let mut q = q.lock().unwrap_or_else(PoisonError::into_inner);
            rest.append(&mut q);
            *q = rest;
        }
        being_written.extend(
            batch
                .iter()
                .filter_map(|e| e.log.as_deref().map(|l| (e.seq, Scored::from(l)))),
        );
        drop(being_written);
        // The rows count as being written before they stop counting as queued, so `held` never
        // misses them in between.
        self.in_write.fetch_add(batch.len(), Ordering::SeqCst);
        for e in &batch {
            self.uncounted(e, Left::ToWrite);
        }
        self.gauges(self.len());
        batch
    }

    // Each row goes back to its place in sequence order, whichever of two failed writes returns
    // first: trimming drops the oldest by the front of each queue.
    fn put_back(&self, mut batch: Vec<Entry>, cap: u64) {
        // Before the locks a finished request waits for, since a batch can name very many parts.
        for e in &mut batch {
            self.counted(e);
        }
        let mut being_written = self.lock_being_written();
        let mut shards = self.lock_all();
        for e in batch {
            if e.log.is_some() {
                being_written.remove(&e.seq);
            }
            let shard = usize::try_from(e.seq % SHARDS as u64).unwrap_or(0);
            if let Some(q) = shards.get_mut(shard) {
                let at = q.partition_point(|held| held.seq < e.seq);
                q.insert(at, e);
            }
        }
        self.trim(&mut shards, cap);
        drop(shards);
        drop(being_written);
        self.gauges(self.len());
    }

    fn lock_being_written(&self) -> MutexGuard<'_, HashMap<u64, Scored>> {
        self.being_written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn release(&self, seqs: &[u64]) {
        let mut being_written = self.lock_being_written();
        for seq in seqs {
            being_written.remove(seq);
        }
    }

    /// A request whose log entry is still waiting to be written, or is being written.
    pub fn waiting(&self, org: Uuid, project: Uuid, request: Uuid) -> Option<Scored> {
        let is = |s: &Scored| s.request_id == request && s.org_id == org && s.project_id == project;
        let being_written = self.lock_being_written();
        self.shards
            .iter()
            .find_map(|q| {
                q.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .iter()
                    .filter_map(|e| e.log.as_deref().map(Scored::from))
                    .find(is)
            })
            .or_else(|| being_written.values().copied().find(is))
    }

    /// Whether a log entry still waiting in the queues matches.
    pub fn queued(&self, matches: impl Fn(&LogRow) -> bool) -> bool {
        self.shards.iter().any(|q| {
            q.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .filter_map(|e| e.log.as_deref())
                .any(&matches)
        })
    }

    /// Waits, at most `within`, for the background writer's write under way to end, after which
    /// the entries it took from the queues are in ClickHouse; `false` when it didn't end in time.
    pub async fn write_ended(&self, within: Duration) -> bool {
        tokio::time::timeout(within, self.writing.lock())
            .await
            .is_ok()
    }

    pub fn len(&self) -> usize {
        self.rows.load(Ordering::Relaxed)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rows not known to be written yet: those waiting, also for their project's settings, and
    /// those of writes under way.
    pub fn held(&self) -> usize {
        self.len() + self.undecided() + self.in_write.load(Ordering::SeqCst)
    }

    /// The finished requests and tool calls that wait for their project's log settings.
    pub fn undecided(&self) -> usize {
        self.waiting_for_settings.load(Ordering::SeqCst)
    }

    /// Whether the last write to ClickHouse failed; readiness reports the logs degraded then.
    pub fn failing(&self) -> bool {
        self.failing.load(Ordering::Relaxed)
    }

    fn wrote(&self, result: Result<(), &StoreError>) {
        self.failing.store(result.is_err(), Ordering::Relaxed);
        self.note_disk(result);
    }

    /// Whether ClickHouse had no room on its disk for the last write or migration.
    pub fn disk_full(&self) -> bool {
        self.disk_full.load(Ordering::Relaxed)
    }

    pub(crate) fn note_disk(&self, result: Result<(), &StoreError>) {
        let full = result.is_err_and(StoreError::is_clickhouse_disk_full);
        self.disk_full.store(full, Ordering::Relaxed);
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// Logs what waited for its project's log settings, once they can be read again; `false` while they
/// can't.
pub async fn decide_waiting(state: &AppState) -> bool {
    let waiting = state.logs.lock_undecided().len();
    for _ in 0..waiting {
        let Some(next) = state.logs.lock_undecided().pop_front() else {
            break;
        };
        let project = match &next.what {
            Finished::Request { outcome, .. } => outcome.caller.as_ref().map(|c| c.project_id),
            Finished::Call { row, .. } => Some(row.project_id),
        };
        if let Some(project) = project
            && settings(state, project).await.is_err()
        {
            state.logs.lock_undecided().push_front(next);
            return false;
        }
        state.logs.bytes.fetch_sub(next.size, Ordering::Relaxed);
        match next.what {
            Finished::Request {
                outcome,
                body,
                cuts,
            } => {
                let price = Price::of(&outcome);
                let left = record_with(state, &outcome, price, body, cuts).await;
                if let Some((body, cuts)) = left {
                    wait_for_settings(state, *outcome, body, cuts);
                }
            }
            Finished::Call { row, content } => record_tool_call(state, *row, content).await,
        }
        // Only now, as `held` must not miss it in between.
        state
            .logs
            .waiting_for_settings
            .fetch_sub(1, Ordering::SeqCst);
    }
    true
}

pub async fn flush_once(state: &AppState) -> Result<usize, StoreError> {
    flush_within(state, WRITE_DEADLINE).await
}

pub async fn flush_within(state: &AppState, wait: Duration) -> Result<usize, StoreError> {
    match flush_by(state, Some(tokio::time::Instant::now() + wait)).await {
        Flushed::Wrote(n) => Ok(n),
        Flushed::Failed(e) => Err(match &state.clickhouse {
            Some(clickhouse) => clickhouse.explain(e).await,
            None => e,
        }),
        Flushed::OutOfTime => {
            metrics::counter!(crate::metrics::CLICKHOUSE_WRITE_FAILURES).increment(1);
            tracing::warn!(waited = ?wait, rows = state.logs.len(), "ClickHouse did not take request logs in time; keeping them in memory");
            Ok(0)
        }
    }
}

enum Flushed {
    Wrote(usize),
    Failed(StoreError),
    OutOfTime,
}

async fn within<F>(
    deadline: Option<tokio::time::Instant>,
    write: F,
) -> Option<Result<(), StoreError>>
where
    F: Future<Output = Result<(), StoreError>>,
{
    match deadline {
        Some(d) => tokio::time::timeout_at(d, write).await.ok(),
        None => Some(write.await),
    }
}

async fn within_set<F>(
    deadline: Option<tokio::time::Instant>,
    read: F,
) -> Option<Result<HashSet<Uuid>, StoreError>>
where
    F: Future<Output = Result<HashSet<Uuid>, StoreError>>,
{
    match deadline {
        Some(d) => tokio::time::timeout_at(d, read).await.ok(),
        None => Some(read.await),
    }
}

// The rows of `stage` that an earlier write of the batch stored although it failed, as when
// ClickHouse wrote them and the connection broke before its answer: they are not written twice.
// Parts merge with their duplicates, so they are never asked about.
async fn already_written(
    clickhouse: &kaeso_store::clickhouse::ClickHouse,
    stage: Stage,
    batch: &[Entry],
) -> Result<HashSet<Uuid>, StoreError> {
    let tried = batch.iter().filter(|e| e.retried);
    let (table, rows): (ch::Written, Vec<(Uuid, OffsetDateTime)>) = match stage {
        Stage::Logs => (
            ch::Written::Logs,
            tried
                .filter_map(|e| e.log.as_deref().map(|r| (r.request_id, r.started_at)))
                .collect(),
        ),
        Stage::Contents => (
            ch::Written::Contents,
            tried
                .filter_map(|e| e.content.as_deref().map(|r| (r.request_id, r.started_at)))
                .collect(),
        ),
        Stage::Calls => (
            ch::Written::Calls,
            tried
                .filter_map(|e| e.call.as_deref().map(|r| (r.id, r.started_at)))
                .collect(),
        ),
        Stage::CallContents => (
            ch::Written::CallContents,
            tried
                .filter_map(|e| e.call_content.as_deref().map(|r| (r.id, r.started_at)))
                .collect(),
        ),
        Stage::Parts => return Ok(HashSet::new()),
    };
    let Some(since) = rows.iter().map(|(_, at)| *at).min() else {
        return Ok(HashSet::new());
    };
    let ids: Vec<Uuid> = rows.into_iter().map(|(id, _)| id).collect();
    ch::already_written(clickhouse, table, &ids, since).await
}

const DELETIONS_READ_WAIT: Duration = Duration::from_secs(5);

// A deletion asked for while rows waited here covers them too: it ran on what ClickHouse held
// then, so a row written after it would bring a deleted request back. Rows are written when the
// deletions can't be read, as they were before.
async fn without_deleted(state: &AppState, batch: Vec<Entry>) -> Vec<Entry> {
    let Some(oldest) = batch.iter().filter_map(place_of).map(|(_, _, at)| at).min() else {
        return batch;
    };
    let deletions = match tokio::time::timeout(
        DELETIONS_READ_WAIT,
        log_jobs::deletions_since(&state.pg, oldest),
    )
    .await
    {
        Ok(Ok(d)) => d,
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "cannot read log deletions before a write; writing the rows");
            return batch;
        }
        Err(_) => {
            tracing::warn!("log deletions did not load in time before a write; writing the rows");
            return batch;
        }
    };
    if deletions.is_empty() {
        return batch;
    }
    batch
        .into_iter()
        .filter(|e| {
            !place_of(e).is_some_and(|(org, project, at)| {
                deletions.iter().any(|d| d.covers(org, project, at))
            })
        })
        .collect()
}

fn place_of(e: &Entry) -> Option<(Uuid, Uuid, OffsetDateTime)> {
    e.log
        .as_deref()
        .map(|r| (r.org_id, r.project_id, r.started_at))
        .or_else(|| {
            e.call
                .as_deref()
                .map(|r| (r.org_id, r.project_id, r.started_at))
        })
        .or_else(|| {
            e.content
                .as_deref()
                .map(|r| (r.org_id, r.project_id, r.started_at))
        })
        .or_else(|| {
            e.call_content
                .as_deref()
                .map(|r| (r.org_id, r.project_id, r.started_at))
        })
}

async fn flush_by(state: &AppState, deadline: Option<tokio::time::Instant>) -> Flushed {
    let writing = match deadline {
        Some(d) => tokio::time::timeout_at(d, state.logs.writing.lock())
            .await
            .ok(),
        None => Some(state.logs.writing.lock().await),
    };
    let Some(_writing) = writing else {
        return Flushed::OutOfTime;
    };
    write(state, deadline).await
}

// The rows of a write count as held until it ends, and its log entries stay readable until they
// are written or queued again, however it ends.
struct InWrite<'a> {
    buffer: &'a Buffer,
    rows: usize,
    logs: Vec<u64>,
    parts: Vec<PartKey>,
}

impl<'a> InWrite<'a> {
    fn of(buffer: &'a Buffer, batch: &[Entry]) -> Self {
        let logs = batch
            .iter()
            .filter(|e| e.log.is_some())
            .map(|e| e.seq)
            .collect();
        InWrite {
            buffer,
            rows: batch.len(),
            logs,
            parts: batch
                .iter()
                .flat_map(|e| e.parts.iter().map(|p| (p.project_id, p.hash)))
                .collect(),
        }
    }

    fn logs_written(&mut self) {
        self.buffer.release(&std::mem::take(&mut self.logs));
    }

    fn parts_written(&mut self) {
        self.buffer.release_parts(&std::mem::take(&mut self.parts));
    }

    // Queuing the rows again lets go of their log entries in the same step; once they are queued,
    // another write may take them, so this one must not let go of them a second time.
    fn put_back(mut self, mut entries: Vec<Entry>, cap: u64) {
        self.logs.clear();
        for e in &mut entries {
            e.retried = true;
        }
        self.buffer.put_back(entries, cap);
    }
}

impl Drop for InWrite<'_> {
    fn drop(&mut self) {
        self.buffer.in_write.fetch_sub(self.rows, Ordering::SeqCst);
        if !self.logs.is_empty() {
            self.buffer.release(&self.logs);
        }
        self.buffer.release_parts(&self.parts);
    }
}

// Takes a batch and writes it.
async fn write(state: &AppState, deadline: Option<tokio::time::Instant>) -> Flushed {
    let Some(clickhouse) = state.clickhouse.as_ref() else {
        return Flushed::Wrote(0);
    };
    let batch = state.logs.take(state.config.logs.flush_rows as usize);
    if batch.is_empty() {
        return Flushed::Wrote(0);
    }
    let taken = batch.len();
    let mut in_write = InWrite::of(&state.logs, &batch);
    // One table at a time, each row dropped from the batch once written: a later table that
    // fails puts back only what it still holds, so nothing is written twice.
    let mut batch = without_deleted(state, batch).await;
    // Parts before the bodies that name them, so a body is never read without its parts.
    for stage in [
        Stage::Logs,
        Stage::Calls,
        Stage::Parts,
        Stage::Contents,
        Stage::CallContents,
    ] {
        let mut written_parts = Vec::new();
        let stored = match within_set(deadline, already_written(clickhouse, stage, &batch)).await {
            Some(Ok(stored)) => stored,
            Some(Err(e)) => {
                state.logs.wrote(Err(&e));
                return Flushed::Failed(keep_unwritten(state, in_write, batch, e));
            }
            None => {
                in_write.put_back(batch, state.config.logs.buffer_size.0);
                return Flushed::OutOfTime;
            }
        };
        let fresh = |id: &Uuid| !stored.contains(id);
        let written = match stage {
            Stage::Logs => {
                let rows: Vec<&LogRow> = batch
                    .iter()
                    .filter_map(|e| e.log.as_deref())
                    .filter(|r| fresh(&r.request_id))
                    .collect();
                within(deadline, ch::insert_logs(clickhouse, rows)).await
            }
            Stage::Calls => {
                let rows: Vec<&ToolCallRow> = batch
                    .iter()
                    .filter_map(|e| e.call.as_deref())
                    .filter(|r| fresh(&r.id))
                    .collect();
                within(deadline, tool_calls::insert_calls(clickhouse, rows)).await
            }
            Stage::Parts => {
                written_parts = merged_parts(&batch);
                within(deadline, ch_parts::insert(clickhouse, &written_parts)).await
            }
            Stage::Contents => {
                let rows: Vec<&ContentRow> = batch
                    .iter()
                    .filter_map(|e| e.content.as_deref())
                    .filter(|r| fresh(&r.request_id))
                    .collect();
                within(deadline, ch::insert_contents(clickhouse, rows)).await
            }
            Stage::CallContents => {
                let rows: Vec<&ToolCallContentRow> = batch
                    .iter()
                    .filter_map(|e| e.call_content.as_deref())
                    .filter(|r| fresh(&r.id))
                    .collect();
                within(deadline, tool_calls::insert_contents(clickhouse, rows)).await
            }
        };
        match written {
            Some(Ok(())) => state.logs.wrote(Ok(())),
            Some(Err(e)) => {
                state.logs.wrote(Err(&e));
                // A table's columns are read once, so a migration that ran since then fails every
                // insert until they are read again. ClickHouse itself refuses a changed type.
                if matches!(
                    e,
                    StoreError::ClickHouse(
                        clickhouse::error::Error::SchemaMismatch(_)
                            | clickhouse::error::Error::BadResponse(_)
                    )
                ) {
                    clickhouse.forget_columns().await;
                }
                return Flushed::Failed(keep_unwritten(state, in_write, batch, e));
            }
            None => {
                in_write.put_back(batch, state.config.logs.buffer_size.0);
                return Flushed::OutOfTime;
            }
        }
        if matches!(stage, Stage::Logs) {
            in_write.logs_written();
        }
        for p in written_parts {
            state
                .caches
                .log_parts
                .insert(
                    (p.project_id, p.hash),
                    log_parts::Written {
                        first_at: p.first_at,
                        last_at: p.last_at,
                        expires_at: p.expires_at,
                    },
                )
                .await;
        }
        if matches!(stage, Stage::Parts) {
            in_write.parts_written();
        }
        batch = batch
            .into_iter()
            .map(|mut e| {
                match stage {
                    Stage::Logs => e.log = None,
                    Stage::Calls => e.call = None,
                    Stage::Parts => e.parts = Vec::new(),
                    Stage::Contents => e.content = None,
                    Stage::CallContents => e.call_content = None,
                }
                e
            })
            .filter(Entry::holds_any)
            .collect();
    }
    Flushed::Wrote(taken)
}

#[derive(Clone, Copy)]
enum Stage {
    Logs,
    Calls,
    Parts,
    Contents,
    CallContents,
}

// Requests of one batch that name the same part write it as one row spanning them all.
fn merged_parts(batch: &[Entry]) -> Vec<PartRow> {
    let mut rows: Vec<PartRow> = Vec::new();
    let mut at: std::collections::HashMap<(Uuid, ch_parts::Hash), usize> =
        std::collections::HashMap::new();
    for p in batch.iter().flat_map(|e| e.parts.iter()) {
        match at
            .get(&(p.project_id, p.hash))
            .and_then(|i| rows.get_mut(*i))
        {
            Some(row) => {
                row.first_at = row.first_at.min(p.first_at);
                row.last_at = row.last_at.max(p.last_at);
                row.expires_at = row.expires_at.max(p.expires_at);
            }
            None => {
                at.insert((p.project_id, p.hash), rows.len());
                rows.push(p.clone());
            }
        }
    }
    rows
}

fn keep_unwritten(
    state: &AppState,
    in_write: InWrite<'_>,
    entries: Vec<Entry>,
    error: StoreError,
) -> StoreError {
    metrics::counter!(crate::metrics::CLICKHOUSE_WRITE_FAILURES).increment(1);
    in_write.put_back(entries, state.config.logs.buffer_size.0);
    error
}

pub async fn flush_all(state: &AppState, timeout: Duration) -> usize {
    let deadline = tokio::time::Instant::now() + timeout;
    let deciding = async {
        while state.logs.undecided() > 0 {
            if !decide_waiting(state).await || state.logs.undecided() > 0 {
                tokio::time::sleep(LAST_LOOK_WAIT).await;
            }
        }
    };
    // Beside each other, so a PostgreSQL that is away holds up no row that can be written.
    let (_, written) = tokio::join!(
        tokio::time::timeout_at(deadline, deciding),
        write_all(state, deadline)
    );
    written
}

async fn write_all(state: &AppState, deadline: tokio::time::Instant) -> usize {
    let mut written = 0;
    while tokio::time::Instant::now() < deadline {
        if state.logs.is_empty() {
            // The background writer may still be writing rows it took from the queues: they are
            // written or queued again once it lets go, and only then are empty queues all done.
            let Ok(writing) = tokio::time::timeout_at(deadline, state.logs.writing.lock()).await
            else {
                break;
            };
            // In this order: a row is queued before it stops counting as undecided.
            let decided = state.logs.undecided() == 0;
            if state.logs.is_empty() {
                if decided {
                    break;
                }
                drop(writing);
                let look = (tokio::time::Instant::now() + LAST_LOOK_WAIT).min(deadline);
                tokio::time::sleep_until(look).await;
            }
            continue;
        }
        // What is queued goes right away, beside a write of the writer's that may be stuck.
        match write(state, Some(deadline)).await {
            Flushed::Wrote(n) => written += n,
            Flushed::Failed(e) => {
                tracing::warn!(error = %e, rows = state.logs.len(), "cannot write request logs at shutdown; retrying");
                let retry = (tokio::time::Instant::now() + WRITE_RETRY_WAIT).min(deadline);
                tokio::time::sleep_until(retry).await;
            }
            Flushed::OutOfTime => break,
        }
    }
    written
}

pub fn spawn_writer(state: AppState, draining: CancellationToken, stop: CancellationToken) {
    if !state.request_logs() {
        return;
    }
    // Apart from the writer, which a PostgreSQL that hangs would hold up for all other rows.
    let (deciding, stopped) = (state.clone(), stop.clone());
    tokio::spawn(async move {
        loop {
            tokio::select! {
                () = stopped.cancelled() => return,
                () = tokio::time::sleep(WRITE_RETRY_WAIT) => {}
            }
            if deciding.logs.undecided() > 0 {
                // To its end also when the gateway stops: what is taken out is in no queue.
                decide_waiting(&deciding).await;
            }
        }
    });
    tokio::spawn(async move {
        let (mut dropped, mut warned) = (0, None::<tokio::time::Instant>);
        loop {
            let lost = state.logs.dropped() - dropped;
            if lost > 0 && warned.is_none_or(|at| at.elapsed() >= FULL_WARNED_EVERY) {
                warned = Some(tokio::time::Instant::now());
                tracing::warn!(
                    rows = lost,
                    buffer_bytes = state.config.logs.buffer_size.0,
                    "the request log buffer is full; its oldest rows were dropped"
                );
                dropped += lost;
            }
            let every = if draining.is_cancelled() {
                crate::serve::SHUTDOWN_FLUSH_INTERVAL.min(state.config.logs.flush_interval)
            } else {
                state.config.logs.flush_interval
            };
            tokio::select! {
                () = stop.cancelled() => return,
                () = draining.cancelled(), if !draining.is_cancelled() => {}
                () = tokio::time::sleep(every) => {}
                () = state.logs.wake.notified() => {}
            }
            // Rows wait in memory until the tables have every column the gateway writes.
            if !state.clickhouse_migrated() {
                continue;
            }
            loop {
                match flush_once(&state).await {
                    Ok(n) if n >= state.config.logs.flush_rows as usize => continue,
                    Ok(_) => break,
                    Err(e) => {
                        tracing::warn!(error = %e, rows = state.logs.len(), "cannot write request logs; keeping them in memory");
                        tokio::select! {
                            () = stop.cancelled() => return,
                            () = tokio::time::sleep(WRITE_RETRY_WAIT) => {}
                        }
                        break;
                    }
                }
            }
        }
    });
}

async fn settings(state: &CoreState, project: Uuid) -> Result<Option<LogSettings>, StoreError> {
    state.reads.log_settings(project).await
}

impl PgReads {
    pub(crate) async fn read_log_settings(
        &self,
        project: Uuid,
    ) -> Result<Option<LogSettings>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .log_settings
            .get_or_refresh(&project.to_string(), move || async move {
                log_jobs::settings(&pg, project)
                    .await
                    .map(|s| s.map(Cached::from))
            })
            .await?;
        Ok(found.map(|c| (*c).into()))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub content: bool,
    pub media: bool,
}

pub async fn keeps(state: &CoreState, project: Uuid) -> Kept {
    if !state.request_logs() {
        return Kept::default();
    }
    match settings(state, project).await {
        Ok(Some(cfg)) => {
            let content = cfg.org_content && cfg.project_content;
            Kept {
                content,
                media: content && cfg.org_media && cfg.project_media,
            }
        }
        Ok(None) => Kept::default(),
        Err(_) => Kept {
            content: true,
            media: false,
        },
    }
}

pub async fn keeps_content(state: &CoreState, project: Uuid) -> bool {
    keeps(state, project).await.content
}

pub async fn forget(state: &AppState, project: Uuid) {
    state
        .caches
        .log_settings
        .invalidate(&project.to_string())
        .await;
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Cached {
    org_content: bool,
    project_content: bool,
    #[serde(default)]
    org_media: bool,
    #[serde(default)]
    project_media: bool,
    metadata_days: i32,
    content_days: i32,
}

impl From<LogSettings> for Cached {
    fn from(s: LogSettings) -> Self {
        Cached {
            org_content: s.org_content,
            project_content: s.project_content,
            org_media: s.org_media,
            project_media: s.project_media,
            metadata_days: s.metadata_days,
            content_days: s.content_days,
        }
    }
}

impl From<Cached> for LogSettings {
    fn from(c: Cached) -> Self {
        LogSettings {
            org_content: c.org_content,
            project_content: c.project_content,
            org_media: c.org_media,
            project_media: c.project_media,
            metadata_days: c.metadata_days,
            content_days: c.content_days,
        }
    }
}

/// Every value `endpoint` gives, for the request log's `endpoint` filter.
pub const ENDPOINTS: &[&str] = &[
    "audio/speech",
    "audio/transcriptions",
    "audio/translations",
    "chat/completions",
    "decisions",
    "embeddings",
    "flows/image",
    "flows/image/completed",
    "flows/image/expired",
    "images/edits",
    "images/generations",
    "images/variations",
    "messages",
    "messages/count_tokens",
    "models:batchEmbedContents",
    "models:countTokens",
    "models:embedContent",
    "models:generateContent",
    "models:streamGenerateContent",
    "music",
    "realtime",
    "rerank",
    "responses",
    "responses/input_tokens",
    "sound-generation",
    "speech-to-text",
    "speech-to-text/realtime",
    "systemone",
    "text-to-dialogue",
    "text-to-dialogue/multi-stream-input",
    "text-to-dialogue/stream-input",
    "text-to-speech",
    "text-to-speech/multi-stream-input",
    "text-to-speech/stream-input",
    "videos",
    "videos/completed",
    "videos/expired",
    "videos/remix",
    "voice-changer",
];

pub fn endpoint(o: &Outcome) -> &'static str {
    let (ingress, kind, gemini, image, transcription) =
        (o.ingress, o.kind, o.gemini, o.image, o.transcription);
    if let Some(call) = o.generation {
        return match call {
            crate::model_api::hooks::GenerationCall::Create => "flows/image",
            crate::model_api::hooks::GenerationCall::Completed => "flows/image/completed",
            crate::model_api::hooks::GenerationCall::Expired(_) => "flows/image/expired",
        };
    }
    if let Some(call) = o.video {
        return match call {
            crate::model_api::hooks::VideoCall::Create => "videos",
            crate::model_api::hooks::VideoCall::Remix => "videos/remix",
            crate::model_api::hooks::VideoCall::Completed => "videos/completed",
            crate::model_api::hooks::VideoCall::Expired(_) => "videos/expired",
        };
    }
    if let Some(socket) = o.realtime {
        use crate::model_api::hooks::Realtime;
        use kaeso_codecs::elevenlabs::realtime::RealtimeApi as Api;
        return match socket {
            Realtime::OpenAi => "realtime",
            Realtime::ElevenLabs(Api::TextToSpeechContexts) => "text-to-speech/multi-stream-input",
            Realtime::ElevenLabs(Api::TextToDialogue) => "text-to-dialogue/stream-input",
            Realtime::ElevenLabs(Api::TextToDialogueContexts) => {
                "text-to-dialogue/multi-stream-input"
            }
            Realtime::ElevenLabs(Api::SpeechToText) => "speech-to-text/realtime",
            Realtime::ElevenLabs(_) => "text-to-speech/stream-input",
        };
    }
    if let Some(operation) = o.elevenlabs {
        use kaeso_codecs::elevenlabs::ElevenLabsOperation as Op;
        return match operation {
            Op::TextToDialogue => "text-to-dialogue",
            Op::SoundGeneration => "sound-generation",
            Op::Music => "music",
            Op::VoiceChanger => "voice-changer",
            Op::SpeechToText => "speech-to-text",
            _ => "text-to-speech",
        };
    }
    if let Some(operation) = transcription {
        return match operation {
            kaeso_kpp::TranscriptionOperation::Translate => "audio/translations",
            _ => "audio/transcriptions",
        };
    }
    if let Some(operation) = image {
        return match operation {
            kaeso_kpp::ImageOperation::Edit => "images/edits",
            kaeso_kpp::ImageOperation::Variation => "images/variations",
            _ => "images/generations",
        };
    }
    if let Some(action) = gemini {
        return match action {
            GeminiAction::StreamGenerateContent => "models:streamGenerateContent",
            GeminiAction::CountTokens => "models:countTokens",
            GeminiAction::EmbedContent => "models:embedContent",
            GeminiAction::BatchEmbedContents => "models:batchEmbedContents",
            _ => "models:generateContent",
        };
    }
    match (ingress, kind) {
        (DialectId::AnthropicMessages, RequestKind::CountTokens) => "messages/count_tokens",
        (DialectId::AnthropicMessages, _) => "messages",
        (DialectId::OpenAiResponses, RequestKind::CountTokens) => "responses/input_tokens",
        (DialectId::OpenAiResponses, _) => "responses",
        (DialectId::OpenAiEmbeddings, _) => "embeddings",
        (DialectId::OpenAiSpeech, _) => "audio/speech",
        (DialectId::OpenAiDecisions | DialectId::GeminiDecisions, _) => "decisions",
        (DialectId::SystemOne, _) => "systemone",
        (DialectId::CohereRerank, _) => "rerank",
        _ => "chat/completions",
    }
}

/// What a request's cost rests on, first match wins: `none` when nothing was billed (a
/// request Kaeso or the provider refused or failed, a response cache hit, or the start of a job
/// billed when it ends), `measured` when Kaeso read the audio's length from the file because
/// the provider reported none, `estimated` when Kaeso estimated the tokens, and empty (read as
/// `reported`) when the units are the provider's or counted from the request.
pub fn cost_basis(o: &Outcome) -> &'static str {
    use crate::services::usage;
    if usage::ended_unasked(o) {
        ""
    } else if !usage::served(o)
        || o.response_cache == Some(crate::services::response_cache::Verdict::Hit)
        || usage::billed_when_done(o)
    {
        "none"
    } else if o
        .media
        .as_ref()
        .is_some_and(|m| m.measured && m.input_ms > 0)
    {
        "measured"
    } else if o.usage_estimated {
        "estimated"
    } else if o.prices.is_none() && o.observed_cost.is_some() {
        "source"
    } else {
        ""
    }
}

fn media_detail(m: &kaeso_core::cost::MediaUnits) -> String {
    [
        &m.size,
        &m.quality,
        &m.resolution,
        &m.mode,
        &m.style,
        &m.format,
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .collect::<Vec<_>>()
    .join(" ")
}

fn logged_cost(cost: Decimal, request_id: RequestId) -> i128 {
    kaeso_core::cost::cost_raw(cost).unwrap_or_else(|| {
        tracing::warn!(%cost, %request_id, "a request's cost is beyond what the request log holds; it is logged as the largest cost the log holds");
        kaeso_core::cost::saturated_cost_raw(cost)
    })
}

const LAST_EXPIRY: OffsetDateTime = time::macros::datetime!(2106-02-07 06:28:15 UTC);

fn days(at: OffsetDateTime, days: i32) -> OffsetDateTime {
    at.checked_add(time::Duration::days(i64::from(days)))
        .map_or(LAST_EXPIRY, |t| t.min(LAST_EXPIRY))
}

fn ms(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX)
}

fn us(d: Duration) -> u32 {
    u32::try_from(d.as_micros()).unwrap_or(u32::MAX)
}

fn reply_json(reply: &Response) -> Result<String, serde_json::Error> {
    serde_json::to_string(reply)
}

// A reply that isn't a chat reply is logged under its kind, such as `{"image": {…}}`, as
// format 2 of the logged reply. Media beyond the request's allowance is taken out before the
// reply is written, so it is never encoded.
fn media_reply_json(reply: &Reply, keep: &mut Keep) -> Result<String, serde_json::Error> {
    let mut kept = reply.clone();
    let mut left_out = log_media::LeftOut::default();
    match &mut kept {
        Reply::Image(r) => {
            for image in &mut r.images {
                left_out.fit(&mut image.source, keep);
            }
        }
        Reply::Speech(r) => left_out.fit(&mut r.audio, keep),
        _ => {}
    }
    written_media_reply(&kept, &left_out)
}

pub(crate) fn written_media_reply(
    reply: &Reply,
    left_out: &log_media::LeftOut,
) -> Result<String, serde_json::Error> {
    let text = left_out.write(reply)?;
    Ok(match text.strip_prefix('{') {
        Some(rest) => format!("{{\"format\":{MEDIA_REPLY_FORMAT},{rest}"),
        None => text,
    })
}

const MEDIA_REPLY_FORMAT: u8 = 2;

struct Content {
    body: Option<Bytes>,
    body_logged: Option<Keep>,
    cuts: Cuts,
    history: &'static [&'static str],
    keep: Keep,
    request_id: RequestId,
}

enum LoggedBody {
    Whole(String),
    // Without its long history, whose parts are still in the bytes.
    Cut(Bytes, log_parts::Skeleton),
}

impl LoggedBody {
    fn len(&self) -> usize {
        match self {
            LoggedBody::Whole(text) => text.len(),
            LoggedBody::Cut(body, _) => body.len(),
        }
    }
}

impl From<log_parts::Read> for LoggedBody {
    fn from(read: log_parts::Read) -> Self {
        let skeleton = read.split.and_then(|split| {
            let text = std::str::from_utf8(&read.text).ok()?;
            split.skeleton(text)
        });
        match skeleton {
            Some(skeleton) => LoggedBody::Cut(read.text, skeleton),
            None => LoggedBody::Whole(log_media::into_text(read.text)),
        }
    }
}

#[derive(Default)]
struct Written {
    body: Option<LoggedBody>,
    reply: String,
}

impl Content {
    fn logged(
        self,
        reply: Option<&Response>,
        media_reply: Option<&Reply>,
        logged_reply: Option<Cow<'_, str>>,
    ) -> Written {
        let mut keep = self.keep;
        // A body written for the log while it was decoded is taken as it is, with the allowance
        // it left; only one that kept media the log now leaves out is read again.
        let body = self.body.map(|text| match (self.body_logged, self.cuts) {
            (Some(left), cuts) if left.keeps_media() == keep.keeps_media() => {
                keep = left;
                let split = match cuts {
                    Cuts::Unread => return log_parts::read(text, self.history, None),
                    Cuts::Whole => None,
                    Cuts::Parts(split) => Some(split),
                };
                log_parts::Read { text, split }
            }
            _ => log_parts::read(text, self.history, Some(&mut keep)),
        });
        let body = body.map(LoggedBody::from);
        let reply = match (reply, media_reply) {
            (Some(r), _) => Some(
                reply_json(r)
                    .map(|json| log_media::without_media(&json, &mut keep).unwrap_or(json)),
            ),
            (None, Some(r)) => Some(media_reply_json(r, &mut keep)),
            // What a stream gathered was measured against the whole allowance; it is read
            // again so that the request's own media counts first.
            (None, None) => logged_reply.map(|json| {
                Ok(log_media::without_media(&json, &mut keep).unwrap_or_else(|| json.into_owned()))
            }),
        };
        let reply = reply
            .and_then(|json| {
                json.map_err(|e| tracing::warn!(error = %e, request_id = %self.request_id, "cannot serialize a reply for the request log; it is logged without it"))
                    .ok()
            })
            .unwrap_or_default();
        Written { body, reply }
    }
}

// Leaving media out reads the whole body, so a large one is read off the request's thread.
async fn logged_content(o: &Outcome, body: Option<Bytes>, cuts: Cuts, keep: Keep) -> Written {
    let request_id = o.request_id;
    let read_early = o
        .request_logged
        .is_some_and(|left| left.keeps_media() == keep.keeps_media());
    let size = body.as_ref().map_or(0, |body| match &cuts {
        Cuts::Whole if read_early => 0,
        Cuts::Parts(split) if read_early => split.skeleton_bytes(body.len()),
        _ => body.len(),
    });
    let media = o.media_reply.is_some()
        || o.media_reply_logged.is_some()
        || o.reply
            .as_ref()
            .is_some_and(|r| !r.blocks.iter().all(is_text));
    let content = Content {
        body,
        body_logged: o.request_logged,
        cuts,
        history: log_parts::history_keys(o.ingress),
        keep,
        request_id,
    };
    if size < crate::model_api::pipeline::OFF_THREAD_BYTES && !media {
        let logged_reply = o.media_reply_logged.as_deref().map(Cow::Borrowed);
        return content.logged(o.reply.as_ref(), o.media_reply.as_ref(), logged_reply);
    }
    let (reply, media_reply) = (o.reply.clone(), o.media_reply.clone());
    let logged_reply = o.media_reply_logged.clone().map(Cow::Owned);
    crate::off_thread::compute(move || {
        content.logged(reply.as_ref(), media_reply.as_ref(), logged_reply)
    })
        .await
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, %request_id, "cannot prepare a request's content for the log; it is logged without it");
            Default::default()
        })
}

fn is_text(block: &kaeso_kpp::Block) -> bool {
    matches!(
        block,
        kaeso_kpp::Block::Text(_) | kaeso_kpp::Block::ToolCall(_) | kaeso_kpp::Block::Reasoning(_)
    )
}

// Reading this much for the log takes longer than a reply's last write gains by waiting for the
// request's other finishing work (#1521).
const READ_AFTER_REPLY_BYTES: usize = 16 << 10;

/// The groups a member is in, by their public ids, for the request log: the cache group limits
/// read, which a change to someone's groups drops. A failed read logs the request without groups
/// rather than losing it.
async fn member_groups(state: &AppState, org: Uuid, user: Uuid) -> Vec<String> {
    match crate::services::limits::member_groups(state, org, user).await {
        Ok(of) => {
            let mut ids: Vec<String> = of
                .iter()
                .map(|g| kaeso_core::id::GroupId::from_uuid(*g).to_string())
                .collect();
            ids.sort();
            ids
        }
        Err(e) => {
            tracing::warn!(error = %e, "cannot read the member's groups; the request is logged without them");
            Vec::new()
        }
    }
}

pub async fn record(state: &AppState, o: &Outcome) {
    let price = Price::of(o);
    let (body, cuts) = (o.request_body.clone(), o.request_cuts.clone());
    let left = record_with(state, o, price, body, cuts).await;
    if let Some((body, cuts)) = left {
        wait_for_settings(state, o.clone(), body, cuts);
    }
}

fn wait_for_settings(state: &AppState, outcome: Outcome, body: Option<Bytes>, cuts: Cuts) {
    let what = Finished::Request {
        outcome: Box::new(outcome),
        // Without the rest of the buffer it was read into, which its size doesn't show.
        body: body.map(|b| Bytes::copy_from_slice(&b)),
        cuts,
    };
    let cap = state.config.logs.buffer_size.0;
    state.logs.wait_for_settings(what, cap);
}

// The body is passed on its own so the finished request's log can take it: a body kept whole
// becomes the logged text without a copy.
// Gives them back when the project's log settings can't be read.
async fn record_with(
    state: &AppState,
    o: &Outcome,
    price: Price,
    body: Option<Bytes>,
    cuts: Cuts,
) -> Option<(Option<Bytes>, Cuts)> {
    let caller = o.caller.as_ref()?;
    if !state.request_logs() {
        return None;
    }
    let cfg = match settings(state, caller.project_id).await {
        Ok(Some(cfg)) => cfg,
        Ok(None) => return None,
        Err(e) => {
            tracing::warn!(error = %e, request_id = %o.request_id, "cannot load the project's log settings; the request's log waits for them");
            return Some((body, cuts));
        }
    };
    let usage = o.usage.clone().unwrap_or_default();
    let progress = o.stream_progress.unwrap_or_default();
    let content = o.content_kept && cfg.org_content && cfg.project_content;
    let keep = if o.media_kept && cfg.org_media && cfg.project_media {
        Keep::media()
    } else {
        Keep::nothing()
    };
    // The reply's last write waits for the request's sources note, which runs on this worker only
    // once this task yields, so a long request is read for the log after the reply has ended.
    let reading =
        body.as_ref().map_or(0, Bytes::len) + o.media_reply_logged.as_ref().map_or(0, String::len);
    if content && reading >= READ_AFTER_REPLY_BYTES {
        tokio::task::yield_now().await;
    }
    let Written {
        body: request_body,
        mut reply,
    } = if content {
        logged_content(o, body, cuts, keep).await
    } else {
        Default::default()
    };
    let logical = (request_body.as_ref().map_or(0, LoggedBody::len) + reply.len()) as u64;
    let principal = caller
        .user_id
        .or(caller.service_account_id)
        .unwrap_or(Uuid::nil());
    let groups = match caller.user_id {
        Some(user) => member_groups(state, caller.org_id, user).await,
        None => Default::default(),
    };
    // What a model that declined before this one cost is no measure of media.
    let media = o.media.as_ref().filter(|m| !m.only_beside());
    let log = LogRow {
        request_id: o.request_id.uuid(),
        org_id: caller.org_id,
        project_id: caller.project_id,
        key_id: caller.key_id.unwrap_or(Uuid::nil()),
        principal_kind: if caller.user_id.is_some() {
            "user"
        } else {
            "service_account"
        }
        .into(),
        principal_id: principal,
        started_at: o.started_at,
        finished_at: o.started_at + o.duration,
        duration_ms: ms(o.duration),
        ttfb_ms: o.ttfb.map(ms),
        endpoint: endpoint(o).into(),
        ingress_dialect: o.ingress.as_str().into(),
        egress_dialect: o.egress.map(|d| d.as_str().to_owned()).unwrap_or_default(),
        provider: o
            .custom_provider
            .clone()
            .unwrap_or_else(|| o.provider.unwrap_or_default().into()),
        requested_model: o.requested_model.clone().unwrap_or_default(),
        resolved_model: o.model_id.clone().unwrap_or_default(),
        stream: o.stream,
        status: o.status,
        error_kind: o.error_kind.clone().unwrap_or_default(),
        error_message: o
            .error_message
            .as_deref()
            .map(kaeso_core::secret::redact_tokens)
            .unwrap_or_default(),
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
        cache_read_tokens: usage.cache_read_tokens,
        cache_write_tokens: usage.cache_write_tokens,
        reasoning_tokens: usage.reasoning_tokens.unwrap_or(0),
        cost: logged_cost(price.cost, o.request_id),
        user_agent: o.user_agent.clone().unwrap_or_default(),
        tags: o.tags.clone(),
        guardrails: if o.guardrails.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&o.guardrails).unwrap_or_default()
        },
        guardrail_actions: {
            let mut actions: Vec<String> = Vec::new();
            for r in &o.guardrails {
                if !actions.iter().any(|a| a == r.action.as_str()) {
                    actions.push(r.action.as_str().to_owned());
                }
            }
            actions
        },
        credential_id: o.credential_id.unwrap_or_default(),
        client_ip: o.client_ip.map(|i| i.to_string()).unwrap_or_default(),
        upstream_request_id: o.upstream_request_id.clone().unwrap_or_default(),
        has_content: content,
        logical_bytes: logical,
        expires_at: days(o.started_at, cfg.metadata_days),
        stream_events: progress.events,
        stream_bytes: progress.bytes,
        stream_first_byte_ms: progress.first_byte.map(ms),
        stream_keepalives: progress.keepalives,
        usage_estimated: o.usage_estimated,
        source: o.source.as_str().into(),
        overhead_us: o.overhead.map(us),
        stream_processing_us: o.stream_processing.map(us),
        cache_breakpoints: o
            .cache_breakpoints
            .map(|n| u16::try_from(n).unwrap_or(u16::MAX)),
        request_upload_us: o.upload.map(us),
        response_cache: o
            .response_cache
            .map(|v| v.as_str().to_owned())
            .unwrap_or_default(),
        alias: o.alias.clone().unwrap_or_default(),
        line: o.line.clone().unwrap_or_default(),
        fallbacks: if o.fallbacks.is_empty() {
            String::new()
        } else {
            let redacted: Vec<crate::model_api::hooks::FellBack> = o
                .fallbacks
                .iter()
                .map(|f| {
                    let mut f = f.clone();
                    f.error_message = kaeso_core::secret::redact_tokens(&f.error_message);
                    f
                })
                .collect();
            serde_json::to_string(&redacted).unwrap_or_default()
        },
        media_unit: media.map(|m| m.logged().0.to_owned()).unwrap_or_default(),
        media_input: media.map_or(0, |m| m.logged().1),
        media_output: media.map_or(0, |m| m.logged().2),
        media_detail: media.map(media_detail).unwrap_or_default(),
        cost_known: price.known,
        cost_basis: cost_basis(o).to_owned(),
        source_id: o.source_id.unwrap_or_default(),
        reasoning_effort: o.reasoning_effort.clone().unwrap_or_default(),
        route_choices: if o.chose.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&o.chose).unwrap_or_default()
        },
        prompt_id: o.prompt.as_ref().map_or(Uuid::nil(), |p| p.prompt_id),
        prompt_name: o
            .prompt
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default(),
        prompt_version: o
            .prompt
            .as_ref()
            .map_or(0, |p| u32::try_from(p.version).unwrap_or(0)),
        eval_run_id: o.eval_run_id.unwrap_or(Uuid::nil()),
        client_session_id: client(o, |c| Some(&c.session)),
        client_prompt_id: client(o, |c| c.prompt.as_ref()),
        client_agent_id: client(o, |c| c.agent.as_ref()),
        client_parent_agent_id: client(o, |c| c.parent_agent.as_ref()),
        client_agent_type: client(o, |c| c.agent_type.as_ref()),
        client_request_class: client(o, |c| c.request_class.as_ref()),
        route_labels: o.classified.iter().map(|c| c.label.clone()).collect(),
        route_classified: if o.classified.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&o.classified).unwrap_or_default()
        },
        routed_for: o.routed_for.map_or(Uuid::nil(), |r| r.uuid()),
        repository: workspace(o, |w| w.repository.as_ref()),
        branch: workspace(o, |w| w.branch.as_ref()),
        agent_rules: o
            .agent_tripped
            .iter()
            .map(|t| t.rule.as_str().to_owned())
            .collect(),
        agent_tripped: if o.agent_tripped.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&o.agent_tripped).unwrap_or_default()
        },
        price_source: crate::services::usage::price_source(o).to_owned(),
        price_id: o
            .price_origin
            .as_ref()
            .and_then(|p| p.version)
            .unwrap_or_default(),
        prices: crate::services::usage::logged_prices(o),
        groups,
        search_cap: u16::try_from(o.search_cap).unwrap_or(u16::MAX),
        chosen_model: chosen_model(o),
    };
    let content_expires = days(o.started_at, cfg.content_days.min(cfg.metadata_days));
    let (content, parts) = if content {
        let (mut request_body, placeholders, parts) =
            split_history(state, o, request_body, content_expires).await;
        // A body taken over from the connection keeps its whole read buffer, and a reply the
        // room it was written into; neither is counted against the buffer's size.
        request_body.shrink_to_fit();
        reply.shrink_to_fit();
        let row = ContentRow {
            request_id: log.request_id,
            org_id: log.org_id,
            project_id: log.project_id,
            started_at: log.started_at,
            request_body,
            reply,
            expires_at: content_expires,
            request_parts: placeholders,
            prompt_variables: o
                .prompt
                .as_ref()
                .and_then(|p| p.variables.clone())
                .unwrap_or_default(),
        };
        (Some(row), parts)
    } else {
        (None, Vec::new())
    };
    let size = held::<Entry>()
        + held::<LogRow>()
        + content.as_ref().map_or(0, |c| {
            // Without the history cut from the body, whose parts the buffer counts itself.
            held::<ContentRow>()
                + (c.request_body.len() + c.reply.len() + c.prompt_variables.len()) as u64
        })
        + parts.len() as u64 * held::<PartRow>()
        + text_bytes(&log);
    let cfg = &state.config.logs;
    state.logs.push(
        Entry {
            seq: 0,
            log: Some(Box::new(log)),
            content: content.map(Box::new),
            parts,
            call: None,
            call_content: None,
            size,
            retried: false,
        },
        cfg.buffer_size.0,
        cfg.flush_rows as usize,
    );
    None
}

// A tool call joins the request log's queue, written in the same batches; its content is kept
// only where the organization and the project keep request content.
pub async fn record_tool_call(
    state: &AppState,
    mut row: ToolCallRow,
    content: Option<(String, String)>,
) {
    if !state.request_logs() {
        return;
    }
    let cfg = match settings(state, row.project_id).await {
        Ok(Some(cfg)) => cfg,
        Ok(None) => return,
        Err(e) => {
            tracing::warn!(error = %e, call = %row.id, "cannot load the project's log settings; the tool call's log waits for them");
            let what = Finished::Call {
                row: Box::new(row),
                content,
            };
            let cap = state.config.logs.buffer_size.0;
            return state.logs.wait_for_settings(what, cap);
        }
    };
    row.error_message = kaeso_core::secret::redact_tokens(&row.error_message);
    row.expires_at = days(row.started_at, cfg.metadata_days);
    let keep = if cfg.org_media && cfg.project_media {
        Keep::media()
    } else {
        Keep::nothing()
    };
    let content = match content.filter(|_| cfg.org_content && cfg.project_content) {
        Some(content) => Some(tool_call_content(content, keep).await),
        None => None,
    };
    row.has_content = content.is_some();
    let call_content = content.map(|(arguments, result)| ToolCallContentRow {
        id: row.id,
        org_id: row.org_id,
        project_id: row.project_id,
        started_at: row.started_at,
        arguments,
        result,
        expires_at: days(row.started_at, cfg.content_days.min(cfg.metadata_days)),
    });
    let size = held::<Entry>()
        + held::<ToolCallRow>()
        + call_content
            .as_ref()
            .map_or(0, |_| held::<ToolCallContentRow>())
        + (row.tool.len()
            + row.upstream_tool.len()
            + row.error_message.len()
            + row.client_name.len()) as u64
        + call_content
            .as_ref()
            .map_or(0, |c| (c.arguments.len() + c.result.len()) as u64);
    let limits = &state.config.logs;
    state.logs.push(
        Entry {
            seq: 0,
            log: None,
            content: None,
            parts: Vec::new(),
            call: Some(Box::new(row)),
            call_content: call_content.map(Box::new),
            size,
            retried: false,
        },
        limits.buffer_size.0,
        limits.flush_rows as usize,
    );
}

// Tool results can be megabytes of base64, so a large one is read off the async worker.
async fn tool_call_content(
    (arguments, result): (String, String),
    mut keep: Keep,
) -> (String, String) {
    let small = arguments.len() + result.len() < crate::model_api::pipeline::OFF_THREAD_BYTES;
    let strip = move || {
        let mut kept = |json: String| log_media::without_media(&json, &mut keep).unwrap_or(json);
        (kept(arguments), kept(result))
    };
    if small {
        return strip();
    }
    crate::off_thread::compute(strip).await.unwrap_or_else(|e| {
        tracing::error!(error = %e, "cannot prepare a tool call's content for the log; it is logged without it");
        Default::default()
    })
}

// The body with its long history elements as placeholders, and the parts this request must
// write: the ones this gateway hasn't written lately for a request like it.
async fn split_history(
    state: &AppState,
    o: &Outcome,
    body: Option<LoggedBody>,
    expires_at: OffsetDateTime,
) -> (String, u32, Vec<PartRow>) {
    let (body, skeleton) = match body {
        Some(LoggedBody::Cut(body, skeleton)) => (body, skeleton),
        Some(LoggedBody::Whole(text)) => return (text, 0, Vec::new()),
        None => return Default::default(),
    };
    let Some(caller) = &o.caller else {
        return (log_media::into_text(body), 0, Vec::new());
    };
    // A part outlives the request that writes it by the rewrite interval, so the requests that
    // rely on it until the next write, each expiring a little later, are covered too.
    let part_expires = expires_at
        + time::Duration::try_from(ch_parts::REWRITE_EVERY).unwrap_or(time::Duration::HOUR);
    let mut unwritten = Vec::new();
    for (hash, at) in skeleton.parts {
        let covered = state
            .caches
            .log_parts
            .get(&(caller.project_id, hash))
            .await
            .is_some_and(|w| w.covers(o.started_at, expires_at));
        if !covered {
            unwritten.push((hash, at));
        }
    }
    let copied: usize = unwritten.iter().map(|(_, at)| at.len()).sum();
    let texts = if copied < crate::model_api::pipeline::OFF_THREAD_BYTES {
        state.logs.shared(caller.project_id, &body, &unwritten)
    } else {
        let (state, project, parts) = (state.clone(), caller.project_id, unwritten.clone());
        match crate::off_thread::compute(move || state.logs.shared(project, &body, &parts)).await {
            Ok(texts) => texts,
            Err(e) => {
                tracing::error!(error = %e, request_id = %o.request_id, "cannot split a request's history for the log; it is logged without its content");
                return (String::new(), 0, Vec::new());
            }
        }
    };
    let rows = texts
        .into_iter()
        .zip(&unwritten)
        .map(|(body, (hash, _))| PartRow {
            org_id: caller.org_id,
            project_id: caller.project_id,
            hash: *hash,
            body,
            first_at: o.started_at,
            last_at: o.started_at,
            expires_at: part_expires,
        })
        .collect();
    (skeleton.text, skeleton.placeholders, rows)
}

fn workspace(
    o: &Outcome,
    field: impl Fn(&crate::model_api::client_session::Workspace) -> Option<&String>,
) -> String {
    o.workspace
        .as_deref()
        .and_then(field)
        .cloned()
        .unwrap_or_default()
}

fn client(
    o: &Outcome,
    field: impl Fn(&crate::model_api::client_session::ClientSession) -> Option<&String>,
) -> String {
    o.client_session
        .as_deref()
        .and_then(field)
        .cloned()
        .unwrap_or_default()
}

fn held<T>() -> u64 {
    std::mem::size_of::<T>() as u64
}

fn text_bytes(log: &LogRow) -> u64 {
    let tags: u64 = log
        .tags
        .iter()
        .chain(&log.route_labels)
        .chain(&log.groups)
        .map(|t| t.len() as u64)
        .sum();
    let fields: u64 = [
        &log.requested_model,
        &log.resolved_model,
        &log.error_kind,
        &log.error_message,
        &log.user_agent,
        &log.upstream_request_id,
        &log.egress_dialect,
        &log.provider,
        &log.guardrails,
        &log.fallbacks,
        &log.route_choices,
        &log.route_classified,
        &log.client_session_id,
        &log.client_prompt_id,
        &log.client_agent_id,
        &log.client_parent_agent_id,
        &log.client_agent_type,
        &log.client_request_class,
        &log.agent_tripped,
        &log.alias,
        &log.line,
        &log.prompt_name,
        &log.media_detail,
        &log.reasoning_effort,
        &log.repository,
        &log.branch,
        &log.prices,
    ]
    .iter()
    .map(|s| s.len() as u64)
    .sum();
    tags + fields
}

#[derive(Debug, Default)]
pub struct Recorder;

impl Sink for Recorder {
    fn finish<'a>(&'a self, state: &'a AppState, outcome: Outcome) -> BoxFuture<'a, ()> {
        crate::model_api::in_box(|| finished(state, outcome, None))
    }

    fn finish_charged<'a>(
        &'a self,
        state: &'a AppState,
        outcome: Outcome,
        charged: tokio::sync::oneshot::Sender<()>,
    ) -> BoxFuture<'a, ()> {
        crate::model_api::in_box(|| finished(state, outcome, Some(charged)))
    }
}

#[inline(never)]
async fn finished(
    state: &AppState,
    mut outcome: Outcome,
    charged: Option<tokio::sync::oneshot::Sender<()>>,
) {
    crate::services::observed::note_gateway(state, &mut outcome).await;
    let mut request = Priced::of(&mut outcome);
    crate::services::usage::account_priced(state, &request).await;
    if let Some(charged) = charged {
        let _ = charged.send(());
    }
    let tripped = crate::services::agent_protection::observe(state, &request).await;
    request.set_tripped(tripped);
    crate::services::otel::record(state, &request).await;
    let (body, cuts) = request.take_body();
    let left = record_with(state, &request, request.price(), body, cuts).await;
    if let Some((body, cuts)) = left {
        wait_for_settings(state, outcome, body, cuts);
    }
}

// The entries a shorter retention keeps were written with the old one's expiry; they take the
// organization's retention now, which a later change may have shortened further.
async fn shorten_expiry(
    state: &AppState,
    clickhouse: &kaeso_store::clickhouse::ClickHouse,
    job: &log_jobs::LogJob,
) -> Result<(), StoreError> {
    let Some(org) = kaeso_store::pg::orgs::get(&state.pg, job.org_id).await? else {
        return Ok(());
    };
    let content = job.kind == "shrink_content";
    let days = if content {
        org.content_retention_days.min(org.metadata_retention_days)
    } else {
        org.metadata_retention_days
    };
    let days = u32::try_from(days.max(1)).unwrap_or(1);
    ch::shorten_expiry(clickhouse, job.org_id, days, content).await
}

pub async fn run_jobs(state: &AppState) -> Result<crate::jobs::Ran, StoreError> {
    let Some(clickhouse) = state.clickhouse.as_ref() else {
        return Ok(crate::jobs::Ran::idle(
            "request logs are off; log jobs wait",
        ));
    };
    let jobs = log_jobs::pending(&state.pg, 20).await?;
    let pending = !jobs.is_empty();
    let mut done = 0;
    for job in jobs {
        let mut result = ch::delete_range(
            clickhouse,
            job.org_id,
            job.project_id,
            job.from_at,
            job.to_at,
            job.kind == "shrink_content",
        )
        .await;
        if result.is_ok() && job.kind.starts_with("shrink_") {
            result = shorten_expiry(state, clickhouse, &job).await;
        }
        let error = result.as_ref().err().map(ToString::to_string);
        log_jobs::finish(&state.pg, job.id, state.clock.now(), error.as_deref()).await?;
        if error.is_none() {
            done += 1;
        }
    }
    Ok(crate::jobs::Ran::of(
        format!("{done} log jobs done"),
        pending,
    ))
}

// The model a router says it chose, else the one its reply names, as OpenRouter's does.
fn chosen_model(o: &Outcome) -> String {
    o.chosen_model
        .clone()
        .or_else(|| o.router.then(|| o.response_model.clone()).flatten())
        .filter(|m| Some(m) != o.model_id.as_ref())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(size: u64) -> Entry {
        Entry {
            seq: 0,
            log: None,
            content: None,
            parts: Vec::new(),
            call: None,
            call_content: None,
            size,
            retried: false,
        }
    }

    #[test]
    fn rows_of_two_failed_writes_go_back_in_order_and_the_oldest_are_dropped_first() {
        let buffer = Buffer::default();
        let cap = 3000;
        // The writer's batch: one large row and fifteen small ones after it.
        buffer.push(entry(2000), cap, usize::MAX);
        for _ in 0..15 {
            buffer.push(entry(10), cap, usize::MAX);
        }
        let older = buffer.take(100);
        // The last flush's batch, beside it: one large row, newer than all of those.
        buffer.push(entry(2000), cap, usize::MAX);
        let newer = buffer.take(100);
        // Both writes fail, the older batch back first; together they are over the cap.
        buffer.put_back(older, cap);
        buffer.put_back(newer, cap);
        assert_eq!(buffer.dropped(), 1);
        let kept: Vec<u64> = buffer.take(100).iter().map(|e| e.seq).collect();
        assert_eq!(
            kept,
            (1..=16).collect::<Vec<u64>>(),
            "only the oldest row was dropped"
        );
    }

    #[test]
    fn the_endpoint_filter_lists_every_endpoint_the_log_names() {
        // Every string `endpoint` returns, read from its source, is one the filter accepts.
        let source = include_str!("logs.rs");
        let start = source.find("pub fn endpoint(o: &Outcome)").unwrap();
        let end = start + source[start..].find("\n}\n").unwrap();
        let mut named: Vec<&str> = source[start..end].split('"').skip(1).step_by(2).collect();
        named.sort_unstable();
        named.dedup();
        let mut listed = ENDPOINTS.to_vec();
        listed.sort_unstable();
        assert_eq!(named, listed);
    }

    fn row(size: u64) -> Entry {
        Entry {
            seq: 0,
            log: None,
            content: None,
            parts: Vec::new(),
            call: None,
            call_content: None,
            size,
            retried: false,
        }
    }

    fn seqs(entries: &[Entry]) -> Vec<u64> {
        entries.iter().map(|e| e.seq).collect()
    }

    #[test]
    fn rows_from_every_thread_are_taken_put_back_and_dropped_oldest_first() {
        let buffer = std::sync::Arc::new(Buffer::default());
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let buffer = buffer.clone();
                std::thread::spawn(move || {
                    for _ in 0..25 {
                        buffer.push(row(10), u64::MAX, usize::MAX);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(buffer.len(), 100);

        let first = buffer.take(30);
        assert_eq!(seqs(&first), (0..30).collect::<Vec<_>>());
        buffer.put_back(first, u64::MAX);
        assert_eq!(buffer.len(), 100);

        buffer.push(row(10), 500, usize::MAX);
        assert_eq!(buffer.len(), 50);
        assert_eq!(buffer.dropped(), 51);
        assert_eq!(
            seqs(&buffer.take(usize::MAX)),
            (51..=100).collect::<Vec<_>>()
        );
        assert!(buffer.is_empty());
    }

    #[test]
    fn a_body_read_while_it_was_decoded_is_not_read_again() {
        let long = format!(r#"{{"messages":[{{"content":"{}"}}]}}"#, "x".repeat(600));
        let logged = |left: Option<Keep>, cuts: Cuts| {
            let content = Content {
                body: Some(Bytes::from(long.clone())),
                body_logged: left,
                cuts,
                history: &["messages"],
                keep: Keep::nothing(),
                request_id: RequestId::new(),
            };
            match content.logged(None, None, None).body.unwrap() {
                LoggedBody::Whole(text) => (text, 0),
                LoggedBody::Cut(_, skeleton) => (skeleton.text, skeleton.placeholders),
            }
        };
        let early = Some(Keep::nothing());
        let split = log_parts::read(Bytes::from(long.clone()), &["messages"], None).split;
        let cut = split.as_ref().unwrap().skeleton(&long).unwrap();
        let cut = (cut.text, cut.placeholders);
        assert_eq!(logged(early, Cuts::from(split)), cut);
        // Said to have no parts, the body would only show some if it were read.
        assert_eq!(logged(early, Cuts::Whole), (long.clone(), 0));
        // Masked since, or kept with media the log now leaves out, it is.
        assert_eq!(logged(early, Cuts::Unread), cut);
        assert_eq!(logged(Some(Keep::media()), Cuts::Whole), cut);
    }

    const PROJECT: Uuid = Uuid::from_u128(1);

    fn with_part(size: u64, project: Uuid, text: &str) -> Entry {
        let mut entry = row(size);
        entry.parts = vec![PartRow {
            org_id: Uuid::nil(),
            project_id: project,
            hash: log_parts::hash(text),
            body: text.into(),
            first_at: OffsetDateTime::UNIX_EPOCH,
            last_at: OffsetDateTime::UNIX_EPOCH,
            expires_at: OffsetDateTime::UNIX_EPOCH,
        }];
        entry
    }

    fn bytes(buffer: &Buffer) -> u64 {
        buffer.bytes.load(Ordering::Relaxed)
    }

    #[test]
    fn a_part_that_several_rows_wait_with_is_held_and_counted_once() {
        let buffer = Buffer::default();
        let text = "history ".repeat(100);
        let part = part_bytes(&text);
        for _ in 0..3 {
            buffer.push(with_part(10, PROJECT, &text), u64::MAX, usize::MAX);
        }
        assert_eq!(bytes(&buffer), 30 + part);
        buffer.push(
            with_part(10, Uuid::from_u128(2), &text),
            u64::MAX,
            usize::MAX,
        );
        assert_eq!(
            bytes(&buffer),
            40 + 2 * part,
            "another project's part is its own"
        );

        let batch = buffer.take(2);
        assert!(Arc::ptr_eq(
            &batch[0].parts[0].body,
            &batch[1].parts[0].body
        ));
        assert_eq!(bytes(&buffer), 20 + 2 * part, "the third row still waits");
        let writing = InWrite::of(&buffer, &batch);
        let rest = buffer.take(2);
        assert_eq!(bytes(&buffer), 0);

        // A request that names a part while it is written holds that text, not one of its own.
        let hash = log_parts::hash(&text);
        let again = buffer.shared(PROJECT, text.as_bytes(), &[(hash, 0..text.len())]);
        assert!(Arc::ptr_eq(&again[0], &batch[0].parts[0].body));

        writing.put_back(batch, u64::MAX);
        assert_eq!(bytes(&buffer), 20 + part);
        let batch = buffer.take(2);
        drop(InWrite::of(&buffer, &batch));
        drop(InWrite::of(&buffer, &rest));
        assert!(buffer.lock_parts().is_empty(), "a written part is let go");
    }

    #[test]
    fn a_dropped_row_leaves_the_part_a_newer_row_waits_with() {
        let buffer = Buffer::default();
        let text = "history ".repeat(100);
        let cap = 100 + part_bytes(&text);
        buffer.push(with_part(60, PROJECT, &text), cap, usize::MAX);
        buffer.push(with_part(60, PROJECT, &text), cap, usize::MAX);
        assert_eq!((buffer.dropped(), buffer.len()), (1, 1));
        assert_eq!(bytes(&buffer), 60 + part_bytes(&text));
        assert_eq!(&*buffer.take(1)[0].parts[0].body, text);

        buffer.push(with_part(cap, PROJECT, "too long"), cap, usize::MAX);
        assert_eq!((buffer.dropped(), bytes(&buffer)), (2, 0));
        assert!(
            !buffer
                .lock_parts()
                .contains_key(&(PROJECT, log_parts::hash("too long")))
        );
    }

    #[test]
    fn a_partial_take_leaves_the_newer_rows_in_order_for_the_next() {
        let buffer = std::sync::Arc::new(Buffer::default());
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let buffer = buffer.clone();
                std::thread::spawn(move || {
                    for _ in 0..50 {
                        buffer.push(row(10), u64::MAX, usize::MAX);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let mut taken = Vec::new();
        loop {
            let batch = buffer.take(37);
            if batch.is_empty() {
                break;
            }
            assert!(batch.len() <= 37);
            taken.extend(seqs(&batch));
        }
        assert_eq!(taken, (0..400).collect::<Vec<_>>());
        assert!(buffer.is_empty());
    }

    #[test]
    fn expiry_dates_stop_at_the_last_second_the_log_stores() {
        let at = time::macros::datetime!(2026-10-16 12:00 UTC);
        assert_eq!(days(at, 30), time::macros::datetime!(2026-11-15 12:00 UTC));
        assert_eq!(days(at, 36_500), LAST_EXPIRY);
        assert_eq!(days(at, i32::MAX), LAST_EXPIRY);
        assert_eq!(days(OffsetDateTime::UNIX_EPOCH, i32::MAX), LAST_EXPIRY);
    }

    fn raw(json: &str) -> kaeso_kpp::RawJson {
        kaeso_kpp::RawJson::from_string(json.to_owned()).unwrap()
    }

    fn logged_replies() -> Vec<(&'static str, Response)> {
        use kaeso_kpp::{
            Block, CacheWriteBreakdown, Citation, Opaque, OpaqueKind, RawItem, RawUsage,
            ReasoningBlock, RefusalBlock, StopReason, TextBlock, Usage,
        };
        let anthropic = DialectId::AnthropicMessages;
        let responses = DialectId::OpenAiResponses;

        let mut text = TextBlock::new("Paris is the capital of France.");
        text.citations.push(Citation::new(
            anthropic,
            raw(r#"{"type":"char_location","cited_text":"Paris","document_index":0}"#),
        ));
        let mut plain = Response::new("msg_01", "claude-sonnet-4-5", vec![Block::Text(text)]);
        plain.usage = Usage::new(12, 8);
        plain.usage.cache_read_tokens = 4;
        plain.usage.cache_write_tokens = 6;
        plain.usage.cache_write_breakdown = Some(CacheWriteBreakdown::new(6, 0));
        plain.usage.raw = Some(RawUsage::new(
            anthropic,
            serde_json::json!({"service_tier": "standard"}),
        ));

        let mut tools = Response::new(
            "resp_01",
            "gpt-5",
            vec![
                Block::text("Checking both cities."),
                Block::tool_call("call_1", "get_weather", raw(r#"{"city":"Paris"}"#)),
                Block::tool_call("call_2", "get_weather", raw(r#"{"city":"Berlin"}"#)),
            ],
        );
        tools.stop = StopReason::ToolUse;
        tools.usage = Usage::new(40, 22);

        let mut thinking = ReasoningBlock::new(anthropic);
        thinking.text.push("The user asks for a sum.".into());
        thinking.opaque.push(Opaque::new(
            anthropic,
            OpaqueKind::AnthropicThinkingSignature,
            "c2lnbmF0dXJl",
        ));
        let mut summary = ReasoningBlock::new(responses);
        summary.summary.push("Added the numbers.".into());
        summary.opaque.push(Opaque::new(
            responses,
            OpaqueKind::OpenAiEncryptedReasoning,
            "ZW5jcnlwdGVk",
        ));
        let mut redacted = ReasoningBlock::new(anthropic);
        redacted.opaque.push(Opaque::new(
            anthropic,
            OpaqueKind::AnthropicRedactedThinking,
            "cmVkYWN0ZWQ=",
        ));
        let mut reasoning = Response::new(
            "msg_02",
            "claude-opus-4-5",
            vec![
                Block::Reasoning(thinking),
                Block::Reasoning(summary),
                Block::Reasoning(redacted),
                Block::text("4"),
            ],
        );
        reasoning.stop = StopReason::MaxTokens;
        reasoning.usage = Usage::new(30, 120);
        reasoning.usage.reasoning_tokens = Some(100);

        let mut refusal = Response::new(
            "chatcmpl_01",
            "gpt-4o",
            vec![Block::Refusal(RefusalBlock::new("I can't help with that."))],
        );
        refusal.stop = StopReason::Refusal;
        refusal.usage = Usage::new(9, 7);

        let mut unknown = Response::new(
            "msg_03",
            "claude-sonnet-4-5",
            vec![
                Block::Unknown(RawItem::new(
                    anthropic,
                    raw(
                        r#"{"type":"server_tool_use","id":"srvtoolu_01","name":"web_search","input":{"query":"kaeso"}}"#,
                    ),
                )),
                Block::text("Found it."),
            ],
        );
        unknown.stop = StopReason::StopSequence("END".into());
        unknown.usage = Usage::new(20, 5);

        let mut other = Response::new("resp_02", "gpt-5", vec![]);
        other.stop = StopReason::Other("incomplete".into());
        other.usage = Usage::new(3, 0);

        vec![
            ("text", plain),
            ("tool_calls", tools),
            ("reasoning", reasoning),
            ("refusal", refusal),
            ("unknown_blocks", unknown),
            ("other_stop", other),
        ]
    }

    #[test]
    fn logged_replies_keep_the_v0_1_form() {
        for (name, reply) in logged_replies() {
            let stored = reply_json(&reply).unwrap();
            let value: serde_json::Value = serde_json::from_str(&stored).unwrap();
            assert!(value.get("format").is_none(), "{name}");
            insta::assert_snapshot!(
                format!("logged_reply_{name}"),
                serde_json::to_string_pretty(&value).unwrap()
            );
            let back: Response = serde_json::from_str(&stored).unwrap();
            assert_eq!(back, reply, "{name}");
        }
    }

    fn media_replies() -> Vec<(&'static str, Reply)> {
        use kaeso_kpp::{
            GeneratedImage, ImageResponse, Source, SpeechResponse, TranscriptionResponse,
        };
        let image = Reply::Image(ImageResponse::new(
            "gpt-image-2",
            vec![
                GeneratedImage::new(Source::bytes("image/png", &b"\x89PNG\r\n\x1a\n"[..])),
                GeneratedImage::new(Source::Url("https://example.com/otter.png".into())),
            ],
        ));
        let speech = Reply::Speech(SpeechResponse::new(
            "gpt-4o-mini-tts",
            Source::bytes("audio/mpeg", &b"ID3\x04"[..]),
        ));
        let transcript = Reply::Transcription(TranscriptionResponse::new("whisper-1", "Hello."));
        let decide = Reply::Decide(decide_reply());
        let rerank = Reply::Rerank(rerank_reply());
        vec![
            ("image", image),
            ("speech", speech),
            ("transcription", transcript),
            ("decide", decide),
            ("rerank", rerank),
        ]
    }

    #[test]
    fn replies_that_are_not_chat_are_logged_under_their_kind() {
        for (name, reply) in media_replies() {
            for (keep, kept) in [(Keep::media(), "kept"), (Keep::nothing(), "left_out")] {
                let stored = media_reply_json(&reply, &mut keep.clone()).unwrap();
                let value: serde_json::Value = serde_json::from_str(&stored).unwrap();
                assert!(stored.starts_with(r#"{"format":2,"#), "{stored}");
                assert!(value["format"] == 2 && value.get(name).is_some(), "{name}");
                insta::assert_snapshot!(
                    format!("logged_reply_{name}_{kept}"),
                    serde_json::to_string_pretty(&value).unwrap()
                );
            }
        }
    }

    // A small request's reply is written on its own thread and any other off it, from a copy.
    #[tokio::test]
    async fn a_reply_is_logged_the_same_wherever_it_is_written() {
        let file = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            [&b"\x89PNG\r\n\x1a\n"[..], &[1; 60]].concat(),
        );
        let mut replies = Vec::new();
        for (name, mut reply) in logged_replies() {
            let outcome =
                || crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
            let mut plain = outcome();
            plain.reply = Some(reply.clone());
            replies.push((name, plain, reply_json(&reply).unwrap()));
            let found = format!("It is data:image/png;base64,{file} as asked.");
            reply.blocks.push(kaeso_kpp::Block::text(found));
            let mut with_file = outcome();
            with_file.reply = Some(reply.clone());
            replies.push((name, with_file, reply_json(&reply).unwrap()));
            let mut gathered = outcome();
            gathered.media_reply_logged = Some(reply_json(&reply).unwrap());
            replies.push((name, gathered, reply_json(&reply).unwrap()));
        }
        for keep in [Keep::nothing(), Keep::media(), Keep::up_to(20)] {
            let small = Bytes::from_static(br#"{"model":"m"}"#);
            let large = Bytes::from(format!(
                r#"{{"model":"{}"}}"#,
                "m ".repeat(crate::model_api::pipeline::OFF_THREAD_BYTES / 2)
            ));
            for (name, outcome, json) in &replies {
                let expected = log_media::without_media(json, &mut keep.clone())
                    .unwrap_or_else(|| json.clone());
                for body in [None, Some(&small), Some(&large)] {
                    let logged = logged_content(outcome, body.cloned(), Cuts::Unread, keep).await;
                    assert_eq!(logged.reply, expected, "{name} {keep:?}");
                }
            }
            for (name, reply) in media_replies() {
                let expected = media_reply_json(&reply, &mut keep.clone()).unwrap();
                let mut outcome =
                    crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
                outcome.media_reply = Some(reply);
                let logged = logged_content(&outcome, None, Cuts::Unread, keep).await;
                assert_eq!(logged.reply, expected, "{name} {keep:?}");
            }
        }
    }

    fn rerank_reply() -> kaeso_kpp::RerankResponse {
        use kaeso_kpp::{RerankDocument, RerankResponse, RerankResult};
        let mut reply = RerankResponse::new(
            "rerank-v5.0-fast",
            vec![
                RerankResult::new(1, 0.93).with_document(RerankDocument::new("Paris")),
                RerankResult::new(0, 0.12),
            ],
        );
        reply.id = Some("rr_1".into());
        reply.usage = kaeso_kpp::Usage::new(61, 0);
        reply
    }

    fn decide_reply() -> kaeso_kpp::DecideResponse {
        use kaeso_kpp::{
            Answer, AnswerValue, ChoiceAnswer, DecideResponse, PredicateAnswer, Refusal,
            ScoreAnswer,
        };
        let mut reply = DecideResponse::new(
            "gpt-6-luna",
            vec![
                Answer::new(AnswerValue::Predicate(PredicateAnswer::new(0.82))),
                Answer::new(AnswerValue::Choice(ChoiceAnswer::new(
                    1,
                    vec![Some(0.1), Some(0.7), Some(0.2)],
                )))
                .with_confidence(Some(0.55)),
                Answer::new(AnswerValue::Score(ScoreAnswer::new(
                    1.4,
                    vec![Some(0.1), Some(0.4), Some(0.5)],
                )))
                .with_confidence(Some(0.3)),
                Answer::new(AnswerValue::Refusal(Refusal::new())),
            ],
        );
        reply.usage = kaeso_kpp::Usage::new(1200, 0);
        reply.usage.cache_read_tokens = 1024;
        reply
    }

    #[test]
    fn the_cost_basis_says_none_measured_estimated_or_reported_in_that_order() {
        use crate::model_api::hooks::VideoCall;
        use crate::services::response_cache::Verdict;
        let answered = || {
            let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
            o.status = 200;
            o
        };
        assert_eq!(cost_basis(&answered()), "", "read as reported");

        let mut unknown_model = answered();
        unknown_model.status = 404;
        assert_eq!(cost_basis(&unknown_model), "none");
        let mut hit = answered();
        hit.response_cache = Some(Verdict::Hit);
        hit.usage_estimated = true;
        assert_eq!(cost_basis(&hit), "none", "a hit costs nothing");
        let mut job = answered();
        job.video = Some(VideoCall::Create);
        assert_eq!(cost_basis(&job), "none", "billed when it ends");

        let mut gone = answered();
        gone.status = 499;
        gone.usage_estimated = true;
        assert_eq!(
            cost_basis(&gone),
            "estimated",
            "a disconnect with estimated tokens"
        );
        let mut left_early = gone.clone();
        left_early.usage_estimated = false;
        assert_eq!(
            cost_basis(&left_early),
            "none",
            "nothing reached the provider"
        );

        let mut heard = answered();
        heard.usage_estimated = true;
        heard.media = Some(kaeso_core::cost::MediaUnits {
            input_ms: 3000,
            measured: true,
            ..Default::default()
        });
        assert_eq!(
            cost_basis(&heard),
            "measured",
            "measured comes before estimated"
        );
    }

    #[test]
    fn rerankings_are_logged_at_their_endpoint() {
        let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
        o.kind = RequestKind::Rerank;
        o.ingress = DialectId::CohereRerank;
        assert_eq!(endpoint(&o), "rerank");
    }

    #[test]
    fn decisions_are_logged_at_their_own_endpoints() {
        let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
        o.kind = RequestKind::Decide;
        for (ingress, name) in [
            (DialectId::OpenAiDecisions, "decisions"),
            (DialectId::SystemOne, "systemone"),
            (DialectId::GeminiDecisions, "decisions"),
        ] {
            o.ingress = ingress;
            assert_eq!(endpoint(&o), name, "{ingress}");
        }
    }

    #[tokio::test]
    async fn a_tool_calls_content_is_logged_without_its_media_however_it_is_written() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
        let arguments = format!(r#"{{"note":"\ud83d","picture":"data:image/png;base64,{png}"}}"#);
        let result = format!(
            r#"{{"content":[{{"type":"image","data":"{png}","mimeType":"image/png"}},{{"type":"resource","resource":{{"mimeType":"application/x-thing","blob":"{}"}}}}]}}"#,
            png.trim_end_matches('=').repeat(40_000)
        );
        assert!(result.len() > crate::model_api::pipeline::OFF_THREAD_BYTES);
        let (arguments, result) = tool_call_content((arguments, result), Keep::nothing()).await;
        assert!(!arguments.contains(png) && !result.contains(&png[..60]));
        assert!(
            arguments.starts_with(r#"{"note":"\ud83d","picture":{"kaeso_media":"#),
            "{arguments}"
        );
        assert_eq!(
            result.matches(r#""reason":"not_kept""#).count(),
            2,
            "{result}"
        );
        let (_, kept) = tool_call_content(
            (
                String::new(),
                format!(r#"{{"data":"{png}","mimeType":"image/png"}}"#),
            ),
            Keep::media(),
        )
        .await;
        assert!(kept.contains(png));
    }

    #[test]
    fn costs_beyond_the_log_are_saturated_instead_of_lost() {
        let id = RequestId::new();
        assert_eq!(logged_cost(Decimal::new(21, 3), id), 21_000_000_000);
        assert_eq!(
            logged_cost(Decimal::MAX, id),
            kaeso_core::cost::COST_RAW_MAX
        );
    }
}

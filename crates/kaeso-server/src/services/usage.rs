use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::future::BoxFuture;

use kaeso_core::cost;
use kaeso_core::id::OrgId;
use kaeso_core::limits::{self, Limit, Since, Subject};
use kaeso_core::notifications::Kind;
use kaeso_kpp::Usage;
use kaeso_mail::{Budget, BudgetAlert, LimitKind, LimitMeasure, LimitPeriod};
use kaeso_store::StoreError;
use kaeso_store::pg::limits::{self as store, MediaSums, UsageRow};
use kaeso_store::pg::notifications;
use kaeso_store::pg::usage::ToolUsageRow;
use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::model_api::hooks::{Caller, Outcome, Settled, Sink};
use crate::platform::audit::Action;
use crate::services::limits::{self as engine, Charge};
use crate::services::notifications::system;
use crate::state::AppState;

pub mod spool;

type BatchKey = (
    Date,
    Option<OffsetDateTime>,
    Uuid,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
    String,
    String,
    String,
    String,
    Option<Uuid>,
    Option<Uuid>,
);

// Rows a flush took stay counted until PostgreSQL has them: a limit counter rebuilt while the
// write is under way would otherwise miss them for the rest of its period.
const SHARDS: usize = 16;

type Open = HashMap<BatchKey, UsageRow>;

// Requests add to the shard of their thread, so finishing ones never wait on each other. A
// flush and `pending` hold `rows` across every shard: a limit never sees a flush half done.
#[derive(Debug, Default)]
pub struct Batch {
    open: [Mutex<Open>; SHARDS],
    rows: Mutex<Rows>,
    // Held by a flush from the moment it takes usage until PostgreSQL has it or it waits again,
    // so the last flush at shutdown knows when no write is under way.
    writing: tokio::sync::Mutex<()>,
}

#[derive(Debug, Default)]
struct Rows {
    // Oldest first: a write under way, or one that failed and goes again under the same id.
    taken: Vec<Taken>,
}

/// Usage taken for one write to PostgreSQL, under the id the write records with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub id: Uuid,
    pub rows: Vec<UsageRow>,
    pub tools: Vec<ToolUsageRow>,
    // The spool file it was read from, removed once every write from it is done.
    from: Option<Arc<PathBuf>>,
}

impl Taken {
    pub fn len(&self) -> usize {
        self.rows.len() + self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // One write per row, under ids every gateway derives alike from the batch's, so two that split
    // the same spooled batch never both add a row.
    fn pieces(&self) -> Vec<Taken> {
        let piece = |n: usize, rows: Vec<UsageRow>, tools: Vec<ToolUsageRow>| Taken {
            id: Uuid::from_u128(self.id.as_u128() ^ (n as u128 + 1)),
            rows,
            tools,
            from: self.from.clone(),
        };
        let models = self.rows.iter().map(|r| (vec![r.clone()], Vec::new()));
        let tools = self.tools.iter().map(|t| (Vec::new(), vec![*t]));
        models
            .chain(tools)
            .enumerate()
            .map(|(n, (rows, tools))| piece(n, rows, tools))
            .collect()
    }
}

fn key_of(row: &UsageRow) -> BatchKey {
    (
        row.day,
        row.quarter,
        row.project_id,
        row.api_key_id,
        row.user_id,
        row.service_account_id,
        row.provider.clone(),
        row.model_id.clone(),
        row.ingress_dialect.clone(),
        row.egress_dialect.clone(),
        row.credential_id,
        row.source_id,
    )
}

fn add_keyed(open: &mut Open, key: BatchKey, row: UsageRow) {
    match open.entry(key) {
        std::collections::hash_map::Entry::Occupied(mut e) => merge(e.get_mut(), &row),
        std::collections::hash_map::Entry::Vacant(e) => {
            e.insert(row);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Batch {
    fn shard(&self) -> &Mutex<Open> {
        let [first, ..] = &self.open;
        self.open
            .get(crate::shard::of_this_thread(SHARDS))
            .unwrap_or(first)
    }

    pub fn add(&self, row: UsageRow) {
        let key = key_of(&row);
        add_keyed(&mut lock(self.shard()), key, row);
    }

    /// Takes the usage counted so far, with `tools`, for a write under a new id; `None` when there
    /// is none.
    pub fn take(&self, tools: Vec<ToolUsageRow>) -> Option<Taken> {
        let mut state = lock(&self.rows);
        let mut merged = Open::new();
        for shard in &self.open {
            let drained: Vec<(BatchKey, UsageRow)> = lock(shard).drain().collect();
            for (key, row) in drained {
                add_keyed(&mut merged, key, row);
            }
        }
        let mut rows: Vec<UsageRow> = merged.into_values().collect();
        rows.sort_by(|a, b| unique_key(a).cmp(&unique_key(b)));
        if rows.is_empty() && tools.is_empty() {
            return None;
        }
        let taken = Taken {
            id: Uuid::now_v7(),
            rows,
            tools,
            from: None,
        };
        state.taken.push(taken.clone());
        Some(taken)
    }

    /// The oldest write that is taken and not done.
    pub fn oldest(&self) -> Option<Taken> {
        lock(&self.rows).taken.first().cloned()
    }

    /// Every write taken and not done, oldest first.
    pub fn waiting(&self) -> Vec<Taken> {
        lock(&self.rows).taken.clone()
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.rows).taken.is_empty() && self.open.iter().all(|s| lock(s).is_empty())
    }

    // Done: PostgreSQL has it, or it can never be written. Gives the spool file to remove once
    // nothing from it waits any longer.
    fn done(&self, id: Uuid) -> Option<Arc<PathBuf>> {
        let mut state = lock(&self.rows);
        let at = state.taken.iter().position(|t| t.id == id)?;
        let from = state.taken.remove(at).from?;
        (!state
            .taken
            .iter()
            .any(|t| t.from.as_ref().is_some_and(|f| Arc::ptr_eq(f, &from))))
        .then_some(from)
    }

    fn split(&self, id: Uuid) -> Vec<Taken> {
        let mut state = lock(&self.rows);
        let Some(at) = state.taken.iter().position(|t| t.id == id) else {
            return Vec::new();
        };
        let pieces = state.taken.get(at).map(Taken::pieces).unwrap_or_default();
        state.taken.splice(at..=at, pieces.clone());
        pieces
    }

    // Writes read from the spool, to go before anything counted since; ids already here stay once.
    fn restore(&self, spooled: Vec<Taken>) {
        let mut state = lock(&self.rows);
        let fresh: Vec<Taken> = spooled
            .into_iter()
            .filter(|s| !state.taken.iter().any(|t| t.id == s.id))
            .collect();
        state.taken.splice(0..0, fresh);
    }

    /// What `l` counts of the usage not yet written: `project`'s, or for an organization's
    /// limit that of the projects it counts.
    pub fn pending(&self, project: Uuid, l: &limits::Limit, since: Since) -> store::Used {
        let mut used = store::Used::default();
        self.each_pending(project, l, |r| {
            let counts = match since {
                Since::Ever => true,
                Since::Days(day) => r.day >= day,
                Since::At(at) => quarter_of(r) >= whole(at, 900),
            };
            if counts {
                used.add(&used_of(r));
            }
        });
        used
    }

    /// [`Batch::pending`] by UTC hour from `from` on, for a rolling window.
    pub fn pending_by_hour(
        &self,
        project: Uuid,
        l: &limits::Limit,
        from: OffsetDateTime,
    ) -> Vec<(i64, store::Used)> {
        let from = whole(from, 3600);
        let mut hours: std::collections::BTreeMap<i64, store::Used> =
            std::collections::BTreeMap::new();
        self.each_pending(project, l, |r| {
            let hour = whole(quarter_of(r), 3600);
            if hour >= from {
                hours
                    .entry(hour.unix_timestamp())
                    .or_default()
                    .add(&used_of(r));
            }
        });
        hours.into_iter().collect()
    }

    fn each_pending(&self, project: Uuid, l: &limits::Limit, mut each: impl FnMut(&UsageRow)) {
        let state = lock(&self.rows);
        let open: Vec<std::sync::MutexGuard<'_, Open>> = self.open.iter().map(lock).collect();
        for r in open
            .iter()
            .flat_map(|o| o.values())
            .chain(state.taken.iter().flat_map(|t| &t.rows))
            .filter(|r| match l.subject {
                Subject::Org(org) => {
                    r.org_id == org && (l.projects.is_empty() || l.projects.contains(&r.project_id))
                }
                Subject::Project(_) => r.project_id == project,
                Subject::User(u) => r.project_id == project && r.user_id == Some(u),
                Subject::ServiceAccount(s) => {
                    r.project_id == project && r.service_account_id == Some(s)
                }
                Subject::Key(k) => r.project_id == project && r.api_key_id == Some(k),
            })
            .filter(|r| {
                l.scope.matches(limits::Target {
                    model: r.catalogue_model_id,
                    model_id: &r.model_id,
                    provider: &r.provider,
                })
            })
        {
            each(r);
        }
    }
}

fn whole(at: OffsetDateTime, secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(at.unix_timestamp().div_euclid(secs) * secs).unwrap_or(at)
}

fn quarter_of(r: &UsageRow) -> OffsetDateTime {
    r.quarter
        .unwrap_or_else(|| r.day.with_time(time::Time::MIDNIGHT).assume_utc())
}

fn used_of(r: &UsageRow) -> store::Used {
    store::Used {
        tokens: r
            .input_tokens
            .saturating_add(r.output_tokens)
            .saturating_add(r.cache_read_tokens)
            .saturating_add(r.cache_write_tokens),
        input: r.input_tokens,
        output: r.output_tokens,
        cache_read: r.cache_read_tokens,
        cache_write: r.cache_write_tokens,
        cost: r.cost,
        succeeded: r.requests.saturating_sub(r.errors),
    }
}

type UniqueKey<'a> = (
    Uuid,
    Date,
    Option<OffsetDateTime>,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    Option<Uuid>,
    Option<Uuid>,
);

fn unique_key(r: &UsageRow) -> UniqueKey<'_> {
    (
        r.project_id,
        r.day,
        r.quarter,
        r.api_key_id,
        r.user_id,
        r.service_account_id,
        &r.provider,
        &r.model_id,
        &r.ingress_dialect,
        &r.egress_dialect,
        r.credential_id,
        r.source_id,
    )
}

fn merge(into: &mut UsageRow, add: &UsageRow) {
    into.requests = into.requests.saturating_add(add.requests);
    into.errors = into.errors.saturating_add(add.errors);
    into.input_tokens = into.input_tokens.saturating_add(add.input_tokens);
    into.output_tokens = into.output_tokens.saturating_add(add.output_tokens);
    into.cache_read_tokens = into.cache_read_tokens.saturating_add(add.cache_read_tokens);
    into.cache_write_tokens = into
        .cache_write_tokens
        .saturating_add(add.cache_write_tokens);
    into.reasoning_tokens = into.reasoning_tokens.saturating_add(add.reasoning_tokens);
    into.cost = into.cost.saturating_add(add.cost);
    into.media.add(&add.media);
}

fn i(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn never_fits(e: &StoreError) -> bool {
    let StoreError::Postgres(sqlx::Error::Database(db)) = e else {
        return false;
    };
    db.code()
        .is_some_and(|code| code.starts_with("22") || code.starts_with("23"))
}

// Tool calls are counted in memory per day, project and server, so a warm call writes nothing;
// the same flush as model usage writes them.
#[derive(Debug, Default)]
pub struct ToolBatch([Mutex<HashMap<ToolKey, (i64, i64)>>; SHARDS]);

type ToolKey = (time::Date, Uuid, Uuid, Uuid);

impl ToolBatch {
    pub fn add(
        &self,
        at: time::OffsetDateTime,
        org: Uuid,
        project: Uuid,
        server: Uuid,
        failed: bool,
    ) {
        let day = at.to_offset(time::UtcOffset::UTC).date();
        let [first, ..] = &self.0;
        let shard = self
            .0
            .get(crate::shard::of_this_thread(SHARDS))
            .unwrap_or(first);
        let mut open = lock(shard);
        let counts = open.entry((day, org, project, server)).or_default();
        counts.0 += 1;
        counts.1 += i64::from(failed);
    }

    fn take(&self) -> Vec<ToolUsageRow> {
        let mut merged: HashMap<ToolKey, (i64, i64)> = HashMap::new();
        for shard in &self.0 {
            let drained: Vec<(ToolKey, (i64, i64))> = lock(shard).drain().collect();
            for (key, (calls, errors)) in drained {
                let counts = merged.entry(key).or_default();
                counts.0 += calls;
                counts.1 += errors;
            }
        }
        let mut rows: Vec<ToolUsageRow> = merged
            .into_iter()
            .map(
                |((day, org_id, project_id, server_id), (calls, errors))| ToolUsageRow {
                    day,
                    org_id,
                    project_id,
                    server_id,
                    calls,
                    errors,
                },
            )
            .collect();
        rows.sort_by_key(|r| (r.project_id, r.day, r.server_id));
        rows
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|s| lock(s).is_empty())
    }
}

/// Writes the usage counted so far, after what waits from earlier writes that failed or from the
/// spool; the number of rows PostgreSQL took.
pub async fn flush(state: &AppState) -> Result<usize, StoreError> {
    let _writing = state.usage.writing.lock().await;
    flush_locked(state).await
}

// What waits goes first, oldest first and under its own id. New usage is taken only once nothing
// waits, so while PostgreSQL is down one write's rows wait, not one more per try.
async fn flush_locked(state: &AppState) -> Result<usize, StoreError> {
    let mut written = 0;
    let mut took = false;
    loop {
        let next = match state.usage.oldest() {
            Some(waiting) => waiting,
            None if took => return Ok(written),
            None => {
                took = true;
                match state.usage.take(state.tool_usage.take()) {
                    Some(taken) => taken,
                    None => return Ok(written),
                }
            }
        };
        written += write(state, next).await?;
    }
}

async fn write(state: &AppState, taken: Taken) -> Result<usize, StoreError> {
    let e = match write_once(state, &taken).await {
        Ok(n) => return Ok(n),
        Err(e) => e,
    };
    if e.is_unavailable() || e.is_conflict() {
        return Err(e);
    }
    if taken.len() == 1 {
        return give_up_if_never_fits(state, &taken, e).await;
    }
    tracing::warn!(error = %e, rows = taken.len(), "cannot record usage in one batch; recording it row by row");
    let mut written = 0;
    for piece in state.usage.split(taken.id) {
        written += match write_once(state, &piece).await {
            Ok(n) => n,
            Err(e) => give_up_if_never_fits(state, &piece, e).await?,
        };
    }
    Ok(written)
}

// A write normally takes milliseconds. One whose server stopped answering without closing the
// connection, as after a failover, would otherwise hold every later write until the kernel gives
// the connection up, about 15 minutes later.
const WRITE_WAIT: Duration = Duration::from_secs(15);

// A write that may already have been committed, whose answer was lost or which another gateway
// replayed from the spool, adds nothing the second time.
async fn write_once(state: &AppState, taken: &Taken) -> Result<usize, StoreError> {
    let added = tokio::time::timeout(
        WRITE_WAIT,
        store::add_usage_once(
            &state.pg,
            taken.id,
            state.clock.now(),
            &taken.rows,
            &taken.tools,
        ),
    )
    .await
    .map_err(|_| StoreError::Postgres(sqlx::Error::Io(std::io::ErrorKind::TimedOut.into())))??;
    let n = if added { taken.len() } else { 0 };
    if taken.from.is_some() {
        metrics::counter!(crate::metrics::USAGE_ROWS_REPLAYED).increment(n as u64);
    }
    done(state, taken.id).await;
    Ok(n)
}

async fn give_up_if_never_fits(
    state: &AppState,
    piece: &Taken,
    e: StoreError,
) -> Result<usize, StoreError> {
    if !never_fits(&e) {
        return Err(e);
    }
    metrics::counter!(crate::metrics::USAGE_ROWS_DROPPED).increment(piece.len() as u64);
    if let Some(row) = piece.rows.first() {
        tracing::error!(
            error = %e,
            org_id = %row.org_id,
            project_id = %row.project_id,
            day = %row.day,
            requests = row.requests,
            "a usage row cannot be recorded; it is dropped"
        );
    }
    if let Some(row) = piece.tools.first() {
        tracing::error!(
            error = %e,
            org_id = %row.org_id,
            project_id = %row.project_id,
            day = %row.day,
            calls = row.calls,
            "a tool usage row cannot be recorded; it is dropped"
        );
    }
    done(state, piece.id).await;
    Ok(0)
}

async fn done(state: &AppState, id: Uuid) {
    if let Some(file) = state.usage.done(id) {
        spool::remove(&file).await;
    }
}

/// What the last flush at shutdown did with the usage still in memory, in rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtShutdown {
    pub written: usize,
    pub spooled: usize,
    pub lost: usize,
}

const SHUTDOWN_RETRY_FIRST: Duration = Duration::from_millis(250);
const SHUTDOWN_RETRY_MOST: Duration = Duration::from_secs(2);

/// The last flush, once requests have ended: writes what is counted, trying again while
/// PostgreSQL is unreachable or a write conflicts, for at most `wait`. What is still unwritten
/// then goes to the spool, for the next gateway that starts.
pub async fn flush_at_shutdown(state: &AppState, wait: Duration) -> AtShutdown {
    let deadline = tokio::time::Instant::now() + wait;
    let mut out = AtShutdown::default();
    let mut retry = SHUTDOWN_RETRY_FIRST;
    loop {
        // A write of the flusher's may be under way; its rows are written, or wait again under
        // their id, once it lets go.
        let Ok(writing) = tokio::time::timeout_at(deadline, state.usage.writing.lock()).await
        else {
            break;
        };
        match tokio::time::timeout_at(deadline, flush_locked(state)).await {
            Ok(Ok(n)) => {
                out.written += n;
                if state.usage.is_empty() && state.tool_usage.is_empty() {
                    return out;
                }
            }
            Ok(Err(e)) => {
                drop(writing);
                tracing::warn!(error = %e, "cannot write usage at shutdown; retrying");
                let next = (tokio::time::Instant::now() + retry).min(deadline);
                tokio::time::sleep_until(next).await;
                retry = (retry * 2).min(SHUTDOWN_RETRY_MOST);
            }
            Err(_) => break,
        }
    }
    let left: Vec<Taken> = {
        state.usage.take(state.tool_usage.take());
        state.usage.waiting()
    };
    let rows: usize = left.iter().map(Taken::len).sum();
    if rows == 0 {
        return out;
    }
    let Some(dir) = state.config.usage.spool() else {
        metrics::counter!(crate::metrics::USAGE_ROWS_DROPPED).increment(rows as u64);
        tracing::error!(
            rows,
            "usage PostgreSQL did not take at shutdown is lost: the spool is off"
        );
        out.lost = rows;
        return out;
    };
    match spool::write(&dir, &left).await {
        Ok(file) => {
            metrics::counter!(crate::metrics::USAGE_ROWS_SPOOLED).increment(rows as u64);
            tracing::warn!(rows, file = %file.display(), "usage PostgreSQL did not take at shutdown waits in the spool for the next start");
            spool::remove_read(&left).await;
            out.spooled = rows;
        }
        Err(e) => {
            metrics::counter!(crate::metrics::USAGE_ROWS_DROPPED).increment(rows as u64);
            tracing::error!(error = %e, dir = %dir.display(), rows, "cannot write usage to the spool at shutdown; it is lost");
            out.lost = rows;
        }
    }
    out
}

/// Whether the provider served the request, so it may cost something. A request Kaeso refused
/// before sending it, or one the provider refused or failed, costs nothing: none of the
/// providers bills a failed request. An app that disconnects is billed for what the provider
/// was sent, and a realtime session (status 101) for what it spoke or heard before it ended.
pub fn served(outcome: &Outcome) -> bool {
    !outcome.is_error()
        || (outcome.status == 499 && (outcome.ttfb.is_some() || outcome.usage_estimated))
}

/// Whether the request's cost is known; the start of a video job or an image generation is
/// priced when it ends.
pub fn cost_known(outcome: &Outcome) -> bool {
    if ended_unasked(outcome) {
        return false;
    }
    if !served(outcome)
        || outcome.response_cache == Some(crate::services::response_cache::Verdict::Hit)
        || billed_when_done(outcome)
    {
        return true;
    }
    let usage = outcome.usage.clone().unwrap_or_default();
    // Audio billed by its length, when neither the provider nor the file said how long it was;
    // a model that bills it in tokens reports them.
    if outcome
        .media
        .as_ref()
        .is_some_and(|m| m.input_length_unknown && m.input_ms == 0)
        && usage.input_tokens == 0
        && usage.output_tokens == 0
    {
        return false;
    }
    if outcome.prices.is_none() && outcome.observed_cost.is_some() {
        return true;
    }
    cost::is_priced(&usage, outcome.prices.as_ref(), outcome.media.as_ref())
}

/// What a request made or heard, for the usage totals: a video job's or an image generation's
/// units count when it ends.
pub fn media_sums(outcome: &Outcome) -> MediaSums {
    let mut sums = MediaSums {
        unpriced: i64::from(!cost_known(outcome)),
        ..MediaSums::default()
    };
    if !served(outcome) || billed_when_done(outcome) {
        return sums;
    }
    if let Some(m) = &outcome.media {
        sums.images = i(m.output_images);
        sums.characters = i(m.characters);
        sums.videos = i(m.output_videos);
        if m.output_videos > 0 {
            sums.video_ms = i(m.output_ms);
            sums.audio_ms = i(m.input_ms);
        } else {
            sums.audio_ms = i(m.input_ms.saturating_add(m.output_ms));
        }
    }
    sums
}

pub fn costed(outcome: &Outcome) -> (Usage, Decimal) {
    let mut usage = outcome.usage.clone().unwrap_or_default();
    // A video job or an image generation is billed once, when it ends; the request that started
    // it costs nothing.
    if !served(outcome)
        || outcome.response_cache == Some(crate::services::response_cache::Verdict::Hit)
        || billed_when_done(outcome)
    {
        return (usage, Decimal::ZERO);
    }
    // A reply that ended before the provider's usage came may have run every search it was
    // allowed, and the provider bills those it ran.
    if outcome.usage_estimated && usage.web_searches.is_none() && outcome.searches_held > 0 {
        usage.web_searches = Some(outcome.searches_held);
    }
    let c = outcome
        .prices
        .as_ref()
        .map_or(outcome.observed_cost.unwrap_or(Decimal::ZERO), |p| {
            cost::cost_with_media(&usage, p, outcome.media.as_ref())
        });
    (usage, c)
}

/// What a reply's usage object says its request cost, from the prices and units the request log
/// counts with, for a usage the reply's encoder hands in.
#[derive(Clone, Debug)]
pub struct ShownCost {
    cached: bool,
    prices: Option<kaeso_core::catalogue::Fields>,
    observed: Option<Decimal>,
    media: Option<cost::MediaUnits>,
    local: Option<crate::services::exchange_rates::Money>,
}

// A JSON number holds 15 significant digits for every reader; no price is finer than this.
const SHOWN_DECIMALS: u32 = 12;
// What a JSON number keeps exactly, the codecs' limit for `cost`.
const SHOWN_DIGITS: u32 = 15;

impl ShownCost {
    /// `local` is the organization's currency when it is not the dollar.
    pub fn of(
        outcome: &Outcome,
        cached: bool,
        local: Option<crate::services::exchange_rates::Money>,
    ) -> Option<ShownCost> {
        (!billed_when_done(outcome)).then(|| ShownCost {
            cached,
            prices: outcome.prices.clone(),
            observed: outcome.observed_cost,
            media: outcome.media.clone(),
            local,
        })
    }

    // The amount, and whether a part of the request had no price.
    fn usd(&self, usage: &Usage) -> Option<(Decimal, bool)> {
        if self.cached {
            return Some((Decimal::ZERO, false));
        }
        let media = self.media.as_ref();
        let unmeasured = media.is_some_and(|m| m.input_length_unknown && m.input_ms == 0)
            && usage.input_tokens == 0
            && usage.output_tokens == 0;
        match (&self.prices, self.observed) {
            (Some(prices), _) => Some((
                cost::cost_with_media(usage, prices, media),
                unmeasured || !cost::is_priced(usage, Some(prices), media),
            )),
            (None, Some(observed)) => Some((observed, unmeasured)),
            (None, None) => (!unmeasured && cost::is_priced(usage, None, media))
                .then_some((Decimal::ZERO, false)),
        }
    }

    pub fn cost(&self, usage: &Usage) -> Option<kaeso_codecs::Cost> {
        let amount = |d: Decimal| {
            let shown = d.round_dp(SHOWN_DECIMALS);
            let shown = shown.round_sf(SHOWN_DIGITS).unwrap_or(shown);
            kaeso_codecs::Amount::parse(&shown.normalize().to_string())
        };
        let (usd, partial) = self.usd(usage)?;
        // Nothing of the request had a price: unknown, as the `kaeso-cost` header says.
        if partial && usd.is_zero() {
            return None;
        }
        let mut shown = kaeso_codecs::Cost::new(amount(usd)?).partial(partial);
        if let Some(money) = &self.local
            && let Some(local) = money.now(usd).and_then(amount)
        {
            shown = shown.with_local(kaeso_codecs::LocalCost::new(money.code.clone(), local));
        }
        Some(shown)
    }
}

// Uploaded audio whose length neither the provider nor the file says is charged to limits at
// the longest it can last, as its hold was; its logged cost stays unknown, but the provider
// bills all of it.
fn charged_cost(outcome: &Outcome, usage: &Usage, c: Decimal) -> Decimal {
    let (Some(m), Some(prices)) = (outcome.media.as_ref(), outcome.prices.as_ref()) else {
        return c;
    };
    let Some(longest) = m
        .longest_input_ms
        .filter(|_| m.input_length_unknown && m.input_ms == 0)
    else {
        return c;
    };
    if !served(outcome)
        || outcome.response_cache == Some(crate::services::response_cache::Verdict::Hit)
    {
        return c;
    }
    let held = cost::MediaUnits {
        input_ms: longest,
        input_length_unknown: false,
        longest_input_ms: None,
        ..m.clone()
    };
    c.max(cost::cost_with_media(usage, prices, Some(&held)))
}

#[derive(Debug, Default)]
pub struct Accounting;

impl Sink for Accounting {
    fn finish<'a>(&'a self, state: &'a AppState, outcome: Outcome) -> BoxFuture<'a, ()> {
        Box::pin(async move { account(state, &outcome).await })
    }
}

// The end of a video job or an image generation adds its cost to the request that started it,
// not a request of its own.
fn completes_job(outcome: &Outcome) -> bool {
    use crate::model_api::hooks::{GenerationCall, VideoCall};
    matches!(
        outcome.video,
        Some(VideoCall::Completed | VideoCall::Expired(_))
    ) || matches!(
        outcome.generation,
        Some(GenerationCall::Completed | GenerationCall::Expired(_))
    )
}

/// Whether the outcome ends a job Kaeso stopped waiting for without being able to ask its
/// provider how it ended: what the provider billed for it is unknown.
pub fn ended_unasked(outcome: &Outcome) -> bool {
    use crate::model_api::hooks::{GaveUp, GenerationCall, VideoCall};
    outcome.video == Some(VideoCall::Expired(GaveUp::Unasked))
        || outcome.generation == Some(GenerationCall::Expired(GaveUp::Unasked))
}

pub fn billed_when_done(outcome: &Outcome) -> bool {
    matches!(
        outcome.video,
        Some(
            crate::model_api::hooks::VideoCall::Create | crate::model_api::hooks::VideoCall::Remix
        )
    ) || outcome.generation == Some(crate::model_api::hooks::GenerationCall::Create)
}

fn row(outcome: &Outcome, caller: &Caller, part: Settled, at: OffsetDateTime) -> UsageRow {
    UsageRow {
        day: at.to_offset(time::UtcOffset::UTC).date(),
        quarter: Some(whole(at, 900)),
        org_id: caller.org_id,
        project_id: caller.project_id,
        user_id: caller.user_id,
        service_account_id: caller.service_account_id,
        api_key_id: caller.key_id,
        catalogue_model_id: outcome.catalogue_model_id,
        model_id: outcome.model_id.clone().unwrap_or_default(),
        provider: outcome.provider_id().to_owned(),
        ingress_dialect: outcome.ingress.as_str().to_owned(),
        egress_dialect: outcome
            .egress
            .map(|d| d.as_str().to_owned())
            .unwrap_or_default(),
        credential_id: outcome.credential_id,
        source_id: outcome.source_id,
        requests: 0,
        errors: 0,
        input_tokens: i(part.input_tokens),
        output_tokens: i(part.output_tokens),
        cache_read_tokens: i(part.cache_read_tokens),
        cache_write_tokens: i(part.cache_write_tokens),
        reasoning_tokens: i(part.reasoning_tokens),
        cost: part.cost,
        media: MediaSums {
            characters: i(part.characters),
            audio_ms: i(part.audio_ms),
            ..MediaSums::default()
        },
    }
}

/// Adds part of a realtime session's usage while the session runs, in the budget periods of
/// `at`: to the day's usage and to the counters of its limits, so requests and other sessions
/// under the same budgets see it before the session ends. The session's own entry then adds only
/// the rest, and counts the request.
pub async fn settle(state: &AppState, session: &Outcome, part: Settled, at: OffsetDateTime) {
    let (Some(caller), Some(entry)) = (session.caller.clone(), session.catalogue_model_id) else {
        return;
    };
    let target = limits::Target::new(
        entry,
        session.model_id.as_deref().unwrap_or_default(),
        session.provider_id(),
    );
    engine::build_missing(state, &caller, target, at).await;
    let finishing = state.charging.finishing().await;
    state.usage.add(row(session, &caller, part, at));
    let charge = Charge {
        tokens: i(part.tokens()),
        input: i(part.input_tokens),
        output: i(part.output_tokens),
        cache_read: i(part.cache_read_tokens),
        cache_write: i(part.cache_write_tokens),
        nano_usd: cost::nano_usd(part.cost),
        succeeded: false,
        requests: 0,
    };
    let charged = engine::charge(
        state,
        &caller,
        target,
        &format!("{}:settled", session.request_id),
        at,
        charge,
    )
    .await;
    drop(finishing);
    if let Ok(moved) = &charged {
        engine::build_skipped(state, &caller, target, at, moved).await;
    }
    after_charge(state, caller, at, charged);
}

pub async fn account(state: &AppState, outcome: &Outcome) {
    let Some(caller) = outcome.caller.clone() else {
        return;
    };
    let (usage, c) = costed(outcome);
    let settled = outcome.settled.unwrap_or_default();
    let rest = Settled::of(&usage, c).less(settled);
    // What a realtime session settled while it ran is already in the usage of its days.
    let mut media = media_sums(outcome);
    media.characters = media.characters.saturating_sub(i(settled.characters));
    media.audio_ms = media.audio_ms.saturating_sub(i(settled.audio_ms));
    let finishing = state.charging.finishing().await;
    state.usage.add(UsageRow {
        requests: i64::from(!completes_job(outcome)),
        errors: i64::from(outcome.is_error() && !completes_job(outcome)),
        media,
        ..row(
            outcome,
            &caller,
            rest,
            outcome.budget_at.unwrap_or(outcome.started_at),
        )
    });
    // An observed request counts toward the limits whether or not the project lists its model;
    // the gateway's own metrics describe only what the gateway did.
    let observed = outcome.source == crate::model_api::hooks::Source::Observed;
    let entry = if observed {
        outcome.catalogue_model_id.unwrap_or_default()
    } else {
        let (Some(entry), Some(provider)) = (outcome.catalogue_model_id, outcome.provider) else {
            return;
        };
        provider_metrics(outcome, provider, &usage, c);
        entry
    };
    let request_id = outcome.request_id.to_string();
    let at = outcome.budget_at.unwrap_or(outcome.started_at);
    if served(outcome) && billed_when_done(outcome) && !outcome.job_billed {
        let target = limits::Target::new(
            entry,
            outcome.model_id.as_deref().unwrap_or_default(),
            outcome.provider_id(),
        );
        let counted = engine::charge_started_job(state, &caller, target, &request_id, at).await;
        let held = engine::hold_job(state, &caller, target, &request_id, at).await;
        drop(finishing);
        if let Err(e) = held {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "reservation")
                .increment(1);
            tracing::warn!(error = %e, "cannot keep a started job's reservation under its budgets; it expires with its request's timeout");
        }
        after_charge(state, caller, at, counted);
        return;
    }
    let charge = Charge {
        tokens: i(rest.tokens()),
        input: i(rest.input_tokens),
        output: i(rest.output_tokens),
        cache_read: i(rest.cache_read_tokens),
        cache_write: i(rest.cache_write_tokens),
        nano_usd: cost::nano_usd(
            (charged_cost(outcome, &usage, c) - settled.cost).max(Decimal::ZERO),
        ),
        succeeded: !outcome.is_error(),
        requests: i64::from(!outcome.is_error() && !completes_job(outcome)),
    };
    let target = limits::Target::new(
        entry,
        outcome.model_id.as_deref().unwrap_or_default(),
        outcome.provider_id(),
    );
    let charged = engine::charge(state, &caller, target, &request_id, at, charge).await;
    drop(finishing);
    after_charge(state, caller, at, charged);
}

// Notices of what a charge moved: limits it used up and alert thresholds it crossed.
fn after_charge(
    state: &AppState,
    caller: Caller,
    at: OffsetDateTime,
    charged: Result<Vec<(Limit, i64, i64)>, engine::LimitsError>,
) {
    match charged {
        Ok(moved) => {
            let book = crate::services::exchange_rates::book(state);
            let used_up: Vec<_> = moved
                .iter()
                .filter(|(limit, before, after)| {
                    limit.hard
                        && !limit.kind.is_rate()
                        && *before < limit.units(&book)
                        && *after >= limit.units(&book)
                })
                .map(|(limit, _, _)| limit.clone())
                .collect();
            if !used_up.is_empty() {
                let task = state.clone();
                state.in_flight.spawn(async move {
                    for limit in used_up {
                        let budget = budget_of(&limit);
                        crate::services::notifications::system::limit_reached(
                            &task,
                            caller.org_id,
                            caller.project_id,
                            &limit,
                            &budget,
                            at,
                        )
                        .await;
                    }
                });
            }
            let alerts: Vec<_> = moved
                .into_iter()
                .filter_map(|(limit, before, after)| {
                    let crossed =
                        limits::crossed(&limit.thresholds, before, after, limit.units(&book));
                    (!crossed.is_empty()).then_some((limit, crossed, after))
                })
                .collect();
            if !alerts.is_empty() {
                let task = state.clone();
                state.in_flight.spawn(async move {
                    for (limit, crossed, after) in alerts {
                        alert(
                            &task,
                            caller.org_id,
                            caller.project_id,
                            &limit,
                            &crossed,
                            at,
                            after,
                        )
                        .await;
                    }
                });
            }
        }
        Err(e) => {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "charge")
                .increment(1);
            tracing::warn!(error = %e, "cannot add usage to the limit counters; PostgreSQL still records it and the counters are rebuilt from it");
        }
    }
}

fn provider_metrics(outcome: &Outcome, provider: &'static str, usage: &Usage, c: Decimal) {
    for (kind, n) in [
        ("input", usage.input_tokens),
        ("output", usage.output_tokens),
        ("cache_read", usage.cache_read_tokens),
        ("cache_write", usage.cache_write_tokens),
        ("reasoning", usage.reasoning_tokens.unwrap_or(0)),
    ] {
        if n > 0 {
            metrics::counter!(crate::metrics::TOKENS, "provider" => provider, "kind" => kind)
                .increment(n);
        }
    }
    let micro = (c * Decimal::from(1_000_000)).round();
    metrics::counter!(crate::metrics::COST, "provider" => provider)
        .increment(rust_decimal::prelude::ToPrimitive::to_u64(&micro).unwrap_or(0));
    if let Some(t) = outcome.ttfb {
        metrics::histogram!(crate::metrics::TIME_TO_FIRST_BYTE, "provider" => provider)
            .record(t.as_secs_f64());
    }
    if let Some(t) = outcome.overhead {
        metrics::histogram!(crate::metrics::GATEWAY_OVERHEAD, "provider" => provider)
            .record(t.as_secs_f64());
    }
    if let Some(t) = outcome.upload {
        metrics::histogram!(crate::metrics::REQUEST_UPLOAD, "provider" => provider)
            .record(t.as_secs_f64());
    }
}

async fn alert(
    state: &AppState,
    org: Uuid,
    project: Uuid,
    limit: &Limit,
    thresholds: &[u8],
    at: OffsetDateTime,
    used: i64,
) {
    for t in thresholds {
        match mark_alert(state, limit, at, *t).await {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e) => {
                tracing::warn!(error = %e, "cannot record a budget alert");
                continue;
            }
        }
        // An organization's limit alerts its owners and admins, and reads as the organization's.
        let of_org = matches!(limit.subject, Subject::Org(_));
        let found = if of_org {
            store::org_alert_recipients(&state.pg, org).await
        } else {
            store::alert_recipients(&state.pg, project).await
        };
        let mut to = match found {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(error = %e, "cannot find budget alert recipients");
                Vec::new()
            }
        };
        if let Subject::Key(key) = limit.subject
            && let Ok(Some(owner)) = key_owner(state, project, key).await
            && !to.iter().any(|(id, _)| *id == owner.0)
        {
            to.push(owner);
        }
        let (organization, project_name, name) = match names(state, org, project, limit).await {
            Ok(n) => n,
            Err(e) => {
                tracing::warn!(error = %e, "cannot name the project of a budget alert");
                (
                    OrgId::from_uuid(org).to_string(),
                    kaeso_core::id::ProjectId::from_uuid(project).to_string(),
                    None,
                )
            }
        };
        let scope = system::scope(limit.subject, name.as_deref());
        let budget = budget_of(limit);
        let used_amount = match limit.kind {
            limits::Kind::SpendBudget => {
                let usd = Decimal::from(used) / Decimal::from(1_000_000_000_i64);
                crate::services::exchange_rates::book(state)
                    .from_usd(usd, limit.currency())
                    .unwrap_or(usd)
                    .round_dp(4)
                    .normalize()
                    .to_string()
            }
            _ => used.to_string(),
        };
        let alert = BudgetAlert {
            organization: &organization,
            project: &project_name,
            scope,
            budget: &budget,
            percent: u32::from(*t),
            used: &used_amount,
            resets: system::resets(limit, at),
        };
        let open = if of_org {
            format!("settings/orgs/{}/limits", OrgId::from_uuid(org))
        } else {
            format!(
                "orgs/{}/projects/{}/limits",
                OrgId::from_uuid(org),
                kaeso_core::id::ProjectId::from_uuid(project)
            )
        };
        let url = format!("{}{open}", state.config.public_url);
        let resets_at = alert.resets.map_or(serde_json::Value::Null, |r| {
            r.assume_utc()
                .format(&time::format_description::well_known::Rfc3339)
                .map_or(serde_json::Value::Null, serde_json::Value::from)
        });
        let data = crate::services::webhooks::with(
            crate::services::webhooks::budget_data(&budget),
            serde_json::json!({
                "limit_id": kaeso_core::id::LimitId::from_uuid(limit.id).to_string(),
                "used": used_amount.clone(),
                "percent": u32::from(*t),
                "applies_to": crate::services::webhooks::applies_to(alert.scope),
                "resets_at": resets_at,
            }),
        );
        let event = crate::services::webhooks::Event {
            kind: Kind::BudgetAlerts,
            org,
            project: (!of_org).then_some(project),
            event_type: "budget.alert",
            data,
            summary: crate::services::webhooks::without_place(
                &kaeso_mail::templates::budget_alert(kaeso_mail::Locale::En, "", &alert, &url)
                    .subject,
            ),
            open,
        };
        crate::services::webhooks::queue_or_warn(state, &event).await;
        for (user, email) in &to {
            let lang = crate::services::mail_lang::of_user(&state.pg, *user, None).await;
            state.mailer.send(kaeso_mail::templates::budget_alert(
                lang, email, &alert, &url,
            ));
        }
        let audited = match state.pg.acquire().await {
            Ok(mut conn) => {
                crate::platform::audit::system_event(
                    &mut conn,
                    Some(OrgId::from_uuid(org)),
                    Action::LimitThresholdReached,
                    Some(("limit", kaeso_core::id::LimitId::from_uuid(limit.id).to_string())),
                    None,
                    Some(serde_json::json!({ "threshold": t, "used": used, "amount": limit.units(&crate::services::exchange_rates::book(state)), "recipients": to.len() })),
                    at,
                )
                .await
            }
            Err(e) => Err(StoreError::Postgres(e)),
        };
        if let Err(e) = audited {
            tracing::warn!(error = %e, threshold = t, "cannot audit a budget alert");
        }
    }
}

async fn names(
    state: &AppState,
    org: Uuid,
    project: Uuid,
    limit: &Limit,
) -> crate::platform::error::ApiResult<(String, String, Option<String>)> {
    use crate::services::notifications::triggers::{org_name, project_name};
    let organization = org_name(state, org).await?;
    if matches!(limit.subject, Subject::Org(_)) {
        return Ok((organization.clone(), organization, None));
    }
    let (name, _) = system::scope_of(state, project, limit.subject).await?;
    Ok((organization, project_name(state, org, project).await?, name))
}

// Classic windows keep their date key so a rolling update never alerts twice (a total under 1970,
// as PostgreSQL can't hold `Date::MIN`); a rolling window alerts at most once a UTC day.
async fn mark_alert(
    state: &AppState,
    limit: &Limit,
    at: OffsetDateTime,
    threshold: u8,
) -> Result<bool, StoreError> {
    if limit.has_classic_window() {
        let date = match limit.since(at) {
            Since::Days(day) => day,
            _ => OffsetDateTime::UNIX_EPOCH.date(),
        };
        return store::mark_alert(&state.pg, limit.id, date, threshold).await;
    }
    let start = match limit.rolling {
        Some(_) => at
            .to_offset(time::UtcOffset::UTC)
            .date()
            .with_time(time::Time::MIDNIGHT)
            .assume_utc(),
        None => limit.start(at).unwrap_or(OffsetDateTime::UNIX_EPOCH),
    };
    store::mark_window_alert(&state.pg, limit.id, start, threshold).await
}

fn budget_of(limit: &Limit) -> Budget {
    Budget {
        kind: match limit.kind {
            limits::Kind::RequestRate => LimitKind::RequestRate,
            limits::Kind::TokenRate => LimitKind::TokenRate,
            limits::Kind::TokenBudget => LimitKind::TokenBudget,
            limits::Kind::SpendBudget => LimitKind::SpendBudget,
            limits::Kind::ToolCallRate => LimitKind::ToolCallRate,
            limits::Kind::RequestBudget => LimitKind::RequestBudget,
        },
        period: match limit.period {
            limits::Period::Minute => LimitPeriod::Minute,
            limits::Period::Hour => LimitPeriod::Hour,
            limits::Period::Day => LimitPeriod::Day,
            limits::Period::Week => LimitPeriod::Week,
            limits::Period::Month => LimitPeriod::Month,
            limits::Period::Total => LimitPeriod::Total,
        },
        amount: limit.amount.normalize().to_string(),
        currency: limit.currency().to_owned(),
        rolling: limit.rolling,
        measure: match limit.measure {
            limits::Measure::All => LimitMeasure::All,
            limits::Measure::Input => LimitMeasure::Input,
            limits::Measure::Output => LimitMeasure::Output,
            limits::Measure::Cached => LimitMeasure::Cached,
        },
    }
}

async fn key_owner(
    state: &AppState,
    project: Uuid,
    key: Uuid,
) -> Result<Option<(Uuid, String)>, StoreError> {
    let Some(k) = kaeso_store::pg::keys::get(&state.pg, project, key).await? else {
        return Ok(None);
    };
    let Some(user) = k.user_id else {
        return Ok(None);
    };
    let Some(u) = kaeso_store::pg::users::get(&state.pg, user).await? else {
        return Ok(None);
    };
    let off = !notifications::turned_off(&state.pg, &[u.id], Kind::BudgetAlerts.as_str())
        .await?
        .is_empty();
    let muted = notifications::mutes_of(&state.pg, &[u.id])
        .await?
        .contains(&(u.id, k.org_id));
    Ok((u.state == "active" && !off && !muted)
        .then_some(u.email.map(|e| (u.id, e)))
        .flatten())
}

#[cfg(test)]
mod tests {

    use super::*;

    fn row(project: u128, day: u8, model: &str) -> UsageRow {
        UsageRow {
            day: Date::from_calendar_date(2026, time::Month::October, day).unwrap(),
            quarter: None,
            org_id: Uuid::nil(),
            project_id: Uuid::from_u128(project),
            user_id: None,
            service_account_id: None,
            api_key_id: None,
            catalogue_model_id: None,
            model_id: model.into(),
            provider: "anthropic".into(),
            ingress_dialect: "anthropic_messages".into(),
            egress_dialect: "anthropic_messages".into(),
            credential_id: None,
            source_id: None,
            requests: 1,
            errors: 0,
            input_tokens: 1,
            output_tokens: 1,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost: Decimal::ZERO,
            media: Default::default(),
        }
    }

    fn speech(status: u16) -> Outcome {
        let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
        o.status = status;
        o.prices = Some(kaeso_core::catalogue::Fields {
            unit_prices: Some(vec![kaeso_core::catalogue::UnitPrice {
                per: "million_characters".into(),
                of: "input".into(),
                usd: rust_decimal::Decimal::from(40),
                ..Default::default()
            }]),
            ..Default::default()
        });
        o.media = Some(cost::MediaUnits {
            characters: 3,
            ..Default::default()
        });
        o
    }

    #[test]
    fn a_shown_cost_without_a_price_for_a_part_is_partial_and_without_any_is_absent() {
        let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
        o.status = 200;
        o.prices = Some(kaeso_core::catalogue::Fields {
            input_price: Some(Decimal::from(2)),
            output_price: Some(Decimal::from(4)),
            ..Default::default()
        });
        let mut usage = Usage::default();
        usage.input_tokens = 1_000;
        usage.output_tokens = 500;
        let shown =
            |o: &Outcome, usage: &Usage| ShownCost::of(o, false, None).and_then(|s| s.cost(usage));
        let whole = shown(&o, &usage).unwrap();
        assert_eq!((whole.usd.as_str(), whole.partial), ("0.004", false));
        assert!(whole.local.is_none());

        usage.web_searches = Some(2);
        let part = shown(&o, &usage).unwrap();
        assert_eq!((part.usd.as_str(), part.partial), ("0.004", true));

        o.prices = Some(Default::default());
        assert!(shown(&o, &usage).is_none());
        o.prices = None;
        assert!(shown(&o, &usage).is_none());
        let hit = ShownCost::of(&o, true, None)
            .and_then(|s| s.cost(&usage))
            .unwrap();
        assert_eq!((hit.usd.as_str(), hit.partial), ("0", false));
    }

    #[test]
    fn a_reply_without_the_providers_usage_is_charged_every_search_it_held() {
        let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
        o.status = 200;
        o.prices = Some(kaeso_core::catalogue::Fields {
            unit_prices: Some(vec![kaeso_core::catalogue::UnitPrice {
                per: "search".into(),
                of: "input".into(),
                usd: rust_decimal::Decimal::new(1, 2),
                ..Default::default()
            }]),
            ..Default::default()
        });
        o.searches_held = 5;
        let mut reported = Usage::new(0, 0);
        reported.web_searches = Some(1);
        o.usage = Some(reported);
        assert_eq!(costed(&o).1, rust_decimal::Decimal::new(1, 2));
        o.usage = Some(Usage::new(0, 0));
        assert_eq!(
            costed(&o).1,
            Decimal::ZERO,
            "the provider reported its usage and no search"
        );
        o.usage_estimated = true;
        let (usage, cost) = costed(&o);
        assert_eq!(usage.web_searches, Some(5));
        assert_eq!(cost, rust_decimal::Decimal::new(5, 2));
        o.response_cache = Some(crate::services::response_cache::Verdict::Hit);
        assert_eq!(
            costed(&o),
            (Usage::new(0, 0), Decimal::ZERO),
            "a reply from the response cache ran no search"
        );
        o.response_cache = None;
        o.status = 502;
        assert_eq!(
            costed(&o),
            (Usage::new(0, 0), Decimal::ZERO),
            "a failed request costs nothing"
        );
    }

    #[test]
    fn only_requests_the_provider_served_cost_anything() {
        let billed = rust_decimal::Decimal::new(12, 5);
        assert_eq!(costed(&speech(200)).1, billed);
        assert_eq!(media_sums(&speech(200)).characters, 3);
        for status in [400, 401, 404, 429, 500, 502, 503] {
            let o = speech(status);
            assert_eq!(costed(&o).1, Decimal::ZERO, "{status}");
            assert!(cost_known(&o), "{status}");
            assert_eq!(media_sums(&o).characters, 0, "{status}");
            assert_eq!(media_sums(&o).unpriced, 0, "{status}");
        }
        let mut gone = speech(499);
        assert_eq!(
            costed(&gone).1,
            Decimal::ZERO,
            "the app left before anything was sent"
        );
        gone.ttfb = Some(std::time::Duration::from_millis(5));
        assert_eq!(
            costed(&gone).1,
            billed,
            "the provider had started answering"
        );
        let mut session = speech(101);
        session.error_kind = Some("provider_error".into());
        assert_eq!(
            costed(&session).1,
            billed,
            "a realtime session pays for what it used"
        );
    }

    fn every_request(project: Uuid) -> Limit {
        Limit {
            id: Uuid::nil(),
            subject: Subject::Project(project),
            kind: limits::Kind::TokenBudget,
            scope: limits::Scope::default(),
            period: limits::Period::Total,
            rolling: None,
            resets: limits::Resets::default(),
            measure: limits::Measure::All,
            zone: None,
            zone_changed: None,
            amount: Decimal::ONE,
            currency: None,
            hard: true,
            thresholds: Vec::new(),
            projects: Vec::new(),
        }
    }

    #[test]
    fn rows_being_written_still_count_until_they_are_written() {
        let batch = Batch::default();
        let project = Uuid::from_u128(1);
        let pending = || {
            batch
                .pending(project, &every_request(project), Since::Ever)
                .tokens
        };
        batch.add(row(1, 1, "a"));
        let first = batch.take(Vec::new()).unwrap();
        assert_eq!(pending(), 2, "taken for a write that has not finished");
        batch.add(row(1, 1, "a"));
        assert_eq!(pending(), 4);
        assert_eq!(
            batch.oldest(),
            Some(first.clone()),
            "a failed write waits under its own id"
        );
        assert_eq!(pending(), 4, "a failed write is counted once");
        let second = batch.take(Vec::new()).unwrap();
        assert_ne!(second.id, first.id);
        assert_eq!(second.rows.len(), 1);
        assert_eq!(pending(), 4);
        assert!(batch.done(first.id).is_none());
        assert_eq!(pending(), 2);
        batch.done(second.id);
        assert_eq!(pending(), 0);
        assert!(batch.is_empty());
        assert!(batch.take(Vec::new()).is_none(), "nothing to write");
    }

    #[test]
    fn a_batch_split_row_by_row_gets_the_same_ids_on_every_gateway() {
        let batch = Batch::default();
        batch.add(row(1, 1, "a"));
        batch.add(row(1, 2, "a"));
        let tool = ToolUsageRow {
            day: Date::from_calendar_date(2026, time::Month::October, 1).unwrap(),
            org_id: Uuid::nil(),
            project_id: Uuid::from_u128(1),
            server_id: Uuid::from_u128(9),
            calls: 2,
            errors: 0,
        };
        let taken = batch.take(vec![tool]).unwrap();
        let later = {
            batch.add(row(2, 1, "a"));
            batch.take(Vec::new()).unwrap()
        };
        let pieces = batch.split(taken.id);
        assert_eq!(pieces, taken.pieces(), "derived from the batch's id alone");
        let ids: std::collections::HashSet<Uuid> = pieces.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 3);
        assert!(!ids.contains(&taken.id) && !ids.contains(&later.id));
        assert_eq!(pieces.iter().map(Taken::len).collect::<Vec<_>>(), [1, 1, 1]);
        assert_eq!(pieces[2].tools, [tool]);
        let waiting: Vec<Uuid> = batch.waiting().iter().map(|t| t.id).collect();
        let mut expected: Vec<Uuid> = pieces.iter().map(|p| p.id).collect();
        expected.push(later.id);
        assert_eq!(waiting, expected, "the pieces wait where their batch did");
    }

    #[test]
    fn a_spool_file_is_removed_only_once_every_write_from_it_is_done() {
        let batch = Batch::default();
        let file = Arc::new(PathBuf::from("/spool/usage-1.jsonl"));
        let spooled = |model: &str| Taken {
            id: Uuid::now_v7(),
            rows: vec![row(1, 1, model)],
            tools: Vec::new(),
            from: Some(file.clone()),
        };
        let (a, b) = (spooled("a"), spooled("b"));
        batch.add(row(1, 1, "c"));
        let counted = batch.take(Vec::new()).unwrap();
        batch.restore(vec![a.clone(), b.clone()]);
        batch.restore(vec![a.clone()]);
        assert_eq!(
            batch.waiting().iter().map(|t| t.id).collect::<Vec<_>>(),
            [a.id, b.id, counted.id],
            "read once, before what was counted since"
        );
        assert!(batch.done(a.id).is_none());
        assert_eq!(batch.done(b.id), Some(file));
        assert!(batch.done(counted.id).is_none());
    }

    #[test]
    fn batches_are_written_in_the_order_of_their_unique_key() {
        let batch = Batch::default();
        for (p, d, m) in [
            (2, 1, "b"),
            (1, 2, "a"),
            (2, 1, "a"),
            (1, 1, "z"),
            (1, 2, "a"),
        ] {
            batch.add(row(p, d, m));
        }
        let taken: Vec<(u128, u8, String, i64)> = batch
            .take(Vec::new())
            .unwrap()
            .rows
            .into_iter()
            .map(|r| (r.project_id.as_u128(), r.day.day(), r.model_id, r.requests))
            .collect();
        assert_eq!(
            taken,
            [
                (1, 1, "z".into(), 1),
                (1, 2, "a".into(), 2),
                (2, 1, "a".into(), 1),
                (2, 1, "b".into(), 1)
            ]
        );
    }

    #[test]
    fn rows_added_on_many_threads_merge_into_one_row_per_route() {
        let batch = std::sync::Arc::new(Batch::default());
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let batch = batch.clone();
                std::thread::spawn(move || {
                    for _ in 0..100 {
                        batch.add(row(1, 1, "a"));
                        batch.add(row(2, 1, if t % 2 == 0 { "b" } else { "c" }));
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let project = Uuid::from_u128(1);
        let pending = batch.pending(project, &every_request(project), Since::Ever);
        assert_eq!(
            (pending.tokens, pending.cost, pending.succeeded),
            (1600, Decimal::ZERO, 800)
        );
        let taken: Vec<(u128, String, i64)> = batch
            .take(Vec::new())
            .unwrap()
            .rows
            .into_iter()
            .map(|r| (r.project_id.as_u128(), r.model_id, r.requests))
            .collect();
        assert_eq!(
            taken,
            [
                (1, "a".into(), 800),
                (2, "b".into(), 400),
                (2, "c".into(), 400)
            ]
        );
    }

    #[test]
    fn tool_calls_on_many_threads_are_counted_once_each() {
        let batch = std::sync::Arc::new(ToolBatch::default());
        let at = time::macros::datetime!(2026-10-16 12:00 UTC);
        let (org, project, server) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let batch = batch.clone();
                std::thread::spawn(move || {
                    for i in 0..50 {
                        batch.add(at, org, project, server, (t + i) % 5 == 0);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let rows = batch.take();
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].calls, rows[0].errors), (400, 80));
        assert!(batch.is_empty());
        assert!(batch.take().is_empty());
    }

    #[test]
    fn requests_on_different_routes_stay_apart() {
        let batch = Batch::default();
        batch.add(row(1, 1, "a"));
        batch.add(row(1, 1, "a"));
        batch.add(UsageRow {
            ingress_dialect: "openai_chat".into(),
            ..row(1, 1, "a")
        });
        let taken: Vec<(String, i64)> = batch
            .take(Vec::new())
            .unwrap()
            .rows
            .into_iter()
            .map(|r| (r.ingress_dialect, r.requests))
            .collect();
        assert_eq!(
            taken,
            [("anthropic_messages".into(), 2), ("openai_chat".into(), 1)]
        );
    }

    #[test]
    fn budget_alerts_describe_limits_as_they_always_did() {
        for kind in [
            limits::Kind::RequestRate,
            limits::Kind::TokenRate,
            limits::Kind::TokenBudget,
            limits::Kind::SpendBudget,
            limits::Kind::RequestBudget,
        ] {
            for period in limits::Period::ALL {
                for (rolling, measure) in [
                    (None, limits::Measure::All),
                    (Some(7), limits::Measure::All),
                    (None, limits::Measure::Output),
                ] {
                    let measure = if kind.counts_tokens() {
                        measure
                    } else {
                        limits::Measure::All
                    };
                    for amount in ["50", "12.50", "1500000"] {
                        let limit = Limit {
                            id: Uuid::nil(),
                            subject: Subject::Project(Uuid::nil()),
                            kind,
                            scope: limits::Scope::default(),
                            period,
                            rolling,
                            resets: limits::Resets::default(),
                            measure,
                            zone: None,
                            zone_changed: None,
                            amount: amount.parse().unwrap(),
                            currency: (kind == limits::Kind::SpendBudget).then(|| "EUR".to_owned()),
                            hard: false,
                            thresholds: vec![80],
                            projects: Vec::new(),
                        };
                        assert_eq!(budget_of(&limit).english(), limit.describe());
                    }
                }
            }
        }
    }
}

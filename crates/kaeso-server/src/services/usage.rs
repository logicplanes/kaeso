use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::future::BoxFuture;

use kaeso_core::catalogue::prices::{PriceOrigin, PriceSource};
use kaeso_core::cost;
use kaeso_core::id::OrgId;
use kaeso_core::limits::{self, Limit, Past, Since, Subject};
use kaeso_core::notifications::Kind;
use kaeso_core::provider::ChargeMember;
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

const SHARDS: usize = 16;

// More writes than end between a counter's mark and the read it is built from.
const LATEST_WRITES: usize = 16;

type Open = HashMap<BatchKey, UsageRow>;

type ToolKey = (time::Date, Uuid, Uuid, Uuid);

type Calls = HashMap<ToolKey, (i64, i64)>;

// What a shard hands the journal, added up under the write it belongs to: the open one is last.
type Journaled<T> = Vec<(Uuid, T)>;

fn of_write<T: Default>(journal: &mut Journaled<T>, write: Uuid) -> Option<&mut T> {
    if journal.last().is_none_or(|(id, _)| *id != write) {
        journal.push((write, T::default()));
    }
    journal.last_mut().map(|(_, counted)| counted)
}

// Requests add to the shard of their thread, so finishing ones never wait on each other. A
// flush and `pending` hold `rows` across every shard: a limit never sees a flush half done.
//
// What is counted belongs to the open write, whose id is fixed when it opens. Each shard keeps
// that id beside what it counts and tags what it hands the journal with it, under one lock, so
// the journal's lines of a write are exactly what its write takes.
#[derive(Debug)]
pub struct Batch {
    open: [Mutex<Shard>; SHARDS],
    tools: [Mutex<ToolShard>; SHARDS],
    rows: Mutex<Rows>,
    // Held by a flush from the moment it takes usage until PostgreSQL has it or it waits again,
    // so the last flush at shutdown knows when no write is under way.
    writing: tokio::sync::Mutex<()>,
    journal: Option<Arc<spool::Journal>>,
}

#[derive(Debug)]
struct Shard {
    rows: Open,
    write: Uuid,
    journal: Journaled<Open>,
}

#[derive(Debug)]
struct ToolShard {
    calls: Calls,
    write: Uuid,
    journal: Journaled<Calls>,
}

#[derive(Debug)]
struct Rows {
    // Oldest first: a write under way, or one that failed and goes again under the same id.
    taken: Vec<Taken>,
    open: Uuid,
    // Writes that ended while a `Reading` was open, with the turn they ended at: the sums it read
    // may be from before them.
    ended: Vec<(u64, Taken)>,
    // The ids of the last writes that ended.
    latest: VecDeque<Uuid>,
    // The turns the open readings began at.
    readings: Vec<u64>,
    turn: u64,
}

impl Rows {
    fn next_turn(&mut self) -> u64 {
        self.turn += 1;
        self.turn
    }
}

/// Reads what a limit has used from PostgreSQL and from memory, each write once. A write may end
/// between the two, so while a reading is open what it held stays here, and PostgreSQL says with
/// the sums which writes they hold.
#[derive(Debug)]
pub struct Reading<'a> {
    batch: &'a Batch,
    began: u64,
}

impl Reading<'_> {
    /// The writes PostgreSQL may hold by now, to ask for in the statement that reads the sums.
    pub fn writes(&self) -> Vec<Uuid> {
        let state = lock(&self.batch.rows);
        std::iter::once(state.open)
            .chain(state.taken.iter().map(|t| t.id))
            .chain(state.ended.iter().map(|(_, t)| t.id))
            .chain(state.latest.iter().copied())
            .collect()
    }

    /// Hands `each` the rows `l` counts that the sums don't hold: `project`'s, or for an
    /// organization's or a group's limit those of the projects it counts. `false`, before any
    /// row, when a write began since `asked` was: whether the sums hold it is unknown, so they
    /// are to be read again.
    pub fn each_unwritten(
        &self,
        asked: &[Uuid],
        beside: &store::Beside,
        (project, l): (Uuid, &limits::Limit),
        each: impl FnMut(&UsageRow),
    ) -> bool {
        let state = lock(&self.batch.rows);
        let sent = || state.taken.iter().chain(state.ended.iter().map(|(_, t)| t));
        if sent().any(|t| !asked.contains(&t.id)) {
            return false;
        }
        let open: Vec<std::sync::MutexGuard<'_, Shard>> =
            self.batch.open.iter().map(lock).collect();
        open.iter()
            .flat_map(|o| o.rows.values())
            .chain(
                sent()
                    .filter(|t| !beside.written.contains(&t.id))
                    .flat_map(|t| &t.rows),
            )
            .filter(|r| counts(l, project, &beside.members, r))
            .for_each(each);
        true
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        let mut state = lock(&self.batch.rows);
        if let Some(at) = state.readings.iter().position(|t| *t == self.began) {
            state.readings.swap_remove(at);
        }
        let first = state.readings.iter().min().copied().unwrap_or(u64::MAX);
        state.ended.retain(|(turn, _)| *turn > first);
    }
}

/// Usage taken for one write to PostgreSQL, under the id the write records with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub id: Uuid,
    pub rows: Vec<UsageRow>,
    pub tools: Vec<ToolUsageRow>,
    // The spool file that holds it, removed once every write from it is done.
    from: Option<Arc<spool::Source>>,
    // Its rows can't change any more: a write under its id may have reached PostgreSQL, or it
    // was read from the spool or split from such a write.
    fixed: bool,
    // Writes it took in whose journal files may still be on disk.
    absorbed: Vec<Uuid>,
}

impl Taken {
    pub fn len(&self) -> usize {
        self.rows.len() + self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn read(
        id: Uuid,
        rows: Vec<UsageRow>,
        tools: Vec<ToolUsageRow>,
        from: Arc<spool::Source>,
    ) -> Taken {
        Taken {
            id,
            rows: merged(rows),
            tools: merged_tools(tools),
            from: Some(from),
            fixed: true,
            absorbed: Vec::new(),
        }
    }

    // One write per row, under ids every gateway derives alike from the batch's, so two that split
    // the same spooled batch never both add a row.
    fn pieces(&self) -> Vec<Taken> {
        let piece = |n: usize, rows: Vec<UsageRow>, tools: Vec<ToolUsageRow>| Taken {
            id: Uuid::from_u128(self.id.as_u128() ^ (n as u128 + 1)),
            rows,
            tools,
            from: self.from.clone(),
            fixed: true,
            absorbed: Vec::new(),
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

fn add_calls(calls: &mut Calls, key: ToolKey, (n, errors): (i64, i64)) {
    let counts = calls.entry(key).or_default();
    counts.0 = counts.0.saturating_add(n);
    counts.1 = counts.1.saturating_add(errors);
}

// Rows of one write merged and in the order a write sends them; a write read back from the
// journal comes out exactly as the gateway that counted it took it, so a split gives the same ids.
fn merged(rows: impl IntoIterator<Item = UsageRow>) -> Vec<UsageRow> {
    let mut open = Open::new();
    for row in rows {
        add_keyed(&mut open, key_of(&row), row);
    }
    let mut rows: Vec<UsageRow> = open.into_values().collect();
    rows.sort_by(|a, b| unique_key(a).cmp(&unique_key(b)));
    rows
}

fn merged_tools(tools: impl IntoIterator<Item = ToolUsageRow>) -> Vec<ToolUsageRow> {
    let mut calls = HashMap::new();
    for t in tools {
        add_calls(
            &mut calls,
            (t.day, t.org_id, t.project_id, t.server_id),
            (t.calls, t.errors),
        );
    }
    tool_rows(calls)
}

fn tool_rows(calls: Calls) -> Vec<ToolUsageRow> {
    let mut rows: Vec<ToolUsageRow> = calls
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

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn of_this_thread<T>(shards: &[T; SHARDS]) -> &T {
    let [first, ..] = shards;
    shards
        .get(crate::shard::of_this_thread(SHARDS))
        .unwrap_or(first)
}

impl Default for Batch {
    fn default() -> Batch {
        Batch::new(None)
    }
}

impl Batch {
    /// Counts usage in memory; with a `journal`, every row also goes to the spool within moments,
    /// for a gateway that starts after this one was killed.
    pub fn new(journal: Option<spool::Journal>) -> Batch {
        let open = Uuid::now_v7();
        Batch {
            open: std::array::from_fn(|_| {
                Mutex::new(Shard {
                    rows: Open::new(),
                    write: open,
                    journal: Vec::new(),
                })
            }),
            tools: std::array::from_fn(|_| {
                Mutex::new(ToolShard {
                    calls: HashMap::new(),
                    write: open,
                    journal: Vec::new(),
                })
            }),
            rows: Mutex::new(Rows {
                taken: Vec::new(),
                open,
                ended: Vec::new(),
                latest: VecDeque::new(),
                readings: Vec::new(),
                turn: 0,
            }),
            writing: tokio::sync::Mutex::new(()),
            journal: journal.map(Arc::new),
        }
    }

    pub fn journal(&self) -> Option<&Arc<spool::Journal>> {
        self.journal.as_ref()
    }

    /// Counts a row; the id of the write it goes out with.
    pub fn add(&self, row: UsageRow) -> Uuid {
        let key = key_of(&row);
        let mut shard = lock(of_this_thread(&self.open));
        let write = shard.write;
        if self.journal.is_some()
            && let Some(open) = of_write(&mut shard.journal, write)
        {
            match open.get_mut(&key) {
                Some(counted) => merge(counted, &row),
                None => {
                    open.insert(key.clone(), row.clone());
                }
            }
        }
        add_keyed(&mut shard.rows, key, row);
        drop(shard);
        if let Some(journal) = &self.journal {
            journal.wake();
        }
        write
    }

    /// The ids of the last writes PostgreSQL took, for a gateway that asks.
    pub fn latest_writes(&self) -> Vec<Uuid> {
        lock(&self.rows).latest.iter().copied().collect()
    }

    // Tool calls are counted in memory per day, project and server, so a warm call writes
    // nothing; the same flush as model usage writes them.
    pub fn add_tool_call(
        &self,
        at: OffsetDateTime,
        org: Uuid,
        project: Uuid,
        server: Uuid,
        failed: bool,
    ) {
        let day = at.to_offset(time::UtcOffset::UTC).date();
        let errors = i64::from(failed);
        let mut shard = lock(of_this_thread(&self.tools));
        let key = (day, org, project, server);
        add_calls(&mut shard.calls, key, (1, errors));
        let write = shard.write;
        if self.journal.is_some()
            && let Some(calls) = of_write(&mut shard.journal, write)
        {
            add_calls(calls, key, (1, errors));
        }
        drop(shard);
        if let Some(journal) = &self.journal {
            journal.wake();
        }
    }

    /// Takes the usage counted so far for a write under the open write's id, and opens the next;
    /// `None` when there is none.
    pub fn take(&self) -> Option<Taken> {
        let mut state = lock(&self.rows);
        let next = Uuid::now_v7();
        let id = std::mem::replace(&mut state.open, next);
        let mut rows = Vec::new();
        for shard in &self.open {
            let mut shard = lock(shard);
            shard.write = next;
            rows.extend(shard.rows.drain().map(|(_, row)| row));
        }
        let mut calls = HashMap::new();
        for shard in &self.tools {
            let mut shard = lock(shard);
            shard.write = next;
            for (key, counts) in shard.calls.drain() {
                add_calls(&mut calls, key, counts);
            }
        }
        if rows.is_empty() && calls.is_empty() {
            return None;
        }
        let taken = Taken {
            id,
            rows: merged(rows),
            tools: tool_rows(calls),
            from: self.journal.as_ref().map(|j| j.file_of(id)),
            fixed: false,
            absorbed: Vec::new(),
        };
        state.taken.push(taken.clone());
        Some(taken)
    }

    // What the journal hasn't written yet, added up under the writes it belongs to.
    fn unjournaled(&self) -> BTreeMap<Uuid, (Vec<UsageRow>, Vec<ToolUsageRow>)> {
        let mut writes: BTreeMap<Uuid, (Vec<UsageRow>, Calls)> = BTreeMap::new();
        for shard in &self.open {
            for (id, rows) in std::mem::take(&mut lock(shard).journal) {
                writes.entry(id).or_default().0.extend(rows.into_values());
            }
        }
        for shard in &self.tools {
            for (id, calls) in std::mem::take(&mut lock(shard).journal) {
                let counted = &mut writes.entry(id).or_default().1;
                for (key, counts) in calls {
                    add_calls(counted, key, counts);
                }
            }
        }
        writes
            .into_iter()
            .map(|(id, (rows, calls))| (id, (merged(rows), tool_rows(calls))))
            .collect()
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
        lock(&self.rows).taken.is_empty()
            && self.open.iter().all(|s| lock(s).rows.is_empty())
            && self.tools.iter().all(|s| lock(s).calls.is_empty())
    }

    fn fix(&self, id: Uuid) {
        if let Some(t) = lock(&self.rows).taken.iter_mut().find(|t| t.id == id) {
            t.fixed = true;
        }
    }

    fn unjournal(&self, id: Uuid) -> Option<Arc<spool::Source>> {
        lock(&self.rows)
            .taken
            .iter_mut()
            .find(|t| t.id == id)
            .and_then(|t| t.from.take())
    }

    // The newest write joins the one before it while no write under that one's id has been sent,
    // so while PostgreSQL is away two writes wait, not one more per flush: what it would hold
    // with the newest taken in, or `None` when it can't take it.
    fn joined(&self) -> Option<(Taken, Taken)> {
        let state = lock(&self.rows);
        let [.., into, newest] = state.taken.as_slice() else {
            return None;
        };
        if into.fixed || newest.fixed || into.from.is_some() != newest.from.is_some() {
            return None;
        }
        let mut joined = into.clone();
        joined.rows = merged(joined.rows.drain(..).chain(newest.rows.iter().cloned()));
        joined.tools = merged_tools(joined.tools.drain(..).chain(newest.tools.iter().copied()));
        joined.absorbed.push(newest.id);
        joined.absorbed.extend(&newest.absorbed);
        Some((joined, newest.clone()))
    }

    // Puts what `joined` worked out in place of the two writes, unless either changed meanwhile.
    fn join(&self, joined: Taken, newest: Uuid) -> bool {
        let mut state = lock(&self.rows);
        let [.., into, last] = state.taken.as_mut_slice() else {
            return false;
        };
        if into.id != joined.id || into.fixed || last.id != newest || last.fixed {
            return false;
        }
        *into = joined;
        state.taken.pop();
        true
    }

    fn forget_absorbed(&self, into: Uuid, absorbed: &[Uuid]) {
        if let Some(t) = lock(&self.rows).taken.iter_mut().find(|t| t.id == into) {
            t.absorbed.retain(|id| !absorbed.contains(id));
        }
    }

    /// Opens a [`Reading`].
    pub fn reading(&self) -> Reading<'_> {
        let mut state = lock(&self.rows);
        let began = state.next_turn();
        state.readings.push(began);
        Reading { batch: self, began }
    }

    // Done: PostgreSQL has it, or it can never be written. Gives the spool file to remove once
    // nothing from it waits any longer, and the folder of a gateway it was read from once nothing
    // from that waits either.
    fn done(&self, id: Uuid) -> Option<(Arc<spool::Source>, Option<Arc<spool::Adopted>>)> {
        let mut state = lock(&self.rows);
        let at = state.taken.iter().position(|t| t.id == id)?;
        let mut taken = state.taken.remove(at);
        state.latest.push_back(id);
        if state.latest.len() > LATEST_WRITES {
            state.latest.pop_front();
        }
        let from = taken.from.take();
        if !state.readings.is_empty() {
            let turn = state.next_turn();
            state.ended.push((turn, taken));
        }
        let from = from?;
        let uses_file = state
            .taken
            .iter()
            .any(|t| t.from.as_ref().is_some_and(|f| Arc::ptr_eq(f, &from)));
        if uses_file {
            return None;
        }
        let folder = from
            .folder()
            .filter(|folder| {
                !state.taken.iter().any(|t| {
                    t.from
                        .as_ref()
                        .and_then(|f| f.folder())
                        .is_some_and(|other| Arc::ptr_eq(other, folder))
                })
            })
            .cloned();
        Some((from, folder))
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
}

// Whether `l` counts a row: one of `project`, or for an organization's or a group's limit one of
// the projects it counts. `members` are those of the group whose limit it is.
fn counts(l: &Limit, project: Uuid, members: &[Uuid], r: &UsageRow) -> bool {
    let of_projects = || l.projects.is_empty() || l.projects.contains(&r.project_id);
    let subject = match l.subject {
        Subject::Org(org) => r.org_id == org && of_projects(),
        Subject::Project(_) => r.project_id == project,
        Subject::User(u) => r.project_id == project && r.user_id == Some(u),
        Subject::ServiceAccount(s) => r.project_id == project && r.service_account_id == Some(s),
        Subject::Key(k) => r.project_id == project && r.api_key_id == Some(k),
        // With `each`, the limit counts the one member it is bound to.
        Subject::Group(_) => {
            r.user_id.is_some_and(|u| match l.bound {
                Some(bound) if l.each => u == bound,
                _ => members.contains(&u),
            }) && l.bound_org.is_none_or(|org| r.org_id == org)
                && of_projects()
        }
    };
    subject
        && l.scope.matches(limits::Target {
            model: r.catalogue_model_id,
            model_id: &r.model_id,
            provider: &r.provider,
        })
}

/// The start of the `secs` long part of a UTC day `at` falls in.
pub fn whole(at: OffsetDateTime, secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(at.unix_timestamp().div_euclid(secs) * secs).unwrap_or(at)
}

fn quarter_of(r: &UsageRow) -> OffsetDateTime {
    r.quarter
        .unwrap_or_else(|| r.day.with_time(time::Time::MIDNIGHT).assume_utc())
}

/// Whether a row falls in the usage a counter is built from.
pub fn is_in(r: &UsageRow, past: Past) -> bool {
    past.until.is_none_or(|until| quarter_of(r) < until)
        && match past.since {
            Since::Ever => true,
            Since::Days(day) => r.day >= day,
            Since::At(at) => quarter_of(r) >= whole(at, 900),
        }
}

/// The UTC hour a row fell in, in a rolling window from its first hour on.
pub fn hour_in(
    r: &UsageRow,
    (from, until): (OffsetDateTime, Option<OffsetDateTime>),
) -> Option<OffsetDateTime> {
    let hour = whole(quarter_of(r), 3600);
    (hour >= whole(from, 3600) && until.is_none_or(|until| hour < until)).then_some(hour)
}

pub fn used_of(r: &UsageRow) -> store::Used {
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

/// Writes the usage counted so far, after what waits from earlier writes that failed or from the
/// spool; the number of rows PostgreSQL took.
pub async fn flush(state: &AppState) -> Result<usize, StoreError> {
    let _writing = state.usage.writing.lock().await;
    flush_locked(state).await
}

/// As [`flush`], but asks once its turn has come whether to write at all: `None` when not.
pub async fn flush_if(
    state: &AppState,
    wanted: impl FnOnce() -> bool,
) -> Result<Option<usize>, StoreError> {
    let _writing = state.usage.writing.lock().await;
    if !wanted() {
        return Ok(None);
    }
    flush_locked(state).await.map(Some)
}

// The open write closes at every flush, so its journal file stops growing; then what waits goes
// out oldest first, each under its own id.
async fn flush_locked(state: &AppState) -> Result<usize, StoreError> {
    close_open_write(state).await;
    let mut written = 0;
    while let Some(next) = state.usage.oldest() {
        written += write(state, next).await?;
    }
    Ok(written)
}

async fn close_open_write(state: &AppState) {
    let usage = &state.usage;
    if close(state).await.is_none() {
        return;
    }
    let Some((joined, newest)) = usage.joined() else {
        return;
    };
    // The journal must hold the joined write before memory does; a gateway that read the two
    // files apart would count the newest twice once the joined write is in PostgreSQL.
    if let Some(journal) = usage.journal()
        && joined.from.is_some()
        && journal.replace(&joined).await.is_err()
    {
        return;
    }
    if usage.join(joined.clone(), newest.id)
        && let Some(file) = &newest.from
        && spool::removed(file.path()).await
    {
        usage.forget_absorbed(joined.id, &[newest.id]);
    }
}

// Closes the open write: takes what it counted, with its journal lines on disk. No write may
// reach PostgreSQL before them: a gateway that reads them back after a crash must find the whole
// write, or a split of it would get other ids. A write the journal couldn't hold whole keeps no
// file, so no gateway reads a part of it.
async fn close(state: &AppState) -> Option<Taken> {
    let usage = &state.usage;
    let taken = usage.take()?;
    if let Some(journal) = usage.journal()
        && !journal.holds(usage, taken.id).await
        && let Some(file) = usage.unjournal(taken.id)
    {
        spool::remove(file.path()).await;
    }
    Some(taken)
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
    state.usage.fix(taken.id);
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
    if taken.from.as_ref().is_some_and(|f| f.read_back()) {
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
    if let Some((file, folder)) = state.usage.done(id) {
        spool::remove(file.path()).await;
        if let Some(folder) = folder {
            folder.remove().await;
        }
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
/// then stays in the spool, for the next gateway that starts.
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
                if state.usage.is_empty() {
                    if let Some(journal) = state.usage.journal() {
                        journal.close(true).await;
                    }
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
    // A write may still be under way; what it holds is in the journal under its id already.
    close(state).await;
    let (spooled, lost) = state
        .usage
        .waiting()
        .iter()
        .fold((0, 0), |(spooled, lost), t| match t.from {
            Some(_) => (spooled + t.len(), lost),
            None => (spooled, lost + t.len()),
        });
    let journal = state.usage.journal();
    if let Some(journal) = journal {
        journal.close(false).await;
    }
    if spooled > 0 {
        metrics::counter!(crate::metrics::USAGE_ROWS_SPOOLED).increment(spooled as u64);
        tracing::warn!(
            rows = spooled,
            "usage PostgreSQL did not take at shutdown waits in the spool for the next start"
        );
    }
    if lost > 0 {
        metrics::counter!(crate::metrics::USAGE_ROWS_DROPPED).increment(lost as u64);
        tracing::error!(
            rows = lost,
            "usage PostgreSQL did not take at shutdown is lost: the spool is off or can't be written"
        );
    }
    out.spooled = spooled;
    out.lost = lost;
    out
}

/// Whether the provider served the request, so it may cost something. A request Kaeso refused
/// before sending it, or one the provider refused, costs nothing: none of the providers bills a
/// request it answers with an error. One that ended early costs what the provider had done by
/// then, whoever ended it: the app, the provider, a timeout, a stopped session, a guardrail that
/// blocked the reply or a restart. A realtime session (status 101) costs what it spoke or heard.
pub fn served(outcome: &Outcome) -> bool {
    !outcome.is_error()
        || outcome.answered
        || outcome.usage_estimated
        || (outcome.status == 499 && outcome.ttfb.is_some())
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
    let usage = usage_of(outcome);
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
    if charged_by_provider(outcome, &usage).is_some() {
        return true;
    }
    if cost::served_unpriced(outcome.provider, &usage) {
        return false;
    }
    cost::is_priced(&usage, outcome.prices.as_ref(), outcome.media.as_ref())
}

// What the provider said it charged, for a provider that documents its reply's cost as the
// charge, such as OpenRouter, whose routing can serve a model on an endpoint dearer than the
// price it lists. Counts Kaeso estimated come with no charge.
fn charged_by_provider(outcome: &Outcome, usage: &Usage) -> Option<Decimal> {
    if outcome.usage_estimated || outcome.on_own_key {
        return None;
    }
    charged(outcome.provider, outcome.price_origin.as_ref(), usage)
}

// What a provider that reports its charge, such as OpenRouter, says a request cost, as the
// project pays it: the reported charge is the catalogue's price for the request, so the project's
// percentage applies to it and its own token prices don't replace it, as overrides never did.
fn charged(provider: Option<&str>, origin: Option<&PriceOrigin>, usage: &Usage) -> Option<Decimal> {
    let reported = match kaeso_core::provider::reports_charge(provider?)? {
        ChargeMember::Cost => kaeso_codecs::charged(usage),
        ChargeMember::CostUsd => kaeso_codecs::orcarouter::charged(usage),
    };
    let reported: Decimal = reported?.as_str().parse().ok()?;
    Some(at_share(reported, origin))
}

pub fn at_share(cost: Decimal, origin: Option<&PriceOrigin>) -> Decimal {
    match origin.and_then(|o| o.share) {
        Some(share) => cost * share,
        None => cost,
    }
}

/// The token prices a request was costed at, for its long prompt where that changes them, as
/// the request log keeps them: JSON in USD per million tokens; empty when no prices costed it.
pub fn logged_prices(outcome: &Outcome) -> String {
    let Some(prices) = &outcome.prices else {
        return String::new();
    };
    if !matches!(price_source(outcome), "kpmr" | "project")
        || charged_by_provider(outcome, &usage_of(outcome)).is_some()
    {
        return String::new();
    }
    let usage = usage_of(outcome);
    let prices = cost::as_served(Cow::Borrowed(prices), outcome.provider, &usage);
    let prompt = if usage.passes.is_empty() {
        usage.total_input_tokens()
    } else {
        usage.without_passes().total_input_tokens()
    };
    let chosen = cost::prices_for_prompt(&prices, prompt);
    let token = cost::token_prices(&chosen);
    if token.is_empty() {
        return String::new();
    }
    serde_json::to_string(&token).unwrap_or_default()
}

/// Where the cost of a request comes from, for the request log: `kpmr` or `project` for the
/// prices it was costed at, `provider` for a charge the provider reported, `source` for a cost
/// an observed request's source reported, and empty when nothing was charged.
pub fn price_source(outcome: &Outcome) -> &'static str {
    if !served(outcome)
        || outcome.response_cache == Some(crate::services::response_cache::Verdict::Hit)
        || billed_when_done(outcome)
    {
        return "";
    }
    let project = outcome
        .price_origin
        .as_ref()
        .is_some_and(|o| o.source == PriceSource::Project);
    if charged_by_provider(outcome, &usage_of(outcome)).is_some() {
        return if project { "project" } else { "provider" };
    }
    match (&outcome.prices, outcome.observed_cost) {
        (Some(_), _) if project => "project",
        (Some(_), _) => "kpmr",
        (None, Some(_)) if project => "project",
        (None, Some(_)) if outcome.source == crate::model_api::hooks::Source::Observed => "source",
        (None, Some(_)) => "provider",
        (None, None) => "",
    }
}

/// What a request made or heard, for the usage totals: a video job's or an image generation's
/// units count when it ends.
pub fn media_sums(outcome: &Outcome, price: Price) -> MediaSums {
    let mut sums = MediaSums {
        unpriced: i64::from(!price.known),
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

// Borrowed unless the price needs a changed copy.
fn usage_of(outcome: &Outcome) -> Cow<'_, Usage> {
    outcome
        .usage
        .as_ref()
        .map_or_else(|| Cow::Owned(Usage::default()), Cow::Borrowed)
}

// A video job or an image generation is billed once, when it ends; the request that started it
// costs nothing.
fn costs_nothing(outcome: &Outcome) -> bool {
    !served(outcome)
        || outcome.response_cache == Some(crate::services::response_cache::Verdict::Hit)
        || billed_when_done(outcome)
}

/// The usage a request is billed for.
pub fn billed_usage(outcome: &Outcome) -> Cow<'_, Usage> {
    let mut usage = usage_of(outcome);
    // A reply that ended before the provider's usage came may have run every search it was
    // allowed, and the provider bills those it ran.
    if outcome.usage_estimated
        && usage.web_searches.is_none()
        && outcome.searches_held > 0
        && !costs_nothing(outcome)
    {
        usage.to_mut().web_searches = Some(outcome.searches_held);
    }
    usage
}

pub fn costed(outcome: &Outcome) -> (Cow<'_, Usage>, Decimal) {
    let usage = billed_usage(outcome);
    if costs_nothing(outcome) {
        return (usage, Decimal::ZERO);
    }
    if let Some(c) = charged_by_provider(outcome, &usage) {
        return (usage, c);
    }
    let c = outcome.prices.as_ref().map_or_else(
        || {
            at_share(
                outcome.observed_cost.unwrap_or(Decimal::ZERO),
                outcome.price_origin.as_ref(),
            )
        },
        |p| {
            let p = cost::as_served(Cow::Borrowed(p), outcome.provider, &usage);
            cost::cost_with_media(&usage, &p, outcome.media.as_ref())
        },
    );
    (usage, c)
}

/// What a request cost, and whether everything it used had a price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    pub cost: Decimal,
    pub known: bool,
}

impl Price {
    pub fn of(outcome: &Outcome) -> Price {
        Price {
            cost: costed(outcome).1,
            known: cost_known(outcome),
        }
    }
}

/// A request that has ended, with its price worked out once for its charge, its trace and its
/// log. It holds the outcome, and lets only what no price depends on change.
#[derive(Debug)]
pub struct Priced<'a> {
    outcome: &'a mut Outcome,
    price: Price,
}

impl<'a> Priced<'a> {
    pub fn of(outcome: &'a mut Outcome) -> Priced<'a> {
        let price = Price::of(outcome);
        Priced { outcome, price }
    }

    pub fn price(&self) -> Price {
        self.price
    }

    pub fn set_tripped(&mut self, tripped: Vec<crate::services::agent_protection::Tripped>) {
        self.outcome.agent_tripped = tripped;
    }

    pub fn take_body(&mut self) -> (Option<bytes::Bytes>, crate::services::log_parts::Cuts) {
        (
            self.outcome.request_body.take(),
            std::mem::take(&mut self.outcome.request_cuts),
        )
    }
}

impl std::ops::Deref for Priced<'_> {
    type Target = Outcome;

    fn deref(&self) -> &Outcome {
        self.outcome
    }
}

/// What a reply's usage object says its request cost, from the prices and units the request log
/// counts with, for a usage the reply's encoder hands in.
#[derive(Clone, Debug)]
pub struct ShownCost<'a> {
    cached: bool,
    provider: Option<&'static str>,
    on_own_key: bool,
    prices: Option<Cow<'a, kaeso_core::catalogue::Fields>>,
    origin: Option<Cow<'a, PriceOrigin>>,
    observed: Option<Decimal>,
    media: Option<Cow<'a, cost::MediaUnits>>,
    local: Option<crate::services::exchange_rates::Money>,
}

// A JSON number holds 15 significant digits for every reader; no price is finer than this.
const SHOWN_DECIMALS: u32 = 12;
// What a JSON number keeps exactly, the codecs' limit for `cost`.
const SHOWN_DIGITS: u32 = 15;

impl<'a> ShownCost<'a> {
    /// `local` is the organization's currency when it is not the dollar.
    pub fn of(
        outcome: &'a Outcome,
        cached: bool,
        local: Option<crate::services::exchange_rates::Money>,
    ) -> Option<ShownCost<'a>> {
        (!billed_when_done(outcome)).then(|| ShownCost {
            cached,
            provider: outcome.provider,
            on_own_key: outcome.on_own_key,
            prices: outcome.prices.as_ref().map(Cow::Borrowed),
            origin: outcome.price_origin.as_ref().map(Cow::Borrowed),
            observed: outcome.observed_cost,
            media: outcome.media.as_ref().map(Cow::Borrowed),
            local,
        })
    }

    // A stream prices each usage it sees after the request's outcome is gone.
    pub fn into_owned(self) -> ShownCost<'static> {
        ShownCost {
            cached: self.cached,
            provider: self.provider,
            on_own_key: self.on_own_key,
            prices: self.prices.map(|p| Cow::Owned(p.into_owned())),
            origin: self.origin.map(|o| Cow::Owned(o.into_owned())),
            observed: self.observed,
            media: self.media.map(|m| Cow::Owned(m.into_owned())),
            local: self.local,
        }
    }

    // The amount, and whether a part of the request had no price. `at_prices` is what the usage
    // costs at the request's prices, where that is known already.
    fn usd(&self, usage: &Usage, at_prices: Option<Decimal>) -> Option<(Decimal, bool)> {
        if self.cached {
            return Some((Decimal::ZERO, false));
        }
        if !self.on_own_key
            && let Some(c) = charged(self.provider, self.origin.as_deref(), usage)
        {
            return Some((c, false));
        }
        let media = self.media.as_deref();
        let unmeasured = media.is_some_and(|m| m.input_length_unknown && m.input_ms == 0)
            && usage.input_tokens == 0
            && usage.output_tokens == 0;
        match (self.prices.as_deref(), self.observed) {
            (Some(prices), _) => {
                let prices = cost::as_served(Cow::Borrowed(prices), self.provider, usage);
                Some((
                    at_prices.unwrap_or_else(|| cost::cost_with_media(usage, &prices, media)),
                    unmeasured
                        || cost::served_unpriced(self.provider, usage)
                        || !cost::is_priced(usage, Some(&prices), media),
                ))
            }
            (None, Some(observed)) => {
                Some((at_share(observed, self.origin.as_deref()), unmeasured))
            }
            (None, None) => (!unmeasured && cost::is_priced(usage, None, media))
                .then_some((Decimal::ZERO, false)),
        }
    }

    pub fn cost(&self, usage: &Usage) -> Option<kaeso_codecs::Cost> {
        self.shown(self.usd(usage, None)?)
    }

    /// [`ShownCost::cost`] for the usage `price` was worked out from.
    pub fn cost_at(&self, usage: &Usage, price: Price) -> Option<kaeso_codecs::Cost> {
        self.shown(self.usd(usage, Some(price.cost))?)
    }

    fn shown(&self, (usd, partial): (Decimal, bool)) -> Option<kaeso_codecs::Cost> {
        let amount = |d: Decimal| {
            let shown = d.round_dp(SHOWN_DECIMALS);
            let shown = shown.round_sf(SHOWN_DIGITS).unwrap_or(shown);
            kaeso_codecs::Amount::parse(&shown.normalize().to_string())
        };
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
    let finishing = state.counters.finishing().await;
    let write = state.usage.add(row(session, &caller, part, at));
    let charge = Charge {
        tokens: i(part.tokens()),
        input: i(part.input_tokens),
        output: i(part.output_tokens),
        cache_read: i(part.cache_read_tokens),
        cache_write: i(part.cache_write_tokens),
        nano_usd: cost::nano_usd(part.cost),
        succeeded: false,
        requests: 0,
        tool_calls: 0,
        write,
    };
    let charged = engine::charge(
        state,
        &caller,
        target,
        session.limits.as_deref(),
        (&format!("{}:settled", session.request_id), at),
        charge,
    )
    .await;
    drop(finishing);
    if let Ok(moved) = &charged {
        engine::build_skipped(state, &caller, target, at, moved).await;
    }
    after_charge(state, caller, at, charged, None);
}

pub async fn account(state: &AppState, outcome: &Outcome) {
    account_at(state, outcome, Price::of(outcome)).await;
}

/// [`account`] at the price the request's trace and log say, too.
pub async fn account_priced(state: &AppState, request: &Priced<'_>) {
    account_at(state, request, request.price()).await;
}

async fn account_at(state: &AppState, outcome: &Outcome, price: Price) {
    let Some(caller) = outcome.caller.clone() else {
        return;
    };
    let (usage, c) = (billed_usage(outcome), price.cost);
    let settled = outcome.settled.unwrap_or_default();
    let rest = Settled::of(&usage, c).less(settled);
    // What a realtime session settled while it ran is already in the usage of its days.
    let mut media = media_sums(outcome, price);
    media.characters = media.characters.saturating_sub(i(settled.characters));
    media.audio_ms = media.audio_ms.saturating_sub(i(settled.audio_ms));
    let finishing = state.counters.finishing().await;
    let write = state.usage.add(UsageRow {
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
        provider_metrics(state, outcome, provider, &usage, c);
        entry
    };
    let request_id = outcome.request_id.to_string();
    let at = outcome.budget_at.unwrap_or(outcome.started_at);
    let known = outcome.limits.as_deref();
    if served(outcome) && billed_when_done(outcome) && !outcome.job_billed {
        let target = limits::Target::new(
            entry,
            outcome.model_id.as_deref().unwrap_or_default(),
            outcome.provider_id(),
        );
        let request = (request_id.as_str(), at);
        let counted =
            engine::charge_started_job(state, &caller, target, known, request, write).await;
        let held = engine::hold_job(state, &caller, target, known, request).await;
        drop(finishing);
        if let Err(e) = held {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "reservation")
                .increment(1);
            tracing::warn!(error = %e, "cannot keep a started job's reservation under its budgets; it expires with its request's timeout");
        }
        after_charge(state, caller, at, counted, None);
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
        tool_calls: i64::from(outcome.tool_calls),
        write,
    };
    let target = limits::Target::new(
        entry,
        outcome.model_id.as_deref().unwrap_or_default(),
        outcome.provider_id(),
    );
    let session = outcome.limit_session.as_ref();
    let charged = engine::charge_session(
        state,
        &caller,
        (target, session),
        known,
        (&request_id, at),
        charge,
    )
    .await;
    drop(finishing);
    let session_id = session
        .and(outcome.client_session.as_deref())
        .map(|c| c.session.clone());
    after_charge(state, caller, at, charged, session_id);
}

// Notices of what a charge moved: limits it used up and alert thresholds it crossed.
fn after_charge(
    state: &AppState,
    caller: Caller,
    at: OffsetDateTime,
    charged: Result<Vec<(Limit, i64, i64)>, engine::LimitsError>,
    session_id: Option<String>,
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
                let session_id = session_id.clone();
                state.in_flight.spawn(async move {
                    for limit in used_up {
                        let budget = budget_of(&limit);
                        let session = limit.session.as_ref().and(session_id.as_deref());
                        crate::services::notifications::system::limit_reached(
                            &task,
                            (caller.org_id, caller.project_id),
                            &limit,
                            &budget,
                            at,
                            session,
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
                        let session = limit.session.as_ref().and(session_id.as_deref());
                        alert(
                            &task,
                            (caller.org_id, caller.project_id),
                            &limit,
                            &crossed,
                            (at, after),
                            session,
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

fn provider_metrics(
    state: &AppState,
    outcome: &Outcome,
    provider: &'static str,
    usage: &Usage,
    c: Decimal,
) {
    let series = state.provider_series.of(provider);
    let counts = [
        usage.input_tokens,
        usage.output_tokens,
        usage.cache_read_tokens,
        usage.cache_write_tokens,
        usage.reasoning_tokens.unwrap_or(0),
    ];
    for (kind, n) in counts.into_iter().enumerate() {
        if n > 0 {
            series.tokens(kind, n);
        }
    }
    let micro = (c * Decimal::from(1_000_000)).round();
    series.cost(rust_decimal::prelude::ToPrimitive::to_u64(&micro).unwrap_or(0));
    if let Some(t) = outcome.ttfb {
        series.first_byte(t.as_secs_f64());
    }
    if let Some(t) = outcome.overhead {
        series.overhead(t.as_secs_f64());
    }
    if let Some(t) = outcome.upload {
        series.upload(t.as_secs_f64());
    }
}

async fn alert(
    state: &AppState,
    (org, project): (Uuid, Uuid),
    limit: &Limit,
    thresholds: &[u8],
    (at, used): (OffsetDateTime, i64),
    session: Option<&str>,
) {
    // A limit each member of a group has for themselves alerts nobody; see `limit_reached`.
    if limit.each {
        return;
    }
    for t in thresholds {
        match mark_alert(state, limit, at, *t).await {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e) => {
                tracing::warn!(error = %e, "cannot record a budget alert");
                continue;
            }
        }
        // An organization's limit, or one of its groups', alerts its owners and admins, and reads
        // as the organization's.
        let of_org = matches!(limit.subject, Subject::Org(_) | Subject::Group(_));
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
            // Counted in seconds, set in minutes.
            limits::Kind::Duration => (used / 60).to_string(),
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
        let resets_at = limit.resets_at(at).map_or(serde_json::Value::Null, |r| {
            r.to_offset(time::UtcOffset::UTC)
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
        let data = match session {
            Some(id) => {
                crate::services::webhooks::with(data, serde_json::json!({ "session_id": id }))
            }
            None => data,
        };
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
            Err(e) => Err(StoreError::from(e)),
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
    if matches!(limit.subject, Subject::Org(_) | Subject::Group(_)) {
        let group = system::group_name(state, limit.subject).await?;
        return Ok((organization.clone(), organization, group));
    }
    let (name, _) = system::scope_of(state, project, limit.subject).await?;
    Ok((organization, project_name(state, org, project).await?, name))
}

// Classic windows keep their date key so a rolling update never alerts twice (a total under 1970,
// as PostgreSQL can't hold `Date::MIN`); a rolling window alerts at most once a UTC day.
const SESSION_ALERT_EVERY: std::time::Duration = std::time::Duration::from_secs(3600);

async fn mark_alert(
    state: &AppState,
    limit: &Limit,
    at: OffsetDateTime,
    threshold: u8,
) -> Result<bool, StoreError> {
    // A limit of each session alerts at most once per clock hour and threshold, whichever
    // session crosses it, so a fleet of agents doesn't send one alert per session.
    if limit.period == limits::Period::Session {
        let hour = at.unix_timestamp().div_euclid(3600);
        let key = state
            .valkey
            .key(&format!("limalert:{}:{threshold}:{hour}", limit.id));
        let mut conn = state.valkey.conn();
        let set: Option<String> = redis::cmd("SET")
            .arg(key)
            .arg(1)
            .arg("NX")
            .arg("EX")
            .arg(2 * SESSION_ALERT_EVERY.as_secs())
            .query_async(&mut conn)
            .await
            .map_err(StoreError::Valkey)?;
        return Ok(set.is_some());
    }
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
            limits::Kind::ToolCallBudget => LimitKind::ToolCallBudget,
            limits::Kind::Duration => LimitKind::Duration,
        },
        period: match limit.period {
            limits::Period::Minute => LimitPeriod::Minute,
            limits::Period::Hour => LimitPeriod::Hour,
            limits::Period::Day => LimitPeriod::Day,
            limits::Period::Week => LimitPeriod::Week,
            limits::Period::Month => LimitPeriod::Month,
            limits::Period::Total => LimitPeriod::Total,
            limits::Period::Session => LimitPeriod::Session,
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
    use std::path::PathBuf;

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
    fn openrouters_charge_is_the_cost_but_not_on_counts_kaeso_estimated_or_a_cache_hit() {
        let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
        o.status = 200;
        o.provider = Some("openrouter");
        o.prices = Some(kaeso_core::catalogue::Fields {
            input_price: Some(Decimal::from(2)),
            output_price: Some(Decimal::from(4)),
            ..Default::default()
        });
        let mut usage = Usage::new(1_000, 500);
        usage.raw = Some(kaeso_kpp::RawUsage::new(
            kaeso_kpp::Origin::new(kaeso_kpp::DialectId::OpenAiChat),
            serde_json::json!({ "prompt_tokens": 1000, "completion_tokens": 500, "cost": 0.0123 }),
        ));
        o.usage = Some(usage.clone());
        let shown = |o: &Outcome, cached: bool| {
            ShownCost::of(o, cached, None)
                .and_then(|s| s.cost(&usage))
                .map(|c| c.usd.as_str().to_owned())
        };
        assert_eq!(costed(&o).1, "0.0123".parse::<Decimal>().unwrap());
        assert!(cost_known(&o));
        assert_eq!(shown(&o, false).as_deref(), Some("0.0123"));
        assert_eq!(shown(&o, true).as_deref(), Some("0"), "a cache hit costs 0");
        o.usage_estimated = true;
        assert_eq!(
            costed(&o).1,
            "0.004".parse::<Decimal>().unwrap(),
            "counts Kaeso estimated are priced from the catalogue"
        );
        o.usage_estimated = false;
        o.provider = Some("deepseek");
        assert_eq!(costed(&o).1, "0.004".parse::<Decimal>().unwrap());
    }

    // Every mix of what a price depends on: the reply's cost at the price worked out for its
    // header is the one it has when it is worked out alone.
    #[test]
    fn a_reply_priced_with_its_header_says_what_it_says_priced_alone() {
        let prices = kaeso_core::catalogue::Fields {
            input_price: Some(Decimal::from(2)),
            output_price: Some(Decimal::from(4)),
            unit_prices: Some(vec![
                kaeso_core::catalogue::UnitPrice {
                    per: "search".into(),
                    of: "input".into(),
                    usd: Decimal::new(1, 2),
                    ..Default::default()
                },
                kaeso_core::catalogue::UnitPrice {
                    per: "minute".into(),
                    of: "input".into(),
                    usd: Decimal::new(6, 3),
                    ..Default::default()
                },
            ]),
            ..Default::default()
        };
        let charge =
            serde_json::json!({ "prompt_tokens": 1000, "completion_tokens": 500, "cost": 0.0123 });
        let heard = |input_ms, unknown| cost::MediaUnits {
            input_ms,
            input_length_unknown: unknown,
            ..Default::default()
        };
        let mut seen = std::collections::HashSet::new();
        for case in 0..1_536_u32 {
            let bit = |n: u32| case & (1 << n) != 0;
            let mut usage = if bit(0) {
                Usage::new(1_000, 500)
            } else {
                Usage::new(0, 0)
            };
            if bit(1) {
                usage.raw = Some(kaeso_kpp::RawUsage::new(
                    kaeso_kpp::Origin::new(kaeso_kpp::DialectId::OpenAiChat),
                    charge.clone(),
                ));
            }
            if bit(2) {
                usage.billed_as = vec!["priority".into()];
            }
            let mut o = crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new());
            o.status = 200;
            o.provider = Some(if bit(3) { "openrouter" } else { "openai" });
            o.usage = Some(usage);
            o.usage_estimated = bit(4);
            o.searches_held = if bit(5) { 5 } else { 0 };
            o.on_own_key = bit(6);
            o.prices = bit(7).then(|| prices.clone());
            o.observed_cost = bit(8).then(|| Decimal::new(7, 3));
            o.media = match case >> 9 {
                0 => None,
                1 => Some(heard(0, true)),
                _ => Some(heard(60_000, false)),
            };
            let (price, usage) = (Price::of(&o), billed_usage(&o));
            assert_eq!((usage.clone(), price.cost), costed(&o));
            let shown = ShownCost::of(&o, false, None).unwrap();
            let alone = shown.cost(&usage);
            assert_eq!(shown.cost_at(&usage, price), alone, "{o:?}");
            seen.insert(alone.map(|c| (c.usd.as_str().to_owned(), c.partial)));
        }
        assert!(
            seen.len() >= 10,
            "the cases say few different costs: {seen:?}"
        );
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
            (Cow::Owned(Usage::new(0, 0)), Decimal::ZERO),
            "a reply from the response cache ran no search"
        );
        o.response_cache = None;
        o.status = 502;
        assert_eq!(
            costed(&o).1,
            rust_decimal::Decimal::new(5, 2),
            "a stream that broke off may have run them all"
        );
        o.usage_estimated = false;
        assert_eq!(
            costed(&o),
            (Cow::Owned(Usage::new(0, 0)), Decimal::ZERO),
            "a request the provider answered with an error costs nothing"
        );
    }

    #[test]
    fn only_requests_the_provider_served_cost_anything() {
        let billed = rust_decimal::Decimal::new(12, 5);
        assert_eq!(costed(&speech(200)).1, billed);
        let sums = |o: &Outcome| media_sums(o, Price::of(o));
        assert_eq!(sums(&speech(200)).characters, 3);
        for status in [400, 401, 404, 429, 500, 502, 503] {
            let o = speech(status);
            assert_eq!(costed(&o).1, Decimal::ZERO, "{status}");
            assert!(cost_known(&o), "{status}");
            assert_eq!(sums(&o).characters, 0, "{status}");
            assert_eq!(sums(&o).unpriced, 0, "{status}");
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

    fn unwritten(batch: &Batch, project: Uuid) -> store::Used {
        let reading = batch.reading();
        let mut used = store::Used::default();
        assert!(reading.each_unwritten(
            &reading.writes(),
            &store::Beside::default(),
            (project, &every_request(project)),
            |r| used.add(&used_of(r)),
        ));
        used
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
            session: None,
            each: false,
            bound: None,
            bound_org: None,
        }
    }

    #[test]
    fn rows_being_written_still_count_until_they_are_written() {
        let batch = Batch::default();
        let project = Uuid::from_u128(1);
        let pending = || unwritten(&batch, project).tokens;
        batch.add(row(1, 1, "a"));
        let first = batch.take().unwrap();
        assert_eq!(pending(), 2, "taken for a write that has not finished");
        batch.add(row(1, 1, "a"));
        assert_eq!(pending(), 4);
        assert_eq!(
            batch.oldest(),
            Some(first.clone()),
            "a failed write waits under its own id"
        );
        assert_eq!(pending(), 4, "a failed write is counted once");
        let second = batch.take().unwrap();
        assert_ne!(second.id, first.id);
        assert_eq!(second.rows.len(), 1);
        assert_eq!(pending(), 4);
        assert!(batch.done(first.id).is_none());
        assert_eq!(pending(), 2);
        batch.done(second.id);
        assert_eq!(pending(), 0);
        assert!(batch.is_empty());
        assert!(batch.take().is_none(), "nothing to write");
    }

    #[test]
    fn while_writes_fail_new_usage_joins_the_write_no_try_has_reached() {
        let batch = Batch::default();
        let project = Uuid::from_u128(1);
        let pending = || unwritten(&batch, project).tokens;
        batch.add(row(1, 1, "a"));
        let tried = batch.take().unwrap();
        batch.fix(tried.id);
        batch.add(row(1, 1, "a"));
        let waiting = batch.take().unwrap();
        assert!(batch.joined().is_none(), "nothing newer to take in");
        batch.add(row(1, 1, "a"));
        batch.add(row(1, 2, "b"));
        let newest = batch.take().unwrap();
        assert_eq!(pending(), 8);
        let (joined, taken_in) = batch.joined().unwrap();
        assert_eq!((joined.id, taken_in.id), (waiting.id, newest.id));
        assert_eq!(joined.absorbed, [newest.id]);
        assert!(batch.join(joined.clone(), newest.id));
        assert_eq!(pending(), 8, "counted once, before and after");
        let now_waiting = batch.waiting();
        assert_eq!(
            now_waiting.iter().map(|t| t.id).collect::<Vec<_>>(),
            [tried.id, waiting.id]
        );
        let rows: Vec<(u8, String, i64)> = now_waiting[1]
            .rows
            .iter()
            .map(|r| (r.day.day(), r.model_id.clone(), r.requests))
            .collect();
        assert_eq!(rows, [(1, "a".into(), 2), (2, "b".into(), 1)]);
        assert!(!batch.join(joined, newest.id), "joined once");
        batch.fix(waiting.id);
        batch.add(row(1, 1, "a"));
        batch.take().unwrap();
        assert!(
            batch.joined().is_none(),
            "a try may have reached PostgreSQL"
        );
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
        let at = time::macros::datetime!(2026-10-01 12:00 UTC);
        batch.add_tool_call(at, tool.org_id, tool.project_id, tool.server_id, false);
        batch.add_tool_call(at, tool.org_id, tool.project_id, tool.server_id, false);
        let taken = batch.take().unwrap();
        let later = {
            batch.add(row(2, 1, "a"));
            batch.take().unwrap()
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
        let file = spool::Source::stopped(PathBuf::from("/spool/usage-1.jsonl"));
        let spooled = |model: &str| {
            Taken::read(
                Uuid::now_v7(),
                vec![row(1, 1, model)],
                Vec::new(),
                file.clone(),
            )
        };
        let (a, b) = (spooled("a"), spooled("b"));
        batch.add(row(1, 1, "c"));
        let counted = batch.take().unwrap();
        batch.restore(vec![a.clone(), b.clone()]);
        batch.restore(vec![a.clone()]);
        assert_eq!(
            batch.waiting().iter().map(|t| t.id).collect::<Vec<_>>(),
            [a.id, b.id, counted.id],
            "read once, before what was counted since"
        );
        assert!(batch.done(a.id).is_none());
        let (removed, folder) = batch.done(b.id).unwrap();
        assert!(Arc::ptr_eq(&removed, &file));
        assert!(folder.is_none(), "an earlier version's file has no folder");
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
            .take()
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
        let pending = unwritten(&batch, project);
        assert_eq!(
            (pending.tokens, pending.cost, pending.succeeded),
            (1600, Decimal::ZERO, 800)
        );
        let taken: Vec<(u128, String, i64)> = batch
            .take()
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
        let batch = std::sync::Arc::new(Batch::default());
        let at = time::macros::datetime!(2026-10-16 12:00 UTC);
        let (org, project, server) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let batch = batch.clone();
                std::thread::spawn(move || {
                    for i in 0..50 {
                        batch.add_tool_call(at, org, project, server, (t + i) % 5 == 0);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let rows = batch.take().unwrap().tools;
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].calls, rows[0].errors), (400, 80));
        assert!(batch.take().is_none());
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
            .take()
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
            limits::Kind::ToolCallBudget,
            limits::Kind::Duration,
        ] {
            for period in limits::Period::ALL {
                for (rolling, measure) in [
                    (None, limits::Measure::All),
                    (Some(7), limits::Measure::All),
                    (None, limits::Measure::Output),
                ] {
                    if (kind.only_per_session() && period != limits::Period::Session)
                        || (period == limits::Period::Session && rolling.is_some())
                    {
                        continue;
                    }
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
                            session: None,
                            each: false,
                            bound: None,
                            bound_org: None,
                        };
                        assert_eq!(budget_of(&limit).english(), limit.describe());
                    }
                }
            }
        }
    }
}

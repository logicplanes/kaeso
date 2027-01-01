use std::collections::{BTreeMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use kaeso_store::pg::limits::{MediaSums, UsageRow};
use kaeso_store::pg::usage::ToolUsageRow;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{Batch, Taken};
use crate::state::AppState;

// One JSON object per line. A gateway journals what it counted since the last line as a line under
// the write it belongs to, and lines with the same id add up.
const VERSION: u32 = 1;
const SUFFIX: &str = ".jsonl";
// Files an earlier version wrote into the spool itself when it stopped.
const STOPPED: &str = "usage-";
// Each gateway's journal is a folder of its own, one file per write, which it holds locked while
// it runs: a gateway that starts reads only the folders of gateways that are gone.
const FOLDER: &str = "journal-";
const LOCK: &str = "lock";
// Batch small writes without starting a fresh wait after a slow sync.
const JOURNAL_EVERY: Duration = Duration::from_millis(50);
// A file is written under a name no reader lists and renamed once it is complete; one left behind
// by a gateway that was killed while writing is this old at the least.
const UNFINISHED_KEPT: Duration = Duration::from_secs(600);
// The task holding the journal's lock ends at its next await once told to.
const LET_GO_WAIT: Duration = Duration::from_secs(1);

time::serde::format_description!(day, Date, "[year]-[month]-[day]");

#[derive(Debug, Deserialize)]
struct Head {
    version: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    version: u32,
    id: Uuid,
    usage: Vec<Row>,
    tools: Vec<Tool>,
    // Writes this one took in, whose own files no longer count.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    absorbs: Vec<Uuid>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    #[serde(with = "day")]
    day: Date,
    #[serde(with = "time::serde::rfc3339::option")]
    quarter: Option<OffsetDateTime>,
    org_id: Uuid,
    project_id: Uuid,
    user_id: Option<Uuid>,
    service_account_id: Option<Uuid>,
    api_key_id: Option<Uuid>,
    catalogue_model_id: Option<Uuid>,
    model_id: String,
    provider: String,
    ingress_dialect: String,
    egress_dialect: String,
    credential_id: Option<Uuid>,
    source_id: Option<Uuid>,
    requests: i64,
    errors: i64,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_write_tokens: i64,
    reasoning_tokens: i64,
    cost: Decimal,
    unpriced: i64,
    images: i64,
    characters: i64,
    audio_ms: i64,
    videos: i64,
    video_ms: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    #[serde(with = "day")]
    day: Date,
    org_id: Uuid,
    project_id: Uuid,
    server_id: Uuid,
    calls: i64,
    errors: i64,
}

impl From<&UsageRow> for Row {
    fn from(r: &UsageRow) -> Row {
        Row {
            day: r.day,
            quarter: r.quarter,
            org_id: r.org_id,
            project_id: r.project_id,
            user_id: r.user_id,
            service_account_id: r.service_account_id,
            api_key_id: r.api_key_id,
            catalogue_model_id: r.catalogue_model_id,
            model_id: r.model_id.clone(),
            provider: r.provider.clone(),
            ingress_dialect: r.ingress_dialect.clone(),
            egress_dialect: r.egress_dialect.clone(),
            credential_id: r.credential_id,
            source_id: r.source_id,
            requests: r.requests,
            errors: r.errors,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cache_read_tokens: r.cache_read_tokens,
            cache_write_tokens: r.cache_write_tokens,
            reasoning_tokens: r.reasoning_tokens,
            cost: r.cost,
            unpriced: r.media.unpriced,
            images: r.media.images,
            characters: r.media.characters,
            audio_ms: r.media.audio_ms,
            videos: r.media.videos,
            video_ms: r.media.video_ms,
        }
    }
}

impl From<Row> for UsageRow {
    fn from(r: Row) -> UsageRow {
        UsageRow {
            day: r.day,
            quarter: r.quarter,
            org_id: r.org_id,
            project_id: r.project_id,
            user_id: r.user_id,
            service_account_id: r.service_account_id,
            api_key_id: r.api_key_id,
            catalogue_model_id: r.catalogue_model_id,
            model_id: r.model_id,
            provider: r.provider,
            ingress_dialect: r.ingress_dialect,
            egress_dialect: r.egress_dialect,
            credential_id: r.credential_id,
            source_id: r.source_id,
            requests: r.requests,
            errors: r.errors,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cache_read_tokens: r.cache_read_tokens,
            cache_write_tokens: r.cache_write_tokens,
            reasoning_tokens: r.reasoning_tokens,
            cost: r.cost,
            media: MediaSums {
                unpriced: r.unpriced,
                images: r.images,
                characters: r.characters,
                audio_ms: r.audio_ms,
                videos: r.videos,
                video_ms: r.video_ms,
            },
        }
    }
}

impl From<&ToolUsageRow> for Tool {
    fn from(t: &ToolUsageRow) -> Tool {
        Tool {
            day: t.day,
            org_id: t.org_id,
            project_id: t.project_id,
            server_id: t.server_id,
            calls: t.calls,
            errors: t.errors,
        }
    }
}

impl From<Tool> for ToolUsageRow {
    fn from(t: Tool) -> ToolUsageRow {
        ToolUsageRow {
            day: t.day,
            org_id: t.org_id,
            project_id: t.project_id,
            server_id: t.server_id,
            calls: t.calls,
            errors: t.errors,
        }
    }
}

fn encode(
    id: Uuid,
    rows: &[UsageRow],
    tools: &[ToolUsageRow],
    absorbs: &[Uuid],
) -> serde_json::Result<String> {
    serde_json::to_string(&Line {
        version: VERSION,
        id,
        usage: rows.iter().map(Row::from).collect(),
        tools: tools.iter().map(Tool::from).collect(),
        absorbs: absorbs.to_vec(),
    })
}

#[derive(Debug, thiserror::Error)]
enum Unreadable {
    #[error("written by a newer Kaeso (spool version {0})")]
    Newer(u32),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Text(#[from] std::str::Utf8Error),
}

struct Read {
    id: Uuid,
    rows: Vec<UsageRow>,
    tools: Vec<ToolUsageRow>,
    absorbs: Vec<Uuid>,
}

fn decode(line: &str) -> Result<Read, Unreadable> {
    let head: Head = serde_json::from_str(line)?;
    if head.version != VERSION {
        return Err(Unreadable::Newer(head.version));
    }
    let line: Line = serde_json::from_str(line)?;
    Ok(Read {
        id: line.id,
        rows: line.usage.into_iter().map(UsageRow::from).collect(),
        tools: line.tools.into_iter().map(ToolUsageRow::from).collect(),
        absorbs: line.absorbs,
    })
}

/// The spool file a waiting write is kept in.
#[derive(Debug)]
pub struct Source {
    path: PathBuf,
    // The folder of a gateway that is gone, whose lock this gateway holds while it writes what
    // the folder kept.
    folder: Option<Arc<Adopted>>,
    read_back: bool,
}

impl PartialEq for Source {
    fn eq(&self, other: &Source) -> bool {
        self.path == other.path
    }
}

impl Eq for Source {}

impl Source {
    // A file an earlier version wrote into the spool when it stopped.
    pub(super) fn stopped(path: PathBuf) -> Arc<Source> {
        Arc::new(Source {
            path,
            folder: None,
            read_back: true,
        })
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn folder(&self) -> Option<&Arc<Adopted>> {
        self.folder.as_ref()
    }

    // Read from the spool at a start, rather than journaled by this gateway.
    pub(super) fn read_back(&self) -> bool {
        self.read_back
    }
}

/// The journal folder of a gateway that is gone, held locked while its usage is written.
#[derive(Debug)]
pub struct Adopted {
    dir: PathBuf,
    _lock: std::fs::File,
}

impl Adopted {
    // A file this gateway couldn't read stays, and the folder with it.
    pub(super) async fn remove(&self) {
        remove(&self.dir.join(LOCK)).await;
        if let Err(e) = tokio::fs::remove_dir(&self.dir).await
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(error = %e, dir = %self.dir.display(), "a journal folder whose usage is written still holds a file; it is kept");
        }
    }
}

/// The journal this gateway keeps of the usage it counts and hasn't written yet, so a gateway
/// that starts after it was killed writes that usage.
#[derive(Debug)]
pub struct Journal {
    dir: PathBuf,
    // Until the task that syncs the journal takes it; the lock goes with that task, so it is
    // released however the gateway ends.
    lock: Mutex<Option<std::fs::File>>,
    files: tokio::sync::Mutex<Files>,
    opened: Instant,
    // Nanoseconds since opening plus one, so even a first wake at time zero is distinguishable from idle.
    pending: AtomicU64,
    wake: tokio::sync::Notify,
    stop: CancellationToken,
    spawned: AtomicBool,
    released: tokio::sync::Notify,
}

#[derive(Debug, Default)]
struct Files {
    closed: bool,
    // Writes some lines of which a failed sync may have left out.
    tainted: HashSet<Uuid>,
}

impl Journal {
    /// Opens a journal folder of this gateway's own in `spool`, locked against every other.
    pub fn open(spool: &Path) -> std::io::Result<Journal> {
        let dir = spool.join(format!("{FOLDER}{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir)?;
        let lock = std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(LOCK))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
        sync_dir(spool)?;
        Ok(Journal {
            dir,
            lock: Mutex::new(Some(lock)),
            files: tokio::sync::Mutex::new(Files::default()),
            opened: Instant::now(),
            pending: AtomicU64::new(0),
            wake: tokio::sync::Notify::new(),
            stop: CancellationToken::new(),
            spawned: AtomicBool::new(false),
            released: tokio::sync::Notify::new(),
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    // Called for every row counted: a read first, so requests on many threads don't all write
    // one shared flag.
    pub(super) fn wake(&self) {
        if self.pending.load(Ordering::Acquire) != 0 {
            return;
        }
        let since = u64::try_from(self.opened.elapsed().as_nanos())
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        if self
            .pending
            .compare_exchange(0, since, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.wake.notify_one();
        }
    }

    fn started(&self, pending: u64) -> Option<Instant> {
        pending
            .checked_sub(1)
            .map(|ns| self.opened + Duration::from_nanos(ns))
    }

    async fn wait_for_batch(&self) {
        loop {
            self.wake.notified().await;
            // A flush may already have taken the rows that woke us.
            if let Some(first) = self.started(self.pending.load(Ordering::Acquire)) {
                let deadline = first + JOURNAL_EVERY;
                if deadline > Instant::now() {
                    tokio::time::sleep_until(deadline).await;
                }
                return;
            }
        }
    }

    pub(super) fn file_of(&self, id: Uuid) -> Arc<Source> {
        Arc::new(Source {
            path: self.dir.join(format!("{id}{SUFFIX}")),
            folder: None,
            read_back: false,
        })
    }

    fn take_lock(&self) -> Option<std::fs::File> {
        self.lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Writes every row counted so far to disk.
    pub async fn sync(&self, batch: &Batch) -> std::io::Result<()> {
        let mut files = self.files.lock().await;
        self.pass(&mut files, batch).await
    }

    // Whether every line of write `id`, which is closed, is on disk.
    pub(super) async fn holds(&self, batch: &Batch, id: Uuid) -> bool {
        let mut files = self.files.lock().await;
        let synced = self.pass(&mut files, batch).await.is_ok();
        let whole = !files.tainted.remove(&id);
        synced && whole && !files.closed
    }

    async fn pass(&self, files: &mut Files, batch: &Batch) -> std::io::Result<()> {
        let first = self.started(self.pending.swap(0, Ordering::AcqRel));
        let writes = batch.unjournaled();
        if files.closed || writes.is_empty() {
            return Ok(());
        }
        let lines = writes
            .into_iter()
            .map(|(id, (rows, tools))| Ok((id, encode(id, &rows, &tools, &[])? + "\n")))
            .collect::<serde_json::Result<BTreeMap<Uuid, String>>>()?;
        let ids: Vec<Uuid> = lines.keys().copied().collect();
        let dir = self.dir.clone();
        let appended = tokio::task::spawn_blocking(move || append(&dir, &lines))
            .await
            .unwrap_or_else(|e| Err(std::io::Error::other(e)));
        if let Err(e) = &appended {
            files.tainted.extend(ids);
            metrics::counter!(crate::metrics::USAGE_JOURNAL_FAILURES).increment(1);
            tracing::warn!(error = %e, dir = %self.dir.display(), "cannot write the usage journal; usage a killed gateway had counted since its last write would be lost");
        } else if let Some(first) = first {
            metrics::histogram!(crate::metrics::USAGE_JOURNAL_SYNC).record(first.elapsed());
        }
        appended
    }

    // Writes `joined`, a write that took in newer ones, over its file; once it is on disk, the
    // files of the writes it took in no longer count.
    pub(super) async fn replace(&self, joined: &Taken) -> std::io::Result<()> {
        let files = self.files.lock().await;
        if files.closed {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        let text = encode(joined.id, &joined.rows, &joined.tools, &joined.absorbed)?;
        let (dir, id) = (self.dir.clone(), joined.id);
        let replaced = tokio::task::spawn_blocking(move || replace(&dir, id, &text))
            .await
            .unwrap_or_else(|e| Err(std::io::Error::other(e)));
        if let Err(e) = &replaced {
            metrics::counter!(crate::metrics::USAGE_JOURNAL_FAILURES).increment(1);
            tracing::warn!(error = %e, dir = %self.dir.display(), "cannot write the usage journal");
        }
        replaced
    }

    // Ends the journal at shutdown: with nothing left to write, its folder goes; otherwise it
    // stays for the next gateway that starts. Either way the lock is let go.
    pub(super) async fn close(&self, written: bool) {
        {
            let mut files = self.files.lock().await;
            files.closed = true;
            if written && let Err(e) = tokio::fs::remove_dir_all(&self.dir).await {
                tracing::warn!(error = %e, dir = %self.dir.display(), "cannot remove the usage journal of a gateway that wrote all its usage");
            }
        }
        drop(self.take_lock());
        self.stop.cancel();
        if self.spawned.load(Ordering::Acquire) {
            let _ = tokio::time::timeout(LET_GO_WAIT, self.released.notified()).await;
        }
    }
}

fn append(dir: &Path, lines: &BTreeMap<Uuid, String>) -> std::io::Result<()> {
    let mut created = false;
    for (id, text) in lines {
        let path = dir.join(format!("{id}{SUFFIX}"));
        created |= !path.try_exists()?;
        let mut file = std::fs::File::options()
            .create(true)
            .append(true)
            .open(&path)?;
        whole(&mut file, |file| {
            file.write_all(text.as_bytes())?;
            file.sync_data()
        })?;
    }
    if created {
        sync_dir(dir)?;
    }
    Ok(())
}

// Lines that couldn't be written whole are taken back, or the next would go on where they broke off.
fn whole(
    file: &mut std::fs::File,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let before = file.metadata()?.len();
    write(file).inspect_err(|_| {
        let _ = file.set_len(before);
    })
}

fn replace(dir: &Path, id: Uuid, text: &str) -> std::io::Result<()> {
    let unfinished = dir.join(format!(".{id}{SUFFIX}.tmp"));
    let mut file = std::fs::File::create(&unfinished)?;
    file.write_all(text.as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&unfinished, dir.join(format!("{id}{SUFFIX}")))?;
    sync_dir(dir)
}

// A file's name only lasts once its folder is synced too.
fn sync_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::File::open(dir)?.sync_all()
}

/// The task holds the journal's lock while it runs, including while it waits for disk.
pub fn spawn_journal(state: &AppState) {
    let Some(journal) = state.usage.journal().cloned() else {
        return;
    };
    let holding = Holding {
        lock: journal.take_lock(),
        journal: journal.clone(),
    };
    journal.spawned.store(true, Ordering::Release);
    let gateway = state.downgrade();
    tokio::spawn(async move {
        let _holding = holding;
        loop {
            tokio::select! {
                () = journal.stop.cancelled() => return,
                () = journal.wait_for_batch() => {}
            }
            let Some(state) = AppState::upgrade(&gateway) else {
                return;
            };
            let _ = journal.sync(&state.usage).await;
        }
    });
}

// Dropped with the task when it ends, also when a killed gateway's runtime goes away.
struct Holding {
    lock: Option<std::fs::File>,
    journal: Arc<Journal>,
}

impl Drop for Holding {
    fn drop(&mut self) {
        drop(self.lock.take());
        self.journal.released.notify_one();
    }
}

pub(super) async fn remove(file: &Path) {
    removed(file).await;
}

// Whether `file` is gone.
pub(super) async fn removed(file: &Path) -> bool {
    match tokio::fs::remove_file(file).await {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => {
            tracing::warn!(error = %e, file = %file.display(), "cannot remove a spool file whose usage is written; the next start skips its usage");
            false
        }
    }
}

/// Starts writing what earlier gateways left in the spool, in the background.
pub fn spawn_replay(state: AppState) {
    tokio::spawn(async move {
        replay(&state).await;
    });
}

/// Reads what gateways that are gone left in the spool into the usage waiting to be written, and
/// tries to write it; the number of rows read. Each file is removed once all of its usage is
/// written.
pub async fn replay(state: &AppState) -> usize {
    let Some(dir) = state.config.usage.spool() else {
        return 0;
    };
    let own = state.usage.journal().map(|j| j.dir.clone());
    let read = tokio::task::spawn_blocking(move || read_all(&dir, own.as_deref()))
        .await
        .unwrap_or_default();
    let rows: usize = read.iter().map(Taken::len).sum();
    if rows == 0 {
        return 0;
    }
    tracing::info!(
        rows,
        "usage gateways that are gone left in the spool is being written"
    );
    state.usage.restore(read);
    if let Err(e) = super::flush(state).await {
        tracing::warn!(error = %e, "cannot write the usage from the spool yet; retrying");
    }
    rows
}

fn read_all(dir: &Path, own: Option<&Path>) -> Vec<Taken> {
    let mut paths = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect::<Vec<_>>(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            tracing::warn!(error = %e, dir = %dir.display(), "cannot read the usage spool folder");
            return Vec::new();
        }
    };
    paths.sort();
    let mut read = Vec::new();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(&format!(".{STOPPED}")) {
            remove_unfinished(&path);
        } else if name.starts_with(STOPPED) && name.ends_with(SUFFIX) {
            let from = Source::stopped(path.clone());
            if let Some(lines) = read_file(&path) {
                read.extend(writes(lines, &HashSet::new(), &from));
            }
        } else if name.starts_with(FOLDER) && Some(path.as_path()) != own && path.is_dir() {
            read.extend(adopt(&path));
        }
    }
    read.sort_by_key(|t| t.id);
    read
}

// The journal of a gateway that is gone; one whose lock is held belongs to a gateway that runs.
fn adopt(dir: &Path) -> Vec<Taken> {
    let lock = match std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(LOCK))
    {
        Ok(lock) => lock,
        Err(e) => {
            tracing::warn!(error = %e, dir = %dir.display(), "cannot open the lock of a usage journal");
            return Vec::new();
        }
    };
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Vec::new(),
        Err(std::fs::TryLockError::Error(e)) => {
            tracing::warn!(error = %e, dir = %dir.display(), "cannot lock a usage journal; its usage isn't read");
            return Vec::new();
        }
    }
    let folder = Arc::new(Adopted {
        dir: dir.to_owned(),
        _lock: lock,
    });
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            // A joined write that was being replaced; the file it would have replaced is whole.
            let _ = std::fs::remove_file(&path);
        } else if name.ends_with(SUFFIX)
            && let Some(lines) = read_file(&path)
        {
            files.push((path, lines));
        }
    }
    let absorbed: HashSet<Uuid> = files
        .iter()
        .flat_map(|(_, lines)| lines.iter().flat_map(|l| l.absorbs.iter().copied()))
        .collect();
    let mut read = Vec::new();
    for (path, lines) in files {
        let from = Arc::new(Source {
            path,
            folder: Some(folder.clone()),
            read_back: true,
        });
        let found = writes(lines, &absorbed, &from);
        if found.is_empty() {
            let _ = std::fs::remove_file(from.path());
        }
        read.extend(found);
    }
    if read.is_empty() {
        let _ = std::fs::remove_file(dir.join(LOCK));
        let _ = std::fs::remove_dir(dir);
    }
    read
}

fn read_file(path: &Path) -> Option<Vec<Read>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!(error = %e, file = %path.display(), "cannot read a usage spool file; it is kept");
            return None;
        }
    };
    match lines_of(&bytes) {
        Ok(lines) => Some(lines),
        Err(e) => {
            tracing::error!(error = %e, file = %path.display(), "a usage spool file can't be read; it is kept and its usage isn't counted");
            None
        }
    }
}

// A gateway killed while it appended leaves a last line without its end. No write went out before
// its lines were whole and on disk, so that line is left out and those before it count.
fn lines_of(bytes: &[u8]) -> Result<Vec<Read>, Unreadable> {
    let ended = bytes
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |at| at + 1);
    let (lines, last) = bytes.split_at(ended);
    let mut read = std::str::from_utf8(lines)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(decode)
        .collect::<Result<Vec<Read>, Unreadable>>()?;
    match std::str::from_utf8(last).map(decode) {
        _ if last.is_empty() => {}
        Ok(Ok(line)) => read.push(line),
        Ok(Err(Unreadable::Json(e))) if e.is_eof() || e.is_syntax() => {}
        Ok(Err(e)) => return Err(e),
        Err(_) => {}
    }
    Ok(read)
}

// The writes in a file's lines, those with one id added up, without writes another took in.
fn writes(lines: Vec<Read>, absorbed: &HashSet<Uuid>, from: &Arc<Source>) -> Vec<Taken> {
    let mut by_id: BTreeMap<Uuid, (Vec<UsageRow>, Vec<ToolUsageRow>)> = BTreeMap::new();
    for line in lines {
        if absorbed.contains(&line.id) {
            continue;
        }
        let (rows, tools) = by_id.entry(line.id).or_default();
        rows.extend(line.rows);
        tools.extend(line.tools);
    }
    by_id
        .into_iter()
        .map(|(id, (rows, tools))| Taken::read(id, rows, tools, from.clone()))
        .filter(|t| !t.is_empty())
        .collect()
}

fn remove_unfinished(path: &Path) {
    let old = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| SystemTime::now().duration_since(at).ok())
        .is_some_and(|age| age >= UNFINISHED_KEPT);
    if old {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage_row(model: &str, requests: i64) -> UsageRow {
        UsageRow {
            day: time::macros::date!(2026 - 12 - 03),
            quarter: Some(time::macros::datetime!(2026-12-03 09:45 UTC)),
            org_id: Uuid::from_u128(1),
            project_id: Uuid::from_u128(2),
            user_id: Some(Uuid::from_u128(3)),
            service_account_id: None,
            api_key_id: Some(Uuid::from_u128(4)),
            catalogue_model_id: Some(Uuid::from_u128(5)),
            model_id: model.into(),
            provider: "anthropic".into(),
            ingress_dialect: "openai_chat".into(),
            egress_dialect: "anthropic_messages".into(),
            credential_id: Some(Uuid::from_u128(6)),
            source_id: None,
            requests,
            errors: 1,
            input_tokens: 1200,
            output_tokens: 340,
            cache_read_tokens: 64,
            cache_write_tokens: 8,
            reasoning_tokens: 100,
            cost: "0.012345678901234".parse().unwrap(),
            media: MediaSums {
                unpriced: 1,
                images: 2,
                characters: 3,
                audio_ms: 4,
                videos: 5,
                video_ms: 6,
            },
        }
    }

    fn tool_row(calls: i64) -> ToolUsageRow {
        ToolUsageRow {
            day: time::macros::date!(2026 - 12 - 02),
            org_id: Uuid::from_u128(1),
            project_id: Uuid::from_u128(2),
            server_id: Uuid::from_u128(7),
            calls,
            errors: 0,
        }
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Folder {
            let dir = std::env::temp_dir().join(format!("kaeso-journal-test-{}", Uuid::now_v7()));
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn jsonl(&self) -> Vec<PathBuf> {
            let mut found = Vec::new();
            let mut dirs = vec![self.0.clone()];
            while let Some(dir) = dirs.pop() {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        dirs.push(path);
                    } else if path.extension().is_some_and(|e| e == "jsonl") {
                        found.push(path);
                    }
                }
            }
            found.sort();
            found
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_spooled_write_reads_back_as_it_was_with_its_id() {
        let (id, rows, tools) = (Uuid::now_v7(), vec![usage_row("a", 3)], vec![tool_row(7)]);
        let line = encode(id, &rows, &tools, &[]).unwrap();
        let read = decode(&line).unwrap();
        assert_eq!((read.id, read.rows, read.tools), (id, rows, tools));
        assert!(read.absorbs.is_empty());
        assert!(line.contains(r#""day":"2026-12-03""#), "{line}");
        assert!(line.contains(r#""cost":"0.012345678901234""#), "{line}");
        assert!(!line.contains("absorbs"), "{line}");
    }

    #[test]
    fn a_spool_file_of_a_newer_version_or_with_unknown_fields_is_not_read() {
        let line = encode(Uuid::now_v7(), &[usage_row("a", 1)], &[], &[]).unwrap();
        let newer = line.replacen(r#""version":1"#, r#""version":2"#, 1);
        assert!(matches!(decode(&newer), Err(Unreadable::Newer(2))));
        let unknown = line.replacen(r#""version":1"#, r#""version":1,"more":true"#, 1);
        assert!(matches!(decode(&unknown), Err(Unreadable::Json(_))));
    }

    #[test]
    fn the_journal_lines_of_a_write_read_back_as_the_write_its_gateway_took() {
        let batch = Batch::default();
        for (model, requests) in [("b", 1), ("a", 1), ("b", 2), ("c", 1), ("a", 4)] {
            batch.add(usage_row(model, requests));
        }
        let at = time::macros::datetime!(2026-12-02 10:00 UTC);
        for _ in 0..3 {
            batch.add_tool_call(
                at,
                Uuid::from_u128(1),
                Uuid::from_u128(2),
                Uuid::from_u128(7),
                false,
            );
        }
        let taken = batch.take().unwrap();
        let lines: Vec<Read> = [("b", 1), ("a", 1), ("b", 2), ("c", 1), ("a", 4)]
            .iter()
            .map(|(m, r)| encode(taken.id, &[usage_row(m, *r)], &[], &[]).unwrap())
            .chain((0..3).map(|_| encode(taken.id, &[], &[tool_row(1)], &[]).unwrap()))
            .map(|l| decode(&l).unwrap())
            .collect();
        let from = Arc::new(Source {
            path: PathBuf::from("/spool/journal-1/1.jsonl"),
            folder: None,
            read_back: true,
        });
        let [read] = &writes(lines, &HashSet::new(), &from)[..] else {
            panic!("one write");
        };
        assert_eq!(
            (read.id, &read.rows, &read.tools),
            (taken.id, &taken.rows, &taken.tools)
        );
        assert_eq!(
            read.pieces().iter().map(|p| p.id).collect::<Vec<_>>(),
            taken.pieces().iter().map(|p| p.id).collect::<Vec<_>>(),
            "a split gets the ids the gateway's split would"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn rows_that_waited_for_a_slow_sync_do_not_wait_another_interval() {
        let spool = Folder::new();
        let batch = Batch::new(Some(Journal::open(&spool.0).unwrap()));
        let journal = batch.journal().unwrap();
        batch.add(usage_row("first", 1));
        let start = Instant::now();
        journal.wait_for_batch().await;
        assert!(start.elapsed() >= JOURNAL_EVERY);
        journal.sync(&batch).await.unwrap();

        batch.add(usage_row("second", 1));
        tokio::time::advance(JOURNAL_EVERY * 2).await;
        batch.add(usage_row("third", 1));
        let ready = Instant::now();
        journal.wait_for_batch().await;
        assert_eq!(ready.elapsed(), Duration::ZERO);
        journal.sync(&batch).await.unwrap();
        let files = spool.jsonl();
        assert_eq!(files.len(), 1);
        let lines = std::fs::read_to_string(&files[0]).unwrap();
        assert_eq!(lines.lines().count(), 2);
        assert!(lines.contains("second") && lines.contains("third"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_flush_before_the_writer_wakes_does_not_shorten_the_next_batch() {
        let spool = Folder::new();
        let batch = Batch::new(Some(Journal::open(&spool.0).unwrap()));
        let journal = batch.journal().unwrap();
        batch.add(usage_row("first", 1));
        journal.sync(&batch).await.unwrap();
        tokio::time::advance(JOURNAL_EVERY).await;
        assert!(
            tokio::time::timeout(JOURNAL_EVERY * 2, journal.wait_for_batch())
                .await
                .is_err()
        );
        let start = Instant::now();
        batch.add(usage_row("second", 1));
        journal.wait_for_batch().await;
        assert!(start.elapsed() >= JOURNAL_EVERY);
    }

    #[tokio::test]
    async fn requests_counted_alike_take_one_line_of_the_journal() {
        let folder = Folder::new();
        let batch = Batch::new(Some(Journal::open(&folder.0).unwrap()));
        let at = time::macros::datetime!(2026-12-02 10:00 UTC);
        let count = |requests: i64| {
            for _ in 0..requests {
                batch.add(usage_row("a", 1));
                batch.add_tool_call(
                    at,
                    Uuid::from_u128(1),
                    Uuid::from_u128(2),
                    Uuid::from_u128(7),
                    false,
                );
            }
            batch.add(usage_row("b", 1))
        };
        let journal = batch.journal().unwrap().clone();
        let lines = |id: Uuid| {
            let text = std::fs::read_to_string(journal.file_of(id).path()).unwrap();
            text.lines().map(|l| decode(l).unwrap()).collect::<Vec<_>>()
        };

        let first = count(500);
        journal.sync(&batch).await.unwrap();
        assert_eq!(lines(first).len(), 1, "one line for 1,001 counts");
        count(3);
        let taken = batch.take().unwrap();
        // The next write opens before the journal has the last rows of this one.
        let second = count(2);
        journal.sync(&batch).await.unwrap();
        assert_eq!(lines(first).len(), 2);
        assert_eq!(lines(second).len(), 1);

        let from = journal.file_of(first);
        let [read] = &writes(lines(first), &HashSet::new(), &from)[..] else {
            panic!("one write");
        };
        assert_eq!(
            (read.id, &read.rows, &read.tools),
            (taken.id, &taken.rows, &taken.tools)
        );
        assert_eq!(read.tools, [tool_row(503)]);
        assert_eq!(read.id, first, "the write keeps the id it opened with");
        assert_eq!(
            read.pieces().iter().map(|p| p.id).collect::<Vec<_>>(),
            taken.pieces().iter().map(|p| p.id).collect::<Vec<_>>(),
            "a split gets the ids the gateway's split would"
        );
    }

    #[test]
    fn a_journal_left_by_a_gateway_that_is_gone_is_read_and_one_whose_gateway_runs_is_not() {
        let spool = Folder::new();
        let running = Journal::open(&spool.0).unwrap();
        let gone = Journal::open(&spool.0).unwrap();
        let (id, joined, newest) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let mut lines = BTreeMap::new();
        lines.insert(
            id,
            format!(
                "{}\n{}\n",
                encode(id, &[usage_row("a", 1)], &[], &[]).unwrap(),
                encode(id, &[usage_row("a", 2)], &[], &[]).unwrap()
            ),
        );
        lines.insert(
            newest,
            format!(
                "{}\n",
                encode(newest, &[usage_row("b", 5)], &[], &[]).unwrap()
            ),
        );
        append(gone.dir(), &lines).unwrap();
        append(running.dir(), &lines).unwrap();
        replace(
            gone.dir(),
            joined,
            &encode(joined, &[usage_row("b", 6)], &[], &[newest]).unwrap(),
        )
        .unwrap();
        std::fs::write(
            gone.dir().join(format!(".{id}{SUFFIX}.tmp")),
            b"half a line",
        )
        .unwrap();
        drop(gone.take_lock());

        let read = read_all(&spool.0, None);
        let summary: Vec<(Uuid, i64)> = read
            .iter()
            .map(|t| (t.id, t.rows.iter().map(|r| r.requests).sum()))
            .collect();
        let mut expected = vec![(id, 3), (joined, 6)];
        expected.sort();
        assert_eq!(
            summary, expected,
            "the running gateway's journal and the write the joined one took in are left out"
        );
        assert!(
            read.iter()
                .all(|t| t.fixed && t.from.as_ref().is_some_and(|f| f.read_back()))
        );
        assert!(!gone.dir().join(format!(".{id}{SUFFIX}.tmp")).exists());
        assert!(
            read_all(&spool.0, None).is_empty(),
            "held while this gateway writes it"
        );
        drop(read);
        assert_eq!(read_all(&spool.0, None).len(), 2, "let go again");
        assert!(
            !gone.dir().join(format!("{newest}{SUFFIX}")).exists(),
            "the file of the write the joined one took in is removed"
        );
        assert_eq!(spool.jsonl().len(), 4, "two of each journal");
    }

    #[tokio::test]
    async fn a_line_cut_short_by_a_kill_costs_only_itself() {
        let spool = Folder::new();
        let batch = Batch::new(Some(Journal::open(&spool.0).unwrap()));
        let journal = batch.journal().unwrap().clone();
        let id = batch.add(usage_row("a", 3));
        journal.sync(&batch).await.unwrap();
        let file = journal.file_of(id).path().to_owned();
        let synced = std::fs::read(&file).unwrap();
        let next = encode(id, &[usage_row("größer", 1)], &[], &[]).unwrap();
        drop(journal.take_lock());

        // The count of the last line's bytes that reached the disk.
        for cut in 0..=next.len() {
            let mut bytes = synced.clone();
            bytes.extend_from_slice(&next.as_bytes()[..cut]);
            std::fs::write(&file, bytes).unwrap();
            let read = read_all(&spool.0, None);
            assert_eq!(read.len(), 1, "cut after {cut} bytes");
            let rows = if cut == next.len() { 2 } else { 1 };
            assert_eq!(read[0].id, id);
            assert_eq!(read[0].rows.len(), rows, "cut after {cut} bytes");
            assert_eq!(read[0].rows[0], usage_row("a", 3), "cut after {cut} bytes");
        }

        // A broken line with others after it says the file is damaged, so it is kept as it is.
        let mut bytes = b"{\"version\":1\n".to_vec();
        bytes.extend_from_slice(&synced);
        std::fs::write(&file, &bytes).unwrap();
        assert!(read_all(&spool.0, None).is_empty());
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }

    #[test]
    fn a_failed_append_leaves_no_half_line_for_the_next_one() {
        let folder = Folder::new();
        let path = folder.0.join("write.jsonl");
        let mut file = std::fs::File::options()
            .create(true)
            .append(true)
            .open(&path)
            .unwrap();
        whole(&mut file, |f| f.write_all(b"one\n")).unwrap();
        let full = whole(&mut file, |f| {
            f.write_all(b"tw")?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert!(full.is_err());
        whole(&mut file, |f| f.write_all(b"three\n")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\nthree\n");
    }

    #[test]
    fn an_empty_journal_of_a_gateway_that_is_gone_is_removed() {
        let spool = Folder::new();
        let gone = Journal::open(&spool.0).unwrap();
        drop(gone.take_lock());
        assert!(read_all(&spool.0, None).is_empty());
        assert!(!gone.dir().exists());
    }
}

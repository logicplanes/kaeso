use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use kaeso_store::clickhouse::clients::{ClientSeen, client_seen};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::model_api::client_session::{ClientSession, Workspace};
use crate::model_api::hooks::{Outcome, Source};

pub mod publish;

// Each request takes one shard's lock twice, to come and to go; the consoles that watch take each
// briefly a few times a second. Enough shards that the two never wait on each other.
const SHARDS: usize = 64;
// While a console watches, an ended request stays known this long, so it still learns how the
// request ended a moment later, also through Valkey from another gateway.
const ENDED_FOR: Duration = Duration::from_secs(10);
const ENDED_PER_SHARD: usize = 128;
/// Consoles one gateway streams running requests to at once.
pub const MAX_WATCHERS: usize = 256;

const NONE: u64 = u64::MAX;

/// What a running request is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = RunningPhase)]
pub enum Phase {
    /// Kaeso reads the request and chooses where it goes.
    Starting,
    /// Sent to the provider, which hasn't answered yet.
    Waiting,
    /// Sent again to the same model after a try that failed.
    Retrying,
    /// Sent to a later step of the alias's route after a step failed.
    FallingBack,
    /// The reply streams to the app.
    Streaming,
    /// The model streams its reasoning.
    Thinking,
    /// The model streams a tool call's arguments.
    ToolCall,
}

impl Phase {
    const ALL: [Phase; 7] = [
        Phase::Starting,
        Phase::Waiting,
        Phase::Retrying,
        Phase::FallingBack,
        Phase::Streaming,
        Phase::Thinking,
        Phase::ToolCall,
    ];

    fn of(n: u8) -> Phase {
        Phase::ALL
            .get(usize::from(n))
            .copied()
            .unwrap_or(Phase::Starting)
    }

    fn streams(self) -> bool {
        matches!(self, Phase::Streaming | Phase::Thinking | Phase::ToolCall)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Facts {
    endpoint: &'static str,
    ingress: &'static str,
    egress: Option<&'static str>,
    requested_model: Option<String>,
    model: Option<String>,
    provider: Option<String>,
    alias: Option<String>,
    stream: bool,
    tags: Vec<String>,
    client_session: Option<Box<ClientSession>>,
    workspace: Option<Box<Workspace>>,
}

impl Facts {
    fn of(o: &Outcome) -> Facts {
        Facts {
            endpoint: crate::services::logs::endpoint(o),
            ingress: o.ingress.as_str(),
            egress: o.egress.map(|d| d.as_str()),
            requested_model: o.requested_model.clone(),
            model: o.model_id.clone(),
            provider: o
                .custom_provider
                .clone()
                .or_else(|| o.provider.map(str::to_owned)),
            alias: o.alias.clone(),
            stream: o.stream,
            tags: o.tags.clone(),
            client_session: o.client_session.clone(),
            workspace: o.workspace.clone(),
        }
    }
}

#[derive(Debug)]
struct Entry {
    id: Uuid,
    org: Uuid,
    project: Uuid,
    key: Option<Uuid>,
    user: Option<Uuid>,
    service_account: Option<Uuid>,
    source: Source,
    user_agent: Option<Box<str>>,
    client: OnceLock<ClientSeen>,
    started_at: OffsetDateTime,
    started: Instant,
    facts: Mutex<Facts>,
    phase: AtomicU8,
    tries: AtomicU8,
    first_output_ms: AtomicU64,
    input_tokens: AtomicU64,
    output_tokens: AtomicU64,
    status: AtomicU16,
    duration_ms: AtomicU64,
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX - 1)
}

fn known(n: u64) -> Option<u64> {
    (n != NONE).then_some(n)
}

impl Entry {
    fn facts(&self) -> MutexGuard<'_, Facts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ended_at(&self) -> Option<Instant> {
        let ms = known(self.duration_ms.load(Ordering::Relaxed))?;
        Some(self.started + Duration::from_millis(ms))
    }

    fn snap(&self, now: Instant) -> Snap {
        let facts = self.facts().clone();
        // Named when a console first looks, so a request nobody watches doesn't wait for it.
        let client = self.client.get_or_init(|| {
            client_seen(
                self.user_agent.as_deref().unwrap_or_default(),
                self.source.as_str(),
            )
        });
        let status = self.status.load(Ordering::Relaxed);
        let duration = known(self.duration_ms.load(Ordering::Relaxed));
        Snap {
            id: self.id,
            org: self.org,
            project: self.project,
            started_at: self.started_at,
            elapsed_ms: duration
                .unwrap_or_else(|| millis(now.saturating_duration_since(self.started))),
            phase: Phase::of(self.phase.load(Ordering::Relaxed)),
            tries: self.tries.load(Ordering::Relaxed),
            key: self.key,
            user: self.user,
            service_account: self.service_account,
            source: self.source.as_str().to_owned(),
            client: client.id.to_owned(),
            client_name: client.name.clone(),
            client_version: client.version.clone(),
            endpoint: facts.endpoint.to_owned(),
            ingress: facts.ingress.to_owned(),
            egress: facts.egress.map(str::to_owned),
            requested_model: facts.requested_model,
            model: facts.model,
            provider: facts.provider,
            alias: facts.alias,
            stream: facts.stream,
            tags: facts.tags,
            client_session: facts.client_session.map(|c| *c),
            workspace: facts.workspace.map(|w| *w),
            first_output_ms: known(self.first_output_ms.load(Ordering::Relaxed)),
            input_tokens: known(self.input_tokens.load(Ordering::Relaxed)),
            output_tokens: self.output_tokens.load(Ordering::Relaxed),
            status: (status != 0).then_some(status),
            duration_ms: duration,
        }
    }
}

/// A running or just ended request as a console sees it, from this gateway or from another one
/// through Valkey.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snap {
    pub id: Uuid,
    pub org: Uuid,
    pub project: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    pub elapsed_ms: u64,
    pub phase: Phase,
    pub tries: u8,
    pub key: Option<Uuid>,
    pub user: Option<Uuid>,
    pub service_account: Option<Uuid>,
    pub source: String,
    pub client: String,
    /// Left out by gateways of versions before it, which other replicas may still run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_name: Option<String>,
    /// Left out by gateways of versions before it, which other replicas may still run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_version: Option<String>,
    pub endpoint: String,
    pub ingress: String,
    pub egress: Option<String>,
    pub requested_model: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub alias: Option<String>,
    pub stream: bool,
    pub tags: Vec<String>,
    /// Left out by gateways of versions before it, which other replicas may still run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_session: Option<ClientSession>,
    /// Left out by gateways of versions before it, which other replicas may still run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Workspace>,
    pub first_output_ms: Option<u64>,
    pub input_tokens: Option<u64>,
    pub output_tokens: u64,
    pub status: Option<u16>,
    pub duration_ms: Option<u64>,
}

impl Snap {
    pub fn ended(&self) -> bool {
        self.status.is_some()
    }

    /// Everything a console redraws a row for; the output tokens alone go out as progress.
    pub fn look(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            self.phase,
            self.tries,
            &self.endpoint,
            &self.egress,
            &self.requested_model,
            &self.model,
            &self.provider,
            &self.alias,
            self.stream,
            self.first_output_ms,
            self.input_tokens,
        )
            .hash(&mut h);
        h.finish()
    }
}

#[derive(Debug, Default)]
struct Held {
    live: HashMap<Uuid, Arc<Entry>>,
    ended: VecDeque<Arc<Entry>>,
}

#[derive(Debug, Default)]
struct Shard(Mutex<Held>);

impl Shard {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug)]
struct Registry {
    shards: [Shard; SHARDS],
    watchers: AtomicUsize,
    watched_elsewhere: AtomicBool,
}

impl Registry {
    /// Ended requests are kept only for a console that watches, here or on another gateway;
    /// otherwise every request would leave its record behind for nobody.
    fn keeps_ended(&self) -> bool {
        self.watchers.load(Ordering::Relaxed) > 0 || self.watched_elsewhere.load(Ordering::Relaxed)
    }
}

impl Registry {
    fn shard(&self, id: Uuid) -> &Shard {
        let (_, low) = id.as_u64_pair();
        let at = usize::try_from(low % SHARDS as u64).unwrap_or(0);
        let [first, ..] = &self.shards;
        self.shards.get(at).unwrap_or(first)
    }
}

/// The requests this gateway is serving now, kept for the consoles that watch them. A request
/// adds itself when it arrives and leaves when its `Live` is dropped, on every way out: a reply,
/// an error, an app that hung up, a shutdown or a panic.
#[derive(Clone, Debug)]
pub struct Running {
    registry: Arc<Registry>,
    replica: Uuid,
    closing: CancellationToken,
}

impl Default for Running {
    fn default() -> Self {
        Running {
            registry: Arc::new(Registry {
                shards: std::array::from_fn(|_| Shard::default()),
                watchers: AtomicUsize::new(0),
                watched_elsewhere: AtomicBool::new(false),
            }),
            replica: Uuid::new_v4(),
            closing: CancellationToken::new(),
        }
    }
}

/// A console watching running requests; it counts against [`MAX_WATCHERS`] until dropped.
#[derive(Debug)]
pub struct Watcher(Arc<Registry>);

impl Drop for Watcher {
    fn drop(&mut self) {
        self.0.watchers.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Running {
    /// This gateway's own name among the gateways of one install, new at every start.
    pub fn replica(&self) -> Uuid {
        self.replica
    }

    /// Cancelled when the gateway starts to shut down, so the streams to consoles end at once
    /// instead of holding the shutdown for its whole grace period.
    pub fn closing(&self) -> CancellationToken {
        self.closing.clone()
    }

    /// Whether a console on another gateway watches a project with requests here, as Valkey said
    /// last.
    pub fn watched_elsewhere(&self, watched: bool) {
        self.registry
            .watched_elsewhere
            .store(watched, Ordering::Relaxed);
    }

    pub fn watch(&self) -> Option<Watcher> {
        let r = &self.registry;
        r.watchers
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < MAX_WATCHERS).then_some(n + 1)
            })
            .ok()
            .map(|_| Watcher(r.clone()))
    }

    /// Adds a request when it arrives; one without a caller (refused before its key was read)
    /// belongs to no project and isn't shown.
    pub fn start(&self, o: &Outcome, started: Instant) -> Option<Live> {
        let caller = o.caller.as_ref()?;
        let entry = Arc::new(Entry {
            id: o.request_id.uuid(),
            org: caller.org_id,
            project: caller.project_id,
            key: caller.key_id,
            user: caller.user_id,
            service_account: caller.service_account_id,
            source: o.source,
            user_agent: o.user_agent.as_deref().map(Box::from),
            client: OnceLock::new(),
            started_at: o.started_at,
            started,
            facts: Mutex::new(Facts::of(o)),
            phase: AtomicU8::new(Phase::Starting as u8),
            tries: AtomicU8::new(0),
            first_output_ms: AtomicU64::new(NONE),
            input_tokens: AtomicU64::new(NONE),
            output_tokens: AtomicU64::new(0),
            status: AtomicU16::new(0),
            duration_ms: AtomicU64::new(NONE),
        });
        self.registry
            .shard(entry.id)
            .lock()
            .live
            .insert(entry.id, entry.clone());
        Some(Live {
            registry: self.registry.clone(),
            entry,
        })
    }

    /// The running and recently ended requests of one project, newest first.
    pub fn project(&self, org: Uuid, project: Uuid, now: Instant) -> Vec<Snap> {
        let mut found = Vec::new();
        for shard in &self.registry.shards {
            let mut held = shard.lock();
            prune(&mut held.ended, now);
            found.extend(
                held.live
                    .values()
                    .chain(&held.ended)
                    .filter(|e| e.project == project && e.org == org)
                    .cloned(),
            );
        }
        let mut snaps: Vec<Snap> = found.iter().map(|e| e.snap(now)).collect();
        snaps.sort_by(|a, b| b.started_at.cmp(&a.started_at).then(b.id.cmp(&a.id)));
        snaps
    }

    /// The projects with a running or recently ended request on this gateway.
    pub fn projects(&self, now: Instant) -> HashSet<(Uuid, Uuid)> {
        let mut found = HashSet::new();
        for shard in &self.registry.shards {
            let mut held = shard.lock();
            prune(&mut held.ended, now);
            found.extend(
                held.live
                    .values()
                    .chain(&held.ended)
                    .map(|e| (e.org, e.project)),
            );
        }
        found
    }

    pub fn is_empty(&self) -> bool {
        self.registry
            .shards
            .iter()
            .all(|s| s.lock().live.is_empty())
    }
}

fn prune(ended: &mut VecDeque<Arc<Entry>>, now: Instant) {
    while ended.len() > ENDED_PER_SHARD
        || ended
            .front()
            .and_then(|e| e.ended_at())
            .is_some_and(|at| now.saturating_duration_since(at) > ENDED_FOR)
    {
        ended.pop_front();
    }
}

/// A request in the registry; dropping it takes the request out. Its updates are single atomic
/// stores, so a stream's progress costs no lock and no allocation.
#[derive(Debug)]
pub struct Live {
    registry: Arc<Registry>,
    entry: Arc<Entry>,
}

impl Live {
    /// Takes what the request has become known as: its model, provider, alias and format.
    pub fn learn(&self, o: &Outcome) {
        *self.entry.facts() = Facts::of(o);
    }

    /// The request goes to a provider, for the first time or after a try that failed.
    pub fn sending(&self, o: &Outcome, phase: Phase, input_tokens: u64) {
        self.learn(o);
        let e = &self.entry;
        e.tries.fetch_add(1, Ordering::Relaxed);
        e.first_output_ms.store(NONE, Ordering::Relaxed);
        e.output_tokens.store(0, Ordering::Relaxed);
        e.input_tokens.store(input_tokens, Ordering::Relaxed);
        e.phase.store(phase as u8, Ordering::Relaxed);
    }

    /// The provider's stream has its first output.
    pub fn first_output(&self, at: Instant) {
        let e = &self.entry;
        let ms = millis(at.saturating_duration_since(e.started));
        e.first_output_ms.store(ms, Ordering::Relaxed);
        e.phase.store(Phase::Streaming as u8, Ordering::Relaxed);
    }

    pub fn phase(&self, phase: Phase) {
        self.entry.phase.store(phase as u8, Ordering::Relaxed);
    }

    pub fn streaming(&self, phase: Phase) {
        if phase.streams() {
            self.phase(phase);
        }
    }

    pub fn output_tokens(&self, tokens: u64) {
        self.entry.output_tokens.store(tokens, Ordering::Relaxed);
    }

    /// The request ended with this status; it leaves the registry now.
    pub fn end(self, status: u16) {
        self.entry.status.store(status, Ordering::Relaxed);
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let e = &self.entry;
        let now = Instant::now();
        e.duration_ms.store(
            millis(now.saturating_duration_since(e.started)),
            Ordering::Relaxed,
        );
        // Whatever left without saying how it ended was let go by the app.
        let _ = e
            .status
            .compare_exchange(0, 499, Ordering::Relaxed, Ordering::Relaxed);
        let keep = self.registry.keeps_ended();
        let mut held = self.registry.shard(e.id).lock();
        held.live.remove(&e.id);
        prune(&mut held.ended, now);
        if keep {
            held.ended.push_back(e.clone());
        }
    }
}

#[cfg(test)]
mod tests;

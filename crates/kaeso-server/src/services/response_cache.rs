use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, header};
use kaeso_codecs::EncodedRequest;
use kaeso_crypto::{MacKey, Sealed};
use kaeso_kpp::{DialectId, Reply, RequestKind, Usage};
use kaeso_store::StoreError;
use kaeso_store::pg::response_cache::{self as store, CacheSettings};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::cache::hex;
use crate::reads::PgReads;
use crate::state::{AppState, CoreState};

pub const HEADER: &str = "kaeso-cache";

// Bump when `Stored` changes shape: older entries are then never looked up and expire by TTL.
const ENTRY_VERSION: &str = "v2";

const MEMORY_EVERY: Duration = Duration::from_secs(10);

const CLEAR_BATCH: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Hit,
    Miss,
    Bypass,
}

impl Verdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Verdict::Hit => "hit",
            Verdict::Miss => "miss",
            Verdict::Bypass => "bypass",
        }
    }

    pub fn header(self) -> HeaderValue {
        HeaderValue::from_static(self.as_str())
    }
}

/// What the app's `Cache-Control` asks of the cache, of RFC 9111's request directives
/// (section 5.2.1): `no-store`, `no-cache`, `max-age` and `only-if-cached`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Directive {
    pub read: bool,
    pub write: bool,
    /// The oldest stored reply the app takes; an older one counts as a miss and is replaced.
    pub max_age: Option<Duration>,
    /// Answer from the cache or not at all: the provider is never called.
    pub only_if_cached: bool,
}

pub fn directive(headers: &HeaderMap) -> Directive {
    let mut d = Directive {
        read: true,
        write: true,
        max_age: None,
        only_if_cached: false,
    };
    for value in headers.get_all(header::CACHE_CONTROL) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        for token in value.split(',') {
            let mut parts = token.splitn(2, '=');
            let name = parts.next().unwrap_or_default().trim();
            if name.eq_ignore_ascii_case("no-store") {
                d.read = false;
                d.write = false;
            } else if name.eq_ignore_ascii_case("no-cache") {
                d.read = false;
            } else if name.eq_ignore_ascii_case("only-if-cached") {
                d.only_if_cached = true;
            } else if name.eq_ignore_ascii_case("max-age")
                // A malformed value is ignored, as RFC 9111 lets a cache do.
                && let Some(seconds) = parts
                    .next()
                    .map(|v| v.trim().trim_matches('"'))
                    .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                    .map(|v| v.parse::<u64>().unwrap_or(u64::MAX))
            {
                let age = Duration::from_secs(seconds);
                d.max_age = Some(d.max_age.map_or(age, |m| m.min(age)));
            }
        }
    }
    // `max-age=0` takes no stored reply, as `no-cache`.
    if d.max_age == Some(Duration::ZERO) {
        d.read = false;
    }
    d
}

impl Directive {
    /// Whether a stored reply this old may answer.
    pub fn takes(&self, age: Duration) -> bool {
        self.read && self.max_age.is_none_or(|most| age <= most)
    }
}

#[derive(Debug)]
pub struct Shared {
    mac: MacKey,
    room: AtomicBool,
}

impl Shared {
    pub fn new(keyring: &kaeso_crypto::KeyRing) -> Shared {
        Shared {
            mac: MacKey::derive(keyring, "response-cache"),
            room: AtomicBool::new(true),
        }
    }

    pub fn has_room(&self) -> bool {
        self.room.load(Ordering::Acquire)
    }

    pub fn set_room(&self, room: bool) {
        self.room.store(room, Ordering::Release);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cached {
    org_allows: bool,
    enabled: bool,
    ttl_seconds: i32,
    generation: i64,
    #[serde(default)]
    stores_responses: bool,
    usage_cost: bool,
    currency: String,
    #[serde(default = "default_search_cap")]
    search_cap: i16,
}

// What a project's searches are capped at until its settings are read again after an upgrade.
const fn default_search_cap() -> i16 {
    5
}

impl From<CacheSettings> for Cached {
    fn from(s: CacheSettings) -> Self {
        Cached {
            org_allows: s.org_allows,
            enabled: s.enabled,
            ttl_seconds: s.ttl_seconds,
            generation: s.generation,
            stores_responses: s.stores_responses,
            usage_cost: s.usage_cost,
            currency: s.currency,
            search_cap: s.search_cap,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub ttl: Duration,
    pub generation: i64,
}

/// Whether the organization allows and the project turned on responses kept at providers.
pub async fn stores_responses(state: &CoreState, project: Uuid) -> bool {
    settings_of(state, project).await.stores_responses()
}

/// A project's response settings, read once for every step of a request.
#[derive(Clone, Debug, Default)]
pub struct Settings(Option<Arc<Cached>>);

impl Settings {
    pub fn active(&self, state: &AppState) -> Option<Active> {
        let c = self
            .0
            .as_ref()
            .filter(|_| state.config.response_cache.enabled)?;
        (c.org_allows && c.enabled).then(|| Active {
            ttl: Duration::from_secs(u64::try_from(c.ttl_seconds).unwrap_or(0)),
            generation: c.generation,
        })
    }

    pub fn stores_responses(&self) -> bool {
        self.0.as_ref().is_some_and(|c| c.stores_responses)
    }

    /// The searches Kaeso caps a web search the app left uncapped at when a spend budget applies;
    /// `None` when the project sets no cap, so such a search is refused.
    pub fn search_cap(&self) -> Option<u64> {
        self.0
            .as_ref()
            .and_then(|c| u64::try_from(c.search_cap).ok())
            .filter(|n| *n > 0)
    }

    /// The currency the project's organization counts in, when the project's replies say their
    /// cost in the usage object.
    pub fn usage_cost_currency(&self) -> Option<&str> {
        self.0
            .as_ref()
            .filter(|c| c.usage_cost)
            .map(|c| c.currency.as_str())
    }
}

pub async fn settings_of(state: &CoreState, project: Uuid) -> Settings {
    Settings(settings(state, project).await)
}

async fn settings(state: &CoreState, project: Uuid) -> Option<Arc<Cached>> {
    match state.reads.response_settings(project).await {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(error = %e, "cannot load the project's response settings; the request skips the cache and keeps no response");
            None
        }
    }
}

impl PgReads {
    pub(crate) async fn read_response_settings(
        &self,
        project: Uuid,
    ) -> Result<Option<Arc<Cached>>, StoreError> {
        let pg = self.pg.clone();
        self.caches
            .response_cache
            .get_or_refresh(&project.to_string(), move || async move {
                store::settings(&pg, project)
                    .await
                    .map(|s| s.map(Cached::from))
            })
            .await
    }
}

pub async fn forget(state: &AppState, project: Uuid) {
    state
        .caches
        .response_cache
        .invalidate(&project.to_string())
        .await;
}

pub struct Request<'a> {
    pub org: Uuid,
    pub project: Uuid,
    pub kind: RequestKind,
    pub dialect: DialectId,
    pub provider: &'a str,
    pub entry: Uuid,
    pub model: &'a str,
    pub encoded: &'a EncodedRequest,
    pub cut: Option<&'a str>,
}

pub fn cacheable(kind: RequestKind, stream: bool) -> bool {
    !stream
        && matches!(
            kind,
            RequestKind::Generate | RequestKind::Embed | RequestKind::Decide | RequestKind::Rerank
        )
}

fn kind_name(kind: RequestKind) -> &'static str {
    match kind {
        RequestKind::Generate => "generate",
        RequestKind::Embed => "embed",
        RequestKind::CountTokens => "count_tokens",
        RequestKind::Decide => "decide",
        RequestKind::Rerank => "rerank",
        _ => "other",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    key: String,
    ttl: Duration,
}

fn prefix(state: &AppState, project: Uuid) -> String {
    state.valkey.key(&format!("rc:{ENTRY_VERSION}:{project}:"))
}

pub fn slot(state: &AppState, active: Active, r: &Request<'_>) -> Slot {
    let mut headers: Vec<(String, &str)> = r
        .encoded
        .headers
        .iter()
        .map(|(n, v)| (n.to_ascii_lowercase(), v))
        .collect();
    headers.sort_unstable();
    let headers = headers
        .iter()
        .map(|(n, v)| format!("{n}:{v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let generation = active.generation.to_be_bytes();
    let mut parts: Vec<&[u8]> = vec![
        r.org.as_bytes(),
        r.project.as_bytes(),
        &generation,
        kind_name(r.kind).as_bytes(),
        r.dialect.as_str().as_bytes(),
        r.provider.as_bytes(),
        r.entry.as_bytes(),
        r.model.as_bytes(),
        r.encoded.method.as_bytes(),
        r.encoded.path.as_bytes(),
        headers.as_bytes(),
        &r.encoded.body,
    ];
    if let Some(cut) = r.cut {
        parts.push(cut.as_bytes());
    }
    let tag = state.response_cache.mac.tag(&parts);
    Slot {
        key: format!(
            "{}{}:{}",
            prefix(state, r.project),
            active.generation,
            hex(&tag)
        ),
        ttl: active.ttl,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    pub reply: Reply,
    pub usage: Usage,
    pub usage_estimated: bool,
    pub stored_at_ms: i64,
}

impl Stored {
    pub fn age(&self, now: time::OffsetDateTime) -> Duration {
        let now_ms = i64::try_from(now.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX);
        Duration::from_millis(u64::try_from(now_ms.saturating_sub(self.stored_at_ms)).unwrap_or(0))
    }
}

pub fn unix_ms(at: time::OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

fn count_write(outcome: &'static str) {
    metrics::counter!(crate::metrics::RESPONSE_CACHE_WRITES, "outcome" => outcome).increment(1);
}

pub fn count_lookup(verdict: Verdict) {
    metrics::counter!(crate::metrics::RESPONSE_CACHE_LOOKUPS, "result" => verdict.as_str())
        .increment(1);
}

pub async fn get(state: &AppState, slot: &Slot) -> Option<Stored> {
    let mut conn = state.valkey.bulk();
    let fields: HashMap<String, Vec<u8>> = match redis::cmd("HGETALL")
        .arg(&slot.key)
        .query_async(&mut conn)
        .await
    {
        Ok(f) => f,
        Err(e) => {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "response_cache_get")
                .increment(1);
            tracing::warn!(error = %e, "cannot look up the response cache; the request goes to the provider");
            return None;
        }
    };
    if fields.is_empty() {
        return None;
    }
    let size = fields.values().map(Vec::len).sum();
    let stored = crate::model_api::pipeline::in_place(size, || open(state, slot, fields));
    if stored.is_none() {
        tracing::warn!("a response cache entry cannot be read; the request goes to the provider");
    }
    stored
}

fn open(state: &AppState, slot: &Slot, mut fields: HashMap<String, Vec<u8>>) -> Option<Stored> {
    let sealed = Sealed {
        key_id: String::from_utf8(fields.remove("kid")?).ok()?,
        nonce: fields.remove("nonce")?,
        wrapped_key: fields.remove("wrapped")?,
        ciphertext: fields.remove("ct")?,
    };
    let plain = kaeso_crypto::open(&state.keyring, &sealed, slot.key.as_bytes()).ok()?;
    serde_json::from_slice(secrecy::ExposeSecret::expose_secret(&plain)).ok()
}

pub fn put(state: &AppState, slot: Slot, stored: Stored) {
    if !state.response_cache.has_room() {
        count_write("full");
        return;
    }
    let task = state.clone();
    state.in_flight.finish(async move {
        let outcome = write(&task, &slot, &stored).await;
        count_write(outcome);
    });
}

async fn write(state: &AppState, slot: &Slot, stored: &Stored) -> &'static str {
    let Ok(plain) = serde_json::to_vec(stored) else {
        return "failed";
    };
    if plain.len() > state.config.response_cache.max_entry_size.as_usize() {
        return "too_large";
    }
    let sealed = match kaeso_crypto::seal(&state.keyring, &plain, slot.key.as_bytes()) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!(error = %e, "cannot encrypt a reply for the response cache");
            return "failed";
        }
    };
    let ttl = u64::try_from(slot.ttl.as_millis()).unwrap_or(u64::MAX);
    let mut pipe = redis::pipe();
    pipe.atomic()
        .cmd("HSET")
        .arg(&slot.key)
        .arg("kid")
        .arg(sealed.key_id.as_bytes())
        .arg("nonce")
        .arg(sealed.nonce)
        .arg("wrapped")
        .arg(sealed.wrapped_key)
        .arg("ct")
        .arg(sealed.ciphertext)
        .ignore()
        .cmd("PEXPIRE")
        .arg(&slot.key)
        .arg(ttl)
        .ignore();
    let mut conn = state.valkey.bulk();
    let done: Result<(), _> = pipe.query_async(&mut conn).await;
    match done {
        Ok(()) => "stored",
        Err(e) => {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "response_cache_put")
                .increment(1);
            tracing::warn!(error = %e, "cannot store a reply in the response cache");
            "failed"
        }
    }
}

pub fn sweep(state: &AppState, retired: Vec<(Uuid, i64)>) {
    let task = state.clone();
    tokio::spawn(async move {
        for (project, generation) in retired {
            if let Err(e) = remove_retired(&task, project, generation).await {
                metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "response_cache_clear")
                    .increment(1);
                tracing::warn!(error = %e, "cannot remove cleared response cache entries; they expire with their TTL");
            }
        }
    });
}

pub async fn remove_retired(
    state: &AppState,
    project: Uuid,
    generation: i64,
) -> Result<(), redis::RedisError> {
    let prefix = prefix(state, project);
    let pattern = format!("{}*", glob_escape(&prefix));
    let mut conn = state.valkey.bulk();
    let mut cursor: u64 = 0;
    loop {
        let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(&pattern)
            .arg("COUNT")
            .arg(CLEAR_BATCH)
            .query_async(&mut conn)
            .await?;
        let keys: Vec<String> = keys
            .into_iter()
            .filter(|key| retired(key, &prefix, generation))
            .collect();
        if !keys.is_empty() {
            let _: i64 = redis::cmd("UNLINK")
                .arg(&keys)
                .query_async(&mut conn)
                .await?;
        }
        if next == 0 {
            return Ok(());
        }
        cursor = next;
    }
}

fn retired(key: &str, prefix: &str, current: i64) -> bool {
    key.strip_prefix(prefix)
        .and_then(|rest| rest.split_once(':'))
        .and_then(|(generation, _)| generation.parse::<i64>().ok())
        .is_none_or(|generation| generation < current)
}

fn glob_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub used: u64,
    pub max: u64,
}

pub fn memory(info: &str) -> Memory {
    let mut m = Memory::default();
    for line in info.lines() {
        let Some((name, value)) = line.trim().split_once(':') else {
            continue;
        };
        let Ok(n) = value.trim().parse::<u64>() else {
            continue;
        };
        match name {
            "used_memory" => m.used = n,
            "maxmemory" => m.max = n,
            _ => {}
        }
    }
    m
}

pub fn has_room(m: Memory, share: u8) -> bool {
    m.max == 0 || u128::from(m.used) * 100 < u128::from(m.max) * u128::from(share)
}

pub async fn check_memory(state: &AppState) {
    match state.valkey.memory_info().await {
        Ok(info) => {
            let room = has_room(memory(&info), state.config.response_cache.memory_share);
            if room != state.response_cache.has_room() {
                if room {
                    tracing::info!("Valkey has room again; the response cache stores new replies");
                } else {
                    tracing::warn!(
                        "Valkey memory passed response_cache.memory_share; the response cache stops storing new replies"
                    );
                }
            }
            state.response_cache.set_room(room);
        }
        Err(e) => {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "response_cache_memory")
                .increment(1);
            tracing::warn!(error = %e, "cannot read Valkey's memory use for the response cache");
        }
    }
}

pub fn spawn_memory_watch(state: AppState, shutdown: CancellationToken) {
    if !state.config.response_cache.enabled {
        return;
    }
    tokio::spawn(async move {
        loop {
            check_memory(&state).await;
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(MEMORY_EVERY) => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append(header::CACHE_CONTROL, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn cache_control_chooses_whether_the_cache_is_read_and_written() {
        let both = Directive {
            read: true,
            write: true,
            max_age: None,
            only_if_cached: false,
        };
        assert_eq!(directive(&HeaderMap::new()), both);
        assert_eq!(directive(&headers(&["max-age=soon", "max-age="])), both);
        assert_eq!(
            directive(&headers(&["no-cache"])),
            Directive {
                read: false,
                ..both
            }
        );
        let neither = Directive {
            read: false,
            write: false,
            ..both
        };
        assert_eq!(directive(&headers(&["No-Store"])), neither);
        assert_eq!(
            directive(&headers(&["max-age=0, no-store"])),
            Directive {
                max_age: Some(Duration::ZERO),
                ..neither
            }
        );
        assert_eq!(directive(&headers(&["no-cache", "no-store"])), neither);
        assert_eq!(
            directive(&headers(&["Max-Age=60, only-if-cached", "max-age=\"120\""])),
            Directive {
                max_age: Some(Duration::from_secs(60)),
                only_if_cached: true,
                ..both
            },
            "the smallest max-age"
        );
        assert_eq!(
            directive(&headers(&["max-age=0"])),
            Directive {
                read: false,
                max_age: Some(Duration::ZERO),
                ..both
            },
            "as no-cache"
        );
    }

    #[test]
    fn max_age_takes_only_replies_as_young_as_it_says() {
        let fresh = directive(&headers(&["max-age=60"]));
        assert!(fresh.takes(Duration::from_secs(60)));
        assert!(!fresh.takes(Duration::from_secs(61)));
        assert!(directive(&HeaderMap::new()).takes(Duration::from_secs(86_400)));
        assert!(!directive(&headers(&["no-cache, max-age=60"])).takes(Duration::ZERO));
    }

    #[test]
    fn only_non_streamed_generations_embeddings_decisions_and_rerankings_are_cacheable() {
        assert!(cacheable(RequestKind::Generate, false));
        assert!(cacheable(RequestKind::Embed, false));
        assert!(cacheable(RequestKind::Decide, false));
        assert!(cacheable(RequestKind::Rerank, false));
        assert_eq!(kind_name(RequestKind::Rerank), "rerank");
        assert_eq!(kind_name(RequestKind::Decide), "decide");
        assert_ne!(
            kind_name(RequestKind::Decide),
            kind_name(RequestKind::Image)
        );
        assert!(!cacheable(RequestKind::Generate, true));
        assert!(!cacheable(RequestKind::CountTokens, false));
    }

    #[test]
    fn valkey_memory_is_read_from_info() {
        let info = "# Memory\r\nused_memory:1048576\r\nused_memory_human:1.00M\r\nmaxmemory:4194304\r\nmaxmemory_policy:noeviction\r\n";
        assert_eq!(
            memory(info),
            Memory {
                used: 1_048_576,
                max: 4_194_304
            }
        );
        assert_eq!(memory(""), Memory::default());
    }

    #[test]
    fn the_cache_stops_storing_above_its_share_of_maxmemory() {
        let at = |used| Memory { used, max: 1000 };
        assert!(has_room(at(499), 50));
        assert!(!has_room(at(500), 50));
        assert!(!has_room(at(2000), 90));
        assert!(has_room(Memory { used: 10, max: 0 }, 1));
        assert!(has_room(
            Memory {
                used: u64::MAX - 1,
                max: u64::MAX
            },
            100
        ));
    }

    #[test]
    fn a_sweep_removes_only_the_generations_before_the_current_one() {
        let prefix = "kaeso:rc:v2:p:";
        assert!(retired("kaeso:rc:v2:p:3:abc", prefix, 4));
        assert!(retired("kaeso:rc:v2:p:0:abc", prefix, 4));
        assert!(!retired("kaeso:rc:v2:p:4:abc", prefix, 4));
        assert!(!retired("kaeso:rc:v2:p:5:abc", prefix, 4));
        assert!(retired("kaeso:rc:v2:p:abc", prefix, 4));
        assert!(retired("kaeso:rc:v2:p:x:abc", prefix, 4));
    }

    #[test]
    fn glob_characters_in_the_prefix_match_only_themselves() {
        assert_eq!(glob_escape("kaeso:rc:"), "kaeso:rc:");
        assert_eq!(glob_escape("a*b?[c]\\"), "a\\*b\\?\\[c\\]\\\\");
    }

    #[test]
    fn an_entrys_age_counts_from_when_it_was_stored() {
        let at = time::macros::datetime!(2026-10-31 12:00:00 UTC);
        let stored = Stored {
            reply: Reply::Generate(kaeso_kpp::Response::new("id", "m", vec![])),
            usage: Usage::new(1, 1),
            usage_estimated: false,
            stored_at_ms: unix_ms(at),
        };
        assert_eq!(
            stored.age(at + time::Duration::seconds(42)),
            Duration::from_secs(42)
        );
        assert_eq!(stored.age(at - time::Duration::seconds(5)), Duration::ZERO);
    }
}

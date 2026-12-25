use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::io::Read as _;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, RwLock};
use std::time::Duration;

use kaeso_core::catalogue::Fields;
use kaeso_core::catalogue::prices::{self as project_prices_core, InForce, PriceVersion};
use kaeso_core::id::{CatalogueModelId, OrgId};
use kaeso_core::kpmr::{self, Catalogue, TrustedKey};
use kaeso_store::StoreError;
use kaeso_store::pg::{self, catalogue, locks};
use serde_json::json;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use url::Url;

use crate::config::KpmrInterval;
use crate::platform::audit::Action;
use crate::services::server_clock::ServerClock;
use crate::state::AppState;
use crate::telemetry::{shown, unsent};

pub const EMBEDDED_SOURCE: &str = "embedded";

const MAX_DOCUMENT: usize = 64 << 20;

const MAX_REDIRECTS: usize = 3;

const ACCEPT_ENCODING: &str = "br, gzip";

// KPMR answers 503 with `Retry-After` while it starts; a hint outside these bounds is either too
// eager to follow or no sooner than the error backoff.
const SOONEST_RETRY: Duration = Duration::from_secs(10);

const LATEST_RETRY: Duration = Duration::from_secs(3600);

const MAX_ERROR_DETAIL: usize = 200;

const MAX_ERROR_BODY: usize = 16 << 10;

// A build that adds a provider or a KPMR field gets a new format: data an older build stored
// is then completed from the built-in snapshot and fetched again, however new it is.
static FORMAT: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let model = kpmr::Model {
        modalities: Some(kpmr::Modalities::default()),
        limits: Some(kpmr::Limits::default()),
        pricing: Some(kpmr::Pricing::default()),
        capabilities: Some(kpmr::Capabilities::default()),
        reasoning: Some(kpmr::Reasoning::default()),
        gateway: Some(kpmr::Gateway::default()),
        decisions: Some(kpmr::Decisions::default()),
        ..kpmr::Model::default()
    };
    let providers = kaeso_core::provider::known_ids()
        .into_iter()
        .map(|id| {
            let provider = kpmr::Provider {
                id: id.to_string(),
                name: None,
                models: BTreeMap::from([(String::new(), model.clone())]),
                lines: BTreeMap::from([(String::new(), kpmr::Line::default())]),
            };
            (id.to_string(), provider)
        })
        .collect();
    let shape = serde_json::to_vec(&Catalogue {
        providers,
        ..Catalogue::default()
    })
    .unwrap_or_default();
    Sha256::digest(shape).to_vec()
});

fn in_this_format(format: Option<&[u8]>) -> bool {
    format == Some(FORMAT.as_slice())
}

static EMBEDDED_HASH: LazyLock<Vec<u8>> =
    LazyLock::new(|| Sha256::digest(kpmr::EMBEDDED.as_bytes()).to_vec());

#[derive(Clone, Debug)]
pub struct Loaded {
    pub snapshot: Arc<Catalogue>,
    pub fetched_at: OffsetDateTime,
    pub source: String,
    pub content_hash: Vec<u8>,
}

impl Loaded {
    // The stored row is this data when it says so: every load and apply keeps the hash, time
    // and source of what it stored, and a row in this format is loaded as it is stored.
    fn is_stored(&self, row: &catalogue::SyncState) -> bool {
        self.content_hash == row.content_hash
            && same_microsecond(self.fetched_at, row.fetched_at)
            && self.source == row.source_url
            && in_this_format(row.format.as_deref())
    }
}

// PostgreSQL keeps a time to the microsecond, and sqlx drops what is finer when it writes one.
fn same_microsecond(a: OffsetDateTime, b: OffsetDateTime) -> bool {
    a.unix_timestamp_nanos().div_euclid(1000) == b.unix_timestamp_nanos().div_euclid(1000)
}

#[derive(Debug)]
pub struct Kpmr {
    current: RwLock<Arc<Loaded>>,
    // When the attempt KPMR answered with `Retry-After` was made, and when to try again.
    retry_at: Mutex<Option<(OffsetDateTime, OffsetDateTime)>>,
}

impl Kpmr {
    pub fn embedded() -> Kpmr {
        let snapshot = kpmr::embedded().unwrap_or_else(|e| {
            tracing::error!(error = %e, "the built-in KPMR snapshot does not parse");
            Catalogue::default()
        });
        Kpmr::built_in(Arc::new(snapshot))
    }

    /// `snapshot` as the built-in one, with its hash and source: the tests change the model data
    /// a gateway starts from.
    pub fn built_in(snapshot: Arc<Catalogue>) -> Kpmr {
        Kpmr {
            current: RwLock::new(Arc::new(Loaded {
                fetched_at: embedded_fetched_at(&snapshot),
                snapshot,
                source: EMBEDDED_SOURCE.into(),
                content_hash: EMBEDDED_HASH.clone(),
            })),
            retry_at: Mutex::new(None),
        }
    }

    fn retry_at(&self) -> Option<(OffsetDateTime, OffsetDateTime)> {
        *self.retry_at.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_retry_at(&self, at: Option<(OffsetDateTime, OffsetDateTime)>) {
        *self.retry_at.lock().unwrap_or_else(PoisonError::into_inner) = at;
    }

    pub fn current(&self) -> Arc<Loaded> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn replace_source(&self, source: &str) {
        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        if current.source != source {
            let mut loaded = (**current).clone();
            loaded.source = source.to_owned();
            *current = Arc::new(loaded);
        }
    }

    fn replace(&self, loaded: Loaded) {
        crate::metrics::kpmr_fetched(loaded.fetched_at);
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(loaded);
    }
}

pub fn embedded_fetched_at(embedded: &Catalogue) -> OffsetDateTime {
    embedded.generated_at.unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

pub async fn init(state: &AppState) -> Result<(), StoreError> {
    let stored = catalogue::sync_state(&state.pg).await?;
    if let Some(at) = stored.as_ref().and_then(|row| row.last_attempt_at) {
        crate::metrics::kpmr_attempt(
            at,
            stored.as_ref().is_some_and(|row| row.last_error.is_some()),
        );
    }
    crate::metrics::kpmr_fetched(state.kpmr.current().fetched_at);
    // AppState starts from the built-in snapshot; parse it again only once something replaced it.
    let current = state.kpmr.current();
    let embedded = if current.source == EMBEDDED_SOURCE {
        current
    } else {
        Kpmr::embedded().current()
    };
    match stored {
        Some(row) if state.kpmr.current().is_stored(&row) => Ok(()),
        Some(row) if preferred_over_embedded(&row, embedded.fetched_at) => {
            if let Some(row) = catalogue::snapshot(&state.pg).await? {
                load_row(state, row).await;
            }
            Ok(())
        }
        _ => apply(
            state,
            Arc::clone(&embedded.snapshot),
            embedded.fetched_at,
            EMBEDDED_SOURCE,
            &EMBEDDED_HASH,
            None,
        )
        .await
        .map(|_| ()),
    }
}

fn preferred_over_embedded(row: &catalogue::SyncState, embedded: OffsetDateTime) -> bool {
    match row.fetched_at.cmp(&embedded) {
        Ordering::Greater => true,
        Ordering::Equal => in_this_format(row.format.as_deref()),
        Ordering::Less => false,
    }
}

// The catalogue is megabytes of JSON: parsing or writing it takes long enough to hold up the
// requests sharing a runtime thread, so it runs on the blocking pool.
async fn off_runtime<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, StoreError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| StoreError::Corrupt(format!("KPMR work stopped: {e}")))
}

async fn load_row(state: &AppState, row: catalogue::SnapshotRow) {
    let complete = in_this_format(row.format.as_deref());
    let data = row.data;
    let parsed = off_runtime(move || {
        serde_json::from_str::<Catalogue>(&data).map(|snapshot| {
            let mut snapshot = snapshot.without_withheld();
            if !complete {
                complete_from_embedded(&mut snapshot);
            }
            snapshot
        })
    })
    .await;
    match parsed {
        Ok(Ok(snapshot)) => state.kpmr.replace(Loaded {
            snapshot: Arc::new(snapshot),
            fetched_at: row.fetched_at,
            source: row.source_url,
            content_hash: row.content_hash,
        }),
        Ok(Err(e)) => {
            tracing::error!(error = %e, "the stored KPMR data does not parse; keeping the current data")
        }
        Err(e) => {
            tracing::error!(error = %e, "cannot load the stored KPMR data; keeping the current data")
        }
    }
}

fn complete_from_embedded(snapshot: &mut Catalogue) {
    let Ok(embedded) = kpmr::embedded() else {
        return;
    };
    if snapshot.provider_ids.is_empty() {
        snapshot.provider_ids = embedded.provider_ids;
    }
    for (id, provider) in embedded.providers {
        snapshot.providers.entry(id).or_insert(provider);
    }
}

// Every instance hears each apply, the one that applied it too: an instance that already holds
// the stored data keeps it instead of reading and parsing it again.
pub async fn reload(state: &AppState) -> Result<(), StoreError> {
    match catalogue::sync_state(&state.pg).await? {
        Some(row) if state.kpmr.current().is_stored(&row) => return Ok(()),
        None => return Ok(()),
        Some(_) => {}
    }
    if let Some(row) = catalogue::snapshot(&state.pg).await? {
        load_row(state, row).await;
    }
    Ok(())
}

pub fn spawn_reloader(state: &AppState) {
    let state = state.clone();
    let notify = state.caches.kpmr_changed.clone();
    tokio::spawn(async move {
        loop {
            notify.notified().await;
            if let Err(e) = reload(&state).await {
                tracing::warn!(error = %e, "cannot reload KPMR data");
            }
        }
    });
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub price_changes: usize,
    pub delisted: usize,
    pub relisted: usize,
}

pub async fn apply(
    state: &AppState,
    new: impl Into<Arc<Catalogue>>,
    fetched_at: OffsetDateTime,
    source: &str,
    hash: &[u8],
    etag: Option<&str>,
) -> Result<Applied, StoreError> {
    apply_keeping(
        state,
        new.into(),
        Vec::new(),
        fetched_at,
        source,
        hash,
        etag,
    )
    .await
}

async fn apply_keeping(
    state: &AppState,
    new: Arc<Catalogue>,
    skipped: Vec<String>,
    fetched_at: OffsetDateTime,
    source: &str,
    hash: &[u8],
    etag: Option<&str>,
) -> Result<Applied, StoreError> {
    let st = state.clone();
    let source = source.to_owned();
    let hash = hash.to_vec();
    let etag = etag.map(str::to_owned);
    let outcome = pg::with_advisory_lock(&state.pg, locks::KPMR, || async move {
        apply_locked(
            &st,
            new,
            &skipped,
            fetched_at,
            &source,
            &hash,
            etag.as_deref(),
        )
        .await
    })
    .await?;
    let (applied, loaded, projects) = outcome;
    state.kpmr.replace(loaded);
    for project in projects {
        crate::services::catalogue::forget(state, project).await;
    }
    if state
        .valkey
        .publish_invalidation("kpmr:reload")
        .await
        .is_err()
    {
        tracing::warn!(
            "cannot tell other instances about new KPMR data; they reload on their next resubscription"
        );
    }
    Ok(applied)
}

type ApplyOutcome = (Applied, Loaded, Vec<uuid::Uuid>);

// What is stored now, to compare the new data with: the loaded data when it is what is stored,
// so an apply parses no stored copy of what it already holds.
async fn stored_catalogue(state: &AppState) -> Result<(Arc<Catalogue>, bool), StoreError> {
    let Some(row) = catalogue::sync_state(&state.pg).await? else {
        return Ok((Arc::default(), true));
    };
    let loaded = state.kpmr.current();
    if loaded.is_stored(&row) {
        return Ok((Arc::clone(&loaded.snapshot), true));
    }
    let Some(row) = catalogue::snapshot(&state.pg).await? else {
        return Ok((Arc::default(), true));
    };
    let complete = in_this_format(row.format.as_deref());
    let data = row.data;
    let old = off_runtime(move || {
        serde_json::from_str::<Catalogue>(&data)
            .map(Catalogue::without_withheld)
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "the stored KPMR data does not parse; this update audits no price changes");
                Catalogue::default()
            })
    })
    .await?;
    Ok((Arc::new(old), complete))
}

async fn apply_locked(
    state: &AppState,
    mut new: Arc<Catalogue>,
    skipped: &[String],
    fetched_at: OffsetDateTime,
    source: &str,
    hash: &[u8],
    etag: Option<&str>,
) -> Result<ApplyOutcome, StoreError> {
    let (old, old_complete) = stored_catalogue(state).await?;
    if !skipped.is_empty() {
        keep_skipped(Arc::make_mut(&mut new), &old, skipped);
    }
    let now = state.clock.now();
    let mut applied = Applied::default();
    let mut projects = Vec::new();
    let mut tx = state.pg.begin().await?;
    for (pid, provider) in &new.providers {
        for (mid, model) in &provider.models {
            let Some(before) = old.model(pid, mid) else {
                continue;
            };
            let mut before = Fields::from_kpmr(before);
            let after = Fields::from_kpmr(model);
            // An older build stored no long-context prices, so finding them now is no price change.
            if !old_complete && before.price_tiers.is_none() {
                before.price_tiers.clone_from(&after.price_tiers);
            }
            let (b, a) = (prices(&before), prices(&after));
            if b == a {
                continue;
            }
            applied.price_changes += 1;
            let target = format!("{pid}/{mid}");
            audit(
                &mut tx,
                None,
                Action::KpmrPriceChange,
                ("model", target),
                b,
                a,
                now,
            )
            .await?;
            for entry in catalogue::of_model(&mut *tx, pid, mid).await? {
                let Ok(e) = entry.entry() else { continue };
                let (model, provider) =
                    project_prices(&mut tx, entry.project_id, &e.provider, &e.model_id, now)
                        .await?;
                let in_force = InForce {
                    model: model.as_ref(),
                    provider: provider.as_ref(),
                };
                let book = crate::services::exchange_rates::book(state);
                let to_usd = |p: Fields| match p.currency {
                    Some(_) => p.in_usd(&book),
                    None => p,
                };
                let was = project_prices_core::apply(
                    e.overrides.clone().over_kpmr(before.clone()),
                    in_force,
                    to_usd,
                )
                .0;
                let is = project_prices_core::apply(
                    e.overrides.clone().over_kpmr(after.clone()),
                    in_force,
                    to_usd,
                )
                .0;
                if prices(&was) != prices(&is) {
                    audit(
                        &mut tx,
                        Some(OrgId::from_uuid(entry.org_id)),
                        Action::CatalogueModelPriceChange,
                        (
                            "catalogue_model",
                            CatalogueModelId::from_uuid(entry.id).to_string(),
                        ),
                        prices(&was),
                        prices(&is),
                        now,
                    )
                    .await?;
                }
            }
        }
    }
    for (provider, model, delisted) in catalogue::listed_models(&mut *tx).await? {
        if !new.providers.contains_key(&provider) {
            continue;
        }
        let present = new.model(&provider, &model).is_some();
        if !delisted && !present {
            let last = old
                .model(&provider, &model)
                .and_then(|m| serde_json::to_value(m).ok())
                .unwrap_or(serde_json::Value::Null);
            let affected =
                catalogue::mark_delisted(&mut *tx, &provider, &model, now, &last).await?;
            if !affected.is_empty() {
                applied.delisted += 1;
                audit(
                    &mut tx,
                    None,
                    Action::KpmrModelDelisted,
                    ("model", format!("{provider}/{model}")),
                    None,
                    None,
                    now,
                )
                .await?;
            }
            projects.extend(affected);
        } else if delisted && present {
            let affected = catalogue::mark_listed(&mut *tx, &provider, &model).await?;
            applied.relisted += usize::from(!affected.is_empty());
            projects.extend(affected);
        }
    }
    drop(old);
    let written = Arc::clone(&new);
    let data = off_runtime(move || serde_json::to_string(&*written))
        .await?
        .map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let count = i32::try_from(new.model_count()).unwrap_or(i32::MAX);
    catalogue::put_snapshot(
        &mut *tx,
        catalogue::NewSnapshot {
            fetched_at,
            source_url: source,
            content_hash: hash,
            etag,
            format: &FORMAT,
            data: &data,
            model_count: count,
        },
    )
    .await?;
    drop(data);
    tx.commit().await?;
    Ok((
        applied,
        Loaded {
            snapshot: new,
            fetched_at,
            source: source.to_owned(),
            content_hash: hash.to_vec(),
        },
        projects,
    ))
}

// The project's own price versions in force for a model, which a change of KPMR's price may not
// reach.
async fn project_prices(
    tx: &mut sqlx::PgConnection,
    project: uuid::Uuid,
    provider: &str,
    model: &str,
    now: OffsetDateTime,
) -> Result<(Option<PriceVersion>, Option<PriceVersion>), StoreError> {
    let version = |r: Option<kaeso_store::pg::prices::PriceRow>| {
        r.filter(|v| !v.removed).and_then(|v| v.version().ok())
    };
    let model =
        kaeso_store::pg::prices::in_force(&mut *tx, project, provider, Some(model), now).await?;
    let provider =
        kaeso_store::pg::prices::in_force(&mut *tx, project, provider, None, now).await?;
    Ok((version(model), version(provider)))
}

fn prices(f: &Fields) -> Option<serde_json::Value> {
    Some(json!({
        "input_price": f.input_price,
        "output_price": f.output_price,
        "cache_read_price": f.cache_read_price,
        "cache_write_price": f.cache_write_price,
        "cache_write_1h_price": f.cache_write_1h_price,
        "price_tiers": f.price_tiers,
    }))
}

async fn audit(
    tx: &mut sqlx::PgConnection,
    org: Option<OrgId>,
    action: Action,
    target: (&'static str, String),
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    crate::platform::audit::system_event(tx, org, action, Some(target), before, after, at).await
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct FetchError {
    pub message: String,
    pub status: Option<u16>,
    pub retry_after: Option<Duration>,
    refused_filter: bool,
}

impl FetchError {
    fn new(message: impl Into<String>) -> FetchError {
        FetchError {
            message: message.into(),
            status: None,
            retry_after: None,
            refused_filter: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("cannot fetch KPMR data: {0}")]
    Fetch(FetchError),
    #[error("refused the KPMR catalogue: {0}")]
    Signature(#[from] kpmr::SignatureError),
    #[error("{0}")]
    Parse(#[from] kpmr::ParseError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Synced {
    Unchanged,
    Applied(Applied),
}

pub async fn sync(state: &AppState) -> Result<Synced, SyncError> {
    attempt(state, None).await
}

/// Syncs when the interval has passed since the last attempt of any instance, from the one read of
/// the sync state that decided it; `None` when it isn't due.
pub async fn sync_if_due(state: &AppState) -> Result<Option<Synced>, SyncError> {
    if !state.config.kpmr.sync {
        return Ok(None);
    }
    let stored = catalogue::sync_state(&state.pg).await?;
    if !due(state, stored.as_ref()) {
        return Ok(None);
    }
    attempt(state, Some(stored)).await.map(Some)
}

async fn attempt(
    state: &AppState,
    stored: Option<Option<catalogue::SyncState>>,
) -> Result<Synced, SyncError> {
    let now = state.clock.now();
    let result = fetch_and_apply(state, now, stored).await;
    state.kpmr.set_retry_at(match &result {
        Err(SyncError::Fetch(f)) => f.retry_after.map(|wait| (now, now + wait)),
        _ => None,
    });
    let error = result.as_ref().err().map(ToString::to_string);
    crate::metrics::kpmr_attempt(now, error.is_some());
    if let Err(e) = catalogue::record_attempt(&state.pg, now, error.as_deref()).await {
        tracing::warn!(error = %e, "cannot record the KPMR sync attempt");
    }
    match &result {
        Ok(Synced::Applied(a)) => tracing::info!(
            price_changes = a.price_changes,
            delisted = a.delisted,
            relisted = a.relisted,
            "applied new KPMR data"
        ),
        Ok(Synced::Unchanged) => tracing::debug!("KPMR data unchanged"),
        Err(e) => tracing::warn!(error = %e, "KPMR sync failed"),
    }
    result
}

pub fn trusted_keys(state: &AppState) -> Vec<TrustedKey> {
    kpmr::built_in_keys()
        .into_iter()
        .chain(state.config.kpmr.public_keys.iter().cloned())
        .collect()
}

async fn fetch_and_apply(
    state: &AppState,
    now: OffsetDateTime,
    stored: Option<Option<catalogue::SyncState>>,
) -> Result<Synced, SyncError> {
    let url = state.config.kpmr.url.clone();
    let stored = match stored {
        Some(read) => read,
        None => catalogue::sync_state(&state.pg).await?,
    };
    let known = stored
        .as_ref()
        .filter(|s| in_this_format(s.format.as_deref()));
    let etag = known
        .filter(|s| s.source_url == url.as_str())
        .and_then(|s| s.etag.as_deref());
    let body = match fetch(&state.server_clock, &url, etag)
        .await
        .map_err(SyncError::Fetch)?
    {
        Fetched::NotModified => return Ok(Synced::Unchanged),
        Fetched::Document(body) => body,
    };
    let Document {
        bytes,
        etag,
        signature,
        encoding,
    } = body;
    let keys = trusted_keys(state);
    let known_hash = known.map(|s| s.content_hash.clone());
    let source = url.clone();
    let checked = off_runtime(move || -> Result<_, SyncError> {
        let bytes =
            decoded(&source, bytes, encoding.as_deref(), MAX_DOCUMENT).map_err(SyncError::Fetch)?;
        kpmr::verify(&bytes, signature.as_deref(), &keys)?;
        let hash = Sha256::digest(&bytes).to_vec();
        if known_hash.as_ref() == Some(&hash) {
            return Ok((hash, None));
        }
        let parsed = kpmr::parse(&bytes, &kaeso_core::provider::known_ids())?;
        Ok((hash, Some(parsed)))
    })
    .await??;
    let (hash, Some(parsed)) = checked else {
        catalogue::put_source(&state.pg, url.as_str(), etag.as_deref()).await?;
        state.kpmr.replace_source(url.as_str());
        return Ok(Synced::Unchanged);
    };
    if !parsed.skipped.is_empty() {
        tracing::warn!(
            skipped = ?parsed.skipped,
            "KPMR models skipped because they do not parse; their last known entries stay"
        );
    }
    let applied = apply_keeping(
        state,
        Arc::new(parsed.catalogue),
        parsed.skipped,
        now,
        url.as_str(),
        &hash,
        etag.as_deref(),
    )
    .await?;
    Ok(Synced::Applied(applied))
}

// A model KPMR still lists but this build can't read is no delisted model: it keeps the entry the
// gateway holds, so no project marks it delisted and no webhook says it is gone.
fn keep_skipped(new: &mut Catalogue, old: &Catalogue, skipped: &[String]) {
    for id in skipped {
        let Some((provider, model)) = id.split_once('/') else {
            continue;
        };
        if let (Some(known), Some(listed)) =
            (old.model(provider, model), new.providers.get_mut(provider))
        {
            listed.models.insert(model.to_owned(), known.clone());
        }
    }
}

fn redirect_refusal(from: &Url, to: &Url, hops: usize) -> Option<String> {
    let (shown_from, shown_to) = (shown(from), shown(to));
    if hops > MAX_REDIRECTS {
        return Some(format!(
            "{shown_from} redirected more than {MAX_REDIRECTS} times"
        ));
    }
    if to.host() != from.host() {
        return Some(format!(
            "{shown_from} redirected to another host, {shown_to}"
        ));
    }
    if to.scheme() != "https" && to.scheme() != from.scheme() {
        return Some(format!(
            "{shown_from} redirected to {shown_to}, which is not https"
        ));
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
struct Document {
    bytes: Vec<u8>,
    etag: Option<String>,
    signature: Option<String>,
    encoding: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Fetched {
    NotModified,
    Document(Document),
}

fn catalogue_url(url: &Url) -> Url {
    let mut ids: Vec<&str> = kaeso_core::provider::PROVIDERS
        .iter()
        .map(|p| p.id)
        .collect();
    ids.sort_unstable();
    let mut with = url.clone();
    with.query_pairs_mut()
        .append_pair("providers", &ids.join(","));
    with
}

async fn fetch(clock: &ServerClock, url: &Url, etag: Option<&str>) -> Result<Fetched, FetchError> {
    let client = client(url)?;
    match fetch_from(clock, &client, url, &catalogue_url(url), etag).await {
        Err(e) if e.refused_filter => {
            tracing::warn!(error = %e, "KPMR refused the provider filter; asking for every provider");
            fetch_from(clock, &client, url, url, etag).await
        }
        fetched => fetched,
    }
}

fn client(url: &Url) -> Result<reqwest::Client, FetchError> {
    let origin = url.clone();
    let redirects = reqwest::redirect::Policy::custom(move |attempt| {
        match redirect_refusal(&origin, attempt.url(), attempt.previous().len()) {
            Some(refused) => attempt.error(refused),
            None => attempt.follow(),
        }
    });
    reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(10))
        .redirect(redirects)
        .user_agent(crate::services::updates::USER_AGENT)
        .build()
        .map_err(|e| FetchError::new(e.to_string()))
}

async fn fetch_from(
    clock: &ServerClock,
    client: &reqwest::Client,
    url: &Url,
    asked: &Url,
    etag: Option<&str>,
) -> Result<Fetched, FetchError> {
    let mut request = client
        .get(asked.clone())
        .header(reqwest::header::ACCEPT, kpmr::MEDIA_TYPE)
        .header(reqwest::header::ACCEPT_ENCODING, ACCEPT_ENCODING);
    if let Some(etag) = etag {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    let address = shown(url);
    let asked_at = clock.now();
    let mut resp = request
        .send()
        .await
        .map_err(|e| FetchError::new(format!("{address}: {}", unsent(e))))?;
    let status = resp.status();
    if status.is_success() || status == reqwest::StatusCode::NOT_MODIFIED {
        clock.heard(url.host_str().unwrap_or_default(), asked_at, resp.headers());
    }
    if status == reqwest::StatusCode::NOT_MODIFIED && etag.is_some() {
        return Ok(Fetched::NotModified);
    }
    if status == reqwest::StatusCode::NOT_ACCEPTABLE {
        return Err(FetchError::new(format!(
            "{address} does not serve catalogue format {}",
            kpmr::FORMAT
        )));
    }
    if !status.is_success() {
        let retry_after = matches!(
            status,
            reqwest::StatusCode::SERVICE_UNAVAILABLE | reqwest::StatusCode::TOO_MANY_REQUESTS
        )
        .then(|| retry_after(resp.headers()))
        .flatten();
        let detail = error_detail(url, &mut resp).await;
        // KPMR names `providers` in every refusal of the filter, such as one too long.
        let refused_filter = status == reqwest::StatusCode::BAD_REQUEST
            && asked.query().is_some()
            && detail.as_deref().is_some_and(|d| d.contains("providers"));
        let message = match detail {
            Some(detail) => format!("{address} answered {status}: {detail}"),
            None => format!("{address} answered {status}"),
        };
        return Err(FetchError {
            message,
            status: Some(status.as_u16()),
            retry_after,
            refused_filter,
        });
    }
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let etag = header(reqwest::header::ETAG.as_str());
    let encoding = header(reqwest::header::CONTENT_ENCODING.as_str());
    let signature = kpmr::signature_line(
        header(kpmr::SIGNATURE_HEADER).as_deref(),
        header(kpmr::SIGNATURES_HEADER).as_deref(),
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| FetchError::new(format!("{address}: {}", unsent(e))))?
    {
        if bytes.len() + chunk.len() > MAX_DOCUMENT {
            return Err(FetchError::new(format!(
                "{address} sent more than {} MiB",
                MAX_DOCUMENT >> 20
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Fetched::Document(Document {
        bytes,
        etag,
        signature,
        encoding,
    }))
}

// KPMR signs the catalogue as it is, so the signature is checked against the decoded bytes.
fn decoded(
    url: &Url,
    bytes: Vec<u8>,
    encoding: Option<&str>,
    limit: usize,
) -> Result<Vec<u8>, FetchError> {
    let encoding = encoding.map(str::trim).unwrap_or_default();
    let reader: Box<dyn std::io::Read + '_> =
        if encoding.is_empty() || encoding.eq_ignore_ascii_case("identity") {
            return Ok(bytes);
        } else if encoding.eq_ignore_ascii_case("br") {
            Box::new(brotli_decompressor::Decompressor::new(
                bytes.as_slice(),
                4096,
            ))
        } else if encoding.eq_ignore_ascii_case("gzip") || encoding.eq_ignore_ascii_case("x-gzip") {
            Box::new(flate2::read::MultiGzDecoder::new(bytes.as_slice()))
        } else {
            return Err(FetchError::new(format!(
                "{} sent the catalogue as {encoding}, which this gateway does not decode",
                shown(url)
            )));
        };
    let mut out = Vec::new();
    reader
        .take(u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut out)
        .map_err(|e| {
            FetchError::new(format!(
                "{} sent a catalogue that does not decode: {e}",
                shown(url)
            ))
        })?;
    if out.len() > limit {
        return Err(FetchError::new(format!(
            "{} sent more than {} MiB",
            shown(url),
            limit >> 20
        )));
    }
    tracing::debug!(
        received = bytes.len(),
        decoded = out.len(),
        encoding,
        "decoded the KPMR catalogue"
    );
    Ok(out)
}

// Only the seconds form: KPMR sends it, and a date would need this clock to agree with KPMR's.
fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(Duration::from_secs(seconds).clamp(SOONEST_RETRY, LATEST_RETRY))
}

// KPMR explains a refusal in `error`; anything else is shown as sent, cut short. A body that
// came compressed is unpacked first, and one too long to be KPMR's explanation is left out.
async fn error_detail(url: &Url, resp: &mut reqwest::Response) -> Option<String> {
    let encoding = resp
        .headers()
        .get(reqwest::header::CONTENT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_ERROR_BODY {
            break;
        }
    }
    let body = decoded(url, body, encoding.as_deref(), MAX_ERROR_BODY).ok()?;
    let text = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get("error")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| String::from_utf8_lossy(&body).into_owned());
    let detail: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_ERROR_DETAIL)
        .collect();
    (!detail.is_empty()).then_some(detail)
}

// KPMR lists a new model within about five minutes of its provider and asks gateways to check
// every minute (`refresh_seconds: 60`); an unchanged catalogue costs one request answered 304.
const SHORTEST_INTERVAL: time::Duration = time::Duration::MINUTE;

const LONGEST_INTERVAL: time::Duration = time::Duration::DAY;

pub fn interval(config: KpmrInterval, refresh_seconds: Option<u64>) -> time::Duration {
    match config {
        KpmrInterval::Every(every) => time::Duration::try_from(every).unwrap_or(LONGEST_INTERVAL),
        KpmrInterval::Auto => refresh_seconds
            .and_then(|s| i64::try_from(s).ok())
            .map_or(time::Duration::HOUR, time::Duration::seconds)
            .clamp(SHORTEST_INTERVAL, LONGEST_INTERVAL),
    }
}

fn due(state: &AppState, row: Option<&catalogue::SyncState>) -> bool {
    let mut interval = interval(
        state.config.kpmr.interval,
        state.kpmr.current().snapshot.refresh_seconds,
    );
    let Some(row) = row else {
        return true;
    };
    if !in_this_format(row.format.as_deref()) && row.last_error.is_none() {
        return true;
    }
    if row.last_error.is_some() {
        // Another instance's later attempt makes this one's hint stale.
        if let Some((attempt, at)) = state.kpmr.retry_at()
            && row
                .last_attempt_at
                .is_some_and(|last| same_microsecond(last, attempt))
        {
            return state.clock.now() >= at;
        }
        interval = interval.min(time::Duration::HOUR);
    }
    match row.last_attempt_at {
        None => true,
        Some(at) => state.clock.now() - at >= interval,
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, StatusCode, header};
    use axum::response::{IntoResponse, Redirect};
    use axum::routing::get;

    use super::*;

    async fn fetch(url: &Url, etag: Option<&str>) -> Result<Fetched, FetchError> {
        let clock = ServerClock::new(Arc::new(kaeso_core::clock::SystemClock));
        super::fetch(&clock, url, etag).await
    }

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn a_model_that_does_not_parse_keeps_the_entry_the_gateway_holds() {
        let ids = kaeso_core::provider::known_ids();
        let doc = |price: &str, context: &str| {
            format!(
                r#"{{"format":1,"provider_ids":[],"providers":{{"openai":{{"id":"openai","models":{{
                "gpt-a":{{"id":"gpt-a","pricing":{{"unit":"usd_per_million_tokens","input":{price}}}}},
                "gpt-b":{{"id":"gpt-b"}}}}}},
                "groq":{{"id":"groq","models":{{
                "qwen/qwen3.6-27b":{{"id":"qwen/qwen3.6-27b","limits":{{"context":{context}}}}}}}}}}}}}"#
            )
        };
        let old = kpmr::parse(doc(r#""1""#, "1").as_bytes(), &ids)
            .unwrap()
            .catalogue;
        let parsed = kpmr::parse(doc("1.5", r#""1""#).as_bytes(), &ids).unwrap();
        assert_eq!(parsed.skipped, ["openai/gpt-a", "groq/qwen/qwen3.6-27b"]);
        let mut new = parsed.catalogue;
        keep_skipped(
            &mut new,
            &old,
            &[
                "groq/qwen/qwen3.6-27b".into(),
                "openai/gpt-a".into(),
                "openai/gpt-new".into(),
                "zeta/m".into(),
                "no-slash".into(),
            ],
        );
        assert_eq!(new.model("openai", "gpt-a"), old.model("openai", "gpt-a"));
        assert_eq!(
            new.model("groq", "qwen/qwen3.6-27b"),
            old.model("groq", "qwen/qwen3.6-27b")
        );
        assert!(new.model("openai", "gpt-b").is_some());
        assert!(new.model("openai", "gpt-new").is_none());
        assert_eq!(new.model_count(), 3);
    }

    #[test]
    fn redirects_stay_on_https_and_the_same_host_a_few_times() {
        let from = url("https://kpmr.kaeso.app/v1/catalogue");
        assert_eq!(
            redirect_refusal(&from, &url("https://kpmr.kaeso.app/v2/catalogue"), 1),
            None
        );
        assert_eq!(
            redirect_refusal(&from, &url("https://kpmr.kaeso.app:8443/a"), 3),
            None
        );
        for (to, hops) in [
            ("http://kpmr.kaeso.app/v1/catalogue", 1),
            ("https://evil.example/v1/catalogue", 1),
            ("https://cdn.kpmr.kaeso.app/v1/catalogue", 1),
            ("https://kpmr.kaeso.app/v1/catalogue", 4),
        ] {
            assert!(
                redirect_refusal(&from, &url(to), hops).is_some(),
                "{to} after {hops}"
            );
        }
        let local = url("http://127.0.0.1:9/v1/catalogue");
        assert_eq!(
            redirect_refusal(&local, &url("http://127.0.0.1:9/b"), 1),
            None
        );
        assert_eq!(
            redirect_refusal(&local, &url("https://127.0.0.1:9/b"), 1),
            None
        );
        assert!(redirect_refusal(&local, &url("http://localhost:9/b"), 1).is_some());
    }

    #[test]
    fn the_gateway_asks_for_the_providers_it_calls() {
        let asked = catalogue_url(&url("https://kpmr.kaeso.app/v1/catalogue"));
        let providers = asked
            .query_pairs()
            .find(|(k, _)| k == "providers")
            .unwrap()
            .1
            .into_owned();
        let ids: Vec<&str> = providers.split(',').collect();
        assert!(ids.is_sorted());
        assert_eq!(ids.len(), kaeso_core::provider::PROVIDERS.len());
        assert!(ids.contains(&"anthropic"));
    }

    #[test]
    fn auto_follows_kpmrs_hint_within_a_minute_and_a_day() {
        let auto = KpmrInterval::Auto;
        assert_eq!(interval(auto, Some(3600)), time::Duration::HOUR);
        assert_eq!(interval(auto, Some(60)), time::Duration::MINUTE);
        assert_eq!(interval(auto, Some(10)), time::Duration::MINUTE);
        assert_eq!(interval(auto, Some(10 * 86_400)), time::Duration::DAY);
        assert_eq!(interval(auto, None), time::Duration::HOUR);
        assert_eq!(
            interval(KpmrInterval::Every(Duration::from_secs(60)), Some(3600)),
            time::Duration::minutes(1)
        );
    }

    #[test]
    fn retry_after_is_read_in_seconds_within_ten_seconds_and_an_hour() {
        let hint = |value: &str| {
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(reqwest::header::RETRY_AFTER, value.parse().unwrap());
            retry_after(&headers)
        };
        assert_eq!(hint("30"), Some(Duration::from_secs(30)));
        assert_eq!(hint(" 0 "), Some(Duration::from_secs(10)));
        assert_eq!(hint("86400"), Some(Duration::from_secs(3600)));
        assert_eq!(hint("Wed, 21 Oct 2026 07:28:00 GMT"), None);
        assert_eq!(hint("-5"), None);
        assert_eq!(retry_after(&reqwest::header::HeaderMap::new()), None);
    }

    #[tokio::test]
    async fn a_refused_provider_filter_is_asked_once_without_it_and_kpmrs_reason_is_kept() {
        use axum::extract::RawQuery;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let filtered = |query: RawQuery| async move {
            if query.0.is_some_and(|q| q.starts_with("providers=")) {
                return (
                    StatusCode::BAD_REQUEST,
                    r#"{"error":"providers names more than 64 providers; leave it out for every provider."}"#,
                )
                    .into_response();
            }
            ([(header::ETAG, "\"all\"")], "{}").into_response()
        };
        let refused = || async {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::RETRY_AFTER, "30")],
                "  KPMR is\n starting.\u{7}  ",
            )
        };
        let router = axum::Router::new()
            .route("/v1/catalogue", get(filtered))
            .route(
                "/always",
                get(|| async { (StatusCode::BAD_REQUEST, "x".repeat(5000)) }),
            )
            .route(
                "/refusing",
                get(|query: RawQuery| async move {
                    let asked = query.0.is_some();
                    (
                        StatusCode::BAD_REQUEST,
                        if asked {
                            "providers is empty."
                        } else {
                            "every provider"
                        },
                    )
                }),
            )
            .route("/starting", get(refused))
            .route(
                "/busy",
                get(|| async { (StatusCode::BAD_GATEWAY, [(header::RETRY_AFTER, "30")]) }),
            );
        tokio::spawn(async move { axum::serve(listener, router).await });
        let at = |path: &str| url(&format!("http://127.0.0.1:{port}{path}"));

        assert_eq!(
            fetch(&at("/v1/catalogue"), None).await.unwrap(),
            Fetched::Document(Document {
                bytes: b"{}".to_vec(),
                etag: Some("\"all\"".into()),
                signature: None,
                encoding: None,
            })
        );
        let err = fetch(&at("/refusing"), None).await.unwrap_err();
        assert_eq!(
            err.message,
            format!(
                "{} answered 400 Bad Request: every provider",
                at("/refusing")
            ),
            "a refusal of the filter is asked again without it"
        );
        let err = fetch(&at("/always"), None).await.unwrap_err();
        assert_eq!(err.status, Some(400));
        assert_eq!(
            err.message,
            format!(
                "{} answered 400 Bad Request: {}",
                at("/always"),
                "x".repeat(MAX_ERROR_DETAIL)
            )
        );
        assert_eq!(
            fetch(&at("/starting"), None).await.unwrap_err(),
            FetchError {
                message: format!(
                    "{} answered 503 Service Unavailable: KPMR is starting.",
                    at("/starting")
                ),
                status: Some(503),
                retry_after: Some(Duration::from_secs(30)),
                refused_filter: false,
            }
        );
        let err = fetch(&at("/busy"), None).await.unwrap_err();
        assert_eq!(
            (err.message.as_str(), err.retry_after),
            (
                format!("{} answered 502 Bad Gateway", at("/busy")).as_str(),
                None
            )
        );
    }

    #[test]
    fn a_catalogue_in_brotli_or_gzip_is_decoded_within_the_size_limit() {
        use base64::Engine as _;
        use std::io::Write as _;
        let from = url("https://kpmr.kaeso.app/v1/catalogue");
        let plain =
            serde_json::to_vec(&json!({ "format": 1, "note": "kpmr ".repeat(100) })).unwrap();
        let brotli = base64::engine::general_purpose::STANDARD
            .decode("GwkC+B2n2ThokonXIjE6e5tlDa5Pg4i0yYGJHLAG3BI6Ob8XYAAJR3TNheOlsgYN")
            .unwrap();
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(&plain).unwrap();
        let gzip = gzip.finish().unwrap();
        assert!(brotli.len() < plain.len() / 10 && gzip.len() < plain.len() / 5);
        for (body, encoding) in [
            (brotli.clone(), Some("br")),
            (gzip.clone(), Some("gzip")),
            (gzip.clone(), Some(" X-GZIP ")),
            (plain.clone(), None),
            (plain.clone(), Some("identity")),
        ] {
            assert_eq!(
                decoded(&from, body, encoding, MAX_DOCUMENT).unwrap(),
                plain,
                "{encoding:?}"
            );
        }
        assert_eq!(
            decoded(&from, gzip.clone(), Some("zstd"), MAX_DOCUMENT)
                .unwrap_err()
                .message,
            "https://kpmr.kaeso.app/v1/catalogue sent the catalogue as zstd, which this gateway does not decode"
        );
        assert!(
            decoded(&from, brotli.clone(), Some("gzip"), MAX_DOCUMENT)
                .unwrap_err()
                .message
                .contains("does not decode"),
        );
        assert_eq!(
            decoded(&from, brotli, Some("br"), plain.len())
                .unwrap()
                .len(),
            plain.len()
        );
        assert_eq!(
            decoded(&from, gzip, Some("gzip"), plain.len() - 1)
                .unwrap_err()
                .message,
            "https://kpmr.kaeso.app/v1/catalogue sent more than 0 MiB",
            "a body that unpacks past the limit is refused, however small it came"
        );
    }

    #[tokio::test]
    async fn the_fetch_asks_for_brotli_or_gzip_and_keeps_the_body_as_sent() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let catalogue = |headers: HeaderMap| async move {
            let asked = headers
                .get(header::ACCEPT_ENCODING)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            (
                [(header::CONTENT_ENCODING, "br")],
                asked.unwrap_or_default(),
            )
        };
        let starting = || async {
            use std::io::Write as _;
            let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            gz.write_all(br#"{"error":"KPMR is starting."}"#).unwrap();
            (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::CONTENT_ENCODING, "gzip")],
                gz.finish().unwrap(),
            )
        };
        let router = axum::Router::new()
            .route("/v1/catalogue", get(catalogue))
            .route("/starting", get(starting));
        tokio::spawn(async move { axum::serve(listener, router).await });
        let at = url(&format!("http://127.0.0.1:{port}/v1/catalogue"));
        let starting = url(&format!("http://127.0.0.1:{port}/starting"));
        assert_eq!(
            fetch(&starting, None).await.unwrap_err().message,
            format!("{starting} answered 503 Service Unavailable: KPMR is starting."),
            "a compressed explanation is unpacked"
        );
        assert_eq!(
            fetch(&at, None).await.unwrap(),
            Fetched::Document(Document {
                bytes: b"br, gzip".to_vec(),
                etag: None,
                signature: None,
                encoding: Some("br".into()),
            })
        );
    }

    #[tokio::test]
    async fn the_fetch_names_no_version_asks_for_format_1_and_follows_only_allowed_redirects() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let catalogue = |headers: HeaderMap| async move {
            if headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()) != Some(kpmr::MEDIA_TYPE) {
                return StatusCode::NOT_ACCEPTABLE.into_response();
            }
            if headers
                .get(header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                != Some("kaeso-gateway")
            {
                return StatusCode::BAD_REQUEST.into_response();
            }
            if headers
                .get(header::IF_NONE_MATCH)
                .and_then(|v| v.to_str().ok())
                == Some("\"r1\"")
            {
                return StatusCode::NOT_MODIFIED.into_response();
            }
            (
                [
                    (header::ETAG, "\"r1\""),
                    (
                        header::HeaderName::from_static("kpmr-signature"),
                        "keyid=k, ed25519=AA==",
                    ),
                ],
                "{}",
            )
                .into_response()
        };
        let router = axum::Router::new()
            .route("/v1/catalogue", get(catalogue))
            .route("/v9", get(|| async { StatusCode::NOT_ACCEPTABLE }))
            .route(
                "/moved",
                get(|| async { Redirect::temporary("/v1/catalogue") }),
            )
            .route(
                "/elsewhere",
                get(move || async move {
                    Redirect::temporary(&format!("http://localhost:{port}/v1/catalogue"))
                }),
            )
            .route("/loop", get(|| async { Redirect::temporary("/loop") }));
        tokio::spawn(async move { axum::serve(listener, router).await });
        let at = |path: &str| url(&format!("http://127.0.0.1:{port}{path}"));
        assert_eq!(
            fetch(&at("/moved"), None).await.unwrap(),
            Fetched::Document(Document {
                bytes: b"{}".to_vec(),
                etag: Some("\"r1\"".into()),
                signature: Some("keyid=k, ed25519=AA==".into()),
                encoding: None,
            })
        );
        assert_eq!(
            fetch(&at("/v1/catalogue"), Some("\"r1\"")).await.unwrap(),
            Fetched::NotModified
        );
        let err = fetch(&at("/v9"), None).await.unwrap_err().message;
        assert!(err.ends_with("does not serve catalogue format 1"), "{err}");
        let err = fetch(&at("/elsewhere"), None).await.unwrap_err().message;
        assert!(err.contains("another host"), "{err}");
        let err = fetch(&at("/loop"), None).await.unwrap_err().message;
        assert!(err.contains("more than 3 times"), "{err}");
    }
}

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bytes::Bytes;
use kaeso_codecs::{EgressCtx, EncodedRequest, HeaderList, dispatch};
use kaeso_core::catalogue::{Effective, Entry};
use kaeso_core::provider::ModelListing;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{
    DialectId, ErrorKind, KppError, ModelInfo, ModelList, ModelsQuery, RequestKind, StreamMode,
};
use kaeso_store::StoreError;
use kaeso_store::pg::catalogue::{self, Answer, Recorded};
use kaeso_store::pg::credentials::KeyInUse;
use kaeso_upstream::{Call, Outgoing, ResponseBody, Timeouts};
use moka::future::Cache;
use moka::ops::compute::{CompResult, Op};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::model_api::pipeline::{declared_key_refusal, without_key_fragments};
use crate::services::credentials::Resolved;
use crate::state::AppState;
use crate::telemetry::Said;

const MAX_LISTING_PAGES: usize = 50;

pub const RECHECK_EVERY: time::Duration = time::Duration::minutes(5);

const REMEMBER_ANSWERS: Duration = Duration::from_secs(60);

const REMEMBERED_MAX: u64 = 100_000;

#[derive(Clone, Debug)]
pub enum Probe {
    Served,
    Unserved,
    Inconclusive(KppError),
    Failed(KppError),
}

#[derive(Debug)]
enum Listing {
    Complete(HashSet<String>),
    Unfinished,
    Failed(KppError),
}

type ListingKey = (String, DialectId, KeyInUse);

// Whether the model only transcribes is part of the key: a project's own settings can make the
// same model id one, and an unlisted transcription model is no verdict for the others.
type ProbeKey = (String, DialectId, KeyInUse, String, bool);

#[derive(Debug)]
pub struct Listings(Cache<ListingKey, Arc<Listing>>);

impl Default for Listings {
    fn default() -> Self {
        Listings(Cache::builder().max_capacity(REMEMBERED_MAX).build())
    }
}

impl Listings {
    fn expiring(after: Duration) -> Self {
        Listings(
            Cache::builder()
                .max_capacity(REMEMBERED_MAX)
                .time_to_live(after)
                .build(),
        )
    }

    async fn get(&self, key: ListingKey, asked: &Asked<'_>) -> Arc<Listing> {
        self.0
            .get_with(key, async { Arc::new(asked.listing().await) })
            .await
    }
}

#[derive(Debug)]
pub struct Recall {
    listings: Listings,
    probes: Cache<ProbeKey, Probe>,
    attempts: Cache<(KeyInUse, Uuid), OffsetDateTime>,
}

impl Default for Recall {
    fn default() -> Self {
        Recall {
            listings: Listings::expiring(REMEMBER_ANSWERS),
            probes: Cache::builder()
                .max_capacity(REMEMBERED_MAX)
                .time_to_live(REMEMBER_ANSWERS)
                .build(),
            attempts: Cache::builder()
                .max_capacity(REMEMBERED_MAX)
                .time_to_live(RECHECK_EVERY.unsigned_abs())
                .build(),
        }
    }
}

impl Recall {
    pub async fn probe(&self, state: &AppState, credential: &Resolved, eff: &Effective) -> Probe {
        let key = (
            eff.provider.id().to_owned(),
            eff.dialect,
            credential.key(),
            eff.model_id.clone(),
            eff.transcribes_only,
        );
        self.probes
            .get_with(key, probe(state, credential, eff, &self.listings))
            .await
    }

    pub async fn claim_recheck(&self, key: KeyInUse, entry: &Entry, now: OffsetDateTime) -> bool {
        let checked = entry.availability_checked_at;
        let claimed = self
            .attempts
            .entry((key, entry.id))
            .and_compute_with(|attempt| {
                let last = attempt.map(|a| a.into_value()).max(checked);
                std::future::ready(if recheck_due(last, now) {
                    Op::Put(now)
                } else {
                    Op::Nop
                })
            })
            .await;
        matches!(
            claimed,
            CompResult::Inserted(_) | CompResult::ReplacedWith(_)
        )
    }
}

pub fn recheck_due(last: Option<OffsetDateTime>, now: OffsetDateTime) -> bool {
    last.is_none_or(|at| now >= at + RECHECK_EVERY)
}

struct Asked<'a> {
    state: &'a AppState,
    credential: &'a Resolved,
    provider: &'a ProviderRef,
    dialect: DialectId,
    unreached: AtomicBool,
}

impl Asked<'_> {
    fn account(&self) -> Option<&crate::services::provider_accounts::Hosts> {
        self.state.accounts.hosts(self.credential.method)
    }

    fn plan_catalogue(&self) -> bool {
        self.credential.method == kaeso_core::provider::AuthMethod::ChatGpt
    }

    fn dialect(&self) -> DialectId {
        if self.plan_catalogue() {
            DialectId::OpenAiResponses
        } else {
            self.dialect
        }
    }

    async fn send(&self, request: EncodedRequest) -> Result<(u16, HeaderList, Bytes), KppError> {
        let account_base = match self.account() {
            Some(hosts) => Some(
                hosts
                    .api_base()
                    .map_err(|e| KppError::provider(e.to_string()))?,
            ),
            None => None,
        };
        let keyed =
            crate::services::key_endpoint::base(self.state, self.provider, self.credential)?;
        let Some(base) = account_base
            .as_ref()
            .or(keyed.as_ref())
            .or_else(|| crate::model_api::pipeline::base_url(self.state, self.provider))
        else {
            return Err(KppError::provider(format!(
                "no base URL for `{}`",
                self.provider.id()
            )));
        };
        let wait = self.state.config.upstream.first_byte_timeout;
        let entra = match self.credential.azure.as_deref() {
            Some(key) => Some(
                crate::services::azure_auth::access_token(
                    self.state,
                    self.credential.id.uuid(),
                    self.credential.revision,
                    key,
                )
                .await
                .map_err(|e| KppError::provider(e.to_string()))?,
            ),
            None => None,
        };
        let auth = if entra.is_some() {
            Some(kaeso_core::provider::AuthStyle::Bearer)
        } else {
            self.provider.auth()
        };
        let resp = self
            .state
            .upstream
            .send(Call {
                base_url: base,
                auth,
                guard: crate::model_api::pipeline::guard_for(self.provider),
                credential: entra.as_ref().unwrap_or(&self.credential.secret),
                sigv4: None,
                request: Outgoing::from(request),
                stream: false,
                timeouts: Timeouts {
                    request: wait,
                    first_byte: wait,
                    idle: wait,
                },
                max_body: self.state.config.body_limits.provider_response.as_usize(),
            })
            .await
            .map_err(|e| {
                self.unreached.store(true, Ordering::Relaxed);
                crate::model_api::pipeline::upstream_error_from(&e, self.provider)
            })?;
        let ResponseBody::Full(body) = resp.body else {
            return Err(KppError::provider("the model check arrived as a stream"));
        };
        Ok((resp.status, resp.headers, body))
    }

    fn ctx(&self) -> EgressCtx {
        models_ctx(self.provider)
    }

    // A Messages gateway asked for its listing in OpenAI's form. Some keep the listing in a cache
    // that tells requests apart by address alone and would answer in the form asked for last, so
    // this one gets an address of its own.
    fn in_another_form(&self) -> bool {
        self.provider.custom().is_some()
            && self.provider.generation() == DialectId::AnthropicMessages
            && self.dialect == DialectId::OpenAiChat
    }

    async fn page(&self, query: &ModelsQuery) -> Result<ModelList, KppError> {
        let mut request = dispatch::encode_models_request_with(self.dialect(), query, &self.ctx())?;
        if self.in_another_form() {
            request.path.push_str("?limit=1000");
        }
        let (status, headers, body) = self.send(request).await?;
        let mut page =
            dispatch::decode_models(self.dialect(), status, &headers, &body).map_err(|mut e| {
                dispatch::read_own_errors(&mut e, status, &body, &self.ctx());
                without_key_fragments(declared_key_refusal(self.provider, e))
            })?;
        if self.plan_catalogue() {
            page.models.retain(listed);
        }
        Ok(page)
    }

    async fn every_page(&self) -> Result<Option<Vec<ModelInfo>>, KppError> {
        let mut models = Vec::new();
        let mut query = ModelsQuery::default();
        for _ in 0..MAX_LISTING_PAGES {
            let page = self.page(&query).await?;
            let next = dispatch::next_models_query(self.dialect(), &query, &page);
            let more = page.has_more;
            models.extend(page.models);
            match next {
                Some(next) => query = next,
                None if more => return Ok(None),
                None => return Ok(Some(models)),
            }
        }
        Ok(None)
    }

    async fn listing(&self) -> Listing {
        let provider = self.provider.id();
        match self.every_page().await {
            Ok(Some(models)) => Listing::Complete(models.into_iter().map(|m| m.id).collect()),
            Ok(None) => {
                tracing::info!(
                    provider,
                    pages = MAX_LISTING_PAGES,
                    "the provider's model listing did not end"
                );
                Listing::Unfinished
            }
            Err(e) => {
                tracing::info!(provider, kind = e.kind.as_str(), error = %Said(&e.message), "the provider's model listing cannot confirm a model not found");
                Listing::Failed(e)
            }
        }
    }
}

// SIWC "Models and inference": an account's catalogue lists every model it may name, and
// only those with `visibility: "list"` are meant to be offered; it has no per-model route.
fn listed(model: &ModelInfo) -> bool {
    model
        .extras
        .fields
        .get("visibility")
        .is_some_and(|v| v.get() == r#""list""#)
}

fn models_ctx(provider: &ProviderRef) -> EgressCtx {
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off)
        .with_provider(provider.id())
        .with_chat_profile(provider.chat())
        .with_gemini_profile(provider.gemini());
    match provider.api_root() {
        Some(root) => ctx.with_api_root(root),
        None => ctx,
    }
}

pub async fn probe(
    state: &AppState,
    credential: &Resolved,
    eff: &Effective,
    listings: &Listings,
) -> Probe {
    if crate::services::agent_platform::is_agent_platform(&eff.provider) {
        return crate::services::agent_platform::probe(state, credential, eff).await;
    }
    // bedrock-runtime lists no models: `GET /openai/v1/models` answers 404
    // `UnknownOperationException` (https://docs.aws.amazon.com/bedrock/latest/userguide/inference-chat-completions.html),
    // and whether a key may call a model shows only in a request Bedrock bills.
    if crate::services::regional::regional(&eff.provider).is_some() {
        return Probe::Inconclusive(KppError::provider(
            "the provider lists no models where the key calls it",
        ));
    }
    let asked = Asked {
        state,
        credential,
        provider: &eff.provider,
        dialect: eff.dialect,
        unreached: AtomicBool::new(false),
    };
    if let Some(scoped) = match crate::services::account_scope::of(&eff.provider, credential) {
        Ok(s) => s,
        Err(e) => return Probe::Failed(e),
    } {
        return account_probe(&asked, &scoped, &eff.model_id).await;
    }
    if eff.provider.listing() == ModelListing::Catalogue {
        return catalogue_probe(&asked, eff, credential, listings).await;
    }
    if asked.plan_catalogue() {
        let listing = listings
            .get(
                (
                    eff.provider.id().to_owned(),
                    asked.dialect(),
                    credential.key(),
                ),
                &asked,
            )
            .await;
        return match listing.as_ref() {
            Listing::Complete(ids) => match eff.provider.listing().serves(ids, &eff.model_id) {
                Some(true) => Probe::Served,
                Some(false) => unlisted(eff),
                None => Probe::Inconclusive(KppError::provider(
                    "the account's model listing leaves the model out, and it may still serve it",
                )),
            },
            Listing::Failed(e) if e.kind == ErrorKind::Authentication => Probe::Failed(e.clone()),
            Listing::Failed(e) => Probe::Inconclusive(e.clone()),
            Listing::Unfinished => Probe::Inconclusive(KppError::provider(
                "the account's model listing did not end",
            )),
        };
    }
    let request = match dispatch::encode_model_request_with(
        eff.dialect,
        eff.sent_model(),
        &models_ctx(&eff.provider),
    ) {
        Ok(r) => r,
        Err(e) => return Probe::Failed(e),
    };
    let not_found = match asked.send(request).await {
        Ok((status, headers, body)) => {
            match dispatch::decode_model(eff.dialect, status, &headers, &body)
                .map_err(|e| without_key_fragments(declared_key_refusal(&eff.provider, e)))
            {
                Ok(_) => return Probe::Served,
                Err(e) if e.kind == ErrorKind::NotFound => e,
                Err(e) => return Probe::Failed(e),
            }
        }
        Err(e) => return Probe::Failed(e),
    };
    let listing = listings
        .get(
            (eff.provider.id().to_owned(), eff.dialect, credential.key()),
            &asked,
        )
        .await;
    match listing.as_ref() {
        Listing::Complete(ids) => match eff.provider.listing().serves(ids, eff.sent_model()) {
            Some(true) => Probe::Served,
            Some(false) => unlisted(eff),
            None => Probe::Inconclusive(not_found),
        },
        Listing::Failed(e) if e.kind == ErrorKind::Authentication => Probe::Failed(e.clone()),
        Listing::Unfinished | Listing::Failed(_) => Probe::Inconclusive(not_found),
    }
}

// A listing of the generation endpoint's models may leave out transcription models it serves:
// xAI's names none of its voice models (`providers/xai/models/list-recorded.json`).
fn unlisted(eff: &Effective) -> Probe {
    if eff.transcribes_only {
        return Probe::Inconclusive(KppError::provider(
            "the provider's model listing leaves out transcription models it may still serve",
        ));
    }
    Probe::Unserved
}

// A listing of the models a provider offers rather than the ones the key can call, such as
// Azure's, which lists what a resource may deploy and not its deployments, never says whether the
// key's resource serves a model: reading it only shows whether the key and its endpoint work.
async fn catalogue_probe(
    asked: &Asked<'_>,
    eff: &Effective,
    credential: &Resolved,
    listings: &Listings,
) -> Probe {
    let listing = listings
        .get(
            (eff.provider.id().to_owned(), eff.dialect, credential.key()),
            asked,
        )
        .await;
    match listing.as_ref() {
        Listing::Failed(e) if e.kind == ErrorKind::Authentication => Probe::Failed(e.clone()),
        Listing::Failed(e) => Probe::Inconclusive(e.clone()),
        Listing::Complete(_) | Listing::Unfinished => {
            Probe::Inconclusive(KppError::provider(format!(
                "{} lists the models a resource may deploy, not its deployments, so only a request tells whether it serves this one",
                eff.provider.name()
            )))
        }
    }
}

// Cloudflare AI Gateway lists no models in a model format. Its Workers AI model search, which
// the same token may read, lists the `@cf/` models; whether a third-party model, an alias
// (`custom/…`) or a dynamic route (`dynamic/…`) answers takes a request Cloudflare bills, so for
// those the search only shows that the key and its account work.
async fn account_probe(
    asked: &Asked<'_>,
    scoped: &crate::services::account_scope::Scoped,
    model: &str,
) -> Probe {
    let ai = scoped
        .base_path
        .strip_suffix("/v1")
        .unwrap_or(&scoped.base_path);
    let name = model.strip_prefix("@cf/");
    let term = name.map_or("", |n| n.rsplit('/').next().unwrap_or(n));
    let path = format!(
        "{ai}/models/search?per_page=100&search={}",
        percent_encoding::utf8_percent_encode(term, percent_encoding::NON_ALPHANUMERIC)
    );
    let (status, headers, body) = match asked
        .send(EncodedRequest::get(path, HeaderList::new()))
        .await
    {
        Ok(answer) => answer,
        Err(e) => return Probe::Failed(e),
    };
    if !(200..300).contains(&status) {
        return Probe::Failed(dispatch::decode_error(
            DialectId::OpenAiChat,
            status,
            &headers,
            &body,
        ));
    }
    let Some(_) = name else {
        return Probe::Inconclusive(KppError::provider(
            "Cloudflare tells whether it serves a model other than a Workers AI model only by billing a request",
        ));
    };
    let listed = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get("result").and_then(|r| r.as_array()).cloned());
    match listed {
        Some(models)
            if models
                .iter()
                .any(|m| m.get("name").and_then(|n| n.as_str()) == Some(model)) =>
        {
            Probe::Served
        }
        Some(_) => Probe::Unserved,
        None => Probe::Inconclusive(KppError::provider(
            "Cloudflare's Workers AI model search answered without a list",
        )),
    }
}

#[derive(Debug)]
pub enum Unlisted {
    Unreached(KppError),
    Answered(KppError),
}

pub async fn listed_models(
    state: &AppState,
    credential: &Resolved,
    provider: &ProviderRef,
) -> Result<Vec<ModelInfo>, Unlisted> {
    listed_in(state, credential, provider, provider.generation()).await
}

/// The same listing in OpenAI's form, sorted by id, for a provider called in another format.
pub async fn listed_in_openais_form(
    state: &AppState,
    credential: &Resolved,
    provider: &ProviderRef,
) -> Result<Vec<ModelInfo>, Unlisted> {
    listed_in(state, credential, provider, DialectId::OpenAiChat).await
}

async fn listed_in(
    state: &AppState,
    credential: &Resolved,
    provider: &ProviderRef,
    dialect: DialectId,
) -> Result<Vec<ModelInfo>, Unlisted> {
    let asked = Asked {
        state,
        credential,
        provider,
        dialect,
        unreached: AtomicBool::new(false),
    };
    let listed = asked.every_page().await.map_err(|e| {
        if asked.unreached.load(Ordering::Relaxed) {
            Unlisted::Unreached(e)
        } else {
            Unlisted::Answered(e)
        }
    })?;
    let mut models = listed
        .ok_or_else(|| Unlisted::Answered(KppError::provider("the model listing did not end")))?;
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models.dedup_by(|a, b| a.id == b.id);
    Ok(models)
}

/// What a provider says about one of its keys, asked without a model request.
#[derive(Debug)]
pub enum KeyCheck {
    /// It answered with the key: with the number of models it lists, when its listing names the
    /// models the key can call.
    Works(Option<usize>),
    /// It refused the key.
    Refused(KppError),
    /// It couldn't be reached.
    Unreached(KppError),
    /// Only a model request can tell: the provider lists no models where the key calls it.
    Unknown,
}

/// Asks the provider whether it takes a key, by reading its model listing, or what stands in for
/// one, with it. Nothing is billed and nothing is recorded.
pub async fn check_key(
    state: &AppState,
    credential: &Resolved,
    provider: &ProviderRef,
) -> KeyCheck {
    if crate::services::agent_platform::is_agent_platform(provider)
        || crate::services::regional::regional(provider).is_some()
    {
        return KeyCheck::Unknown;
    }
    let asked = Asked {
        state,
        credential,
        provider,
        dialect: provider.generation(),
        unreached: AtomicBool::new(false),
    };
    let answered = |e: KppError, asked: &Asked<'_>| {
        let e = without_key_fragments(e);
        if asked.unreached.load(Ordering::Relaxed) {
            KeyCheck::Unreached(e)
        } else if matches!(
            e.kind,
            ErrorKind::Authentication | ErrorKind::PermissionDenied | ErrorKind::Billing
        ) {
            KeyCheck::Refused(e)
        } else {
            KeyCheck::Unknown
        }
    };
    match crate::services::account_scope::of(provider, credential) {
        Err(e) => return KeyCheck::Refused(e),
        // The account's model search answers only with a key that may read the account.
        Ok(Some(scoped)) => {
            return match account_probe(&asked, &scoped, "").await {
                Probe::Failed(e) => answered(e, &asked),
                _ => KeyCheck::Works(None),
            };
        }
        Ok(None) => {}
    }
    match asked.every_page().await {
        Ok(listed) => KeyCheck::Works(
            listed
                .filter(|_| provider.listing() != ModelListing::Catalogue)
                .map(|models| models.iter().map(|m| &m.id).collect::<HashSet<_>>().len()),
        ),
        Err(e) => answered(e, &asked),
    }
}

pub async fn record(state: &AppState, answer: &Answer<'_>) {
    match write(state, answer).await {
        Ok(Recorded::Changed) => {
            crate::services::catalogue::forget(state, answer.project_id).await;
        }
        Ok(Recorded::Unchanged | Recorded::EntryGone) => {}
        Ok(Recorded::KeyChanged) => {
            tracing::info!(
                provider = answer.provider,
                "the provider key changed while Kaeso asked the provider about a model; the answer is not recorded"
            );
        }
        Err(e) => tracing::warn!(error = %e, "cannot record whether the provider serves a model"),
    }
}

async fn write(state: &AppState, answer: &Answer<'_>) -> Result<Recorded, StoreError> {
    let mut tx = state.pg.begin().await?;
    let recorded = catalogue::record_availability(&mut tx, answer).await?;
    tx.commit().await?;
    Ok(recorded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_core::catalogue::{Availability, Fields};
    use time::macros::datetime;

    fn unavailable(checked: Option<OffsetDateTime>) -> Entry {
        Entry {
            id: Uuid::now_v7(),
            provider: "anthropic".into(),
            model_id: "claude-retired".into(),
            overrides: Fields::default(),
            custom: false,
            delisted: false,
            last_known: None,
            availability: Some(Availability::Unavailable),
            availability_checked_at: checked,
            target: None,
            prices: None,
        }
    }

    fn key(revision: i64) -> KeyInUse {
        KeyInUse {
            id: Uuid::from_u128(7),
            revision,
        }
    }

    #[tokio::test]
    async fn one_request_rechecks_a_model_once_its_answer_is_old() {
        let checked = datetime!(2026-10-19 12:00 UTC);
        let entry = unavailable(Some(checked));
        let recall = Recall::default();
        let soon = checked + RECHECK_EVERY - time::Duration::seconds(1);
        assert!(!recall.claim_recheck(key(1), &entry, soon).await);
        let due = checked + RECHECK_EVERY;
        assert!(recall.claim_recheck(key(1), &entry, due).await);
        assert!(!recall.claim_recheck(key(1), &entry, due).await);
        assert!(
            recall.claim_recheck(key(2), &entry, due).await,
            "another key asks on its own"
        );
        let later = due + RECHECK_EVERY - time::Duration::seconds(1);
        assert!(!recall.claim_recheck(key(1), &entry, later).await);
        assert!(
            recall
                .claim_recheck(key(1), &entry, due + RECHECK_EVERY)
                .await
        );
    }

    #[tokio::test]
    async fn concurrent_requests_claim_a_due_recheck_once() {
        let entry = unavailable(None);
        let recall = Recall::default();
        let now = datetime!(2026-10-19 12:00 UTC);
        let claims =
            futures::future::join_all((0..32).map(|_| recall.claim_recheck(key(1), &entry, now)))
                .await;
        assert_eq!(claims.iter().filter(|c| **c).count(), 1);
    }

    #[test]
    fn a_recheck_is_due_without_an_answer_or_after_the_interval() {
        let at = datetime!(2026-10-19 12:00 UTC);
        assert!(recheck_due(None, at));
        assert!(!recheck_due(Some(at), at));
        assert!(recheck_due(Some(at), at + RECHECK_EVERY));
    }
}

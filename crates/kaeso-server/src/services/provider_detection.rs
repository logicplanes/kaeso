use std::collections::HashSet;
use std::time::Duration;

use bytes::Bytes;
use kaeso_codecs::anthropic_messages::{COUNT_TOKENS_PATH, MESSAGES_PATH};
use kaeso_codecs::openai_chat::CHAT_COMPLETIONS_PATH;
use kaeso_codecs::openai_embeddings::EMBEDDINGS_PATH;
use kaeso_codecs::openai_responses::{INPUT_TOKENS_PATH, RESPONSES_PATH};
use kaeso_codecs::{HeaderList, dispatch};
use kaeso_core::providers::{CustomAuth, GENERATION_DIALECTS, MoreFormat};
use kaeso_core::servers::{self, ServerKind};
use kaeso_kpp::{DialectId, ModelInfo, ModelsQuery};
use kaeso_upstream::{Call, Outgoing, ResponseBody, Timeouts, UpstreamError};
use secrecy::SecretString;
use tokio::time::Instant;
use url::Url;

use crate::state::AppState;
use crate::telemetry::Said;

const MAX_LISTING_PAGES: usize = 50;

const LONGEST_WAIT: Duration = Duration::from_secs(30);
const DETECTION_BUDGET: Duration = Duration::from_secs(60);
// What the question for further formats may take of it.
const MORE_FORMATS_BUDGET: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub auth: CustomAuth,
    pub generation: DialectId,
    pub more_formats: Vec<MoreFormat>,
    pub embeddings: bool,
    pub count_tokens: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fixed {
    pub server: Option<Option<ServerKind>>,
    pub auth: Option<CustomAuth>,
    pub generation: Option<DialectId>,
    pub more_formats: Option<Vec<MoreFormat>>,
    pub embeddings: Option<bool>,
    pub count_tokens: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedModel {
    pub id: String,
    pub context_limit: Option<u64>,
    pub output_limit: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detected {
    pub settings: Settings,
    pub server: Option<ServerKind>,
    pub models: Option<Vec<DetectedModel>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Generation(&'static str),
    MoreFormat(&'static str),
    MoreFormatCount(&'static str),
    Embeddings,
    CountTokens(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unreachable,
    AddressRefused,
    KeyNeeded,
    KeyRefused,
    Unreadable,
    NoApi,
    Answered(u16),
    Missing(Missing),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Present,
    Missing,
    Refused,
    Unclear,
}

impl Route {
    // A body of `{}` is refused by a route that exists before anything is generated or
    // billed; frameworks answer a route they don't have with 404, 405 or 501.
    fn of(status: u16) -> Route {
        match status {
            200..=299 | 400 | 413 | 415 | 422 => Route::Present,
            404 | 405 | 501 => Route::Missing,
            401 | 403 => Route::Refused,
            _ => Route::Unclear,
        }
    }
}

#[derive(Debug)]
enum Listing {
    Anthropic(Vec<ModelInfo>),
    OpenAi(Vec<ModelInfo>),
    Missing,
    Refused,
}

pub fn generation_path(dialect: DialectId) -> &'static str {
    match dialect {
        DialectId::OpenAiResponses => RESPONSES_PATH,
        DialectId::AnthropicMessages => MESSAGES_PATH,
        _ => CHAT_COMPLETIONS_PATH,
    }
}

pub fn counting_path(dialect: DialectId) -> Option<&'static str> {
    match dialect {
        DialectId::OpenAiResponses => Some(INPUT_TOKENS_PATH),
        DialectId::AnthropicMessages => Some(COUNT_TOKENS_PATH),
        _ => None,
    }
}

// vLLM's model card names the context window `max_model_len`, OpenRouter's and LM Studio's
// `context_length`; the OpenAI format has no field for it, so the codec keeps them as extras.
// https://docs.vllm.ai/en/latest/serving/openai_compatible_server.html
// https://openrouter.ai/docs/api-reference/list-available-models
const CONTEXT_EXTRAS: [&str; 2] = ["max_model_len", "context_length"];

// llama.cpp and TabbyAPI name the context window they serve `meta.n_ctx`, Docker Model Runner
// `dmr.context_window`.
// https://github.com/ggml-org/llama.cpp/blob/7d7f028753/tools/server/server-context.cpp#L5628
// https://github.com/theroyallab/tabbyAPI/blob/8f92fac5d9/endpoints/core/types/model.py#L40
// https://github.com/docker/model-runner/blob/5f44daac42/pkg/inference/models/api.go#L70
const NESTED_CONTEXT_EXTRAS: [(&str, &str); 2] = [("meta", "n_ctx"), ("dmr", "context_window")];

pub fn context_limit(m: &ModelInfo) -> Option<u64> {
    m.context_window
        .or_else(|| {
            CONTEXT_EXTRAS
                .iter()
                .find_map(|name| m.extras.fields.get(*name)?.get().parse().ok())
        })
        .or_else(|| {
            NESTED_CONTEXT_EXTRAS.iter().find_map(|(outer, inner)| {
                let raw = m.extras.fields.get(*outer)?;
                serde_json::from_str::<serde_json::Value>(raw.get())
                    .ok()?
                    .get(*inner)?
                    .as_u64()
            })
        })
}

fn detected(models: Vec<ModelInfo>) -> Vec<DetectedModel> {
    let mut out: Vec<DetectedModel> = models
        .into_iter()
        .map(|m| DetectedModel {
            context_limit: context_limit(&m),
            output_limit: crate::services::listed_values::output_limit(&m),
            id: m.id,
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

// Gateways of the new-api family say in their OpenAI-style listing which formats each model
// takes; the one in Anthropic's form can't, and names every model.
// https://github.com/QuantumNous/new-api/blob/main/controller/model.go
const FORMATS: &str = "supported_endpoint_types";

fn writes_no_text(id: &str) -> bool {
    let id = id.to_lowercase();
    ["embed", "bge-", "rerank", "whisper", "transcribe", "tts"]
        .iter()
        .any(|part| id.contains(part))
}

/// The generation formats the server's listing says `m` takes; `None` when it doesn't say.
pub fn formats_of(m: &ModelInfo) -> Option<Vec<DialectId>> {
    let named: Vec<String> = serde_json::from_str(m.extras.fields.get(FORMATS)?.get()).ok()?;
    Some(
        named
            .iter()
            .filter_map(|f| match f.as_str() {
                "openai" => Some(DialectId::OpenAiChat),
                "openai-response" => Some(DialectId::OpenAiResponses),
                "anthropic" => Some(DialectId::AnthropicMessages),
                _ => None,
            })
            .collect(),
    )
}

// Whether, by the server's own word, Messages can't be the one format for the models it `lists`
// in Anthropic's form while Chat Completions can. new-api writes `openai` for models that generate
// no text too; its image models say so beside it, the others only by their id.
fn needs_chat(models: &[ModelInfo], listed: &[ModelInfo]) -> bool {
    let listed: HashSet<&str> = listed.iter().map(|m| m.id.as_str()).collect();
    let (mut only_chat, mut only_messages) = (false, false);
    for m in models {
        if !listed.contains(m.id.as_str()) || writes_no_text(&m.id) {
            continue;
        }
        let Some(formats) = m
            .extras
            .fields
            .get(FORMATS)
            .and_then(|raw| serde_json::from_str::<Vec<String>>(raw.get()).ok())
        else {
            continue;
        };
        let takes = |format: &str| formats.iter().any(|f| f == format);
        if takes("image-generation") {
            continue;
        }
        match (takes("openai"), takes("anthropic")) {
            (true, false) => only_chat = true,
            (false, true) => only_messages = true,
            _ => {}
        }
    }
    only_chat && !only_messages
}

fn fill_limits(models: &mut [DetectedModel], other: Vec<ModelInfo>) {
    let named = detected(other);
    for m in models {
        if let Ok(at) = named.binary_search_by(|n| n.id.cmp(&m.id))
            && let Some(n) = named.get(at)
        {
            m.context_limit = m.context_limit.or(n.context_limit);
            m.output_limit = m.output_limit.or(n.output_limit);
        }
    }
}

struct Prober<'a> {
    state: &'a AppState,
    base_url: &'a Url,
    key: &'a SecretString,
    headers: HeaderList,
}

impl Prober<'_> {
    async fn send(
        &self,
        auth: CustomAuth,
        request: Outgoing,
    ) -> Result<(u16, HeaderList, Bytes), Failure> {
        let wait = self
            .state
            .config
            .upstream
            .first_byte_timeout
            .min(LONGEST_WAIT);
        let resp = self
            .state
            .upstream
            .send(Call {
                base_url: self.base_url,
                auth: auth.style(),
                guard: kaeso_upstream::Guard::Install,
                credential: self.key,
                sigv4: None,
                request,
                stream: false,
                timeouts: Timeouts {
                    request: wait,
                    first_byte: wait,
                    idle: wait,
                },
                max_body: self.state.config.body_limits.provider_response.as_usize(),
            })
            .await
            .map_err(|e| match e {
                UpstreamError::Refused(_) => Failure::AddressRefused,
                e => {
                    tracing::info!(error = %e, "a server Kaeso detects a custom provider's settings for did not answer");
                    Failure::Unreachable
                }
            })?;
        match resp.body {
            ResponseBody::Full(body) => Ok((resp.status, resp.headers, body)),
            ResponseBody::Stream(_) => Err(Failure::Unreadable),
        }
    }

    async fn page(
        &self,
        auth: CustomAuth,
        dialect: DialectId,
        query: &ModelsQuery,
    ) -> Result<(u16, HeaderList, Bytes), Failure> {
        let request = dispatch::encode_models_request(dialect, query).map_err(|e| {
            tracing::warn!(error = %Said(&e.message), "cannot ask a server for its model listing");
            Failure::Unreadable
        })?;
        self.send(auth, Outgoing::from(request)).await
    }

    async fn listing(&self, auth: CustomAuth) -> Result<(Listing, Option<String>), Failure> {
        let mut query = ModelsQuery::default();
        let (status, headers, body) = self
            .page(auth, DialectId::AnthropicMessages, &query)
            .await?;
        let server = headers.get("server").map(str::to_owned);
        self.listed(auth, &mut query, status, &headers, &body)
            .await
            .map(|listing| (listing, server))
    }

    // The listing without Anthropic's headers, from a server that then writes it in OpenAI's form.
    async fn openai_listing(&self, auth: CustomAuth) -> Option<Vec<ModelInfo>> {
        let (status, headers, body) = self
            .page(auth, DialectId::OpenAiChat, &ModelsQuery::default())
            .await
            .ok()?;
        let decoded = |dialect| dispatch::decode_models(dialect, status, &headers, &body).ok();
        if decoded(DialectId::AnthropicMessages).is_some_and(|l| !l.models.is_empty()) {
            return None;
        }
        decoded(DialectId::OpenAiChat).map(|l| l.models)
    }

    async fn listed(
        &self,
        auth: CustomAuth,
        query: &mut ModelsQuery,
        status: u16,
        headers: &HeaderList,
        body: &Bytes,
    ) -> Result<Listing, Failure> {
        match Route::of(status) {
            Route::Refused => return Ok(Listing::Refused),
            Route::Missing => return Ok(Listing::Missing),
            _ if !(200..300).contains(&status) => return Err(Failure::Answered(status)),
            _ => {}
        }
        if let Ok(first) =
            dispatch::decode_models(DialectId::AnthropicMessages, status, headers, body)
            && !first.models.is_empty()
        {
            let mut models = Vec::new();
            let mut page = first;
            for _ in 0..MAX_LISTING_PAGES {
                let last = page.models.last().map(|m| m.id.clone());
                models.extend(page.models);
                if !page.has_more || last.is_none() || last == query.after_id {
                    break;
                }
                query.after_id = last;
                let (status, headers, body) =
                    self.page(auth, DialectId::AnthropicMessages, query).await?;
                page =
                    dispatch::decode_models(DialectId::AnthropicMessages, status, &headers, &body)
                        .map_err(|_| Failure::Unreadable)?;
            }
            return Ok(Listing::Anthropic(models));
        }
        dispatch::decode_models(DialectId::OpenAiChat, status, headers, body)
            .map(|list| Listing::OpenAi(list.models))
            .map_err(|_| Failure::Unreadable)
    }

    async fn software(
        &self,
        auth: CustomAuth,
        listing: &Listing,
        header: Option<&str>,
    ) -> Option<ServerKind> {
        let owners = match listing {
            Listing::Anthropic(m) | Listing::OpenAi(m) => m.as_slice(),
            Listing::Missing | Listing::Refused => &[],
        }
        .iter()
        .filter_map(|m| m.owned_by.as_deref());
        if let Some(kind) = servers::recognize(owners, header) {
            return Some(kind);
        }
        for (kind, probe) in servers::probes() {
            let asked = self
                .send(
                    auth,
                    Outgoing {
                        method: "GET",
                        path: probe.path.to_owned(),
                        headers: HeaderList::default(),
                        body: Bytes::new(),
                    },
                )
                .await;
            if let Ok((200, _, body)) = asked
                && probe.answer.matches(&body)
            {
                return Some(kind);
            }
        }
        None
    }

    async fn route(&self, auth: CustomAuth, path: &str) -> Result<Route, Failure> {
        let (status, _, _) = self
            .send(
                auth,
                Outgoing {
                    method: "POST",
                    path: path.to_owned(),
                    headers: self.headers.clone(),
                    body: Bytes::from_static(b"{}"),
                },
            )
            .await?;
        Ok(Route::of(status))
    }

    async fn serves(&self, auth: CustomAuth, path: &str) -> Result<bool, Failure> {
        Ok(self.route(auth, path).await? == Route::Present)
    }

    async fn offers(&self, auth: CustomAuth, path: &str) -> Result<bool, Failure> {
        match self.serves(auth, path).await {
            Err(Failure::Unreachable) => Ok(false),
            served => served,
        }
    }

    async fn accepting(
        &self,
        auths: &[CustomAuth],
        refused: CustomAuth,
        path: &str,
    ) -> Result<Option<CustomAuth>, Failure> {
        for &auth in auths.iter().filter(|&&a| a != refused) {
            if self.route(auth, path).await? != Route::Refused {
                return Ok(Some(auth));
            }
        }
        Ok(None)
    }

    async fn unlisted(&self, auths: &[CustomAuth]) -> Result<(CustomAuth, DialectId), Failure> {
        let mut refused = false;
        for &auth in auths {
            for dialect in [
                DialectId::OpenAiChat,
                DialectId::OpenAiResponses,
                DialectId::AnthropicMessages,
            ] {
                match self.route(auth, generation_path(dialect)).await? {
                    Route::Present => return Ok((auth, dialect)),
                    Route::Refused => refused = true,
                    Route::Missing | Route::Unclear => {}
                }
            }
        }
        Err(if refused {
            Failure::KeyRefused
        } else {
            Failure::NoApi
        })
    }

    // What `path` answers, unless it takes longer than `until`.
    async fn answer_by(&self, until: Instant, auth: CustomAuth, path: &str) -> Route {
        match tokio::time::timeout_at(until, self.route(auth, path)).await {
            Ok(Ok(route)) => route,
            Ok(Err(_)) | Err(_) => Route::Unclear,
        }
    }

    // The formats that answer besides `generation`, and whether one of them refused the key. All
    // are asked at once, and one without an answer in time isn't offered: a server that hangs on
    // paths it doesn't know is found all the same.
    async fn more_formats(
        &self,
        until: Instant,
        auth: CustomAuth,
        generation: DialectId,
    ) -> (Vec<MoreFormat>, bool) {
        let asked = GENERATION_DIALECTS
            .into_iter()
            .filter(|d| *d != generation)
            .map(|format| async move {
                let counts = async {
                    match counting_path(format) {
                        Some(path) => self.answer_by(until, auth, path).await == Route::Present,
                        None => false,
                    }
                };
                let route = self.answer_by(until, auth, generation_path(format));
                let (route, count_tokens) = tokio::join!(route, counts);
                (
                    route,
                    MoreFormat {
                        format,
                        count_tokens,
                    },
                )
            });
        let answers = futures::future::join_all(asked).await;
        let refused = answers.iter().any(|(route, _)| *route == Route::Refused);
        let found = answers
            .into_iter()
            .filter_map(|(route, m)| (route == Route::Present).then_some(m))
            .collect();
        (found, refused)
    }

    async fn check_formats(&self, auth: CustomAuth, given: &[MoreFormat]) -> Result<(), Failure> {
        for m in given {
            let path = generation_path(m.format);
            match self.route(auth, path).await? {
                Route::Missing => return Err(Failure::Missing(Missing::MoreFormat(path))),
                Route::Refused => return Err(Failure::KeyRefused),
                Route::Present | Route::Unclear => {}
            }
            if m.count_tokens
                && let Some(path) = counting_path(m.format)
                && self.route(auth, path).await? == Route::Missing
            {
                return Err(Failure::Missing(Missing::MoreFormatCount(path)));
            }
        }
        Ok(())
    }

    async fn generation(&self, auth: CustomAuth, listing: &Listing) -> Result<DialectId, Failure> {
        if matches!(listing, Listing::Anthropic(_)) {
            if self.route(auth, MESSAGES_PATH).await? == Route::Missing
                && self.serves(auth, CHAT_COMPLETIONS_PATH).await?
            {
                return Ok(DialectId::OpenAiChat);
            }
            return Ok(DialectId::AnthropicMessages);
        }
        if self.route(auth, CHAT_COMPLETIONS_PATH).await? != Route::Missing {
            return Ok(DialectId::OpenAiChat);
        }
        if self.serves(auth, RESPONSES_PATH).await? {
            return Ok(DialectId::OpenAiResponses);
        }
        if self.serves(auth, MESSAGES_PATH).await? {
            return Ok(DialectId::AnthropicMessages);
        }
        Ok(DialectId::OpenAiChat)
    }
}

pub async fn detect(
    state: &AppState,
    base_url: &Url,
    key: Option<&SecretString>,
    fixed: Fixed,
) -> Result<Detected, Failure> {
    tokio::time::timeout(DETECTION_BUDGET, settings(state, base_url, key, fixed))
        .await
        .unwrap_or(Err(Failure::Unreachable))
}

async fn settings(
    state: &AppState,
    base_url: &Url,
    key: Option<&SecretString>,
    fixed: Fixed,
) -> Result<Detected, Failure> {
    let auths: Vec<CustomAuth> = match (fixed.auth, key) {
        (Some(CustomAuth::None), _) => vec![CustomAuth::None],
        (Some(_), None) => return Err(Failure::KeyNeeded),
        (Some(auth), Some(_)) => vec![auth],
        (None, Some(_)) => vec![CustomAuth::Bearer, CustomAuth::XApiKey],
        (None, None) => vec![CustomAuth::None],
    };
    let none = SecretString::from(String::new());
    let headers =
        dispatch::encode_models_request(DialectId::AnthropicMessages, &ModelsQuery::default())
            .map(|r| r.headers)
            .unwrap_or_default()
            .with("content-type", "application/json");
    let prober = Prober {
        state,
        base_url,
        key: key.unwrap_or(&none),
        headers,
    };
    let refusal = if key.is_some() {
        Failure::KeyRefused
    } else {
        Failure::KeyNeeded
    };

    let mut listed = None;
    for &auth in &auths {
        match prober.listing(auth).await? {
            (Listing::Refused, _) => {}
            (listing, header) => {
                listed = Some((auth, listing, header));
                break;
            }
        }
    }
    let Some((mut auth, listing, header)) = listed else {
        return Err(refusal);
    };
    let (other, only_chat) = match &listing {
        Listing::Anthropic(listed) => {
            let other = prober.openai_listing(auth).await;
            let only_chat = other.as_deref().is_some_and(|m| needs_chat(m, listed));
            (other, only_chat)
        }
        _ => (None, false),
    };
    let chat = fixed.generation.is_none()
        && only_chat
        && prober.offers(auth, CHAT_COMPLETIONS_PATH).await?;
    if !chat
        && fixed.auth.is_none()
        && auth == CustomAuth::Bearer
        && matches!(listing, Listing::Anthropic(_))
        && matches!(
            prober.listing(CustomAuth::XApiKey).await,
            Ok((Listing::Anthropic(_), _))
        )
    {
        auth = CustomAuth::XApiKey;
    }

    let server = match fixed.server {
        Some(server) => server,
        None => prober.software(auth, &listing, header.as_deref()).await,
    };

    let (mut auth, generation, models) = match listing {
        Listing::Missing => match fixed.generation {
            Some(g) => (auth, g, None),
            None => {
                let (auth, g) = prober.unlisted(&auths).await.map_err(|e| match e {
                    Failure::KeyRefused => refusal,
                    e => e,
                })?;
                (auth, g, None)
            }
        },
        listing => {
            let g = match fixed.generation {
                Some(g) => g,
                None if chat => DialectId::OpenAiChat,
                None => prober.generation(auth, &listing).await?,
            };
            let mut models = match listing {
                Listing::Anthropic(m) | Listing::OpenAi(m) => Some(detected(m)),
                Listing::Missing | Listing::Refused => None,
            };
            if let (Some(models), Some(other)) = (&mut models, other) {
                fill_limits(models, other);
            }
            (auth, g, models)
        }
    };

    let path = generation_path(generation);
    match prober.route(auth, path).await? {
        Route::Missing if fixed.generation.is_some() => {
            return Err(Failure::Missing(Missing::Generation(path)));
        }
        Route::Refused => {
            let candidates = if fixed.auth.is_some() {
                &[][..]
            } else {
                &auths[..]
            };
            auth = prober
                .accepting(candidates, auth, path)
                .await?
                .ok_or(refusal)?;
        }
        Route::Present | Route::Unclear | Route::Missing => {}
    }

    let more_formats = match fixed.more_formats {
        Some(mut given) => {
            given.retain(|m| m.format != generation);
            prober.check_formats(auth, &given).await?;
            given
        }
        None => {
            let until = Instant::now() + MORE_FORMATS_BUDGET;
            let (found, refused) = prober.more_formats(until, auth, generation).await;
            // Some gateways take `x-api-key` on Messages alone and Bearer everywhere; all formats
            // share one style, so the one more of them take wins.
            let by_bearer = if refused && fixed.auth.is_none() && auth == CustomAuth::XApiKey {
                let (first, (more, _)) = tokio::join!(
                    prober.answer_by(until, CustomAuth::Bearer, path),
                    prober.more_formats(until, CustomAuth::Bearer, generation)
                );
                if first == Route::Present {
                    more
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            if by_bearer.len() > found.len() {
                auth = CustomAuth::Bearer;
                by_bearer
            } else {
                found
            }
        }
    };

    let embeddings = match fixed.embeddings {
        Some(false) => false,
        Some(true) => {
            if prober.route(auth, EMBEDDINGS_PATH).await? == Route::Missing {
                return Err(Failure::Missing(Missing::Embeddings));
            }
            true
        }
        None => prober.offers(auth, EMBEDDINGS_PATH).await?,
    };

    let count_tokens = match (counting_path(generation), fixed.count_tokens) {
        (None, _) | (_, Some(false)) => false,
        (Some(path), Some(true)) => {
            if prober.route(auth, path).await? == Route::Missing {
                return Err(Failure::Missing(Missing::CountTokens(path)));
            }
            true
        }
        (Some(path), None) => prober.offers(auth, path).await?,
    };

    Ok(Detected {
        settings: Settings {
            auth,
            generation,
            more_formats,
            embeddings,
            count_tokens,
        },
        server,
        models,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_counts_as_served_when_it_refuses_an_empty_body() {
        for status in [200, 400, 413, 415, 422] {
            assert_eq!(Route::of(status), Route::Present, "{status}");
        }
        for status in [404, 405, 501] {
            assert_eq!(Route::of(status), Route::Missing, "{status}");
        }
        for status in [401, 403] {
            assert_eq!(Route::of(status), Route::Refused, "{status}");
        }
        for status in [302, 429, 500, 502] {
            assert_eq!(Route::of(status), Route::Unclear, "{status}");
        }
    }

    #[test]
    fn a_listing_names_the_context_window_flat_or_nested_as_its_server_writes_it() {
        let model = |json: &str| -> ModelInfo {
            dispatch::decode_models(
                DialectId::OpenAiChat,
                200,
                &HeaderList::default(),
                &Bytes::from(format!(r#"{{"object":"list","data":[{json}]}}"#)),
            )
            .unwrap()
            .models
            .remove(0)
        };
        let llama_cpp = model(
            r#"{"id":"ggml-org/Qwen3-0.6B-GGUF","object":"model","owned_by":"llamacpp","meta":{"n_ctx":40960,"n_ctx_train":40960}}"#,
        );
        assert_eq!(context_limit(&llama_cpp), Some(40960));
        let docker = model(
            r#"{"id":"ai/smollm2","object":"model","owned_by":"docker","dmr":{"context_window":8192}}"#,
        );
        assert_eq!(context_limit(&docker), Some(8192));
        let vllm = model(r#"{"id":"m","object":"model","owned_by":"vllm","max_model_len":131072}"#);
        assert_eq!(context_limit(&vllm), Some(131072));
        let none = model(r#"{"id":"m","object":"model","owned_by":"library","meta":"text"}"#);
        assert_eq!(context_limit(&none), None);
    }

    #[test]
    fn every_generation_format_names_its_path_and_only_two_count_tokens() {
        assert_eq!(
            generation_path(DialectId::OpenAiChat),
            "/v1/chat/completions"
        );
        assert_eq!(generation_path(DialectId::OpenAiResponses), "/v1/responses");
        assert_eq!(
            generation_path(DialectId::AnthropicMessages),
            "/v1/messages"
        );
        assert_eq!(counting_path(DialectId::OpenAiChat), None);
        assert_eq!(
            counting_path(DialectId::OpenAiResponses),
            Some("/v1/responses/input_tokens")
        );
        assert_eq!(
            counting_path(DialectId::AnthropicMessages),
            Some("/v1/messages/count_tokens")
        );
    }
}

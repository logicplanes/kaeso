//! ElevenLabs' realtime WebSocket APIs for ElevenLabs-format apps: text to speech input
//! streaming and its multi-context form, the text to dialogue sockets, and realtime speech to
//! text. Sessions are measured by their characters or their audio's length; messages pass
//! between the app and ElevenLabs as they are, except the credentials an app's first message
//! names and the key fragments ElevenLabs' errors quote.

use axum::extract::ws::{self, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection};
use axum::extract::{Extension, OriginalUri, State};
use axum::http::HeaderMap;
use axum::response::Response;
use bytes::Bytes;
use kaeso_codecs::elevenlabs::realtime::{self as rt, RealtimeApi};
use kaeso_core::catalogue::Effective;
use kaeso_core::catalogue::resolve::{ResolveError, Resolved};
use kaeso_core::cost::MediaUnits;
use kaeso_core::id::RequestId;
use kaeso_core::limits::WorstCase;
use kaeso_kpp::{DialectId, ErrorKind, KppError, RequestKind, Usage};
use kaeso_upstream::ws::Message;
use secrecy::SecretString;
use time::OffsetDateTime;
use url::Url;

use super::{MAX_SESSION, Opened, Relay, ToApp, ToProvider};
use crate::http::client_ip::ClientIp;
use crate::model_api::errors::{Served, error, respond};
use crate::model_api::hooks::{Admission, Caller, Realtime};
use crate::state::AppState;

const D: DialectId = DialectId::ElevenLabs;

// ElevenLabs suggests realtime audio chunks of a fraction of a second; a mebibyte of base64 holds
// over 15 seconds of 16 kHz PCM, and a text message is far smaller.
const MAX_MESSAGE: usize = 1 << 20;

fn refuse(err: &KppError) -> Response {
    respond(D, err, &Served::default())
}

/// `GET` on an ElevenLabs realtime path, upgraded to a WebSocket.
pub(in crate::model_api) async fn socket(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let Some((api, voice)) = RealtimeApi::from_path(uri.path()) else {
        return refuse(&error(
            ErrorKind::NotFound,
            404,
            format!("Kaeso does not serve `{}`.", uri.path()),
        ));
    };
    let Ok(upgrade) = upgrade else {
        return refuse(&error(
            ErrorKind::InvalidRequest,
            400,
            format!("Open `{}` as a WebSocket.", uri.path()),
        ));
    };
    let opening = match Opening::new(
        state,
        request_id,
        ip,
        api,
        voice,
        uri.query().unwrap_or(""),
        &headers,
    ) {
        Ok(o) => o,
        Err(e) => return refuse(&e),
    };
    let upgrade = upgrade
        .max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE);
    match crate::model_api::auth::presented(&headers).filter(|s| !s.is_empty()) {
        Some(secret) => match opening.open(SecretString::from(secret)).await {
            Ok(session) => upgrade.on_upgrade(move |client| session.run(client, None)),
            Err(e) => refuse(&e),
        },
        None if api.takes_key_in_first_message() => {
            upgrade.on_upgrade(move |client| opening.open_from_first_message(client))
        }
        None => refuse(&crate::model_api::auth::missing_key()),
    }
}

/// A session's request before the app's key is checked.
struct Opening {
    state: AppState,
    request_id: RequestId,
    ip: ClientIp,
    api: RealtimeApi,
    voice: Option<String>,
    model: String,
    query: Vec<(String, String)>,
    user_agent: Option<String>,
    trace: Option<crate::services::otel::TraceParent>,
    started_at: OffsetDateTime,
}

fn param_error(message: impl Into<String>, param: &'static str) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

/// A session that is open, with the relay that serves it.
struct Session {
    opened: Opened,
    relay: Speaking,
}

impl Session {
    async fn run(self, client: WebSocket, first: Option<rt::ClientMessage>) {
        let mut relay = self.relay;
        let first = first.map(|read| {
            relay.measured.add(&read, relay.format.as_deref());
            Message::text(read.forwarded)
        });
        super::run(self.opened, relay, client, first).await;
    }
}

impl Opening {
    fn new(
        state: AppState,
        request_id: RequestId,
        ip: ClientIp,
        api: RealtimeApi,
        voice: Option<String>,
        query: &str,
        headers: &HeaderMap,
    ) -> Result<Opening, KppError> {
        let query: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        if let Some((k, _)) = query
            .iter()
            .find(|(k, _)| rt::CREDENTIAL_PARAMS.contains(&k.as_str()))
        {
            return Err(error(
                ErrorKind::Authentication,
                401,
                format!(
                    "Kaeso takes no `{k}` in the address; send a Kaeso API key as `xi-api-key`."
                ),
            ));
        }
        let model = query
            .iter()
            .find(|(k, _)| k == "model_id")
            .map(|(_, v)| v.clone())
            .filter(|m| !m.is_empty())
            .ok_or_else(|| {
                param_error(
                    "Name the model in `model_id`, so Kaeso knows its price and limits.",
                    "model_id",
                )
            })?;
        api.path(voice.as_deref())?;
        if api == RealtimeApi::SpeechToText {
            rt::checked_stt_audio_format(
                query
                    .iter()
                    .filter(|(k, _)| k == "audio_format")
                    .map(|(_, v)| v.as_str()),
            )?;
        }
        let now = state.clock.now();
        Ok(Opening {
            state,
            request_id,
            ip,
            api,
            voice,
            model,
            query,
            user_agent: headers
                .get(axum::http::header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
            trace: crate::services::otel::TraceParent::from_headers(headers),
            started_at: now,
        })
    }

    async fn open_from_first_message(self, mut client: WebSocket) {
        let api = self.api;
        let first = match tokio::time::timeout(
            self.state.config.upstream.first_byte_timeout,
            client.recv(),
        )
        .await
        {
            Ok(Some(Ok(ws::Message::Text(text)))) => text,
            _ => {
                return refuse_in_socket(&mut client, api, &crate::model_api::auth::missing_key())
                    .await;
            }
        };
        let read = match rt::read_client_message(api, first.as_str()) {
            Ok(r) => r,
            Err(e) => return refuse_in_socket(&mut client, api, &e).await,
        };
        let Some(secret) = read.credential.clone() else {
            return refuse_in_socket(&mut client, api, &crate::model_api::auth::missing_key())
                .await;
        };
        match self.open(SecretString::from(secret)).await {
            Ok(session) => session.run(client, Some(read)).await,
            Err(e) => refuse_in_socket(&mut client, api, &e).await,
        }
    }

    // The speech the socket makes, or the audio it hears.
    fn kind(&self) -> RequestKind {
        if self.api.speaks() {
            RequestKind::Speech
        } else {
            RequestKind::Transcription
        }
    }

    async fn open(self, secret: SecretString) -> Result<Session, KppError> {
        let state = &self.state;
        let key = crate::model_api::auth::authenticate_secret(
            state,
            secrecy::ExposeSecret::expose_secret(&secret),
            self.ip.0,
        )
        .await?;
        let models = crate::model_api::listing::project_models(
            state,
            key.project_id,
            Some(key.id),
            key.service_account_id,
        )
        .await?;
        let not_found = || {
            error(
                ErrorKind::NotFound,
                404,
                format!(
                    "The model `{}` does not exist or this key may not use it.",
                    self.model
                ),
            )
            .with_param("model_id")
        };
        let access = models.access(Some(key.id), key.user_id, key.service_account_id);
        let entry = match models.catalogue.resolve(&self.model) {
            Ok(Resolved::Model(entry, _)) => entry,
            Ok(Resolved::Alias(alias)) if !crate::model_api::pipeline::usable(alias, &access) => {
                return Err(not_found());
            }
            Ok(Resolved::Alias(_)) => {
                return Err(param_error(
                    "Aliases don't route realtime sessions; name an ElevenLabs model in `model_id`.",
                    "model_id",
                ));
            }
            Err(ref e @ ResolveError::Unreadable { ref models, .. }) => {
                let refused =
                    crate::model_api::pipeline::unreadable_alias(&self.model, e, models, &access);
                return Err(refused.with_param("model_id"));
            }
            Err(_) => return Err(not_found()),
        };
        if !access.allows(entry.id) {
            return Err(not_found());
        }
        let eff = crate::services::catalogue::effective(state, entry, &models.providers)
            .filter(|e| e.provider.custom().is_none() && e.provider.id() == "elevenlabs")
            .ok_or_else(|| {
                param_error(
                    format!(
                        "`{}` is not an ElevenLabs model; realtime sessions reach ElevenLabs only.",
                        self.model
                    ),
                    "model_id",
                )
            })?;
        let fits = if self.api.speaks() {
            eff.fields
                .output_modalities
                .as_ref()
                .is_none_or(|m| m.iter().any(|x| x == "audio"))
        } else {
            eff.fields
                .input_modalities
                .as_ref()
                .is_none_or(|m| m.iter().any(|x| x == "audio"))
        };
        if !fits {
            return Err(param_error(
                format!(
                    "`{}` does not serve this socket; pick a model that does.",
                    self.model
                ),
                "model_id",
            ));
        }
        let caller = Caller {
            org_id: key.org_id,
            project_id: key.project_id,
            key_id: Some(key.id),
            user_id: key.user_id,
            service_account_id: key.service_account_id,
        };
        let kind = self.kind();
        let admission = Admission {
            request_id: self.request_id,
            caller: caller.clone(),
            catalogue_model_id: entry.id,
            model_id: eff.model_id.clone(),
            further: Vec::new(),
            provider: crate::model_api::hooks::Serving::of(&eff.provider),
            kind,
            at: self.started_at,
            timeout: MAX_SESSION,
            // A session is one request to request budgets; its tokens and spend have no bound.
            worst: WorstCase {
                requests: 1,
                ..WorstCase::default()
            },
            spend_bounded: false,
            unpriced: kaeso_core::cost::unpriced_model(
                &eff.fields,
                &eff.by_hand,
                kind,
                &eff.model_id,
            ),
            sends_audio: kind == RequestKind::Transcription,
            runs_searches: false,
            session: None,
        };
        let reservation = state
            .limits
            .admit(state, &admission)
            .await
            .map_err(crate::model_api::pipeline::limited)?;
        let (credential_id, opened) = match self.dial(&key, &eff).await {
            Ok(opened) => opened,
            Err(e) => {
                state
                    .limits
                    .release(state, &reservation, &self.request_id.to_string())
                    .await;
                return Err(e);
            }
        };
        let entry_id = entry.id;
        let format = self.audio_format();
        let mut outcome = self.entry(&caller, entry_id, &eff);
        outcome.credential_id = Some(credential_id);
        outcome.limits = crate::services::limits::known_to(&self.state, &caller).await;
        Ok(Session {
            relay: Speaking {
                api: self.api,
                format,
                measured: Measured::default(),
            },
            opened: Opened {
                state: self.state,
                request_id: self.request_id,
                ip: self.ip,
                secret,
                project: None,
                caller,
                catalogue_model_id: entry_id,
                eff,
                reservation,
                upstream: opened,
                entry: outcome,
            },
        })
    }

    async fn dial(
        &self,
        key: &kaeso_store::pg::keys::KeyAuth,
        eff: &Effective,
    ) -> Result<(uuid::Uuid, kaeso_upstream::ws::Socket), KppError> {
        let (credential_id, credential) = super::credential(&self.state, key, eff).await?;
        let url = self.upstream_url(eff)?;
        let socket = super::dial(
            &self.state,
            eff,
            &url,
            ("xi-api-key", &credential),
            MAX_MESSAGE,
            || {
                error(
                    ErrorKind::InvalidRequest,
                    400,
                    "ElevenLabs refused to open the socket; check its query parameters.",
                )
            },
        )
        .await
        .map_err(|refused| refused.err)?;
        Ok((credential_id, socket))
    }

    fn upstream_url(&self, eff: &Effective) -> Result<Url, KppError> {
        let mut url = super::socket_url(&self.state, eff)?;
        url.set_path(&self.api.path(self.voice.as_deref())?);
        let mut pairs = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &self.query {
            let v = if k == "model_id" { &eff.model_id } else { v };
            pairs.append_pair(k, v);
        }
        url.set_query(Some(&pairs.finish()));
        Ok(url)
    }

    fn audio_format(&self) -> Option<String> {
        if self.api.speaks() {
            self.query
                .iter()
                .find(|(k, _)| k == "output_format")
                .map(|(_, v)| v.clone())
        } else {
            rt::checked_stt_audio_format(
                self.query
                    .iter()
                    .filter(|(k, _)| k == "audio_format")
                    .map(|(_, v)| v.as_str()),
            )
            .ok()
        }
    }

    fn entry(
        &self,
        caller: &Caller,
        catalogue_model_id: uuid::Uuid,
        eff: &Effective,
    ) -> crate::model_api::hooks::Outcome {
        let mut out = crate::model_api::pipeline::blank_outcome(self.request_id);
        out.caller = Some(caller.clone());
        out.ingress = D;
        out.kind = self.kind();
        out.egress = Some(D);
        out.provider = Some(eff.provider.metric_label());
        out.requested_model = Some(self.model.clone());
        out.catalogue_model_id = Some(catalogue_model_id);
        out.model_id = Some(eff.model_id.clone());
        out.response_model = Some(eff.model_id.clone());
        out.prices = Some(eff.fields.clone());
        out.price_origin = Some(eff.price.clone());
        out.stream = true;
        out.status = 101;
        out.started_at = self.started_at;
        out.user_agent.clone_from(&self.user_agent);
        out.trace.clone_from(&self.trace);
        out.client_ip = self.ip.0;
        out.realtime = Some(Realtime::ElevenLabs(self.api));
        out
    }
}

async fn refuse_in_socket(client: &mut WebSocket, api: RealtimeApi, err: &KppError) {
    let clean = crate::model_api::pipeline::without_key_fragments(err.clone());
    super::close_with(client, rt::error_message(api, &clean), &clean.message).await;
}

fn scrub_provider_text(text: &str) -> Option<String> {
    if !text.contains("\"error\"") && !text.contains("\"detail\"") && !text.contains("\"code\"") {
        return None;
    }
    let mut v: serde_json::Value = serde_json::from_str(text).ok()?;
    let has_error = v.get("error").is_some_and(|e| !e.is_null())
        || v.get("detail").is_some_and(|d| !d.is_null())
        || (v.get("message").is_some_and(|m| !m.is_null())
            && v.get("code").is_some_and(|c| !c.is_null()));
    if !has_error {
        return None;
    }
    kaeso_core::secret::redact_json(&mut v);
    Some(v.to_string())
}

#[derive(Default)]
struct Measured {
    characters: u64,
    audio_ms: u64,
    audio_rem: u64,
}

impl Measured {
    fn add(&mut self, read: &rt::ClientMessage, audio_format: Option<&str>) {
        self.characters = self.characters.saturating_add(read.characters);
        let per_second = match (read.sample_rate, audio_format) {
            (Some(rate), Some(f)) if rate > 0 && f.starts_with("pcm") => {
                rt::bytes_per_second(f).map(|fmt| u64::from(rate).saturating_mul(2).min(fmt))
            }
            (_, Some(f)) => rt::bytes_per_second(f),
            _ => None,
        };
        if let Some(per_second) = per_second.filter(|p| *p > 0)
            && read.audio_bytes > 0
        {
            let scaled = read
                .audio_bytes
                .saturating_mul(1000)
                .saturating_add(self.audio_rem);
            self.audio_ms = self.audio_ms.saturating_add(scaled / per_second);
            self.audio_rem = scaled % per_second;
        }
    }

    fn units(&self, format: Option<String>) -> MediaUnits {
        let input_ms = if self.audio_ms == 0 && self.audio_rem > 0 {
            1
        } else {
            self.audio_ms
        };
        MediaUnits {
            characters: self.characters,
            input_ms,
            format,
            measured: input_ms > 0,
            ..MediaUnits::default()
        }
    }
}

/// What an ElevenLabs session does with its messages: it measures what the app sends.
struct Speaking {
    api: RealtimeApi,
    format: Option<String>,
    measured: Measured,
}

impl Relay for Speaking {
    fn on_app(&mut self, text: ws::Utf8Bytes) -> ToProvider {
        match rt::read_client_message(self.api, text.as_str()) {
            Ok(read) => {
                self.measured.add(&read, self.format.as_deref());
                ToProvider::Send(Message::text(read.forwarded))
            }
            Err(e) => ToProvider::End(e),
        }
    }

    fn on_app_binary(&mut self, bytes: Bytes) -> ToProvider {
        ToProvider::Send(Message::binary(bytes))
    }

    fn on_provider(&mut self, text: kaeso_upstream::ws::Utf8Bytes) -> ToApp {
        let message = match scrub_provider_text(text.as_str()) {
            Some(cleaned) => ws::Message::Text(cleaned.into()),
            None => super::returned(text),
        };
        ToApp::Send {
            message,
            settle: false,
        }
    }

    fn on_provider_binary(&mut self, bytes: Bytes) -> ToApp {
        ToApp::Send {
            message: ws::Message::Binary(bytes),
            settle: false,
        }
    }

    fn used(&self) -> (Usage, Option<MediaUnits>) {
        (
            Usage::default(),
            Some(self.measured.units(self.format.clone())),
        )
    }

    fn too_large(&self) -> KppError {
        error(
            ErrorKind::RequestTooLarge,
            413,
            "A message may be at most 1 MiB; send audio in smaller pieces.",
        )
    }

    fn closing(&mut self, err: &KppError) -> (String, u16) {
        rt::error_message(self.api, err)
    }

    fn finish(self, _: &mut crate::model_api::hooks::Outcome) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_is_measured_by_its_format_and_rate() {
        let mut m = Measured::default();
        let chunk = rt::read_client_message(
            RealtimeApi::SpeechToText,
            r#"{"message_type":"input_audio_chunk","audio_base_64":"AAAAAAAAAAAA","sample_rate":4}"#,
        )
        .unwrap();
        m.add(&chunk, Some("pcm_16000"));
        assert_eq!(m.audio_ms, 1125, "9 bytes at 4 Hz, 2 bytes a sample");
        let mut u = Measured::default();
        u.add(&chunk, Some("ulaw_8000"));
        assert_eq!(u.audio_ms, 1);
        let mut none = Measured::default();
        none.add(&chunk, None);
        assert_eq!(none.audio_ms, 0);
    }

    #[test]
    fn provider_error_frames_drop_key_fragments_and_leave_audio_untouched() {
        assert!(scrub_provider_text(r#"{"audio":"AAAA","isFinal":false}"#).is_none());
        assert!(
            scrub_provider_text(r#"{"message_type":"committed_transcript","text":"ok"}"#).is_none()
        );
        for raw in [
            r#"{"message_type":"quota_exceeded","error":"Quota exceeded for sk_1234567890abcdef in org-AbCdEf123456."}"#,
            r#"{"detail":{"status":"invalid_api_key","message":"Rejected sk_1234567890abcdef in org-AbCdEf123456."}}"#,
            r#"{"code":1008,"message":"Rejected sk_1234567890abcdef in org-AbCdEf123456."}"#,
        ] {
            let err = scrub_provider_text(raw).unwrap();
            assert!(!err.contains("1234567890abcdef"), "{err}");
            assert!(!err.contains("AbCdEf123456"), "{err}");
        }
    }
}

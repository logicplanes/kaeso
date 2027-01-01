pub(crate) mod accounts;
mod affinity;
pub mod auth;
mod batch_limits;
pub(crate) mod batches;
pub mod client_session;
mod elevenlabs;
pub mod errors;
mod feedback;
pub mod gemini;
pub(crate) mod generations;
pub mod hooks;
pub mod in_flight;
mod input_count;
mod labels;
mod limit_headers;
mod links;
pub mod listing;
mod media;
pub mod memory;
mod message_batches;
pub mod pipeline;
mod realtime;
mod stored_responses;
mod stream;
pub mod videos;

use axum::Router;
use axum::body::Body;
use axum::extract::{Extension, OriginalUri, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::Response;
use axum::routing::{get, post};
use kaeso_codecs::dispatch;
use kaeso_core::id::RequestId;
use kaeso_kpp::{DialectId, ErrorKind, ImageOperation, RequestKind, TranscriptionOperation};

use self::errors::{Served, error, respond};
use self::pipeline::Incoming;
use crate::http::client_ip::ClientIp;
use crate::state::AppState;

// `Box::pin(f(..))` builds the future on the stack and then copies all of it, with room for every
// state it will pass through (tens of kilobytes for an attempt), into its box. The compiler leaves
// the copy out when a call that can't unwind returns the future straight into the box. Neither
// function is inlined, so that call is there whatever a profile makes of the callers; the largest
// constructors carry the same mark as a second guard. `start` must do nothing else that can unwind,
// such as clone a `String`: do that before. No rule of the language promises any of this, so
// `scripts/benchmark/count-copies.sh` counts the copies in the finished program.
#[inline(never)]
pub(crate) fn in_box<F: std::future::Future>(start: impl FnOnce() -> F) -> std::pin::Pin<Box<F>> {
    Box::into_pin(made_in_box(start))
}

#[inline(never)]
pub(crate) fn made_in_box<T>(make: impl FnOnce() -> T) -> Box<T> {
    Box::write(Box::new_uninit(), returned(make))
}

#[inline(never)]
fn returned<T>(make: impl FnOnce() -> T) -> T {
    make()
}

async fn serve(
    state: AppState,
    ingress: DialectId,
    kind: RequestKind,
    request_id: RequestId,
    client_ip: ClientIp,
    req: Request,
) -> Response {
    serve_call(
        state,
        ingress,
        kind,
        request_id,
        client_ip,
        req,
        Media::None,
    )
    .await
}

/// The operation a media endpoint's path names.
#[derive(Clone, Copy)]
enum Media {
    None,
    Image(ImageOperation),
    Transcription(TranscriptionOperation),
    Decision,
}

async fn serve_call(
    state: AppState,
    ingress: DialectId,
    kind: RequestKind,
    request_id: RequestId,
    client_ip: ClientIp,
    req: Request,
    media: Media,
) -> Response {
    let (parts, body) = req.into_parts();
    let limits = &state.config.body_limits;
    let (max_body, image, transcription) = match media {
        Media::Image(op) => (limits.images.as_usize(), Some(op), None),
        Media::Transcription(op) => (limits.audio.as_usize(), None, Some(op)),
        Media::Decision => (limits.decisions.as_usize(), None, None),
        Media::None => (limits.model_api.as_usize(), None, None),
    };
    pipeline::serve(
        state,
        Incoming {
            http1: parts.version < axum::http::Version::HTTP_2,
            ingress,
            kind,
            headers: parts.headers,
            body,
            request_id,
            client_ip: client_ip.0,
            caller: None,
            source: hooks::Source::Api,
            stream_only: false,
            max_body,
            alias: None,
            gemini: None,
            image,
            transcription,
            elevenlabs: None,
            video: None,
            generation: None,
            eval_run: None,
            classifying: None,
        },
    )
    .await
}

macro_rules! image_endpoint {
    ($name:ident, $operation:expr) => {
        async fn $name(
            State(state): State<AppState>,
            Extension(id): Extension<RequestId>,
            ip: ClientIp,
            req: Request,
        ) -> Response {
            let kind = RequestKind::Image;
            serve_call(
                state,
                DialectId::OpenAiImages,
                kind,
                id,
                ip,
                req,
                Media::Image($operation),
            )
            .await
        }
    };
}

macro_rules! transcription_endpoint {
    ($name:ident, $operation:expr) => {
        async fn $name(
            State(state): State<AppState>,
            Extension(id): Extension<RequestId>,
            ip: ClientIp,
            req: Request,
        ) -> Response {
            serve_call(
                state,
                DialectId::OpenAiTranscriptions,
                RequestKind::Transcription,
                id,
                ip,
                req,
                Media::Transcription($operation),
            )
            .await
        }
    };
}

macro_rules! decision_endpoint {
    ($name:ident, $dialect:expr) => {
        async fn $name(
            State(state): State<AppState>,
            Extension(id): Extension<RequestId>,
            ip: ClientIp,
            req: Request,
        ) -> Response {
            serve_call(
                state,
                $dialect,
                RequestKind::Decide,
                id,
                ip,
                req,
                Media::Decision,
            )
            .await
        }
    };
}

decision_endpoint!(openai_decisions, DialectId::OpenAiDecisions);
decision_endpoint!(systemone, DialectId::SystemOne);

// `/v1/decisions` is OpenAI's Decisions API, and the path google-genai 3 posts Gemini's to by
// default; the key header tells them apart, never the body.
async fn decisions(
    state: State<AppState>,
    id: Extension<RequestId>,
    ip: ClientIp,
    OriginalUri(uri): OriginalUri,
    req: Request,
) -> Response {
    let (mut parts, body) = req.into_parts();
    let pairs = gemini::lift_query(&uri, &mut parts.headers);
    if gemini::speaks_gemini(&parts.headers) {
        return gemini::decide(state.0, id.0, ip, parts.headers, &pairs, body).await;
    }
    openai_decisions(state, id, ip, Request::from_parts(parts, body)).await
}

transcription_endpoint!(audio_transcriptions, TranscriptionOperation::Transcribe);
transcription_endpoint!(audio_translations, TranscriptionOperation::Translate);

image_endpoint!(image_generations, ImageOperation::Generate);
image_endpoint!(image_edits, ImageOperation::Edit);
image_endpoint!(image_variations, ImageOperation::Variation);

macro_rules! endpoint {
    ($name:ident, $dialect:expr, $kind:expr) => {
        async fn $name(
            State(state): State<AppState>,
            Extension(id): Extension<RequestId>,
            ip: ClientIp,
            req: Request,
        ) -> Response {
            serve(state, $dialect, $kind, id, ip, req).await
        }
    };
}

endpoint!(
    chat_completions,
    DialectId::OpenAiChat,
    RequestKind::Generate
);
endpoint!(responses, DialectId::OpenAiResponses, RequestKind::Generate);
endpoint!(
    responses_input_tokens,
    DialectId::OpenAiResponses,
    RequestKind::CountTokens
);
endpoint!(embeddings, DialectId::OpenAiEmbeddings, RequestKind::Embed);
endpoint!(rerank, DialectId::CohereRerank, RequestKind::Rerank);
endpoint!(audio_speech, DialectId::OpenAiSpeech, RequestKind::Speech);
endpoint!(
    messages,
    DialectId::AnthropicMessages,
    RequestKind::Generate
);
endpoint!(
    messages_count_tokens,
    DialectId::AnthropicMessages,
    RequestKind::CountTokens
);

async fn models_list(
    State(state): State<AppState>,
    ip: ClientIp,
    mut headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let query = gemini::listing_query(&uri, &mut headers);
    listing::list(&state, &headers, ip.0, &query).await
}

async fn models_get(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    if gemini::speaks_gemini(&lifted(&headers, &uri)) {
        return gemini::models_get(State(state), ip, headers, OriginalUri(uri)).await;
    }
    let raw = uri.path().strip_prefix("/v1/models/").unwrap_or("");
    let id = percent_encoding::percent_decode_str(raw)
        .decode_utf8_lossy()
        .into_owned();
    listing::get(&state, &headers, ip.0, &id).await
}

fn header_dialect(headers: &HeaderMap) -> DialectId {
    dispatch::models_dialect(&pipeline::header_list(headers))
}

// The headers as the app's format is chosen from them, with a `?key=` counted as `x-goog-api-key`.
fn lifted(headers: &HeaderMap, uri: &Uri) -> HeaderMap {
    let mut headers = headers.clone();
    gemini::lift_query(uri, &mut headers);
    headers
}

async fn not_found(headers: HeaderMap, OriginalUri(uri): OriginalUri, _body: Body) -> Response {
    let headers = lifted(&headers, &uri);
    if header_dialect(&headers) == DialectId::ElevenLabs {
        return elevenlabs::management(OriginalUri(uri)).await;
    }
    respond(
        header_dialect(&headers),
        &error(
            ErrorKind::NotFound,
            404,
            format!("Kaeso does not serve `{}`.", uri.path()),
        ),
        &Served::default(),
    )
}

// The format an app that calls `uri` reads errors in: its endpoint's, and on the paths several
// APIs share the one its headers name.
fn called_dialect(uri: &Uri, headers: &HeaderMap) -> DialectId {
    let path = uri.path();
    if gemini::is_gemini_path(path) {
        return DialectId::Gemini;
    }
    let Some(rest) = path.strip_prefix("/v1/") else {
        return match path {
            "/v1" => header_dialect(&lifted(headers, uri)),
            "/v2/rerank" => DialectId::CohereRerank,
            _ => DialectId::ElevenLabs,
        };
    };
    match rest.split('/').next().unwrap_or_default() {
        "messages" => DialectId::AnthropicMessages,
        "systemone" => DialectId::SystemOne,
        "rerank" => DialectId::CohereRerank,
        "text-to-speech" | "text-to-dialogue" | "sound-generation" | "music" | "voice-changer"
        | "speech-to-text" | "voices" | "flows" => DialectId::ElevenLabs,
        "decisions" if gemini::speaks_gemini(&lifted(headers, uri)) => DialectId::Gemini,
        "chat" | "responses" | "embeddings" | "files" | "batches" | "decisions" | "images"
        | "realtime" | "audio" | "videos" | "feedback" => DialectId::OpenAiChat,
        _ => header_dialect(&lifted(headers, uri)),
    }
}

/// The refusal of a model API call at an address that no longer serves it.
pub(crate) fn not_at_this_address(uri: &Uri, headers: &HeaderMap, api_origin: &str) -> Response {
    respond(
        called_dialect(uri, headers),
        &error(
            ErrorKind::InvalidRequest,
            421,
            format!("This address doesn't serve the model API; send requests to {api_origin}."),
        ),
        &Served::default(),
    )
}

async fn models_post(
    state: State<AppState>,
    id: Extension<RequestId>,
    ip: ClientIp,
    OriginalUri(uri): OriginalUri,
    req: Request,
) -> Response {
    if gemini::is_v1_call(&uri, req.headers()) {
        return gemini::call(state, id, ip, OriginalUri(uri), req).await;
    }
    not_allowed(req.method(), req.headers(), uri.path())
}

async fn method_not_allowed(
    method: Method,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    _body: Body,
) -> Response {
    if gemini::is_gemini_path(uri.path()) {
        return gemini::method_not_allowed(uri.path(), &method);
    }
    not_allowed(&method, &lifted(&headers, &uri), uri.path())
}

fn not_allowed(method: &Method, headers: &HeaderMap, path: &str) -> Response {
    let mut resp = respond(
        header_dialect(headers),
        &error(
            ErrorKind::InvalidRequest,
            405,
            format!("`{path}` does not accept `{method}` requests."),
        ),
        &Served::default(),
    );
    *resp.status_mut() = StatusCode::METHOD_NOT_ALLOWED;
    resp
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/chat/completions", post(chat_completions))
        .route("/v1/responses", post(responses))
        .route("/v1/responses/input_tokens", post(responses_input_tokens))
        .route(
            "/v1/responses/{response_id}",
            get(stored_responses::retrieve).delete(stored_responses::delete),
        )
        .route("/v1/embeddings", post(embeddings))
        .route("/v1/files", post(batches::files_create))
        .route(
            "/v1/files/{file_id}",
            get(batches::files_get).delete(batches::files_delete),
        )
        .route("/v1/files/{file_id}/content", get(batches::files_content))
        .route(
            "/v1/batches",
            post(batches::batches_create).get(batches::batches_list),
        )
        .route("/v1/batches/{batch_id}", get(batches::batches_get))
        .route(
            "/v1/batches/{batch_id}/cancel",
            post(batches::batches_cancel),
        )
        .route("/v1/rerank", post(rerank))
        .route("/v2/rerank", post(rerank))
        .route("/v1/decisions", post(decisions))
        .route("/v1/systemone", post(systemone))
        .route("/v1/images/generations", post(image_generations))
        .route("/v1/images/edits", post(image_edits))
        .route("/v1/images/variations", post(image_variations))
        .route("/v1/realtime", get(realtime::openai::socket))
        .route(
            "/v1/realtime/{*rest}",
            axum::routing::any(realtime::openai::not_served),
        )
        .route("/v1/audio/speech", post(audio_speech))
        .route("/v1/audio/transcriptions", post(audio_transcriptions))
        .route("/v1/audio/translations", post(audio_translations))
        .route(
            "/v1/text-to-speech/{*rest}",
            post(elevenlabs::generate).get(realtime::elevenlabs::socket),
        )
        .route("/v1/text-to-dialogue", post(elevenlabs::generate))
        .route(
            "/v1/text-to-dialogue/{*rest}",
            post(elevenlabs::generate).get(realtime::elevenlabs::socket),
        )
        .route("/v1/sound-generation", post(elevenlabs::generate))
        .route("/v1/music", post(elevenlabs::generate))
        .route("/v1/music/{*rest}", post(elevenlabs::generate))
        .route("/v1/voice-changer/{*rest}", post(elevenlabs::generate))
        .route("/v1/speech-to-text", post(elevenlabs::generate))
        .route(
            "/v1/speech-to-text/realtime",
            get(realtime::elevenlabs::socket),
        )
        .route("/v1/voices", get(elevenlabs::voices))
        .route("/v1/voices/{*rest}", get(elevenlabs::voices))
        .route("/v2/voices", get(elevenlabs::voices))
        .route("/v2/{*rest}", axum::routing::any(elevenlabs::management))
        .route(
            "/v1/flows/image",
            post(generations::create).get(generations::list),
        )
        .route(
            "/v1/flows/image/{generation_id}",
            get(generations::retrieve),
        )
        .route("/v1/videos", post(videos::create).get(videos::list))
        .route("/v1/videos/edits", post(videos::not_served))
        .route("/v1/videos/extensions", post(videos::not_served))
        .route(
            "/v1/videos/characters",
            axum::routing::any(videos::not_served),
        )
        .route(
            "/v1/videos/characters/{*rest}",
            axum::routing::any(videos::not_served),
        )
        .route(
            "/v1/videos/{video_id}",
            get(videos::retrieve).delete(videos::delete),
        )
        .route("/v1/videos/{video_id}/content", get(videos::content))
        .route("/v1/videos/{video_id}/remix", post(videos::remix))
        .route("/v1/messages", post(messages))
        .route("/v1/feedback", post(feedback::create))
        .route("/v1/messages/count_tokens", post(messages_count_tokens))
        .route(
            "/v1/messages/batches",
            post(message_batches::create_batch).get(message_batches::list_batches),
        )
        .route(
            "/v1/messages/batches/{message_batch_id}",
            get(message_batches::get_batch).delete(message_batches::delete_batch),
        )
        .route(
            "/v1/messages/batches/{message_batch_id}/cancel",
            post(message_batches::cancel_batch),
        )
        .route(
            "/v1/messages/batches/{message_batch_id}/results",
            get(message_batches::batch_results),
        )
        .route("/v1/models", get(models_list))
        .route("/v1/models/{*id}", get(models_get).post(models_post))
        .route("/v1", axum::routing::any(not_found))
        .route("/v1/{*rest}", axum::routing::any(not_found))
        .merge(gemini::router())
        .method_not_allowed_fallback(method_not_allowed)
}

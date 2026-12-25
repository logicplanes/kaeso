use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt as _;
use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
use kaeso_core::cost::MediaUnits;
use kaeso_core::provider::AuthStyle;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{
    AudioInput, Block, DecideRequest, DecisionInput, ImageRequest, ImageResponse, ImageSize,
    RequestKind, RerankRequest, RerankResponse, SpeechRequest, SpeechResponse,
    TranscriptionRequest, TranscriptionResponse,
};
use kaeso_kpp::{DialectId, KppError};
use kaeso_upstream::{Call, Guard, Outgoing, ResponseBody, Timeouts};
use url::Url;

use crate::services::log_media::{Keep, LeftOut};
use crate::state::AppState;

fn written<T: serde::Serialize>(left_out: &LeftOut, kept: &T) -> Bytes {
    Bytes::from(left_out.write(kept).unwrap_or_default())
}

/// The request as the log keeps it: every field, each image that isn't kept replaced by its
/// media type and size.
pub(super) fn logged_request(r: &ImageRequest, mut keep: Keep) -> Bytes {
    let mut kept = r.clone();
    let mut left_out = LeftOut::default();
    for input in kept.images.iter_mut().chain(kept.mask.as_mut()) {
        left_out.fit(&mut input.source, &mut keep);
    }
    written(&left_out, &kept)
}

// The background job leaves a started job to its app for a minute after anyone last asked
// about it, gives it up a day after it started (no provider keeps a job running that long), and
// asks about a few at a time, each for a short while, so one slow provider holds up no other.
const ASKED_AFTER: time::Duration = time::Duration::minutes(1);
const GIVEN_UP_AFTER: time::Duration = time::Duration::days(1);
pub(super) const ASKED_PER_RUN: i64 = 200;
pub(super) const ASKED_AT_ONCE: usize = 8;
pub(super) const ASK_TIMEOUT: Duration = Duration::from_secs(30);

/// Jobs that started at or before this are given up: a day ago by the right time, as a clock that
/// is ahead would end jobs that are still being made. None, until another server has said it.
pub(super) fn given_up_before(state: &AppState) -> time::OffsetDateTime {
    if state.server_clock.doubt(time::Duration::MAX).is_some() {
        return time::OffsetDateTime::UNIX_EPOCH;
    }
    let ahead = state.server_clock.off().unwrap_or_default();
    state.clock.now() - ahead.max(time::Duration::ZERO) - GIVEN_UP_AFTER
}

/// Jobs started or asked about last at or before the first are asked about again, and those
/// after the second: only a clock that was ahead can have noted a time to come.
pub(super) fn asked_again(state: &AppState) -> (time::OffsetDateTime, time::OffsetDateTime) {
    let now = state.clock.now();
    (now - ASKED_AFTER, now + ASKED_AFTER)
}

/// Whether a job started so recently that its provider may not know it yet.
pub(super) fn is_new(state: &AppState, created_at: time::OffsetDateTime) -> bool {
    let (before, after) = asked_again(state);
    created_at > before && created_at <= after
}

/// Renews what each started job nobody has billed yet holds of its budgets: cheap, and done for
/// every one before asking any provider, so a slow run never lets a hold lapse.
pub(super) async fn renew_holds(state: &AppState, requests: Vec<uuid::Uuid>) {
    for request in requests {
        let request = kaeso_core::id::RequestId::from_uuid(request).to_string();
        if let Err(e) = crate::services::limits::extend_job(state, &request).await {
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "reservation")
                .increment(1);
            tracing::warn!(error = %e, "cannot renew what a running job holds of its budgets");
        }
    }
}

/// Lets go of what a job held of its budgets, once it is billed, has ended without a cost or
/// is forgotten.
pub(super) async fn release_hold(state: &AppState, request: uuid::Uuid) {
    let request = kaeso_core::id::RequestId::from_uuid(request).to_string();
    if let Err(e) = crate::services::limits::release_job(state, &request).await {
        metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "reservation")
            .increment(1);
        tracing::warn!(error = %e, "cannot release what an ended job held of its budgets; it expires by itself");
    }
}

/// A transcription as the log keeps it: every field, the audio replaced by its media type and
/// size.
pub(super) fn logged_transcription(r: &TranscriptionRequest, mut keep: Keep) -> Bytes {
    let mut kept = r.clone();
    let mut left_out = LeftOut::default();
    left_out.fit(&mut kept.audio.source, &mut keep);
    written(&left_out, &kept)
}

/// A request for audio made from audio, as the log keeps it: the source audio replaced by its
/// media type and size.
pub(super) fn logged_speech(r: &SpeechRequest, mut keep: Keep) -> Bytes {
    let mut kept = r.clone();
    let mut left_out = LeftOut::default();
    if let Some(audio) = kept.audio.as_mut() {
        left_out.fit(&mut audio.source, &mut keep);
    }
    written(&left_out, &kept)
}

/// A decision request uploaded as `multipart/form-data`, as the log keeps it: every field, each
/// image that isn't kept replaced by its media type and size.
pub(super) fn logged_decision(r: &DecideRequest, mut keep: Keep) -> Bytes {
    let mut kept = r.clone();
    let mut left_out = LeftOut::default();
    for asset in kept.assets.values_mut() {
        left_out.fit(&mut asset.source, &mut keep);
    }
    if let DecisionInput::Messages(messages) = &mut kept.input {
        for block in messages.iter_mut().flat_map(|m| m.blocks.iter_mut()) {
            if let Block::Image(image) = block {
                left_out.fit(&mut image.source, &mut keep);
            }
        }
    }
    written(&left_out, &kept)
}

/// The characters a request asks to speak, the length it asks a sound or music to last, and the
/// length of the audio a voice changer hears, which providers bill but don't report.
pub(super) fn units_of_speech(r: &SpeechRequest) -> MediaUnits {
    let mut units = MediaUnits {
        characters: r.characters(),
        output_ms: r.duration.map_or(0, kaeso_core::assembler::seconds_to_ms),
        format: r.format.as_ref().map(|f| f.as_wire().to_owned()),
        ..MediaUnits::default()
    };
    if let Some(audio) = &r.audio {
        measure(&mut units, audio);
    }
    units
}

/// A transcription's units: the audio's length as its file states it, until the provider
/// reports the length it billed.
pub(super) fn units_of_transcription(r: &TranscriptionRequest) -> MediaUnits {
    let mut units = MediaUnits {
        format: Some(r.format_or_default().as_wire().to_owned()),
        ..MediaUnits::default()
    };
    measure(&mut units, &r.audio);
    units
}

// A file that states no length, or one too short for its size, leaves the length unknown, and the
// request goes ahead either way.
fn measure(units: &mut MediaUnits, audio: &AudioInput) {
    match kaeso_core::cost::billed_audio_ms(audio) {
        Some(ms) => {
            units.input_ms = ms;
            units.measured = true;
        }
        None => {
            units.input_length_unknown = true;
            units.longest_input_ms = kaeso_core::cost::longest_audio_ms(audio);
        }
    }
}

/// The characters the provider says it billed, when it says.
pub(super) fn add_speech(units: &mut MediaUnits, reply: &SpeechResponse) {
    if let Some(c) = reply.characters {
        units.characters = c;
    }
}

/// The length of the transcribed audio, which providers bill by the minute or hour.
pub(super) fn add_transcript(units: &mut MediaUnits, reply: &TranscriptionResponse) {
    if let Some(seconds) = reply.audio_seconds() {
        units.input_ms = kaeso_core::assembler::seconds_to_ms(seconds);
        units.measured = false;
        units.input_length_unknown = false;
        units.longest_input_ms = None;
    }
}

/// The queries a rerank request is billed for by its provider's rule, until the reply reports
/// the search units the provider billed.
pub(super) fn units_of_rerank(provider: &ProviderRef, r: &RerankRequest) -> MediaUnits {
    MediaUnits {
        queries: kaeso_core::cost::rerank_queries(provider.id(), r.documents.len()),
        ..MediaUnits::default()
    }
}

/// The search units the provider says it billed, when it says, as Cohere's
/// `meta.billed_units.search_units` does.
pub(super) fn add_rerank(units: &mut MediaUnits, reply: &RerankResponse) {
    if let Some(n) = reply.search_units {
        units.queries = n;
    }
}

/// Where a media request goes at its provider: from the root of the host, and with which auth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MediaEgress {
    pub(super) from_root: bool,
    pub(super) auth: Option<AuthStyle>,
}

pub(super) fn egress_of(
    provider: &ProviderRef,
    kind: RequestKind,
    model: &str,
) -> Option<MediaEgress> {
    match kind {
        RequestKind::Video => provider.videos(model).map(|e| MediaEgress {
            from_root: e.from_root,
            auth: e.auth,
        }),
        RequestKind::Image => provider.images(model).map(|e| MediaEgress {
            from_root: e.from_root,
            auth: e.auth,
        }),
        RequestKind::Speech => provider.speech(model).map(|e| MediaEgress {
            from_root: e.from_root,
            auth: e.auth,
        }),
        RequestKind::Transcription => provider.transcriptions(model).map(|e| MediaEgress {
            from_root: e.from_root,
            auth: e.auth,
        }),
        RequestKind::Decide => provider.decisions(model).map(|e| MediaEgress {
            from_root: e.from_root,
            auth: e.auth,
        }),
        RequestKind::Rerank => provider.rerank().map(|e| MediaEgress {
            from_root: e.from_root,
            auth: None,
        }),
        _ => None,
    }
}

pub(super) fn units_of_request(r: &ImageRequest) -> MediaUnits {
    MediaUnits {
        input_images: r.images.len() as u64,
        input_pixels: kaeso_core::cost::input_pixels(&r.images),
        output_images: 0,
        output_pixels: pixels(r.size.as_ref()),
        size: r.size.as_ref().map(|s| s.as_wire().to_owned()),
        quality: r.quality.as_ref().map(|q| q.as_wire().to_owned()),
        resolution: r.resolution.clone(),
        style: kaeso_core::cost::image_style(r),
        ..MediaUnits::default()
    }
}

/// Adds what the reply says it made: its images, and the size and quality the provider used
/// when it reports them.
pub(super) fn add_reply(units: &mut MediaUnits, reply: &ImageResponse) {
    units.output_images = reply.images.len() as u64;
    if let Some(tier) = &reply.settings.resolution {
        units.resolution = Some(tier.clone());
    }
    add_settings(
        units,
        reply.settings.size.as_ref(),
        reply.settings.quality.as_ref().map(|q| q.as_wire()),
    );
}

pub(super) fn add_streamed(units: &mut MediaUnits, images: u64) {
    units.output_images = images;
}

fn add_settings(units: &mut MediaUnits, size: Option<&ImageSize>, quality: Option<&str>) {
    if let Some(size) = size
        && *size != ImageSize::Auto
    {
        units.size = Some(size.as_wire().to_owned());
        units.output_pixels = pixels(Some(size)).or(units.output_pixels);
    }
    if let Some(q) = quality {
        units.quality = Some(q.to_owned());
    }
}

fn pixels(size: Option<&ImageSize>) -> Option<u64> {
    let (w, h) = size?.dimensions()?;
    u64::from(w).checked_mul(u64::from(h))
}

/// How the request that started a provider's task reached it, for asking how the task stands.
pub(super) struct Asked<'a> {
    pub(super) base: &'a Url,
    pub(super) auth: Option<AuthStyle>,
    pub(super) guard: Guard,
    pub(super) credential: &'a secrecy::SecretString,
    pub(super) timeouts: Timeouts,
    pub(super) max_body: usize,
}

// QwenCloud asks callers to check a text-to-image task every few seconds and makes a small image
// in a few (https://docs.qwencloud.com/api-reference/image-generation/wan-text-to-image-v2/query-result).
const TASK_WAITS: [Duration; 4] = [
    Duration::ZERO,
    Duration::from_secs(2),
    Duration::from_secs(3),
    Duration::from_secs(5),
];

/// Asks the provider how the task an image reply named stands until its answer names no
/// pending task, within the request's deadline, and hands back that answer. An answer that
/// names another task, as fal's finished status names its result, is followed there.
pub(super) async fn wait_for_task(
    state: &AppState,
    asked: &Asked<'_>,
    dialect: DialectId,
    ctx: &EgressCtx,
    task: &str,
    deadline: tokio::time::Instant,
) -> Result<(u16, HeaderList, Bytes), KppError> {
    let mut task = task.to_owned();
    for round in 0usize.. {
        let wait = TASK_WAITS
            .get(round)
            .or(TASK_WAITS.last())
            .copied()
            .unwrap_or_default()
            .max(dispatch::task_poll_gap(dialect));
        let at = tokio::time::Instant::now() + wait;
        if at >= deadline {
            return Err(super::pipeline::upstream_error(
                &kaeso_upstream::UpstreamError::Timeout("request"),
            ));
        }
        tokio::time::sleep_until(at).await;
        let req = dispatch::encode_task_poll(dialect, &task, ctx)?;
        let resp = tokio::time::timeout_at(
            deadline,
            state.upstream.send(Call {
                base_url: asked.base,
                auth: asked.auth,
                guard: asked.guard,
                credential: asked.credential,
                sigv4: None,
                request: Outgoing::from(req),
                stream: false,
                timeouts: asked.timeouts,
                max_body: asked.max_body,
            }),
        )
        .await
        .map_err(|_| {
            super::pipeline::upstream_error(&kaeso_upstream::UpstreamError::Timeout("request"))
        })?
        .map_err(|e| super::pipeline::upstream_error(&e))?;
        let body = match resp.body {
            ResponseBody::Full(b) => b,
            ResponseBody::Stream(mut s) => {
                let mut all = Vec::new();
                while let Some(chunk) = s.next().await {
                    all.extend_from_slice(&chunk.map_err(|e| super::pipeline::upstream_error(&e))?);
                }
                Bytes::from(all)
            }
        };
        if !(200..300).contains(&resp.status) {
            return Err(dispatch::decode_error(
                dialect,
                resp.status,
                &resp.headers,
                &body,
            ));
        }
        match dispatch::pending_task(dialect, ctx.kind, &body) {
            None => return Ok((resp.status, resp.headers, body)),
            Some(next) => task = next,
        }
    }
    Err(KppError::provider(
        "The provider's task didn't finish in time; try again later.",
    ))
}

/// The base URL without its path, for image APIs served from the root of the provider's host.
pub(super) fn host_root(base: &Url) -> Url {
    let mut root = base.clone();
    root.set_path("/");
    root
}

#[cfg(test)]
mod tests {
    use kaeso_kpp::{
        GeneratedImage, ImageInput, ImageOperation, ImageQuality, ImageSettings, Source,
    };

    use super::*;

    #[test]
    fn audio_sent_as_a_link_or_a_file_id_has_no_known_length_until_the_reply_says() {
        for source in [
            Source::Url("https://example.com/memo.webm".into()),
            Source::file_id(DialectId::OpenAiTranscriptions, "file-abc"),
        ] {
            let r = kaeso_kpp::TranscriptionRequest::new(
                "whisper-large-v3",
                kaeso_kpp::TranscriptionOperation::Transcribe,
                kaeso_kpp::AudioInput::new(source),
            );
            let mut units = units_of_transcription(&r);
            assert!(units.input_length_unknown && !units.measured);
            let mut reply = TranscriptionResponse::default();
            reply.duration = Some(3.32);
            add_transcript(&mut units, &reply);
            assert_eq!((units.input_ms, units.input_length_unknown), (3320, false));
        }
    }

    #[test]
    fn logged_requests_keep_fields_and_drop_image_bytes() {
        let mut r = ImageRequest::new("gpt-image-2", ImageOperation::Edit)
            .with_prompt("hat")
            .with_image(ImageInput::new(
                Source::base64("image/png", "AAAAAAAA").unwrap(),
            ))
            .with_image(ImageInput::new(Source::Url(
                "https://example.com/a.png".into(),
            )));
        r.mask = Some(ImageInput::new(
            Source::base64("image/png", "AAAA").unwrap(),
        ));
        let kept = String::from_utf8(logged_request(&r, Keep::media()).to_vec()).unwrap();
        assert!(kept.contains(r#""data":"AAAAAAAA""#), "{kept}");
        let logged = String::from_utf8(logged_request(&r, Keep::nothing()).to_vec()).unwrap();
        assert!(!logged.contains("AAAA"), "{logged}");
        assert!(
            logged.contains(r#""bytes":6"#) && logged.contains(r#""bytes":3"#),
            "{logged}"
        );
        assert_eq!(logged.matches(r#""reason":"not_kept""#).count(), 2);
        assert!(logged.contains("https://example.com/a.png") && logged.contains("\"hat\""));
    }

    #[test]
    fn logged_decision_uploads_keep_fields_and_drop_image_bytes() {
        let image = || Source::base64("image/png", "AAAAAAAA").unwrap();
        let r = DecideRequest::new(
            "jev-1.14.0",
            DecisionInput::Messages(vec![kaeso_kpp::Message::new(
                kaeso_kpp::Role::User,
                vec![Block::text("Is <img> a cat?"), Block::image(image())],
            )]),
        )
        .with_asset("<img>", kaeso_kpp::Asset::new(image()));
        let kept = String::from_utf8(logged_decision(&r, Keep::media()).to_vec()).unwrap();
        assert_eq!(kept.matches("AAAAAAAA").count(), 2, "{kept}");
        let logged = String::from_utf8(logged_decision(&r, Keep::nothing()).to_vec()).unwrap();
        assert!(!logged.contains("AAAA"), "{logged}");
        assert_eq!(logged.matches(r#""reason":"not_kept""#).count(), 2);
        assert!(logged.contains("Is <img> a cat?"), "{logged}");
    }

    #[test]
    fn decisions_go_where_the_providers_decisions_api_is() {
        let openrouter: ProviderRef = kaeso_core::provider::provider("openrouter").unwrap().into();
        let anthropic: ProviderRef = kaeso_core::provider::provider("anthropic").unwrap().into();
        assert_eq!(
            egress_of(&openrouter, RequestKind::Decide, "typesafe/jev-1.14"),
            Some(MediaEgress {
                from_root: false,
                auth: None
            })
        );
        assert_eq!(egress_of(&anthropic, RequestKind::Decide, "m"), None);
    }

    #[test]
    fn cohere_reranks_from_the_root_of_its_host() {
        let cohere: ProviderRef = kaeso_core::provider::provider("cohere").unwrap().into();
        let openai: ProviderRef = kaeso_core::provider::provider("openai").unwrap().into();
        assert_eq!(
            egress_of(&cohere, RequestKind::Rerank, "rerank-v5.0-fast"),
            Some(MediaEgress {
                from_root: true,
                auth: None
            })
        );
        assert_eq!(egress_of(&openai, RequestKind::Rerank, "m"), None);
    }

    #[test]
    fn a_rerank_is_billed_the_search_units_cohere_reports_else_its_rule() {
        let cohere: ProviderRef = kaeso_core::provider::provider("cohere").unwrap().into();
        let jina: ProviderRef = kaeso_core::provider::provider("jina").unwrap().into();
        let request = |documents| {
            RerankRequest::new(
                "rerank-v3.5",
                "q",
                vec![kaeso_kpp::RerankDocument::new("d"); documents],
            )
        };
        let per_query = kaeso_core::catalogue::Fields {
            unit_prices: Some(vec![kaeso_core::catalogue::UnitPrice {
                per: "query".into(),
                of: "input".into(),
                usd: rust_decimal::Decimal::new(2, 3),
                ..kaeso_core::catalogue::UnitPrice::default()
            }]),
            ..kaeso_core::catalogue::Fields::default()
        };
        let cost = |units: &MediaUnits| {
            kaeso_core::cost::cost_with_media(&kaeso_kpp::Usage::default(), &per_query, Some(units))
                .to_string()
        };

        let mut units = units_of_rerank(&cohere, &request(3));
        let mut reply = RerankResponse::new("rerank-v3.5", Vec::new());
        reply.search_units = Some(2);
        add_rerank(&mut units, &reply);
        assert_eq!(units.queries, 2);
        assert_eq!(cost(&units), "0.004");

        let mut units = units_of_rerank(&cohere, &request(250));
        add_rerank(&mut units, &RerankResponse::new("rerank-v3.5", Vec::new()));
        assert_eq!(
            (units.queries, cost(&units).as_str()),
            (3, "0.006"),
            "a reply without units bills a query for every 100 documents"
        );
        let units = units_of_rerank(&jina, &request(250));
        assert_eq!(
            (units.queries, cost(&units).as_str()),
            (1, "0.002"),
            "one a request"
        );
    }

    #[test]
    fn units_come_from_the_request_and_what_the_reply_reports() {
        let mut r = ImageRequest::new("m", ImageOperation::Generate).with_prompt("fox");
        r.size = Some(ImageSize::pixels(1024, 768));
        r.quality = Some(ImageQuality::High);
        r.resolution = Some("2k".into());
        let mut units = units_of_request(&r);
        assert_eq!(units.output_pixels, Some(786_432));
        let mut reply =
            ImageResponse::new("m", vec![GeneratedImage::new(Source::Url("u".into())); 3]);
        let mut settings = ImageSettings::default();
        settings.size = Some(ImageSize::pixels(2048, 2048));
        settings.quality = Some(ImageQuality::Medium);
        reply.settings = settings;
        add_reply(&mut units, &reply);
        assert_eq!(units.output_images, 3);
        assert_eq!(units.output_pixels, Some(4_194_304));
        assert_eq!(units.quality.as_deref(), Some("medium"));
        assert_eq!(units.resolution.as_deref(), Some("2k"));
        add_streamed(&mut units, 1);
        assert_eq!(units.output_images, 1);
        assert_eq!(
            host_root(&Url::parse("https://api.z.ai/api/anthropic").unwrap()).as_str(),
            "https://api.z.ai/"
        );
    }
}

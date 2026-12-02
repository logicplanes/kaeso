use kaeso_codecs::gemini::GeminiAction;
use kaeso_codecs::openai_decisions::DecisionsProfile;
use kaeso_codecs::openai_responses::ResponsesProfile;
use kaeso_codecs::sse::{SseError, SseItem, SseParser, write_item};
use kaeso_codecs::system_one::SystemOneProfile;
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_kpp::{
    CountTokensResponse, DialectId, EmbedResponse, ImageOperation, ImageResponse, ModelList, Reply,
    Request, RequestKind, Response, StreamEvent, StreamMode,
};
use kaeso_mcp::{Message, RequestHeaders, headers, names};

const KINDS: [RequestKind; 9] = [
    RequestKind::Generate,
    RequestKind::CountTokens,
    RequestKind::Embed,
    RequestKind::Image,
    RequestKind::Speech,
    RequestKind::Transcription,
    RequestKind::Video,
    RequestKind::Decide,
    RequestKind::Rerank,
];

const SYSTEM_ONE_PROFILES: [SystemOneProfile; 7] = [
    SystemOneProfile::TYPESAFE,
    SystemOneProfile::OPENROUTER,
    SystemOneProfile::PERPLEXITY,
    SystemOneProfile::BASETEN,
    SystemOneProfile::FIREWORKS,
    SystemOneProfile::CLOUDFLARE_WORKERS_AI,
    SystemOneProfile::GENERIC,
];

// The questions a System One reply is read against: one of each type.
const DECISION: &str = r#"{"model":"m","state":"s","questions":{"a":{"type":"noul"},"b":{"type":"choice","criteria":{"x":null,"y":null}},"c":{"type":"score","criteria":["0","1","2"]},"d":{"type":"box"}}}"#;

// The questions an OpenAI Decisions reply is read against: one of each type, with a boolean value.
const OPENAI_DECISION: &str = r#"{"model":"m","input":"s","questions":[{"type":"predicate","instructions":"?"},{"type":"choice","instructions":"?","choices":[{"value":"x"},{"value":true}]},{"type":"score","instructions":"?","levels":[{"label":"0"},{"label":"1"},{"label":"2"}]}]}"#;

// The questions a Gemini Decisions reply is read against: one of each type.
const GEMINI_DECISION: &str = r#"{"model":"m","input":"s","questions":{"a":{"type":"noul","instructions":"?"},"b":{"type":"choice","instructions":"?","criteria":{"x":"","y":""}},"c":{"type":"score","instructions":"?","criteria":["0","1","2"]}}}"#;

const DECISIONS_PROFILES: [DecisionsProfile; 2] = [
    DecisionsProfile::OPENAI,
    DecisionsProfile::GENERIC.with_instruction_images(false),
];

const ELEVENLABS_PATHS: [&str; 8] = [
    "/v1/text-to-speech/v1",
    "/v1/text-to-speech/v1/stream/with-timestamps",
    "/v1/text-to-dialogue/with-timestamps",
    "/v1/sound-generation",
    "/v1/music/stream",
    "/v1/voice-changer/v1",
    "/v1/speech-to-text",
    "/v1/text-to-speech/v1/with-timestamps",
];

const IMAGE_OPERATIONS: [ImageOperation; 3] = [
    ImageOperation::Generate,
    ImageOperation::Edit,
    ImageOperation::Variation,
];

const LIVE: StreamMode = StreamMode::on(true);

const SSE_LIMIT: usize = 1 << 16;

const NESTING_STEP: usize = 32;

const TOOL_RESULT_OPEN: &str = r#"{"type":"tool_result","tool_use_id":"toolu_fuzz","content":["#;

fn salt(data: &[u8]) -> u8 {
    data.iter().fold(0, |acc, byte| acc.wrapping_add(*byte))
}

fn chunk_size(data: &[u8]) -> usize {
    usize::from(salt(data)) + 1
}

pub fn decoders(dialect: DialectId, data: &[u8]) {
    let salt = salt(data);
    let headers = HeaderList::new().with("retry-after", "3");
    for action in GeminiAction::ALL
        .into_iter()
        .filter(|a| a.dialect() == dialect)
    {
        if let Ok(req) = dispatch::decode_gemini_request("models/m", action, data, &headers) {
            request(dialect, &req);
        }
    }
    if dialect == DialectId::OpenAiImages {
        let upload = headers
            .clone()
            .with("content-type", "multipart/form-data; boundary=b");
        for operation in IMAGE_OPERATIONS {
            for h in [&headers, &upload] {
                if let Ok(req) = dispatch::decode_image_request(operation, data, h) {
                    request(dialect, &req);
                }
            }
        }
    }
    let upload = headers
        .clone()
        .with("content-type", "multipart/form-data; boundary=b");
    if dialect == DialectId::OpenAiTranscriptions {
        for operation in [
            kaeso_kpp::TranscriptionOperation::Transcribe,
            kaeso_kpp::TranscriptionOperation::Translate,
        ] {
            if let Ok(req) = dispatch::decode_transcription_request(operation, data, &upload) {
                request(dialect, &req);
            }
        }
    }
    if dialect == DialectId::SystemOne {
        system_one(data, &headers, &upload);
    }
    if dialect == DialectId::OpenAiDecisions {
        openai_decisions(data, &headers);
    }
    if dialect == DialectId::GeminiDecisions {
        gemini_decisions(data, &headers);
    }
    if dialect == DialectId::Replicate {
        let ctx = EgressCtx::for_kind(RequestKind::Image, StreamMode::Off);
        if let Some(task) = dispatch::pending_task(dialect, RequestKind::Image, data) {
            let poll = dispatch::encode_task_poll(dialect, &task, &ctx)
                .unwrap_or_else(|e| panic!("a prediction Replicate named is asked: {e:?}"));
            let id = poll
                .path
                .strip_prefix("/v1/predictions/")
                .unwrap_or_default();
            assert!(!id.is_empty() && !id.contains('/') && id != "." && id != "..");
        }
    }
    if dialect == DialectId::Deepgram {
        let query = if salt.is_multiple_of(2) {
            "model=nova-3&utterances=true&speed=1.1"
        } else {
            ""
        };
        let json = headers.clone().with("content-type", "application/json");
        for kind in [RequestKind::Transcription, RequestKind::Speech] {
            for h in [&headers, &json] {
                if let Ok(req) = kaeso_codecs::deepgram::Deepgram::decode_call(kind, query, data, h)
                {
                    request(dialect, &req);
                }
            }
        }
    }
    if dialect == DialectId::ElevenLabs {
        for path in ELEVENLABS_PATHS {
            let query = if salt.is_multiple_of(2) {
                "output_format=pcm_24000"
            } else {
                ""
            };
            let Some(call) = kaeso_codecs::elevenlabs::ElevenLabsCall::from_path(path, query)
            else {
                continue;
            };
            for h in [&headers, &upload] {
                if let Ok(req) = dispatch::decode_elevenlabs_request(&call, data, h) {
                    request(dialect, &req);
                }
            }
        }
        if let Ok(text) = std::str::from_utf8(data) {
            use kaeso_codecs::elevenlabs::realtime::{self, RealtimeApi};
            for api in [
                RealtimeApi::TextToSpeech,
                RealtimeApi::TextToSpeechContexts,
                RealtimeApi::TextToDialogue,
                RealtimeApi::TextToDialogueContexts,
                RealtimeApi::SpeechToText,
            ] {
                match realtime::read_client_message(api, text) {
                    Ok(read) => {
                        let again = realtime::read_client_message(api, &read.forwarded)
                            .unwrap_or_else(|e| panic!("a forwarded message reads again: {e:?}"));
                        assert_eq!(again.credential, None, "credentials never pass on");
                        assert_eq!(again.characters, read.characters);
                    }
                    Err(e) => {
                        let _ = realtime::error_message(api, &e);
                    }
                }
            }
            let _ = RealtimeApi::from_path(text);
            let _ = realtime::bytes_per_second(text);
            let _ = kaeso_codecs::elevenlabs::decode_generation_query(text);
        }
        if let Ok(g) = kaeso_codecs::elevenlabs::decode_generation(200, &headers, data) {
            let written = kaeso_codecs::elevenlabs::encode_generation(&g)
                .unwrap_or_else(|e| panic!("a generation writes: {e:?}"));
            let again = kaeso_codecs::elevenlabs::decode_generation(200, &headers, &written)
                .unwrap_or_else(|e| panic!("a written generation reads again: {e:?}"));
            assert_eq!(again.status, g.status);
        }
    }
    if dialect == DialectId::Fal {
        let ctx = EgressCtx::for_kind(RequestKind::Image, StreamMode::Off);
        if let Some(task) = dispatch::pending_task(dialect, RequestKind::Image, data) {
            let poll = dispatch::encode_task_poll(dialect, &task, &ctx)
                .unwrap_or_else(|e| panic!("a path fal returned is asked: {e:?}"));
            let segments = poll.path.strip_prefix('/').map(|rest| rest.split('/'));
            assert!(
                segments.is_some_and(|mut all| all.all(|s| !matches!(s, "" | "." | ".."))),
                "{}",
                poll.path
            );
        }
        let _ = dispatch::decode_video_file(dialect, 200, &headers, data);
    }
    for kind in KINDS {
        if let Ok(req) = dispatch::decode_request(dialect, kind, data, &headers) {
            request(dialect, &req);
        }
        let ctx = EgressCtx::for_kind(kind, StreamMode::Off);
        if let Ok(reply) = dispatch::decode_response(dialect, 200, &headers, data, &ctx) {
            response(&reply);
        }
    }
    videos(dialect, data, &headers, &upload);
    let err = dispatch::decode_error(dialect, 400 + u16::from(salt), &headers, data);
    for target in DialectId::ALL {
        let _ = dispatch::encode_error(target, &err);
    }
    models(dialect, data, salt, &headers);
    stream(dialect, data);
    if dialect == DialectId::AnthropicMessages {
        nested(data, salt, &headers);
        message_batches(data, &headers);
    }
}

fn message_batches(data: &[u8], headers: &HeaderList) {
    use kaeso_codecs::anthropic_messages::batches;
    if let Ok(requests) = batches::decode_create(data, headers) {
        for r in &requests {
            request(DialectId::AnthropicMessages, &r.request);
        }
    }
    if let Ok(batch) = batches::decode_batch(data) {
        let _ = batches::encode_batch(&batch);
    }
    if let Ok(list) = batches::decode_batch_list(data) {
        let _ = batches::encode_batch_list(&list);
    }
    if let Ok(deleted) = batches::decode_deleted(data) {
        let _ = batches::encode_deleted(&deleted);
    }
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off);
    if let Ok(result) = batches::decode_result(data, &ctx) {
        let _ = batches::encode_result(
            &result,
            &EncodeCtx::new(RequestKind::Generate, StreamMode::Off),
        );
    }
    if let Ok(query) = std::str::from_utf8(data) {
        let _ = batches::decode_list_query(query);
    }
}

fn system_one(data: &[u8], headers: &HeaderList, upload: &HeaderList) {
    let dialect = DialectId::SystemOne;
    if let Ok(req) = dispatch::decode_request(dialect, RequestKind::Decide, data, upload) {
        request(dialect, &req);
    }
    let Ok(asked) =
        dispatch::decode_request(dialect, RequestKind::Decide, DECISION.as_bytes(), headers)
    else {
        return;
    };
    let mut ctx = EgressCtx::new(&asked).with_system_one_profile(SystemOneProfile::GENERIC);
    if dispatch::encode_request(dialect, &asked, &mut ctx).is_err() {
        return;
    }
    for c in [
        ctx.clone(),
        ctx.with_system_one_profile(SystemOneProfile::CLOUDFLARE_WORKERS_AI),
    ] {
        if let Ok(reply) = dispatch::decode_response(dialect, 200, headers, data, &c) {
            let written =
                dispatch::encode_response(dialect, &reply, &EncodeCtx::for_request(asked.clone()))
                    .unwrap_or_else(|e| panic!("a System One reply writes: {e:?}"));
            let again = dispatch::decode_response(dialect, 200, headers, &written, &c)
                .unwrap_or_else(|e| panic!("a written System One reply reads again: {e:?}"));
            assert_eq!(again.kind(), reply.kind());
            response(&reply);
        }
    }
}

fn openai_decisions(data: &[u8], headers: &HeaderList) {
    let dialect = DialectId::OpenAiDecisions;
    let Ok(asked) = dispatch::decode_request(
        dialect,
        RequestKind::Decide,
        OPENAI_DECISION.as_bytes(),
        headers,
    ) else {
        return;
    };
    let mut ctx = EgressCtx::new(&asked);
    if dispatch::encode_request(dialect, &asked, &mut ctx).is_err() {
        return;
    }
    if let Ok(reply) = dispatch::decode_response(dialect, 200, headers, data, &ctx) {
        let written =
            dispatch::encode_response(dialect, &reply, &EncodeCtx::for_request(asked.clone()))
                .unwrap_or_else(|e| panic!("an OpenAI Decisions reply writes: {e:?}"));
        let again = dispatch::decode_response(dialect, 200, headers, &written, &ctx)
            .unwrap_or_else(|e| panic!("a written OpenAI Decisions reply reads again: {e:?}"));
        assert_eq!(again.kind(), reply.kind());
        response(&reply);
    }
}

fn gemini_decisions(data: &[u8], headers: &HeaderList) {
    let dialect = DialectId::GeminiDecisions;
    let Ok(asked) = dispatch::decode_request(
        dialect,
        RequestKind::Decide,
        GEMINI_DECISION.as_bytes(),
        headers,
    ) else {
        return;
    };
    let mut ctx = EgressCtx::new(&asked);
    if dispatch::encode_request(dialect, &asked, &mut ctx).is_err() {
        return;
    }
    match dispatch::decode_response(dialect, 200, headers, data, &ctx) {
        Ok(reply) => {
            let written =
                dispatch::encode_response(dialect, &reply, &EncodeCtx::for_request(asked.clone()))
                    .unwrap_or_else(|e| panic!("a Gemini Decisions reply writes: {e:?}"));
            let again = dispatch::decode_response(dialect, 200, headers, &written, &ctx)
                .unwrap_or_else(|e| panic!("a written Gemini Decisions reply reads again: {e:?}"));
            assert_eq!(again.kind(), reply.kind());
            response(&reply);
        }
        Err(e) => {
            for target in DialectId::ALL {
                let _ = dispatch::encode_error(target, &e);
            }
        }
    }
}

pub fn image_size(data: &[u8]) {
    if let Some(info) = kaeso_codecs::image_size::image_info(data) {
        assert!(info.width > 0 && info.height > 0);
        assert_eq!(kaeso_codecs::image_size::image_info(data), Some(info));
    }
}

fn nested(data: &[u8], salt: u8, headers: &HeaderList) {
    let Ok(inner) = std::str::from_utf8(data) else {
        return;
    };
    if !salt.is_multiple_of(8)
        || kaeso_kpp::serde_json::from_str::<&kaeso_kpp::serde_json::value::RawValue>(inner)
            .is_err()
    {
        return;
    }
    let levels = usize::from(salt) * NESTING_STEP;
    let mut blocks = TOOL_RESULT_OPEN.repeat(levels);
    blocks.push_str(inner);
    blocks.push_str(&"]}".repeat(levels));
    let request = format!(
        r#"{{"model":"m","max_tokens":1,"messages":[{{"role":"user","content":[{blocks}]}}]}}"#
    );
    if let Ok(req) = dispatch::decode_request(
        DialectId::AnthropicMessages,
        RequestKind::Generate,
        request.as_bytes(),
        headers,
    ) {
        self::request(DialectId::AnthropicMessages, &req);
    }
    let reply = format!(
        r#"{{"id":"msg_fuzz","type":"message","role":"assistant","model":"m","content":[{blocks}],"stop_reason":"end_turn","stop_sequence":null,"usage":{{"input_tokens":1,"output_tokens":1}}}}"#
    );
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off);
    if let Ok(reply) = dispatch::decode_response(
        DialectId::AnthropicMessages,
        200,
        headers,
        reply.as_bytes(),
        &ctx,
    ) {
        response(&reply);
    }
}

fn request(dialect: DialectId, req: &Request) {
    if req.validate().is_err() {
        return;
    }
    if let Request::Generate(generate) | Request::CountTokens(generate) = req {
        let _ = generate.required_capabilities();
    }
    for target in DialectId::ALL {
        let mut ctx = EgressCtx::new(req);
        if dispatch::check(target, req, &ctx).is_err() {
            continue;
        }
        let _ = dispatch::encode_request(target, req, &mut ctx);
    }
    // A compatible provider that lists the input item types it takes, whose profile rewrites
    // what OpenAI's leaves alone: agent messages, local shell items, a bare tool_choice.
    let mut ctx = EgressCtx::new(req)
        .with_responses_profile(ResponsesProfile::compatible("SpaceX").xai_input_items());
    if dispatch::check(DialectId::OpenAiResponses, req, &ctx).is_ok() {
        let _ = dispatch::encode_request(DialectId::OpenAiResponses, req, &mut ctx);
    }
    if let Request::Decide(decide) = req {
        let _ = decide.required_capabilities();
        for profile in SYSTEM_ONE_PROFILES {
            let mut ctx = EgressCtx::new(req).with_system_one_profile(profile);
            let _ = dispatch::encode_request(DialectId::SystemOne, req, &mut ctx);
        }
        for profile in DECISIONS_PROFILES {
            let mut ctx = EgressCtx::new(req).with_decisions_profile(profile);
            let _ = dispatch::encode_request(DialectId::OpenAiDecisions, req, &mut ctx);
        }
    }
    let _ = dispatch::encode_response(
        dialect,
        &empty_reply(req),
        &EncodeCtx::for_request(req.clone()),
    );
}

fn empty_reply(req: &Request) -> Reply {
    match req.kind() {
        RequestKind::Embed => Reply::Embed(EmbedResponse::new(req.model(), Vec::new())),
        RequestKind::CountTokens => Reply::CountTokens(CountTokensResponse::new(0)),
        RequestKind::Image => Reply::Image(ImageResponse::new(req.model(), Vec::new())),
        RequestKind::Decide => {
            Reply::Decide(kaeso_kpp::DecideResponse::new(req.model(), Vec::new()))
        }
        _ => Reply::Generate(Response::new("resp_fuzz", req.model(), Vec::new())),
    }
}

// A video job read as a provider reports it, a file it names, and OpenAI's remix body and
// queries, then written back as OpenAI's video resource and listing.
fn videos(dialect: DialectId, data: &[u8], headers: &HeaderList, upload: &HeaderList) {
    let ctx = EgressCtx::for_kind(RequestKind::Video, StreamMode::Off)
        .with_videos_profile(kaeso_codecs::openai_videos::VideosProfile::TOGETHER);
    for c in [
        EgressCtx::for_kind(RequestKind::Video, StreamMode::Off),
        ctx,
    ] {
        if let Ok(job) = dispatch::decode_video_poll(dialect, 200, headers, data, &c) {
            response(&Reply::Video(job.clone()));
            let _ = kaeso_codecs::openai_videos::encode_list(&kaeso_kpp::VideoList::new(
                vec![job],
                true,
            ));
        }
    }
    let _ = dispatch::decode_video_file(dialect, 200, headers, data);
    if dialect == DialectId::OpenAiVideos {
        for h in [headers, upload] {
            if let Ok(req) = kaeso_codecs::openai_videos::decode_remix(data, h) {
                request(dialect, &req);
            }
            if let Ok(req) = dispatch::decode_request(dialect, RequestKind::Video, data, h) {
                request(dialect, &req);
            }
        }
        if let Ok(q) = std::str::from_utf8(data) {
            let _ = kaeso_codecs::openai_videos::decode_list_query(q);
            let _ = kaeso_codecs::openai_videos::decode_content_query(q);
        }
    }
}

fn response(reply: &Reply) {
    let ctx = EncodeCtx::new(reply.kind(), StreamMode::Off);
    for target in DialectId::ALL {
        let _ = dispatch::encode_response(target, reply, &ctx);
    }
}

fn other_family(dialect: DialectId) -> DialectId {
    if dialect == DialectId::AnthropicMessages {
        DialectId::OpenAiChat
    } else {
        DialectId::AnthropicMessages
    }
}

fn models(dialect: DialectId, data: &[u8], salt: u8, headers: &HeaderList) {
    let other = other_family(dialect);
    let status = if salt.is_multiple_of(2) {
        200
    } else {
        400 + u16::from(salt)
    };
    if let Ok(list) = dispatch::decode_models(dialect, status, headers, data) {
        let _ = dispatch::encode_models(dialect, &list);
        if let Ok(bytes) = dispatch::encode_models(other, &list)
            && let Ok(back) = dispatch::decode_models(other, 200, headers, &bytes)
        {
            let _ = dispatch::encode_models(dialect, &back);
        }
        let query = std::str::from_utf8(data)
            .ok()
            .and_then(|q| dispatch::decode_models_query(dialect, q).ok())
            .unwrap_or_default();
        let _ = ModelList::page(&list.models, &query, Some(u32::from(salt)));
    }
    if let Ok(model) = dispatch::decode_model(dialect, status, headers, data) {
        let _ = dispatch::encode_model(dialect, &model);
        if let Ok(bytes) = dispatch::encode_model(other, &model)
            && let Ok(back) = dispatch::decode_model(other, 200, headers, &bytes)
        {
            let _ = dispatch::encode_model(dialect, &back);
        }
    }
}

fn stream(dialect: DialectId, data: &[u8]) {
    let Ok(mut decoder) =
        dispatch::stream_decoder(dialect, &EgressCtx::for_kind(RequestKind::Generate, LIVE))
    else {
        return;
    };
    let mut events = Vec::new();
    for chunk in data.chunks(chunk_size(data)) {
        events.extend(decoder.feed(chunk));
    }
    events.extend(decoder.finish());
    for target in DialectId::ALL {
        reencode(target, &events);
    }
}

fn reencode(target: DialectId, events: &[StreamEvent]) {
    let Ok(mut encoder) =
        dispatch::stream_encoder(target, &EncodeCtx::new(RequestKind::Generate, LIVE))
    else {
        return;
    };
    for event in events {
        let _ = encoder.encode(event);
        let _ = encoder.keepalive();
    }
    let _ = encoder.finish();
}

fn parse<'a>(
    limit: usize,
    chunks: impl IntoIterator<Item = &'a [u8]>,
) -> Result<Vec<SseItem>, SseError> {
    let mut parser = SseParser::with_limit(limit);
    let mut items = Vec::new();
    for chunk in chunks {
        parser.feed_into(chunk, &mut items)?;
    }
    items.extend(parser.finish()?);
    Ok(items)
}

pub fn sse(data: &[u8]) {
    let whole = parse(SSE_LIMIT, [data]);
    let chunked = parse(SSE_LIMIT, data.chunks(chunk_size(data)));
    assert_eq!(whole, chunked);
    let bytewise = parse(SSE_LIMIT, data.chunks(1));
    assert_eq!(whole, bytewise);
    if let Ok(items) = whole {
        let mut written = Vec::new();
        for item in &items {
            write_item(&mut written, item);
        }
        let limit = SSE_LIMIT.max(written.len());
        assert_eq!(parse(limit, [written.as_slice()]), Ok(items));
    }
}

pub fn openai_realtime(data: &[u8]) {
    use kaeso_codecs::openai_realtime::{self as rt, ClientEvent, ServerEvent};
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    // A turn's fixture holds one event a line; a single event is read whole as well.
    for event in std::iter::once(text).chain(text.lines()) {
        match rt::read_client_event(event) {
            Ok(ClientEvent::SessionUpdate(update)) => {
                let written = update.encode();
                let again = match rt::read_client_event(&written) {
                    Ok(ClientEvent::SessionUpdate(again)) => again,
                    other => panic!("a written session.update reads again: {other:?}"),
                };
                assert_eq!(again.session, update.session);
                let named = update.session.model.is_some();
                let renamed = again.with_model("fuzz-model");
                let model = renamed.session.model.as_deref();
                assert_eq!(model, named.then_some("fuzz-model"));
            }
            Ok(_) => {}
            Err(e) => {
                let caused_by = rt::event_id(event);
                let (written, close) = rt::error_event(&e, "event_fuzz", caused_by.as_deref());
                assert!(close == 1008 || close == 1011);
                assert!(matches!(
                    rt::read_server_event(&written),
                    Ok(ServerEvent::Error(_))
                ));
            }
        }
        if let Ok(ServerEvent::ResponseDone(done)) = rt::read_server_event(event)
            && let Some(usage) = done.usage
        {
            assert!(usage.input_audio_tokens.is_some() && usage.output_audio_tokens.is_some());
            let _ = usage.total_tokens();
        }
    }
    let offered = rt::read_subprotocols(text.lines());
    assert!(offered.key.as_deref() != Some(""));
    let _ = rt::Unserved::from_path(text).map(rt::Unserved::error);
    let _ = rt::is_client_secret(text);
}

pub fn mcp(data: &[u8]) {
    if let Ok(text) = std::str::from_utf8(data) {
        let encoded = headers::encode(text);
        assert_eq!(headers::decode(encoded.as_bytes()).as_deref(), Some(text));
        let name = names::exposed("fuzz", text);
        assert!(!name.is_empty() && name.len() <= names::MAX_NAME);
    }
    let Ok(message) = Message::parse(data) else {
        return;
    };
    let written = message.to_vec();
    let again = match Message::parse(&written) {
        Ok(m) => m,
        Err(e) => panic!("a written message doesn't parse again: {}", e.message),
    };
    assert_eq!(again.kind(), message.kind());
    assert_eq!(again.to_vec(), written);
    let request = RequestHeaders {
        protocol_version: Some(if salt(data).is_multiple_of(2) {
            b"2026-07-28"
        } else {
            b"2025-11-25"
        }),
        method: message.method().map(str::as_bytes),
        name: data.get(..usize::from(salt(data)).min(data.len())),
    };
    if let Ok(version) = headers::version_of(&request, &message) {
        let _ = headers::check(version, &request, &message);
    }
    let mut renamed = message.clone();
    renamed.set_name("fuzz__renamed");
    if renamed.name_field().is_some() && renamed.params().is_some() {
        let bytes = renamed.to_vec();
        let parsed = match Message::parse(&bytes) {
            Ok(m) => m,
            Err(e) => panic!("a renamed message doesn't parse again: {}", e.message),
        };
        assert_eq!(parsed.name().as_deref(), Some("fuzz__renamed"));
    }
}

pub fn audio_length(data: &[u8]) {
    if let Some(length) = kaeso_codecs::audio_length::audio_duration(data) {
        assert!(length.as_secs_f64() > 0.0 && length.as_secs_f64() <= 24.0 * 3600.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_just_under_the_limit_round_trips_although_writing_it_adds_a_colon_to_every_line() {
        let data = "{\n".repeat((SSE_LIMIT - 2) / 2);
        sse(data.as_bytes());
    }

    #[test]
    fn a_fal_request_id_with_dots_in_it_is_a_path_fal_returned() {
        let body = br#"{"status":"COMPLETED","response_url":"https://queue.fal.run/fal-ai/flux/requests/12...ab"}"#;
        decoders(DialectId::Fal, body);
    }
}

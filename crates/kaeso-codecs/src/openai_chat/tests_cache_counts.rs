use kaeso_kpp::{
    CacheWriteBreakdown, Reply, RequestKind, Response, StreamEvent, StreamMode, Usage,
};
use serde_json::{Value, json};

use super::{CacheCounts, ChatProfile, OpenAiChat};
use crate::codec::{Codec, EgressCtx, EncodeCtx, HeaderList};
use crate::test_support::fixtures;

const DIGITALOCEAN: ChatProfile =
    ChatProfile::compatible("DigitalOcean").top_level_cache(&["anthropic-"]);

fn fixture(name: &str) -> Vec<u8> {
    let wanted = format!("providers/digitalocean/{name}");
    fixtures("openai_chat", "responses", "json")
        .into_iter()
        .find(|(n, _)| *n == wanted)
        .unwrap_or_else(|| panic!("no fixture {wanted}"))
        .1
}

fn reply_with(profile: ChatProfile, body: &[u8]) -> Response {
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_chat_profile(profile);
    match OpenAiChat::decode_response(200, &HeaderList::new(), body, &ctx).unwrap() {
        Reply::Generate(r) => r,
        other => panic!("{other:?}"),
    }
}

fn counts(u: &Usage) -> (u64, u64, u64, u64) {
    (
        u.input_tokens,
        u.cache_read_tokens,
        u.cache_write_tokens,
        u.output_tokens,
    )
}

#[test]
fn a_claude_models_cache_reads_count_beside_its_prompt_tokens() {
    let r = reply_with(DIGITALOCEAN, &fixture("claude-cache-doc"));
    assert_eq!(counts(&r.usage), (14, 1043, 0, 100));
    assert_eq!(r.usage.total_input_tokens(), 1057);

    let plain = reply_with(
        ChatProfile::compatible("DigitalOcean"),
        &fixture("claude-cache-doc"),
    );
    assert_eq!(counts(&plain.usage), (14, 0, 0, 100));
}

#[test]
fn a_claude_models_cache_writes_keep_their_five_minute_and_one_hour_split() {
    let body = json!({
        "id": "", "object": "chat.completion", "created": 1, "model": "anthropic-claude-sonnet-5.5",
        "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": "Done."}}],
        "usage": {"prompt_tokens": 14, "completion_tokens": 2, "total_tokens": 16,
            "cache_read_input_tokens": 0, "cache_created_input_tokens": 1043,
            "cache_creation": {"ephemeral_5m_input_tokens": 1000, "ephemeral_1h_input_tokens": 43}}
    });
    let r = reply_with(DIGITALOCEAN, body.to_string().as_bytes());
    assert_eq!(counts(&r.usage), (14, 0, 1043, 2));
    assert_eq!(
        r.usage.cache_write_breakdown,
        Some(CacheWriteBreakdown::new(1000, 43))
    );
}

#[test]
fn other_models_count_their_cache_inside_prompt_tokens() {
    let openai = reply_with(DIGITALOCEAN, &fixture("openai-cache-doc"));
    assert_eq!(counts(&openai.usage), (0, 0, 1200, 35));
    assert_eq!(openai.usage.cache_write_breakdown, None);

    let hosted = reply_with(DIGITALOCEAN, &fixture("hosted-cache-doc"));
    assert_eq!(counts(&hosted.usage), (86, 128, 0, 217));

    let read = json!({
        "id": "x", "object": "chat.completion", "created": 1, "model": "openai-gpt-4o-mini",
        "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": "Hi."}}],
        "usage": {"prompt_tokens": 1200, "completion_tokens": 34, "total_tokens": 1234,
            "cache_read_input_tokens": 1200, "cache_created_input_tokens": 0}
    });
    let r = reply_with(DIGITALOCEAN, read.to_string().as_bytes());
    assert_eq!(counts(&r.usage), (0, 1200, 0, 34));
}

#[test]
fn a_chat_app_gets_the_whole_prompt_in_prompt_tokens_with_the_cache_in_its_details() {
    let r = reply_with(DIGITALOCEAN, &fixture("claude-cache-doc"));
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::Off);
    let out = OpenAiChat::encode_response(&Reply::Generate(r), &ctx).unwrap();
    let sent: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(sent["usage"]["prompt_tokens"], 1057);
    assert_eq!(
        sent["usage"]["prompt_tokens_details"]["cached_tokens"],
        1043
    );
    assert_eq!(sent["usage"]["total_tokens"], 1157);
    assert_eq!(sent["usage"]["cache_read_input_tokens"], 1043);
}

#[test]
fn a_streamed_claude_usage_counts_its_cache_beside_the_prompt() {
    let chunks = [
        json!({"id": "c", "object": "chat.completion.chunk", "created": 1, "model": "anthropic-claude-haiku-4.5",
            "choices": [{"index": 0, "delta": {"role": "assistant", "content": "Hi"}, "finish_reason": null}]}),
        json!({"id": "c", "object": "chat.completion.chunk", "created": 1, "model": "anthropic-claude-haiku-4.5",
            "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}),
        json!({"id": "c", "object": "chat.completion.chunk", "created": 1, "model": "anthropic-claude-haiku-4.5",
            "choices": [], "usage": {"prompt_tokens": 9, "completion_tokens": 1, "total_tokens": 10,
                "cache_read_input_tokens": 2048, "cache_created_input_tokens": 0}}),
    ];
    let mut bytes: String = chunks.iter().map(|c| format!("data: {c}\n\n")).collect();
    bytes.push_str("data: [DONE]\n\n");
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true))
        .with_chat_profile(DIGITALOCEAN);
    let mut decoder = OpenAiChat::stream_decoder(&ctx);
    let mut events = decoder.feed(bytes.as_bytes());
    events.extend(decoder.finish());
    let usage = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage.clone(),
            _ => None,
        })
        .unwrap();
    assert_eq!(counts(&usage), (9, 2048, 0, 1));
}

#[test]
fn the_default_profile_reads_cache_from_the_details_only() {
    assert_eq!(ChatProfile::OPENAI.reply.cache_counts, CacheCounts::Details);
    let r = reply_with(ChatProfile::OPENAI, &fixture("openai-cache-doc"));
    assert_eq!(counts(&r.usage), (1200, 0, 0, 35));
}

#[test]
fn a_claude_models_top_level_counts_win_over_details_that_say_zero() {
    let body = json!({
        "id": "", "object": "chat.completion", "created": 1, "model": "anthropic-claude-opus-4.5",
        "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": "Done."}}],
        "usage": {"prompt_tokens": 14, "completion_tokens": 2, "total_tokens": 16,
            "prompt_tokens_details": {"cached_tokens": 0},
            "cache_read_input_tokens": 1043, "cache_created_input_tokens": 0}
    });
    let r = reply_with(DIGITALOCEAN, body.to_string().as_bytes());
    assert_eq!(counts(&r.usage), (14, 1043, 0, 2));
}

#[test]
fn top_level_cache_fields_in_another_form_leave_the_usage_readable() {
    for profile in [ChatProfile::OPENAI, DIGITALOCEAN] {
        let body = json!({
            "id": "", "object": "chat.completion", "created": 1, "model": "some-model",
            "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": "Done."}}],
            "usage": {"prompt_tokens": 20, "completion_tokens": 2, "total_tokens": 22,
                "prompt_tokens_details": {"cached_tokens": 5},
                "cache_read_input_tokens": 5.0, "cache_created_input_tokens": "0", "cache_creation": 0}
        });
        let r = reply_with(profile, body.to_string().as_bytes());
        assert_eq!(counts(&r.usage), (15, 5, 0, 2), "{profile:?}");
    }
}

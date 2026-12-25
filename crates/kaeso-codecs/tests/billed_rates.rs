#![cfg(test)]

//! The rate a provider says it bills a request at reaches the usage alike from a whole reply, a
//! decoded stream and a stream passed through.

use std::path::Path;
use std::sync::Arc;

use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch, passthrough};
use kaeso_kpp::{
    DialectId, GenerateRequest, Message, Reply, Request, StreamEvent, StreamMode, Usage,
};

fn fixture(dialect: DialectId, path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(dialect.as_str())
        .join(path);
    std::fs::read_to_string(file).unwrap()
}

fn request() -> Arc<Request> {
    let mut req = GenerateRequest::new("m").with_message(Message::user("hi"));
    req.stream = StreamMode::on(true);
    Arc::new(Request::Generate(req))
}

fn whole(dialect: DialectId, body: &str) -> Usage {
    let ctx = EgressCtx::new(&request());
    match dispatch::decode_response(dialect, 200, &HeaderList::new(), body.as_bytes(), &ctx) {
        Ok(Reply::Generate(r)) => r.usage,
        other => panic!("{other:?}"),
    }
}

fn streamed(dialect: DialectId, sse: &str) -> Usage {
    let mut decoder = dispatch::stream_decoder(dialect, &EgressCtx::new(&request())).unwrap();
    let mut events = decoder.feed(sse.as_bytes());
    events.extend(decoder.finish());
    events
        .into_iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage,
            _ => None,
        })
        .last()
        .unwrap()
}

fn passed(dialect: DialectId, sse: &str) -> Usage {
    let req = request();
    let mut pass = passthrough::for_stream(
        dialect,
        &EgressCtx::new(&req),
        &EncodeCtx::for_request(Arc::clone(&req)),
    )
    .unwrap();
    let mut out = Vec::new();
    pass.feed(sse.as_bytes(), &mut out);
    pass.finish(&mut out);
    pass.summary().usage
}

// The fixture with every value of `service_tier` replaced.
fn served_at(tier: &str, text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("\"service_tier\"") {
        let (before, field) = rest.split_at(at);
        let end = field.find([',', '}', '\n']).unwrap();
        out.push_str(before);
        out.push_str(&format!("\"service_tier\":{tier}"));
        rest = &field[end..];
    }
    assert!(!out.is_empty(), "the fixture names no tier");
    out + rest
}

#[test]
fn openais_tier_reaches_the_usage_unless_it_is_the_list_price() {
    for (dialect, reply, stream) in [
        (
            DialectId::OpenAiChat,
            "responses/json-object.json",
            "streams/stream-include-usage.sse",
        ),
        (
            DialectId::OpenAiResponses,
            "responses/file-input-url.json",
            "streams/recorded-web-search-stream.sse",
        ),
    ] {
        let (reply, stream) = (fixture(dialect, reply), fixture(dialect, stream));
        for (tier, billed_as) in [
            ("\"flex\"", Some("flex")),
            ("\"priority\"", Some("priority")),
            ("\"default\"", None),
            ("null", None),
            ("7", None),
        ] {
            let expected: Vec<&str> = billed_as.into_iter().collect();
            for (path, usage) in [
                ("whole", whole(dialect, &served_at(tier, &reply))),
                ("streamed", streamed(dialect, &served_at(tier, &stream))),
                ("passed through", passed(dialect, &served_at(tier, &stream))),
            ] {
                assert_eq!(usage.billed_as, expected, "{dialect} {path} {tier}");
                assert!(usage.output_tokens > 0, "{dialect} {path} {tier}");
            }
        }
    }
}

#[test]
fn claudes_rate_and_compaction_reach_a_streams_usage() {
    let a = DialectId::AnthropicMessages;
    let sse = fixture(a, "streams/text-simple.sse");
    let mut parts = sse.splitn(3, "\"usage\":{");
    let (head, start, delta) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    let sse = format!(
        "{head}\"usage\":{{\"speed\":\"fast\",{start}\"usage\":{{\"iterations\":[{{\"type\":\"compaction\",\"input_tokens\":180000,\"output_tokens\":3500}}],{delta}"
    );
    let plain = streamed(a, &fixture(a, "streams/text-simple.sse"));
    for usage in [streamed(a, &sse), passed(a, &sse)] {
        assert_eq!(
            usage.billed_as,
            ["fast"],
            "only the stream's start names it"
        );
        assert_eq!(usage.input_tokens, plain.input_tokens + 180_000);
        assert_eq!(usage.output_tokens, plain.output_tokens + 3_500);
        assert_eq!(usage.without_passes().input_tokens, plain.input_tokens);
    }
}

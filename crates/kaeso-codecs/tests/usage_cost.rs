#![cfg(test)]

use std::path::Path;
use std::sync::Arc;

use kaeso_codecs::testing::{json_bytes_diff, sse_diff};
use kaeso_codecs::{
    Amount, Cost, EgressCtx, EncodeCtx, HeaderList, LocalCost, Pricer, dispatch, passthrough,
};
use kaeso_kpp::{
    DialectId, GenerateRequest, Message, Request, RequestKind, ResponseDelta, ResponseStart,
    ResponseStop, StopReason, StreamEvent, StreamMode, Usage,
};

const DIALECTS: [DialectId; 4] = [
    DialectId::OpenAiChat,
    DialectId::OpenAiResponses,
    DialectId::AnthropicMessages,
    DialectId::Gemini,
];

fn base(dialect: DialectId) -> (&'static str, &'static str) {
    match dialect {
        DialectId::OpenAiChat => ("json-object.json", "stream-include-usage.sse"),
        DialectId::OpenAiResponses => ("text-input-string.json", "text-basic-stream.sse"),
        DialectId::AnthropicMessages => ("text-simple.json", "text-simple.sse"),
        _ => ("recorded-text-simple.json", "recorded-stream-text.sse"),
    }
}

fn fixture(dialect: DialectId, path: &str) -> Vec<u8> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(dialect.as_str())
        .join(path);
    std::fs::read(file).unwrap()
}

fn request() -> Arc<Request> {
    let mut req = GenerateRequest::new("m").with_message(Message::user("hi"));
    req.stream = StreamMode::on(true);
    Arc::new(Request::Generate(req))
}

fn cost() -> Cost {
    Cost::new(Amount::parse("0.000315").unwrap())
        .partial(true)
        .with_local(LocalCost::new("EUR", Amount::parse("0.00029").unwrap()))
}

fn priced() -> Pricer {
    Pricer::new(|usage: &Usage| (usage.output_tokens > 0).then(cost))
}

fn reply(dialect: DialectId, file: &str, pricer: Option<Pricer>) -> Vec<u8> {
    let req = request();
    let decoded = dispatch::decode_response(
        dialect,
        200,
        &HeaderList::new(),
        &fixture(dialect, &format!("responses/{file}")),
        &EgressCtx::new(&req),
    )
    .unwrap();
    let mut ctx = EncodeCtx::for_request(req);
    ctx.pricer = pricer;
    dispatch::encode_response(dialect, &decoded, &ctx).unwrap()
}

fn stream(dialect: DialectId, file: &str, pricer: Option<Pricer>) -> Vec<u8> {
    let req = request();
    let mut decoder = dispatch::stream_decoder(dialect, &EgressCtx::new(&req)).unwrap();
    let mut events = decoder.feed(&fixture(dialect, &format!("streams/{file}")));
    events.extend(decoder.finish());
    let mut ctx = EncodeCtx::for_request(req);
    ctx.pricer = pricer;
    let mut encoder = dispatch::stream_encoder(dialect, &ctx).unwrap();
    let mut out = Vec::new();
    for event in &events {
        out.extend(encoder.encode(event).unwrap());
    }
    out.extend(encoder.finish().unwrap());
    out
}

fn passed(dialect: DialectId, file: &str, pricer: Option<Pricer>) -> Option<Vec<u8>> {
    let req = request();
    let mut ctx = EncodeCtx::for_request(req.clone());
    ctx.pricer = pricer;
    let mut pass = passthrough::for_stream(dialect, &EgressCtx::new(&req), &ctx)?;
    let mut out = Vec::new();
    for piece in fixture(dialect, &format!("streams/{file}")).chunks(17) {
        assert!(pass.feed(piece, &mut out).error.is_none());
    }
    assert!(pass.finish(&mut out).error.is_none());
    Some(out)
}

fn same_json(what: &str, expected: &[u8], actual: &[u8]) {
    if let Some(diff) = json_bytes_diff(expected, actual) {
        panic!("{what}: {diff}");
    }
}

fn same_sse(what: &str, expected: &[u8], actual: &[u8]) {
    if let Some(diff) = sse_diff(expected, actual) {
        panic!("{what}: {diff}");
    }
}

#[test]
fn a_reply_says_its_cost_in_its_usage() {
    for dialect in DIALECTS {
        let expected = fixture(dialect, "responses/usage-cost.json");
        let actual = reply(dialect, base(dialect).0, Some(priced()));
        same_json(dialect.as_str(), &expected, &actual);
    }
}

#[test]
fn a_stream_says_its_cost_in_its_last_usage() {
    for dialect in DIALECTS {
        let expected = fixture(dialect, "streams/stream-usage-cost.sse");
        let actual = stream(dialect, base(dialect).1, Some(priced()));
        same_sse(dialect.as_str(), &expected, &actual);
        if let Some(actual) = passed(dialect, base(dialect).1, Some(priced())) {
            same_sse(dialect.as_str(), &expected, &actual);
        }
    }
}

#[test]
fn a_cost_another_gateway_wrote_round_trips_without_a_pricer() {
    for dialect in DIALECTS {
        let expected = fixture(dialect, "responses/usage-cost.json");
        same_json(
            dialect.as_str(),
            &expected,
            &reply(dialect, "usage-cost.json", None),
        );
        let expected = fixture(dialect, "streams/stream-usage-cost.sse");
        same_sse(
            dialect.as_str(),
            &expected,
            &stream(dialect, "stream-usage-cost.sse", None),
        );
        if let Some(actual) = passed(dialect, "stream-usage-cost.sse", None) {
            assert_eq!(expected, actual, "{dialect:?}");
        }
    }
}

#[test]
fn a_pricer_without_a_cost_takes_the_providers_cost_out() {
    let hidden = || Some(Pricer::fixed(None));
    for dialect in DIALECTS {
        let expected = reply(dialect, base(dialect).0, None);
        same_json(
            dialect.as_str(),
            &expected,
            &reply(dialect, "usage-cost.json", hidden()),
        );
        let expected = fixture(dialect, &format!("streams/{}", base(dialect).1));
        same_sse(
            dialect.as_str(),
            &expected,
            &stream(dialect, "stream-usage-cost.sse", hidden()),
        );
        if let Some(actual) = passed(dialect, "stream-usage-cost.sse", hidden()) {
            same_sse(dialect.as_str(), &expected, &actual);
        }
    }
}

#[test]
fn a_whole_cost_in_dollars_is_one_member() {
    let pricer = Pricer::fixed(Some(Cost::new(Amount::parse("1.5").unwrap())));
    let body = reply(DialectId::OpenAiChat, "json-object.json", Some(pricer));
    let usage = &serde_json::from_slice::<serde_json::Value>(&body).unwrap()["usage"];
    assert_eq!(usage["cost"], 1.5);
    for absent in ["cost_partial", "cost_currency", "cost_in_currency"] {
        assert!(usage.get(absent).is_none(), "{usage}");
    }
}

#[test]
fn an_amount_is_a_plain_decimal() {
    for good in ["0", "12", "0.000315", "3.10"] {
        assert_eq!(Amount::parse(good).unwrap().as_str(), good);
    }
    for bad in ["", "-1", "1e-7", ".5", "1.", "NaN", "1,5"] {
        assert!(Amount::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn a_cost_is_written_as_the_number_it_is_or_not_at_all() {
    let cost = |amount: &str| {
        let pricer = Pricer::fixed(Some(Cost::new(Amount::parse(amount).unwrap())));
        let body = reply(DialectId::OpenAiChat, "json-object.json", Some(pricer));
        serde_json::from_slice::<serde_json::Value>(&body).unwrap()["usage"]
            .get("cost")
            .map(ToString::to_string)
    };
    for (amount, written) in [
        ("0", "0"),
        ("2.0", "2"),
        ("0.000000315", "3.15e-7"),
        ("123.123456789012", "123.123456789012"),
    ] {
        assert_eq!(cost(amount).as_deref(), Some(written), "{amount}");
    }
    assert_eq!(cost("1234.1234567890123"), None);
}

fn chat_request(stream_options: &str) -> Arc<Request> {
    let body = format!(
        r#"{{"model":"m","messages":[{{"role":"user","content":"Hi"}}],"stream":true,"stream_options":{stream_options}}}"#
    );
    Arc::new(
        dispatch::decode_request(
            DialectId::OpenAiChat,
            RequestKind::Generate,
            body.as_bytes(),
            &HeaderList::new(),
        )
        .unwrap(),
    )
}

// Every usage object a stream carries, in order, as JSON.
fn usages(sse: &[u8]) -> Vec<serde_json::Value> {
    fn find(v: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
        match v {
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    if (key == "usage" || key == "usageMetadata") && value.is_object() {
                        out.push(value.clone());
                    } else {
                        find(value, out);
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|i| find(i, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for line in String::from_utf8_lossy(sse).lines() {
        if let Some(data) = line.strip_prefix("data: ")
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(data)
        {
            find(&v, &mut out);
        }
    }
    out
}

fn costs(sse: &[u8]) -> Vec<serde_json::Value> {
    usages(sse)
        .into_iter()
        .filter_map(|u| u.get("cost").cloned())
        .collect()
}

fn every_output(
    events: &[StreamEvent],
    req: &Arc<Request>,
    pricer: &Pricer,
) -> Vec<(DialectId, Vec<u8>)> {
    DIALECTS
        .iter()
        .map(|&dialect| {
            let mut ctx = EncodeCtx::for_request(Arc::clone(req));
            ctx.pricer = Some(pricer.clone());
            let mut encoder = dispatch::stream_encoder(dialect, &ctx).unwrap();
            let mut out = Vec::new();
            for event in events {
                out.extend(encoder.encode(event).unwrap());
            }
            out.extend(encoder.finish().unwrap());
            (dialect, out)
        })
        .collect()
}

#[test]
fn running_usage_on_every_chunk_says_the_cost_once_at_the_end() {
    let bytes = fixture(DialectId::OpenAiChat, "streams/usage-every-chunk.sse");
    let pricer = Pricer::new(|u: &Usage| {
        Some(Cost::new(
            Amount::parse(&format!("0.{:03}", u.output_tokens)).unwrap(),
        ))
    });
    for options in [
        r#"{"include_usage":true}"#,
        r#"{"include_usage":true,"continuous_usage_stats":true}"#,
    ] {
        let req = chat_request(options);
        let mut decoder =
            dispatch::stream_decoder(DialectId::OpenAiChat, &EgressCtx::new(&req)).unwrap();
        let mut events = decoder.feed(&bytes);
        events.extend(decoder.finish());
        for (dialect, out) in every_output(&events, &req, &pricer) {
            let shown = costs(&out);
            assert_eq!(shown, [serde_json::json!(0.005)], "{dialect:?} {options}");
            let last = usages(&out).pop().unwrap();
            assert_eq!(last["cost"], 0.005, "{dialect:?} {options}: the last usage");
        }
        let mut ctx = EncodeCtx::for_request(Arc::clone(&req));
        ctx.pricer = Some(pricer.clone());
        let mut pass =
            passthrough::for_stream(DialectId::OpenAiChat, &EgressCtx::new(&req), &ctx).unwrap();
        let mut out = Vec::new();
        for piece in bytes.chunks(29) {
            assert!(pass.feed(piece, &mut out).error.is_none());
        }
        assert!(pass.finish(&mut out).error.is_none());
        assert_eq!(
            costs(&out),
            [serde_json::json!(0.005)],
            "passthrough {options}"
        );
        assert_eq!(
            usages(&out).pop().unwrap()["cost"],
            0.005,
            "passthrough {options}"
        );
    }
}

// A Chat stream with running usage that breaks before its finish ends with the count so far,
// which every app gets without a cost: a reply that breaks is not billed.
#[test]
fn a_stream_that_breaks_says_its_count_so_far_without_a_cost() {
    let bytes = fixture(DialectId::OpenAiChat, "streams/usage-every-chunk.sse");
    let text = String::from_utf8(bytes).unwrap();
    let before_finish: String = text.split_inclusive("\n\n").take(5).collect();
    let req = chat_request(r#"{"include_usage":true}"#);
    let mut decoder =
        dispatch::stream_decoder(DialectId::OpenAiChat, &EgressCtx::new(&req)).unwrap();
    let mut events = decoder.feed(before_finish.as_bytes());
    events.extend(decoder.finish());
    let so_far = match &events[events.len() - 2..] {
        [StreamEvent::ResponseDelta(d), StreamEvent::Error(_)] if d.stop.is_none() => {
            d.usage.clone().unwrap()
        }
        other => panic!("the count so far, then the error: {other:?}"),
    };
    assert_eq!((so_far.input_tokens, so_far.output_tokens), (12, 4));
    for (dialect, out) in every_output(&events, &req, &priced()) {
        assert!(
            costs(&out).is_empty(),
            "{dialect:?}: {}",
            String::from_utf8_lossy(&out)
        );
    }
}

#[test]
fn a_stream_that_ends_without_its_usage_says_no_cost() {
    let mut start_usage = Usage::default();
    start_usage.input_tokens = 12;
    let mut start = ResponseStart::new("msg_1", "m");
    start.usage = Some(start_usage);
    let events = [
        StreamEvent::ResponseStart(start),
        StreamEvent::ResponseDelta(ResponseDelta::new(Some(StopReason::EndTurn), None)),
        StreamEvent::ResponseStop(ResponseStop::default()),
    ];
    let req = request();
    for (dialect, out) in every_output(&events, &req, &priced()) {
        assert!(
            costs(&out).is_empty(),
            "{dialect:?}: {}",
            String::from_utf8_lossy(&out)
        );
    }
}

#[test]
fn a_stream_passed_through_loses_a_cost_the_provider_wrote_at_its_start() {
    let sse = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"m\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{\"input_tokens\":12,\"output_tokens\":1,\"cost\":0.5}}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi\"}}\n\n",
        "event: content_block_stop\n",
        "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":2,\"cost\":0.5}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );
    let req = request();
    for (pricer, expected) in [
        (Pricer::fixed(None), Vec::new()),
        (priced(), vec![serde_json::json!(0.000315)]),
    ] {
        let mut ctx = EncodeCtx::for_request(Arc::clone(&req));
        ctx.pricer = Some(pricer);
        let mut pass =
            passthrough::for_stream(DialectId::AnthropicMessages, &EgressCtx::new(&req), &ctx)
                .unwrap();
        let mut out = Vec::new();
        assert!(pass.feed(sse.as_bytes(), &mut out).error.is_none());
        assert!(pass.finish(&mut out).error.is_none());
        assert_eq!(costs(&out), expected, "{}", String::from_utf8_lossy(&out));
        assert!(String::from_utf8_lossy(&out).contains("event: message_start\n"));
    }
}

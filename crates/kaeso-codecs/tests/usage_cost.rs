#![cfg(test)]

use std::path::Path;
use std::sync::Arc;

use kaeso_codecs::testing::{json_bytes_diff, sse_diff};
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, Pricer, dispatch, passthrough};
use kaeso_kpp::{
    Amount, Cost, DialectId, GenerateRequest, LocalCost, Message, Request, StreamMode, Usage,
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
        let expected = fixture(dialect, "streams/usage-cost.sse");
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
        let expected = fixture(dialect, "streams/usage-cost.sse");
        same_sse(
            dialect.as_str(),
            &expected,
            &stream(dialect, "usage-cost.sse", None),
        );
        if let Some(actual) = passed(dialect, "usage-cost.sse", None) {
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
            &stream(dialect, "usage-cost.sse", hidden()),
        );
        if let Some(actual) = passed(dialect, "usage-cost.sse", hidden()) {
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

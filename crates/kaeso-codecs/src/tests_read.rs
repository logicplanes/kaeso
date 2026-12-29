use std::cell::Cell;

use kaeso_kpp::{DialectId, KppError, Request, RequestKind};
use proptest::prelude::*;
use serde_json::Value;

use super::*;
use crate::test_support::fixtures;
use crate::{HeaderList, dispatch};

thread_local! {
    static ONLY_SERDE_JSON: Cell<bool> = const { Cell::new(false) };
    static WALKED: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn only_serde_json() -> bool {
    ONLY_SERDE_JSON.with(Cell::get)
}

// Text a reader was given to go through, as `bytes_walked` counts it.
pub(crate) fn walks(bytes: usize) {
    WALKED.with(|walked| walked.set(walked.get() + bytes));
}

fn bytes_walked(read: impl FnOnce()) -> usize {
    WALKED.with(|walked| walked.set(0));
    read();
    WALKED.with(Cell::get)
}

pub(crate) fn by_serde_json<T>(read: impl FnOnce() -> T) -> T {
    ONLY_SERDE_JSON.with(|only| only.set(true));
    let value = read();
    ONLY_SERDE_JSON.with(|only| only.set(false));
    value
}

const A: DialectId = DialectId::AnthropicMessages;
const C: DialectId = DialectId::OpenAiChat;
const R: DialectId = DialectId::OpenAiResponses;

fn decode(dialect: DialectId, body: &str) -> Result<Request, KppError> {
    dispatch::decode_request(
        dialect,
        RequestKind::Generate,
        body.as_bytes(),
        &HeaderList::new(),
    )
}

// The request or the error, the error with everything an app sees of it.
fn seen(decoded: &Result<Request, KppError>) -> String {
    match decoded {
        Ok(request) => serde_json::to_string(request).unwrap(),
        Err(e) => format!("{e:?}"),
    }
}

fn decoded_alike(dialect: DialectId, body: &str) -> Result<Request, KppError> {
    let new = decode(dialect, body);
    let old = by_serde_json(|| decode(dialect, body));
    assert_eq!(seen(&new), seen(&old), "{dialect:?} {body}");
    new
}

fn compact(body: &[u8]) -> String {
    let raw: Box<RawValue> = serde_json::from_slice(body).unwrap();
    let mut out = String::new();
    let mut rest = raw.get();
    while let Some(at) = rest.find(|c: char| c == '"' || c.is_ascii_whitespace()) {
        out.push_str(&rest[..at]);
        let end = if rest.as_bytes()[at] == b'"' {
            value_end(rest.as_bytes(), at)
        } else {
            at + 1
        };
        if rest.as_bytes()[at] == b'"' {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out + rest
}

pub(crate) fn conversations() -> Vec<(DialectId, String, String)> {
    [
        (A, "anthropic_messages"),
        (C, "openai_chat"),
        (R, "openai_responses"),
    ]
    .into_iter()
    .flat_map(|(dialect, folder)| {
        fixtures(folder, "requests", "json")
            .into_iter()
            .map(move |(name, body)| (dialect, name, compact(&body)))
    })
    .collect()
}

#[test]
fn every_fixture_decodes_as_serde_json_reads_it() {
    let mut settled = 0;
    let all = conversations();
    for (dialect, name, body) in &all {
        let spaced = serde_json::to_string_pretty(&serde_json::from_str::<Value>(body).unwrap());
        assert_eq!(
            decoded_alike(*dialect, body).is_ok(),
            decoded_alike(*dialect, &spaced.unwrap()).is_ok(),
            "{name}"
        );
        let (_, read) = crate::limits::checked(*dialect, body.as_bytes()).unwrap();
        settled += usize::from(read.piece().is_some());
    }
    assert_eq!(
        settled,
        all.len(),
        "a body as an app writes it is read by the reader"
    );
}

// Where values and members are in a compact body, outside of strings.
fn places(body: &str) -> Vec<(Option<usize>, usize, usize)> {
    fn walk(
        text: &[u8],
        key: Option<usize>,
        at: usize,
        out: &mut Vec<(Option<usize>, usize, usize)>,
    ) {
        let end = value_end(text, at);
        out.push((key, at, end));
        let mut i = at + 1;
        match text[at] {
            b'{' => {
                while text[i] != b'}' {
                    let start = i;
                    i = value_end(text, i) + 1;
                    assert_eq!(text[i - 1], b':');
                    walk(text, Some(start), i, out);
                    i = value_end(text, i);
                    i += usize::from(text[i] == b',');
                }
            }
            b'[' => {
                while text[i] != b']' {
                    walk(text, None, i, out);
                    i = value_end(text, i);
                    i += usize::from(text[i] == b',');
                }
            }
            _ => {}
        }
    }
    assert_eq!(value_end(body.as_bytes(), 0), body.len(), "{body}");
    let mut out = Vec::new();
    walk(body.as_bytes(), None, 0, &mut out);
    out
}

const VALUES: &[&str] = &[
    "null",
    "false",
    "true",
    "0",
    "-0",
    "1.0",
    "1e400",
    "9007199254740993",
    "3.10",
    "123456789012345678901234567890",
    r#""""#,
    r#""text""#,
    r#""\ud800""#,
    r#""😀""#,
    r#""a\/bé\n\"\\ longer than sixteen bytes\u0000""#,
    r#""auto""#,
    "[]",
    "{}",
    "[null]",
    r#"[""]"#,
    r#"{"type":"text","text":"x"}"#,
    r#"[{"type":"text","text":"x"}]"#,
    r#"{"a":1,"a":2}"#,
    r#"{"type":"ephemeral"}"#,
];

const MEMBERS: &[&str] = &[
    r#""x_new":1"#,
    r#""x_null":null"#,
    r#""x_raw":{"b":[1.0,2],"a":"\ud800"}"#,
    r#""a.b":1"#,
    r#""header:x":"y""#,
    r#""type":"text""#,
    r#""type":"text""#,
    r#""content":null"#,
    r#""id":"x""#,
    r#""role":"user""#,
    r#""cache_control":{"type":"ephemeral","ttl":"1h"}"#,
    r#""is_error":false"#,
    r#""status":null"#,
    r#""\ud800":1"#,
    r#""":0"#,
];

fn edited(body: &str, edit: u8, at: &prop::sample::Index, with: &prop::sample::Index) -> String {
    let places = places(body);
    let (key, start, end) = places[at.index(places.len())];
    let value = with.get(VALUES);
    match (edit, key) {
        (0, _) => format!("{}{value}{}", &body[..start], &body[end..]),
        (1, Some(key)) => format!("{}{},{}", &body[..key], with.get(MEMBERS), &body[key..]),
        (2, Some(key)) => format!("{},{}{}", &body[..end], &body[key..end], &body[end..]),
        (3, Some(key)) if body.as_bytes()[key + 1] != b'"' => {
            let first = body[key + 1..].chars().next().unwrap();
            let rest = &body[key + 1 + first.len_utf8()..];
            format!("{}\"\\u{:04x}{rest}", &body[..key], u32::from(first))
        }
        (4, Some(key)) if body.as_bytes()[end] == b',' => {
            format!("{}{}", &body[..key], &body[end + 1..])
        }
        _ => format!("{}[{}]{}", &body[..start], &body[start..end], &body[end..]),
    }
}

fn json() -> impl Strategy<Value = String> {
    let leaf = prop::sample::select(VALUES).prop_map(str::to_owned);
    leaf.prop_recursive(4, 32, 5, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..5).prop_map(|v| format!("[{}]", v.join(" , "))),
            prop::collection::vec(("(\\\\n|\\\\\"|[a-z é]){0,20}", inner), 0..5).prop_map(|m| {
                let m: Vec<String> = m.iter().map(|(k, v)| format!("\"{k}\" :\n{v}")).collect();
                format!("{{{}}}", m.join(","))
            }),
        ]
    })
}

fn read_alike<'a, T: Deserialize<'a> + fmt::Debug>(json: &'a str) -> bool {
    let piece = Piece(json);
    let quick = piece.quick::<T>();
    if let Some(quick) = &quick {
        let slow: T = serde_json::from_str(json).unwrap();
        assert_eq!(format!("{quick:?}"), format!("{slow:?}"), "{json}");
    }
    let slow = serde_json::from_str::<T>(json).ok();
    assert_eq!(
        format!("{:?}", piece.read::<T>()),
        format!("{slow:?}"),
        "{json}"
    );
    quick.is_some()
}

#[test]
fn a_mistake_in_the_innermost_object_costs_no_more_than_serde_json_reading_it() {
    let long = "x".repeat(50_000);
    let bodies = [
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"}],"output_config":{"effort":5,"x":"~"}}"#,
        ),
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"}],"thinking":{"type":5,"x":"~"}}"#,
        ),
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":[{"type":"text","text":"~","cache_control":{"type":5,"x":"~"}}]}]}"#,
        ),
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":[{"type":"tool_result","tool_use_id":"t","content":[{"type":"text","text":5,"x":"~"}]}]}]}"#,
        ),
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"}],"tools":[{"name":5,"input_schema":{"x":"~"}}]}"#,
        ),
        (
            C,
            r#"{"model":"m","messages":[{"role":"user","content":"hi"}],"reasoning":{"effort":5,"x":"~"}}"#,
        ),
        (
            C,
            r#"{"model":"m","messages":[{"role":"user","content":[{"type":"text","text":"~","prompt_cache_breakpoint":{"mode":5,"x":"~"}}]}]}"#,
        ),
        (
            C,
            r#"{"model":"m","messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":5,"x":"~"}}]}]}"#,
        ),
        (
            C,
            r#"{"model":"m","messages":[{"role":"assistant","tool_calls":[{"id":"c","type":"function","function":{"name":5,"arguments":"~"}}]}]}"#,
        ),
        (
            R,
            r#"{"model":"m","input":"hi","reasoning":{"effort":5,"x":"~"}}"#,
        ),
        (
            R,
            r#"{"model":"m","input":[{"type":"message","role":"user","content":[{"type":"input_text","text":5,"x":"~"}]}]}"#,
        ),
        (
            R,
            r#"{"model":"m","input":[{"type":"reasoning","summary":[{"type":"summary_text","text":5,"x":"~"}]}]}"#,
        ),
        (
            R,
            r#"{"model":"m","input":[{"type":"function_call","name":5,"arguments":"~","call_id":"c"}]}"#,
        ),
    ];
    for (dialect, body) in bodies {
        let long = body.replace('~', &long);
        let _ = decoded_alike(dialect, &long);
        let read = || drop(decode(dialect, &long));
        let (new, old) = (bytes_walked(read), by_serde_json(|| bytes_walked(read)));
        assert!(new <= old, "{new} bytes instead of {old}: {body}");
    }
}

// A message of each format around `~`, which goes among its members.
const MESSAGE: [(DialectId, &str); 3] = [
    (
        A,
        r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"~}]}"#,
    ),
    (
        C,
        r#"{"model":"m","messages":[{"role":"user","content":"hi"~}]}"#,
    ),
    (
        R,
        r#"{"model":"m","input":[{"type":"message","role":"user","content":"hi"~}]}"#,
    ),
];

const REQUEST: [(DialectId, &str); 3] = [
    (
        A,
        r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"}]~}"#,
    ),
    (
        C,
        r#"{"model":"m","messages":[{"role":"user","content":"hi"}]~}"#,
    ),
    (R, r#"{"model":"m","input":"hi"~}"#),
];

// A tool's arguments and an unknown item, both kept as they were sent.
const RAW: [(DialectId, &str); 4] = [
    (
        A,
        r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":[{"type":"x_future","v":~}]}]}"#,
    ),
    (
        A,
        r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"t","input_schema":~}]}"#,
    ),
    (
        C,
        r#"{"model":"m","messages":[{"role":"user","content":[{"type":"x_future","v":~}]}]}"#,
    ),
    (R, r#"{"model":"m","input":[{"type":"x_future","v":~}]}"#),
];

fn told(dialect: DialectId, body: &str) -> (String, Option<String>) {
    let e = decoded_alike(dialect, body).expect_err(body);
    (e.message, e.param)
}

fn encoded(dialect: DialectId, body: &str) -> Value {
    let request = decoded_alike(dialect, body).expect(body);
    let mut ctx = crate::EgressCtx::new(&request);
    let sent = dispatch::encode_request(dialect, &request, &mut ctx)
        .unwrap()
        .body;
    serde_json::from_slice(&sent).unwrap()
}

fn kept_raw(dialect: DialectId, body: &str, value: &str) {
    let request = seen(&Ok(decoded_alike(dialect, body).expect(body)));
    assert!(request.contains(value), "{value} in {request}");
}

#[test]
fn a_repeated_key_is_refused_or_kept_as_sent_and_none_wins() {
    for (dialect, around) in REQUEST {
        let (message, _) = told(dialect, &around.replace('~', r#","x":1,"x":2"#));
        assert!(message.contains("duplicate key"), "{message}");
        told(dialect, &around.replace('~', r#","model":"n""#));
    }
    for (dialect, around) in &MESSAGE[..2] {
        for member in [r#","x":1,"x":2"#, r#","role":"user""#, r#","content":"b""#] {
            told(*dialect, &around.replace('~', member));
        }
    }
    let (dialect, around) = MESSAGE[2];
    kept_raw(
        dialect,
        &around.replace('~', r#","role":"assistant""#),
        r#""role":"user","content":"hi","role":"assistant""#,
    );
    for (dialect, around) in RAW {
        kept_raw(
            dialect,
            &around.replace('~', r#"{"a":1,"a":2}"#),
            r#"{"a":1,"a":2}"#,
        );
    }
}

#[test]
fn an_unknown_field_is_kept_in_the_order_and_the_bytes_it_came_in() {
    for (dialect, around) in REQUEST.into_iter().chain(MESSAGE) {
        let body = around.replace('~', r#","z":{"b":1.0,"a":2},"y":123456789012345678901"#);
        let request = seen(&decoded_alike(dialect, &body));
        let z = request.find(r#"{"b":1.0,"a":2}"#).expect(&request);
        assert!(request[z..].contains("123456789012345678901"), "{request}");
        assert_eq!(
            encoded(dialect, &body),
            serde_json::from_str::<Value>(&body).unwrap()
        );
    }
    for (dialect, around) in REQUEST[..2].iter().chain(&MESSAGE[..2]) {
        for member in [r#","a.b":1"#, r#","header:x":"y""#] {
            let (message, _) = told(*dialect, &around.replace('~', member));
            assert!(message.contains("a name Kaeso cannot carry"), "{message}");
        }
    }
}

#[test]
fn a_null_or_an_empty_value_is_not_a_missing_one() {
    let requests = [
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"hi"}],"stream":false,"system":[],"stop_sequences":[],"tools":[]}"#,
        ),
        (
            A,
            r#"{"model":"m","max_tokens":9,"messages":[{"role":"assistant","content":[{"type":"tool_use","id":"t","name":"f","input":{}}]},{"role":"user","content":[{"type":"tool_result","tool_use_id":"t","is_error":false,"cache_control":null}]}]}"#,
        ),
        (
            C,
            r#"{"model":"m","messages":[{"role":"assistant","content":null,"refusal":null,"tool_calls":[{"id":"c","type":"function","function":{"name":"f","arguments":"{}"}}]},{"role":"tool","tool_call_id":"c","content":"x","name":null}],"temperature":null,"stream":false}"#,
        ),
        (
            R,
            r#"{"model":"m","input":[{"type":"reasoning","id":null,"summary":[],"content":null,"encrypted_content":null}],"instructions":null,"tools":[],"stream":false}"#,
        ),
    ];
    for (dialect, body) in requests {
        assert_eq!(
            encoded(dialect, body),
            serde_json::from_str::<Value>(body).unwrap()
        );
    }
}

#[test]
fn of_two_errors_the_one_told_before_is_told() {
    for (dialect, around) in REQUEST {
        let (field, param) = if dialect == R {
            ("user", "user")
        } else {
            ("stream", "stream")
        };
        let broken = around.replace('~', &format!(r#","{field}":5,"x":tru"#));
        let (message, _) = told(dialect, &broken);
        assert!(
            message.contains("not valid JSON") || message.contains("expected ident"),
            "{message}"
        );
        let (_, first) = told(
            dialect,
            &around.replace('~', &format!(r#","{field}":5,"x":1,"x":2"#)),
        );
        let (_, alone) = told(dialect, &around.replace('~', &format!(r#","{field}":5"#)));
        assert_eq!(alone.as_deref(), Some(param));
        assert_eq!(first.as_deref(), (dialect == A).then_some(param));
    }
    let two = r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"a"},{"role":"user","content":5},{"role":"x","content":"b"}]}"#;
    let (message, param) = told(A, two);
    assert!(message.contains("message 1 needs `content`"), "{message}");
    assert_eq!(param.as_deref(), Some("messages[1]"));
}

#[test]
fn an_error_keeps_its_words_and_its_position() {
    let (message, param) = told(
        C,
        r#"{"model":"m","messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":5}}]}]}"#,
    );
    assert!(
        message.contains("expected a string at line 1 column 8"),
        "{message}"
    );
    assert_eq!(param.as_deref(), Some("messages[0]"));
    let (message, param) = told(
        A,
        r#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":[{"type":"text"}]}]}"#,
    );
    assert!(
        message.contains("invalid `text` block: missing field `text`"),
        "{message}"
    );
    assert_eq!(param.as_deref(), Some("messages[0].content"));
}

#[test]
fn half_a_surrogate_pair_is_refused_in_a_text_and_kept_in_a_raw_value() {
    for (dialect, around) in &MESSAGE[..2] {
        told(*dialect, &around.replace("hi", r"\ud83d").replace('~', ""));
        told(
            *dialect,
            &around.replace("hi", r"\ude00\ud83d").replace('~', ""),
        );
        told(*dialect, &around.replace("hi", r"\ud83dx").replace('~', ""));
    }
    for (dialect, around) in MESSAGE {
        let whole = around
            .replace("hi", r"\ud83d\ude00 \u00e9 \u0000")
            .replace('~', "");
        let request = seen(&decoded_alike(dialect, &whole));
        assert!(request.contains("😀 é \\u0000"), "{request}");
    }
    for (dialect, around) in RAW {
        kept_raw(
            dialect,
            &around.replace('~', r#"{"a":"\ud83d"}"#),
            r#"{"a":"\ud83d"}"#,
        );
    }
}

#[test]
fn a_number_keeps_its_spelling_where_it_is_raw_and_its_type_where_it_is_read() {
    for number in [
        "9007199254740993",
        "1.0",
        "1",
        "1e400",
        "-0",
        "0.10",
        "123456789012345678901234567890",
    ] {
        for (dialect, around) in RAW {
            let value = format!(r#"{{"n":{number}}}"#);
            kept_raw(dialect, &around.replace('~', &value), &value);
        }
    }
    for (dialect, around) in REQUEST {
        for temperature in ["1", "1.0", "0.3"] {
            let sent = encoded(
                dialect,
                &around.replace('~', &format!(r#","temperature":{temperature}"#)),
            );
            assert_eq!(sent["temperature"].as_f64(), temperature.parse().ok());
        }
        told(dialect, &around.replace('~', r#","temperature":1e400"#));
        let limit = if dialect == R {
            "max_output_tokens"
        } else {
            "max_tokens"
        };
        for count in ["99.0", "-1", "4294967296", "\"99\""] {
            let body = around
                .replace(r#""max_tokens":9,"#, "")
                .replace('~', &format!(r#","{limit}":{count}"#));
            told(dialect, &body);
        }
    }
    let whole = REQUEST[0].1.replace('~', r#","temperature":1"#);
    assert!(
        encoded(A, &whole)["temperature"].is_u64(),
        "a whole number stays one"
    );
}

#[test]
fn whitespace_goes_between_tokens_and_stays_in_raw_values() {
    for (dialect, around) in RAW {
        let value = "{ \"a\" :\n[ 1 ,\t2 ] }";
        kept_raw(
            dialect,
            &around.replace('~', value),
            &serde_json::to_string(value).unwrap()[1..10].replace("\\\"", "\""),
        );
    }
    for (dialect, around) in REQUEST {
        let tight = around.replace('~', "");
        let loose = format!(
            "\n {} \t\r\n",
            tight.replace(',', " ,\n\t").replace(':', " : ")
        );
        assert_eq!(
            seen(&decoded_alike(dialect, &tight)),
            seen(&decoded_alike(dialect, &loose))
        );
    }
}

#[test]
fn an_escaped_key_is_the_key_it_spells() {
    for (dialect, around) in REQUEST.into_iter().chain(MESSAGE) {
        let plain = around.replace('~', "");
        for key in ["model", "role", "content", "messages", "input", "type"] {
            let (first, rest) = key.split_at(1);
            let escaped = format!(
                "\"\\u{:04x}{rest}\":",
                u32::from(first.chars().next().unwrap())
            );
            let body = plain.replace(&format!("\"{key}\":"), &escaped);
            assert_eq!(
                seen(&decoded_alike(dialect, &plain)),
                seen(&decoded_alike(dialect, &body)),
                "{body}"
            );
        }
        told(
            dialect,
            &REQUEST
                .iter()
                .find(|r| r.0 == dialect)
                .unwrap()
                .1
                .replace('~', r#","mod\u0065l":"n""#),
        );
    }
}

#[test]
fn a_body_that_is_no_json_is_refused() {
    let deep = |n: usize| format!(r#","x":{}{}"#, "[".repeat(n), "]".repeat(n));
    for (dialect, around) in REQUEST {
        let plain = around.replace('~', "");
        for broken in [
            plain.replace("hi", "h\ni"),
            plain.replace("hi", "h\u{1f}i"),
            plain.replace("hi", r"\x"),
            plain.replace("hi", r"\u12g4"),
            plain.replace("hi", "\\"),
            format!("{plain}{{}}"),
            format!("{plain},"),
            plain.replacen(',', "", 1),
            plain.replacen(',', ",,", 1),
            plain.replace("}", ",}"),
            plain[..plain.len() - 1].to_owned(),
            format!("\u{feff}{plain}"),
            String::new(),
            "null".to_owned(),
            around.replace('~', r#","x":01"#),
            around.replace('~', r#","x":1."#),
            around.replace('~', r#","x":+1"#),
            around.replace('~', r#","x":nul"#),
            around.replace('~', r#","x":[1}"#),
            around.replace('~', &deep(127)),
        ] {
            told(dialect, &broken);
        }
        assert!(decoded_alike(dialect, &around.replace('~', &deep(126))).is_ok());
        let mut bytes = plain.clone().into_bytes();
        let at = plain.find("hi").unwrap();
        bytes[at] = 0xff;
        let decode =
            || dispatch::decode_request(dialect, RequestKind::Generate, &bytes, &HeaderList::new());
        assert_eq!(seen(&decode()), seen(&by_serde_json(decode)));
        assert!(decode().is_err());
    }
}

#[test]
fn a_message_takes_the_room_of_its_blocks_and_no_more() {
    let long = "word ".repeat(40);
    let bodies = [
        (
            DialectId::AnthropicMessages,
            serde_json::json!({"model": "m", "max_tokens": 9, "messages": [
                {"role": "user", "content": [{"type": "text", "text": long}]},
                {"role": "assistant", "content": [
                    {"type": "text", "text": long},
                    {"type": "tool_use", "id": "a", "name": "read", "input": {}},
                    {"type": "tool_use", "id": "b", "name": "read", "input": {}}]},
                {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "a", "content": [{"type": "text", "text": long}]},
                    {"type": "tool_result", "tool_use_id": "b", "content": long}]},
            ]}),
        ),
        (
            DialectId::OpenAiChat,
            serde_json::json!({"model": "m", "messages": [
                {"role": "user", "content": [{"type": "text", "text": long}]},
                {"role": "assistant", "content": null, "tool_calls": [
                    {"id": "a", "type": "function", "function": {"name": "read", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "a", "content": [{"type": "text", "text": long}]},
            ]}),
        ),
        (
            DialectId::OpenAiResponses,
            serde_json::json!({"model": "m", "input": [
                {"role": "user", "content": [{"type": "input_text", "text": long}]},
                {"type": "reasoning", "id": "rs_1", "summary": []},
                {"type": "function_call", "call_id": "a", "name": "read", "arguments": "{}"},
                {"type": "function_call_output", "call_id": "a", "output": long},
            ]}),
        ),
    ];
    for (dialect, body) in bodies {
        let Request::Generate(request) = decode(dialect, &body.to_string()).unwrap() else {
            panic!("{dialect:?}");
        };
        assert!(request.messages.len() > 2, "{dialect:?}");
        for message in &request.messages {
            let (held, room) = (message.blocks.len(), message.blocks.capacity());
            assert_eq!(room, held, "{dialect:?}: {message:?}");
            for block in &message.blocks {
                if let kaeso_kpp::Block::ToolResult(result) = block {
                    assert_eq!(result.content.capacity(), 1, "{dialect:?}");
                }
            }
        }
    }
}

proptest! {
    #[test]
    fn the_reader_reads_what_serde_json_reads(json in json()) {
        let odd = json.contains("\\ud800") || json.contains("1e400");
        prop_assert!(read_alike::<Value>(&json) || odd, "{}", json);
        read_alike::<String>(&json);
        read_alike::<Option<String>>(&json);
        read_alike::<Vec<Piece>>(&json);
        read_alike::<Vec<Option<bool>>>(&json);
        read_alike::<std::collections::BTreeMap<String, Box<RawValue>>>(&json);
        read_alike::<Option<u32>>(&json);
        read_alike::<Option<f64>>(&json);
        read_alike::<serde_json::Number>(&json);
        read_alike::<serde::de::IgnoredAny>(&json);
        prop_assert!(read_alike::<Piece>(&json));
    }

    #[test]
    fn an_odd_request_decodes_or_fails_as_serde_json_reads_it(
        which in any::<prop::sample::Index>(),
        edits in prop::collection::vec((0..6u8, any::<prop::sample::Index>(), any::<prop::sample::Index>()), 1..4),
        space in prop::option::weighted(0.2, any::<prop::sample::Index>()),
    ) {
        thread_local! {
            static ALL: Vec<(DialectId, String, String)> = conversations();
        }
        let (dialect, _, mut body) = ALL.with(|all| which.get(all).clone());
        for (edit, at, with) in &edits {
            body = edited(&body, *edit, at, with);
        }
        // Last, as the edits look for places in a body without whitespace.
        if let Some(at) = space {
            let places = places(&body);
            let (_, start, end) = places[at.index(places.len())];
            body = format!("{} {}\n{}", &body[..start], &body[start..end], &body[end..]);
        }
        if let Ok(request) = decoded_alike(dialect, &body) {
            crate::write::tests::sent_alike(&body, &request);
        }
    }
}

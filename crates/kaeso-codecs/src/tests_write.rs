use std::collections::BTreeMap;

use kaeso_kpp::{DialectId, Request, RequestKind, StreamMode};
use proptest::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::*;
use crate::cost::{Amount, Cost, Pricer};
use crate::read::tests::{by_serde_json, conversations};
use crate::test_support::{egress, fixtures};
use crate::{EgressCtx, EncodeCtx, HeaderList, dispatch};

fn written_alike<T: Serialize + ?Sized>(value: &T) {
    let old = serde_json::to_vec(value).map_err(|e| e.to_string());
    let new = write(value, b"before".to_vec()).map_err(|e| e.to_string());
    assert_eq!(new.map(|v| v[6..].to_vec()), old);
}

#[derive(Serialize)]
struct Unit;

#[derive(Serialize)]
struct Pair(i8, String);

#[derive(Serialize)]
enum Kind {
    Plain,
    New(f64),
    Tuple(u8, char),
    Struct { a: Option<bool>, b: () },
}

#[test]
fn every_kind_of_value_is_written_as_serde_json_writes_it() {
    let raw: Box<RawValue> = serde_json::from_str("{ \"b\": 1.0,\t\"a\":\"\\u0041\" }").unwrap();
    written_alike(&(Unit, Pair(-1, "x".into()), (), raw.clone()));
    written_alike(&[
        Kind::Plain,
        Kind::New(0.1),
        Kind::New(f64::NAN),
        Kind::Tuple(7, '"'),
    ]);
    written_alike(&Kind::Struct { a: None, b: () });
    written_alike(&(
        u128::MAX,
        i128::MIN,
        1e300,
        f32::MIN_POSITIVE,
        -0.0,
        3_i64,
        'é',
    ));
    written_alike(&(
        Vec::<u8>::new(),
        BTreeMap::<String, u8>::new(),
        &[1_u8, 2][..],
    ));
    written_alike(&BTreeMap::from([(1, "a number"), (2, "as a key")]));
    written_alike(&BTreeMap::from([((1, 2), "no key")]));
    let of_raw = Written::from(&*raw);
    written_alike(&of_raw);
    assert_eq!(
        serde_json::to_string(&[&of_raw]).unwrap(),
        format!("[{}]", raw.get())
    );
    assert_eq!(
        Written::of(&[&of_raw]).unwrap().get(),
        format!("[{}]", raw.get())
    );
}

#[test]
fn every_character_is_escaped_as_serde_json_escapes_it_wherever_it_stands() {
    for c in (0..0x300)
        .filter_map(char::from_u32)
        .chain(['\u{2028}', '漢', '😀'])
    {
        for before in [0, 1, 15, 16, 17, 31, 33] {
            written_alike(&format!("{}{c}{c}{}", "x".repeat(before), "y".repeat(20)));
        }
    }
}

const TARGETS: [DialectId; 5] = [
    DialectId::AnthropicMessages,
    DialectId::OpenAiChat,
    DialectId::OpenAiResponses,
    DialectId::Gemini,
    DialectId::BedrockConverse,
];

// What goes to a provider: the body and the headers, or why nothing goes.
fn sent(request: &Request, target: DialectId) -> String {
    let mut ctx = EgressCtx::new(request);
    match dispatch::encode_request(target, request, &mut ctx) {
        Ok(sent) => format!("{:?} {:?}", String::from_utf8(sent.body), sent.headers),
        Err(e) => format!("{e:?}"),
    }
}

// How many of the formats took it.
pub(crate) fn sent_alike(name: &str, request: &Request) -> usize {
    TARGETS
        .into_iter()
        .filter(|&target| {
            let new = sent(request, target);
            let old = by_serde_json(|| sent(request, target));
            assert_eq!(new, old, "{name} to {target:?}");
            new.starts_with("Ok")
        })
        .count()
}

#[test]
fn every_fixture_goes_to_every_provider_with_the_bytes_serde_json_wrote() {
    let mut bodies = 0;
    for (dialect, name, body) in conversations() {
        let decoded = dispatch::decode_request(
            dialect,
            RequestKind::Generate,
            body.as_bytes(),
            &HeaderList::new(),
        );
        let Ok(request) = decoded else { continue };
        bodies += sent_alike(&name, &request);
    }
    assert!(bodies > 1500, "{bodies}");
}

#[test]
fn every_recorded_reply_reaches_every_app_with_the_bytes_serde_json_wrote() {
    let cost = Cost::new(Amount::parse("0.00042").unwrap()).partial(true);
    let encode = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    let priced = encode.clone().with_pricer(Pricer::fixed(Some(cost)));
    let mut answers = 0;
    for (dialect, folder) in [
        (DialectId::AnthropicMessages, "anthropic_messages"),
        (DialectId::OpenAiChat, "openai_chat"),
        (DialectId::OpenAiResponses, "openai_responses"),
        (DialectId::Gemini, "gemini"),
    ] {
        for (name, body) in fixtures(folder, "responses", "json") {
            let read =
                || dispatch::decode_response(dialect, 200, &HeaderList::new(), &body, &egress());
            let (new, old) = (read(), by_serde_json(read));
            assert_eq!(format!("{new:?}"), format!("{old:?}"), "{name}");
            let Ok(reply) = new else { continue };
            for app in TARGETS {
                for ctx in [&encode, &priced] {
                    let answer = || {
                        dispatch::encode_response(app, &reply, ctx)
                            .map(|body| String::from_utf8(body).unwrap())
                            .map_err(|e| format!("{e:?}"))
                    };
                    let new = answer();
                    assert_eq!(new, by_serde_json(answer), "{name} to {app:?}");
                    answers += usize::from(new.is_ok());
                }
            }
        }
    }
    assert!(answers > 1000, "{answers}");
}

fn value() -> impl Strategy<Value = Value> {
    let text = prop_oneof![
        ".{0,40}",
        prop::collection::vec(
            prop::sample::select(
                "\"\\\n\t\r\u{8}\u{c}\u{1f}\u{7f}/é漢😀ab "
                    .chars()
                    .collect::<Vec<_>>()
            ),
            0..60
        )
        .prop_map(String::from_iter),
    ];
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        any::<f64>().prop_map(Value::from),
        text.clone().prop_map(Value::from),
    ];
    leaf.prop_recursive(4, 40, 6, move |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(Value::from),
            prop::collection::vec((text.clone(), inner), 0..6)
                .prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}

proptest! {
    #[test]
    fn any_value_is_written_as_serde_json_writes_it(value in value()) {
        written_alike(&value);
        let nested = Written::of(&value).unwrap();
        written_alike(&BTreeMap::from([("a", &nested), ("b", &nested)]));
        prop_assert_eq!(Value::deserialize(&mut serde_json::Deserializer::from_str(nested.get())).unwrap(), value);
    }
}

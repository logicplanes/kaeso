//! The text in JSON Kaeso passes on as an app or a provider wrote it, such as an item it has no
//! form for ([`kaeso_kpp::Block::Unknown`]) or a field it doesn't know
//! ([`kaeso_kpp::Extras::fields`]), for everything that has to read a whole conversation.

use std::borrow::Cow;

use kaeso_kpp::RawJson;

use crate::scan::{skip_whitespace, string_end};

// What names a thing, says its kind or state, or points to it, in any dialect. A changed one would break
// the request, and the model reads no text there.
const NAMES: &[&str] = &[
    "type",
    "id",
    "call_id",
    "tool_use_id",
    "tool_call_id",
    "tool_name",
    "item_id",
    "container_id",
    "file_id",
    "file_url",
    "fileUri",
    "filename",
    "displayName",
    "image_url",
    "audio_url",
    "url",
    "uri",
    "hash",
    "media_type",
    "mime_type",
    "mimeType",
    "format",
    "detail",
    "mode",
    "ttl",
    "role",
    "status",
    "phase",
    "severity",
    "language",
    "outcome",
    "execution",
    "name",
    "namespace",
    "author",
    "recipient",
    "model",
    "model_id",
    "startOffset",
    "endOffset",
    "signature",
    "thoughtSignature",
    "asset_id",
    "response_id",
    "voice_id",
    "effort",
    "finish_reason",
    "finishReason",
    "native_finish_reason",
    "stop_reason",
    "matched_stop",
    "page_age",
    "last_updated",
    "obfuscation",
    "p",
];

// Where files and ciphertext travel; Codex writes plain text into `encrypted_content` too.
const SEALED: &[&str] = &[
    "encrypted_content",
    "encrypted_index",
    "encrypted_stdout",
    "data",
    "file_data",
    "content_base64",
    "data_base64",
    "result",
    "b64_json",
    "partial_image_b64",
];

// A model's reasoning, definitions of tools, a reply's text again token by token, and what a
// provider says about the exchange: none of it is what the conversation says.
const OTHER: &[&str] = &[
    "reasoning",
    "reasoning_content",
    "reasoning_details",
    "reasoning_logprobs",
    "thinking",
    "definition",
    "input_schema",
    "logprobs",
    "provider_metadata",
    "content_filter_results",
    "safetyRatings",
    "metadata",
    "tools",
    "parameters",
    "logprobsResult",
];

// What a tool is called with and what fills a prompt: a key in there is the app's own, so every
// value counts.
const ARGUMENTS: &[&str] = &["input", "arguments", "args", "env", "response", "variables"];

// Shorter numbers are counts and settings, not something a person wrote.
const LONG_NUMBER: usize = 7;

/// A text found in JSON that is passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Piece<'a> {
    /// A string.
    Text(&'a str),
    /// A string that holds a tool call's arguments as JSON, and has to stay JSON.
    Json(&'a str),
    /// A long number as it is written; what replaces it becomes a string.
    Number(&'a str),
}

/// Whether a value is ciphertext or a file's bytes, one unbroken run of base64, in a field that
/// may hold them.
pub(crate) fn is_opaque_run(s: &str) -> bool {
    s.len() >= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
}

// A data URL, and not a text that happens to start like one.
fn is_data_url(s: &str) -> bool {
    s.starts_with("data:") && s.contains(";base64,") && !s.contains(char::is_whitespace)
}

/// The text of a JSON string, quotes included. Half of a surrogate pair, as in a tool's output cut
/// inside an emoji, reads as U+FFFD.
pub fn decoded(quoted: &str) -> Cow<'_, str> {
    match quoted.get(1..quoted.len().saturating_sub(1)) {
        Some(plain) if !plain.contains('\\') => return Cow::Borrowed(plain),
        _ => {}
    }
    if let Ok(text) = serde_json::from_str::<String>(quoted) {
        return Cow::Owned(text);
    }
    let unit = |at: usize| {
        let hex = quoted.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(hex, 16).ok()
    };
    let mut whole = String::with_capacity(quoted.len());
    let mut at = 0;
    while let Some(rest) = quoted.get(at..).filter(|r| !r.is_empty()) {
        let plain = rest.find('\\').unwrap_or(rest.len());
        whole.push_str(rest.get(..plain).unwrap_or_default());
        at += plain;
        let len = match unit(at) {
            Some(0xD800..=0xDBFF) if matches!(unit(at + 6), Some(0xDC00..=0xDFFF)) => 12,
            Some(0xD800..=0xDFFF) => {
                whole.push_str("\\ufffd");
                at += 6;
                continue;
            }
            Some(_) => 6,
            None => 2,
        };
        whole.push_str(quoted.get(at..at + len).unwrap_or_default());
        at += len;
    }
    serde_json::from_str(&whole).map_or(Cow::Borrowed(quoted), Cow::Owned)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Text,
    Name,
    Sealed,
    Other,
    Arguments,
}

impl Kind {
    fn of(key: &str) -> Kind {
        if ARGUMENTS.contains(&key) {
            Kind::Arguments
        } else if NAMES.contains(&key) {
            Kind::Name
        } else if SEALED.contains(&key) {
            Kind::Sealed
        } else if OTHER.contains(&key) {
            Kind::Other
        } else {
            Kind::Text
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Under {
    key: Kind,
    // Whether the value around it is a tool's arguments, or something else than the conversation.
    arguments: bool,
    other: bool,
}

impl Under {
    fn enter(&mut self) {
        self.arguments |= self.key == Kind::Arguments;
        self.other |= !self.arguments && self.key == Kind::Other;
    }

    fn holds_text(self, value: &str) -> bool {
        match self.key {
            _ if self.arguments => true,
            _ if self.other => false,
            Kind::Name | Kind::Other => false,
            Kind::Sealed => !is_opaque_run(value) && !is_data_url(value),
            Kind::Text | Kind::Arguments => true,
        }
    }

    fn piece(self, value: &str) -> Piece<'_> {
        let json = self.key == Kind::Arguments
            && value.trim_start().starts_with(['{', '['])
            && serde_json::from_str::<serde::de::IgnoredAny>(value).is_ok();
        if json {
            Piece::Json(value)
        } else {
            Piece::Text(value)
        }
    }
}

// Follows the brackets of valid JSON text and hands over each string and long number that is a
// value, with the key it stands under, through any arrays. A key written twice is read twice.
fn rewritten(
    path: &str,
    json: &str,
    visit: &mut dyn FnMut(Piece<'_>) -> Option<String>,
) -> Option<String> {
    let text = json.as_bytes();
    let mut around: Vec<Under> = Vec::new();
    let mut under = Under::default();
    for key in path.split('.') {
        under.enter();
        under.key = Kind::of(key);
    }
    let mut out: Option<String> = None;
    let mut copied = 0;
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        let (end, new) = match byte {
            b'{' | b'[' => {
                around.push(under);
                under.enter();
                (at + 1, None)
            }
            b'}' | b']' => {
                if let Some(outer) = around.pop() {
                    under = outer;
                }
                (at + 1, None)
            }
            b'"' => {
                let end = string_end(text, at + 1);
                let quoted = json.get(at..end)?;
                let value = decoded(quoted);
                if text.get(skip_whitespace(text, end)) == Some(&b':') {
                    under.key = Kind::of(&value);
                    (end, None)
                } else if !value.is_empty() && under.holds_text(&value) {
                    (end, visit(under.piece(&value)))
                } else {
                    (end, None)
                }
            }
            b'-' | b'0'..=b'9' => {
                let digits = text.get(at..)?.iter();
                let len = digits
                    .take_while(|b| matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'))
                    .count();
                let number = json.get(at..at + len)?;
                let new = (len >= LONG_NUMBER && under.holds_text(number))
                    .then(|| visit(Piece::Number(number)))
                    .flatten();
                (at + len, new)
            }
            _ => (at + 1, None),
        };
        if let Some(new) = new {
            let out = out.get_or_insert_default();
            out.push_str(json.get(copied..at)?);
            out.push_str(&serde_json::to_string(&new).ok()?);
            copied = end;
        }
        at = end;
    }
    let mut out = out?;
    out.push_str(json.get(copied..)?);
    Some(out)
}

/// Every text in `raw`, in order: its strings but for ids, types, names, addresses, files' bytes,
/// ciphertext, reasoning and definitions of tools. A tool's arguments count whole, whatever their
/// keys. `path` is where the value stands, its keys joined with `.` as in
/// [`kaeso_kpp::Extras::fields`], or empty.
///
/// ```
/// use kaeso_codecs::raw_text;
/// use kaeso_kpp::RawJson;
///
/// let item = r#"{"type":"function_call_output","name":"goal_objective","output":"Fix the build"}"#;
/// let raw = RawJson::from_string(item.to_owned()).unwrap();
/// assert_eq!(raw_text::texts("", &raw), ["Fix the build"]);
/// ```
pub fn texts(path: &str, raw: &RawJson) -> Vec<String> {
    let mut texts = Vec::new();
    rewritten(path, raw.get(), &mut |piece| {
        if let Piece::Text(text) | Piece::Json(text) = piece {
            texts.push(text.to_owned());
        }
        None
    });
    texts
}

/// `raw`, which stands at `path`, with each [`Piece`] that `with` answers for replaced by the answer,
/// and every other byte as it was; `None` when nothing is replaced.
pub fn replace(
    path: &str,
    raw: &RawJson,
    mut with: impl FnMut(Piece<'_>) -> Option<String>,
) -> Option<RawJson> {
    RawJson::from_string(rewritten(path, raw.get(), &mut with)?).ok()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::{Value, json};

    use super::*;

    fn raw(json: &str) -> RawJson {
        RawJson::from_string(json.to_owned()).unwrap()
    }

    fn read(v: &Value) -> Vec<String> {
        let mut found = texts("", &RawJson::try_from(v).unwrap());
        found.sort();
        found
    }

    #[test]
    fn the_text_of_an_item_is_read_and_nothing_else() {
        for (item, want) in [
            (
                json!({"type": "function_call_output", "id": "fco_1", "name": "goal_objective", "namespace": "agent", "output": "Fix it"}),
                vec!["Fix it"],
            ),
            (
                json!({"type": "function_call_output", "output": [
                    {"type": "input_text", "text": "Look"},
                    {"type": "input_image", "image_url": "data:image/png;base64,AAAA", "detail": "high"},
                    {"type": "input_text", "text": "here"},
                ]}),
                vec!["Look", "here"],
            ),
            (
                json!({"type": "custom_tool_call", "id": "ctc_1", "call_id": "c1", "name": "apply_patch", "input": "*** Begin Patch"}),
                vec!["*** Begin Patch"],
            ),
            (
                json!({"type": "agent_message", "author": "/root", "recipient": "/root/a", "content": [
                    {"type": "input_text", "text": "Task"},
                    {"type": "encrypted_content", "encrypted_content": "Read the notes"},
                ]}),
                vec!["Read the notes", "Task"],
            ),
            (
                json!({"type": "server_tool_use", "id": "srv_1", "name": "lookup", "input": {"name": "Ada", "url": "https://example.com/ada"}}),
                vec!["Ada", "https://example.com/ada"],
            ),
            (
                json!({"type": "function_call_output", "output": [{"type": "encrypted_content", "encrypted_content": "gAAAAABn".repeat(16)}]}),
                vec![],
            ),
            (
                json!({"type": "thinking", "thinking": [{"type": "text", "text": "Hm"}], "logprobs": [{"token": "Hm"}]}),
                vec![],
            ),
        ] {
            assert_eq!(read(&item), want, "{item}");
        }
    }

    #[test]
    fn only_the_replaced_text_changes() {
        let item = raw(
            r#"{ "type":"x", "n": 1.50, "output":["a \"b\"", {"id":"a \"b\"","text":"keep"}], "text":"é", "card": 4111111111111111 }"#,
        );
        let changed = replace("", &item, |piece| match piece {
            Piece::Text("keep") => None,
            Piece::Text(t) => Some(format!("<{t}>\n")),
            Piece::Number(_) => Some("[CARD_1]".to_owned()),
            Piece::Json(_) => None,
        })
        .unwrap();
        assert_eq!(
            changed.get(),
            r#"{ "type":"x", "n": 1.50, "output":["<a \"b\">\n", {"id":"a \"b\"","text":"keep"}], "text":"<é>\n", "card": "[CARD_1]" }"#
        );
        assert_eq!(replace("", &item, |_| None), None);
    }

    #[test]
    fn a_key_written_twice_or_with_escapes_hides_no_text() {
        assert_eq!(
            texts(
                "",
                &raw(r#"{"output":"one","output":"two","output":"three","id":"no"}"#)
            ),
            ["one", "two", "three"]
        );
    }

    #[test]
    fn a_text_keeps_the_key_it_stands_under_after_a_nested_value() {
        assert_eq!(
            texts(
                "",
                &raw(r#"{"output":[{"id":"no"},"one",["two"]],"id":["no"]}"#)
            ),
            ["one", "two"]
        );
        assert_eq!(texts("name", &raw(r#""get_weather""#)), [""; 0]);
        assert_eq!(texts("note", &raw(r#""kept""#)), ["kept"]);
        assert_eq!(texts("choice.message.note", &raw(r#""kept""#)), ["kept"]);
        for path in [
            "choice.message.reasoning_content",
            "choice.logprobs.content",
        ] {
            assert_eq!(texts(path, &raw(r#"[{"token":"no"}]"#)), [""; 0]);
        }
    }

    #[test]
    fn half_a_surrogate_pair_leaves_the_rest_of_a_text_readable() {
        let cut = raw(r#"{"output":"a\nb \ud83d\ude00 \ud83d","text":"\udc00c"}"#);
        assert_eq!(texts("", &cut), ["a\nb 😀 \u{fffd}", "\u{fffd}c"]);
        let changed = replace("", &cut, |p| match p {
            Piece::Text(t) => t.contains('b').then(|| t.replace('b', "x")),
            _ => None,
        });
        assert_eq!(
            changed.unwrap().get(),
            "{\"output\":\"a\\nx 😀 \u{fffd}\",\"text\":\"\\udc00c\"}"
        );
    }

    #[test]
    fn variables_count_whatever_they_are_called_and_images_and_tools_do_not() {
        for (item, want) in [
            (
                json!({"prompt": {"id": "pmpt_1", "variables": {"name": "Ada", "url": "x"}}}),
                vec!["Ada", "x"],
            ),
            (
                json!({"encrypted_content": "data: mail Ada"}),
                vec!["data: mail Ada"],
            ),
            (
                json!({"type": "image_generation_call", "result": "iVBORw0KGgo".repeat(9)}),
                vec![],
            ),
            (
                json!({"type": "mcp_list_tools", "tools": [{"name": "f", "description": "Finds"}]}),
                vec![],
            ),
        ] {
            assert_eq!(read(&item), want, "{item}");
        }
    }

    #[test]
    fn arguments_written_as_a_string_are_told_apart_when_they_are_json() {
        let mut seen = Vec::new();
        replace(
            "function_call",
            &raw(r#"{"name":"f","arguments":"{\"city\":\"Oslo\"}","input":"{not json"}"#),
            |piece| {
                seen.push(format!("{piece:?}"));
                None
            },
        );
        assert_eq!(
            seen,
            [r#"Json("{\"city\":\"Oslo\"}")"#, r#"Text("{not json")"#]
        );
    }

    fn value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<i64>().prop_map(Value::from),
            "\\PC{0,8}".prop_map(Value::from),
            "[\"\\\\{}\\[\\],:\n]{0,6}".prop_map(Value::from),
        ];
        leaf.prop_recursive(4, 32, 4, |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
                proptest::collection::btree_map(
                    "[a-z\":,]{1,4}|id|type|input|thinking|data",
                    inner,
                    0..4
                )
                .prop_map(|m| Value::Object(m.into_iter().collect())),
            ]
        })
    }

    fn walk(under: Under, v: &mut Value, out: &mut Vec<String>) {
        let mut inner = under;
        inner.enter();
        let inside = |key: &str| Under {
            key: Kind::of(key),
            ..inner
        };
        match v {
            Value::String(s) if !s.is_empty() && under.holds_text(s) => {
                out.push(s.clone());
                *s = format!("[{s}]");
            }
            Value::Number(n) if n.to_string().len() >= LONG_NUMBER && under.holds_text("") => {
                let n = n.to_string();
                out.push(n.clone());
                *v = Value::String(format!("[{n}]"));
            }
            Value::Array(a) => a.iter_mut().for_each(|v| walk(inner, v, out)),
            Value::Object(m) => m.iter_mut().for_each(|(k, v)| walk(inside(k), v, out)),
            _ => {}
        }
    }

    proptest! {
        #[test]
        fn a_scan_reads_and_replaces_what_a_walk_over_the_value_does(v in value()) {
            let raw = RawJson::try_from(&v).unwrap();
            let mut want = Vec::new();
            let mut changed = v.clone();
            walk(Under::default(), &mut changed, &mut want);
            let mut seen = Vec::new();
            let new = replace("", &raw, |piece| {
                let (Piece::Text(t) | Piece::Json(t) | Piece::Number(t)) = piece;
                seen.push(t.to_owned());
                Some(format!("[{t}]"))
            });
            prop_assert_eq!(&seen, &want);
            match new {
                Some(new) => prop_assert_eq!(new.to_value().unwrap(), changed),
                None => prop_assert!(want.is_empty()),
            }
        }
    }
}

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;

use kaeso_kpp::DialectId;
use kaeso_store::clickhouse::parts::{self, Hash};
use serde::de::IgnoredAny;
use time::OffsetDateTime;

// Smaller elements cost more as a hash and a row of their own than they would save.
pub(crate) const MIN_PART_BYTES: usize = 512;

/// The members of a request that hold its history, which an agent resends every turn.
pub(crate) fn history_keys(dialect: DialectId) -> &'static [&'static str] {
    match dialect {
        DialectId::AnthropicMessages | DialectId::OpenAiChat => &["system", "messages", "tools"],
        DialectId::OpenAiResponses => &["instructions", "input", "tools"],
        DialectId::Gemini => &["systemInstruction", "contents", "tools"],
        _ => &[],
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Split {
    pub(crate) skeleton: String,
    pub(crate) placeholders: u32,
    /// Where each distinct part is in the body, in the order the body first names it.
    pub(crate) parts: Vec<(Hash, Range<usize>)>,
}

pub(crate) fn hash(bytes: &str) -> Hash {
    let digest = kaeso_crypto::sha256(bytes.as_bytes());
    let mut out = [0u8; 16];
    out.copy_from_slice(digest.get(..16).unwrap_or(&[0u8; 16]));
    out
}

/// The body with every history element of at least [`MIN_PART_BYTES`] cut out under the hash of
/// its exact bytes. `None` keeps the body whole: it isn't a JSON object, has no such element, or
/// already reads like a body with placeholders.
pub(crate) fn split(body: &str, keys: &[&str]) -> Option<Split> {
    if keys.is_empty() || body.len() < MIN_PART_BYTES || parts::mentions_placeholders(body) {
        return None;
    }
    // The one check that the body is JSON; the scan below only finds where its values end.
    serde_json::from_str::<IgnoredAny>(body).ok()?;
    let cuts = history(body, keys, MIN_PART_BYTES)?;
    if cuts.is_empty() {
        return None;
    }
    let placeholders = u32::try_from(cuts.len()).unwrap_or(u32::MAX);
    let mut skeleton = String::with_capacity(body.len() / 4);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut from = 0;
    for cut in cuts {
        let part = body.get(cut.clone())?;
        let h = hash(part);
        skeleton.push_str(body.get(from..cut.start)?);
        skeleton.push_str(&parts::placeholder(&h));
        from = cut.end;
        if seen.insert(h) {
            out.push((h, cut));
        }
    }
    skeleton.push_str(body.get(from..)?);
    Some(Split {
        skeleton,
        placeholders,
        parts: out,
    })
}

// Where the values under `keys` are in a JSON object serde_json has already read whole, an array's
// elements one by one, leaving out what is shorter than `least`. `None` for text that is no object
// and for a key serde_json can't read, such as half of a surrogate pair.
fn history(json: &str, keys: &[&str], least: usize) -> Option<Vec<Range<usize>>> {
    let text = json.as_bytes();
    let mut at = after_whitespace(text, 0);
    if text.get(at) != Some(&b'{') {
        return None;
    }
    at = after_whitespace(text, at + 1);
    let mut found = Vec::new();
    if text.get(at) == Some(&b'}') {
        return Some(found);
    }
    loop {
        if text.get(at) != Some(&b'"') {
            return None;
        }
        let key_end = string_end(text, at + 1);
        let quoted = json.get(at..key_end)?;
        let key: Cow<'_, str> = if quoted.contains('\\') {
            Cow::Owned(serde_json::from_str(quoted).ok()?)
        } else {
            Cow::Borrowed(quoted.trim_matches('"'))
        };
        at = after_whitespace(text, key_end);
        if text.get(at) != Some(&b':') {
            return None;
        }
        at = after_whitespace(text, at + 1);
        let wanted = keys.contains(&key.as_ref());
        let end = if wanted && text.get(at) == Some(&b'[') {
            elements(text, at, |element| {
                if element.len() >= least {
                    found.push(element);
                }
            })?
        } else {
            let end = value_end(text, at);
            if wanted && end - at >= least {
                found.push(at..end);
            }
            end
        };
        at = after_whitespace(text, end);
        match text.get(at) {
            Some(b',') => at = after_whitespace(text, at + 1),
            Some(b'}') => return Some(found),
            _ => return None,
        }
    }
}

// Gives `each` the place of every element of the array that starts at `at`, and returns where the
// array ends.
fn elements(text: &[u8], at: usize, mut each: impl FnMut(Range<usize>)) -> Option<usize> {
    let mut at = after_whitespace(text, at + 1);
    if text.get(at) == Some(&b']') {
        return Some(at + 1);
    }
    loop {
        let end = value_end(text, at);
        each(at..end);
        at = after_whitespace(text, end);
        match text.get(at) {
            Some(b',') => at = after_whitespace(text, at + 1),
            Some(b']') => return Some(at + 1),
            _ => return None,
        }
    }
}

fn after_whitespace(text: &[u8], mut at: usize) -> usize {
    while text
        .get(at)
        .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
    {
        at += 1;
    }
    at
}

// Just past the closing quote of the string whose text starts at `from`.
fn string_end(text: &[u8], mut from: usize) -> usize {
    while let Some(found) = text
        .get(from..)
        .and_then(|rest| memchr::memchr2(b'"', b'\\', rest))
    {
        if text.get(from + found) == Some(&b'"') {
            return from + found + 1;
        }
        from += found + 2;
    }
    text.len()
}

fn value_end(text: &[u8], at: usize) -> usize {
    match text.get(at) {
        Some(b'"') => string_end(text, at + 1),
        Some(b'{' | b'[') => {
            let mut depth = 0usize;
            let mut i = at;
            while let Some(&byte) = text.get(i) {
                match byte {
                    b'"' => {
                        i = string_end(text, i + 1);
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return i + 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            text.len()
        }
        _ => {
            let mut i = at;
            while text
                .get(i)
                .is_some_and(|&b| !matches!(b, b',' | b']' | b'}' | b' ' | b'\t' | b'\n' | b'\r'))
            {
                i += 1;
            }
            i
        }
    }
}

/// What a gateway last wrote of one part: a request that started within its span, or up to
/// [`parts::REWRITE_EVERY`] after it, and expires no later relies on that row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    pub first_at: OffsetDateTime,
    pub last_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}

impl Written {
    pub(crate) fn covers(&self, started_at: OffsetDateTime, expires_at: OffsetDateTime) -> bool {
        let rewrite =
            time::Duration::try_from(parts::REWRITE_EVERY).unwrap_or(time::Duration::HOUR);
        started_at >= self.first_at
            && started_at <= self.last_at + rewrite
            && expires_at <= self.expires_at
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::value::RawValue;

    use super::*;

    fn long(n: usize) -> String {
        "x".repeat(n)
    }

    fn round_trip(body: &str, dialect: DialectId) -> Split {
        let s = split(body, history_keys(dialect)).unwrap();
        let parts: HashMap<Hash, String> = s
            .parts
            .iter()
            .map(|(h, at)| (*h, body[at.clone()].to_owned()))
            .collect();
        assert_eq!(parts::splice(&s.skeleton, &parts), body);
        assert_eq!(parts::hashes(&s.skeleton).len(), s.placeholders as usize);
        s
    }

    #[test]
    fn a_part_is_stored_under_the_first_half_of_its_sha256() {
        assert_eq!(
            hash("abc").map(|b| format!("{b:02x}")).concat(),
            "ba7816bf8f01cfea414140de5dae2223",
            "the hash older logs were written with"
        );
    }

    #[test]
    fn each_dialect_cuts_its_history_and_keeps_the_rest_inline() {
        let big = long(600);
        let anthropic = format!(
            r#"{{"model":"claude","system":"{big}","messages":[{{"role":"user","content":"hi"}}, {{"role":"user","content":"{big}"}}],"tools":[{{"name":"t","description":"{big}"}}],"metadata":{{"note":"{big}"}}}}"#
        );
        let s = round_trip(&anthropic, DialectId::AnthropicMessages);
        assert_eq!(s.placeholders, 3, "system, one long message, one tool");
        assert!(
            s.skeleton.contains(r#"{"role":"user","content":"hi"}"#),
            "short ones stay"
        );
        assert!(s.skeleton.contains(&big), "metadata isn't history");
        assert_eq!(s.parts.len(), 3);

        let chat = format!(
            r#"{{"model":"gpt","messages":[{{"role":"system","content":"{big}"}},{{"role":"user","content":"{big}"}}]}}"#
        );
        assert_eq!(round_trip(&chat, DialectId::OpenAiChat).placeholders, 2);

        let responses = format!(
            r#"{{"model":"gpt","instructions":"{big}","input":[{{"type":"message","role":"user","content":"{big}"}},{{"type":"function_call_output","call_id":"c","output":"ok"}}],"tools":[]}}"#
        );
        assert_eq!(
            round_trip(&responses, DialectId::OpenAiResponses).placeholders,
            2
        );

        let gemini = format!(
            r#"{{"systemInstruction":{{"parts":[{{"text":"{big}"}}]}},"contents":[{{"role":"user","parts":[{{"text":"{big}"}}]}}],"generationConfig":{{}}}}"#
        );
        assert_eq!(round_trip(&gemini, DialectId::Gemini).placeholders, 2);
    }

    #[test]
    fn spacing_escapes_and_repeats_come_back_byte_for_byte() {
        let big = long(700);
        let body = format!(
            "{{ \"messages\" : [\n  {{\"role\": \"user\", \"content\": \"{big}\\u00e9\\n\"}} ,\n  {{\"role\": \"user\", \"content\": \"{big}\\u00e9\\n\"}}\n ] , \"m\\u0065ssages\": [] }}"
        );
        let s = round_trip(&body, DialectId::AnthropicMessages);
        assert_eq!(s.placeholders, 2);
        assert_eq!(s.parts.len(), 1, "the same bytes are one part");
    }

    // serde_json refuses this key inside a value it hands over as raw text.
    #[test]
    fn text_beside_a_cut_and_serde_jsons_own_key_come_back_byte_for_byte() {
        let big = long(600);
        let body = format!(
            r#"{{"é":"ü","messages":[{{"text":"{big}…"}},"{big}日本",{{"$serde_json::private::RawValue":"{big}"}}],"ö":"é"}}"#
        );
        assert_eq!(round_trip(&body, DialectId::OpenAiChat).placeholders, 3);
    }

    #[test]
    fn bodies_without_long_history_stay_whole() {
        let big = long(600);
        let small = r#"{"messages":[{"role":"user","content":"hi"}]}"#;
        for (body, keys) in [
            (small.to_owned(), history_keys(DialectId::AnthropicMessages)),
            (
                format!(r#"{{"messages":[{{"content":"{}"}}]}}"#, long(400)),
                history_keys(DialectId::AnthropicMessages),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}"}}]}}"#),
                history_keys(DialectId::OpenAiEmbeddings),
            ),
            (format!(r#"["{big}"]"#), history_keys(DialectId::OpenAiChat)),
            (
                format!(r#"{{"messages":[{{"content":"{big}"}}],"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}"}}]}} trailing"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}"}}],"x":tru}}"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}"]]}}"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}\x"}}]}}"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}"}}],"\ud800":1}}"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"messages":[{{"content":"{big}","x":{{"$kaeso_part":"a"}}}}]}}"#),
                history_keys(DialectId::OpenAiChat),
            ),
            (
                format!(r#"{{"input":"{big}"}}"#),
                history_keys(DialectId::OpenAiChat),
            ),
        ] {
            assert_eq!(split(&body, keys), None, "{body:.80}");
        }
        let string_input = format!(r#"{{"input":"{big}"}}"#);
        assert_eq!(
            round_trip(&string_input, DialectId::OpenAiResponses).placeholders,
            1
        );
    }

    const KEYS: [&str; 2] = ["messages", "system"];

    fn ours(json: &str, least: usize) -> Option<Vec<String>> {
        let found = history(json, &KEYS, least)?;
        Some(found.into_iter().map(|at| json[at].to_owned()).collect())
    }

    // The same values as serde_json reads them, a repeated key's each time it is written.
    fn theirs(json: &str, least: usize) -> Option<Vec<String>> {
        struct Members(Vec<(String, String)>);
        impl<'de> serde::Deserialize<'de> for Members {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl<'de> serde::de::Visitor<'de> for V {
                    type Value = Members;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str("a JSON object")
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(
                        self,
                        mut map: A,
                    ) -> Result<Members, A::Error> {
                        let mut out = Vec::new();
                        while let Some((k, v)) = map.next_entry::<String, &'de RawValue>()? {
                            out.push((k, v.get().to_owned()));
                        }
                        Ok(Members(out))
                    }
                }
                d.deserialize_map(V)
            }
        }
        let Members(members) = serde_json::from_str(json).ok()?;
        let mut found = Vec::new();
        for (_, value) in members.iter().filter(|(k, _)| KEYS.contains(&k.as_str())) {
            match serde_json::from_str::<Vec<&RawValue>>(value) {
                Ok(elements) => found.extend(elements.iter().map(|e| e.get().to_owned())),
                Err(_) => found.push(value.clone()),
            }
        }
        found.retain(|v| v.len() >= least);
        Some(found)
    }

    #[test]
    fn history_ends_where_serde_json_ends_it() {
        for json in [
            "{}",
            " { } ",
            "[]",
            r#"{"messages":[]}"#,
            r#"{"messages": [ ] ,"system":"x"}"#,
            r#"{"messages":["a\\","b\"]","c\\\""],"model":"]}"}"#,
            r#"{"m\u0065ssages":[ {"k" : [1, {"x": "]"}]} , -1.5e3 ,true,null, "\u00e9\ud800" ]}"#,
            r#"{"a\"b":"}","system":[{"x":"{"}],"a":null,"system":-1.5e3,"":{}}"#,
            r#"{"\ud800":1,"system":2}"#,
            "\n{\t\"messages\" :\r\n[\n[\n]\n,\t{}\r] ,\"system\": true }\n",
        ] {
            for least in [0, 3] {
                assert_eq!(ours(json, least), theirs(json, least), "{json}");
            }
        }
    }

    mod split_like_serde_json {
        use proptest::prelude::*;

        use super::{ours, theirs};

        fn scalar() -> impl Strategy<Value = String> {
            prop_oneof![
                Just("null".to_owned()),
                Just("true".to_owned()),
                Just("-12.5e3".to_owned()),
                Just("0".to_owned()),
                Just(r#""a \"quoted\" \\ text""#.to_owned()),
                Just(r#""\\""#.to_owned()),
                Just(r#""\u00e9t\ud800""#.to_owned()),
                Just(r#""}],{[""#.to_owned()),
                "[a-z_ ]{0,24}".prop_map(|s| format!("\"{s}\"")),
            ]
        }

        fn key() -> impl Strategy<Value = String> {
            prop_oneof![
                Just(r#""messages""#.to_owned()),
                Just(r#""system""#.to_owned()),
                Just(r#""m\u0065ssages""#.to_owned()),
                Just(r#""a\"b\\""#.to_owned()),
                Just(r#""\ud800""#.to_owned()),
                Just(r#""""#.to_owned()),
                "[a-z]{0,4}".prop_map(|k| format!("\"{k}\"")),
            ]
        }

        fn space() -> impl Strategy<Value = &'static str> {
            prop_oneof![Just(""), Just(" "), Just("\n  "), Just("\t"), Just("\r\n")]
        }

        fn value() -> impl Strategy<Value = String> {
            scalar().prop_recursive(3, 24, 4, |inner| {
                prop_oneof![
                    proptest::collection::vec((inner.clone(), space()), 0..4).prop_map(|v| {
                        let items: Vec<String> =
                            v.into_iter().map(|(x, s)| format!("{s}{x}{s}")).collect();
                        format!("[{}]", items.join(","))
                    }),
                    proptest::collection::vec(("[a-z]{0,4}", inner, space()), 0..4).prop_map(|m| {
                        let members: Vec<String> = m
                            .into_iter()
                            .map(|(k, v, s)| format!("{s}\"{k}\"{s}:{s}{v}{s}"))
                            .collect();
                        format!("{{{}}}", members.join(","))
                    }),
                ]
            })
        }

        proptest! {
            #[test]
            fn history_is_found_as_serde_json_reads_it(
                items in proptest::collection::vec((key(), value(), space(), space()), 0..12),
                outer in space(),
                least in 0usize..12,
            ) {
                let inner: Vec<String> = items
                    .into_iter()
                    .map(|(k, v, a, b)| format!("{a}{k}{b}:{a}{v}{b}"))
                    .collect();
                let json = format!("{outer}{{{}}}{outer}", inner.join(","));
                prop_assert_eq!(ours(&json, least), theirs(&json, least), "{}", json);
            }
        }
    }

    #[test]
    fn a_written_part_covers_requests_within_its_span_and_the_interval() {
        let t = OffsetDateTime::UNIX_EPOCH + time::Duration::days(10);
        let w = Written {
            first_at: t,
            last_at: t,
            expires_at: t + time::Duration::days(30),
        };
        let exp = |at: OffsetDateTime| at + time::Duration::days(30) - time::Duration::hours(2);
        assert!(w.covers(t, w.expires_at));
        assert!(w.covers(t + time::Duration::minutes(59), exp(t)));
        assert!(
            !w.covers(t + time::Duration::minutes(61), exp(t)),
            "rewrite after the interval"
        );
        assert!(
            !w.covers(t - time::Duration::seconds(1), exp(t)),
            "an earlier request widens the span"
        );
        assert!(
            !w.covers(t, w.expires_at + time::Duration::seconds(1)),
            "a longer retention moves the expiry"
        );
    }
}

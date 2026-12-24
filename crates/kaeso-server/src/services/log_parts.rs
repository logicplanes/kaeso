use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use bytes::Bytes;
use kaeso_kpp::DialectId;
use kaeso_store::clickhouse::parts::{self, Hash};
use serde::de::IgnoredAny;
use time::OffsetDateTime;

use crate::services::log_media::{self, Keep, Swap};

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

#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    pub(crate) skeleton: String,
    pub(crate) placeholders: u32,
    /// Where each distinct part is in the body, in the order the body first names it.
    pub(crate) parts: Vec<(Hash, Range<usize>)>,
}

/// What is known of the parts of a body the log keeps.
#[derive(Clone, Debug, Default)]
pub enum Cuts {
    /// Nobody has looked for them.
    #[default]
    Unread,
    /// It has none to cut, so it stays whole.
    Whole,
    Parts(Split),
}

impl From<Option<Split>> for Cuts {
    fn from(split: Option<Split>) -> Self {
        split.map_or(Cuts::Whole, Cuts::Parts)
    }
}

pub(crate) fn hash(bytes: &str) -> Hash {
    let digest = kaeso_crypto::sha256(bytes.as_bytes());
    let mut out = [0u8; 16];
    out.copy_from_slice(digest.get(..16).unwrap_or(&[0u8; 16]));
    out
}

// A longer part, most often a file, is searched for media each time rather than hashed first.
const MOST_KNOWN_BYTES: usize = 64 << 10;

// Parts read before that are whole JSON and hold no media, by hash, so a conversation's next turn
// reads only what is new in it. What a slot says depends on the part's bytes alone; a newer hash
// takes the slot of an older one, and a part it no longer names is read again.
struct ReadBefore(Box<[[AtomicU64; 2]]>);

static READ_BEFORE: LazyLock<ReadBefore> = LazyLock::new(|| ReadBefore::new(1 << 16));

impl ReadBefore {
    fn new(slots: usize) -> ReadBefore {
        ReadBefore((0..slots).map(|_| Default::default()).collect())
    }

    fn slot(&self, hash: &Hash) -> Option<(&[AtomicU64; 2], [u64; 2])> {
        let whole = u128::from_le_bytes(*hash);
        let halves = [whole as u64, (whole >> 64) as u64];
        // An empty slot reads as zeros.
        if halves == [0, 0] {
            return None;
        }
        let at = usize::try_from(halves[0]).ok()? % self.0.len();
        Some((self.0.get(at)?, halves))
    }

    fn contains(&self, hash: &Hash) -> bool {
        self.slot(hash).is_some_and(|([a, b], halves)| {
            [a.load(Ordering::Relaxed), b.load(Ordering::Relaxed)] == halves
        })
    }

    fn insert(&self, hash: &Hash) {
        if let Some(([a, b], halves)) = self.slot(hash) {
            a.store(halves[0], Ordering::Relaxed);
            b.store(halves[1], Ordering::Relaxed);
        }
    }
}

/// A request's body as the log keeps it, and cut into parts where it holds long history.
#[derive(Debug)]
pub(crate) struct Read {
    pub(crate) text: Bytes,
    pub(crate) split: Option<Split>,
}

/// Leaves out the media `keep` doesn't allow, as [`log_media::shared_body`] does, and cuts every
/// history element of at least [`MIN_PART_BYTES`] out under the hash of its exact bytes. Without a
/// `keep` the body is what the log keeps already.
///
/// The body isn't cut when it is no JSON object, has no such element, or already reads like one
/// with placeholders.
pub(crate) fn read(body: Bytes, keys: &[&str], keep: Option<&mut Keep>) -> Read {
    read_with(body, keys, keep, &READ_BEFORE)
}

fn read_with(body: Bytes, keys: &[&str], mut keep: Option<&mut Keep>, before: &ReadBefore) -> Read {
    let cut_of = |body: &Bytes, keep: Option<&mut Keep>| {
        let text = std::str::from_utf8(body).ok()?;
        cut(text, keys, keep, before)
    };
    if let Some(Cut { text, split }) = cut_of(&body, keep.as_deref_mut()) {
        return Read {
            text: text.map_or(body, Bytes::from),
            split,
        };
    }
    let Some(keep) = keep else {
        return Read {
            text: body,
            split: None,
        };
    };
    // Nested too deep to be searched, a body is still cut where the log keeps it whole.
    let text = log_media::shared_body(body, keep);
    let split = cut_of(&text, None).and_then(|cut| cut.split);
    Read { text, split }
}

struct Cut {
    // `None` when nothing is left out.
    text: Option<String>,
    split: Option<Split>,
}

// `None` for a body without a history to look at, before anything is taken from `keep`.
fn cut(body: &str, keys: &[&str], keep: Option<&mut Keep>, before: &ReadBefore) -> Option<Cut> {
    if keys.is_empty() || body.len() < MIN_PART_BYTES {
        return None;
    }
    let mut elements: Vec<(Range<usize>, Option<Hash>)> = history(body, keys, 0)?
        .into_iter()
        .map(|at| (at, None))
        .collect();
    let mut known = Vec::new();
    for (at, hashed) in &mut elements {
        let element = body.get(at.clone())?;
        // Only what decides about media inside an object is in the object itself.
        if !(MIN_PART_BYTES..=MOST_KNOWN_BYTES).contains(&element.len())
            || !element.starts_with('{')
        {
            continue;
        }
        let h = hash(element);
        let fine = before.contains(&h) || {
            let fine = is_json(element) && log_media::holds_no_media(element);
            if fine {
                before.insert(&h);
            }
            fine
        };
        if fine {
            *hashed = Some(h);
            known.push(at.clone());
        }
    }
    let swaps = match keep {
        Some(keep) => log_media::media(body, keep, &known).ok()?,
        None => Vec::new(),
    };
    let text = (!swaps.is_empty()).then(|| log_media::swapped(body, &swaps));
    move_past(&mut elements, &swaps);
    let split = split(text.as_deref().unwrap_or(body), elements);
    Some(Cut { text, split })
}

// Where the elements are once `swaps` are made; none of them is in an element already hashed.
fn move_past(elements: &mut [(Range<usize>, Option<Hash>)], swaps: &[Swap]) {
    let (mut cut, mut added) = (0, 0);
    let mut rest = swaps.iter().peekable();
    let mut moved = |at: usize| {
        while let Some(swap) = rest.next_if(|swap| swap.at.end <= at) {
            cut += swap.at.len();
            added += swap.with.len();
        }
        at + added - cut
    };
    for (at, _) in elements {
        *at = moved(at.start)..moved(at.end);
    }
}

fn is_json(text: &str) -> bool {
    serde_json::from_str::<IgnoredAny>(text).is_ok()
}

fn split(body: &str, elements: Vec<(Range<usize>, Option<Hash>)>) -> Option<Split> {
    if body.len() < MIN_PART_BYTES || parts::mentions_placeholders(body) {
        return None;
    }
    let mut placeholders = 0;
    let mut skeleton = String::with_capacity(body.len() / 4);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut from = 0;
    for (cut, hashed) in elements {
        if cut.len() < MIN_PART_BYTES {
            continue;
        }
        let part = body.get(cut.clone())?;
        let h = match hashed {
            Some(h) => h,
            None if is_json(part) => hash(part),
            None => return None,
        };
        placeholders += 1;
        skeleton.push_str(body.get(from..cut.start)?);
        skeleton.push_str(&parts::placeholder(&h));
        from = cut.end;
        if seen.insert(h) {
            out.push((h, cut));
        }
    }
    skeleton.push_str(body.get(from..)?);
    // The body is JSON when it is with a placeholder in place of each part, which is itself.
    (placeholders > 0 && is_json(&skeleton)).then_some(Split {
        skeleton,
        placeholders,
        parts: out,
    })
}

// Where the values under `keys` are in a JSON object, an array's elements one by one, leaving out
// what is shorter than `least`. Only what serde_json reads whole is sure to be cut where it ends.
// `None` for text that is no object and for a key serde_json can't read, such as half of a
// surrogate pair.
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

    // A body the log keeps as it is.
    fn kept(body: &str, keys: &[&str]) -> Option<Split> {
        read(Bytes::from(body.to_owned()), keys, None).split
    }

    fn round_trip(body: &str, dialect: DialectId) -> Split {
        let s = kept(body, history_keys(dialect)).unwrap();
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
            assert_eq!(kept(&body, keys), None, "{body:.80}");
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

    // The same, read from the start each time: media left out first, then one look at whether the
    // rest is JSON, then its history.
    fn plainly(body: &str, keys: &[&str], keep: &mut Keep) -> (String, Option<Split>) {
        let text = log_media::into_text(log_media::shared_body(Bytes::from(body.to_owned()), keep));
        let split = plain_split(&text, keys);
        (text, split)
    }

    fn plain_split(text: &str, keys: &[&str]) -> Option<Split> {
        let cuts = Some(text)
            .filter(|t| t.len() >= MIN_PART_BYTES && !parts::mentions_placeholders(t))
            .filter(|t| serde_json::from_str::<IgnoredAny>(t).is_ok())
            .and_then(|t| history(t, keys, MIN_PART_BYTES))
            .filter(|cuts| !cuts.is_empty() && !keys.is_empty());
        cuts.map(|cuts| {
            let (mut skeleton, mut from) = (String::new(), 0);
            let mut distinct: Vec<(Hash, Range<usize>)> = Vec::new();
            for cut in &cuts {
                let h = hash(&text[cut.clone()]);
                skeleton += &text[from..cut.start];
                skeleton += &parts::placeholder(&h);
                from = cut.end;
                if distinct.iter().all(|(other, _)| *other != h) {
                    distinct.push((h, cut.clone()));
                }
            }
            skeleton += &text[from..];
            Split {
                skeleton,
                placeholders: u32::try_from(cuts.len()).unwrap(),
                parts: distinct,
            }
        })
    }

    // The first reading knows no part, the second all it can.
    fn reads_as_plainly(body: &str, keys: &[&str]) {
        let before = ReadBefore::new(256);
        for keep in [Keep::nothing(), Keep::media()] {
            let mut left = keep;
            let (text, split) = plainly(body, keys, &mut left);
            for turn in ["first", "next"] {
                let mut ours = keep;
                let body = Bytes::from(body.to_owned());
                let read = read_with(body.clone(), keys, Some(&mut ours), &before);
                assert_eq!(read.text, text, "{turn}");
                assert_eq!(read.split, split, "{turn}: {body:.200?}");
                assert_eq!(ours, left, "{turn}");
            }
        }
    }

    mod like_the_plain_way {
        use proptest::prelude::*;

        use super::{KEYS, reads_as_plainly};

        fn text() -> impl Strategy<Value = String> {
            prop_oneof![
                3 => (1usize..900).prop_map(|n| "wor d ".repeat(n / 6 + 1)),
                2 => (1usize..60).prop_map(|n| "iVBORw0KGgoAAAANSUhEUgAAAAEA".repeat(n)),
                2 => (1usize..60).prop_map(|n| format!("data:image/png;base64,{}", "QUJD".repeat(n))),
                1 => Just("audio/wav".to_owned()),
                1 => (1usize..60).prop_map(|n| format!(r#"{{\"data\":\"data:a/b;base64,{}\"}}"#, "QUJD".repeat(n))),
                1 => Just("\\ud800 \\n\\\\ \\\"".to_owned()),
            ]
        }

        fn value() -> impl Strategy<Value = String> {
            let scalar = prop_oneof![
                8 => text().prop_map(|t| format!("\"{t}\"")),
                1 => Just("null".to_owned()),
                1 => Just("-1.5e3".to_owned()),
            ];
            let key = proptest::sample::select(vec![
                "type",
                "media_type",
                "data",
                "text",
                "source",
                "content",
                "format",
                "image",
                "id",
            ]);
            scalar.prop_recursive(3, 12, 4, move |inner| {
                prop_oneof![
                    1 => proptest::collection::vec(inner.clone(), 0..4)
                        .prop_map(|v| format!("[{}]", v.join(","))),
                    3 => proptest::collection::vec((key.clone(), inner), 0..4).prop_map(|m| {
                        let members: Vec<String> =
                            m.into_iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
                        format!("{{{}}}", members.join(", "))
                    }),
                ]
            })
        }

        proptest! {
            #[test]
            fn any_body_reads_the_same(
                messages in proptest::collection::vec(value(), 0..6),
                system in value(),
                broken in proptest::option::weighted(0.3, any::<(proptest::sample::Index, bool)>()),
            ) {
                let mut body = format!(
                    r#"{{"system":{system},"messages":[{}],"data":{system}}}"#,
                    messages.join(" ,\n")
                );
                if let Some((at, cut_off)) = broken {
                    let at = at.index(body.len());
                    if body.is_char_boundary(at) && body.is_char_boundary(at + 1) {
                        if cut_off { body.truncate(at) } else { body.remove(at); }
                    }
                }
                reads_as_plainly(&body, &KEYS);
            }
        }
    }

    #[test]
    fn a_turn_reads_only_what_is_new_and_the_log_stays_byte_for_byte_the_same() {
        let image = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ".repeat(40);
        let (short, big) = (&image[..24], long(600));
        let text = |t: &str| format!(r#"{{"role":"user","content":"{t}"}}"#);
        let data = |t: &str| {
            format!(
                r#"{{"role":"user","content":[{{"type":"image","source":{{"type":"base64","media_type":"image/png","data":"{t}"}}}},{{"type":"text","text":"{big}"}}]}}"#
            )
        };
        let call = format!(
            r#"{{"role":"assistant","tool_calls":[{{"function":{{"name":"f","arguments":"{{\"a\":\"{big}\",\"image\":\"data:image/png;base64,{image}\"}}"}}}}]}}"#
        );
        let messages = [
            text(&big),
            data(&image),
            text("hi"),
            // Shorter than a part until the log's words for the image are in it, and the reverse.
            format!(
                r#"{{"content":[{{"text":"{}"}},{{"source":{{"media_type":"image/png","data":"{short}"}}}}]}}"#,
                long(390)
            ),
            format!(r#"{{"x":[{{"media_type":"image/png","data":"{image}"}}]}}"#),
            call,
            format!(r#""{image}""#),
            format!(r#"["{big}"]"#),
            text(&long(MOST_KNOWN_BYTES)),
            data(&"QUJD".repeat(30_000)),
            text(&big),
        ];
        for upto in 1..=messages.len() {
            let body = format!(
                r#"{{"model":"m","media_type":"image/png","system":"{image}","messages":[{}],"tools":[]}}"#,
                messages[..upto].join(", ")
            );
            reads_as_plainly(&body, &KEYS);
            // Cut off, broken inside a part, and with a line break in the base64, which only the
            // log's words for it make JSON.
            reads_as_plainly(&body[..body.len() - 9], &KEYS);
            reads_as_plainly(&body.replacen(r#""role""#, r#"role""#, 1), &KEYS);
            reads_as_plainly(
                &body.replacen(r#""content":""#, r#""content":tru,"x":""#, 1),
                &KEYS,
            );
            reads_as_plainly(
                &body.replace(
                    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJiVBORw",
                    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ\niVBORw",
                ),
                &KEYS,
            );
        }
        let deep = format!(
            r#"{{"messages":[{},{}{}]}}"#,
            text(&big),
            "[".repeat(200),
            "]".repeat(200)
        );
        reads_as_plainly(&deep, &KEYS);
        assert!(kept(&deep, &KEYS).is_some(), "cut where it is kept whole");
        for levels in [100, 124, 125, 126, 127, 128, 129, 140] {
            let nested = format!("{}{}", "[".repeat(levels), "]".repeat(levels));
            for deep in [
                format!(r#"{{"messages":[{{"text":"{big}","a":{nested}}}]}}"#),
                format!(r#"{{"messages":[{}],"a":{nested}}}"#, text(&big)),
            ] {
                reads_as_plainly(&deep, &KEYS);
                assert_eq!(kept(&deep, &KEYS), plain_split(&deep, &KEYS), "{levels}");
            }
        }
    }

    #[test]
    fn a_known_part_is_neither_searched_nor_checked_again() {
        let before = ReadBefore::new(256);
        let part = format!(r#"{{"role":"user","content":"{}"}}"#, long(600));
        let body = format!(r#"{{"messages":[{part}]}}"#);
        assert!(!before.contains(&hash(&part)));
        let first = cut(&body, &KEYS, Some(&mut Keep::nothing()), &before).unwrap();
        assert!(first.text.is_none());
        assert!(before.contains(&hash(&part)));
        // Marked by hand, a part that is no JSON shows that it isn't looked at.
        let broken = format!(r#"{{"role":tru,"content":"{}"}}"#, long(600));
        let body = format!(r#"{{"messages":[{broken}]}}"#);
        let read = |b: &ReadBefore| cut(&body, &KEYS, Some(&mut Keep::nothing()), b).unwrap();
        assert_eq!(read(&before).split, None);
        before.insert(&hash(&broken));
        assert!(read(&before).split.is_some());
        assert!(!before.contains(&[0; 16]), "an empty slot is no part");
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

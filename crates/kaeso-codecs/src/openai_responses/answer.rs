//! A ChatGPT account's answer without what Kaeso named to the account.
//!
//! The route repeats the session a request went by as the `prompt_cache_key` of every event that
//! holds the response, a `response.metadata` event can carry the turn state among its headers, and
//! an error can quote either. They are taken out of the bytes before anything reads them, so
//! nothing further in has to know of them.

use bytes::Bytes;
use indexmap::IndexMap;
use serde_json::value::{RawValue, to_raw_value};

use crate::scan::first_of;
use crate::sse::DEFAULT_MAX_FRAME_BYTES;

const TURN_STATE: &str = "x-codex-turn-state";
const REDACTED: &str = "[redacted]";

// A shorter value could be part of any text.
const SHORTEST: usize = 16;

/// Takes the names of a conversation out of an answer, an event stream or a single body, line by
/// line. The app's own `prompt_cache_key` stands where the account named the session, and the
/// field goes when the app sent none.
///
/// The pieces of a reply's output can't hold a name and pass as the bytes they came in.
pub struct AnswerFilter {
    own_key: Option<Box<RawValue>>,
    named: Vec<String>,
    // The start of a line whose end hasn't come.
    line: Vec<u8>,
}

impl AnswerFilter {
    pub fn new(own_key: Option<&str>) -> AnswerFilter {
        AnswerFilter {
            own_key: own_key.and_then(|key| to_raw_value(key).ok()),
            named: Vec::new(),
            line: Vec::new(),
        }
    }

    /// Something else the answer must not quote.
    pub fn also(&mut self, named: &str) {
        if named.len() >= SHORTEST {
            self.named.push(named.to_owned());
        }
    }

    /// What is passed on of the next bytes, or of what is still held once there are no more.
    pub fn pass(&mut self, bytes: Option<Bytes>) -> Bytes {
        let mut out = Vec::new();
        let Some(bytes) = bytes else {
            let line = std::mem::take(&mut self.line);
            self.write(&line, &mut out);
            return out.into();
        };
        let end = bytes
            .iter()
            .rposition(|b| matches!(b, b'\n' | b'\r'))
            .map_or(0, |last| last + 1);
        if self.line.is_empty() && end == bytes.len() && !lines(&bytes).any(may_name) {
            return bytes;
        }
        let (whole, begun) = bytes.split_at(end);
        for line in lines(whole) {
            if self.line.is_empty() {
                self.write(line, &mut out);
            } else {
                let mut held = std::mem::take(&mut self.line);
                held.extend_from_slice(line);
                self.write(&held, &mut out);
            }
        }
        self.line.extend_from_slice(begun);
        // No reader takes an event this long.
        if self.line.len() > DEFAULT_MAX_FRAME_BYTES {
            let held = std::mem::take(&mut self.line);
            self.write(&held, &mut out);
        }
        out.into()
    }

    fn write(&self, line: &[u8], out: &mut Vec<u8>) {
        match may_name(line).then(|| self.cleaned(line)).flatten() {
            Some(clean) => out.extend_from_slice(clean.as_bytes()),
            None => out.extend_from_slice(line),
        }
    }

    // `None` for a line that names nothing.
    fn cleaned(&self, line: &[u8]) -> Option<String> {
        let text = String::from_utf8_lossy(line);
        let mut clean = self.with_own_key(&text);
        // An error's text can quote a name anywhere.
        for named in &self.named {
            let now = clean.as_deref().unwrap_or(&text);
            if now.contains(named) {
                clean = Some(now.replace(named, REDACTED));
            }
        }
        clean
    }

    fn with_own_key(&self, line: &str) -> Option<String> {
        let data = line.strip_prefix("data:")?.trim();
        let mut event: IndexMap<String, &RawValue> = serde_json::from_str(data).ok()?;
        let response = event.get("response").and_then(|r| self.renamed(r));
        let headers = event.get("headers").and_then(|h| without_turn_state(h));
        if response.is_none() && headers.is_none() {
            return None;
        }
        for (name, value) in [("response", &response), ("headers", &headers)] {
            if let Some(value) = value {
                event.insert(name.to_owned(), value);
            }
        }
        let written = serde_json::to_string(&event).ok()?;
        Some(line.replace(data, &written))
    }

    fn renamed(&self, response: &RawValue) -> Option<Box<RawValue>> {
        let mut fields: IndexMap<String, &RawValue> = serde_json::from_str(response.get()).ok()?;
        let key = fields.get_mut("prompt_cache_key")?;
        match &self.own_key {
            Some(own) => *key = own,
            None => {
                fields.shift_remove("prompt_cache_key");
            }
        }
        to_raw_value(&fields).ok()
    }
}

fn without_turn_state(headers: &RawValue) -> Option<Box<RawValue>> {
    let mut headers: IndexMap<String, &RawValue> = serde_json::from_str(headers.get()).ok()?;
    let all = headers.len();
    headers.retain(|name, _| !name.eq_ignore_ascii_case(TURN_STATE));
    (headers.len() < all)
        .then(|| to_raw_value(&headers).ok())
        .flatten()
}

fn lines(mut rest: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        let end = first_of(rest, b'\n', b'\r').saturating_add(1);
        let (line, after) = rest.split_at(end.min(rest.len()));
        rest = after;
        (!line.is_empty()).then_some(line)
    })
}

// Most of a stream are the pieces of its output, whose events all end in `.delta`, such as
// `response.output_text.delta`. Any other line is looked at, also one of an event that is new: the
// body of an error has no events.
fn may_name(line: &[u8]) -> bool {
    let Some(data) = line.strip_prefix(b"data:") else {
        return line.len() > 2 && !line.starts_with(b"event:");
    };
    let data = data.strip_prefix(b" ").unwrap_or(data);
    let ty = data.strip_prefix(br#"{"type":""#).unwrap_or_default();
    !ty.split(|b| *b == b'"')
        .next()
        .is_some_and(|ty| ty.ends_with(b".delta"))
}

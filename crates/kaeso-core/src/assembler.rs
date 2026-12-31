use std::collections::BTreeMap;

use kaeso_codecs::dispatch;
use kaeso_kpp::{
    AudioBlock, Block, BlockHeader, Delta, DialectId, Extras, KppError, RawItem, RawJson,
    ReasoningBlock, RefusalBlock, Response, Source, StopReason, StreamEvent, TextBlock,
    ToolCallBlock, Usage,
};

use crate::agent_protection::Said;

enum Body {
    Text(TextBlock),
    Tool {
        id: String,
        name: String,
        arguments: String,
        extras: Extras,
    },
    Reasoning(ReasoningBlock, String, BTreeMap<u32, String>),
    Refusal(RefusalBlock),
    Audio(AudioBlock, Vec<String>),
    Unknown(RawItem, Vec<RawItem>),
}

/// Fields of a stream that a later chunk gave another value, by their path in the extras.
pub type Replaced = Vec<(String, RawJson)>;

struct Slot {
    body: Body,
    unknown: Vec<RawItem>,
}

pub struct Assembler {
    origin: DialectId,
    id: String,
    model: String,
    started: bool,
    // Boxed: a map's first node has room for eleven values, so inline slots would cost an open
    // stream several kilobytes for the one or two blocks most replies have.
    slots: BTreeMap<u32, Box<Slot>>,
    unplaced: Vec<RawItem>,
    stop: Option<StopReason>,
    usage: Option<Usage>,
    extras: Extras,
    complete: bool,
    error: Option<KppError>,
    blocks: bool,
    events: bool,
    images: u64,
    audio_bytes: u64,
    audio_ms: Option<u64>,
    characters: Option<u64>,
    tool_calls: u32,
    said: Option<Said>,
    replaced: Option<Replaced>,
}

impl std::fmt::Debug for Assembler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assembler")
            .field("id", &self.id)
            .field("blocks", &self.slots.len())
            .field("complete", &self.complete)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Assembled {
    pub response: Option<Response>,
    pub complete: bool,
    pub error: Option<KppError>,
    /// The finished images of a streamed image reply, whose usage is the response's.
    pub images: u64,
    /// The bytes of streamed audio.
    pub audio_bytes: u64,
    /// The length of the transcribed audio, in milliseconds, when the transcript's end says.
    pub audio_ms: Option<u64>,
    /// The characters the provider says it billed, when a speech stream's end says.
    pub characters: Option<u64>,
    /// The tool calls the reply made, counted whether or not its blocks are kept.
    pub tool_calls: u32,
    /// What the reply said, when asked for with [`Assembler::fingerprinting`]: `Some(None)` for a
    /// reply without text or tool calls.
    pub said: Option<Option<u64>>,
    /// The fields later chunks replaced, when asked for with [`Assembler::keeping_replaced`].
    pub replaced: Replaced,
}

fn kept(origin: DialectId, value: &impl serde::Serialize) -> RawItem {
    RawItem::new(
        origin,
        RawJson::from_serialize(value).unwrap_or_else(|_| RawJson::null()),
    )
}

// `replaced` takes the values another one takes the place of.
fn merge(into: &mut Extras, from: &Extras, replaced: Option<&mut Replaced>) {
    if from.is_empty() {
        return;
    }
    if into.is_empty() {
        into.origin.clone_from(&from.origin);
    } else if into.origin != from.origin {
        return;
    }
    if let Some(replaced) = replaced {
        for (path, value) in &from.fields {
            if let Some(old) = into.fields.get(path).filter(|old| *old != value) {
                replaced.push((path.clone(), old.clone()));
            }
        }
    }
    into.fields
        .extend(from.fields.iter().map(|(k, v)| (k.clone(), v.clone())));
    into.form
        .extend(from.form.iter().map(|(k, v)| (k.clone(), v.clone())));
}

impl Body {
    fn extras(&mut self) -> Option<&mut Extras> {
        match self {
            Body::Text(t) => Some(&mut t.extras),
            Body::Tool { extras, .. } => Some(extras),
            Body::Reasoning(r, _, _) => Some(&mut r.extras),
            Body::Refusal(r) => Some(&mut r.extras),
            Body::Audio(a, _) => Some(&mut a.extras),
            Body::Unknown(..) => None,
        }
    }

    fn start(header: &BlockHeader, origin: DialectId) -> Body {
        match header {
            BlockHeader::Text => Body::Text(TextBlock::new("")),
            BlockHeader::ToolCall(h) => Body::Tool {
                id: h.id.clone(),
                name: h.name.clone(),
                arguments: String::new(),
                extras: Extras::default(),
            },
            BlockHeader::Reasoning(h) => {
                let mut r = ReasoningBlock::default();
                r.origin.clone_from(&h.origin);
                r.opaque.clone_from(&h.opaque);
                Body::Reasoning(r, String::new(), BTreeMap::new())
            }
            BlockHeader::Refusal => Body::Refusal(RefusalBlock::new("")),
            BlockHeader::Audio(h) => Body::Audio(
                AudioBlock::new(Source::bytes(h.media_type.clone(), bytes::Bytes::new())),
                Vec::new(),
            ),
            BlockHeader::Unknown(raw) => Body::Unknown(raw.clone(), Vec::new()),
            other => Body::Unknown(kept(origin, other), Vec::new()),
        }
    }
}

impl Slot {
    fn feed(&mut self, delta: &Delta, origin: DialectId) {
        match (&mut self.body, delta) {
            (Body::Text(t), Delta::Text(s)) => t.text.push_str(s),
            (Body::Text(t), Delta::Citation(c)) => t.citations.push(c.clone()),
            (Body::Tool { arguments, .. }, Delta::ToolArguments(s)) => arguments.push_str(s),
            (Body::Reasoning(_, text, _), Delta::ReasoningText(s)) => text.push_str(s),
            (Body::Reasoning(_, _, summaries), Delta::ReasoningSummary(s)) => summaries
                .entry(s.summary_index)
                .or_default()
                .push_str(&s.text),
            (Body::Reasoning(r, _, _), Delta::Opaque(o)) => r.opaque.push(o.clone()),
            (Body::Refusal(r), Delta::Refusal(s)) => r.text.push_str(s),
            (Body::Audio(a, pieces), Delta::Audio(piece)) => {
                pieces.extend(piece.data.clone());
                if let Some(t) = &piece.transcript {
                    a.transcript.get_or_insert_with(String::new).push_str(t);
                }
            }
            (Body::Unknown(_, deltas), Delta::Unknown(item)) => deltas.push(item.clone()),
            (_, Delta::Unknown(item)) => self.unknown.push(item.clone()),
            (_, other) => self.unknown.push(kept(origin, other)),
        }
    }
}

impl Assembler {
    pub fn new(origin: DialectId) -> Assembler {
        Assembler {
            origin,
            id: String::new(),
            model: String::new(),
            started: false,
            slots: BTreeMap::new(),
            unplaced: Vec::new(),
            stop: None,
            usage: None,
            extras: Extras::default(),
            complete: false,
            error: None,
            blocks: true,
            events: true,
            images: 0,
            audio_bytes: 0,
            audio_ms: None,
            characters: None,
            tool_calls: 0,
            said: None,
            replaced: None,
        }
    }

    /// Also keeps the fields later chunks replace, since the app gets them all.
    pub fn keeping_replaced(mut self) -> Assembler {
        self.replaced = Some(Replaced::new());
        self
    }

    /// Leaves out what only a stream says, such as OpenAI's `response.metadata` and the places its
    /// events had, for an app that asked for the reply as a whole.
    pub fn without_events(mut self) -> Assembler {
        self.events = false;
        self
    }

    /// Also works out what the reply said, for an agent session's protection.
    pub fn fingerprinting(mut self) -> Assembler {
        self.said = Some(Said::default());
        self
    }

    pub fn without_blocks(origin: DialectId) -> Assembler {
        Assembler {
            blocks: false,
            ..Assembler::new(origin)
        }
    }

    pub fn feed(&mut self, event: &StreamEvent) {
        if let StreamEvent::BlockStart(s) = event
            && let BlockHeader::ToolCall(c) = &s.block
        {
            self.tool_calls = self.tool_calls.saturating_add(1);
            if let Some(said) = self.said.as_mut() {
                said.call(s.index, &c.name);
            }
        }
        if let (StreamEvent::BlockDelta(d), Some(said)) = (event, self.said.as_mut()) {
            match &d.delta {
                Delta::Text(t) => said.text(d.index, t),
                Delta::ToolArguments(a) => said.arguments(d.index, a),
                _ => {}
            }
        }
        match event {
            StreamEvent::BlockStart(_) if !self.blocks => self.started = true,
            StreamEvent::BlockDelta(_) | StreamEvent::BlockStop(_) | StreamEvent::Extra(_)
                if !self.blocks => {}
            StreamEvent::Extra(_) if !self.events => {}
            StreamEvent::ResponseStart(s) => {
                self.started = true;
                self.id.clone_from(&s.id);
                self.model.clone_from(&s.model);
                if let Some(u) = &s.usage {
                    self.usage = Some(u.clone());
                }
                merge(&mut self.extras, &s.extras, self.replaced.as_mut());
            }
            StreamEvent::BlockStart(s) => {
                self.started = true;
                let mut slot = Slot {
                    body: Body::start(&s.block, self.origin),
                    unknown: Vec::new(),
                };
                if let Some(extras) = slot.body.extras() {
                    merge(extras, &s.extras, None);
                }
                self.slots.insert(s.index, Box::new(slot));
            }
            StreamEvent::BlockDelta(d) => match self.slots.get_mut(&d.index) {
                Some(slot) => {
                    slot.feed(&d.delta, self.origin);
                    if let Some(extras) = slot.body.extras() {
                        merge(extras, &d.extras, self.replaced.as_mut());
                    }
                }
                None => self.unplaced.push(match &d.delta {
                    Delta::Unknown(item) => item.clone(),
                    other => kept(self.origin, other),
                }),
            },
            StreamEvent::BlockStop(s) => {
                if let Some(extras) = self.slots.get_mut(&s.index).and_then(|s| s.body.extras()) {
                    merge(extras, &s.extras, self.replaced.as_mut());
                }
            }
            StreamEvent::ResponseDelta(d) => {
                if let Some(stop) = &d.stop {
                    self.stop = Some(stop.clone());
                }
                if let Some(u) = &d.usage {
                    self.usage = Some(u.clone());
                }
                merge(&mut self.extras, &d.extras, self.replaced.as_mut());
            }
            StreamEvent::ResponseStop(s) => {
                self.complete = true;
                merge(&mut self.extras, &s.extras, self.replaced.as_mut());
            }
            StreamEvent::Error(e) => self.error = Some(e.clone()),
            // An image stream has no start or stop event: it is whole once an image is finished.
            StreamEvent::Image(i) => {
                self.started = true;
                if i.partial.is_none() {
                    self.images += 1;
                    self.complete = true;
                    if let Some(u) = &i.usage {
                        self.usage = Some(u.clone());
                    }
                }
            }
            // Speech and transcript streams end with an event of their own that carries the usage.
            StreamEvent::Speech(e) => {
                self.started = true;
                let data = e.audio.as_deref().unwrap_or_default().trim_end_matches('=');
                self.audio_bytes = self
                    .audio_bytes
                    .saturating_add((data.len() as u64).saturating_mul(3) / 4);
                if let Some(u) = &e.usage {
                    self.usage = Some(u.clone());
                }
                if e.done {
                    self.complete = true;
                    self.characters = e.characters.or(self.characters);
                }
            }
            StreamEvent::Transcript(e) => {
                self.started = true;
                if let Some(done) = &e.done {
                    self.complete = true;
                    self.usage = Some(done.usage.clone());
                    self.audio_ms = done.audio_seconds().map(seconds_to_ms);
                }
            }
            StreamEvent::Extra(item) => self.unplaced.push(item.clone()),
            other if self.blocks => self.unplaced.push(kept(self.origin, other)),
            _ => {}
        }
    }

    pub fn finish(self) -> Assembled {
        let response = self.started.then(|| {
            let mut blocks = Vec::new();
            for slot in self.slots.into_values() {
                let slot = *slot;
                blocks.push(into_block(slot.body, self.origin));
                blocks.extend(slot.unknown.into_iter().map(Block::Unknown));
            }
            blocks.extend(
                self.unplaced
                    .into_iter()
                    .filter(|item| !dispatch::reports_item_progress(self.origin, item))
                    .map(Block::Unknown),
            );
            let mut r = Response::new(self.id, self.model, blocks);
            r.stop = self.stop.unwrap_or_default();
            r.usage = self.usage.unwrap_or_default();
            r.extras = self.extras;
            if !self.events {
                dispatch::forget_events(self.origin, &mut r);
            }
            r
        });
        Assembled {
            response,
            complete: self.complete,
            error: self.error,
            images: self.images,
            audio_bytes: self.audio_bytes,
            audio_ms: self.audio_ms,
            characters: self.characters,
            tool_calls: self.tool_calls,
            said: self.said.map(Said::finish),
            replaced: self.replaced.unwrap_or_default(),
        }
    }
}

/// Seconds of audio as whole milliseconds, rounded up; negative or unknown lengths count as none.
pub fn seconds_to_ms(seconds: f64) -> u64 {
    if seconds.is_finite() && seconds > 0.0 {
        (seconds * 1000.0).ceil().min(u64::MAX as f64) as u64
    } else {
        0
    }
}

// Each streamed audio piece is base64 of its own bytes, padded or not, so pieces are decoded
// one by one and joined as bytes.
fn joined_bytes(pieces: &[String]) -> Option<bytes::Bytes> {
    let mut out = Vec::new();
    for p in pieces {
        let Ok(Source::Base64(b)) = Source::base64("", p.trim()) else {
            return None;
        };
        out.extend_from_slice(&b.data);
    }
    Some(bytes::Bytes::from(out))
}

fn unknown_with_deltas(start: RawItem, deltas: Vec<RawItem>) -> RawItem {
    if deltas.is_empty() {
        return start;
    }
    let raw = RawJson::from_serialize(&serde_json::json!({
        "start": start.raw,
        "deltas": deltas.iter().map(|d| &d.raw).collect::<Vec<_>>(),
    }))
    .unwrap_or_else(|_| start.raw.clone());
    RawItem::new(start.origin, raw)
}

fn into_block(body: Body, origin: DialectId) -> Block {
    match body {
        Body::Text(t) => Block::Text(t),
        Body::Tool {
            id,
            name,
            arguments,
            extras,
        } => {
            let raw = if arguments.trim().is_empty() {
                RawJson::empty_object()
            } else {
                RawJson::from_string(arguments.clone())
                    .or_else(|_| RawJson::from_serialize(&arguments))
                    .unwrap_or_else(|_| RawJson::empty_object())
            };
            let mut call = ToolCallBlock::new(id, name, raw);
            call.extras = extras;
            Block::ToolCall(call)
        }
        Body::Reasoning(mut r, text, summaries) => {
            if !text.is_empty() {
                r.text.push(text);
            }
            r.summary.extend(summaries.into_values());
            Block::Reasoning(r)
        }
        Body::Refusal(r) => Block::Refusal(r),
        Body::Audio(mut a, pieces) => {
            let Source::Base64(source) = &a.source else {
                return Block::Audio(a);
            };
            match joined_bytes(&pieces) {
                Some(data) => {
                    a.source = Source::bytes(source.media_type.clone(), data);
                    Block::Audio(a)
                }
                None => Block::Unknown(kept(
                    origin,
                    &serde_json::json!({ "audio": pieces.concat(), "media_type": source.media_type }),
                )),
            }
        }
        Body::Unknown(start, deltas) => Block::Unknown(
            dispatch::finished_item(origin, &start, &deltas)
                .unwrap_or_else(|| unknown_with_deltas(start, deltas)),
        ),
    }
}

#[cfg(test)]
mod tests {
    use kaeso_kpp::{BlockDelta, BlockStart, DialectId, ResponseStart, ResponseStop};
    use serde_json::json;

    use super::*;

    fn raw(v: serde_json::Value) -> RawItem {
        RawItem::new(
            DialectId::AnthropicMessages,
            RawJson::from_serialize(&v).unwrap(),
        )
    }

    fn unknown(b: &Block) -> serde_json::Value {
        match b {
            Block::Unknown(i) => i.raw.to_value().unwrap(),
            other => panic!("{other:?} is not unknown"),
        }
    }

    #[test]
    fn a_field_a_later_chunk_replaces_is_kept_only_when_asked_for() {
        let chat = DialectId::OpenAiChat;
        let results = |title: &str| {
            let mut d = kaeso_kpp::ResponseDelta::new(None, None);
            d.extras = Extras::new(chat).with_field(
                "search.results",
                RawJson::from_serialize(&json!([{ "title": title }])).unwrap(),
            );
            StreamEvent::ResponseDelta(d)
        };
        let assembled = |mut a: Assembler| {
            a.feed(&StreamEvent::ResponseStart(ResponseStart::new("c1", "m")));
            for title in ["first", "first", "second"] {
                a.feed(&results(title));
            }
            a.finish()
        };
        assert!(assembled(Assembler::new(chat)).replaced.is_empty());
        let all = assembled(Assembler::new(chat).keeping_replaced());
        assert_eq!(all.replaced.len(), 1);
        assert_eq!(all.replaced[0].0, "search.results");
        assert_eq!(all.replaced[0].1.get(), r#"[{"title":"first"}]"#);
        assert_eq!(
            all.response.unwrap().extras.fields["search.results"].get(),
            r#"[{"title":"second"}]"#
        );
    }

    #[test]
    fn streamed_audio_becomes_one_audio_block_with_its_transcript_and_id() {
        use kaeso_kpp::{AudioDelta, AudioHeader};
        let chat = DialectId::OpenAiChat;
        let mut a = Assembler::new(chat);
        a.feed(&StreamEvent::ResponseStart(ResponseStart::new(
            "c1",
            "gpt-audio-mini",
        )));
        let mut start = BlockStart::new(0, BlockHeader::Audio(AudioHeader::new("audio/wav")));
        start.extras =
            Extras::new(chat).with_field("id", RawJson::from_serialize(&"audio_1").unwrap());
        a.feed(&StreamEvent::BlockStart(start));
        for (data, transcript) in [
            (None, Some("Hel")),
            (Some("AA=="), Some("lo")),
            (Some("AQ=="), None),
        ] {
            a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
                0,
                Delta::Audio(AudioDelta::new(
                    data.map(str::to_owned),
                    transcript.map(str::to_owned),
                )),
            )));
        }
        let mut last = BlockDelta::new(0, Delta::Audio(AudioDelta::default()));
        last.extras =
            Extras::new(chat).with_field("expires_at", RawJson::from_serialize(&9).unwrap());
        a.feed(&StreamEvent::BlockDelta(last));
        a.feed(&StreamEvent::ResponseStop(ResponseStop::new()));
        let reply = a.finish().response.unwrap();
        let [Block::Audio(audio)] = reply.blocks.as_slice() else {
            panic!("{:?}", reply.blocks)
        };
        assert_eq!(audio.source, Source::bytes("audio/wav", vec![0u8, 1]));
        assert_eq!(audio.transcript.as_deref(), Some("Hello"));
        assert_eq!(
            audio.extras.fields.keys().collect::<Vec<_>>(),
            ["id", "expires_at"]
        );
        assert_eq!(
            joined_bytes(&["AAAA".into(), "AQ==".into()]).as_deref(),
            Some(&[0u8, 0, 0, 1][..])
        );
        assert_eq!(joined_bytes(&["AA==".into(), "%".into()]), None);
    }

    #[test]
    fn unknown_items_stay_in_the_reply_in_order() {
        let mut a = Assembler::new(DialectId::AnthropicMessages);
        let extras = Extras::new(DialectId::AnthropicMessages).with_field(
            "container",
            RawJson::from_string("{\"id\":\"c\"}".into()).unwrap(),
        );
        let mut start = ResponseStart::new("msg_1", "claude");
        start.extras = extras.clone();
        a.feed(&StreamEvent::ResponseStart(start));
        a.feed(&StreamEvent::Extra(raw(json!({"event": "ping"}))));
        a.feed(&StreamEvent::BlockStart(BlockStart::new(
            0,
            BlockHeader::Text,
        )));
        a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::Text("Hi".into()),
        )));
        a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::Unknown(raw(json!({"type": "future_delta"}))),
        )));
        a.feed(&StreamEvent::BlockStart(BlockStart::new(
            1,
            BlockHeader::Unknown(raw(json!({"type": "server_tool_use", "input": {}}))),
        )));
        for part in ["{\"q\":", "\"kaeso\"}"] {
            a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
                1,
                Delta::Unknown(raw(
                    json!({"type": "input_json_delta", "partial_json": part}),
                )),
            )));
        }
        a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
            7,
            Delta::Unknown(raw(json!({"type": "orphan"}))),
        )));
        a.feed(&StreamEvent::ResponseStop(ResponseStop::new()));
        let r = a.finish().response.unwrap();
        assert_eq!(r.extras, extras);
        assert_eq!(r.blocks.len(), 5);
        assert!(matches!(&r.blocks[0], Block::Text(t) if t.text == "Hi"));
        assert_eq!(unknown(&r.blocks[1]), json!({"type": "future_delta"}));
        assert_eq!(
            unknown(&r.blocks[2]),
            json!({
                "start": {"type": "server_tool_use", "input": {}},
                "deltas": [
                    {"type": "input_json_delta", "partial_json": "{\"q\":"},
                    {"type": "input_json_delta", "partial_json": "\"kaeso\"}"},
                ],
            })
        );
        assert_eq!(unknown(&r.blocks[3]), json!({"event": "ping"}));
        assert_eq!(unknown(&r.blocks[4]), json!({"type": "orphan"}));
    }

    #[test]
    fn an_unknown_block_without_deltas_stays_as_it_came() {
        let mut a = Assembler::new(DialectId::AnthropicMessages);
        a.feed(&StreamEvent::BlockStart(BlockStart::new(
            0,
            BlockHeader::Unknown(raw(json!({"type": "web_search_tool_result"}))),
        )));
        let r = a.finish().response.unwrap();
        assert_eq!(
            unknown(&r.blocks[0]),
            json!({"type": "web_search_tool_result"})
        );
    }

    #[test]
    fn block_extras_reach_the_block_and_never_mix_dialects() {
        let mut a = Assembler::new(DialectId::AnthropicMessages);
        let mut start = BlockStart::new(0, BlockHeader::Text);
        start.extras = Extras::new(DialectId::OpenAiResponses)
            .with_field("id", RawJson::from_string("\"msg_9\"".into()).unwrap());
        a.feed(&StreamEvent::BlockStart(start));
        let mut d = BlockDelta::new(0, Delta::Text("x".into()));
        d.extras = Extras::new(DialectId::AnthropicMessages)
            .with_field("other", RawJson::from_string("1".into()).unwrap());
        a.feed(&StreamEvent::BlockDelta(d));
        let r = a.finish().response.unwrap();
        let Block::Text(t) = &r.blocks[0] else {
            panic!("not text")
        };
        assert!(t.extras.is_from(DialectId::OpenAiResponses));
        assert_eq!(t.extras.fields.len(), 1);
    }

    #[test]
    fn deltas_that_fit_no_block_stay_in_the_reply() {
        let mut a = Assembler::new(DialectId::OpenAiResponses);
        a.feed(&StreamEvent::BlockStart(BlockStart::new(
            0,
            BlockHeader::Text,
        )));
        a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::Text("Hi".into()),
        )));
        a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::ToolArguments("{\"q\":1}".into()),
        )));
        a.feed(&StreamEvent::BlockDelta(BlockDelta::new(
            4,
            Delta::Refusal("no".into()),
        )));
        let r = a.finish().response.unwrap();
        assert_eq!(r.blocks.len(), 3);
        assert!(matches!(&r.blocks[0], Block::Text(t) if t.text == "Hi"));
        let Block::Unknown(misplaced) = &r.blocks[1] else {
            panic!("{:?} is not unknown", r.blocks[1])
        };
        assert!(misplaced.origin.is(DialectId::OpenAiResponses));
        assert_eq!(
            unknown(&r.blocks[1]),
            json!({"tool_arguments": "{\"q\":1}"})
        );
        assert_eq!(unknown(&r.blocks[2]), json!({"refusal": "no"}));
    }
}

use std::collections::HashMap;

use kaeso_kpp::{
    AudioDelta, AudioHeader, Block, BlockDelta, BlockHeader, BlockStart, BlockStop, Delta, Extras,
    KppError, OpaqueKind, Origin, RawItem, RawJson, ReasoningHeader, ResponseDelta, ResponseStart,
    ResponseStop, StopReason, StreamEvent, ToolCallHeader,
};
use serde_json::{Map, Value, json};

use super::D;
use super::error::{decode_error, error_body};
use super::parts::{Calls, PartDecoder, PartEncoder, carried_signature};
use super::response::{encode_usage, finish_reason, id_seed, provider_error, stop_from_wire};
use super::wire::{Raw, ResponseW};
use crate::codec::{EgressCtx, EncodeCtx, HeaderList, StreamDecoder, StreamEncoder};
use crate::cross::{ReplyPolicy, reasoning_reply_policy, reply_policy};
use crate::keepalive::Pacer;
use crate::sse::{SseEvent, SseItem, SseParser, comment_extra, frame_extra, framing, set_framing};
use crate::wire::Ext;

/// The form marker of the first event decoded from a chunk: the chunk without its parts,
/// its finish reason and its final usage, which the events carry.
pub(crate) const CHUNK: &str = "chunk";
const SAME_PART: &str = "same_part";
const SO_FAR: &str = "so_far";

// The Python google-genai SDK reads non-`data: ` lines as JSON error bodies, so an SSE comment
// breaks it. The Go (`google.golang.org/genai`, `scan` + `iterateResponseStream`) and JS
// (`@google/genai`, `processStreamResponse`) SDKs split chunks on `\n\n`, so a single `\n`
// attaches to the next `data: ` line and fails Go with `invalid stream chunk`. Two newlines form
// an empty chunk that Go (`len(line) == 0`), Python, JS and WHATWG SSE all skip.
pub(crate) const KEEPALIVE_FRAME: &[u8] = b"\n\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    Text,
    Reasoning,
    Audio,
}

pub(crate) struct Decoder {
    origin: Origin,
    parser: SseParser,
    started: bool,
    finished: bool,
    failed: bool,
    open: Option<(u32, Open)>,
    next: u32,
    calls: Calls,
    saw_calls: bool,
    seed: String,
    generated: usize,
    audio_media: String,
    usage_so_far: Option<Raw>,
}

// A part that is only audio bytes, as Gemini's speech models stream them (a chunk of 16-bit PCM
// each), continues the open audio block; a part with anything else beside stays whole.
fn audio_only(raw: &Raw) -> Option<(String, String)> {
    let Ok(Value::Object(part)) = serde_json::from_str::<Value>(raw.get()) else {
        return None;
    };
    let [(key, Value::Object(blob))] = part.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    if key != "inlineData" || blob.len() != 2 {
        return None;
    }
    match (blob.get("mimeType"), blob.get("data")) {
        (Some(Value::String(mime)), Some(Value::String(data))) if crate::media::is_audio(mime) => {
            Some((mime.clone(), data.clone()))
        }
        _ => None,
    }
}

fn is_empty_text(parts: &Value) -> bool {
    match parts.as_array().map(Vec::as_slice) {
        Some([Value::Object(part)]) => {
            part.len() == 1 && part.get("text").and_then(Value::as_str) == Some("")
        }
        _ => false,
    }
}

impl Decoder {
    pub(crate) fn new(ctx: &EgressCtx) -> Self {
        Decoder {
            origin: ctx.origin(D),
            parser: SseParser::new(),
            started: false,
            finished: false,
            failed: false,
            open: None,
            next: 0,
            calls: Calls::default(),
            saw_calls: false,
            seed: String::new(),
            generated: 0,
            audio_media: String::new(),
            usage_so_far: None,
        }
    }

    fn extras(&self) -> Extras {
        Extras::new(self.origin.clone())
    }

    fn close(&mut self, out: &mut Vec<StreamEvent>) {
        if let Some((index, _)) = self.open.take() {
            out.push(StreamEvent::BlockStop(BlockStop::new(index)));
        }
    }

    // Every chunk counts the reply's tokens so far; a reply that breaks off keeps the newest count
    // for the request log.
    fn report_usage_so_far(&mut self, out: &mut Vec<StreamEvent>) {
        let Some(raw) = self.usage_so_far.take() else {
            return;
        };
        if let Ok(usage) = super::response::decode_usage(&raw, &self.origin) {
            let mut d = ResponseDelta::new(None, Some(usage));
            d.extras = self.extras().with_form(SO_FAR, true.into());
            out.push(StreamEvent::ResponseDelta(d));
        }
    }

    fn start(&mut self, header: BlockHeader, extras: Extras, out: &mut Vec<StreamEvent>) -> u32 {
        let index = self.next;
        self.next += 1;
        let mut s = BlockStart::new(index, header);
        s.extras = extras;
        out.push(StreamEvent::BlockStart(s));
        index
    }

    fn delta(index: u32, delta: Delta, extras: Extras, out: &mut Vec<StreamEvent>) {
        let mut d = BlockDelta::new(index, delta);
        d.extras = extras;
        out.push(StreamEvent::BlockDelta(d));
    }

    fn part(&mut self, raw: &Raw, out: &mut Vec<StreamEvent>) -> Result<(), KppError> {
        if let Some((mime, data)) = audio_only(raw) {
            let index = match self.open {
                Some((i, Open::Audio)) if self.audio_media == mime => i,
                _ => {
                    self.close(out);
                    let header = BlockHeader::Audio(AudioHeader::new(mime.clone()));
                    let i = self.start(header, self.extras(), out);
                    self.open = Some((i, Open::Audio));
                    self.audio_media = mime;
                    i
                }
            };
            Self::delta(
                index,
                Delta::Audio(AudioDelta::new(Some(data), None)),
                self.extras(),
                out,
            );
            return Ok(());
        }
        let mut blocks = Vec::new();
        let mut dec = PartDecoder {
            origin: &self.origin,
            calls: &mut self.calls,
            id_seed: self.seed.clone(),
            generated: self.generated,
        };
        dec.part(raw, &mut blocks).map_err(provider_error)?;
        self.generated = dec.generated;
        let typed = matches!(
            blocks.last(),
            Some(Block::Text(_) | Block::Reasoning(_) | Block::ToolCall(_))
        );
        if !typed {
            self.close(out);
            let index = self.start(
                BlockHeader::Unknown(RawItem::new(
                    self.origin.clone(),
                    RawJson::from(raw.as_ref()),
                )),
                self.extras(),
                out,
            );
            out.push(StreamEvent::BlockStop(BlockStop::new(index)));
            return Ok(());
        }
        // Empty text that only carries a signature: the signature's block says it all.
        let only_signature = matches!(
            blocks.as_slice(),
            [Block::Reasoning(r), Block::Text(t)]
                if t.text.is_empty()
                    && t.extras.fields.is_empty()
                    && t.extras.form.is_empty()
                    && carried_signature(r, &self.origin).is_some()
        );
        if only_signature {
            blocks.pop();
        }
        for block in blocks {
            match block {
                Block::Text(t) => {
                    let index = match self.open {
                        Some((i, Open::Text)) => i,
                        _ => {
                            self.close(out);
                            let i = self.start(BlockHeader::Text, self.extras(), out);
                            self.open = Some((i, Open::Text));
                            i
                        }
                    };
                    Self::delta(index, Delta::Text(t.text), t.extras, out);
                }
                Block::Reasoning(r) if carried_signature(&r, &self.origin).is_some() => {
                    self.close(out);
                    let mut header = ReasoningHeader::new(self.origin.clone());
                    header.opaque = r.opaque;
                    let index = self.start(BlockHeader::Reasoning(header), self.extras(), out);
                    out.push(StreamEvent::BlockStop(BlockStop::new(index)));
                }
                Block::Reasoning(r) => {
                    let index = match self.open {
                        Some((i, Open::Reasoning)) => i,
                        _ => {
                            self.close(out);
                            let header = ReasoningHeader::new(self.origin.clone());
                            let i = self.start(BlockHeader::Reasoning(header), self.extras(), out);
                            self.open = Some((i, Open::Reasoning));
                            i
                        }
                    };
                    let sig = r.opaque_of(OpaqueKind::GeminiThoughtSignature).cloned();
                    Self::delta(index, Delta::ReasoningText(r.text.concat()), r.extras, out);
                    if let Some(o) = sig {
                        Self::delta(
                            index,
                            Delta::Opaque(o),
                            self.extras().with_form(SAME_PART, true.into()),
                            out,
                        );
                    }
                }
                Block::ToolCall(c) => {
                    self.close(out);
                    let index = self.start(
                        BlockHeader::ToolCall(ToolCallHeader::new(c.id, c.name)),
                        c.extras,
                        out,
                    );
                    Self::delta(
                        index,
                        Delta::ToolArguments(c.arguments.get().to_owned()),
                        self.extras(),
                        out,
                    );
                    out.push(StreamEvent::BlockStop(BlockStop::new(index)));
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn chunk(&mut self, ev: &SseEvent, out: &mut Vec<StreamEvent>) {
        let first = out.len();
        let value: Value = match serde_json::from_str(&ev.data) {
            Ok(v @ Value::Object(_)) => v,
            _ => {
                self.extra_frame(ev, out);
                return;
            }
        };
        if let Some(error) = value.get("error") {
            let code = error
                .get("code")
                .and_then(Value::as_u64)
                .and_then(|c| u16::try_from(c).ok());
            let mut err = decode_error(code.unwrap_or(0), &HeaderList::new(), ev.data.as_bytes());
            err.status = code;
            self.close(out);
            self.report_usage_so_far(out);
            out.push(StreamEvent::Error(err));
            self.failed = true;
            return;
        }
        let mut w: Ext<ResponseW> = match Ext::from_text(&ev.data) {
            Ok(w) => w,
            Err(e) => {
                out.push(StreamEvent::Error(
                    provider_error(crate::wire::without_position(&e))
                        .with_origin(self.origin.clone()),
                ));
                self.failed = true;
                return;
            }
        };
        if let Some(n) = w.candidates.as_ref().map(Vec::len)
            && n > 1
        {
            out.push(StreamEvent::Error(
                crate::codec::several_choices(
                    "The provider streamed several candidates for one request; Kaeso carries one.",
                )
                .with_origin(self.origin.clone()),
            ));
            self.failed = true;
            return;
        }
        let mut env = value;
        let candidate = env
            .get_mut("candidates")
            .and_then(|c| c.get_mut(0))
            .and_then(Value::as_object_mut);
        let mut had_parts = false;
        let mut says_nothing = false;
        let mut finish = None;
        if let Some(c) = candidate {
            finish = c.remove("finishReason");
            if let Some(content) = c.get_mut("content").and_then(Value::as_object_mut) {
                // Gemini often ends a stream with a part of empty text. It opens no text block, so
                // other formats get no empty message; the chunk keeps it for Gemini apps.
                says_nothing = !matches!(self.open, Some((_, Open::Text)))
                    && content.get("parts").is_some_and(is_empty_text);
                had_parts = !says_nothing && content.remove("parts").is_some();
            }
        }
        let finish = finish.and_then(|f| f.as_str().map(str::to_owned));
        // Google answers a blocked prompt with one chunk: `promptFeedback.blockReason` and no
        // candidates. It ends the reply as the same body does unstreamed.
        let blocked = env.get("candidates").is_none()
            && env
                .get("promptFeedback")
                .and_then(|p| p.get("blockReason"))
                .is_some();
        let usage = if finish.is_some() || blocked {
            env.as_object_mut().and_then(|e| e.remove("usageMetadata"))
        } else {
            None
        };
        if !self.started {
            self.started = true;
            let id = w.response_id.clone().unwrap_or_default();
            self.seed = id_seed(&id);
            let mut s = ResponseStart::new(id, w.model_version.clone().unwrap_or_default());
            s.extras = self.extras();
            out.push(StreamEvent::ResponseStart(s));
        }
        let parts: Vec<Raw> = w
            .known
            .candidates
            .as_ref()
            .and_then(|c| c.first())
            .and_then(|c| c.content.as_ref())
            .filter(|_| !says_nothing)
            .map(|c| c.parts.clone())
            .unwrap_or_default();
        for raw in &parts {
            let before = out.len();
            if let Err(e) = self.part(raw, out) {
                out.push(StreamEvent::Error(e.with_origin(self.origin.clone())));
                self.failed = true;
                return;
            }
            self.saw_calls |= out.iter().skip(before).any(|e| {
                matches!(e, StreamEvent::BlockStart(s) if matches!(s.block, BlockHeader::ToolCall(_)))
            });
        }
        if finish.is_none() && !blocked && !self.finished {
            self.usage_so_far = w.known.usage_metadata.take().or(self.usage_so_far.take());
        }
        if finish.is_some() || blocked {
            self.usage_so_far = None;
            self.close(out);
            let mut extras = self.extras();
            let stop = match &finish {
                Some(f) => stop_from_wire(f, self.saw_calls, &mut extras),
                None => StopReason::ContentFilter,
            };
            let usage = match usage.as_ref().map(serde_json::value::to_raw_value) {
                Some(Ok(raw)) => match super::response::decode_usage(&raw, &self.origin) {
                    Ok(u) => Some(u),
                    Err(e) => {
                        out.push(StreamEvent::Error(e.with_origin(self.origin.clone())));
                        self.failed = true;
                        return;
                    }
                },
                _ => None,
            };
            let mut d = ResponseDelta::new(Some(stop), usage);
            d.extras = extras;
            out.push(StreamEvent::ResponseDelta(d));
            self.finished = true;
        }
        if out.len() == first {
            self.extra_frame(ev, out);
            return;
        }
        let mut marker = Map::new();
        marker.insert("env".into(), env);
        marker.insert("parts".into(), had_parts.into());
        if let Some(f) = framing(ev) {
            marker.insert("sse".into(), f);
        }
        if let Some(e) = out.get_mut(first).and_then(event_extras) {
            if e.origin.is_none() {
                *e = self.extras();
            }
            e.form.insert(CHUNK.into(), Value::Object(marker));
        }
    }

    fn item(&mut self, item: SseItem, out: &mut Vec<StreamEvent>) {
        match item {
            SseItem::Comment(text) => {
                if let Ok(raw) = comment_extra(&text) {
                    out.push(StreamEvent::Extra(RawItem::new(self.origin.clone(), raw)));
                }
            }
            SseItem::Event(ev) if !ev.has_data || ev.event.is_some() => self.extra_frame(&ev, out),
            SseItem::Event(ev) => self.chunk(&ev, out),
        }
    }

    fn extra_frame(&self, ev: &SseEvent, out: &mut Vec<StreamEvent>) {
        if let Ok(raw) = frame_extra(ev) {
            out.push(StreamEvent::Extra(RawItem::new(self.origin.clone(), raw)));
        }
    }
}

fn event_extras(event: &mut StreamEvent) -> Option<&mut Extras> {
    Some(match event {
        StreamEvent::ResponseStart(e) => &mut e.extras,
        StreamEvent::BlockStart(e) => &mut e.extras,
        StreamEvent::BlockDelta(e) => &mut e.extras,
        StreamEvent::BlockStop(e) => &mut e.extras,
        StreamEvent::ResponseDelta(e) => &mut e.extras,
        StreamEvent::ResponseStop(e) => &mut e.extras,
        _ => return None,
    })
}

fn extras_of(event: &StreamEvent) -> Option<&Extras> {
    Some(match event {
        StreamEvent::ResponseStart(e) => &e.extras,
        StreamEvent::BlockStart(e) => &e.extras,
        StreamEvent::BlockDelta(e) => &e.extras,
        StreamEvent::BlockStop(e) => &e.extras,
        StreamEvent::ResponseDelta(e) => &e.extras,
        StreamEvent::ResponseStop(e) => &e.extras,
        _ => return None,
    })
}

impl StreamDecoder for Decoder {
    fn feed(&mut self, bytes: &[u8]) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if self.failed {
            return out;
        }
        let items = match self.parser.feed(bytes) {
            Ok(items) => items,
            Err(e) => {
                out.push(StreamEvent::Error(
                    KppError::from(e).with_origin(self.origin.clone()),
                ));
                self.failed = true;
                return out;
            }
        };
        for item in items {
            if self.failed {
                break;
            }
            self.item(item, &mut out);
        }
        out
    }

    fn finish(&mut self) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if self.failed {
            return out;
        }
        match self.parser.finish() {
            Ok(items) => {
                for item in items {
                    self.item(item, &mut out);
                }
            }
            Err(e) => {
                self.close(&mut out);
                out.push(StreamEvent::Error(
                    KppError::from(e).with_origin(self.origin.clone()),
                ));
                self.failed = true;
                return out;
            }
        }
        if self.failed {
            return out;
        }
        self.close(&mut out);
        if !self.finished {
            self.report_usage_so_far(&mut out);
            out.push(StreamEvent::Error(
                KppError::provider(
                    "The provider's stream ended before the reply had a finish reason.",
                )
                .with_origin(self.origin.clone()),
            ));
            self.failed = true;
            return out;
        }
        let mut stop = ResponseStop::new();
        stop.extras = self.extras();
        out.push(StreamEvent::ResponseStop(stop));
        self.failed = true;
        out
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if !self.failed {
            self.close(&mut out);
            self.report_usage_so_far(&mut out);
        }
        self.failed = true;
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Thought,
    Hidden,
    Tool,
    Audio(String),
    Other,
}

struct Chunk {
    env: Option<Value>,
    had_parts: bool,
    sse: Option<Value>,
    parts: Vec<Value>,
    finish: Option<String>,
    usage: Option<Value>,
}

pub(crate) struct Encoder {
    pricer: Option<crate::cost::Pricer>,
    id: String,
    model: String,
    chunk: Option<Chunk>,
    pending: Option<String>,
    kinds: HashMap<u32, Kind>,
    tools: HashMap<u32, (String, String, String, Extras)>,
    refused: bool,
    pacer: Pacer,
    finished: bool,
    done: bool,
}

impl Encoder {
    pub(crate) fn new(ctx: &EncodeCtx) -> Self {
        Encoder {
            pricer: ctx.pricer.clone(),
            id: String::new(),
            model: String::new(),
            chunk: None,
            pending: None,
            kinds: HashMap::new(),
            tools: HashMap::new(),
            refused: false,
            pacer: Pacer::default(),
            finished: false,
            done: false,
        }
    }

    fn write(&mut self, out: &mut Vec<u8>) -> Result<(), KppError> {
        let Some(chunk) = self.chunk.take() else {
            return Ok(());
        };
        let value = match chunk.env {
            Some(mut env) => {
                if let Some(c) = env
                    .get_mut("candidates")
                    .and_then(|c| c.get_mut(0))
                    .and_then(Value::as_object_mut)
                {
                    if chunk.had_parts
                        && let Some(content) = c.get_mut("content").and_then(Value::as_object_mut)
                    {
                        content.insert("parts".into(), Value::Array(chunk.parts));
                    }
                    if let Some(f) = chunk.finish {
                        self.finished = true;
                        c.insert("finishReason".into(), Value::String(f));
                    }
                }
                if self.pricer.is_some()
                    && let Some(Value::Object(u)) = env.get_mut("usageMetadata")
                {
                    crate::cost::CAMEL.strip(u);
                }
                if let (Some(u), Some(e)) = (chunk.usage, env.as_object_mut())
                    && !e.contains_key("usageMetadata")
                {
                    e.insert("usageMetadata".into(), u);
                }
                env
            }
            None => {
                let mut parts = chunk.parts;
                if parts.is_empty() {
                    parts.push(json!({"text": ""}));
                }
                let mut candidate = Map::new();
                candidate.insert("content".into(), json!({"parts": parts, "role": "model"}));
                candidate.insert("index".into(), 0.into());
                if let Some(f) = chunk.finish {
                    self.finished = true;
                    candidate.insert("finishReason".into(), Value::String(f));
                }
                let mut v = Map::new();
                v.insert(
                    "candidates".into(),
                    Value::Array(vec![Value::Object(candidate)]),
                );
                if let Some(u) = chunk.usage {
                    v.insert("usageMetadata".into(), u);
                }
                v.insert("modelVersion".into(), Value::String(self.model.clone()));
                v.insert("responseId".into(), Value::String(self.id.clone()));
                Value::Object(v)
            }
        };
        let data = serde_json::to_string(&value).map_err(provider_error)?;
        let mut ev = SseEvent::new(None, data);
        if let Some(f) = &chunk.sse {
            set_framing(&mut ev, f);
        }
        crate::sse::write_item(out, &SseItem::Event(ev));
        Ok(())
    }

    fn chunk(&mut self) -> &mut Chunk {
        self.chunk.get_or_insert(Chunk {
            env: None,
            had_parts: true,
            sse: None,
            parts: Vec::new(),
            finish: None,
            usage: None,
        })
    }

    fn push(&mut self, mut part: Value, out: &mut Vec<u8>) -> Result<(), KppError> {
        if let (Some(sig), Some(p)) = (self.pending.take(), part.as_object_mut())
            && !p.contains_key("thoughtSignature")
        {
            p.insert("thoughtSignature".into(), Value::String(sig));
        }
        let foreign = self.chunk.as_ref().is_none_or(|c| c.env.is_none());
        self.chunk().parts.push(part);
        if foreign {
            self.write(out)?;
        }
        Ok(())
    }

    // A signature that no part of its chunk took is one Gemini sent with empty text.
    fn write_with_signature(&mut self, out: &mut Vec<u8>) -> Result<(), KppError> {
        if self.chunk.as_ref().is_some_and(|c| c.env.is_some())
            && let Some(sig) = self.pending.take()
        {
            self.chunk()
                .parts
                .push(json!({"text": "", "thoughtSignature": sig}));
        }
        self.write(out)
    }

    fn part_with(&self, block: &Block) -> Result<Value, KppError> {
        let target = Origin::new(D);
        let mut enc = PartEncoder::new(&target);
        enc.reply = true;
        enc.block(block, "")?;
        Ok(enc.parts.into_iter().next().unwrap_or(Value::Null))
    }

    fn event(&mut self, event: &StreamEvent, out: &mut Vec<u8>) -> Result<(), KppError> {
        if let Some(marker) = extras_of(event)
            .and_then(|e| e.form_value(D, CHUNK))
            .and_then(Value::as_object)
        {
            self.write_with_signature(out)?;
            self.chunk = Some(Chunk {
                env: marker.get("env").cloned(),
                had_parts: marker
                    .get("parts")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                sse: marker.get("sse").cloned(),
                parts: Vec::new(),
                finish: None,
                usage: None,
            });
        }
        match event {
            StreamEvent::ResponseStart(s) => {
                self.id.clone_from(&s.id);
                self.model.clone_from(&s.model);
            }
            StreamEvent::BlockStart(s) => {
                let kind = match &s.block {
                    BlockHeader::Text | BlockHeader::Refusal => Kind::Text,
                    BlockHeader::Reasoning(h) => {
                        if reasoning_reply_policy(h.origin.as_ref(), D) != ReplyPolicy::Keep {
                            Kind::Hidden
                        } else if let Some(sig) = h.opaque.iter().find(|o| {
                            o.kind == OpaqueKind::GeminiThoughtSignature && o.origin.is(D)
                        }) {
                            self.pending = Some(sig.data.clone());
                            Kind::Other
                        } else {
                            Kind::Thought
                        }
                    }
                    BlockHeader::ToolCall(h) => {
                        self.tools.insert(
                            s.index,
                            (
                                h.id.clone(),
                                h.name.clone(),
                                String::new(),
                                s.extras.clone(),
                            ),
                        );
                        Kind::Tool
                    }
                    BlockHeader::Audio(h) => Kind::Audio(h.media_type.clone()),
                    BlockHeader::Unknown(item) => {
                        if reply_policy(Some(&item.origin), D) == ReplyPolicy::Keep {
                            let part: Value = item.raw.to_value().map_err(provider_error)?;
                            self.push(part, out)?;
                        }
                        Kind::Other
                    }
                    _ => Kind::Hidden,
                };
                self.kinds.insert(s.index, kind);
            }
            StreamEvent::BlockDelta(d) => {
                self.refused |= matches!(&d.delta, Delta::Refusal(text) if !text.is_empty());
                let kind = self.kinds.get(&d.index).cloned().unwrap_or(Kind::Hidden);
                match (&kind, &d.delta) {
                    (Kind::Text, Delta::Text(t) | Delta::Refusal(t)) => {
                        let mut block = kaeso_kpp::TextBlock::new(t.clone());
                        block.extras = d.extras.clone();
                        let part = self.part_with(&Block::Text(block))?;
                        self.push(part, out)?;
                    }
                    (Kind::Thought, Delta::ReasoningText(t)) => {
                        let mut part = json!({"text": t, "thought": true});
                        if d.extras.is_from(D)
                            && let Some(p) = part.as_object_mut()
                        {
                            for (k, v) in crate::wire::extra_for(&d.extras, D) {
                                p.insert(k, v.to_value().map_err(provider_error)?);
                            }
                        }
                        self.push(part, out)?;
                    }
                    (Kind::Thought, Delta::Opaque(o))
                        if o.kind == OpaqueKind::GeminiThoughtSignature =>
                    {
                        let same = d.extras.form_flag(D, SAME_PART);
                        let last = self
                            .chunk
                            .as_mut()
                            .and_then(|c| c.parts.last_mut())
                            .and_then(Value::as_object_mut);
                        match last {
                            Some(p) if same => {
                                p.insert("thoughtSignature".into(), Value::String(o.data.clone()));
                            }
                            _ => {
                                let part = json!({"text": "", "thought": true, "thoughtSignature": o.data});
                                self.push(part, out)?;
                            }
                        }
                    }
                    (Kind::Audio(media), Delta::Audio(piece)) => {
                        if let Some(data) = &piece.data {
                            let part = json!({"inlineData": {"mimeType": media, "data": data}});
                            self.push(part, out)?;
                        }
                    }
                    (Kind::Tool, Delta::ToolArguments(a)) => {
                        if let Some(t) = self.tools.get_mut(&d.index) {
                            t.2.push_str(a);
                        }
                    }
                    _ => {}
                }
            }
            StreamEvent::BlockStop(s) => {
                if let Some((id, name, args, extras)) = self.tools.remove(&s.index) {
                    let arguments = if args.trim().is_empty() {
                        RawJson::empty_object()
                    } else {
                        RawJson::from_string(args.clone()).unwrap_or_else(|_| {
                            RawJson::from_serialize(&json!({ "input": args }))
                                .unwrap_or_else(|_| RawJson::empty_object())
                        })
                    };
                    let mut call = kaeso_kpp::ToolCallBlock::new(id, name, arguments);
                    call.extras = extras;
                    let part = self.part_with(&Block::ToolCall(call))?;
                    self.push(part, out)?;
                }
            }
            // The app has this count already, from the chunk that brought it.
            StreamEvent::ResponseDelta(d) if d.extras.form_flag(D, SO_FAR) => {}
            StreamEvent::ResponseDelta(d) => {
                if let Some(stop) = &d.stop {
                    let stop = crate::cross::stop_told_by_blocks(stop, false, self.refused);
                    self.chunk().finish = Some(finish_reason(&stop, &d.extras));
                }
                if let Some(u) = &d.usage {
                    // Usage before the finish is a count so far that only a broken reply ends
                    // with, and a broken reply costs nothing.
                    let finished =
                        self.finished || self.chunk.as_ref().is_some_and(|c| c.finish.is_some());
                    let pricer = self.pricer.as_ref();
                    let usage = if finished {
                        crate::cost::priced(encode_usage(u), u, pricer, crate::cost::CAMEL)
                    } else {
                        crate::cost::unpriced(encode_usage(u), pricer, crate::cost::CAMEL)
                    };
                    self.chunk().usage = Some(usage);
                }
            }
            StreamEvent::ResponseStop(_) => {
                self.finish_chunk(out)?;
                self.done = true;
            }
            StreamEvent::Error(e) => {
                self.write_with_signature(out)?;
                let body = error_body(e, D);
                let data = serde_json::to_string(&body).map_err(provider_error)?;
                crate::sse::write_event(out, None, &data);
                self.done = true;
            }
            StreamEvent::Extra(item) if item.origin.is(D) => {
                self.write_with_signature(out)?;
                crate::sse::write_frame_extra(out, item.raw.as_raw()).map_err(provider_error)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn finish_chunk(&mut self, out: &mut Vec<u8>) -> Result<(), KppError> {
        if let Some(sig) = self.pending.take() {
            self.chunk()
                .parts
                .push(json!({"text": "", "thoughtSignature": sig}));
        }
        if !self.finished && self.chunk.as_ref().is_none_or(|c| c.finish.is_none()) {
            self.chunk().finish = Some("STOP".into());
        }
        self.write(out)
    }
}

impl StreamEncoder for Encoder {
    fn encode(&mut self, event: &StreamEvent) -> Result<Vec<u8>, KppError> {
        let mut out = Vec::new();
        if self.done {
            return Ok(out);
        }
        self.event(event, &mut out)?;
        self.pacer.pace(event, D, &mut out, KEEPALIVE_FRAME);
        Ok(out)
    }

    fn finish(&mut self) -> Result<Vec<u8>, KppError> {
        let mut out = Vec::new();
        if !self.done {
            self.finish_chunk(&mut out)?;
            self.done = true;
        }
        Ok(out)
    }

    fn keepalive(&mut self) -> Vec<u8> {
        if self.done {
            return Vec::new();
        }
        self.pacer.reset();
        KEEPALIVE_FRAME.to_vec()
    }
}

use std::collections::{BTreeMap, HashMap};

use kaeso_kpp::{
    Block, BlockDelta, BlockHeader, BlockStart, BlockStop, Citation, Delta, Extras, KppError,
    Opaque, OpaqueKind, Origin, RawItem, RawJson, ReasoningHeader, ResponseDelta, ResponseStart,
    ResponseStop, StreamEvent, SummaryDelta, ToolCallHeader, Usage,
};
use serde_json::Value;
use serde_json::value::RawValue;

use self::lifecycle::Lifecycle;
use super::{EVENT_KEY, Emitted, Engine, NEW_ITEM, NEW_PART, PART, SKIP, SSE_KEY};
use crate::codec::{EgressCtx, StreamDecoder, ToolNaming};
use crate::openai_responses::DIALECT;
use crate::openai_responses::namespaces::Namespaces;
use crate::openai_responses::node::{Node, entries_of, members_of};
use crate::openai_responses::overrides::{Key, Overrides, form_set_insert, string_key};
use crate::openai_responses::parts::{TextKind, decode_part};
use crate::openai_responses::response::{
    NATIVE, decode_object, decode_usage, failed_error, stop_for,
};
use crate::openai_responses::wire;
use crate::sse::{SseEvent, SseItem, SseParser};
use crate::wire::type_tag;

#[cfg(test)]
thread_local! {
    pub(crate) static FULL_PATH_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static FAST_DELTAS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Debug)]
struct Frame {
    event: Option<String>,
    ty: String,
    data: Box<RawValue>,
    value: Value,
    sse: Option<Value>,
}

impl Frame {
    fn int(&self, key: &str) -> Option<i64> {
        self.value.get(key).and_then(Value::as_i64)
    }

    fn str(&self, key: &str) -> Option<&str> {
        self.value.get(key).and_then(Value::as_str)
    }

    fn raw(&self, key: &str) -> Option<&RawValue> {
        entries_of(&self.data)?
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

// What a stream that becomes one reply says of it as a whole.
#[derive(Default)]
struct Whole {
    // By their `output_index`, `None` until the item is finished.
    items: BTreeMap<i64, Option<Box<RawValue>>>,
    response: Option<Box<RawValue>>,
    // As the last event counts it, so that a reply costs the same with and without a stream.
    usage: Option<Usage>,
}

impl Whole {
    fn read(&mut self, f: &Frame) {
        match (f.ty.as_str(), f.int("output_index")) {
            ("response.output_item.added" | "response.content_part.added", Some(at)) => {
                self.items.entry(at).or_default();
            }
            ("response.output_item.done", Some(at)) => {
                self.items.insert(at, f.raw("item").map(ToOwned::to_owned));
            }
            ("response.completed" | "response.incomplete", _) => {
                self.response = f.raw("response").map(ToOwned::to_owned);
            }
            _ => {}
        }
    }

    // The last event's response. A ChatGPT account's route leaves the output out of it, which is
    // then the items the stream finished; `None` when it didn't finish all it began.
    fn body(self) -> Option<Box<str>> {
        let response = self.response?;
        let has_output = entries_of(&response)?
            .iter()
            .any(|(k, items)| k == "output" && !is_empty_list(items));
        if has_output {
            return Some(response.into());
        }
        let items: Vec<Node> = self
            .items
            .into_values()
            .map(|item| item.map(|i| Node::raw_value(&i)))
            .collect::<Option<_>>()?;
        let mut response = Node::raw_value(&response);
        response.insert("output", Node::Arr(items));
        serde_json::to_string(&response).ok().map(Into::into)
    }
}

// Anything that isn't a list holds no items either.
fn is_empty_list(raw: &RawValue) -> bool {
    let items = raw.get().strip_prefix('[');
    items.is_none_or(|items| items.trim_start().starts_with(']'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ItemKind {
    Call,
    Reasoning,
    Unknown,
}

enum Action {
    Hold,
    Pre,
    Main(Vec<Lifecycle>),
    Unstreamed(Vec<Lifecycle>),
    Late(Vec<Lifecycle>, Lifecycle),
    HoldError(KppError),
    Broken(String),
    Other,
}

pub(crate) struct Decoder {
    parser: SseParser,
    origin: Origin,
    preserve_wire: bool,
    naming: ToolNaming,
    engine: Engine,
    pending: Vec<Frame>,
    held: Option<Frame>,
    next_block: u32,
    current_message: Option<i64>,
    items: HashMap<i64, (u32, ItemKind)>,
    parts: HashMap<(i64, i64), u32>,
    streamed: std::collections::HashSet<u32>,
    added_arguments: HashMap<u32, String>,
    with_parts: std::collections::HashSet<i64>,
    held_error: Option<(KppError, Frame)>,
    started: bool,
    terminated: bool,
    called: bool,
    inert: bool,
    whole: Option<Box<Whole>>,
}

impl Decoder {
    pub(crate) fn new(ctx: &EgressCtx) -> Decoder {
        Decoder {
            parser: SseParser::new(),
            origin: ctx.origin(DIALECT),
            preserve_wire: ctx.preserve_wire,
            naming: ctx.tool_naming(),
            engine: Engine::new(Vec::new(), 0, Namespaces::default()).without_sealing(),
            pending: Vec::new(),
            held: None,
            next_block: 0,
            current_message: None,
            items: HashMap::new(),
            parts: HashMap::new(),
            streamed: std::collections::HashSet::new(),
            added_arguments: HashMap::new(),
            with_parts: std::collections::HashSet::new(),
            held_error: None,
            started: false,
            terminated: false,
            called: false,
            inert: false,
            whole: ctx.gathered.then(Box::default),
        }
    }

    fn fail(&mut self, out: &mut Vec<StreamEvent>, err: KppError) {
        out.push(StreamEvent::Error(err.with_origin(self.origin.clone())));
        self.inert = true;
    }

    fn extra(
        &mut self,
        out: &mut Vec<StreamEvent>,
        raw: Result<RawJson, serde_json::Error>,
        seq: Option<i64>,
        is_event: bool,
    ) {
        match raw {
            Ok(raw) => out.push(StreamEvent::Extra(RawItem::new(self.origin.clone(), raw))),
            Err(e) => {
                let err = KppError::provider(format!(
                    "Kaeso could not keep a stream event it does not know: {e}."
                ));
                self.fail(out, err);
                return;
            }
        }
        if is_event {
            self.engine.saw_sequence(seq);
        }
    }

    fn frame_extra(&mut self, out: &mut Vec<StreamEvent>, f: &Frame) {
        let mut ev = SseEvent::new(f.event.as_deref(), f.data.get());
        if let Some(sse) = &f.sse {
            crate::sse::set_framing(&mut ev, sse);
        }
        let seq = f.int("sequence_number");
        self.extra(out, crate::sse::frame_extra(&ev), seq, true);
    }

    fn flush_pending(&mut self, out: &mut Vec<StreamEvent>) {
        for f in std::mem::take(&mut self.pending) {
            self.frame_extra(out, &f);
        }
    }

    fn release_held(&mut self, out: &mut Vec<StreamEvent>) {
        if let Some(created) = self.held.take() {
            self.finish_start(created, None, out);
        }
    }

    fn release(&mut self, out: &mut Vec<StreamEvent>) {
        if let Some((err, frame)) = self.held_error.take() {
            self.run(err.into(), vec![frame], out);
            self.inert = true;
            return;
        }
        self.release_held(out);
        self.flush_pending(out);
    }

    // Fast path for cross-dialect streams (`!preserve_wire`): hot delta and stop events skip
    // `Box<RawValue>`, `serde_json::Value`, `Engine`, and `Overrides::diff` while emitting the
    // exact same KPP events.
    fn try_fast_event(&mut self, data: &str, out: &mut Vec<StreamEvent>) -> bool {
        #[derive(serde::Deserialize)]
        struct FastEvent<'a> {
            #[serde(default, rename = "type")]
            ty: Option<&'a str>,
            #[serde(default)]
            output_index: Option<i64>,
            #[serde(default)]
            content_index: Option<i64>,
            #[serde(default)]
            summary_index: Option<i64>,
            #[serde(default, borrow)]
            delta: Option<std::borrow::Cow<'a, str>>,
        }

        let Ok(f) = serde_json::from_str::<FastEvent<'_>>(data) else {
            return false;
        };
        let mut emit_delta = |index: u32, delta: Delta| {
            let mut ev = BlockDelta::new(index, delta);
            ev.extras.origin = Some(self.origin.clone());
            out.push(StreamEvent::BlockDelta(ev));
        };
        match f.ty {
            Some("response.output_text.delta") => {
                let (Some(index), Some(text)) =
                    (self.part(f.output_index, f.content_index), f.delta)
                else {
                    return false;
                };
                self.streamed.insert(index);
                emit_delta(index, Delta::Text(text.into_owned()));
                true
            }
            Some("response.refusal.delta") => {
                let (Some(index), Some(text)) =
                    (self.part(f.output_index, f.content_index), f.delta)
                else {
                    return false;
                };
                self.streamed.insert(index);
                emit_delta(index, Delta::Refusal(text.into_owned()));
                true
            }
            Some("response.function_call_arguments.delta") => {
                let (Some((index, ItemKind::Call)), Some(text)) = (
                    f.output_index.and_then(|oi| self.items.get(&oi)).copied(),
                    f.delta,
                ) else {
                    return false;
                };
                self.streamed.insert(index);
                emit_delta(index, Delta::ToolArguments(text.into_owned()));
                true
            }
            Some("response.reasoning_text.delta" | "response.reasoning.delta") => {
                let (Some((index, ItemKind::Reasoning)), Some(text)) = (
                    f.output_index.and_then(|oi| self.items.get(&oi)).copied(),
                    f.delta,
                ) else {
                    return false;
                };
                emit_delta(index, Delta::ReasoningText(text.into_owned()));
                true
            }
            Some(
                "response.reasoning_summary_text.delta" | "response.reasoning_summary_part.added",
            ) => {
                let si = f.summary_index.and_then(|s| u32::try_from(s).ok());
                let Some((index, ItemKind::Reasoning)) =
                    f.output_index.and_then(|oi| self.items.get(&oi)).copied()
                else {
                    return false;
                };
                let Some(si) = si else {
                    return false;
                };
                let text = if f.ty == Some("response.reasoning_summary_part.added") {
                    String::new()
                } else if let Some(t) = f.delta {
                    t.into_owned()
                } else {
                    return false;
                };
                emit_delta(index, Delta::ReasoningSummary(SummaryDelta::new(si, text)));
                true
            }
            Some(
                "response.in_progress"
                | "response.reasoning_summary_text.done"
                | "response.reasoning_summary_part.done"
                | "response.reasoning_text.done"
                | "response.reasoning.done",
            ) => true,
            Some("response.output_text.done" | "response.refusal.done") => self
                .part(f.output_index, f.content_index)
                .is_some_and(|index| self.streamed.contains(&index)),
            Some("response.content_part.done") => {
                if let (Some(oi), Some(ci)) = (f.output_index, f.content_index)
                    && let Some(index) = self.parts.remove(&(oi, ci))
                {
                    let mut stop = BlockStop::new(index);
                    stop.extras.origin = Some(self.origin.clone());
                    out.push(StreamEvent::BlockStop(stop));
                    return true;
                }
                f.output_index
                    .and_then(|oi| self.items.get(&oi))
                    .is_some_and(|(_, kind)| *kind == ItemKind::Reasoning)
            }
            _ => false,
        }
    }

    // Fast path for a text or tool argument delta of a stream whose wire form is kept
    // (`preserve_wire`): the event `run` makes of it, with what the diff against the engine's
    // canonical event records, read from the event's members alone. Anything else, or anything
    // the members can't settle, takes the full path.
    fn try_logged_delta(&mut self, e: &SseEvent, out: &mut Vec<StreamEvent>) -> bool {
        const TEXT: &str = "response.output_text.delta";
        const ARGUMENTS: &str = "response.function_call_arguments.delta";
        #[cfg(test)]
        if FULL_PATH_ONLY.with(std::cell::Cell::get) {
            return false;
        }
        let ty = match e.event.as_deref() {
            Some(t @ (TEXT | ARGUMENTS)) => t,
            _ => return false,
        };
        if crate::sse::framing(e).is_some() {
            return false;
        }
        let Ok(d) = serde_json::from_str::<super::delta_event::DeltaEvent<'_>>(&e.data) else {
            return false;
        };
        if d.ty != ty {
            return false;
        }
        let (index, canon) = if ty == TEXT {
            let Some(index) = self.part(Some(d.output_index), d.content_index) else {
                return false;
            };
            let Some((item_id, oi, ci, seq)) = self.engine.text_delta(index) else {
                return false;
            };
            // `run` pairs a frame with the engine's event only under the engine's own numbering
            // (`matches`); a provider numbering differently is skipped and kept whole there.
            if d.output_index != i64::from(oi) || d.content_index != Some(i64::from(ci)) {
                return false;
            }
            (index, (item_id.to_owned(), oi, Some(ci), seq))
        } else {
            let Some(&(index, ItemKind::Call)) = self.items.get(&d.output_index) else {
                return false;
            };
            let Some((item_id, oi, seq)) = self.engine.arguments_delta(index) else {
                return false;
            };
            if d.output_index != i64::from(oi) {
                return false;
            }
            (index, (item_id.to_owned(), oi, None, seq))
        };
        let (item_id, oi, ci, seq) = canon;
        let Some(entries) = crate::scan::members(&e.data) else {
            return false;
        };
        let number = |actual: &str, canon: Value| match serde_json::from_str::<Value>(actual) {
            Ok(a) if a == canon => Key::Same,
            _ => Key::Differs(canon),
        };
        let Some(mut overrides) = Overrides::by_members(&entries, &[], |k, v| match (k, ci) {
            ("type", _) => string_key(v, ty),
            ("item_id", _) => string_key(v, &item_id),
            ("output_index", _) => number(v, Value::from(u64::from(oi))),
            ("content_index", Some(ci)) => number(v, Value::from(u64::from(ci))),
            ("delta", _) => string_key(v, &d.delta),
            ("logprobs", Some(_)) if crate::scan::elements(v).is_some_and(|l| l.is_empty()) => {
                Key::Same
            }
            ("logprobs", Some(_)) => Key::Differs(Value::Array(Vec::new())),
            ("sequence_number", _) => number(v, Value::from(seq)),
            _ => Key::Extra,
        }) else {
            return false;
        };
        // The members the engine writes and the provider left out, in the engine's order, as
        // the comparison records them.
        let canonical = [
            ("item_id", Some(Value::String(item_id.clone()))),
            ("content_index", ci.map(|ci| Value::from(u64::from(ci)))),
            ("logprobs", ci.map(|_| Value::Array(Vec::new()))),
            ("sequence_number", Some(Value::from(seq))),
        ];
        for (key, canon) in canonical {
            if let Some(canon) = canon
                && !entries.iter().any(|(k, _)| k == key)
            {
                overrides = overrides.unset(key, canon);
            }
        }
        let mut extras = Extras::new(self.origin.clone());
        overrides.record(&mut extras, "");
        let sequence = sequence_of(Some(&entries));
        let delta = if ty == TEXT {
            let logprobs = entries
                .iter()
                .find(|(k, _)| k == "logprobs")
                .and_then(|(_, v)| serde_json::from_str::<Vec<&RawValue>>(v).ok())
                .map(|l| l.into_iter().map(Node::raw_value).collect())
                .unwrap_or_default();
            self.engine
                .wrote_text_delta(index, &d.delta, logprobs, sequence);
            Delta::Text(d.delta.into_owned())
        } else {
            self.engine.wrote_arguments_delta(index, &d.delta, sequence);
            Delta::ToolArguments(d.delta.into_owned())
        };
        self.streamed.insert(index);
        let mut ev = BlockDelta::new(index, delta);
        ev.extras = extras;
        out.push(StreamEvent::BlockDelta(ev));
        #[cfg(test)]
        FAST_DELTAS.with(|n| n.set(n.get() + 1));
        true
    }

    fn sse_item(&mut self, item: SseItem, out: &mut Vec<StreamEvent>) {
        match item {
            SseItem::Comment(c) => {
                self.release_held(out);
                self.flush_pending(out);
                self.extra(out, crate::sse::comment_extra(&c), None, false);
            }
            SseItem::Event(e) => {
                if !self.preserve_wire
                    && self.held.is_none()
                    && self.held_error.is_none()
                    && self.started
                    && e.has_data
                    && self.try_fast_event(&e.data, out)
                {
                    return;
                }
                if self.preserve_wire
                    && self.held.is_none()
                    && self.held_error.is_none()
                    && self.pending.is_empty()
                    && self.started
                    && e.has_data
                    && self.try_logged_delta(&e, out)
                {
                    return;
                }
                let sse = crate::sse::framing(&e);
                let data: Option<Box<RawValue>> = if e.has_data {
                    serde_json::from_str(&e.data).ok()
                } else {
                    None
                };
                let value: Option<Value> = data
                    .as_ref()
                    .and_then(|d| serde_json::from_str(d.get()).ok());
                let ty = value
                    .as_ref()
                    .and_then(|v| v.get("type"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                match (data, value, ty) {
                    (Some(data), Some(value), Some(ty)) => {
                        self.frame(
                            Frame {
                                event: e.event,
                                ty,
                                data,
                                value,
                                sse,
                            },
                            out,
                        );
                    }
                    (data, value, _) => {
                        if e.has_data && data.is_none() && !e.data.trim().is_empty() {
                            let err = KppError::provider(format!(
                                "The provider sent a stream event that is not valid JSON: {}",
                                crate::wire::Short(&e.data, 200)
                            ));
                            self.fail(out, err);
                            return;
                        }
                        self.release_held(out);
                        self.flush_pending(out);
                        let seq = value
                            .as_ref()
                            .and_then(|v| v.get("sequence_number"))
                            .and_then(Value::as_i64);
                        self.extra(out, crate::sse::frame_extra(&e), seq, true);
                    }
                }
            }
        }
    }

    fn frame(&mut self, f: Frame, out: &mut Vec<StreamEvent>) {
        if let Some(whole) = self.whole.as_mut() {
            whole.read(&f);
        }
        if let Some((err, first)) = self.held_error.take() {
            let mut frames = vec![first];
            let mut err = err;
            if f.ty == "response.failed" {
                if let Some(Value::Object(_)) = &err.raw {
                    let first_raw = err.raw.take().unwrap_or(Value::Null);
                    err.raw = Some(Value::Array(vec![first_raw, f.value.clone()]));
                }
                frames.push(f);
            }
            self.run(err.into(), frames, out);
            self.inert = true;
            return;
        }
        if let Some(created) = self.held.take() {
            if f.ty == "response.in_progress" && self.pending.is_empty() {
                self.finish_start(created, Some(f), out);
                return;
            }
            self.finish_start(created, None, out);
        }
        match self.classify(&f) {
            Action::Hold => {
                self.flush_pending(out);
                self.held = Some(f);
            }
            Action::HoldError(err) => {
                self.flush_pending(out);
                self.held_error = Some((err, f));
            }
            Action::Pre => {
                if self.preserve_wire {
                    self.pending.push(f);
                }
            }
            Action::Unstreamed(events) => {
                if !self.started
                    && let Err(e) = self.synthesize_start(out)
                {
                    self.flush_pending(out);
                    self.fail(out, e);
                    return;
                }
                self.flush_pending(out);
                for event in events {
                    self.run(event, Vec::new(), out);
                }
                if self.preserve_wire {
                    self.pending.push(f);
                }
            }
            Action::Main(mut events) => {
                let Some(last) = events.pop() else {
                    self.flush_pending(out);
                    self.frame_extra(out, &f);
                    return;
                };
                if !self.started
                    && !last.is_error()
                    && let Err(e) = self.synthesize_start(out)
                {
                    self.flush_pending(out);
                    self.fail(out, e);
                    return;
                }
                for ev in events {
                    if self.preserve_wire
                        && let Err(e) = self
                            .engine
                            .step(ev.event(), &mut |_, n, _| Ok(Emitted::Skipped(n)))
                    {
                        self.flush_pending(out);
                        self.fail(out, e);
                        return;
                    }
                    out.push(ev.into_event());
                }
                self.lifecycle(last, f, out);
                if self.terminated {
                    self.inert = true;
                }
            }
            Action::Late(unstreamed, last) => {
                for event in unstreamed {
                    self.run(event, Vec::new(), out);
                }
                self.lifecycle(last, f, out);
            }
            Action::Broken(message) => {
                self.flush_pending(out);
                self.fail(out, KppError::provider(message));
            }
            Action::Other => {
                self.flush_pending(out);
                self.frame_extra(out, &f);
            }
        }
    }

    fn synthesize_start(&mut self, out: &mut Vec<StreamEvent>) -> Result<(), KppError> {
        let mut start = ResponseStart::new("", "");
        start.extras = Extras::new(self.origin.clone())
            .with_form(NATIVE, true.into())
            .with_form(SKIP, serde_json::json!(["", "@in_progress"]));
        let event = StreamEvent::ResponseStart(start);
        if self.preserve_wire {
            self.engine
                .step(&event, &mut |_, n, _| Ok(Emitted::Skipped(n)))?;
        }
        self.started = true;
        out.push(event);
        Ok(())
    }

    fn finish_start(
        &mut self,
        created: Frame,
        in_progress: Option<Frame>,
        out: &mut Vec<StreamEvent>,
    ) {
        let Some(resp) = created.raw("response") else {
            self.frame_extra(out, &created);
            if let Some(f) = in_progress {
                self.frame_extra(out, &f);
            }
            return;
        };
        let Ok(w) = serde_json::from_str::<wire::ResponseObject>(resp.get()) else {
            self.frame_extra(out, &created);
            if let Some(f) = in_progress {
                self.frame_extra(out, &f);
            }
            return;
        };
        let mut start = ResponseStart::new(w.id, w.model);
        match w.usage.map(|u| decode_usage(u, &self.origin)) {
            Some(Err(e)) => {
                self.fail(out, e);
                return;
            }
            usage => start.usage = usage.and_then(Result::ok),
        }
        start.extras = Extras::new(self.origin.clone()).with_form(NATIVE, true.into());
        let mut frames = vec![created];
        frames.extend(in_progress);
        self.run(start.into(), frames, out);
    }

    fn unstreamed_parts(&mut self, item: &RawValue) -> Vec<Lifecycle> {
        let Some(content) = members_of(item)
            .and_then(|entries| entries.into_iter().find(|(k, _)| k == "content"))
            .and_then(|(_, v)| serde_json::from_str::<Vec<&RawValue>>(v).ok())
        else {
            return Vec::new();
        };
        let mut events = Vec::new();
        for part in content {
            let index = self.next_index();
            let (header, deltas) = match decode_part(part, TextKind::Output, &self.origin) {
                Block::Text(t) => {
                    let mut deltas = vec![Delta::Text(t.text)];
                    deltas.extend(t.citations.into_iter().map(Delta::Citation));
                    (BlockHeader::Text, deltas)
                }
                Block::Refusal(r) => (BlockHeader::Refusal, vec![Delta::Refusal(r.text)]),
                _ => {
                    let raw = RawItem::new(self.origin.clone(), RawJson::from(part));
                    let mut start = BlockStart::new(index, BlockHeader::Unknown(raw));
                    start.extras = Extras::new(self.origin.clone()).with_form(PART, true.into());
                    events.push(start.into());
                    events.push(BlockStop::new(index).into());
                    continue;
                }
            };
            events.push(BlockStart::new(index, header).into());
            events.extend(deltas.into_iter().map(|d| BlockDelta::new(index, d).into()));
            events.push(BlockStop::new(index).into());
        }
        events
    }

    fn unstreamed_arguments(&mut self, index: u32, item: &RawValue) -> Option<String> {
        let added = self.added_arguments.remove(&index);
        if self.streamed.contains(&index) {
            return None;
        }
        let done = serde_json::from_str::<wire::FunctionCallItem>(item.get())
            .ok()
            .map(|c| c.arguments)
            .filter(|a| !a.is_empty());
        done.or(added)
    }

    fn next_index(&mut self) -> u32 {
        let i = self.next_block;
        self.next_block = self.next_block.saturating_add(1);
        i
    }

    fn classify(&mut self, f: &Frame) -> Action {
        let oi = f.int("output_index");
        let ci = f.int("content_index");
        let delta = || f.str("delta").map(str::to_owned);
        let block_delta = |index: u32, d: Delta| Lifecycle::from(BlockDelta::new(index, d));
        match f.ty.as_str() {
            "response.created" if !self.started => Action::Hold,
            "response.output_item.added" => {
                let (Some(oi), Some(item)) = (oi, f.raw("item")) else {
                    return self.broken(f);
                };
                let mut arguments = String::new();
                let header = match type_tag(item).ok().flatten().as_deref() {
                    Some("message") => return Action::Pre,
                    Some("function_call") => {
                        let Ok(c) = serde_json::from_str::<wire::FunctionCallItem>(item.get())
                        else {
                            return self.broken(f);
                        };
                        arguments = c.arguments;
                        (
                            BlockHeader::ToolCall(ToolCallHeader::new(c.call_id, c.name)),
                            ItemKind::Call,
                        )
                    }
                    Some("reasoning") => {
                        let mut h = ReasoningHeader::new(self.origin.clone());
                        if let Some(id) = serde_json::from_str::<Value>(item.get())
                            .ok()
                            .and_then(|v| v.get("id").and_then(Value::as_str).map(str::to_owned))
                        {
                            h.opaque.push(Opaque::new(
                                self.origin.clone(),
                                OpaqueKind::OpenAiReasoningItemId,
                                id,
                            ));
                        }
                        (BlockHeader::Reasoning(h), ItemKind::Reasoning)
                    }
                    _ => (
                        BlockHeader::Unknown(RawItem::new(
                            self.origin.clone(),
                            RawJson::from(item),
                        )),
                        ItemKind::Unknown,
                    ),
                };
                let index = self.next_index();
                if !arguments.is_empty() {
                    self.added_arguments.insert(index, arguments);
                }
                self.called |= header.1 == ItemKind::Call;
                self.items.insert(oi, (index, header.1));
                let mut start = BlockStart::new(index, header.0);
                start.extras = Extras::new(self.origin.clone());
                Action::Main(vec![start.into()])
            }
            "response.content_part.added" => {
                let (Some(oi), Some(ci), Some(part)) = (oi, ci, f.raw("part")) else {
                    return self.broken(f);
                };
                if let Some((index, ItemKind::Reasoning)) = self.items.get(&oi).copied() {
                    let mut d = BlockDelta::new(index, Delta::ReasoningText(String::new()));
                    d.extras = Extras::new(self.origin.clone()).with_form(NEW_PART, true.into());
                    return Action::Main(vec![d.into()]);
                }
                if self.items.contains_key(&oi) {
                    return self.broken(f);
                }
                self.with_parts.insert(oi);
                let mut extras = Extras::new(self.origin.clone());
                let header = match type_tag(part).ok().flatten().as_deref() {
                    Some("output_text") => BlockHeader::Text,
                    Some("refusal") => BlockHeader::Refusal,
                    _ => {
                        extras.form.insert(PART.to_owned(), true.into());
                        BlockHeader::Unknown(RawItem::new(self.origin.clone(), RawJson::from(part)))
                    }
                };
                if self.engine.message_open() && self.current_message != Some(oi) {
                    extras.form.insert(NEW_ITEM.to_owned(), true.into());
                }
                self.current_message = Some(oi);
                let index = self.next_index();
                self.parts.insert((oi, ci), index);
                let mut start = BlockStart::new(index, header);
                start.extras = extras;
                Action::Main(vec![start.into()])
            }
            "response.output_text.delta" | "response.refusal.delta" => {
                let (Some(index), Some(text)) = (self.part(oi, ci), delta()) else {
                    return self.broken(f);
                };
                let d = if f.ty == "response.output_text.delta" {
                    Delta::Text(text)
                } else {
                    Delta::Refusal(text)
                };
                self.streamed.insert(index);
                Action::Main(vec![block_delta(index, d)])
            }
            "response.output_text.annotation.added" => {
                let (Some(index), Some(a)) = (self.part(oi, ci), f.raw("annotation")) else {
                    return self.broken(f);
                };
                let c = Citation::new(self.origin.clone(), RawJson::from(a));
                Action::Main(vec![block_delta(index, Delta::Citation(c))])
            }
            "response.output_text.done" | "response.refusal.done" => {
                let key = if f.ty == "response.output_text.done" {
                    "text"
                } else {
                    "refusal"
                };
                match (self.part(oi, ci), f.str(key)) {
                    (Some(index), Some(text))
                        if !text.is_empty() && !self.streamed.contains(&index) =>
                    {
                        self.streamed.insert(index);
                        let d = if key == "text" {
                            Delta::Text(text.to_owned())
                        } else {
                            Delta::Refusal(text.to_owned())
                        };
                        Action::Main(vec![block_delta(index, d)])
                    }
                    _ => Action::Pre,
                }
            }
            "response.function_call_arguments.done" => {
                match (oi.and_then(|oi| self.items.get(&oi)), f.str("arguments")) {
                    (Some((index, ItemKind::Call)), Some(args))
                        if !args.is_empty() && !self.streamed.contains(index) =>
                    {
                        let index = *index;
                        self.streamed.insert(index);
                        Action::Main(vec![block_delta(
                            index,
                            Delta::ToolArguments(args.to_owned()),
                        )])
                    }
                    _ => Action::Pre,
                }
            }
            "response.reasoning_summary_text.done"
            | "response.reasoning_summary_part.done"
            | "response.reasoning_text.done"
            | "response.reasoning.done" => Action::Pre,
            "response.content_part.done" => {
                if let (Some(oi), Some(ci)) = (oi, ci)
                    && let Some(index) = self.parts.remove(&(oi, ci))
                {
                    return Action::Main(vec![BlockStop::new(index).into()]);
                }
                match oi.and_then(|oi| self.items.get(&oi)) {
                    Some((_, ItemKind::Reasoning)) => Action::Pre,
                    _ => self.broken(f),
                }
            }
            "response.function_call_arguments.delta" => {
                match (oi.and_then(|oi| self.items.get(&oi)), delta()) {
                    (Some((index, ItemKind::Call)), Some(t)) => {
                        let index = *index;
                        self.streamed.insert(index);
                        Action::Main(vec![block_delta(index, Delta::ToolArguments(t))])
                    }
                    _ => self.broken(f),
                }
            }
            "response.reasoning_summary_part.added" | "response.reasoning_summary_text.delta" => {
                let si = f.int("summary_index").and_then(|s| u32::try_from(s).ok());
                let text = if f.ty.ends_with("part.added") {
                    Some(String::new())
                } else {
                    delta()
                };
                match (oi.and_then(|oi| self.items.get(&oi)), si, text) {
                    (Some((index, ItemKind::Reasoning)), Some(si), Some(t)) => {
                        Action::Main(vec![block_delta(
                            *index,
                            Delta::ReasoningSummary(SummaryDelta::new(si, t)),
                        )])
                    }
                    _ => self.broken(f),
                }
            }
            // Vercel AI Gateway names the reasoning text events `response.reasoning.*`.
            "response.reasoning_text.delta" | "response.reasoning.delta" => {
                match (oi.and_then(|oi| self.items.get(&oi)), delta()) {
                    (Some((index, ItemKind::Reasoning)), Some(t)) => {
                        Action::Main(vec![block_delta(*index, Delta::ReasoningText(t))])
                    }
                    _ => self.broken(f),
                }
            }
            "response.output_item.done" => {
                let (Some(oi), Some(item)) = (oi, f.raw("item")) else {
                    return self.broken(f);
                };
                if type_tag(item).ok().flatten().as_deref() == Some("message") {
                    if self.current_message == Some(oi) {
                        self.current_message = None;
                    }
                    if !self.with_parts.contains(&oi) {
                        let events = self.unstreamed_parts(item);
                        if !events.is_empty() {
                            return Action::Unstreamed(events);
                        }
                    }
                    return Action::Pre;
                }
                let Some((index, kind)) = self.items.remove(&oi) else {
                    return self.broken(f);
                };
                let mut events = Vec::new();
                match kind {
                    ItemKind::Reasoning => {
                        if let Some(enc) =
                            serde_json::from_str::<Value>(item.get())
                                .ok()
                                .and_then(|v| {
                                    v.get("encrypted_content")
                                        .and_then(Value::as_str)
                                        .map(str::to_owned)
                                })
                        {
                            let o = Opaque::new(
                                self.origin.clone(),
                                OpaqueKind::OpenAiEncryptedReasoning,
                                enc,
                            );
                            events.push(block_delta(index, Delta::Opaque(o)));
                        }
                    }
                    ItemKind::Unknown => {
                        let raw = RawItem::new(self.origin.clone(), RawJson::from(item));
                        events.push(block_delta(index, Delta::Unknown(raw)));
                    }
                    ItemKind::Call => {
                        if let Some(arguments) = self.unstreamed_arguments(index, item) {
                            self.streamed.insert(index);
                            let late = vec![block_delta(index, Delta::ToolArguments(arguments))];
                            return Action::Late(late, BlockStop::new(index).into());
                        }
                    }
                }
                events.push(BlockStop::new(index).into());
                Action::Main(events)
            }
            "response.completed" | "response.incomplete" => {
                let Some(w) = f
                    .raw("response")
                    .and_then(|r| serde_json::from_str::<wire::ResponseObject>(r.get()).ok())
                else {
                    return self.broken(f);
                };
                let has_calls = self.called
                    || w.output
                        .iter()
                        .flatten()
                        .any(|i| type_tag(*i).ok().flatten().as_deref() == Some("function_call"));
                let stop = stop_for(
                    w.status.as_deref(),
                    w.incomplete_details
                        .as_ref()
                        .and_then(|d| d.reason.as_deref()),
                    has_calls,
                );
                let mut usage = match w.usage.map(|u| decode_usage(u, &self.origin)) {
                    Some(Err(e)) => return Action::Broken(e.message),
                    usage => usage.and_then(Result::ok),
                };
                let searches = crate::web_search::billed_searches(
                    w.output.iter().flatten().copied(),
                    &self.origin,
                );
                if let Some(u) = usage.as_mut() {
                    if searches > 0 {
                        u.web_searches = Some(searches);
                    }
                    crate::cost::note_tier(u, w.service_tier.map(RawValue::get));
                }
                if let Some(whole) = self.whole.as_mut() {
                    whole.usage.clone_from(&usage);
                }
                let mut d = ResponseDelta::new(Some(stop), usage);
                d.extras = Extras::new(self.origin.clone());
                let mut s = ResponseStop::new();
                s.extras = Extras::new(self.origin.clone());
                Action::Main(vec![d.into(), s.into()])
            }
            "response.failed" => {
                let Some(w) = f
                    .raw("response")
                    .and_then(|r| serde_json::from_str::<wire::ResponseObject>(r.get()).ok())
                else {
                    return self.broken(f);
                };
                Action::Main(vec![Lifecycle::from(failed_error(
                    &w,
                    f.value.clone(),
                    &self.origin,
                ))])
            }
            "error" => {
                let fields = match f.value.get("error") {
                    Some(nested @ Value::Object(_)) => nested,
                    _ => &f.value,
                };
                let field = |key: &str| fields.get(key).and_then(Value::as_str);
                let kind = crate::openai_responses::error::kind_for(
                    None,
                    field("type").filter(|t| *t != "error"),
                    field("code"),
                );
                let message = field("message")
                    .filter(|m| !m.is_empty())
                    .unwrap_or("The provider reported an error in the middle of the stream.");
                let mut err = KppError::new(kind, message)
                    .with_origin(self.origin.clone())
                    .with_raw(f.value.clone());
                if let Some(p) = field("param") {
                    err = err.with_param(p);
                }
                Action::HoldError(err)
            }
            _ => Action::Other,
        }
    }

    fn broken(&self, f: &Frame) -> Action {
        Action::Broken(format!(
            "The provider sent a `{}` event that refers to an output item or part it never announced, or lacks required fields.",
            f.ty
        ))
    }

    fn part(&self, oi: Option<i64>, ci: Option<i64>) -> Option<u32> {
        self.parts.get(&(oi?, ci?)).copied()
    }

    fn lifecycle(&mut self, event: Lifecycle, main: Frame, out: &mut Vec<StreamEvent>) {
        if !self.preserve_wire {
            self.run(event, Vec::new(), out);
            return;
        }
        if !self.pending.is_empty() {
            let queue: Vec<&Frame> = self.pending.iter().chain(std::iter::once(&main)).collect();
            let mut shadow = self.engine.clone();
            let mut qi = 0;
            let ok = shadow
                .step(event.event(), &mut |_, canon, _| match queue
                    .get(qi)
                    .filter(|f| matches(&canon, f))
                {
                    Some(f) => {
                        qi += 1;
                        let written = Node::raw_value(&f.data);
                        let sequence = written.get_i64("sequence_number");
                        Ok(Emitted::Written(written, sequence))
                    }
                    None => Ok(Emitted::Skipped(canon)),
                })
                .is_ok()
                && qi == queue.len();
            if !ok {
                self.flush_pending(out);
            }
        }
        let mut frames = std::mem::take(&mut self.pending);
        frames.push(main);
        self.run(event, frames, out);
    }

    fn run(&mut self, mut event: Lifecycle, frames: Vec<Frame>, out: &mut Vec<StreamEvent>) {
        if !self.preserve_wire {
            match event.event() {
                StreamEvent::ResponseStart(_) => self.started = true,
                StreamEvent::ResponseStop(_) | StreamEvent::Error(_) => self.terminated = true,
                _ => {}
            }
            if let Some(extras) = event.extras_mut()
                && extras.origin.is_none()
            {
                extras.origin = Some(self.origin.clone());
            }
            if let Some(b) = event.block_start_mut()
                && let BlockHeader::ToolCall(h) = &mut b.block
            {
                h.id = self.naming.original_id(&h.id).to_owned();
                h.name = self.naming.original_name(&h.name).to_owned();
            }
            out.push(event.into_event());
            return;
        }
        let mut rec = Extras::new(self.origin.clone());
        let mut skips: Vec<String> = Vec::new();
        let mut qi = 0;
        let result =
            self.engine.step(
                event.event(),
                &mut |scope, mut canon, seq| match frames.get(qi) {
                    Some(f) if matches(&canon, f) => {
                        qi += 1;
                        if !canon.has("sequence_number") {
                            canon.insert("sequence_number", Node::Val(Value::from(seq)));
                        }
                        let entries = members_of(&f.data);
                        let sequence = sequence_of(entries.as_deref());
                        Overrides::diff_entries(&canon, f.data.get(), entries, &[])
                            .record(&mut rec, scope);
                        if f.event.as_deref() != Some(f.ty.as_str()) {
                            let key = if scope.is_empty() {
                                EVENT_KEY.to_owned()
                            } else {
                                format!("{scope}.{EVENT_KEY}")
                            };
                            let name = f.event.clone().map_or(Value::Null, Value::String);
                            form_set_insert(&mut rec, key, name);
                        }
                        if let Some(sse) = &f.sse {
                            let key = if scope.is_empty() {
                                SSE_KEY.to_owned()
                            } else {
                                format!("{scope}.{SSE_KEY}")
                            };
                            form_set_insert(&mut rec, key, sse.clone());
                        }
                        Ok(Emitted::Written(Node::raw_value(&f.data), sequence))
                    }
                    _ => {
                        skips.push(scope.to_owned());
                        Ok(Emitted::Skipped(canon))
                    }
                },
            );
        if result.is_err() {
            for f in &frames {
                self.frame_extra(out, f);
            }
            return;
        }
        self.started = self.engine.started();
        self.terminated = self.engine.terminated();
        if let Some(extras) = event.extras_mut() {
            for (k, v) in rec.fields {
                extras.fields.insert(k, v);
            }
            for (k, v) in rec.form {
                extras.form.insert(k, v);
            }
            if !skips.is_empty() {
                extras.form.insert(
                    SKIP.to_owned(),
                    Value::Array(skips.into_iter().map(Value::String).collect()),
                );
            }
            if extras.origin.is_none() {
                extras.origin = Some(self.origin.clone());
            }
        }
        if let Some(b) = event.block_start_mut()
            && let BlockHeader::ToolCall(h) = &mut b.block
        {
            h.id = self.naming.original_id(&h.id).to_owned();
            h.name = self.naming.original_name(&h.name).to_owned();
        }
        out.push(event.into_event());
        for f in frames.iter().skip(qi) {
            self.frame_extra(out, f);
        }
    }
}

// `sequence_number` from a frame's entries, as `Node::get_i64` reads it from the raw frame:
// none for a frame whose entries can't be read one by one.
fn sequence_of(entries: Option<&[(std::borrow::Cow<'_, str>, &str)]>) -> Option<i64> {
    entries?
        .iter()
        .find(|(k, _)| k == "sequence_number")
        .and_then(|(_, v)| v.parse::<Value>().ok())
        .and_then(|v| v.as_i64())
}

fn matches(canon: &Node, f: &Frame) -> bool {
    let same_type = match canon {
        Node::Obj(entries) => match entries.get("type") {
            Some(Node::Val(Value::String(ty))) => *ty == f.ty,
            _ => canon.get_str("type").as_deref() == Some(f.ty.as_str()),
        },
        _ => canon.get_str("type").as_deref() == Some(f.ty.as_str()),
    };
    if !same_type {
        return false;
    }
    ["output_index", "content_index", "summary_index"]
        .iter()
        .all(|k| match (canon.get_i64(k), f.int(k)) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        })
}

impl StreamDecoder for Decoder {
    fn whole(&mut self) -> Option<kaeso_kpp::Response> {
        let mut whole = self.whole.take()?;
        let usage = whole.usage.take();
        let mut reply = decode_object(whole.body()?.as_bytes(), &self.origin).ok()?;
        reply.usage = usage.unwrap_or_default();
        for b in &mut reply.blocks {
            if let Block::ToolCall(c) = b {
                c.id = self.naming.original_id(&c.id).to_owned();
                c.name = self.naming.original_name(&c.name).to_owned();
            }
        }
        Some(reply)
    }

    fn feed(&mut self, bytes: &[u8]) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if self.inert {
            return out;
        }
        let mut items = Vec::new();
        let result = self.parser.feed_into(bytes, &mut items);
        for item in items {
            if self.inert {
                break;
            }
            self.sse_item(item, &mut out);
        }
        if let Err(e) = result
            && !self.inert
        {
            self.fail(&mut out, e.into());
        }
        out
    }

    fn finish(&mut self) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if self.inert {
            return out;
        }
        match self.parser.finish() {
            Ok(items) => {
                for item in items {
                    if self.inert {
                        break;
                    }
                    self.sse_item(item, &mut out);
                }
            }
            Err(e) => {
                self.release_held(&mut out);
                self.flush_pending(&mut out);
                self.fail(&mut out, e.into());
                return out;
            }
        }
        if !self.inert {
            self.release(&mut out);
        }
        let open = if self.preserve_wire {
            self.engine.open()
        } else {
            self.started && !self.terminated
        };
        if !self.inert && open {
            self.fail(
                &mut out,
                KppError::provider("The provider's stream ended before the response was complete."),
            );
        }
        self.inert = true;
        out
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if !self.inert {
            self.release(&mut out);
        }
        self.inert = true;
        out
    }
}

// Built only from events that carry `Extras` and from errors, whose `raw` keeps the provider's
// frames, so `run` always has a place for what it records.
mod lifecycle {
    use kaeso_kpp::{
        BlockDelta, BlockStart, BlockStop, Extras, KppError, ResponseDelta, ResponseStart,
        ResponseStop, StreamEvent,
    };

    pub(super) struct Lifecycle(StreamEvent);

    impl Lifecycle {
        pub(super) fn event(&self) -> &StreamEvent {
            &self.0
        }

        pub(super) fn into_event(self) -> StreamEvent {
            self.0
        }

        pub(super) fn is_error(&self) -> bool {
            matches!(self.0, StreamEvent::Error(_))
        }

        pub(super) fn block_start_mut(&mut self) -> Option<&mut BlockStart> {
            match &mut self.0 {
                StreamEvent::BlockStart(b) => Some(b),
                _ => None,
            }
        }

        pub(super) fn extras_mut(&mut self) -> Option<&mut Extras> {
            match &mut self.0 {
                StreamEvent::ResponseStart(e) => Some(&mut e.extras),
                StreamEvent::BlockStart(e) => Some(&mut e.extras),
                StreamEvent::BlockDelta(e) => Some(&mut e.extras),
                StreamEvent::BlockStop(e) => Some(&mut e.extras),
                StreamEvent::ResponseDelta(e) => Some(&mut e.extras),
                StreamEvent::ResponseStop(e) => Some(&mut e.extras),
                _ => None,
            }
        }
    }

    macro_rules! from_events {
        ($($variant:ident),*) => {$(
            impl From<$variant> for Lifecycle {
                fn from(e: $variant) -> Self {
                    Self(StreamEvent::$variant(e))
                }
            }
        )*};
    }

    from_events!(
        ResponseStart,
        BlockStart,
        BlockDelta,
        BlockStop,
        ResponseDelta,
        ResponseStop
    );

    impl From<KppError> for Lifecycle {
        fn from(e: KppError) -> Self {
            Self(StreamEvent::Error(e))
        }
    }
}

use indexmap::IndexMap;
use kaeso_kpp::{
    AudioDelta, AudioHeader, BlockDelta, BlockHeader, BlockStart, BlockStop, Delta, Extras,
    KppError, Opaque, OpaqueKind, Origin, RawItem, RawJson, ReasoningHeader, ResponseDelta,
    ResponseStart, ResponseStop, StreamEvent, ToolCallHeader, Usage,
};
use serde_json::{Map, Value};

use super::DIALECT;
use super::convert::{nulls_to_verbatim, parse_ext, to_raw};
use super::error::{decode_body, with_detail};
use super::profile::ReplyReasoning;
use super::response::{
    ChatPart, FORM_THINKING, REASONING_CONTENT, decode_finish, plain_text_part, read_part,
    take_empty_reasoning_field, take_reasoning_field,
};
use super::usage_so_far::UsageSoFar;
use super::wire::{ChunkChoice, ChunkWire, ToolCallChunk};
use crate::codec::{EgressCtx, StreamDecoder};
use crate::sse::{SseEvent, SseItem, SseParser};
use crate::wire::Ext;
use crate::wire::StringOr;
use serde_json::value::RawValue;

pub(crate) const FORM_CHUNK: &str = "chunk";
pub(crate) const FORM_CONTENT_SLOTS: &str = "cs";
pub(crate) const FORM_PART: &str = "part";
pub(crate) const PART_CONTENT: &str = "content";
pub(crate) const PART_THINKING: &str = "thinking";
pub(crate) const FORM_REASONING_FIELD: &str = "rf";
pub(crate) const FORM_EMPTY_TEXT: &str = "et";
pub(crate) const FORM_IN_CHUNK: &str = "in_chunk";
pub(crate) const FORM_ENV: &str = "env";
pub(crate) const FORM_ENV_ABSENT: &str = "env_absent";
pub(crate) const FORM_TOOL_CALL: &str = "tc";
pub(crate) const FORM_NO_DONE: &str = "no_done";
pub(crate) const FORM_OBJECT: &str = "object";
pub(crate) const FORM_SSE: &str = "sse";
pub(crate) const FORM_RUNNING_USAGE: &str = "u";
const FINISH_ERROR: &str = "error";
// A held event takes far more memory than its bytes on the wire (about 4 KiB for a 60-byte
// delta, and one chunk's `tool_calls` can carry hundreds of entries), so a reply that never
// names its call must not hold without bound, counted in events rather than chunks.
const MAX_HELD_EVENTS: usize = 1024;
const MAX_HELD_BYTES: usize = 1 << 20;

pub(crate) const ENVELOPE_KEYS: &[&str] = &[
    "id",
    "object",
    "created",
    "model",
    "service_tier",
    "system_fingerprint",
];
pub(crate) const ENVELOPE_FIELDS: &[&str] = &["created", "service_tier", "system_fingerprint"];
pub(crate) const CHUNK_OBJECT: &str = "chat.completion.chunk";

pub(crate) type Obj = IndexMap<String, RawJson>;

pub(crate) fn start_envelope(start: &ResponseStart) -> Obj {
    let mut env = Obj::new();
    if let Ok(id) = RawJson::from_serialize(&start.id) {
        env.insert("id".to_owned(), id);
    }
    match start.extras.form_value(DIALECT, FORM_OBJECT) {
        None => {
            if let Ok(object) = RawJson::from_serialize(CHUNK_OBJECT) {
                env.insert("object".to_owned(), object);
            }
        }
        Some(Value::Null) => {}
        Some(other) => {
            if let Ok(object) = RawJson::from_serialize(other) {
                env.insert("object".to_owned(), object);
            }
        }
    }
    if let Some(created) = start.extras.fields.get("created") {
        env.insert("created".to_owned(), created.clone());
    }
    if let Ok(model) = RawJson::from_serialize(&start.model) {
        env.insert("model".to_owned(), model);
    }
    for key in ["service_tier", "system_fingerprint"] {
        if let Some(value) = start.extras.fields.get(key) {
            env.insert(key.to_owned(), value.clone());
        }
    }
    env
}

fn same_raw(a: &RawJson, b: &RawJson) -> bool {
    a.get() == b.get() || a.to_value().ok() == b.to_value().ok()
}

pub(crate) fn obj_value(obj: &Obj) -> Value {
    Value::Object(
        obj.iter()
            .filter_map(|(k, v)| Some((k.clone(), v.to_value().ok()?)))
            .collect(),
    )
}

pub(crate) fn value_obj(value: Option<&Value>) -> Obj {
    match value {
        Some(Value::Object(map)) => map
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), RawJson::from_serialize(v).ok()?)))
            .collect(),
        _ => Obj::new(),
    }
}

struct ToolState {
    block: u32,
    id: String,
    named: bool,
    unknown: bool,
    complete: bool,
}

struct Held {
    env: Option<Obj>,
    events: Vec<StreamEvent>,
}

fn env_form(env: &Obj, base: &Obj, form: &mut Map<String, Value>) {
    let mut set = Map::new();
    let mut absent = Vec::new();
    for key in ENVELOPE_KEYS {
        match (env.get(*key), base.get(*key)) {
            (Some(now), Some(then)) if same_raw(now, then) => {}
            (None, None) => {}
            (Some(now), _) => {
                set.insert((*key).to_owned(), now.to_value().unwrap_or(Value::Null));
            }
            (None, Some(_)) => absent.push(Value::String((*key).to_owned())),
        }
    }
    if !set.is_empty() {
        form.insert(FORM_ENV.to_owned(), Value::Object(set));
    }
    if !absent.is_empty() {
        form.insert(FORM_ENV_ABSENT.to_owned(), Value::Array(absent));
    }
}

fn env_text(env: &Obj, key: &str) -> String {
    env.get(key)
        .and_then(|v| v.parse::<String>().ok())
        .unwrap_or_default()
}

pub(crate) struct ChatStreamDecoder {
    parser: SseParser,
    origin: Origin,
    tool_names: IndexMap<String, String>,
    started: bool,
    start_open: bool,
    base: Option<Obj>,
    base_id: String,
    chunk_env: Option<Obj>,
    queue: Vec<Held>,
    held_events: usize,
    held_bytes: usize,
    next_block: u32,
    text: Option<u32>,
    refusal: Option<u32>,
    reasoning: Option<u32>,
    audio: Option<u32>,
    audio_media_type: String,
    thinking_parts: bool,
    reasoning_fields: &'static [&'static str],
    encrypted_reasoning: Option<&'static str>,
    error_detail: &'static [&'static str],
    tools: IndexMap<u32, ToolState>,
    running_usage: Option<Usage>,
    usage_so_far: UsageSoFar,
    summed_usage: Option<RawJson>,
    model: String,
    finished: bool,
    done: bool,
    inert: bool,
    fast_deltas: bool,
    #[cfg(test)]
    pub(crate) plain_deltas: usize,
}

impl ChatStreamDecoder {
    pub(crate) fn new(ctx: &EgressCtx) -> Self {
        ChatStreamDecoder {
            parser: SseParser::new(),
            origin: ctx.origin(DIALECT),
            tool_names: ctx.tool_names.clone(),
            started: false,
            start_open: false,
            base: None,
            base_id: String::new(),
            chunk_env: None,
            queue: Vec::new(),
            held_events: 0,
            held_bytes: 0,
            next_block: 0,
            text: None,
            refusal: None,
            reasoning: None,
            audio: None,
            audio_media_type: ctx
                .audio_format
                .as_ref()
                .and_then(kaeso_kpp::AudioFormat::media_type)
                .unwrap_or("application/octet-stream")
                .to_owned(),
            thinking_parts: ctx.chat_profile.reply.reasoning == ReplyReasoning::ThinkingParts,
            reasoning_fields: ctx.chat_profile.reply.reasoning_fields,
            encrypted_reasoning: ctx.chat_profile.reply.encrypted_reasoning,
            error_detail: ctx.chat_profile.reply.error_detail,
            tools: IndexMap::new(),
            running_usage: None,
            usage_so_far: UsageSoFar::new(ctx.chat_profile.reply.incremental_usage),
            summed_usage: None,
            model: String::new(),
            finished: false,
            done: false,
            inert: false,
            fast_deltas: true,
            #[cfg(test)]
            plain_deltas: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn without_fast_deltas(ctx: &EgressCtx) -> Self {
        ChatStreamDecoder {
            fast_deltas: false,
            ..ChatStreamDecoder::new(ctx)
        }
    }

    fn extras(&self) -> Extras {
        Extras::new(self.origin.clone())
    }

    // A reply that breaks keeps the provider's newest running count, as the passthrough and the
    // app's usage chunk do, so the request log has no reason to estimate it.
    fn fail(&mut self, out: &mut Vec<StreamEvent>, err: KppError) {
        self.report_running_usage(out);
        out.push(StreamEvent::Error(err.with_origin(self.origin.clone())));
        self.inert = true;
    }

    fn item(&mut self, item: SseItem, out: &mut Vec<StreamEvent>) {
        if self.inert {
            return;
        }
        let mut events = Vec::new();
        let size = match &item {
            SseItem::Comment(text) => text.len(),
            SseItem::Event(event) => event.data.len(),
        };
        match item {
            SseItem::Comment(text) => {
                let raw = crate::sse::comment_extra(&text);
                self.extra(raw, &mut events);
            }
            SseItem::Event(event) => self.event(event, &mut events),
        }
        let env = self.chunk_env.take();
        self.held_events = self.held_events.saturating_add(events.len());
        self.held_bytes = self.held_bytes.saturating_add(size);
        self.queue.push(Held { env, events });
        if self.inert || !self.holding() {
            self.release(out);
        } else if self.held_events >= MAX_HELD_EVENTS || self.held_bytes >= MAX_HELD_BYTES {
            self.release_all(out);
        }
    }

    fn holding(&self) -> bool {
        self.start_open || self.tools.values().any(|t| !t.complete)
    }

    fn release_all(&mut self, out: &mut Vec<StreamEvent>) {
        self.start_open = false;
        for tool in self.tools.values_mut() {
            tool.complete = true;
        }
        self.release(out);
    }

    fn release(&mut self, out: &mut Vec<StreamEvent>) {
        self.held_events = 0;
        self.held_bytes = 0;
        for held in std::mem::take(&mut self.queue) {
            let mut events = held.events;
            if self.base.is_none()
                && let Some(StreamEvent::ResponseStart(start)) = events
                    .iter()
                    .find(|e| matches!(e, StreamEvent::ResponseStart(_)))
            {
                let base = start_envelope(start);
                self.base_id = env_text(&base, "id");
                self.base = Some(base);
            }
            for event in &mut events {
                give_call_an_id(event, &self.base_id);
            }
            if let (Some(env), Some(base)) = (&held.env, &self.base)
                && let Some(Value::Object(form)) = events
                    .iter_mut()
                    .filter_map(event_extras_mut)
                    .find_map(|e| e.form.get_mut(FORM_CHUNK))
            {
                env_form(env, base, form);
            }
            out.extend(events);
        }
    }

    fn queued_mut(&mut self) -> impl Iterator<Item = &mut StreamEvent> {
        self.queue.iter_mut().flat_map(|h| h.events.iter_mut())
    }

    fn resolve_start(&mut self, env: &Obj, content: bool) {
        let id = env_text(env, "id");
        let model = env_text(env, "model");
        let mut complete = false;
        for event in self.queued_mut() {
            if let StreamEvent::ResponseStart(start) = event {
                if start.id.is_empty() {
                    start.id = id.clone();
                }
                if start.model.is_empty() {
                    start.model = model.clone();
                }
                complete = !start.id.is_empty() && !start.model.is_empty();
            }
        }
        if complete || content {
            self.start_open = false;
        }
    }

    fn extra(&mut self, raw: Result<RawJson, serde_json::Error>, out: &mut Vec<StreamEvent>) {
        match raw {
            Ok(raw) => out.push(StreamEvent::Extra(RawItem::new(self.origin.clone(), raw))),
            Err(e) => self.fail(out, KppError::provider(e.to_string())),
        }
    }

    fn event(&mut self, event: SseEvent, out: &mut Vec<StreamEvent>) {
        if event.has_data && event.event.as_deref() == Some("error") {
            let err = with_detail(decode_body(None, event.data.as_bytes()), self.error_detail);
            self.fail(out, err);
            return;
        }
        let framing = crate::sse::framing(&event);
        let plain = event.event.is_none() && !(framing.is_some() && event.data == "[DONE]");
        if !plain || self.done || event.data.is_empty() {
            self.extra(crate::sse::frame_extra(&event), out);
            return;
        }
        if event.data == "[DONE]" && !self.finished {
            self.fail(
                out,
                KppError::provider(
                    "The provider's OpenAI Chat Completions stream ended before the response was complete.",
                ),
            );
            return;
        }
        if event.data == "[DONE]" {
            self.close_blocks(out);
            self.report_running_usage(out);
            let mut stop = ResponseStop::new();
            stop.extras = self.extras();
            out.push(StreamEvent::ResponseStop(stop));
            self.done = true;
            return;
        }
        if self.fast_deltas
            && framing.is_none()
            && let Some(events) = self.plain_delta(&event.data)
        {
            self.summed_usage = None;
            out.extend(events);
            return;
        }
        let raw: Box<serde_json::value::RawValue> = match serde_json::from_str(&event.data) {
            Ok(raw) => raw,
            Err(e) => {
                self.fail(
                    out,
                    KppError::provider(format!(
                        "The provider sent a streamed chunk that is not JSON: {}.",
                        crate::wire::without_position(&e)
                    )),
                );
                return;
            }
        };
        if is_error_frame(&raw) {
            let err = with_detail(decode_body(None, event.data.as_bytes()), self.error_detail);
            self.fail(out, err);
            return;
        }
        let chunk = self.chunk(&raw, framing);
        let event = match self.summed_usage.take() {
            Some(usage) if chunk.as_ref().is_ok_and(Vec::is_empty) => with_usage(event, &usage),
            _ => event,
        };
        match chunk {
            Ok(events) if events.is_empty() && self.thinking_parts => {
                self.extra(crate::sse::frame_extra(&without_content_parts(event)), out);
            }
            Ok(events) if events.is_empty() => self.extra(crate::sse::frame_extra(&event), out),
            Ok(events) => out.extend(events),
            Err(err) => self.fail(out, err),
        }
    }

    // Most chunks after the first add a piece to a block that is already open: text, reasoning or
    // a known call's arguments, beside nothing but the envelope and `null`s. Such a chunk is read
    // in one pass into the events, chunk form and envelope `chunk` gives it; any other chunk, and
    // one that would end in an error, takes the full reading.
    fn plain_delta(&mut self, data: &str) -> Option<Vec<StreamEvent>> {
        if !self.started || self.start_open || self.finished {
            return None;
        }
        let top: &RawValue = serde_json::from_str(data).ok()?;
        let mut envelope: [Option<&RawValue>; 6] = [None; 6];
        let mut obfuscation = None;
        let mut choices = None;
        let mut kv = Nulls::default();
        let members = crate::wire::entries_of(top)?;
        for (key, value) in &members {
            let value = *value;
            if let Some(i) = ENVELOPE_KEYS.iter().position(|k| *k == key) {
                *envelope.get_mut(i)? = Some(value);
            } else {
                match key.as_ref() {
                    "obfuscation" => obfuscation = Some(value),
                    "choices" => choices = Some(value),
                    other => kv.add(other, value, &["usage"])?,
                }
            }
        }
        let choices: Vec<&RawValue> = serde_json::from_str(choices?.get()).ok()?;
        let [choice] = choices.as_slice() else {
            return None;
        };
        let mut cv = Nulls::default();
        let mut delta = None;
        let mut indexed = false;
        let members = crate::wire::entries_of(choice)?;
        for (key, value) in &members {
            let value = *value;
            match key.as_ref() {
                "index" if value.get() == "0" => indexed = true,
                "delta" => delta = Some(value),
                other => cv.add(other, value, &["index", "delta", "finish_reason"])?,
            }
        }
        if !indexed {
            return None;
        }
        let mut dv = Nulls::default();
        let mut role = None;
        let mut text = None;
        let mut thought = None;
        let mut calls = None;
        let members = crate::wire::entries_of(delta?)?;
        for (key, value) in &members {
            let value = *value;
            if is_null(value) {
                dv.add(key, value, &["role", "content", "refusal", "tool_calls"])?;
                continue;
            }
            match key.as_ref() {
                "role" => role = Some(serde_json::from_str::<String>(value.get()).ok()?),
                "content" => text = Some(serde_json::from_str::<String>(value.get()).ok()?),
                "tool_calls" => calls = Some(value),
                field if thought.is_none() => {
                    let field = self.reasoning_fields.iter().find(|f| **f == field)?;
                    let piece = serde_json::from_str::<String>(value.get()).ok()?;
                    if piece.is_empty() {
                        return None;
                    }
                    thought = Some((*field, piece));
                }
                _ => return None,
            }
        }
        let field = thought.as_ref().map(|(f, _)| *f);
        let mut extras = self.extras();
        let delta = match (text, thought, calls) {
            (Some(text), None, None) if self.reasoning.is_none() => {
                BlockDelta::new(self.text?, Delta::Text(text))
            }
            (None, Some((_, piece)), None) => {
                BlockDelta::new(self.reasoning?, Delta::ReasoningText(piece))
            }
            (None, None, Some(calls)) if self.reasoning.is_none() => {
                let (block, arguments, tc) = self.plain_call(calls)?;
                if !tc.is_empty() {
                    extras
                        .form
                        .insert(FORM_TOOL_CALL.to_owned(), Value::Object(tc));
                }
                BlockDelta::new(block, Delta::ToolArguments(arguments))
            }
            _ => return None,
        };
        let mut form = Map::new();
        if let Some(obf) = obfuscation {
            form.insert(
                "obf".to_owned(),
                serde_json::from_str(obf.get()).unwrap_or(Value::Null),
            );
        }
        kv.into_form(&mut form, "kv");
        cv.into_form(&mut form, "cv");
        dv.into_form(&mut form, "dv");
        if let Some(role) = role {
            form.insert("role".to_owned(), Value::String(role));
        }
        if let Some(field) = field {
            form.insert(FORM_REASONING_FIELD.to_owned(), Value::from(field));
        }
        let mut env = Obj::new();
        for (key, value) in ENVELOPE_KEYS.iter().zip(envelope) {
            if let Some(value) = value {
                env.insert((*key).to_owned(), RawJson::from(value));
            }
        }
        if self.model.is_empty() {
            self.model = env_text(&env, "model");
        }
        self.chunk_env = Some(env);
        extras
            .form
            .insert(FORM_CHUNK.to_owned(), Value::Object(form));
        let mut delta = delta;
        delta.extras = extras;
        #[cfg(test)]
        {
            self.plain_deltas += 1;
        }
        Some(vec![StreamEvent::BlockDelta(delta)])
    }

    // The block, arguments and tool form of a chunk's only call entry when it continues a known
    // function call with arguments alone.
    fn plain_call(&self, calls: &RawValue) -> Option<(u32, String, Map<String, Value>)> {
        let entries: Vec<&RawValue> = serde_json::from_str(calls.get()).ok()?;
        let [entry] = entries.as_slice() else {
            return None;
        };
        let mut v = Nulls::default();
        let mut index = None;
        let mut ty = None;
        let mut function = None;
        let members = crate::wire::entries_of(entry)?;
        for (key, value) in &members {
            let value = *value;
            match key.as_ref() {
                "index" => index = Some(serde_json::from_str::<u32>(value.get()).ok()?),
                "type" if !is_null(value) => {
                    ty = Some(serde_json::from_str::<String>(value.get()).ok()?);
                }
                "function" => function = Some(value),
                other => v.add(other, value, &["index", "id", "type", "function"])?,
            }
        }
        let mut fv = Nulls::default();
        let mut arguments = None;
        let fields = crate::wire::entries_of(function?)?;
        for (key, value) in &fields {
            let value = *value;
            match key.as_ref() {
                "arguments" => arguments = Some(serde_json::from_str::<String>(value.get()).ok()?),
                other => fv.add(other, value, &["name", "arguments"])?,
            }
        }
        let tool = self.tools.get(&index?)?;
        if tool.unknown {
            return None;
        }
        let mut tc = Map::new();
        v.into_form(&mut tc, "v");
        fv.into_form(&mut tc, "fv");
        if let Some(ty) = ty {
            tc.insert("type".to_owned(), Value::String(ty));
        }
        Some((tool.block, arguments?, tc))
    }

    fn close_blocks(&mut self, out: &mut Vec<StreamEvent>) {
        let mut open: Vec<u32> = self
            .tools
            .values()
            .map(|t| t.block)
            .chain(self.text)
            .chain(self.refusal)
            .chain(self.reasoning)
            .chain(self.audio)
            .collect();
        open.sort_unstable();
        for index in open {
            let mut stop = BlockStop::new(index);
            stop.extras = self.extras();
            out.push(StreamEvent::BlockStop(stop));
        }
        self.text = None;
        self.refusal = None;
        self.reasoning = None;
        self.audio = None;
        self.tools.clear();
    }

    fn report_running_usage(&mut self, out: &mut Vec<StreamEvent>) {
        if let Some(usage) = self.running_usage.take() {
            let mut delta = ResponseDelta::new(None, Some(usage));
            delta.extras = self.extras();
            out.push(StreamEvent::ResponseDelta(delta));
        }
    }

    fn stop_reasoning(&mut self, out: &mut Vec<StreamEvent>) {
        if let Some(index) = self.reasoning.take() {
            let mut stop = BlockStop::new(index);
            stop.extras = self.extras();
            out.push(StreamEvent::BlockStop(stop));
        }
    }

    fn new_block(&mut self) -> u32 {
        let index = self.next_block;
        self.next_block = self.next_block.saturating_add(1);
        index
    }

    fn chunk(
        &mut self,
        raw: &serde_json::value::RawValue,
        framing: Option<Value>,
    ) -> Result<Vec<StreamEvent>, KppError> {
        let chunk: Ext<ChunkWire> = parse_ext(raw, "stream chunk", true)?;
        let Ext {
            known,
            mut extra,
            mut verbatim,
            ..
        } = chunk;
        let mut env = Obj::new();
        for key in ENVELOPE_KEYS {
            if let Some(value) = extra.shift_remove(*key) {
                env.insert((*key).to_owned(), value);
            }
        }
        let obfuscation = extra.shift_remove("obfuscation");
        nulls_to_verbatim(&mut extra, &mut verbatim);
        if self.model.is_empty() {
            self.model = env_text(&env, "model");
        }

        let mut form = Map::new();
        let mut events = Vec::new();
        let mut fields = extra;
        let first = !self.started;
        if first {
            self.started = true;
            let mut start = ResponseStart::new(env_text(&env, "id"), env_text(&env, "model"));
            self.start_open = start.id.is_empty() || start.model.is_empty();
            start.extras = self.extras();
            for key in ENVELOPE_FIELDS {
                if let Some(value) = env.get(*key) {
                    start.extras.fields.insert((*key).to_owned(), value.clone());
                }
            }
            match env.get("object") {
                Some(o) if o.parse::<String>().ok().as_deref() == Some(CHUNK_OBJECT) => {}
                Some(o) => {
                    start
                        .extras
                        .form
                        .insert(FORM_OBJECT.to_owned(), o.to_value().unwrap_or(Value::Null));
                }
                None => {
                    start
                        .extras
                        .form
                        .insert(FORM_OBJECT.to_owned(), Value::Null);
                }
            }
            events.push(StreamEvent::ResponseStart(start));
        }
        if let Some(obf) = obfuscation {
            form.insert("obf".to_owned(), obf.to_value().unwrap_or(Value::Null));
        }
        if let Some(framing) = framing {
            form.insert(FORM_SSE.to_owned(), framing);
        }
        if !verbatim.is_empty() {
            form.insert("kv".to_owned(), obj_value(&verbatim));
        }

        let mut stop_usage = None;
        match known.choices.as_deref() {
            None => {
                form.insert("ch".to_owned(), Value::String("absent".to_owned()));
            }
            Some([]) => {
                form.insert("ch".to_owned(), Value::String("empty".to_owned()));
            }
            Some([choice]) => {
                let finish = self.choice(choice, &mut form, &mut fields, &mut events)?;
                if finish.as_deref() == Some(FINISH_ERROR) {
                    let raw = serde_json::from_str::<Value>(raw.get()).unwrap_or(Value::Null);
                    return Err(KppError::provider(
                        "The provider ended the stream with `finish_reason: \"error\"` and no details.",
                    )
                    .with_raw(raw));
                }
                if let Some(finish) = finish {
                    self.close_blocks(&mut events);
                    self.finished = true;
                    stop_usage = Some(Some(decode_finish(&finish)));
                }
            }
            Some(_) => {
                return Err(crate::codec::several_choices(
                    "The provider streamed several choices for one request; Kaeso carries one.",
                ));
            }
        }
        let mut usage = None;
        if let Some(raw) = known.usage {
            let (decoded, summed) =
                self.usage_so_far
                    .read(&raw, &self.model, self.finished, &self.origin)?;
            if self.finished {
                self.running_usage = None;
                usage = Some(decoded);
            } else {
                form.insert(
                    FORM_RUNNING_USAGE.to_owned(),
                    summed
                        .as_ref()
                        .unwrap_or(&raw)
                        .to_value()
                        .unwrap_or(Value::Null),
                );
                self.running_usage = Some(decoded);
            }
            self.summed_usage = summed;
        }
        if stop_usage.is_some() || usage.is_some() {
            let mut delta = ResponseDelta::new(stop_usage.flatten(), usage);
            delta.extras = self.extras();
            events.push(StreamEvent::ResponseDelta(delta));
        }

        if first {
            self.start_open &= events.len() == 1;
        } else if self.start_open {
            self.resolve_start(&env, !events.is_empty());
        }
        self.chunk_env = Some(env);
        if events.len() > 1 {
            form.insert("n".to_owned(), Value::from(events.len()));
        }
        for event in events.iter_mut().skip(1) {
            if let Some(extras) = event_extras_mut(event) {
                extras
                    .form
                    .insert(FORM_IN_CHUNK.to_owned(), Value::Bool(true));
            }
        }
        if let Some(first) = events.first_mut().and_then(event_extras_mut) {
            for (key, value) in fields {
                first.fields.insert(key, value);
            }
            first
                .form
                .insert(FORM_CHUNK.to_owned(), Value::Object(form));
        }
        Ok(events)
    }

    fn choice(
        &mut self,
        raw: &RawJson,
        form: &mut Map<String, Value>,
        fields: &mut Obj,
        events: &mut Vec<StreamEvent>,
    ) -> Result<Option<String>, KppError> {
        let choice: Ext<ChunkChoice> = parse_ext(raw.as_raw(), "stream choice", true)?;
        let Ext {
            known,
            mut extra,
            mut verbatim,
            ..
        } = choice;
        if known.index != 0 {
            return Err(crate::codec::several_choices(
                "The provider streamed a choice other than the first; Kaeso carries one.",
            ));
        }
        nulls_to_verbatim(&mut extra, &mut verbatim);
        let mut finish_reason = known.finish_reason;
        if finish_reason.as_deref() == Some("") {
            finish_reason = None;
            if let Ok(empty) = RawJson::from_string("\"\"".to_owned()) {
                verbatim.insert("finish_reason".to_owned(), empty);
            }
        }
        if !verbatim.is_empty() {
            form.insert("cv".to_owned(), obj_value(&verbatim));
        }
        for (key, value) in extra {
            fields.insert(format!("choice.{key}"), value);
        }
        // Azure's annotation-only chunks carry a choice without `delta`, also the one that ends
        // a filtered stream with `finish_reason: "content_filter"`.
        let delta_ext = match known.delta {
            Some(delta) => delta,
            None => {
                if !verbatim.contains_key("delta") {
                    form.insert(FORM_NO_DELTA.to_owned(), Value::Bool(true));
                }
                Ext::default()
            }
        };
        let Ext {
            known: delta,
            extra: mut d_extra,
            verbatim: mut d_verbatim,
            ..
        } = delta_ext;
        nulls_to_verbatim(&mut d_extra, &mut d_verbatim);
        if !d_verbatim.is_empty() {
            form.insert("dv".to_owned(), obj_value(&d_verbatim));
        }
        if let Some(role) = delta.role {
            form.insert("role".to_owned(), Value::String(role));
        }
        let mut thoughts: Vec<(String, Option<Map<String, Value>>)> = Vec::new();
        let mut kept: Vec<(RawJson, &'static str)> = Vec::new();
        let text = match delta.content {
            Some(StringOr::String(text)) => Some(text),
            Some(StringOr::List(parts)) if self.thinking_parts => {
                let mut text: Option<String> = None;
                for part in parts {
                    match read_part(&part) {
                        ChatPart::Text(t) => text.get_or_insert_with(String::new).push_str(&t),
                        ChatPart::Thinking(mut thought) => {
                            let readable = thought.text.iter().any(|t| !t.is_empty());
                            if !readable {
                                if !thought.rest.is_empty() {
                                    kept.push((part, PART_THINKING));
                                }
                                thoughts.extend(thought.text.into_iter().map(|t| (t, None)));
                                continue;
                            }
                            if thoughts.iter().any(|(t, _)| !t.is_empty()) {
                                thoughts.push(("\n\n".to_owned(), None));
                            }
                            if let Some(Value::Array(inner)) = thought.rest.remove("thinking") {
                                for item in inner {
                                    let item = to_raw(&item)?;
                                    if plain_text_part(&item).is_none() {
                                        kept.push((item, PART_THINKING));
                                    }
                                }
                            }
                            let last = thought.text.iter().rposition(|t| !t.is_empty());
                            let mut rest = Some(thought.rest).filter(|r| !r.is_empty());
                            for (i, t) in thought.text.into_iter().enumerate() {
                                let form = if Some(i) == last { rest.take() } else { None };
                                thoughts.push((t, form));
                            }
                        }
                        ChatPart::Other => kept.push((part, PART_CONTENT)),
                    }
                }
                if thoughts.iter().any(|(t, _)| !t.is_empty()) {
                    form.insert(
                        FORM_REASONING_FIELD.to_owned(),
                        Value::from(REASONING_CONTENT),
                    );
                }
                text
            }
            Some(StringOr::List(parts)) => {
                let mut text: Option<String> = None;
                let mut slots = Vec::new();
                let mut others = Vec::new();
                for part in parts {
                    if let Some(t) = plain_text_part(&part) {
                        slots.push(Value::from(t.len()));
                        text.get_or_insert_with(String::new).push_str(&t);
                    } else {
                        slots.push(Value::Null);
                        others.push(part);
                    }
                }
                form.insert(FORM_CONTENT_SLOTS.to_owned(), Value::Array(slots));
                if !others.is_empty() {
                    fields.insert("delta.content".to_owned(), to_raw(&others)?);
                }
                text
            }
            None => None,
        };
        if thoughts.is_empty()
            && let Some((field, thought)) =
                take_reasoning_field(self.reasoning_fields, &mut d_extra)
        {
            form.insert(FORM_REASONING_FIELD.to_owned(), Value::from(field));
            thoughts.push((thought, None));
        }
        // Moonshot ends its thinking with an empty `reasoning_content` delta; inside an open
        // reasoning block it is an empty piece of that block, not a chunk of its own.
        let empty_piece = thoughts.is_empty()
            && self.reasoning.is_some()
            && take_empty_reasoning_field(self.reasoning_fields, &mut d_extra).is_some_and(
                |field| {
                    form.insert(FORM_REASONING_FIELD.to_owned(), Value::from(field));
                    thoughts.push((String::new(), None));
                    true
                },
            );
        let audio = d_extra.shift_remove("audio");
        let encrypted = super::response::encrypted_reasoning(self.encrypted_reasoning, &d_extra);
        for (key, value) in d_extra {
            fields.insert(format!("delta.{key}"), value);
        }
        for (thought, rest) in thoughts
            .into_iter()
            .filter(|(t, _)| empty_piece || !t.is_empty())
        {
            let index = match self.reasoning {
                Some(index) => index,
                None => {
                    let index = self.new_block();
                    self.reasoning = Some(index);
                    let mut start = BlockStart::new(
                        index,
                        BlockHeader::Reasoning(ReasoningHeader::new(self.origin.clone())),
                    );
                    start.extras = self.extras();
                    events.push(StreamEvent::BlockStart(start));
                    index
                }
            };
            let mut d = BlockDelta::new(index, Delta::ReasoningText(thought));
            d.extras = self.extras();
            if let Some(rest) = rest {
                d.extras
                    .form
                    .insert(FORM_THINKING.to_owned(), Value::Object(rest));
            }
            events.push(StreamEvent::BlockDelta(d));
        }
        // Volcengine Ark sends the encrypted original of the reasoning after the thinking, in a
        // chunk of its own; the open reasoning block carries a copy for the other formats.
        if let (Some(data), Some(index)) = (encrypted, self.reasoning) {
            let mut d = BlockDelta::new(
                index,
                Delta::Opaque(Opaque::new(
                    self.origin.clone(),
                    OpaqueKind::OpenAiEncryptedReasoning,
                    data,
                )),
            );
            d.extras = self.extras();
            events.push(StreamEvent::BlockDelta(d));
        }
        // An empty piece, such as OpenRouter's repeated finish chunk or DeepSeek's after its tool
        // calls, opens no text block: other formats get no empty message, Chat apps the piece.
        let text = match text {
            Some(t) if t.is_empty() && self.text.is_none() => {
                form.insert(FORM_EMPTY_TEXT.to_owned(), Value::Bool(true));
                None
            }
            other => other,
        };
        if text.is_some() || delta.refusal.is_some() || !delta.tool_calls.is_empty() {
            self.stop_reasoning(events);
        }
        if let Some(text) = text {
            let index = match self.text {
                Some(index) => index,
                None => {
                    let index = self.new_block();
                    self.text = Some(index);
                    let mut start = BlockStart::new(index, BlockHeader::Text);
                    start.extras = self.extras();
                    events.push(StreamEvent::BlockStart(start));
                    index
                }
            };
            let mut d = BlockDelta::new(index, Delta::Text(text));
            d.extras = self.extras();
            events.push(StreamEvent::BlockDelta(d));
        }
        if let Some(text) = delta.refusal {
            let index = match self.refusal {
                Some(index) => index,
                None => {
                    let index = self.new_block();
                    self.refusal = Some(index);
                    let mut start = BlockStart::new(index, BlockHeader::Refusal);
                    start.extras = self.extras();
                    events.push(StreamEvent::BlockStart(start));
                    index
                }
            };
            let mut d = BlockDelta::new(index, Delta::Refusal(text));
            d.extras = self.extras();
            events.push(StreamEvent::BlockDelta(d));
        }
        if let Some(raw) = audio
            && !self.audio_entry(&raw, events)
        {
            fields.insert("delta.audio".to_owned(), raw);
        }
        for (part, place) in kept {
            self.kept_part(part, place, events);
        }
        for entry in &delta.tool_calls {
            self.tool_entry(entry, events)?;
        }
        Ok(finish_reason)
    }

    // `delta.audio` (`ChatCompletionStreamResponseDelta.audio`): chunks carry an id, base64
    // data or transcript text, and the last one only `expires_at`. One audio block holds them;
    // its id rides on the block's start, anything else on the delta of its chunk.
    fn audio_entry(&mut self, raw: &RawJson, events: &mut Vec<StreamEvent>) -> bool {
        let Ok(mut fields) = raw.parse::<IndexMap<String, RawJson>>() else {
            return false;
        };
        let mut text = |key: &str| match fields.get(key).map(|v| v.parse::<String>()) {
            Some(Ok(s)) => {
                fields.shift_remove(key);
                Some(s)
            }
            _ => None,
        };
        let id = text("id");
        let data = text("data");
        let transcript = text("transcript");
        let started = self.audio.is_none();
        let index = match self.audio {
            Some(index) => index,
            None => {
                let index = self.new_block();
                self.audio = Some(index);
                let mut start = BlockStart::new(
                    index,
                    BlockHeader::Audio(AudioHeader::new(self.audio_media_type.clone())),
                );
                start.extras = self.extras();
                if let Some(id) = &id
                    && let Ok(id) = to_raw(id)
                {
                    start.extras.fields.insert("id".to_owned(), id);
                }
                events.push(StreamEvent::BlockStart(start));
                index
            }
        };
        if !started
            && let Some(id) = &id
            && let Ok(id) = to_raw(id)
        {
            fields.shift_insert(0, "id".to_owned(), id);
        }
        if !started || data.is_some() || transcript.is_some() || !fields.is_empty() {
            let mut d = BlockDelta::new(index, Delta::Audio(AudioDelta::new(data, transcript)));
            d.extras = self.extras();
            d.extras.fields = fields;
            events.push(StreamEvent::BlockDelta(d));
        }
        true
    }

    fn kept_part(&mut self, part: RawJson, place: &'static str, events: &mut Vec<StreamEvent>) {
        let index = self.new_block();
        let mut start = BlockStart::new(
            index,
            BlockHeader::Unknown(RawItem::new(self.origin.clone(), part)),
        );
        start.extras = self.extras();
        start
            .extras
            .form
            .insert(FORM_PART.to_owned(), Value::from(place));
        events.push(StreamEvent::BlockStart(start));
        let mut stop = BlockStop::new(index);
        stop.extras = self.extras();
        events.push(StreamEvent::BlockStop(stop));
    }

    fn tool_entry(&mut self, raw: &RawJson, events: &mut Vec<StreamEvent>) -> Result<(), KppError> {
        let entry: Ext<ToolCallChunk> = parse_ext(raw.as_raw(), "tool call chunk", true)?;
        let Ext {
            known,
            mut extra,
            mut verbatim,
            ..
        } = entry;
        nulls_to_verbatim(&mut extra, &mut verbatim);
        let mut extras = self.extras();
        for (key, value) in extra {
            extras.fields.insert(format!("tool_call.{key}"), value);
        }
        let mut tc = Map::new();
        if !verbatim.is_empty() {
            tc.insert("v".to_owned(), obj_value(&verbatim));
        }
        let (name, arguments) = match known.function {
            Some(function) => {
                let Ext {
                    known: f,
                    extra: mut f_extra,
                    verbatim: mut f_verbatim,
                    ..
                } = function;
                nulls_to_verbatim(&mut f_extra, &mut f_verbatim);
                for (key, value) in f_extra {
                    extras
                        .fields
                        .insert(format!("tool_call.function.{key}"), value);
                }
                if !f_verbatim.is_empty() {
                    tc.insert("fv".to_owned(), obj_value(&f_verbatim));
                }
                (f.name, f.arguments)
            }
            None => {
                tc.insert("no_fn".to_owned(), Value::Bool(true));
                (None, None)
            }
        };
        let flag = |tc: &mut Map<String, Value>, key: &str| {
            tc.insert(key.to_owned(), Value::Bool(true));
        };

        let new_id = known.id.as_deref().filter(|id| !id.is_empty());
        let replaced = self
            .tools
            .get(&known.index)
            .is_some_and(|t| !t.unknown && !t.id.is_empty() && new_id.is_some_and(|id| id != t.id));
        if replaced && let Some(old) = self.tools.shift_remove(&known.index) {
            let mut stop = BlockStop::new(old.block);
            stop.extras = self.extras();
            events.push(StreamEvent::BlockStop(stop));
        }
        let known_call = self.tools.get(&known.index).map(|t| (t.block, t.unknown));
        match known_call {
            None => {
                let block = self.new_block();
                let expected = u32::try_from(self.tools.len()).unwrap_or(u32::MAX);
                let unknown = known.ty.as_deref().is_some_and(|t| t != "function");
                let complete = unknown
                    || (known.id.as_deref().is_some_and(|id| !id.is_empty())
                        && name.as_deref().is_some_and(|n| !n.is_empty()));
                self.tools.insert(
                    known.index,
                    ToolState {
                        block,
                        id: known.id.clone().unwrap_or_default(),
                        named: name.as_deref().is_some_and(|n| !n.is_empty()),
                        unknown,
                        complete,
                    },
                );
                if unknown {
                    let header =
                        BlockHeader::Unknown(RawItem::new(self.origin.clone(), raw.clone()));
                    let mut start = BlockStart::new(block, header);
                    start.extras = self.extras();
                    events.push(StreamEvent::BlockStart(start));
                    return Ok(());
                }
                if known.index != expected || replaced {
                    tc.insert("index".to_owned(), Value::from(known.index));
                }
                if known.id.is_none() {
                    flag(&mut tc, "no_id");
                }
                if known.ty.is_none() {
                    flag(&mut tc, "no_type");
                }
                if name.is_none() && !tc.contains_key("no_fn") {
                    flag(&mut tc, "no_name");
                }
                if arguments.is_none() {
                    flag(&mut tc, "no_args");
                }
                let name = name.unwrap_or_default();
                let name = self.tool_names.get(&name).cloned().unwrap_or(name);
                let header = ToolCallHeader::new(known.id.unwrap_or_default(), name);
                let mut start = BlockStart::new(block, BlockHeader::ToolCall(header));
                if !tc.is_empty() {
                    extras
                        .form
                        .insert(FORM_TOOL_CALL.to_owned(), Value::Object(tc));
                }
                start.extras = extras;
                events.push(StreamEvent::BlockStart(start));
                if let Some(arguments) = arguments {
                    let mut d = BlockDelta::new(block, Delta::ToolArguments(arguments));
                    d.extras = self.extras();
                    events.push(StreamEvent::BlockDelta(d));
                }
            }
            Some((block, true)) => {
                let delta = Delta::Unknown(RawItem::new(self.origin.clone(), raw.clone()));
                let mut d = BlockDelta::new(block, delta);
                d.extras = self.extras();
                events.push(StreamEvent::BlockDelta(d));
            }
            Some((block, false)) => {
                self.complete_tool(
                    known.index,
                    block,
                    known.id.as_deref(),
                    name.as_deref(),
                    events,
                );
                if let Some(id) = known.id {
                    tc.insert("id".to_owned(), Value::String(id));
                }
                if let Some(ty) = known.ty {
                    tc.insert("type".to_owned(), Value::String(ty));
                }
                if let Some(name) = name {
                    let name = self.tool_names.get(&name).cloned().unwrap_or(name);
                    tc.insert("name".to_owned(), Value::String(name));
                }
                if arguments.is_none() && !tc.contains_key("no_fn") {
                    flag(&mut tc, "no_args");
                }
                let mut d =
                    BlockDelta::new(block, Delta::ToolArguments(arguments.unwrap_or_default()));
                if !tc.is_empty() {
                    extras
                        .form
                        .insert(FORM_TOOL_CALL.to_owned(), Value::Object(tc));
                }
                d.extras = extras;
                events.push(StreamEvent::BlockDelta(d));
            }
        }
        Ok(())
    }
}

impl ChatStreamDecoder {
    fn complete_tool(
        &mut self,
        index: u32,
        block: u32,
        id: Option<&str>,
        name: Option<&str>,
        events: &mut [StreamEvent],
    ) {
        let id = id.filter(|id| !id.is_empty());
        let name = name.filter(|n| !n.is_empty());
        // The search below walks every held event, so a delta that brings neither the missing id
        // nor the name returns first; otherwise a call that never gets an id costs O(n²).
        let adds =
            |t: &ToolState| (id.is_some() && t.id.is_empty()) || (name.is_some() && !t.named);
        if self
            .tools
            .get(&index)
            .is_none_or(|t| t.complete || !adds(t))
        {
            return;
        }
        let name = name.map(|n| self.tool_names.get(n).map_or(n, String::as_str).to_owned());
        let mut complete = false;
        let queued = self.queue.iter_mut().flat_map(|h| h.events.iter_mut());
        for event in queued.chain(events.iter_mut()) {
            let StreamEvent::BlockStart(start) = event else {
                continue;
            };
            let BlockHeader::ToolCall(header) = &mut start.block else {
                continue;
            };
            if start.index != block {
                continue;
            }
            let mut tc = match start.extras.form.shift_remove(FORM_TOOL_CALL) {
                Some(Value::Object(tc)) => tc,
                _ => Map::new(),
            };
            if let Some(id) = id
                && header.id.is_empty()
            {
                if tc.get("no_id") != Some(&Value::Bool(true)) {
                    tc.insert("id".to_owned(), Value::String(header.id.clone()));
                }
                header.id = id.to_owned();
            }
            if let Some(name) = &name
                && header.name.is_empty()
            {
                if tc.get("no_name") != Some(&Value::Bool(true)) && !tc.contains_key("no_fn") {
                    tc.insert("name".to_owned(), Value::String(header.name.clone()));
                }
                header.name.clone_from(name);
            }
            if !tc.is_empty() {
                start
                    .extras
                    .form
                    .insert(FORM_TOOL_CALL.to_owned(), Value::Object(tc));
            }
            complete = !header.id.is_empty() && !header.name.is_empty();
        }
        if let Some(tool) = self.tools.get_mut(&index) {
            if let Some(id) = id
                && tool.id.is_empty()
            {
                id.clone_into(&mut tool.id);
            }
            tool.named |= name.is_some();
            tool.complete |= complete;
        }
    }
}

fn is_null(value: &RawValue) -> bool {
    value.get().trim() == "null"
}

// The members written as `null` that the full reading keeps verbatim: its declared ones first,
// then the others, each in the order written.
#[derive(Default)]
struct Nulls<'a> {
    declared: Vec<&'a str>,
    other: Vec<&'a str>,
}

impl<'a> Nulls<'a> {
    // `None` for a member that isn't `null`, or whose name a chunk can't carry as written.
    fn add(&mut self, key: &'a str, value: &RawValue, declared: &[&str]) -> Option<()> {
        if !is_null(value) {
            return None;
        }
        if declared.contains(&key) {
            self.declared.push(key);
        } else if !key.is_empty()
            && key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            self.other.push(key);
        } else {
            return None;
        }
        Some(())
    }

    fn into_form(self, form: &mut Map<String, Value>, name: &str) {
        if self.declared.is_empty() && self.other.is_empty() {
            return;
        }
        let nulls = self
            .declared
            .into_iter()
            .chain(self.other)
            .map(|k| (k.to_owned(), Value::Null))
            .collect();
        form.insert(name.to_owned(), Value::Object(nulls));
    }
}

fn give_call_an_id(event: &mut StreamEvent, response_id: &str) {
    let StreamEvent::BlockStart(start) = event else {
        return;
    };
    let BlockHeader::ToolCall(header) = &mut start.block else {
        return;
    };
    if !header.id.is_empty() {
        return;
    }
    header.id = generated_call_id(response_id, start.index);
    let mut tc = match start.extras.form.shift_remove(FORM_TOOL_CALL) {
        Some(Value::Object(tc)) => tc,
        _ => Map::new(),
    };
    if tc.get("no_id") != Some(&Value::Bool(true)) {
        tc.entry("id").or_insert(Value::String(String::new()));
    }
    start
        .extras
        .form
        .insert(FORM_TOOL_CALL.to_owned(), Value::Object(tc));
}

pub(crate) fn generated_call_id(scope: &str, index: impl std::fmt::Display) -> String {
    let scope: String = scope.chars().filter(char::is_ascii_alphanumeric).collect();
    if scope.is_empty() {
        format!("call_kaeso_{index}")
    } else {
        format!("call_kaeso_{scope}_{index}")
    }
}

// A chunk kept whole carries the usage so far in place of its own count, as the chunks the
// decoder reads do.
fn with_usage(mut event: SseEvent, usage: &RawJson) -> SseEvent {
    let replaced =
        serde_json::from_str::<IndexMap<String, &serde_json::value::RawValue>>(&event.data)
            .ok()
            .and_then(|mut chunk| {
                *chunk.get_mut("usage")? = usage.as_raw();
                serde_json::to_string(&chunk).ok()
            });
    if let Some(data) = replaced {
        event.data = data;
    }
    event
}

// A chunk that carries nothing readable, such as Mistral's empty thinking chunk that closes its
// thinking, reaches Chat apps as a raw frame; it must not carry Mistral's content array to them.
fn without_content_parts(mut event: SseEvent) -> SseEvent {
    let Ok(mut chunk) = serde_json::from_str::<Value>(&event.data) else {
        return event;
    };
    let Some(Value::Object(delta)) = chunk.pointer_mut("/choices/0/delta") else {
        return event;
    };
    let Some(Value::Array(parts)) = delta.get("content") else {
        return event;
    };
    let text: Option<String> = parts
        .iter()
        .filter_map(|p| plain_text_part(&RawJson::from_serialize(p).ok()?))
        .reduce(|a, b| a + &b);
    match text {
        Some(text) => delta.insert("content".to_owned(), Value::String(text)),
        None => delta.remove("content"),
    };
    event.data = chunk.to_string();
    event
}

const FORM_NO_DELTA: &str = "nd";

fn is_error_frame(raw: &serde_json::value::RawValue) -> bool {
    if !raw.get().contains("\"error\"") {
        return false;
    }
    #[derive(serde::Deserialize)]
    struct Probe {
        #[serde(default)]
        error: Option<serde::de::IgnoredAny>,
        #[serde(default)]
        object: Option<String>,
        #[serde(default)]
        choices: Option<serde::de::IgnoredAny>,
    }
    serde_json::from_str::<Probe>(raw.get()).is_ok_and(|p| {
        p.error.is_some() || (p.object.as_deref() == Some("error") && p.choices.is_none())
    })
}

pub(crate) fn event_extras_mut(event: &mut StreamEvent) -> Option<&mut Extras> {
    match event {
        StreamEvent::ResponseStart(e) => Some(&mut e.extras),
        StreamEvent::BlockStart(e) => Some(&mut e.extras),
        StreamEvent::BlockDelta(e) => Some(&mut e.extras),
        StreamEvent::BlockStop(e) => Some(&mut e.extras),
        StreamEvent::ResponseDelta(e) => Some(&mut e.extras),
        StreamEvent::ResponseStop(e) => Some(&mut e.extras),
        _ => None,
    }
}

pub(crate) fn event_extras(event: &StreamEvent) -> Option<&Extras> {
    match event {
        StreamEvent::ResponseStart(e) => Some(&e.extras),
        StreamEvent::BlockStart(e) => Some(&e.extras),
        StreamEvent::BlockDelta(e) => Some(&e.extras),
        StreamEvent::BlockStop(e) => Some(&e.extras),
        StreamEvent::ResponseDelta(e) => Some(&e.extras),
        StreamEvent::ResponseStop(e) => Some(&e.extras),
        _ => None,
    }
}

impl StreamDecoder for ChatStreamDecoder {
    fn feed(&mut self, bytes: &[u8]) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if self.inert {
            return out;
        }
        let mut items = Vec::new();
        let result = self.parser.feed_into(bytes, &mut items);
        for item in items {
            self.item(item, &mut out);
        }
        if let Err(e) = result
            && !self.inert
        {
            self.release_all(&mut out);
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
                    self.item(item, &mut out);
                }
            }
            Err(e) => {
                self.release_all(&mut out);
                self.fail(&mut out, e.into());
                return out;
            }
        }
        self.release_all(&mut out);
        if self.inert || self.done {
            self.inert = true;
            return out;
        }
        if self.finished {
            self.report_running_usage(&mut out);
            let mut stop = ResponseStop::new();
            stop.extras = self.extras();
            stop.extras
                .form
                .insert(FORM_NO_DONE.to_owned(), Value::Bool(true));
            out.push(StreamEvent::ResponseStop(stop));
            self.inert = true;
        } else {
            self.fail(
                &mut out,
                KppError::provider(
                    "The provider's OpenAI Chat Completions stream ended before the response was complete.",
                ),
            );
        }
        out
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        if !self.inert {
            self.release_all(&mut out);
            self.report_running_usage(&mut out);
            self.inert = true;
        }
        out
    }
}

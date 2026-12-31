use kaeso_kpp::{BlockHeader, KppError, RawJson, ResponseStart, StreamEvent};
use serde_json::Value;

use super::{EVENT_KEY, Emitted, Engine, SSE_KEY, event_extras, skipped};
use crate::codec::{EncodeCtx, StreamEncoder};
use crate::continuity::REASONING_BLOB_PREFIX;
use crate::cross::{ReplyPolicy, reasoning_reply_policy};
use crate::keepalive::{self, Pacer};
use crate::openai_responses::DIALECT;
use crate::openai_responses::error::replays_failed;
use crate::openai_responses::namespaces::Namespaces;
use crate::openai_responses::node::Node;
use crate::openai_responses::overrides::apply;
use crate::openai_responses::response::{echo_fields, excludes_reasoning};
use crate::sse::{SseEvent, SseItem, write_item};

const ENCRYPTED: &str = "encrypted_content";

pub(crate) struct Encoder {
    engine: Engine,
    exclude_reasoning: bool,
    model: String,
    created_at: u64,
    pacer: Pacer,
    finished: bool,
    seals: Seals,
}

impl Encoder {
    pub(crate) fn new(ctx: &EncodeCtx) -> Encoder {
        let exclude_reasoning = excludes_reasoning(ctx.request.as_deref());
        Encoder {
            engine: Engine::new(
                echo_fields(ctx),
                ctx.created_at.unwrap_or(0),
                Namespaces::of(ctx.request.as_deref()),
            )
            .with_exclude_reasoning(exclude_reasoning)
            .with_pricer(ctx.pricer.clone()),
            exclude_reasoning,
            created_at: ctx.created_at.unwrap_or(0),
            model: ctx
                .request
                .as_deref()
                .map(|r| r.model().to_owned())
                .unwrap_or_default(),
            pacer: Pacer::default(),
            finished: false,
            seals: Seals::default(),
        }
    }

    fn run(&mut self, event: &StreamEvent, out: &mut Vec<u8>) -> Result<(), KppError> {
        let empty = kaeso_kpp::Extras::default();
        let extras = event_extras(event).unwrap_or(&empty);
        let exclude_reasoning = self.exclude_reasoning;
        let seals = &mut self.seals;
        let starts = starts_sealed(event);
        let mut emit = |scope: &str, mut node: Node, seq: i64| -> Result<Emitted, KppError> {
            if skipped(extras, scope) {
                return Ok(Emitted::Skipped(node));
            }
            if !node.has("sequence_number") {
                node.insert("sequence_number", Node::Val(Value::from(seq)));
            }
            apply(extras, DIALECT, scope, &[], &mut node);
            if exclude_reasoning {
                strip_reasoning_from_terminal(&mut node);
            }
            seals.keep(starts, &mut node);
            write_obj(out, &node)?;
            node.remove(EVENT_KEY);
            node.remove(SSE_KEY);
            let sequence = node.get_i64("sequence_number");
            Ok(Emitted::Written(node, sequence))
        };
        self.engine.step(event, &mut emit)
    }
}

// The items of a stream whose reasoning reaches the app sealed, each with its seal once it ends.
// OpenAI's models name the encrypted reasoning when an item starts already, and encrypt it anew for
// the event that ends the stream; the app may take it from either.
#[derive(Default)]
struct Seals(Vec<(String, Option<String>)>);

impl Seals {
    fn keep(&mut self, starts: bool, node: &mut Node) {
        if starts && let Some(mut item) = node.get("item") {
            self.0.push((item.get_str("id").unwrap_or_default(), None));
            if item.get_str(ENCRYPTED).is_some() {
                item.remove(ENCRYPTED);
                node.insert("item", item);
            }
            return;
        }
        if self.0.is_empty() {
            return;
        }
        match node.get_str("type").as_deref() {
            Some("response.output_item.done") => {
                let Some(item) = node.get("item") else { return };
                let id = item.get_str("id").unwrap_or_default();
                if let Some((_, seal)) = self.0.iter_mut().find(|(i, _)| *i == id) {
                    *seal = item
                        .get_str(ENCRYPTED)
                        .filter(|e| e.starts_with(REASONING_BLOB_PREFIX));
                }
            }
            Some("response.completed" | "response.incomplete" | "response.failed") => {
                let Some(mut response) = node.get("response") else {
                    return;
                };
                let Some(output) = response.get("output") else {
                    return;
                };
                let mut items = output.elements();
                for item in items.iter_mut().filter(|i| i.get_str(ENCRYPTED).is_some()) {
                    let id = item.get_str("id").unwrap_or_default();
                    match self.0.iter().find(|(i, _)| *i == id) {
                        Some((_, Some(seal))) => item.insert(ENCRYPTED, Node::str(seal)),
                        Some((_, None)) => item.remove(ENCRYPTED),
                        None => {}
                    }
                }
                response.insert("output", Node::Arr(items));
                node.insert("response", response);
            }
            _ => {}
        }
    }
}

fn starts_sealed(event: &StreamEvent) -> bool {
    matches!(event, StreamEvent::BlockStart(b)
        if matches!(&b.block, BlockHeader::Reasoning(h)
            if reasoning_reply_policy(h.origin.as_ref(), DIALECT) == ReplyPolicy::Seal))
}

fn strip_reasoning_from_terminal(node: &mut Node) {
    if !matches!(
        node.get_str("type").as_deref(),
        Some("response.completed" | "response.incomplete")
    ) {
        return;
    }
    let Some(mut response) = node.get("response") else {
        return;
    };
    let Some(mut output) = response.get("output") else {
        return;
    };
    if let Ok(Value::Array(items)) = output.to_value() {
        let had_reasoning = items
            .iter()
            .any(|item| item.get("type").and_then(Value::as_str) == Some("reasoning"));
        if had_reasoning {
            let filtered: Vec<Node> = items
                .into_iter()
                .filter(|item| item.get("type").and_then(Value::as_str) != Some("reasoning"))
                .map(Node::Val)
                .collect();
            output = Node::Arr(filtered);
            response.insert("output", output);
            node.insert("response", response);
        }
    }
}

pub(super) fn write_node(out: &mut Vec<u8>, mut node: Node) -> Result<(), KppError> {
    let name = if node.has(EVENT_KEY) {
        let name = node.get_str(EVENT_KEY);
        node.remove(EVENT_KEY);
        name
    } else {
        node.get_str("type")
    };
    let framing = node.get(SSE_KEY).and_then(|n| n.to_value().ok());
    node.remove(SSE_KEY);
    let data = serde_json::to_string(&node).map_err(|e| {
        KppError::provider(format!(
            "Kaeso could not serialize a stream event ({e}). This is a bug in Kaeso; please report it."
        ))
    })?;
    let mut event = SseEvent::new(name.as_deref(), data);
    if let Some(framing) = framing {
        crate::sse::set_framing(&mut event, &framing);
    }
    write_item(out, &SseItem::Event(event));
    Ok(())
}

// `write_node` without copying the node when it is an object: the same event name, framing and
// data, the data serialized without the two marker keys instead of from a copy that lost them.
fn write_obj(out: &mut Vec<u8>, node: &Node) -> Result<(), KppError> {
    let Node::Obj(entries) = node else {
        return write_node(out, node.clone());
    };
    let name = if entries.contains_key(EVENT_KEY) {
        node.get_str(EVENT_KEY)
    } else {
        node.get_str("type")
    };
    let framing = entries.get(SSE_KEY).and_then(|n| n.to_value().ok());
    let data = serde_json::to_string(&Unmarked(entries)).map_err(|e| {
        KppError::provider(format!(
            "Kaeso could not serialize a stream event ({e}). This is a bug in Kaeso; please report it."
        ))
    })?;
    let mut event = SseEvent::new(name.as_deref(), data);
    if let Some(framing) = framing {
        crate::sse::set_framing(&mut event, &framing);
    }
    write_item(out, &SseItem::Event(event));
    Ok(())
}

struct Unmarked<'a>(&'a indexmap::IndexMap<String, Node>);

impl serde::Serialize for Unmarked<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let kept = self
            .0
            .iter()
            .filter(|(k, _)| *k != EVENT_KEY && *k != SSE_KEY);
        let mut map = serializer.serialize_map(Some(kept.clone().count()))?;
        for (k, v) in kept {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

pub(super) fn write_extra(
    out: &mut Vec<u8>,
    raw: &RawJson,
) -> Result<(Option<i64>, bool), KppError> {
    #[derive(serde::Deserialize)]
    struct SequenceOnly {
        sequence_number: Option<i64>,
    }
    let written = crate::sse::write_frame_extra(out, raw.as_raw()).map_err(|e| {
        KppError::provider(format!(
            "Kaeso could not write a stream event it kept: {e}. This is a bug in Kaeso; please report it."
        ))
    })?;
    Ok(match written {
        crate::sse::WrittenFrame::Comment => (None, false),
        crate::sse::WrittenFrame::Event(data) => {
            let seq = data
                .and_then(|d| serde_json::from_str::<SequenceOnly>(d.get()).ok())
                .and_then(|d| d.sequence_number);
            (seq, true)
        }
    })
}

impl StreamEncoder for Encoder {
    fn encode(&mut self, event: &StreamEvent) -> Result<Vec<u8>, KppError> {
        let mut out = self.encode_event(event)?;
        if !self.engine.terminated() {
            self.pacer
                .pace(event, DIALECT, &mut out, keepalive::COMMENT_FRAME);
        }
        Ok(out)
    }

    fn finish(&mut self) -> Result<Vec<u8>, KppError> {
        self.finished = true;
        Ok(Vec::new())
    }

    fn keepalive(&mut self) -> Vec<u8> {
        if self.finished || self.engine.terminated() {
            return Vec::new();
        }
        self.pacer.reset();
        keepalive::COMMENT_FRAME.to_vec()
    }
}

impl Encoder {
    fn encode_event(&mut self, event: &StreamEvent) -> Result<Vec<u8>, KppError> {
        let mut out = Vec::new();
        if let StreamEvent::Extra(item) = event {
            if item.origin.is(DIALECT) {
                let (seq, is_event) = write_extra(&mut out, &item.raw)?;
                if is_event {
                    self.engine.saw_sequence(seq);
                }
            }
            return Ok(out);
        }
        let needs_start = matches!(
            event,
            StreamEvent::BlockStart(_)
                | StreamEvent::BlockDelta(_)
                | StreamEvent::BlockStop(_)
                | StreamEvent::ResponseDelta(_)
                | StreamEvent::ResponseStop(_)
        );
        if needs_start && !self.engine.started() {
            let start = StreamEvent::ResponseStart(ResponseStart::new(
                format!("resp_kaeso_{}", self.created_at),
                self.model.clone(),
            ));
            self.run(&start, &mut out)?;
        }
        self.run(event, &mut out)?;
        if let StreamEvent::Error(err) = event
            && !replays_failed(err)
        {
            write_obj(&mut out, &self.engine.failed(&self.model, err))?;
        }
        Ok(out)
    }
}

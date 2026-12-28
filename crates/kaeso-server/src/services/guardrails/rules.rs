use std::collections::{BTreeMap, HashMap};

use kaeso_codecs::raw_text::Piece;
use kaeso_core::masking::{LogMask, Masker, Restorer, RuleAction, Scanner, StreamRestore};
use kaeso_kpp::{
    Block, Delta, Extras, GenerateRequest, RawJson, Reply, Request, Response, StreamEvent,
};

use super::endpoints::{self, Slot};
use super::passed_on;
use crate::model_api::hooks::Outcome;

/// What built-in rules found in a request, for its verdict, its log and its reply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Masked {
    /// How many values of each kind they found, such as `api_key`.
    pub found: BTreeMap<String, u32>,
    /// Each kind's detector and action, for the metrics.
    pub actions: BTreeMap<String, (String, RuleAction)>,
    /// The kind of the first value a blocking rule found.
    pub blocked: Option<String>,
    /// Whether the request holds more values than the rules keep.
    pub too_many: bool,
    /// Whether any value was replaced in the request.
    pub changed: bool,
    /// The values the log masks, each with its placeholder.
    pub logged: Vec<(String, String)>,
    pub restorer: Option<Restorer>,
}

// Arguments written as text stay JSON, and a number a rule masks becomes a string.
fn mask_piece(m: &mut Masker<'_>, piece: Piece<'_>) -> Option<String> {
    match piece {
        Piece::Json(json) => m.json(json),
        Piece::Text(text) | Piece::Number(text) => m.text(text),
        _ => None,
    }
}

fn mask_text_of(m: &mut Masker<'_>, text: &mut String) -> bool {
    m.text(text).map(|out| *text = out).is_some()
}

fn mask_json_of(m: &mut Masker<'_>, raw: &mut RawJson) -> bool {
    m.json(raw.get())
        .and_then(|out| RawJson::from_string(out).ok())
        .map(|json| *raw = json)
        .is_some()
}

fn mask_blocks(m: &mut Masker<'_>, blocks: &mut [Block]) -> bool {
    let mut changed = false;
    for block in blocks {
        changed |= match block {
            Block::Text(t) => mask_text_of(m, &mut t.text),
            Block::Refusal(r) => mask_text_of(m, &mut r.text),
            Block::ToolCall(c) => mask_json_of(m, &mut c.arguments),
            Block::Json(j) => mask_json_of(m, &mut j.data),
            Block::ToolResult(r) => mask_blocks(m, &mut r.content),
            _ => false,
        };
        changed |= passed_on::rewrite_block(block, &mut |piece| mask_piece(m, piece));
    }
    changed
}

/// Scans what a request says: the system prompt, the messages, tool results, tool call arguments
/// and the text in items and fields Kaeso passes on as the app wrote them. Masks what the rules
/// mask; media, reasoning, settings and tool definitions stay as they are.
pub fn mask_request(scanner: &Scanner, g: &mut GenerateRequest) -> Masked {
    let mut m = scanner.masker();
    let mut changed = mask_blocks(&mut m, &mut g.system);
    for message in &mut g.messages {
        changed |= mask_blocks(&mut m, &mut message.blocks);
        changed |=
            passed_on::rewrite_message(&mut message.extras, &mut |piece| mask_piece(&mut m, piece));
    }
    changed |= passed_on::rewrite_root(&mut g.extras, &mut |piece| mask_piece(&mut m, piece));
    masked(m, changed)
}

fn masked(m: Masker<'_>, changed: bool) -> Masked {
    Masked {
        found: m.found.iter().map(|(k, f)| (k.clone(), f.count)).collect(),
        actions: m
            .found
            .iter()
            .filter_map(|(k, f)| f.action.map(|a| (k.clone(), (f.detector.clone(), a))))
            .collect(),
        blocked: m.blocked.clone(),
        too_many: m.too_many,
        changed,
        restorer: m.restorer(),
        logged: m.into_logged(),
    }
}

/// Scans the text of any request guardrails check and masks what the rules mask: a
/// conversation as `mask_request` does, and of the others every text `endpoints` lists.
pub fn mask(scanner: &Scanner, req: &mut Request) -> Masked {
    if let Request::Generate(g) | Request::CountTokens(g) = req {
        return mask_request(scanner, g);
    }
    let mut m = scanner.masker();
    let mut changed = false;
    for group in endpoints::slots(req) {
        for slot in group.slots {
            match slot {
                Slot::Text(t) => {
                    if let Some(out) = m.text(t) {
                        *t = out;
                        changed = true;
                    }
                }
                Slot::Json(raw) => {
                    if let Some(out) = m.json(raw.get())
                        && let Ok(json) = RawJson::from_string(out)
                    {
                        *raw = json;
                        changed = true;
                    }
                }
                Slot::Blocks(blocks) => changed |= mask_blocks(&mut m, blocks),
                Slot::Fixed => {}
            }
        }
    }
    changed |= passed_on::rewrite_beside(req, &mut |piece| mask_piece(&mut m, piece));
    masked(m, changed)
}

/// How the app's error names what a blocking rule found; never the value.
pub fn what(kind: &str) -> String {
    match kind {
        "api_key" => "it contains an API key".to_owned(),
        "private_key" => "it contains a private key".to_owned(),
        "token" => "it contains a JSON Web Token".to_owned(),
        "email" => "it contains an email address".to_owned(),
        "phone" => "it contains a phone number".to_owned(),
        "iban" => "it contains an IBAN".to_owned(),
        "card" => "it contains a payment card number".to_owned(),
        "ip" => "it contains an IP address".to_owned(),
        other => format!("it matches the pattern `{other}`"),
    }
}

fn restore_blocks(r: &Restorer, blocks: &mut [Block]) {
    for block in blocks {
        match block {
            Block::Text(t) => t.text = r.restore(&t.text),
            Block::ToolCall(c) => {
                let restored = r.restore_json(c.arguments.get());
                if let Ok(json) = RawJson::from_string(restored) {
                    c.arguments = json;
                }
            }
            _ => {}
        }
    }
}

/// Puts the masked values back into a whole reply.
pub fn restore_reply(r: &Restorer, reply: &mut Response) {
    restore_blocks(r, &mut reply.blocks);
}

/// How the app's error says that a request holds more values than the rules keep.
pub fn too_many() -> String {
    format!(
        "it holds more than {} values the guardrail looks for",
        kaeso_core::masking::MAX_VALUES
    )
}

/// What the log replaces in a request's content: the values built-in rules found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LogMasks {
    #[default]
    None,
    /// Each value with its placeholder.
    Values(Vec<(String, String)>),
    /// There were more values than the rules keep, so the log keeps none of the content.
    TooMany,
}

impl LogMasks {
    pub fn add(&mut self, values: Vec<(String, String)>, too_many: bool) {
        match self {
            _ if too_many => *self = LogMasks::TooMany,
            LogMasks::None if !values.is_empty() => *self = LogMasks::Values(values),
            LogMasks::Values(all) => {
                // A later guardrail reads the text with the earlier ones' placeholders in it, and
                // the log keeps the text as the app sent it.
                let earlier = Restorer::of(all);
                for (value, placeholder) in values {
                    let sent = earlier.restore(&value);
                    if sent != value {
                        all.push((sent, placeholder.clone()));
                    }
                    all.push((value, placeholder));
                }
            }
            LogMasks::None | LogMasks::TooMany => {}
        }
    }
}

// Everything the log stores that a value the request held can stand in: the model repeats what
// it was sent in its reasoning, a provider in its errors.
#[derive(Default)]
struct Logged {
    body: Option<bytes::Bytes>,
    variables: Option<String>,
    reply: Option<Response>,
    media_reply: Option<Reply>,
    streamed_media: Option<serde_json::Value>,
    error: Option<String>,
    fallbacks: Vec<crate::model_api::hooks::FellBack>,
}

type Mask<'m> = &'m mut dyn FnMut(&str, bool) -> Option<String>;

fn mask_text(text: &mut String, mask: Mask<'_>) {
    if let Some(masked) = mask(text, false) {
        *text = masked;
    }
}

fn mask_json(raw: &mut RawJson, mask: Mask<'_>) {
    let Some(masked) = mask(raw.get(), true) else {
        return;
    };
    // What still isn't JSON is kept as a string: the log never keeps the value.
    if let Ok(json) = RawJson::from_string(masked.clone())
        .or_else(|_| RawJson::from_string(serde_json::Value::String(masked).to_string()))
    {
        *raw = json;
    }
}

fn mask_extras(extras: &mut Extras, mask: Mask<'_>) {
    for field in extras.fields.values_mut() {
        mask_json(field, mask);
    }
}

fn mask_logged_blocks(blocks: &mut [Block], mask: Mask<'_>) {
    for block in blocks {
        match block {
            Block::Text(t) => {
                mask_text(&mut t.text, mask);
                for citation in &mut t.citations {
                    mask_json(&mut citation.raw, mask);
                }
                mask_extras(&mut t.extras, mask);
            }
            Block::Refusal(r) => {
                mask_text(&mut r.text, mask);
                mask_extras(&mut r.extras, mask);
            }
            Block::Reasoning(r) => {
                for text in r.summary.iter_mut().chain(&mut r.text) {
                    mask_text(text, mask);
                }
                mask_extras(&mut r.extras, mask);
            }
            Block::ToolCall(c) => {
                mask_json(&mut c.arguments, mask);
                mask_extras(&mut c.extras, mask);
            }
            Block::ToolResult(r) => {
                mask_logged_blocks(&mut r.content, mask);
                mask_extras(&mut r.extras, mask);
            }
            Block::Audio(a) => {
                if let Some(transcript) = &mut a.transcript {
                    mask_text(transcript, mask);
                }
            }
            Block::Unknown(u) => mask_json(&mut u.raw, mask),
            Block::Json(j) => mask_json(&mut j.data, mask),
            _ => {}
        }
    }
}

fn mask_media(reply: &mut Reply, mask: Mask<'_>) {
    match reply {
        Reply::Image(r) => {
            for prompt in r
                .images
                .iter_mut()
                .filter_map(|i| i.revised_prompt.as_mut())
            {
                mask_text(prompt, mask);
            }
        }
        Reply::Video(job) => {
            if let Some(prompt) = &mut job.prompt {
                mask_text(prompt, mask);
            }
        }
        Reply::Rerank(r) => {
            for document in r.results.iter_mut().filter_map(|r| r.document.as_mut()) {
                mask_text(&mut document.text, mask);
                mask_extras(&mut document.extras, mask);
            }
        }
        Reply::Transcription(r) => {
            mask_text(&mut r.text, mask);
            for segment in &mut r.segments {
                mask_text(&mut segment.text, mask);
            }
            for word in &mut r.words {
                mask_text(&mut word.text, mask);
            }
        }
        _ => {}
    }
}

impl Logged {
    fn visit(&mut self, mask: Mask<'_>) {
        // A body that isn't text was never scanned as text either.
        let body = self.body.as_deref().and_then(|b| str::from_utf8(b).ok());
        if let Some(text) = body
            && let Some(masked) = mask(text, text.trim_start().starts_with(['{', '[']))
        {
            self.body = Some(masked.into());
        }
        if let Some(variables) = &mut self.variables
            && let Some(masked) = mask(variables, true)
        {
            *variables = masked;
        }
        if let Some(reply) = &mut self.reply {
            mask_logged_blocks(&mut reply.blocks, mask);
            mask_extras(&mut reply.extras, mask);
        }
        if let Some(reply) = &mut self.media_reply {
            mask_media(reply, mask);
        }
        let images = self
            .streamed_media
            .as_mut()
            .and_then(|r| r.pointer_mut("/image/images")?.as_array_mut());
        for image in images.into_iter().flatten() {
            if let Some(serde_json::Value::String(prompt)) = image.get_mut("revised_prompt") {
                mask_text(prompt, mask);
            }
        }
        for message in self
            .error
            .iter_mut()
            .chain(self.fallbacks.iter_mut().map(|f| &mut f.error_message))
        {
            mask_text(message, mask);
        }
    }
}

/// Keeps the values built-in rules found out of what the request log stores. Large content, or
/// many values, are masked on a blocking thread.
pub async fn mask_logged(o: &mut Outcome) {
    let masks = std::mem::take(&mut o.log_masks);
    if masks == LogMasks::None {
        return;
    }
    let mut logged = Logged {
        body: o.request_body.take(),
        variables: o.prompt.as_mut().and_then(|p| p.variables.take()),
        reply: o.reply.take(),
        media_reply: o.media_reply.take(),
        streamed_media: None,
        error: o.error_message.take(),
        fallbacks: std::mem::take(&mut o.fallbacks),
    };
    // Masked, the body's parts are others.
    o.request_cuts = crate::services::log_parts::Cuts::Unread;
    let streamed = o.media_reply_logged.take();
    let LogMasks::Values(values) = masks else {
        // It was refused before it reached a provider, and the refusal names no value.
        (o.error_message, o.fallbacks) = (logged.error, logged.fallbacks);
        return;
    };
    let mut bytes = streamed.as_ref().map_or(0, String::len) + values.len();
    logged.visit(&mut |text, _| {
        bytes += text.len();
        None
    });
    let request_id = o.request_id;
    let done = crate::model_api::pipeline::off_thread(bytes, move || {
        // Only an image's stream names a prompt; the rest of it is media, not worth reading.
        let (prompts, other) = match streamed {
            Some(s) if s.contains("\"revised_prompt\"") => (serde_json::from_str(&s).ok(), None),
            other => (None, other),
        };
        logged.streamed_media = prompts;
        LogMask::new(&values)
            .apply(&mut logged, Logged::visit)
            .then(|| {
                let streamed = logged.streamed_media.take().map(|r| r.to_string());
                (logged, streamed.or(other))
            })
    });
    let Ok(Some((logged, streamed))) = done.await else {
        tracing::warn!(%request_id, "cannot mask a request's content for the log; it is logged without it");
        return;
    };
    o.request_body = logged.body;
    if let Some(prompt) = &mut o.prompt {
        prompt.variables = logged.variables;
    }
    o.reply = logged.reply;
    o.media_reply = logged.media_reply;
    o.media_reply_logged = streamed;
    o.error_message = logged.error;
    o.fallbacks = logged.fallbacks;
}

/// Restores placeholders in a stream's text, block by block. A block's text that may end in
/// part of a placeholder waits for the next piece, and goes out at the block's end.
#[derive(Debug)]
pub struct Restoring {
    restorer: Restorer,
    blocks: HashMap<u32, StreamRestore>,
}

impl Restoring {
    pub fn new(restorer: Restorer) -> Restoring {
        Restoring {
            restorer,
            blocks: HashMap::new(),
        }
    }

    pub fn apply(&mut self, events: Vec<StreamEvent>) -> Vec<StreamEvent> {
        let mut out = Vec::with_capacity(events.len());
        for mut event in events {
            match &mut event {
                StreamEvent::BlockDelta(d) => {
                    if let Delta::Text(text) = &mut d.delta {
                        let s = self
                            .blocks
                            .entry(d.index)
                            .or_insert_with(|| self.restorer.stream());
                        *text = s.push(text);
                        if text.is_empty() {
                            continue;
                        }
                    }
                }
                StreamEvent::BlockStop(stop) => {
                    if let Some(mut s) = self.blocks.remove(&stop.index) {
                        let rest = s.finish();
                        if !rest.is_empty() {
                            out.push(StreamEvent::BlockDelta(kaeso_kpp::BlockDelta::new(
                                stop.index,
                                Delta::Text(rest),
                            )));
                        }
                    }
                }
                _ => {}
            }
            out.push(event);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

    use super::*;
    use kaeso_core::masking::{Detector, Rules};
    use kaeso_kpp::{BlockDelta, BlockStop, Message, Role};

    fn scanner(restore: bool) -> Scanner {
        Rules {
            detectors: [
                (Detector::Email, RuleAction::Mask),
                (Detector::Secrets, RuleAction::Mask),
                (Detector::Card, RuleAction::Block),
            ]
            .into_iter()
            .collect(),
            restore,
            ..Rules::default()
        }
        .compile()
        .unwrap()
    }

    fn mask_reply(values: &[(String, String)], reply: &mut Response) {
        let mut logged = Logged {
            reply: Some(std::mem::take(reply)),
            ..Logged::default()
        };
        assert!(LogMask::new(values).apply(&mut logged, Logged::visit));
        *reply = logged.reply.unwrap();
    }

    const ADA: &str = "ada@example.com";

    async fn logged(mut o: Outcome) -> Outcome {
        o.log_masks
            .add(vec![(ADA.to_owned(), "[EMAIL_1]".to_owned())], false);
        mask_logged(&mut o).await;
        o
    }

    fn outcome() -> Outcome {
        crate::model_api::pipeline::blank_outcome(kaeso_core::id::RequestId::new())
    }

    // The parts found while the request was decoded are places in the text before it was masked.
    #[tokio::test]
    async fn a_masked_body_is_cut_into_parts_again() {
        use crate::services::log_parts::{self, Cuts};
        let body = format!(
            r#"{{"messages":[{{"content":"{ADA} {}"}}]}}"#,
            "x".repeat(600)
        );
        let read = log_parts::read(body.into(), &["messages"], None);
        assert!(read.split.is_some());
        let mut o = outcome();
        o.request_body = Some(read.text);
        o.request_cuts = read.split.into();
        let o = logged(o).await;
        assert!(matches!(o.request_cuts, Cuts::Unread));
        let kept = o.request_body.unwrap();
        assert!(kept.starts_with(br#"{"messages":[{"content":"[EMAIL_1] x"#));
    }

    #[tokio::test]
    async fn the_log_masks_a_value_wherever_a_reply_repeats_it() {
        let mut reply = Response::new(
            "r",
            "m",
            vec![
                Block::text(format!("To {ADA}")),
                Block::Refusal(kaeso_kpp::RefusalBlock::new(format!("No mail to {ADA}"))),
                Block::tool_result("c", vec![Block::text(format!("Sent to {ADA}"))], false),
            ],
        );
        let raw = RawJson::from_string(format!(r#"{{"to":"{ADA}"}}"#)).unwrap();
        let mut reasoning = kaeso_kpp::ReasoningBlock::new(kaeso_kpp::DialectId::AnthropicMessages);
        reasoning.text.push(format!("They mean {ADA}"));
        reasoning.summary.push(format!("Mail for {ADA}"));
        reply.blocks.push(Block::Reasoning(reasoning));
        reply.extras.fields.insert("instructions".to_owned(), raw);
        let mut o = outcome();
        o.reply = Some(reply);
        o.error_message = Some(format!("cannot reach {ADA}"));
        let o = logged(o).await;
        let kept = serde_json::to_string(&o.reply).unwrap();
        assert_eq!(kept.matches("[EMAIL_1]").count(), 6, "{kept}");
        assert!(!kept.contains(ADA), "{kept}");
        assert_eq!(o.error_message.as_deref(), Some("cannot reach [EMAIL_1]"));
    }

    #[tokio::test]
    async fn the_log_masks_a_value_in_replies_that_are_no_conversation() {
        let mut image =
            kaeso_kpp::GeneratedImage::new(kaeso_kpp::Source::text("text/plain", "drawn"));
        image.revised_prompt = Some(format!("A card for {ADA}"));
        let image = Reply::Image(kaeso_kpp::ImageResponse::new("m", vec![image]));
        let ranked = kaeso_kpp::RerankResult::new(0, 0.5)
            .with_document(kaeso_kpp::RerankDocument::new(format!("From {ADA}")));
        let rerank = Reply::Rerank(kaeso_kpp::RerankResponse::new("m", vec![ranked]));
        let streamed = serde_json::to_string(&image).unwrap();
        for reply in [image, rerank] {
            let mut o = outcome();
            o.media_reply = Some(reply);
            o.media_reply_logged = Some(streamed.clone());
            let o = logged(o).await;
            for kept in [
                serde_json::to_string(&o.media_reply).unwrap(),
                o.media_reply_logged.unwrap(),
            ] {
                assert!(kept.contains("[EMAIL_1]") && !kept.contains(ADA), "{kept}");
            }
        }
    }

    #[test]
    fn a_later_guardrails_value_is_masked_as_the_app_sent_it() {
        let mut masks = LogMasks::None;
        masks.add(vec![(ADA.to_owned(), "[EMAIL_1]".to_owned())], false);
        masks.add(
            vec![(
                "Customer: Ada [EMAIL_1]".to_owned(),
                "[CUSTOMER_1]".to_owned(),
            )],
            false,
        );
        let LogMasks::Values(values) = masks else {
            panic!()
        };
        let mut reply = Response::new(
            "r",
            "m",
            vec![Block::text(format!(
                "Customer: Ada {ADA}; Customer: Ada [EMAIL_1]"
            ))],
        );
        mask_reply(&values, &mut reply);
        let Block::Text(t) = &reply.blocks[0] else {
            panic!()
        };
        assert_eq!(t.text, "[CUSTOMER_1]; [CUSTOMER_1]");
    }

    #[test]
    fn requests_are_masked_in_text_tool_calls_and_tool_results_but_not_tool_definitions() {
        let mut g = GenerateRequest::new("m")
            .with_system("Reply to ada@example.com")
            .with_message(Message::new(
                Role::Assistant,
                vec![Block::tool_call(
                    "c1",
                    "send",
                    RawJson::from_string(r#"{"to":"ada@example.com"}"#.to_owned()).unwrap(),
                )],
            ))
            .with_message(Message::new(
                Role::User,
                vec![Block::tool_result(
                    "c1",
                    vec![Block::text("sent to bob@example.com")],
                    false,
                )],
            ));
        let mut tool = kaeso_kpp::FunctionTool::new("send", Some(RawJson::empty_object()));
        tool.description = Some("Mail ada@example.com".to_owned());
        g.tools.push(kaeso_kpp::ToolDef::Function(tool));
        let masked = mask_request(&scanner(true), &mut g);
        assert!(masked.changed);
        assert_eq!(masked.found["email"], 3);
        let Block::Text(t) = &g.system[0] else {
            panic!()
        };
        assert_eq!(t.text, "Reply to [EMAIL_1]");
        let Block::ToolCall(c) = &g.messages[0].blocks[0] else {
            panic!()
        };
        assert_eq!(c.arguments.get(), r#"{"to":"[EMAIL_1]"}"#);
        let Block::ToolResult(r) = &g.messages[1].blocks[0] else {
            panic!()
        };
        let Block::Text(t) = &r.content[0] else {
            panic!()
        };
        assert_eq!(t.text, "sent to [EMAIL_2]");
        let kaeso_kpp::ToolDef::Function(tool) = &g.tools[0] else {
            panic!()
        };
        assert_eq!(tool.description.as_deref(), Some("Mail ada@example.com"));
        assert_eq!(
            masked.actions["email"],
            ("email".to_owned(), RuleAction::Mask)
        );

        let mut reply = Response::new(
            "r",
            "m",
            vec![
                Block::text("Done for [EMAIL_1] and [EMAIL_2]."),
                Block::tool_call(
                    "c2",
                    "send",
                    RawJson::from_string(r#"{"to":"[EMAIL_1]"}"#.to_owned()).unwrap(),
                ),
            ],
        );
        restore_reply(masked.restorer.as_ref().unwrap(), &mut reply);
        let Block::Text(t) = &reply.blocks[0] else {
            panic!()
        };
        assert_eq!(t.text, "Done for ada@example.com and bob@example.com.");
        let Block::ToolCall(c) = &reply.blocks[1] else {
            panic!()
        };
        assert_eq!(c.arguments.get(), r#"{"to":"ada@example.com"}"#);
        mask_reply(&masked.logged, &mut reply);
        let Block::Text(t) = &reply.blocks[0] else {
            panic!()
        };
        assert_eq!(t.text, "Done for [EMAIL_1] and [EMAIL_2].");
    }

    #[test]
    fn a_card_number_restored_as_a_number_is_masked_again_in_the_log() {
        let scanner = Rules {
            detectors: [(Detector::Card, RuleAction::Mask)].into_iter().collect(),
            restore: true,
            ..Rules::default()
        }
        .compile()
        .unwrap();
        let mut g = GenerateRequest::new("m").with_message(Message::new(
            Role::Assistant,
            vec![Block::tool_call(
                "c1",
                "pay",
                RawJson::from_string(r#"{"card":4111111111111111}"#.to_owned()).unwrap(),
            )],
        ));
        let masked = mask_request(&scanner, &mut g);
        let call = |args: &str| {
            Response::new(
                "r",
                "m",
                vec![Block::tool_call(
                    "c2",
                    "pay",
                    RawJson::from_string(args.to_owned()).unwrap(),
                )],
            )
        };
        let args = |r: &Response| {
            let Block::ToolCall(c) = &r.blocks[0] else {
                panic!()
            };
            c.arguments.get().to_owned()
        };
        let mut reply = call(r#"{"card":"[CARD_1]","note":"card [CARD_1]"}"#);
        restore_reply(masked.restorer.as_ref().unwrap(), &mut reply);
        assert_eq!(
            args(&reply),
            r#"{"card":4111111111111111,"note":"card 4111111111111111"}"#
        );
        mask_reply(&masked.logged, &mut reply);
        assert_eq!(
            args(&reply),
            r#"{"card":"[CARD_1]","note":"card [CARD_1]"}"#
        );
        let logged = |body: &'static str| {
            let mut logged = Logged {
                body: Some(body.into()),
                ..Logged::default()
            };
            assert!(LogMask::new(&masked.logged).apply(&mut logged, Logged::visit));
            logged.body.unwrap()
        };
        assert_eq!(
            logged(r#"{"input":{"card":4111111111111111}}"#),
            r#"{"input":{"card":"[CARD_1]"}}"#
        );
        assert_eq!(logged("card=4111111111111111"), "card=[CARD_1]");
    }

    #[test]
    fn a_blocking_rule_names_its_kind_and_never_the_value() {
        let mut g = GenerateRequest::new("m").with_message(Message::new(
            Role::User,
            vec![Block::text("4111 1111 1111 1111")],
        ));
        let masked = mask_request(&scanner(false), &mut g);
        assert_eq!(masked.blocked.as_deref(), Some("card"));
        assert!(!masked.changed);
        assert!(masked.restorer.is_none());
        for (kind, said) in [
            ("api_key", "it contains an API key"),
            ("private_key", "it contains a private key"),
            ("token", "it contains a JSON Web Token"),
            ("email", "it contains an email address"),
            ("phone", "it contains a phone number"),
            ("iban", "it contains an IBAN"),
            ("card", "it contains a payment card number"),
            ("ip", "it contains an IP address"),
            ("order_id", "it matches the pattern `order_id`"),
        ] {
            assert_eq!(what(kind), said);
        }
    }

    #[test]
    fn a_stream_is_restored_across_chunks_and_flushed_at_the_block_end() {
        let mut g = GenerateRequest::new("m").with_message(Message::new(
            Role::User,
            vec![Block::text("ada@example.com")],
        ));
        let masked = mask_request(&scanner(true), &mut g);
        let mut r = Restoring::new(masked.restorer.unwrap());
        let delta = |i: u32, t: &str| {
            StreamEvent::BlockDelta(BlockDelta::new(i, Delta::Text(t.to_owned())))
        };
        let text = |events: &[StreamEvent]| -> String {
            events
                .iter()
                .filter_map(|e| match e {
                    StreamEvent::BlockDelta(d) => match &d.delta {
                        Delta::Text(t) => Some(t.clone()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        };
        let mut out = Vec::new();
        out.extend(r.apply(vec![delta(0, "Hi [EMA")]));
        out.extend(r.apply(vec![delta(0, "IL_1], bye [EM")]));
        assert_eq!(text(&out), "Hi ada@example.com, bye ");
        out.extend(r.apply(vec![
            delta(1, "other block"),
            StreamEvent::BlockStop(BlockStop::new(0)),
            delta(0, "x"),
            StreamEvent::BlockDelta(BlockDelta::new(
                0,
                Delta::ToolArguments("[EMAIL_1]".to_owned()),
            )),
        ]));
        assert_eq!(text(&out), "Hi ada@example.com, bye other block[EMx");
        assert!(
            matches!(out.last(), Some(StreamEvent::BlockDelta(d)) if d.delta == Delta::ToolArguments("[EMAIL_1]".to_owned()))
        );
    }
}

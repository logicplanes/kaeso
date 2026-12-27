use kaeso_codecs::raw_text::Piece;
use kaeso_core::assembler::Replaced;
use kaeso_kpp::{Block, Extras, GenerateRequest, Message, RawJson, Response, Role, Source};
use serde::{Deserialize, Serialize};

use super::{Phase, passed_on};

/// What Kaeso posts to a guardrail.
#[derive(Clone, Debug, Serialize)]
pub struct Asked<'a> {
    pub id: &'a str,
    pub phase: Phase,
    pub endpoint: super::endpoints::Endpoint,
    pub request_id: &'a str,
    pub organization: &'a str,
    pub project: Option<&'a str>,
    pub key: Option<&'a str>,
    pub member: Option<&'a str>,
    pub service_account: Option<&'a str>,
    pub model: &'a str,
    pub format: &'a str,
    pub source: &'a str,
    pub messages: Vec<Said>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<Said>,
}

/// One message of a conversation, or a reply, as roles with their parts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = GuardrailMessage, description = "A message of a conversation, or a reply, with its parts.")]
pub struct Said {
    #[doc = "`system`, `user` or `assistant`."]
    #[schema(example = "user")]
    pub role: String,
    #[doc = "Its parts, in order."]
    pub content: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
#[schema(as = GuardrailPart, description = "A part of a message: text, a tool call or result, or media as its type and\n\
    size.")]
pub enum Part {
    #[doc = "Text."]
    Text {
        #[doc = "The text."]
        text: String,
    },
    #[doc = "A model's refusal."]
    Refusal {
        #[doc = "The refusal's text."]
        text: String,
    },
    #[doc = "A call of a tool."]
    ToolCall {
        #[doc = "The call's id."]
        id: String,
        #[doc = "The tool's name."]
        name: String,
        #[doc = "The arguments as JSON text."]
        arguments: String,
    },
    #[doc = "The result of a tool call."]
    ToolResult {
        #[doc = "The id of the call it answers."]
        call_id: String,
        #[doc = "Whether the tool failed."]
        #[serde(default)]
        is_error: bool,
        #[doc = "The result's parts."]
        #[schema(no_recursion)]
        content: Vec<Part>,
    },
    #[doc = "An image, as its type and size."]
    Image {
        #[doc = "Its media type, when known."]
        #[serde(default)]
        media_type: Option<String>,
        #[doc = "Its size in bytes, when it was sent inline."]
        #[serde(default)]
        size: Option<u64>,
    },
    #[doc = "Audio, as its type and size."]
    Audio {
        #[doc = "Its media type, when known."]
        #[serde(default)]
        media_type: Option<String>,
        #[doc = "Its size in bytes, when it was sent inline."]
        #[serde(default)]
        size: Option<u64>,
    },
    #[doc = "A video, as its type and size."]
    Video {
        #[doc = "Its media type, when known."]
        #[serde(default)]
        media_type: Option<String>,
        #[doc = "Its size in bytes, when it was sent inline."]
        #[serde(default)]
        size: Option<u64>,
    },
    #[doc = "A document, as its type and size."]
    Document {
        #[doc = "Its media type, when known."]
        #[serde(default)]
        media_type: Option<String>,
        #[doc = "Its size in bytes, when it was sent inline."]
        #[serde(default)]
        size: Option<u64>,
    },
    #[doc = "Structured data as a part of its own."]
    Json {
        #[doc = "The data as JSON text."]
        text: String,
    },
    #[doc = "A model's reasoning, which a guardrail sees only as present."]
    Reasoning {},
    #[doc = "A part Kaeso has no form for here."]
    Other {},
}

/// A guardrail's answer.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Verdict {
    Allow {
        #[serde(default)]
        category: Option<String>,
    },
    Block {
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        category: Option<String>,
    },
    Replace {
        messages: Vec<Said>,
        #[serde(default)]
        category: Option<String>,
    },
}

/// A `replace` whose messages don't have the shape of what was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Misshapen;

const MAX_CATEGORY: usize = 64;
const MAX_MESSAGE: usize = 300;

fn size(source: &Source) -> (Option<String>, Option<u64>) {
    match source {
        Source::Base64(b) => (Some(b.media_type.clone()), u64::try_from(b.data.len()).ok()),
        Source::Text(t) => (Some(t.media_type.clone()), u64::try_from(t.data.len()).ok()),
        _ => (source.media_type().map(str::to_owned), None),
    }
}

fn part(block: &Block) -> Part {
    match block {
        Block::Text(t) => Part::Text {
            text: t.text.clone(),
        },
        Block::Refusal(r) => Part::Refusal {
            text: r.text.clone(),
        },
        Block::ToolCall(c) => Part::ToolCall {
            id: c.id.clone(),
            name: c.name.clone(),
            arguments: c.arguments.get().to_owned(),
        },
        Block::ToolResult(r) => Part::ToolResult {
            call_id: r.call_id.clone(),
            is_error: r.is_error,
            content: parts(&r.content),
        },
        Block::Image(i) => {
            let (media_type, size) = size(&i.source);
            Part::Image { media_type, size }
        }
        Block::Audio(a) => {
            let (media_type, size) = size(&a.source);
            Part::Audio { media_type, size }
        }
        Block::Video(v) => {
            let (media_type, size) = size(&v.source);
            Part::Video { media_type, size }
        }
        Block::Document(d) => {
            let (media_type, size) = size(&d.source);
            Part::Document { media_type, size }
        }
        Block::Json(j) => Part::Json {
            text: j.data.get().to_owned(),
        },
        Block::Reasoning(_) => Part::Reasoning {},
        _ => Part::Other {},
    }
}

fn as_parts(texts: Vec<String>) -> impl Iterator<Item = Part> {
    texts.into_iter().map(|text| Part::Text { text })
}

// A block Kaeso has no form for is its texts, and any other its form with the texts beside it.
fn own_part(block: &Block, texts: usize) -> Option<Part> {
    (texts == 0 || !matches!(block, Block::Unknown(_))).then(|| part(block))
}

pub(super) fn parts(blocks: &[Block]) -> Vec<Part> {
    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        let texts = passed_on::block_texts(block);
        out.extend(own_part(block, texts.len()));
        out.extend(as_parts(texts));
    }
    out
}

pub(super) fn part_count(block: &Block) -> usize {
    let texts = passed_on::block_texts(block).len();
    texts + usize::from(own_part(block, texts).is_some())
}

fn role(r: Role) -> &'static str {
    match r {
        Role::User => "user",
        Role::Assistant => "assistant",
        _ => "system",
    }
}

/// The conversation of a request: its system prompt as a first `system` message, its messages,
/// and as a last `user` message the text in fields beside them, such as a predicted output.
pub fn conversation(g: &GenerateRequest) -> Vec<Said> {
    let said = |role: &str, content: Vec<Part>| Said {
        role: role.to_owned(),
        content,
    };
    let system = (!g.system.is_empty()).then(|| said("system", parts(&g.system)));
    let beside: Vec<Part> = as_parts(passed_on::root_texts(&g.extras)).collect();
    system
        .into_iter()
        .chain(g.messages.iter().map(|m: &Message| {
            let mut content = parts(&m.blocks);
            content.extend(as_parts(passed_on::message_texts(&m.extras)));
            said(role(m.role), content)
        }))
        .chain((!beside.is_empty()).then(|| said("user", beside)))
        .collect()
}

pub fn reply(r: &Response) -> Said {
    let mut content = parts(&r.blocks);
    content.extend(as_parts(passed_on::root_texts(&r.extras)));
    Said {
        role: "assistant".to_owned(),
        content,
    }
}

/// A held stream's reply, with what later chunks replaced of it.
pub fn held_reply(r: &Response, replaced: &Replaced) -> Said {
    let mut said = reply(r);
    said.content
        .extend(as_parts(passed_on::replaced_texts(replaced)));
    said
}

// Writes a replacement's text back into a block of the same kind; everything a guardrail can't
// change (media, reasoning, ids and names) stays as it was.
fn write(block: &mut Block, with: &Part) -> Result<(), Misshapen> {
    match (block, with) {
        (Block::Text(t), Part::Text { text }) => t.text.clone_from(text),
        (Block::Refusal(r), Part::Refusal { text }) => r.text.clone_from(text),
        (Block::ToolCall(c), Part::ToolCall { arguments, .. }) => {
            c.arguments = RawJson::from_string(arguments.clone()).map_err(|_| Misshapen)?;
        }
        (Block::ToolResult(r), Part::ToolResult { content, .. }) => {
            write_all(&mut r.content, content)?;
        }
        (Block::Json(j), Part::Json { text }) => {
            j.data = RawJson::from_string(text.clone()).map_err(|_| Misshapen)?;
        }
        (block, with) if part(block).same_kind(with) => {}
        _ => return Err(Misshapen),
    }
    Ok(())
}

// Writes texts back where `rewrite` visits them; arguments written as text have to stay JSON.
pub(super) fn write_texts(
    with: &[Part],
    rewrite: impl FnOnce(passed_on::Visit<'_>) -> bool,
) -> Result<(), Misshapen> {
    let mut texts = with.iter();
    let mut fits = true;
    rewrite(&mut |piece| {
        let (was, json) = match piece {
            Piece::Text(t) => (t, false),
            Piece::Json(t) => (t, true),
            _ => return None,
        };
        let Some(Part::Text { text }) = texts.next() else {
            fits = false;
            return None;
        };
        fits &= !json || RawJson::from_string(text.clone()).is_ok();
        (text != was).then(|| text.clone())
    });
    if fits && texts.next().is_none() {
        Ok(())
    } else {
        Err(Misshapen)
    }
}

pub(super) fn write_all(blocks: &mut [Block], with: &[Part]) -> Result<(), Misshapen> {
    let rest = write_blocks(blocks, with)?;
    rest.is_empty().then_some(()).ok_or(Misshapen)
}

fn write_blocks<'w>(blocks: &mut [Block], with: &'w [Part]) -> Result<&'w [Part], Misshapen> {
    let mut rest = with;
    for block in blocks {
        let texts = passed_on::block_texts(block).len();
        if own_part(block, texts).is_some() {
            let (own, after) = rest.split_first().ok_or(Misshapen)?;
            write(block, own)?;
            rest = after;
        }
        let (own, after) = rest.split_at_checked(texts).ok_or(Misshapen)?;
        write_texts(own, |visit| passed_on::rewrite_block(block, visit))?;
        rest = after;
    }
    Ok(rest)
}

impl Part {
    fn same_kind(&self, other: &Part) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// Applies a `replace` to a request: the messages must match the conversation Kaeso sent,
/// message by message and part by part.
pub fn replace_request(g: &mut GenerateRequest, with: &[Said]) -> Result<(), Misshapen> {
    let mut with = with.iter();
    if !g.system.is_empty() {
        let first = with.next().ok_or(Misshapen)?;
        if first.role != "system" {
            return Err(Misshapen);
        }
        write_all(&mut g.system, &first.content)?;
    }
    for m in &mut g.messages {
        let said = with.next().ok_or(Misshapen)?;
        if said.role != role(m.role) {
            return Err(Misshapen);
        }
        let beside = write_blocks(&mut m.blocks, &said.content)?;
        write_texts(beside, |visit| {
            passed_on::rewrite_message(&mut m.extras, visit)
        })?;
    }
    if !passed_on::root_texts(&g.extras).is_empty() {
        let said = with.next().filter(|s| s.role == "user").ok_or(Misshapen)?;
        write_texts(&said.content, |visit| {
            passed_on::rewrite_root(&mut g.extras, visit)
        })?;
    }
    with.next().is_none().then_some(()).ok_or(Misshapen)
}

const TOKENS: &[&str] = &["logprobs", "logprobsResult", "reasoning_logprobs"];

fn without_tokens(extras: &mut Extras) {
    extras
        .fields
        .retain(|path, _| !path.split('.').any(|key| TOKENS.contains(&key)));
}

/// Applies a `replace` to a reply: one `assistant` message with the reply's parts. A rewritten
/// reply loses the probabilities of its tokens, which spell out the text it had.
pub fn replace_reply(r: &mut Response, with: &[Said]) -> Result<(), Misshapen> {
    let [said] = with else {
        return Err(Misshapen);
    };
    if said.role != "assistant" {
        return Err(Misshapen);
    }
    let mut rewritten = r.clone();
    let beside = write_blocks(&mut rewritten.blocks, &said.content)?;
    write_texts(beside, |visit| {
        passed_on::rewrite_root(&mut rewritten.extras, visit)
    })?;
    if reply(&rewritten) != reply(r) {
        without_tokens(&mut rewritten.extras);
        for block in &mut rewritten.blocks {
            if let Block::Text(t) = block {
                without_tokens(&mut t.extras);
            }
        }
    }
    *r = rewritten;
    Ok(())
}

fn clean(text: &str, max: usize) -> Option<String> {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect();
    let cleaned = cleaned.trim();
    (!cleaned.is_empty()).then(|| cleaned.to_owned())
}

/// A category as the log keeps it: at most 64 characters, without control characters.
pub fn category(raw: Option<&str>) -> Option<String> {
    raw.and_then(|c| clean(c, MAX_CATEGORY))
}

/// A block's message as an app sees it: at most 300 characters, ending with a period.
pub fn message(raw: Option<&str>) -> Option<String> {
    let mut m = raw.and_then(|m| clean(m, MAX_MESSAGE))?;
    if !m.ends_with(['.', '!', '?']) {
        m.push('.');
    }
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_kpp::{Block, GenerateRequest, Message, Role, Source};

    fn request() -> GenerateRequest {
        GenerateRequest::new("claude-haiku-4-5")
            .with_system("Be brief.")
            .with_message(Message::new(
                Role::User,
                vec![
                    Block::text("Call ada@example.com"),
                    Block::image(Source::bytes("image/png", vec![1, 2, 3])),
                ],
            ))
            .with_message(Message::new(
                Role::Assistant,
                vec![Block::tool_call(
                    "call_1",
                    "lookup",
                    RawJson::from_string(r#"{"q":"ada@example.com"}"#.to_owned()).unwrap(),
                )],
            ))
            .with_message(Message::new(
                Role::User,
                vec![Block::tool_result(
                    "call_1",
                    vec![Block::text("found ada@example.com")],
                    false,
                )],
            ))
    }

    #[test]
    fn a_conversation_carries_text_tool_calls_and_media_without_their_bytes() {
        let said = conversation(&request());
        let json = serde_json::to_value(&said).unwrap();
        assert_eq!(
            json,
            serde_json::json!([
                {"role": "system", "content": [{"type": "text", "text": "Be brief."}]},
                {"role": "user", "content": [
                    {"type": "text", "text": "Call ada@example.com"},
                    {"type": "image", "media_type": "image/png", "size": 3}
                ]},
                {"role": "assistant", "content": [
                    {"type": "tool_call", "id": "call_1", "name": "lookup", "arguments": "{\"q\":\"ada@example.com\"}"}
                ]},
                {"role": "user", "content": [
                    {"type": "tool_result", "call_id": "call_1", "is_error": false, "content": [
                        {"type": "text", "text": "found ada@example.com"}
                    ]}
                ]}
            ])
        );
    }

    #[test]
    fn a_replacement_of_the_same_shape_rewrites_text_and_arguments() {
        let mut g = request();
        let mut with = conversation(&g);
        for said in &mut with {
            for p in &mut said.content {
                match p {
                    Part::Text { text } => *text = text.replace("ada@example.com", "[EMAIL]"),
                    Part::ToolCall { arguments, .. } => {
                        *arguments = arguments.replace("ada@example.com", "[EMAIL]");
                    }
                    Part::ToolResult { content, .. } => {
                        content[0] = Part::Text {
                            text: "found [EMAIL]".to_owned(),
                        };
                    }
                    _ => {}
                }
            }
        }
        replace_request(&mut g, &with).unwrap();
        assert_eq!(conversation(&g), with);
        assert!(matches!(&g.messages[0].blocks[1], Block::Image(_)));
    }

    fn responses(body: &str) -> GenerateRequest {
        let decoded = kaeso_codecs::dispatch::decode_request(
            kaeso_kpp::DialectId::OpenAiResponses,
            kaeso_kpp::RequestKind::Generate,
            body.as_bytes(),
            &kaeso_codecs::HeaderList::new(),
        );
        let Ok(kaeso_kpp::Request::Generate(g)) = decoded else {
            panic!("{decoded:?}")
        };
        g
    }

    fn text(t: &str) -> Part {
        Part::Text { text: t.to_owned() }
    }

    #[test]
    fn what_is_passed_on_has_a_text_part_for_each_of_its_texts_and_keeps_every_other_byte() {
        let goal = r#"{"type":"function_call_output","id":"fco_1","name":"goal_objective","output":[{"type":"input_text","text":"Mail ada@example.com"},{"type":"input_text","text":"today"}]}"#;
        let mut g = responses(&format!(
            r#"{{"model":"m","input":[{goal},{{"type":"item_reference","id":"ws_1"}}],"x_note":"for ada@example.com","metadata":{{"team":"a"}}}}"#
        ));
        let mut with = conversation(&g);
        assert_eq!(
            with[0].content,
            [text("Mail ada@example.com"), text("today")]
        );
        assert_eq!(with[1].content, [Part::Other {}]);
        assert_eq!(with[2].role, "user");
        assert_eq!(with[2].content, [text("for ada@example.com")]);

        with[0].content[0] = text("Mail [EMAIL]");
        with[2].content[0] = text("for [EMAIL]");
        replace_request(&mut g, &with).unwrap();
        assert_eq!(conversation(&g), with);
        let Block::Unknown(item) = &g.messages[0].blocks[0] else {
            panic!()
        };
        assert_eq!(item.raw.get(), goal.replace("ada@example.com", "[EMAIL]"));

        for odd in [
            vec![text("Mail [EMAIL]")],
            vec![text("a"), text("b"), text("c")],
            vec![text("a"), Part::Other {}],
            vec![Part::Other {}, text("b")],
        ] {
            let mut changed = with.clone();
            changed[0].content = odd;
            assert_eq!(replace_request(&mut g.clone(), &changed), Err(Misshapen));
        }
        let mut changed = with.clone();
        changed[1].content = vec![text("a")];
        assert_eq!(replace_request(&mut g.clone(), &changed), Err(Misshapen));
        assert_eq!(replace_request(&mut g.clone(), &with[..2]), Err(Misshapen));
        with.push(with[2].clone());
        assert_eq!(replace_request(&mut g, &with), Err(Misshapen));
    }

    #[test]
    fn arguments_written_as_text_stay_json() {
        let decoded = kaeso_codecs::dispatch::decode_request(
            kaeso_kpp::DialectId::OpenAiChat,
            kaeso_kpp::RequestKind::Generate,
            br#"{"model":"m","messages":[{"role":"assistant","content":null,"function_call":{"name":"f","arguments":"{\"city\":\"Oslo\"}"}}]}"#,
            &kaeso_codecs::HeaderList::new(),
        );
        let Ok(kaeso_kpp::Request::Generate(mut g)) = decoded else {
            panic!("{decoded:?}")
        };
        let mut with = conversation(&g);
        assert_eq!(with[0].content, [text(r#"{"city":"Oslo"}"#)]);
        with[0].content[0] = text("Oslo");
        assert_eq!(replace_request(&mut g.clone(), &with), Err(Misshapen));
        with[0].content[0] = text(r#"{"city":"[CITY]"}"#);
        replace_request(&mut g, &with).unwrap();
        assert_eq!(conversation(&g), with);
    }

    #[test]
    fn a_rewritten_reply_loses_the_probabilities_of_its_tokens() {
        let decoded = kaeso_codecs::dispatch::decode_response(
            kaeso_kpp::DialectId::OpenAiChat,
            200,
            &kaeso_codecs::HeaderList::new(),
            br#"{"id":"c","object":"chat.completion","created":1,"model":"m","choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":"Oslo"},"logprobs":{"content":[{"token":"Oslo","logprob":-0.1,"bytes":[79],"top_logprobs":[]}]}}]}"#,
            &kaeso_codecs::EgressCtx::new(&kaeso_kpp::Request::Generate(GenerateRequest::new("m"))),
        );
        let Ok(kaeso_kpp::Reply::Generate(r)) = decoded else {
            panic!("{decoded:?}")
        };
        let mut same = r.clone();
        replace_reply(&mut same, &[reply(&r)]).unwrap();
        assert_eq!(same, r, "an unchanged reply keeps them");

        let mut changed = r.clone();
        let mut with = reply(&r);
        with.content[0] = text("[CITY]");
        let mut longer = with.clone();
        longer.content.push(text("more"));
        assert_eq!(replace_reply(&mut changed, &[longer]), Err(Misshapen));
        assert_eq!(changed, r, "one that doesn't fit changes nothing");
        replace_reply(&mut changed, &[with]).unwrap();
        let kept = serde_json::to_string(&changed).unwrap();
        assert!(
            !kept.contains("Oslo") && !kept.contains("logprobs"),
            "{kept}"
        );
    }

    #[test]
    fn a_rewritten_gemini_reply_loses_the_probabilities_of_its_tokens() {
        let decoded = kaeso_codecs::dispatch::decode_response(
            kaeso_kpp::DialectId::Gemini,
            200,
            &kaeso_codecs::HeaderList::new(),
            br#"{"candidates":[{"content":{"role":"model","parts":[{"text":"Oslo"}]},"finishReason":"STOP","logprobsResult":{"chosenCandidates":[{"token":"Oslo","tokenId":7,"logProbability":-0.1}]}}],"modelVersion":"m"}"#,
            &kaeso_codecs::EgressCtx::new(&kaeso_kpp::Request::Generate(GenerateRequest::new("m"))),
        );
        let Ok(kaeso_kpp::Reply::Generate(mut r)) = decoded else {
            panic!("{decoded:?}")
        };
        let mut with = reply(&r);
        assert_eq!(
            with.content,
            [text("Oslo")],
            "its tokens are no text beside it"
        );
        with.content[0] = text("[CITY]");
        replace_reply(&mut r, &[with]).unwrap();
        let kept = serde_json::to_string(&r).unwrap();
        assert!(!kept.contains("Oslo"), "{kept}");
    }

    #[test]
    fn a_documents_title_and_context_are_read_and_rewritten() {
        let decoded = kaeso_codecs::dispatch::decode_request(
            kaeso_kpp::DialectId::AnthropicMessages,
            kaeso_kpp::RequestKind::Generate,
            br#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":[{"type":"document","source":{"type":"url","url":"https://example.com/a.pdf"},"title":"Oslo","context":"A trip"}]}]}"#,
            &kaeso_codecs::HeaderList::new(),
        );
        let Ok(kaeso_kpp::Request::Generate(mut g)) = decoded else {
            panic!("{decoded:?}")
        };
        let mut with = conversation(&g);
        assert_eq!(with[0].content[1..], [text("Oslo"), text("A trip")]);
        with[0].content[1] = text("[CITY]");
        replace_request(&mut g, &with).unwrap();
        let kept = serde_json::to_string(&g).unwrap();
        assert!(kept.contains("[CITY]") && !kept.contains("Oslo"), "{kept}");
    }

    #[test]
    fn a_forwarded_header_is_no_text() {
        let mut headers = kaeso_codecs::HeaderList::new();
        headers.push("anthropic-beta", "some-beta-2026-01-01");
        let decoded = kaeso_codecs::dispatch::decode_request(
            kaeso_kpp::DialectId::AnthropicMessages,
            kaeso_kpp::RequestKind::Generate,
            br#"{"model":"m","max_tokens":9,"messages":[{"role":"user","content":"Hi"}]}"#,
            &headers,
        );
        let Ok(kaeso_kpp::Request::Generate(g)) = decoded else {
            panic!("{decoded:?}")
        };
        assert!(
            serde_json::to_string(&g).unwrap().contains("some-beta"),
            "the header is in the request"
        );
        let said = conversation(&g);
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].content, [text("Hi")]);
    }

    #[test]
    fn a_replacement_of_another_shape_is_refused() {
        let g = request();
        let sent = conversation(&g);
        let mut fewer = sent.clone();
        fewer.pop();
        assert_eq!(replace_request(&mut g.clone(), &fewer), Err(Misshapen));
        let mut other_role = sent.clone();
        other_role[1].role = "assistant".to_owned();
        assert_eq!(replace_request(&mut g.clone(), &other_role), Err(Misshapen));
        let mut other_kind = sent.clone();
        other_kind[1].content[1] = Part::Text {
            text: "no image".to_owned(),
        };
        assert_eq!(replace_request(&mut g.clone(), &other_kind), Err(Misshapen));
        let mut bad_json = sent.clone();
        bad_json[2].content[0] = Part::ToolCall {
            id: "call_1".to_owned(),
            name: "lookup".to_owned(),
            arguments: "{not json".to_owned(),
        };
        assert_eq!(replace_request(&mut g.clone(), &bad_json), Err(Misshapen));
        let mut no_system = sent;
        no_system.remove(0);
        assert_eq!(replace_request(&mut g.clone(), &no_system), Err(Misshapen));
    }

    #[test]
    fn a_reply_is_replaced_by_one_assistant_message() {
        let mut r = Response::new("r", "m", vec![Block::text("secret")]);
        let with = [Said {
            role: "assistant".to_owned(),
            content: vec![Part::Text {
                text: "[REDACTED]".to_owned(),
            }],
        }];
        replace_reply(&mut r, &with).unwrap();
        assert_eq!(reply(&r).content, with[0].content);
        assert_eq!(replace_reply(&mut r, &[]), Err(Misshapen));
        let user = [Said {
            role: "user".to_owned(),
            content: with[0].content.clone(),
        }];
        assert_eq!(replace_reply(&mut r, &user), Err(Misshapen));
    }

    #[test]
    fn verdicts_read_every_action_and_ignore_unknown_fields() {
        let allow: Verdict = serde_json::from_str(r#"{"action":"allow","score":0.1}"#).unwrap();
        assert_eq!(allow, Verdict::Allow { category: None });
        let block: Verdict = serde_json::from_str(
            r#"{"action":"block","message":"No secrets","category":"secrets"}"#,
        )
        .unwrap();
        assert_eq!(
            block,
            Verdict::Block {
                message: Some("No secrets".to_owned()),
                category: Some("secrets".to_owned())
            }
        );
        let replace: Verdict = serde_json::from_str(
            r#"{"action":"replace","messages":[{"role":"user","content":[{"type":"text","text":"hi"}]}]}"#,
        )
        .unwrap();
        assert!(matches!(replace, Verdict::Replace { messages, .. } if messages.len() == 1));
        assert!(serde_json::from_str::<Verdict>(r#"{"action":"maybe"}"#).is_err());
    }

    #[test]
    fn messages_and_categories_are_cleaned() {
        assert_eq!(message(Some("No secrets")).as_deref(), Some("No secrets."));
        assert_eq!(message(Some("Stop!")).as_deref(), Some("Stop!"));
        assert_eq!(message(Some(" \n ")), None);
        assert_eq!(message(None), None);
        assert_eq!(message(Some(&"x".repeat(400))).unwrap().len(), 301);
        assert_eq!(category(Some("pii\u{7}")).as_deref(), Some("pii"));
        assert_eq!(category(Some(&"c".repeat(80))).unwrap().len(), 64);
    }

    #[test]
    fn media_from_links_has_no_size() {
        assert_eq!(
            part(&Block::image(Source::Url(
                "https://example.com/a.png".to_owned()
            ))),
            Part::Image {
                media_type: None,
                size: None
            }
        );
        let doc = Block::Document(kaeso_kpp::DocumentBlock::new(Source::text(
            "text/plain",
            "hello",
        )));
        assert_eq!(
            part(&doc),
            Part::Document {
                media_type: Some("text/plain".to_owned()),
                size: Some(5)
            }
        );
    }
}

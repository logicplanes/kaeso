//! Every string of every recorded request, reply and stream is read by the guardrails and can be
//! rewritten by them, or stands in `NOT_READ` with the reason why it says nothing they check.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_core::assembler::{Assembler, Replaced};
use kaeso_core::masking::{CustomRule, RuleAction, Rules, Scanner};
use kaeso_kpp::{DialectId, GenerateRequest, Reply, Request, RequestKind, Response, StreamMode};
use serde_json::Value;

use super::contract::{self, Part, Said};
use super::{endpoints, rules};

const PLANTED: &str = "zqplanted7";

// Where a string says nothing a guardrail checks. A pattern is a path in the wire format; `*`
// ends a step that may go on and `**` stands for any number of steps.
const NOT_READ: &[(&str, &[&str])] = &[
    (
        "names, kinds, addresses and measures",
        &[
            "**.type",
            "**.role",
            "**.id",
            "**.object",
            "**.model",
            "**.model_id",
            "**.call_id",
            "**.item_id",
            "**.tool_use_id",
            "**.tool_call_id",
            "**.tool_name",
            "**.file_id",
            "**.fileUri",
            "**.file_url",
            "**.filename",
            "**.displayName",
            "**.image_url",
            "**.image_url.url",
            "**.url",
            "**.uri",
            "**.hash",
            "**.media_type",
            "**.mimeType",
            "**.mime_type",
            "**.format",
            "**.detail",
            "**.status",
            "**.phase",
            "**.language",
            "**.outcome",
            "**.execution",
            "**.name",
            "**.namespace",
            "**.author",
            "**.recipient",
            "**.startOffset",
            "**.endOffset",
            "**.mode",
            "**.ttl",
        ],
    ),
    (
        "files, and ciphertext only its provider reads",
        &[
            "**.data",
            "**.data_base64",
            "**.file_data",
            "**.encrypted_content",
            "**.signature",
            "**.thoughtSignature",
        ],
    ),
    (
        "definitions of tools and of what a reply looks like",
        &[
            "tools.**",
            "functions.**",
            "**.(additional_tools).tools.**",
            "**.(tool_search_output).tools.**",
            "**.tool_choice",
            "tool_choice.**",
            "function_call",
            "toolConfig.**",
            "response_format.**",
            "text.**",
            "output_config.**",
            "**.definition.**",
            "generationConfig.**",
            "**.response.tools.**",
            "**.response.tool_choice.**",
            "**.response.text.**",
            "questions.**.value",
            "questions.**.label",
        ],
    ),
    (
        "a model's reasoning",
        &[
            "thinking.**",
            "reasoning.**",
            "reasoning_effort",
            "**.(reasoning).**",
            "**.(reasoning_text).**",
            "**.(summary_text).**",
            "**.(thinking).**",
            "**.(thinking_delta).**",
            "**.(response_reasoning*.**",
            "**.reasoning",
            "**.reasoning_content",
            "**.reasoning_details.**",
            "**.reasoning_logprobs.**",
        ],
    ),
    ("a reply's text again, token by token", &["**.logprobs.**"]),
    (
        "settings and labels beside the conversation",
        &[
            "stop",
            "stop.**",
            "stop_sequences.**",
            "**.metadata.**",
            "**.asset_id",
            "**.voice_id",
            "**.effort",
            "**.resolution",
            "apply_text_normalization",
            "aspect_ratio",
            "complexity",
            "content_type",
            "embedContentConfig.**",
            "embedding_type",
            "input_fidelity",
            "input_type",
            "media.**",
            "outputFormat",
            "output_dtype",
            "output_format.**",
            "style",
            "task",
            "taskType",
            "truncate",
            "labels.**",
            "user",
            "**.safety_identifier",
            "**.service_tier",
            "**.serviceTier",
            "client_metadata.**",
            "include.**",
            "stream_options.**",
            "previous_response_id",
            "**.prompt_cache_key",
            "**.prompt_cache_retention",
            "prompt_cache_options.**",
            "safetySettings.**",
            "context_management.**",
            "cachedContent",
            "moderation.**",
            "models.**",
            "**.provider",
            "provider.**",
            "providerOptions.**",
            "search_after_date_filter",
            "search_domain_filter.**",
            "search_language_filter.**",
            "search_mode",
            "search_parameters.**",
            "search_recency_filter",
            "web_search_options.**",
            "venice_parameters.**",
            "transforms.**",
            "**.truncation",
            "verbosity",
            "inference_geo",
            "safety_model",
            "prompt_mode",
            "reasoning_format",
            "reasoning_history",
            "language_preference",
            "last_updated_after_filter",
            "context_length_exceeded_behavior",
            "amazon-bedrock-guardrailConfig.**",
            "action",
            "modalities.**",
            "background",
            "quality",
            "size",
            "language_code",
            "svg.reasoning.effort",
            "voice",
            "audio.voice",
        ],
    ),
    (
        "what a provider says about the exchange",
        &[
            "**.native_finish_reason",
            "**.matched_stop",
            "**.page_age",
            "**.last_updated",
            "**.response_id",
            "**.p",
            "**.stop_reason",
            "**.stop_sequence",
            "**.finish_reason",
            "**.finishReason",
            "**.provider_metadata.**",
            "**.content_filter_results.**",
            "**.safetyRatings.**",
            "promptFeedback.**",
            "prompt_annotations.**",
            "prompt_filter_results.**",
            "**.usage.**",
            "**.usageMetadata.**",
            "**.system_fingerprint",
            "**.incomplete_details.**",
            "**.input_transformations.**",
            "billing.**",
            "**.instructions",
            "**.modelVersion",
            "**.responseId",
            "modelStatus.**",
            "**.generationId",
            "x_groq.**",
            "**.obfuscation",
            "**.createTime",
        ],
    ),
];

fn matches(pattern: &[&str], path: &[&str]) -> bool {
    match (pattern.split_first(), path.split_first()) {
        (None, None) => true,
        (Some((&"**", rest)), _) => {
            matches(rest, path) || path.split_first().is_some_and(|(_, p)| matches(pattern, p))
        }
        (Some((want, rest)), Some((step, path))) => {
            let fits = match want.strip_suffix('*') {
                Some(start) => step.starts_with(start),
                None => want == step,
            };
            fits && matches(rest, path)
        }
        _ => false,
    }
}

fn excused(path: &str, used: &mut BTreeSet<&'static str>) -> bool {
    let path: Vec<&str> = path.split('.').collect();
    let mut found = false;
    for pattern in NOT_READ.iter().flat_map(|(_, patterns)| *patterns) {
        if matches(&pattern.split('.').collect::<Vec<_>>(), &path) {
            used.insert(pattern);
            found = true;
        }
    }
    found
}

type Path_ = Vec<String>;

fn strings(v: &Value, at: &mut Path_, out: &mut Vec<Path_>) {
    let mut step = |k: String, v: &Value| {
        at.push(k);
        strings(v, at, out);
        at.pop();
    };
    match v {
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, v)| step(i.to_string(), v)),
        Value::Object(m) => m.iter().for_each(|(k, v)| step(k.clone(), v)),
        Value::String(s) if !s.is_empty() => out.push(at.clone()),
        _ => {}
    }
}

fn spot<'v>(v: &'v mut Value, path: &[String]) -> &'v mut Value {
    path.iter().fold(v, |v, k| match v {
        Value::Array(a) => &mut a[k.parse::<usize>().unwrap()],
        other => &mut other[k.as_str()],
    })
}

// The way to a string through the document, with the kind of each typed object on it in brackets:
// `text` says something in a message and nothing guardrails read in a model's reasoning.
fn wire_path(doc: &Value, path: &[String]) -> String {
    let mut steps = Vec::new();
    let mut at = doc;
    for key in path {
        if let Some(kind) = at.get("type").and_then(Value::as_str) {
            let source = at.pointer("/source/type").and_then(Value::as_str);
            let kind = source.map_or(kind.to_owned(), |s| format!("{kind}:{s}"));
            steps.push(format!("({kind})").replace('.', "_"));
        }
        at = match at {
            Value::Array(a) => {
                steps.push("*".to_owned());
                &a[key.parse::<usize>().unwrap()]
            }
            other => {
                steps.push(key.clone());
                &other[key.as_str()]
            }
        };
    }
    steps.join(".")
}

// The same document with the marker in one string, inside the JSON of one that holds JSON.
fn planted(doc: &Value, path: &[String]) -> Value {
    let mut doc = doc.clone();
    let at = spot(&mut doc, path);
    let json = at
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .is_some_and(|v| v.is_object());
    *at = Value::from(if json {
        format!(r#"{{"note":"{PLANTED}"}}"#)
    } else {
        PLANTED.to_owned()
    });
    doc
}

fn files(dir: &Path, folder: &str, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, folder, extension, out);
        } else if path.extension().is_some_and(|e| e == extension)
            && path.parent().is_some_and(|p| p.ends_with(folder))
        {
            out.push(path);
        }
    }
    out.sort();
}

fn fixtures(dialect: DialectId, folder: &str, extension: &str) -> Vec<(PathBuf, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kaeso-codecs/fixtures")
        .join(dialect.as_str());
    let mut found = Vec::new();
    files(&dir, folder, extension, &mut found);
    found
        .into_iter()
        .map(|p| {
            let bytes = std::fs::read(&p).unwrap();
            (p, bytes)
        })
        .collect()
}

fn scanner() -> Scanner {
    Rules {
        custom: vec![CustomRule {
            name: "planted".to_owned(),
            pattern: PLANTED.to_owned(),
            action: RuleAction::Mask,
        }],
        ..Rules::default()
    }
    .compile()
    .unwrap()
}

fn says(part: &Part) -> bool {
    match part {
        Part::Text { text } | Part::Refusal { text } | Part::Json { text } => {
            text.contains(PLANTED)
        }
        Part::ToolCall { arguments, .. } => arguments.contains(PLANTED),
        Part::ToolResult { content, .. } => content.iter().any(says),
        _ => false,
    }
}

fn say_it(said: &[Said]) -> bool {
    said.iter().flat_map(|s| &s.content).any(says)
}

fn rewritten(said: &[Said]) -> Vec<Said> {
    let text = serde_json::to_string(said)
        .unwrap()
        .replace(PLANTED, "[GONE]");
    serde_json::from_str(&text).unwrap()
}

const CHATS: [DialectId; 4] = [
    DialectId::AnthropicMessages,
    DialectId::OpenAiChat,
    DialectId::OpenAiResponses,
    DialectId::Gemini,
];

#[derive(Default)]
struct Found {
    // Each place once, however many recordings have it.
    seen: BTreeSet<(DialectId, String)>,
    read: usize,
    unread: BTreeMap<String, String>,
    kept: BTreeSet<String>,
}

impl Found {
    fn new_place(&mut self, dialect: DialectId, path: &str) -> bool {
        self.seen.insert((dialect, path.to_owned()))
    }

    fn unread(&mut self, dialect: DialectId, path: &str, file: &Path) {
        self.unread
            .entry(path.to_owned())
            .or_insert_with(|| format!("{dialect} {}", file.display()));
    }

    // `sent` is what goes on after a rewrite; the marker must be gone from it.
    fn rewritten(&mut self, dialect: DialectId, path: &str, by: &str, sent: Option<String>) {
        if sent.is_some_and(|s| s.contains(PLANTED)) {
            self.kept.insert(format!("{dialect} {path} after {by}"));
        }
    }

    fn wrong(self, at_least: usize, used: &mut BTreeSet<&'static str>) -> Vec<String> {
        assert!(self.read >= at_least, "only {} places read", self.read);
        let unread = self
            .unread
            .iter()
            .filter(|(path, _)| !excused(path, used))
            .map(|(path, file)| {
                format!("read {path} in `passed_on`, or say in `NOT_READ` why not ({file})")
            });
        let kept = self.kept.iter().map(|k| format!("the text stays in {k}"));
        unread.chain(kept).collect()
    }
}

fn sent(dialect: DialectId, req: &Request) -> Option<String> {
    let enc = dispatch::encode_request(dialect, req, &mut EgressCtx::new(req)).ok()?;
    Some(String::from_utf8_lossy(&enc.body).into_owned())
}

fn answered(dialect: DialectId, r: &Response) -> Option<String> {
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::Off);
    let body = dispatch::encode_response(dialect, &Reply::Generate(r.clone()), &ctx).ok()?;
    Some(String::from_utf8_lossy(&body).into_owned())
}

// Every format of a request whose text guardrails check, as apps send it.
const REQUESTS: [(DialectId, RequestKind); 14] = [
    (DialectId::AnthropicMessages, RequestKind::Generate),
    (DialectId::OpenAiChat, RequestKind::Generate),
    (DialectId::OpenAiResponses, RequestKind::Generate),
    (DialectId::Gemini, RequestKind::Generate),
    (DialectId::OpenAiEmbeddings, RequestKind::Embed),
    (DialectId::GeminiEmbeddings, RequestKind::Embed),
    (DialectId::CohereRerank, RequestKind::Rerank),
    (DialectId::SystemOne, RequestKind::Decide),
    (DialectId::OpenAiDecisions, RequestKind::Decide),
    (DialectId::GeminiDecisions, RequestKind::Decide),
    (DialectId::OpenAiImages, RequestKind::Image),
    (DialectId::OpenAiVideos, RequestKind::Video),
    (DialectId::OpenAiSpeech, RequestKind::Speech),
    (DialectId::ElevenLabs, RequestKind::Speech),
];

fn requests(used: &mut BTreeSet<&'static str>) -> Vec<String> {
    let scanner = scanner();
    let mut found = Found::default();
    for (dialect, kind) in REQUESTS {
        let read_before = found.read;
        for (file, bytes) in fixtures(dialect, "requests", "json") {
            let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            let mut places = Vec::new();
            strings(&doc, &mut Vec::new(), &mut places);
            for place in places {
                let path = wire_path(&doc, &place);
                if found.seen.contains(&(dialect, path.clone())) {
                    continue;
                }
                let body = serde_json::to_vec(&planted(&doc, &place)).unwrap();
                let Ok(req) = dispatch::decode_request(dialect, kind, &body, &HeaderList::new())
                else {
                    continue;
                };
                found.new_place(dialect, &path);
                let said = endpoints::conversation(&req);
                let mut masked = req.clone();
                let by_rules = !rules::mask(&scanner, &mut masked).found.is_empty();
                assert_eq!(
                    say_it(&said),
                    by_rules,
                    "a service and the built-in rules read the same: {dialect} {path}"
                );
                if !by_rules {
                    found.unread(dialect, &path, &file);
                    continue;
                }
                found.read += 1;
                found.rewritten(dialect, &path, "the rules", sent(dialect, &masked));
                let mut replaced = req;
                endpoints::replace_request(&mut replaced, &rewritten(&said))
                    .unwrap_or_else(|_| panic!("{dialect} {path}: a rewrite doesn't fit"));
                found.rewritten(dialect, &path, "a service", sent(dialect, &replaced));
            }
        }
        assert!(found.read > read_before, "no {dialect} request is read");
    }
    found.wrong(100, used)
}

fn replies(used: &mut BTreeSet<&'static str>) -> Vec<String> {
    let mut found = Found::default();
    let req = Request::Generate(GenerateRequest::new("m"));
    for dialect in CHATS {
        for (file, bytes) in fixtures(dialect, "responses", "json") {
            let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            let mut places = Vec::new();
            strings(&doc, &mut Vec::new(), &mut places);
            for place in places {
                let path = wire_path(&doc, &place);
                if found.seen.contains(&(dialect, path.clone())) {
                    continue;
                }
                let body = serde_json::to_vec(&planted(&doc, &place)).unwrap();
                let Ok(Reply::Generate(r)) = dispatch::decode_response(
                    dialect,
                    200,
                    &HeaderList::new(),
                    &body,
                    &EgressCtx::new(&req),
                ) else {
                    continue;
                };
                found.new_place(dialect, &path);
                reply_place(&mut found, dialect, &path, &file, r, None);
            }
        }
    }
    found.wrong(40, used)
}

fn reply_place(
    found: &mut Found,
    dialect: DialectId,
    path: &str,
    file: &Path,
    r: Response,
    held: Option<&Replaced>,
) {
    let said = [match held {
        Some(replaced) => contract::held_reply(&r, replaced),
        None => contract::reply(&r),
    }];
    if !say_it(&said) {
        found.unread(dialect, path, file);
        return;
    }
    found.read += 1;
    // A held stream is allowed or blocked, never rewritten.
    if held.is_none() {
        let mut replaced = r;
        contract::replace_reply(&mut replaced, &rewritten(&said))
            .unwrap_or_else(|_| panic!("{dialect} {path}: a rewrite doesn't fit"));
        found.rewritten(dialect, path, "a service", answered(dialect, &replaced));
    }
}

fn streams(used: &mut BTreeSet<&'static str>) -> Vec<String> {
    let mut found = Found::default();
    let req = Request::Generate(GenerateRequest::new("m"));
    for dialect in CHATS {
        for (file, bytes) in fixtures(dialect, "streams", "sse") {
            let text = String::from_utf8(bytes).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                let Some(Ok(doc)) = line
                    .strip_prefix("data:")
                    .map(|d| serde_json::from_str::<Value>(d.trim()))
                else {
                    continue;
                };
                let mut places = Vec::new();
                strings(&doc, &mut Vec::new(), &mut places);
                for place in places {
                    let path = format!("stream.{}", wire_path(&doc, &place));
                    if found.seen.contains(&(dialect, path.clone())) {
                        continue;
                    }
                    let line = format!("data: {}", planted(&doc, &place));
                    let mut with = lines.clone();
                    with[i] = &line;
                    let mut decoder =
                        dispatch::stream_decoder(dialect, &EgressCtx::new(&req)).unwrap();
                    let mut asm = Assembler::new(dialect).keeping_replaced();
                    let mut events = decoder.feed((with.join("\n") + "\n\n").as_bytes());
                    events.extend(decoder.finish());
                    events.iter().for_each(|e| asm.feed(e));
                    let done = asm.finish();
                    let Some(r) = done
                        .response
                        .filter(|_| done.complete && done.error.is_none())
                    else {
                        continue;
                    };
                    found.new_place(dialect, &path);
                    reply_place(&mut found, dialect, &path, &file, r, Some(&done.replaced));
                }
            }
        }
    }
    found.wrong(40, used)
}

#[test]
fn guardrails_read_every_form_text_comes_in() {
    let mut used = BTreeSet::new();
    let mut wrong = requests(&mut used);
    wrong.extend(replies(&mut used));
    wrong.extend(streams(&mut used));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let idle: Vec<&&str> = NOT_READ
        .iter()
        .flat_map(|(_, patterns)| *patterns)
        .filter(|p| !used.contains(**p))
        .collect();
    assert!(idle.is_empty(), "no recording has these any more: {idle:?}");
}

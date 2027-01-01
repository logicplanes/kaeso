// A conversation that begins on one model and goes on with others: the recorded replies of two
// model families, each as Kaeso hands it to the app, go back to every provider as the app's own
// history. Codex speaks Responses, Claude Code Messages, OpenCode and Grok's CLI Chat Completions,
// Gemini CLI Gemini.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use kaeso_codecs::gemini::GeminiAction;
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_kpp::{DialectId, Request, RequestKind, StreamMode};
use serde_json::{Value, json};

use crate::check::{
    ANTHROPIC, CHAT, GEMINI, RESPONSES, Sent, Target, built_in, context, faults, targets,
    tool_names, tools_offered,
};
use crate::codex::cases;
use crate::tool_lists::list_in_conversation;

pub(crate) struct Family {
    pub(crate) name: &'static str,
    provider: &'static str,
    /// The catalogue's name of the family.
    family: &'static str,
    dialect: DialectId,
    reply: &'static str,
}

const fn family(
    name: &'static str,
    [provider, family]: [&'static str; 2],
    dialect: DialectId,
    reply: &'static str,
) -> Family {
    Family {
        name,
        provider,
        family,
        dialect,
        reply,
    }
}

pub(crate) const FAMILIES: [Family; 8] = [
    family(
        "GPT",
        ["openai", "gpt-sol"],
        RESPONSES,
        "responses/tools-parallel.json",
    ),
    family(
        "Claude",
        ["anthropic", "claude-opus"],
        ANTHROPIC,
        "responses/recorded-thinking-redacted.json",
    ),
    family(
        "Grok",
        ["xai", "grok"],
        RESPONSES,
        "providers/xai/responses/recorded-tools-parallel.json",
    ),
    family(
        "Gemini",
        ["google", "gemini-flash"],
        GEMINI,
        "responses/recorded-tools-parallel.json",
    ),
    family(
        "Kimi",
        ["moonshotai", "kimi-pro"],
        CHAT,
        "providers/moonshotai/responses/recorded-reasoning-tools.json",
    ),
    family(
        "DeepSeek",
        ["deepseek", "deepseek-flash"],
        CHAT,
        "providers/deepseek/responses/recorded-thinking-tools-auto.json",
    ),
    family(
        "OpenRouter",
        ["openrouter", "some-family"],
        CHAT,
        "providers/openrouter/responses/recorded-free-tools.json",
    ),
    family(
        "MiniMax",
        ["minimax", "minimax-m"],
        ANTHROPIC,
        "providers/minimax/responses/tool-use-auto.json",
    ),
];

// Invented, with the start OpenAI's encrypted content always has: Kaeso knows it by that.
pub(crate) const SEALED: &str =
    "gAAAAABrNZ21aW52ZW50ZWQtcmVhc29uaW5nLXRoYXQtb25seS1vcGVuYWktcmVhZHM=";

impl Family {
    fn recorded(&self) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../kaeso-codecs/fixtures")
            .join(self.dialect.as_str())
            .join(self.reply);
        let mut reply: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        // The recording asked for no sealed reasoning; Codex always does.
        for item in reply["output"].as_array_mut().into_iter().flatten() {
            if self.name == "GPT" && item["type"] == "reasoning" {
                item["encrypted_content"] = json!(SEALED);
            }
        }
        reply
    }

    fn for_app(&self, app: DialectId) -> Value {
        let ctx = context(
            EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off),
            &built_in(self.provider),
            Some(self.family),
        );
        let body = serde_json::to_vec(&self.recorded()).unwrap();
        let reply =
            dispatch::decode_response(self.dialect, 200, &HeaderList::new(), &body, &ctx).unwrap();
        let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
        serde_json::from_slice(&dispatch::encode_response(app, &reply, &enc).unwrap()).unwrap()
    }

    /// The arguments of the calls in the recording itself, before Kaeso reads it.
    fn arguments(&self) -> Vec<Value> {
        let reply = self.recorded();
        let every = |list: &Value, of: &dyn Fn(&Value) -> Option<Value>| -> Vec<Value> {
            list.as_array().unwrap().iter().filter_map(of).collect()
        };
        match self.dialect {
            RESPONSES => every(&reply["output"], &|item| {
                item["arguments"]
                    .is_string()
                    .then(|| parsed(&item["arguments"]))
            }),
            CHAT => every(&reply["choices"][0]["message"]["tool_calls"], &|call| {
                Some(parsed(&call["function"]["arguments"]))
            }),
            ANTHROPIC => every(&reply["content"], &|block| {
                (block["type"] == "tool_use").then(|| block["input"].clone())
            }),
            _ => every(&reply["candidates"][0]["content"]["parts"], &|part| {
                Some(part.get("functionCall")?["args"].clone())
            }),
        }
    }

    /// What only this family's provider can read: signatures and encrypted reasoning.
    fn sealed(&self) -> Vec<String> {
        fn collect(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Array(all) => all.iter().for_each(|v| collect(v, out)),
                Value::Object(fields) => {
                    let redacted = ["redacted_thinking", "reasoning.encrypted"]
                        .iter()
                        .any(|ty| v["type"] == *ty);
                    for (key, v) in fields {
                        match (key.as_str(), v.as_str()) {
                            ("signature" | "thoughtSignature" | "encrypted_content", Some(s)) => {
                                out.push(s.to_owned());
                            }
                            ("data", Some(s)) if redacted => out.push(s.to_owned()),
                            _ => collect(v, out),
                        }
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        collect(&self.recorded(), &mut out);
        out.retain(|s| !s.is_empty());
        out
    }

    /// Whether an app's format has a place for what the family's provider signed.
    fn fits(&self, app: DialectId) -> bool {
        [RESPONSES, ANTHROPIC, self.dialect].contains(&app)
    }

    /// Every platform that serves Claude reads what one of them signed; anything else, only the
    /// provider that made it.
    fn reads(&self, target: &Target) -> bool {
        match self.name {
            "Claude" => target.serves_claude(),
            "GPT" => target.may_be_openai(),
            _ => target.dialect == self.dialect && target.provider.id() == self.provider,
        }
    }

    /// Whether `target` has to get them back. A custom provider that may be OpenAI doesn't: where the
    /// history names OpenAI as the writer, it is another provider.
    fn wants(&self, target: &Target) -> bool {
        self.reads(target) && (self.name != "GPT" || target.provider.id() == self.provider)
    }
}

pub(crate) struct Turn {
    family: &'static Family,
    pub(crate) items: Vec<Value>,
    arguments: Vec<Value>,
    sealed: Vec<String>,
    /// Whether the app keeps `sealed` in its history.
    keeps: bool,
}

fn parsed(arguments: &Value) -> Value {
    serde_json::from_str(arguments.as_str().unwrap()).unwrap()
}

/// A question, the model's reply with its calls, their results and, once `done`, the answer.
pub(crate) fn turn(app: DialectId, family: &'static Family, tag: &str, done: bool) -> Turn {
    let reply = family.for_app(app);
    let arguments = family.arguments();
    let mut calls = 0;
    let (ask, result, answer) = (
        format!("{tag}-question"),
        format!("{tag}-result"),
        format!("{tag}-answer"),
    );
    let mut items = Vec::new();
    match app {
        RESPONSES => {
            items.push(json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": ask}]}));
            let output = reply["output"].as_array().unwrap();
            items.extend(output.iter().cloned());
            for call in output.iter().filter(|i| i["type"] == "function_call") {
                calls += 1;
                items.push(json!({"type": "function_call_output", "call_id": call["call_id"], "output": result}));
            }
            if done {
                items.push(
                    json!({"type": "message", "role": "assistant", "phase": "final_answer",
                    "content": [{"type": "output_text", "text": answer}]}),
                );
            }
        }
        ANTHROPIC => {
            items.push(json!({"role": "user", "content": [{"type": "text", "text": ask}]}));
            items.push(json!({"role": "assistant", "content": reply["content"]}));
            let mut results = Vec::new();
            for call in reply["content"].as_array().unwrap() {
                if call["type"] == "tool_use" {
                    calls += 1;
                    results.push(json!({"type": "tool_result", "tool_use_id": call["id"], "content": result}));
                }
            }
            items.push(json!({"role": "user", "content": results}));
            if done {
                items.push(
                    json!({"role": "assistant", "content": [{"type": "text", "text": answer}]}),
                );
            }
        }
        CHAT => {
            items.push(json!({"role": "user", "content": ask}));
            let m = &reply["choices"][0]["message"];
            let mut said = json!({"role": "assistant", "content": m["content"], "tool_calls": m["tool_calls"]});
            if m["reasoning_content"].is_string() {
                said["reasoning_content"] = m["reasoning_content"].clone();
            }
            items.push(said);
            for call in m["tool_calls"].as_array().unwrap() {
                calls += 1;
                items.push(json!({"role": "tool", "tool_call_id": call["id"], "content": result}));
            }
            if done {
                items.push(json!({"role": "assistant", "content": answer}));
            }
        }
        _ => {
            items.push(json!({"role": "user", "parts": [{"text": ask}]}));
            let mut content = reply["candidates"][0]["content"].clone();
            // Gemini CLI does this itself for the first call of a content without a signature:
            // https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/core/geminiChat.ts
            let parts = content["parts"].as_array_mut().unwrap();
            if let Some(call) = parts.iter_mut().find(|p| p.get("functionCall").is_some())
                && call.get("thoughtSignature").is_none()
            {
                call["thoughtSignature"] = json!("skip_thought_signature_validator");
            }
            items.push(content.clone());
            let mut results = Vec::new();
            for call in content["parts"].as_array().unwrap() {
                let Some(call) = call.get("functionCall") else {
                    continue;
                };
                calls += 1;
                results.push(json!({"functionResponse": {"id": call["id"], "name": call["name"], "response": {"output": result}}}));
            }
            items.push(json!({"role": "user", "parts": results}));
            if done {
                items.push(json!({"role": "model", "parts": [{"text": answer}]}));
            }
        }
    }
    assert!(calls > 0, "{} calls no tool", family.name);
    assert_eq!(calls, arguments.len(), "{} in {app}", family.name);
    Turn {
        family,
        items,
        arguments,
        sealed: family.sealed(),
        keeps: family.fits(app),
    }
}

pub(crate) fn request(
    app: DialectId,
    history: Vec<Value>,
    ask: Option<&str>,
    more_tools: Vec<Value>,
) -> Request {
    decoded(app, &body_of(app, history, ask, more_tools))
}

pub(crate) fn body_of(
    app: DialectId,
    mut history: Vec<Value>,
    ask: Option<&str>,
    more_tools: Vec<Value>,
) -> Value {
    let schema = json!({"type": "object", "properties": {"location": {"type": "string"}}});
    let mut body = match app {
        RESPONSES => {
            history.extend(ask.map(|q| json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": q}]})));
            json!({"model": "m", "stream": true, "store": false, "instructions": "the-system", "input": history,
                "include": ["reasoning.encrypted_content"], "parallel_tool_calls": true,
                "tools": [{"type": "function", "name": "get_weather", "parameters": schema}]})
        }
        ANTHROPIC => {
            history.extend(
                ask.map(|q| json!({"role": "user", "content": [{"type": "text", "text": q}]})),
            );
            json!({"model": "m", "stream": true, "max_tokens": 4096, "system": [{"type": "text", "text": "the-system"}],
                "messages": history, "tools": [{"name": "get_weather", "input_schema": schema}]})
        }
        CHAT => {
            history.insert(0, json!({"role": "system", "content": "the-system"}));
            history.extend(ask.map(|q| json!({"role": "user", "content": q})));
            json!({"model": "m", "stream": true, "max_tokens": 4096, "messages": history,
                "tools": [{"type": "function", "function": {"name": "get_weather", "parameters": schema}}]})
        }
        _ => {
            history.extend(ask.map(|q| json!({"role": "user", "parts": [{"text": q}]})));
            json!({"systemInstruction": {"parts": [{"text": "the-system"}]}, "contents": history,
                "tools": [{"functionDeclarations": [{"name": "get_weather", "parametersJsonSchema": schema}]}]})
        }
    };
    body["tools"].as_array_mut().unwrap().extend(more_tools);
    body
}

pub(crate) fn decoded(app: DialectId, body: &Value) -> Request {
    let bytes = serde_json::to_vec(body).unwrap();
    let headers = HeaderList::new();
    if app == GEMINI {
        dispatch::decode_gemini_request("m", GeminiAction::StreamGenerateContent, &bytes, &headers)
    } else {
        dispatch::decode_request(app, RequestKind::Generate, &bytes, &headers)
    }
    .unwrap()
}

fn holds_arguments(body: &Value, wanted: &Value) -> bool {
    match body {
        Value::String(s) if s.starts_with('{') => {
            serde_json::from_str::<Value>(s).is_ok_and(|v| v == *wanted)
        }
        Value::Array(all) => all.iter().any(|v| holds_arguments(v, wanted)),
        Value::Object(fields) => {
            body == wanted || fields.values().any(|v| holds_arguments(v, wanted))
        }
        _ => false,
    }
}

pub(crate) type Found = BTreeMap<String, BTreeSet<String>>;

// Perplexity's Sonar takes no tools.
pub(crate) fn takers_of_tools() -> Vec<Target> {
    let mut all = targets();
    all.retain(|t| t.provider.id() != "perplexity");
    all
}

struct Unproven {
    family: &'static str,
    to: &'static [&'static str],
    why: &'static str,
    settled_by: &'static str,
}

const NOT_NAMED: &str = "Claude Code keeps a signature as Claude wrote it, and Kaeso sends one that names no writer to every provider of the format.";

// Where signatures go that the provider can't read, and nobody knows what it does with them. Not a
// list of what works: a provider that isn't in it fails, and so does one that no longer gets any.
const UNPROVEN: [Unproven; 3] = [
    Unproven {
        family: "Claude",
        to: &[
            "anthropic_messages/alibaba",
            "anthropic_messages/deepseek",
            "anthropic_messages/fireworks-ai",
            "anthropic_messages/hetzner",
            "anthropic_messages/huggingface",
            "anthropic_messages/minimax",
            "anthropic_messages/moonshotai",
            "anthropic_messages/ollama-cloud",
            "anthropic_messages/qianfan",
            "anthropic_messages/sambanova",
            "anthropic_messages/tencent-tokenhub",
            "anthropic_messages/zai",
        ],
        why: NOT_NAMED,
        settled_by: "a recorded reply of the provider to a conversation with a thinking block Claude signed",
    },
    Unproven {
        family: "Claude",
        to: &[
            "anthropic_messages/custom",
            "anthropic_messages/docker-model-runner",
            "anthropic_messages/jan",
            "anthropic_messages/koboldcpp",
            "anthropic_messages/llama-cpp",
            "anthropic_messages/lm-studio",
            "anthropic_messages/lmdeploy",
            "anthropic_messages/localai",
            "anthropic_messages/mlx-lm",
            "anthropic_messages/nim",
            "anthropic_messages/ollama",
            "anthropic_messages/sglang",
            "anthropic_messages/tabbyapi",
            "anthropic_messages/tgi",
            "anthropic_messages/vllm",
            "anthropic_messages/xinference",
        ],
        why: NOT_NAMED,
        settled_by: "the server's source, or a recorded reply to a thinking block Claude signed",
    },
    Unproven {
        family: "Gemini",
        to: &["gemini/gemini-agent-platform"],
        why: "Gemini CLI keeps a signature as Gemini wrote it, and it doesn't say which of Google's two platforms signed.",
        settled_by: "a recorded reply of the Agent Platform to a signature of Google AI Studio",
    },
];

fn gets_foreign(family: &str) -> String {
    format!("gets what only {family}'s provider can read")
}

/// Takes what `UNPROVEN` names out of `found`, and adds what it names and doesn't happen.
fn without_unproven(app: DialectId, found: &mut Found) {
    for one in UNPROVEN {
        let Unproven {
            family,
            to,
            why,
            settled_by,
        } = one;
        if !FAMILIES
            .iter()
            .any(|f| f.name == family && f.dialect == app)
        {
            continue;
        }
        let mut ways = found.remove(&gets_foreign(family)).unwrap_or_default();
        for to in to {
            let before = ways.len();
            ways.retain(|way| !way.contains(&format!("> {to},")));
            if ways.len() == before {
                let what =
                    format!("isn't unproven any more ({why} Open until there is {settled_by}.)");
                found.entry(what).or_default().insert((*to).to_owned());
            }
        }
        if !ways.is_empty() {
            found.insert(gets_foreign(family), ways);
        }
    }
}

pub(crate) fn problems(
    target: &Target,
    body: &Value,
    words: &[String],
    turns: &[Turn],
) -> Vec<String> {
    let text = body.to_string();
    let mut out: Vec<String> = faults(target.dialect, body).into_iter().collect();
    let lost = words.iter().filter(|w| !text.contains(w.as_str()));
    out.extend(lost.map(|w| format!("{w} is lost")));
    for turn in turns {
        let lost = turn.arguments.iter().filter(|a| !holds_arguments(body, a));
        out.extend(lost.map(|a| format!("the arguments {a} are lost")));
        let (family, sealed) = (turn.family, &turn.sealed);
        let kept = sealed.iter().filter(|s| text.contains(s.as_str())).count();
        if turn.keeps && family.wants(target) && kept < sealed.len() {
            out.push(format!("{} loses its own signatures", family.name));
        } else if !family.reads(target) && kept > 0 {
            out.push(gets_foreign(family.name));
        }
    }
    out
}

/// Fails with what was found, each with the providers it holds for and one way to get there.
pub(crate) fn report(found: &Found) {
    let lines: Vec<String> = found
        .iter()
        .map(|(what, ways)| {
            let at: BTreeSet<&str> = ways
                .iter()
                .flat_map(|way| way.split([' ', ',']))
                .filter(|word| word.contains('/'))
                .collect();
            let at: Vec<&str> = at.into_iter().collect();
            let one = ways.first().map(String::as_str).unwrap_or_default();
            format!("{what}: {}, as {one}", at.join(" "))
        })
        .collect();
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

pub(crate) fn pairs() -> impl Iterator<Item = [&'static Family; 2]> {
    FAMILIES.iter().flat_map(|first| {
        let others = FAMILIES.iter().filter(|f| f.name != first.name);
        others.map(move |second| [first, second])
    })
}

fn goes_on_everywhere(app: DialectId) {
    let targets = takers_of_tools();
    let mut found = Found::new();
    for [first, second] in pairs() {
        for new_turn in [true, false] {
            let turns = [
                turn(app, first, "first", true),
                turn(app, second, "second", new_turn),
            ];
            let mut words = vec![
                "the-system",
                "first-question",
                "first-result",
                "first-answer",
                "second-question",
                "second-result",
            ];
            if new_turn {
                words.extend(["second-answer", "third-question"]);
            }
            let words: Vec<String> = words.into_iter().map(str::to_owned).collect();
            let ask = new_turn.then_some("third-question");
            let history = turns.iter().flat_map(|t| t.items.clone()).collect();
            let req = request(app, history, ask, Vec::new());
            let when = if new_turn { "next turn" } else { "same turn" };
            for target in &targets {
                let all = match target.send(&req) {
                    Ok(sent) => problems(target, &sent.body, &words, &turns),
                    Err(e) => vec![format!("refused: {e}")],
                };
                for what in all {
                    let to = target.name();
                    let way = format!("{} > {} > {to}, {when}", first.name, second.name);
                    found.entry(what).or_default().insert(way);
                }
            }
        }
    }
    without_unproven(app, &mut found);
    report(&found);
}

struct Everything {
    items: Vec<Value>,
    tools: Vec<Value>,
    words: Vec<String>,
}

/// Every case all providers have to take, as one conversation: each with words and ids of its own.
/// Those with a tool list in the conversation stay out; the test puts two such lists in itself.
fn everything_codex_keeps() -> Everything {
    let mut all = Everything {
        items: Vec::new(),
        tools: Vec::new(),
        words: Vec::new(),
    };
    let cases = cases().into_iter();
    for (i, case) in cases
        .filter(|c| c.everywhere && c.except.is_empty())
        .filter(|c| !c.body["input"].to_string().contains("additional_tools"))
        .enumerate()
    {
        let mut text = case.body["input"].to_string();
        for word in &case.keep {
            // A name only `tools` holds, or image data, which has to stay valid base64.
            if !text.contains(word.as_str()) || word.starts_with("iVBOR") {
                all.words.push(word.clone());
                continue;
            }
            let own = format!("{word}-in-{i}");
            text = text.replace(word.as_str(), &own);
            all.words.push(own);
        }
        let mut items: Vec<Value> = serde_json::from_str(&text).unwrap();
        for item in &mut items {
            for key in ["id", "call_id"] {
                if let Some(id) = item[key].as_str() {
                    item[key] = json!(format!("{id}_{i}"));
                }
            }
        }
        all.items.extend(items);
        for tool in case.body["tools"].as_array().into_iter().flatten() {
            let names = tool_names(tool);
            let same = |t: &Value| tool_names(t).iter().any(|n| names.contains(n));
            if !all.tools.iter().any(same) {
                all.tools.push(tool.clone());
            }
        }
    }
    all
}

// A tool offered twice, or one of the lists Codex wrote for the model before.
fn former_tools(target: &Target, body: &Value) -> Vec<String> {
    if target.reads_items() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for name in tools_offered(target.dialect, body) {
        if !seen.insert(name.clone()) {
            out.push(format!("`{name}` is offered twice"));
        }
    }
    let text = body.to_string();
    if ["former-list", "earlier-list"]
        .iter()
        .any(|l| text.contains(l))
    {
        out.push("a former model's tool is offered".to_owned());
    }
    out
}

// With what Codex's own `/compact` leaves at the start, which it writes for every model but
// OpenAI's, a user message, and with the tool lists of two GPT turns.
#[test]
fn a_codex_conversation_with_everything_in_it_goes_on_with_every_other_model() {
    let targets = takers_of_tools();
    let mut found = Found::new();
    let summary = json!({"type": "message", "role": "user",
        "content": [{"type": "input_text", "text": "the-summary of the work so far"}]});
    let mixed = everything_codex_keeps();
    assert!(mixed.items.len() > 60, "only {} items", mixed.items.len());
    // Each family once before and once after the rest: `goes_on_everywhere` has every pair.
    let next = FAMILIES.iter().cycle().skip(1);
    for (first, second) in FAMILIES.iter().zip(next) {
        let turns = [
            turn(RESPONSES, first, "first", true),
            turn(RESPONSES, second, "second", true),
        ];
        let mut words = mixed.words.clone();
        for word in [
            "the-summary",
            "first-answer",
            "second-result",
            "third-question",
        ] {
            words.push(word.to_owned());
        }
        let [a, b] = [&turns[0].items, &turns[1].items].map(Clone::clone);
        let start = vec![summary.clone(), list_in_conversation("former")];
        let again = vec![list_in_conversation("earlier")];
        let history = [start, a, mixed.items.clone(), again, b].concat();
        let req = request(
            RESPONSES,
            history,
            Some("third-question"),
            mixed.tools.clone(),
        );
        for target in &targets {
            let all = match target.send(&req) {
                Ok(Sent { body, .. }) => {
                    let mut all = problems(target, &body, &words, &turns);
                    all.extend(former_tools(target, &body));
                    all
                }
                Err(e) => vec![format!("refused: {e}")],
            };
            for what in all {
                let way = format!("{} > {} > {}", first.name, second.name, target.name());
                found.entry(what).or_default().insert(way);
            }
        }
    }
    report(&found);
}

#[test]
fn a_codex_conversation_goes_on_with_every_other_model() {
    goes_on_everywhere(RESPONSES);
}

#[test]
fn a_claude_code_conversation_goes_on_with_every_other_model() {
    goes_on_everywhere(ANTHROPIC);
}

#[test]
fn an_opencode_or_grok_conversation_goes_on_with_every_other_model() {
    goes_on_everywhere(CHAT);
}

#[test]
fn a_gemini_cli_conversation_goes_on_with_every_other_model() {
    goes_on_everywhere(GEMINI);
}

use std::borrow::Cow;
use std::fmt;

use kaeso_kpp::{Block, DialectId, Extras, RawJson, Request, ToolDef};
use serde::Serialize;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use super::unpriced::{Unpriced, client_tool, shown};

/// A model a request names for its provider to use beside its own `model`: a fallback, or the
/// model of a tool or a plugin the provider runs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
pub struct Further {
    /// Where the request names it, such as `providerOptions.gateway.models`.
    pub field: String,
    /// The name as the provider reads it; empty where Kaeso can't tell which models the field
    /// names.
    pub model: String,
    /// Whether it only narrows what a router chooses from, as OpenRouter's `allowed_models` does,
    /// or is one apps set by habit: it counts only where a list says which models may be used.
    pub narrows: bool,
}

impl Further {
    /// The refusal of a spend budget, which can't hold what a model without a price costs.
    pub fn unpriced(&self) -> Unpriced {
        let root = self.field.split('.').next().unwrap_or_default();
        let param = ROOTS.iter().find(|r| **r == root).unwrap_or(&"model");
        let feature = if self.model.is_empty() {
            &self.field
        } else {
            &self.model
        };
        Unpriced::new(param, shown(feature))
    }
}

const ROOTS: &[&str] = &[
    "models",
    "fallbacks",
    "context_window_fallbacks",
    "content_policy_fallbacks",
    "tools",
    "input",
    "messages",
    "providerOptions",
    "plugins",
    "compound_custom",
    "extra_body",
    "preset",
];

// Fields of a request that hold settings of a gateway or a router, some of which name models:
// Vercel's `providerOptions.gateway.models`
// (https://vercel.com/docs/ai-gateway/models-and-providers/model-fallbacks), OpenRouter's
// `plugins` (https://openrouter.ai/openapi.json), Groq's `compound_custom.models`
// (https://console.groq.com/docs/api-reference#chat-create) and OrcaRouter's `extra_body.models`
// (https://docs.orcarouter.ai/routing/model-fallbacks).
const SETTINGS: &[&str] = &[
    "providerOptions",
    "plugins",
    "compound_custom",
    "extra_body",
];

// `models` lists fallbacks at OpenRouter, Vercel, OrcaRouter, Perplexity and DeepInfra
// (https://docs.deepinfra.com/api-reference/chat-completions/openai-chat-completions), and
// `fallbacks` at Anthropic
// (https://platform.claude.com/docs/en/build-with-claude/refusals-and-fallback/server-side-fallback/requests)
// and OpenRouter. Models with a part of their own end in `_model` or `_models`, such as Together's
// `safety_model`, Groq's `answering_model` and the `analysis_models` of OpenRouter's Fusion.
// Vertex AI's `llmRanker` has a `modelName`
// (https://docs.cloud.google.com/gemini-enterprise-agent-platform/reference/models/rag-api).
// OpenRouter's `preset` stands for settings kept there, which may hold models of their own
// (https://openrouter.ai/docs/guides/features/presets), and LiteLLM takes `context_window_fallbacks`
// and `content_policy_fallbacks` beside `fallbacks`
// (https://docs.litellm.ai/docs/proxy/reliability). `excluded_models` only takes models away.
fn names_models(key: &str) -> bool {
    matches!(
        key,
        "model" | "models" | "fallbacks" | "modelName" | "model_name" | "preset"
    ) || key.ends_with("_fallbacks")
        || key.ends_with("_model")
        || (key.ends_with("_models") && key != "excluded_models")
}

// Vertex AI's rank service has models of its own, which only sort what a search found: no request
// can be sent to one, so no list of models could allow it.
const RANK_SERVICE: &[&str] = &["rankService", "rank_service"];

// A key written twice is read twice: which of the two counts is up to the provider.
enum Json<'a> {
    Text(Cow<'a, str>),
    List(Vec<Json<'a>>),
    Object(Vec<(Cow<'a, str>, Json<'a>)>),
    Other,
}

impl<'de: 'a, 'a> Deserialize<'de> for Json<'a> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Json<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON value")
            }
            fn visit_bool<E>(self, _: bool) -> Result<Json<'de>, E> {
                Ok(Json::Other)
            }
            fn visit_i64<E>(self, _: i64) -> Result<Json<'de>, E> {
                Ok(Json::Other)
            }
            fn visit_u64<E>(self, _: u64) -> Result<Json<'de>, E> {
                Ok(Json::Other)
            }
            fn visit_f64<E>(self, _: f64) -> Result<Json<'de>, E> {
                Ok(Json::Other)
            }
            fn visit_unit<E>(self) -> Result<Json<'de>, E> {
                Ok(Json::Other)
            }
            fn visit_borrowed_str<E>(self, s: &'de str) -> Result<Json<'de>, E> {
                Ok(Json::Text(Cow::Borrowed(s)))
            }
            fn visit_str<E>(self, s: &str) -> Result<Json<'de>, E> {
                Ok(Json::Text(Cow::Owned(s.to_owned())))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json<'de>, A::Error> {
                let mut list = Vec::new();
                while let Some(v) = seq.next_element()? {
                    list.push(v);
                }
                Ok(Json::List(list))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json<'de>, A::Error> {
                let mut fields = Vec::new();
                while let Some(key) = map.next_key::<Cow<'de, str>>()? {
                    fields.push((key, map.next_value()?));
                }
                Ok(Json::Object(fields))
            }
        }
        d.deserialize_any(Read)
    }
}

impl Json<'_> {
    // Every value written under `name`.
    fn all<'j>(&'j self, name: &'j str) -> impl Iterator<Item = &'j Json<'j>> {
        let fields: &[_] = match self {
            Json::Object(fields) => fields,
            _ => &[],
        };
        fields
            .iter()
            .filter(move |(k, _)| k == name)
            .map(|(_, v)| v)
    }

    fn text(&self) -> Option<&str> {
        match self {
            Json::Text(s) => Some(s),
            _ => None,
        }
    }
}

// No provider takes near as many; a list of any length would be work without an end.
const MOST: usize = 128;
const MOST_READ: usize = 8 * MOST;

// Where a value stands, from the inside out, so that only a name that counts costs a text.
struct At<'a> {
    key: &'a str,
    within: Option<&'a At<'a>>,
}

impl<'a> At<'a> {
    fn root(key: &'a str) -> At<'a> {
        At { key, within: None }
    }

    fn key(&'a self, key: &'a str) -> At<'a> {
        At {
            key,
            within: Some(self),
        }
    }

    fn path(&self) -> String {
        const LONGEST: usize = 120;
        let mut keys = Vec::new();
        let mut at = Some(self);
        while let Some(here) = at {
            keys.push(here.key);
            at = here.within;
        }
        let mut path = String::new();
        for (i, key) in keys.iter().rev().enumerate() {
            if i > 0 {
                path.push('.');
            }
            path.extend(key.chars().filter(|c| !c.is_control()).take(LONGEST));
            if path.len() > LONGEST {
                break;
            }
        }
        if path.chars().count() > LONGEST {
            path = path.chars().take(LONGEST - 1).chain(['…']).collect();
        }
        path
    }
}

#[derive(Default)]
struct Names {
    found: Vec<Further>,
    read: usize,
}

impl Names {
    fn push(&mut self, at: &At<'_>, model: &str) {
        if self.found.len() > MOST || self.read > MOST_READ {
            return;
        }
        self.read += 1;
        // A set of models under one name, a pattern, or more names than Kaeso reads.
        let unread = self.found.len() == MOST
            || self.read > MOST_READ
            || model.contains('*')
            || model.chars().any(char::is_control)
            || (at.key.ends_with("fallbacks") && model == "default")
            || at.key == "preset";
        let found = Further {
            field: at.path(),
            model: if unread { "" } else { model }.to_owned(),
            narrows: at.key == "allowed_models",
        };
        if !self.found.contains(&found) {
            self.found.push(found);
        }
    }

    // JSON a provider may still read, such as with a number too large for a float, may name models
    // Kaeso can't see. A tool only does where it has a key for one.
    fn parsed<'a>(&mut self, raw: &'a RawJson, at: &At<'_>, tool: bool) -> Option<Json<'a>> {
        let parsed = raw.parse::<Json<'_>>().ok();
        let names = || {
            ["model", "fallbacks", "preset", "\\u00"]
                .iter()
                .any(|key| raw.get().contains(key))
        };
        if parsed.is_none() && (!tool || names()) {
            self.push(at, "");
        }
        parsed
    }

    fn read(&mut self, value: &Json<'_>, at: &At<'_>, naming: bool) {
        match value {
            Json::Text(model) if naming && !model.trim().is_empty() => self.push(at, model.trim()),
            Json::List(list) => {
                for v in list {
                    self.read(v, at, naming);
                }
            }
            // An object where a model's name belongs may have it as a key, as LiteLLM's
            // `[{"asked": ["instead"]}]` does.
            Json::Object(fields) if naming && !fields.iter().any(|(k, _)| names_models(k)) => {
                if fields.is_empty() {
                    self.push(at, "");
                }
                for (key, v) in fields {
                    self.push(at, key);
                    match v {
                        Json::Other => self.push(at, ""),
                        v => self.read(v, at, true),
                    }
                }
            }
            Json::Object(fields) => {
                for (key, v) in fields {
                    // The schema of a tool's parameters describes a call and makes none.
                    let schema = key == "properties" && at.key == "parameters";
                    if schema || RANK_SERVICE.contains(&&**key) {
                        continue;
                    }
                    self.read(v, &at.key(key), names_models(key));
                }
            }
            Json::Text(_) | Json::Other => {}
        }
    }

    fn fields(&mut self, extras: &Extras, egress: DialectId) {
        for (key, raw) in extras.fields_for(egress).into_iter().flatten() {
            let names = names_models(key) && key != "model";
            let at = At::root(key);
            if (names || SETTINGS.contains(&key.as_str()))
                && let Some(value) = self.parsed(raw, &at, false)
            {
                self.read(&value, &at, names);
            }
        }
    }

    // Anthropic's advisor and OpenAI's image generation name a model on the tool, OpenRouter's
    // server tools in its `parameters` and Vertex AI's search in its `retrieval`.
    // A tool the app runs may have a parameter called `model`, which names none.
    fn tool(&mut self, tool: &Json<'_>, at: &At<'_>) {
        let runs_in_app = |ty: &str| ty == "function" || client_tool(ty);
        let mut types = tool.all("type").filter_map(Json::text).peekable();
        if types.peek().is_some() && types.all(runs_in_app) {
            return;
        }
        let Json::Object(fields) = tool else {
            return;
        };
        for (key, v) in fields {
            let names = names_models(key);
            if names || key == "parameters" || key == "retrieval" {
                self.read(v, &at.key(key), names);
            }
        }
    }

    // Tools a conversation brings along: OpenAI's `additional_tools` item and Anthropic's
    // `tool_addition` block.
    fn later_tools(&mut self, item: &RawJson, at: &At<'_>) {
        if !may_hold(item.get()) {
            return;
        }
        let Some(value) = self.parsed(item, at, true) else {
            return;
        };
        for tools in value.all("tools") {
            if let Json::List(tools) = tools {
                for tool in tools {
                    self.tool(tool, &at.key("tools"));
                }
            }
        }
        for tool in value.all("tool").flat_map(|t| t.all("definition")) {
            self.tool(tool, &at.key("tool").key("definition"));
        }
    }
}

// Long conversations hold many items without tools, which aren't worth reading. A letter written as
// an escape, `\u006x` or `\u007x`, may hide the key; no encoder writes one so by itself.
fn may_hold(json: &str) -> bool {
    ["\"tools\"", "\"definition\"", "\\u006", "\\u007"]
        .iter()
        .any(|key| json.contains(key))
}

fn extras_of(request: &Request) -> Option<&Extras> {
    Some(match request {
        Request::Generate(r) | Request::CountTokens(r) => &r.extras,
        Request::Embed(r) => &r.extras,
        Request::Image(r) => &r.extras,
        Request::Speech(r) => &r.extras,
        Request::Transcription(r) => &r.extras,
        Request::Video(r) => &r.extras,
        Request::Decide(r) => &r.extras,
        Request::Rerank(r) => &r.extras,
        _ => return None,
    })
}

/// Every model `request` names beside its own when it goes out as `egress`, each once per field.
///
/// OpenAI's `moderation.model` isn't one: it only scores the text, for free, and no request can
/// be sent to it.
pub fn further_models(request: &Request, egress: DialectId) -> Vec<Further> {
    let mut names = Names::default();
    if let Some(extras) = extras_of(request) {
        names.fields(extras, egress);
    }
    if let Request::Generate(g) | Request::CountTokens(g) = request {
        for (i, tool) in g.tools.iter().enumerate() {
            if let ToolDef::Unknown(item) = tool
                && item.origin.is(egress)
            {
                let (tools, i) = (At::root("tools"), i.to_string());
                let at = tools.key(&i);
                if let Some(value) = names.parsed(&item.raw, &at, true) {
                    names.tool(&value, &at);
                }
            }
        }
        let at = At::root(match egress {
            DialectId::OpenAiResponses => "input",
            _ => "messages",
        });
        for block in g.all_blocks() {
            if let Block::Unknown(item) = block
                && item.origin.is(egress)
            {
                names.later_tools(&item.raw, &at);
            }
        }
    }
    names.found
}

/// An attempt on another model after the one before it declined, with what its entry in Claude's
/// `fallbacks` sets for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct Attempt {
    pub model: String,
    #[serde(default)]
    max_tokens: Option<u32>,
    #[serde(default)]
    speed: Option<String>,
}

impl Attempt {
    /// The request as this attempt runs it, as far as its cost depends on it.
    pub fn of(&self, request: &Request) -> Request {
        let mut request = request.clone();
        if let Request::Generate(g) = &mut request {
            if self.max_tokens.is_some() {
                g.sampling.max_output_tokens = self.max_tokens;
            }
            if let Some(speed) = self
                .speed
                .as_ref()
                .and_then(|s| RawJson::from_serialize(s).ok())
            {
                g.extras.fields.insert("speed".to_owned(), speed);
            }
        }
        request
    }
}

/// The attempts Claude's `fallbacks` lists: each one that runs is billed, also one that declines
/// partway, so a request may cost all of them.
pub fn fallback_attempts(request: &Request, egress: DialectId) -> Vec<Attempt> {
    let Request::Generate(g) = request else {
        return Vec::new();
    };
    g.extras
        .fields_for(egress)
        .filter(|_| egress == DialectId::AnthropicMessages)
        .and_then(|fields| fields.get("fallbacks"))
        .and_then(|raw| raw.parse::<Vec<Attempt>>().ok())
        .unwrap_or_default()
}

/// Whether what a reply says answered is `model`, which providers also write with a date behind it,
/// without the maker before it, or with dots for hyphens.
pub fn answers_as(said: &str, model: &str) -> bool {
    let bare = |id: &str| {
        let id = id.rsplit('/').next().unwrap_or(id);
        id.to_ascii_lowercase().replace('.', "-")
    };
    let (said, model) = (bare(said), bare(model));
    let Some(rest) = said.strip_prefix(model.as_str()) else {
        return false;
    };
    let dated = |date: &str| {
        date.bytes().all(|b| b.is_ascii_digit() || b == b'-')
            && date.bytes().filter(u8::is_ascii_digit).count() >= 4
    };
    rest.is_empty() || rest.strip_prefix(['-', '@']).is_some_and(dated)
}

#[cfg(test)]
mod tests {
    use kaeso_codecs::{HeaderList, dispatch};
    use kaeso_kpp::RequestKind;
    use serde_json::{Value, json};

    use super::*;

    fn named(dialect: DialectId, body: &str) -> Vec<(String, String)> {
        let kind = match dialect {
            DialectId::OpenAiEmbeddings => RequestKind::Embed,
            _ => RequestKind::Generate,
        };
        let request =
            dispatch::decode_request(dialect, kind, body.as_bytes(), &HeaderList::new()).unwrap();
        further_models(&request, dialect)
            .into_iter()
            .map(|f| (f.field, f.model))
            .collect()
    }

    fn with(dialect: DialectId, more: Value) -> Vec<(String, String)> {
        let mut body = match dialect {
            DialectId::OpenAiResponses => json!({ "model": "m", "input": "Hi" }),
            DialectId::OpenAiEmbeddings => json!({ "model": "m", "input": "Hi" }),
            DialectId::Gemini => json!({ "contents": [{ "parts": [{ "text": "Hi" }] }] }),
            _ => {
                json!({ "model": "m", "max_tokens": 9, "messages": [{ "role": "user", "content": "Hi" }] })
            }
        };
        body.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        named(dialect, &body.to_string())
    }

    fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
        want.iter()
            .map(|(f, m)| ((*f).to_owned(), (*m).to_owned()))
            .collect()
    }

    const CHAT: DialectId = DialectId::OpenAiChat;
    const RESPONSES: DialectId = DialectId::OpenAiResponses;
    const MESSAGES: DialectId = DialectId::AnthropicMessages;

    #[test]
    fn every_field_that_names_a_model_is_read() {
        for (dialect, body, want) in [
            (
                CHAT,
                json!({ "models": ["a/x", "b/y", "a/x"] }),
                pairs(&[("models", "a/x"), ("models", "b/y")]),
            ),
            (
                CHAT,
                json!({ "providerOptions": { "gateway": { "order": ["azure"], "models": ["a/x", { "model": "b/y" }] } } }),
                pairs(&[
                    ("providerOptions.gateway.models", "a/x"),
                    ("providerOptions.gateway.models.model", "b/y"),
                ]),
            ),
            (
                MESSAGES,
                json!({ "fallbacks": [{ "model": "claude-x", "speed": "fast" }] }),
                pairs(&[("fallbacks.model", "claude-x")]),
            ),
            (
                MESSAGES,
                json!({ "fallbacks": "default" }),
                pairs(&[("fallbacks", "")]),
            ),
            (
                CHAT,
                json!({ "plugins": [{ "id": "fusion", "preset": "general-high", "model": "a/x", "analysis_models": ["b/y"], "excluded_models": ["c/z"] }] }),
                pairs(&[
                    ("plugins.analysis_models", "b/y"),
                    ("plugins.model", "a/x"),
                    ("plugins.preset", ""),
                ]),
            ),
            (
                CHAT,
                json!({ "compound_custom": { "models": { "answering_model": "x", "reasoning_model": null }, "tools": { "enabled_tools": ["web_search"] } } }),
                pairs(&[("compound_custom.models.answering_model", "x")]),
            ),
            (
                CHAT,
                json!({ "extra_body": { "models": ["x"], "route": "fallback" } }),
                pairs(&[("extra_body.models", "x")]),
            ),
            (
                CHAT,
                json!({ "context_window_fallbacks": [{ "a": ["b", "c"] }] }),
                pairs(&[
                    ("context_window_fallbacks", "a"),
                    ("context_window_fallbacks", "b"),
                    ("context_window_fallbacks", "c"),
                ]),
            ),
            (
                CHAT,
                json!({ "fallbacks": [{ "model": "a", "messages": [{ "role": "user" }] }, "b"] }),
                pairs(&[("fallbacks.model", "a"), ("fallbacks", "b")]),
            ),
            (
                CHAT,
                json!({ "safety_model": "guard" }),
                pairs(&[("safety_model", "guard")]),
            ),
            (
                MESSAGES,
                json!({ "tools": [{ "type": "advisor_20260301", "name": "advisor", "model": "claude-x" }] }),
                pairs(&[("tools.0.model", "claude-x")]),
            ),
            (
                RESPONSES,
                json!({ "tools": [{ "type": "web_search" }, { "type": "image_generation", "model": "image-x" }] }),
                pairs(&[("tools.1.model", "image-x")]),
            ),
            (
                RESPONSES,
                json!({ "tools": [{ "type": "openrouter:fusion", "parameters": { "analysis_models": ["a/x"], "model": "b/y" } }] }),
                pairs(&[
                    ("tools.0.parameters.analysis_models", "a/x"),
                    ("tools.0.parameters.model", "b/y"),
                ]),
            ),
            (
                DialectId::Gemini,
                json!({ "tools": [{ "retrieval": { "vertexRagStore": { "ragRetrievalConfig": { "ranking": { "llmRanker": { "modelName": "gemini-x" } } } } } }] }),
                pairs(&[(
                    "tools.0.retrieval.vertexRagStore.ragRetrievalConfig.ranking.llmRanker.modelName",
                    "gemini-x",
                )]),
            ),
            (
                RESPONSES,
                json!({ "input": [{ "type": "additional_tools", "role": "developer", "tools": [{ "type": "image_generation", "model": "image-x" }] }] }),
                pairs(&[("input.tools.model", "image-x")]),
            ),
            (
                MESSAGES,
                json!({ "messages": [{ "role": "user", "content": "Hi" }, { "role": "system", "content": [{ "type": "tool_addition", "tool": { "type": "tool_definition", "definition": { "type": "advisor_20260301", "name": "advisor", "model": "claude-x" } } }] }] }),
                pairs(&[("messages.tool.definition.model", "claude-x")]),
            ),
            (
                DialectId::OpenAiEmbeddings,
                json!({ "providerOptions": { "gateway": { "models": ["a/x"] } } }),
                pairs(&[("providerOptions.gateway.models", "a/x")]),
            ),
        ] {
            assert_eq!(with(dialect, body.clone()), want, "{body}");
        }
    }

    #[test]
    fn what_names_no_model_is_left_alone() {
        for (dialect, body) in [
            (CHAT, json!({ "metadata": { "model": "x" }, "user": "u" })),
            (
                CHAT,
                json!({ "provider": { "order": ["azure"] }, "transforms": ["middle-out"] }),
            ),
            (
                CHAT,
                json!({ "tools": [{ "type": "function", "function": { "name": "f", "parameters": { "type": "object", "properties": { "model": { "type": "string", "enum": ["x"] } } } } }] }),
            ),
            (
                RESPONSES,
                json!({ "moderation": { "model": "omni-moderation-latest" } }),
            ),
            (
                RESPONSES,
                json!({ "tools": [{ "type": "image_generation" }] }),
            ),
            (MESSAGES, json!({ "fallbacks": null })),
            (
                DialectId::Gemini,
                json!({ "tools": [{ "retrieval": { "vertexRagStore": { "ragRetrievalConfig": { "ranking": { "rankService": { "modelName": "semantic-ranker-512@latest" } } } } } }] }),
            ),
        ] {
            assert_eq!(with(dialect, body.clone()), pairs(&[]), "{body}");
        }
    }

    #[test]
    fn a_name_counts_however_it_is_written() {
        let body = r#"{"model":"m","messages":[{"role":"user","content":"Hi"}],"providerOptions":{"gateway":{"models":["a"],"models":["b"]}}}"#;
        assert_eq!(
            named(CHAT, body),
            pairs(&[
                ("providerOptions.gateway.models", "a"),
                ("providerOptions.gateway.models", "b"),
            ])
        );
    }

    #[test]
    fn a_tool_with_two_types_is_read_as_the_provider_may_read_it() {
        let body = r#"{"model":"m","input":"Hi","tools":[{"type":"custom","type":"image_generation","model":"image-x"}]}"#;
        assert_eq!(
            named(RESPONSES, body),
            pairs(&[("tools.0.model", "image-x")])
        );
    }

    #[test]
    fn a_field_kaeso_cannot_read_names_a_model_it_does_not_know() {
        let body = r#"{"model":"m","messages":[{"role":"user","content":"Hi"}],"providerOptions":{"gateway":{"models":["a"],"n":1e999}}}"#;
        assert_eq!(named(CHAT, body), pairs(&[("providerOptions", "")]));
        let body = r#"{"model":"m","messages":[{"role":"user","content":"Hi"}],"plugins":[{"preset":"general-high","n":1e999}]}"#;
        assert_eq!(named(CHAT, body), pairs(&[("plugins", "")]));
        for sets in [
            json!({ "models": ["anthropic/*"] }),
            json!({ "preset": "mine" }),
            json!({ "models": ["a\u{0}b"] }),
            json!({ "models": {} }),
            json!({ "content_policy_fallbacks": "default" }),
        ] {
            let found = with(CHAT, sets.clone());
            assert!(
                matches!(found.as_slice(), [(_, model)] if model.is_empty()),
                "{sets}"
            );
        }
        let many: Vec<String> = (0..1_000).map(|i| format!("m{i}")).collect();
        let found = with(CHAT, json!({ "models": many }));
        assert_eq!(found.len(), MOST + 1);
        assert_eq!(found.last(), Some(&("models".to_owned(), String::new())));
    }

    // One long key over many small ones would otherwise be written once for each of them.
    #[test]
    fn a_large_object_that_names_nothing_costs_no_more_than_reading_it() {
        let key = "k".repeat(1 << 20);
        let many: serde_json::Map<String, Value> = (0..100_000)
            .map(|i| (i.to_string(), Value::from(0)))
            .collect();
        let mut options = serde_json::Map::new();
        options.insert(key, Value::Object(many));
        options.insert("gateway".to_owned(), json!({ "models": ["a/x"] }));
        let began = std::time::Instant::now();
        assert_eq!(
            with(CHAT, json!({ "providerOptions": options })),
            pairs(&[("providerOptions.gateway.models", "a/x")])
        );
        assert!(began.elapsed() < std::time::Duration::from_secs(20));
    }

    #[test]
    fn claudes_attempts_run_with_what_their_entry_sets() {
        let body = json!({ "model": "m", "max_tokens": 1, "messages": [{ "role": "user", "content": "Hi" }],
            "fallbacks": [{ "model": "a", "max_tokens": 128_000, "speed": "fast" }, { "model": "b", "max_tokens": null }] })
        .to_string();
        let request = dispatch::decode_request(
            MESSAGES,
            RequestKind::Generate,
            body.as_bytes(),
            &HeaderList::new(),
        )
        .unwrap();
        let most = |attempt: &Attempt| match attempt.of(&request) {
            Request::Generate(g) => (
                g.sampling.max_output_tokens,
                g.extras.fields.contains_key("speed"),
            ),
            other => panic!("{other:?}"),
        };
        let attempts = fallback_attempts(&request, MESSAGES);
        assert_eq!(
            attempts
                .iter()
                .map(|a| (a.model.as_str(), most(a)))
                .collect::<Vec<_>>(),
            [("a", (Some(128_000), true)), ("b", (Some(1), false))]
        );
        assert!(fallback_attempts(&request, CHAT).is_empty());
    }

    #[test]
    fn a_reply_names_the_model_that_answered_in_its_own_way() {
        for (said, model, same) in [
            ("claude-opus-4-8", "claude-opus-4-8", true),
            ("gpt-4o-2024-08-06", "gpt-4o", true),
            ("OpenAI/GPT-4o", "gpt-4o", true),
            ("gpt-4o", "openai/gpt-4o", true),
            ("gpt-4", "gpt-4o", false),
            ("gpt-4o", "gpt-4", false),
            ("gpt-5-mini", "gpt-5", false),
            ("gpt-4-0613", "gpt-4", true),
            ("claude-opus-4-7", "claude-opus-4", false),
            ("anthropic/claude-haiku-4.5", "claude-haiku-4-5", true),
        ] {
            assert_eq!(answers_as(said, model), same, "{said} for {model}");
        }
    }
}

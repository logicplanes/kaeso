use std::collections::BTreeSet;
use std::sync::Arc;

use kaeso_codecs::cross::is_claude_family;
use kaeso_codecs::openai_responses::InputItems;
use kaeso_codecs::{EgressCtx, dispatch};
use kaeso_core::catalogue::capability::prepare;
use kaeso_core::catalogue::prices::PriceOrigin;
use kaeso_core::catalogue::{Effective, Fields};
use kaeso_core::provider::{PROVIDERS, ProviderId};
use kaeso_core::providers::{
    CustomAuth, CustomProvider, Draft, GENERATION_DIALECTS, MoreFormat, ProviderRef,
};
use kaeso_core::servers::{SERVERS, ServerKind};
use kaeso_kpp::{DialectId, Request};
use serde_json::Value;

pub(crate) const ANTHROPIC: DialectId = DialectId::AnthropicMessages;
pub(crate) const CHAT: DialectId = DialectId::OpenAiChat;
pub(crate) const CONVERSE: DialectId = DialectId::BedrockConverse;
pub(crate) const GEMINI: DialectId = DialectId::Gemini;
pub(crate) const RESPONSES: DialectId = DialectId::OpenAiResponses;

#[derive(Clone)]
pub(crate) struct Target {
    pub(crate) provider: ProviderRef,
    pub(crate) dialect: DialectId,
    pub(crate) model: &'static str,
    /// The catalogue's family of the model; none for one it doesn't know, as a custom provider's.
    pub(crate) family: Option<&'static str>,
}

pub(crate) struct Sent {
    pub(crate) body: Value,
    pub(crate) left_out: Vec<String>,
    pub(crate) adapted: Vec<String>,
}

pub(crate) fn built_in(id: &str) -> ProviderRef {
    ProviderRef::BuiltIn(PROVIDERS.iter().find(|p| p.id == id).unwrap())
}

fn custom(id: &str, server: Option<ServerKind>) -> ProviderRef {
    let more = GENERATION_DIALECTS.into_iter().skip(1);
    let draft = Draft {
        uuid: uuid::Uuid::nil(),
        id: ProviderId::parse(id).unwrap(),
        name: id.to_owned(),
        base_url: "https://models.example.com".to_owned(),
        auth: CustomAuth::Bearer,
        generation: GENERATION_DIALECTS[0],
        embeddings: None,
        count_tokens: None,
        more_formats: more
            .map(|format| MoreFormat {
                format,
                count_tokens: false,
            })
            .collect(),
        server,
        media: Vec::new(),
        decisions: None,
    };
    ProviderRef::Custom(Arc::new(CustomProvider::new(draft).unwrap()))
}

pub(crate) fn targets() -> Vec<Target> {
    let mut providers: Vec<ProviderRef> = PROVIDERS.iter().map(ProviderRef::BuiltIn).collect();
    providers.push(custom("custom", None));
    providers.extend(SERVERS.iter().map(|s| custom(s.suggested_id, Some(s.kind))));
    let mut all = Vec::new();
    for provider in providers {
        for dialect in [RESPONSES, CHAT, ANTHROPIC, GEMINI, CONVERSE] {
            if provider.generation() == dialect || provider.dialects().contains(&dialect) {
                let (model, family) = model(&provider, dialect);
                all.push(Target {
                    provider: provider.clone(),
                    dialect,
                    model,
                    family,
                });
            }
        }
    }
    all
}

// The providers that serve Claude in its own format.
const SERVE_CLAUDE: [&str; 9] = [
    "amazon-bedrock",
    "anthropic",
    "cloudflare-ai-gateway",
    "deepinfra",
    "digitalocean",
    "gemini-agent-platform",
    "openrouter",
    "orcarouter",
    "vercel",
];

// Those of them for which the catalogue says that Claude binds its thinking to the conversation.
const BINDS_THINKING: [&str; 2] = ["anthropic", "orcarouter"];

// A model of the provider and its family. Kaeso decides some things by them, such as which thinking
// Claude takes and whose signatures a model can read.
fn model(provider: &ProviderRef, dialect: DialectId) -> (&'static str, Option<&'static str>) {
    if provider.custom().is_some() {
        return ("some-model", None);
    }
    let (model, family) = match (dialect, provider.id()) {
        (ANTHROPIC, "deepseek") => ("deepseek-flash", "deepseek-flash"),
        (ANTHROPIC, "minimax") => ("MiniMax-M3", "minimax-m"),
        (ANTHROPIC, "moonshotai") => ("kimi-k3.1-pro", "kimi-pro"),
        (ANTHROPIC, id) if SERVE_CLAUDE.contains(&id) => ("claude-opus-5-5", "claude-opus"),
        (ANTHROPIC, _) => ("glm-5.3", "glm"),
        (GEMINI, _) => ("gemini-3.6-flash", "gemini-flash"),
        (RESPONSES, "openai" | "azure") => ("gpt-6.1-sol", "gpt-sol"),
        (RESPONSES, "xai") => ("grok-4.7", "grok"),
        _ => ("some-model", "some-family"),
    };
    (model, Some(family))
}

pub(crate) fn context(ctx: EgressCtx, p: &ProviderRef, family: Option<&str>) -> EgressCtx {
    let ctx = ctx
        .with_provider(p.id())
        .with_chat_profile(p.chat())
        .with_responses_profile(p.responses())
        .with_messages_profile(p.messages())
        .with_gemini_profile(p.gemini())
        .with_base_path("/v1/projects/p/locations/global/publishers/anthropic/models");
    match family {
        Some(family) => ctx.with_family(family),
        None => ctx,
    }
}

impl Target {
    pub(crate) fn name(&self) -> String {
        format!("{}/{}", self.dialect, self.provider.id())
    }

    /// Whether the provider reads every item of a Responses request itself, and gets it as sent.
    pub(crate) fn reads_items(&self) -> bool {
        self.dialect == RESPONSES && self.provider.responses().input_items == InputItems::AsSent
    }

    /// The provider's name in Kaeso's messages; a custom one is called by its server, or by
    /// nothing but the API.
    pub(crate) fn told_as(&self) -> Option<&str> {
        match self.provider.custom() {
            Some(c) => c.server().map(|kind| kind.server().name),
            None if self.provider.id() == "openai" => None,
            None => Some(self.provider.name()),
        }
    }

    /// OpenAI itself, or a custom provider without a server of its own kind, which may be OpenAI
    /// behind a proxy and gets what only OpenAI can read.
    pub(crate) fn may_be_openai(&self) -> bool {
        self.dialect == RESPONSES && self.provider.responses().openai_items
    }

    pub(crate) fn serves_claude(&self) -> bool {
        self.dialect == ANTHROPIC && self.family.is_some_and(is_claude_family)
    }

    /// Whether what it signs may be Claude's signature: it serves Claude, or it is a custom provider
    /// that may be Anthropic behind a proxy.
    pub(crate) fn may_serve_claude(&self) -> bool {
        self.dialect == ANTHROPIC
            && match self.provider.custom() {
                Some(custom) => custom.server().is_none(),
                None => SERVE_CLAUDE.contains(&self.provider.id()),
            }
    }

    /// The model as the catalogue has it. One without a family is a model it doesn't know, so
    /// nothing is known of its efforts either.
    pub(crate) fn effective(&self) -> Effective {
        let known = self.family.is_some();
        Effective {
            id: uuid::Uuid::nil(),
            provider: self.provider.clone(),
            model_id: self.model.to_owned(),
            fields: Fields {
                reasoning: known.then_some(true),
                efforts: known.then(|| ["low", "medium", "high"].map(str::to_owned).to_vec()),
                adaptive_thinking: self.serves_claude().then_some(true),
                thinking_binding: BINDS_THINKING.contains(&self.provider.id()).then_some(true),
                ..Fields::default()
            },
            dialect: self.dialect,
            transcribes_only: false,
            family: self.family.map(str::to_owned),
            input_limit: None,
            price: PriceOrigin::default(),
            by_hand: Fields::default(),
        }
    }

    /// What the gateway sends: it fits the request to the model, and then writes it in the format.
    pub(crate) fn send(&self, req: &Request) -> Result<Sent, String> {
        let mut req = req.clone();
        let Request::Generate(g) = &mut req else {
            unreachable!()
        };
        let app = [RESPONSES, CHAT, ANTHROPIC, GEMINI]
            .into_iter()
            .find(|app| g.extras.is_from(*app))
            .unwrap();
        self.model.clone_into(&mut g.model);
        if self.dialect == ANTHROPIC {
            g.sampling.max_output_tokens.get_or_insert(4096);
        }
        let plan = prepare(&mut req, app, &self.effective()).map_err(|e| e.message)?;
        let mut ctx = context(EgressCtx::new(&req), &self.provider, self.family)
            .with_xhigh_effort(plan.xhigh_effort);
        if let Some(adaptive) = plan.adaptive_thinking {
            ctx = ctx.with_adaptive_thinking(adaptive);
        }
        if let Some(binds) = plan.thinking_binding {
            ctx = ctx.with_thinking_binding(binds);
        }
        if let Some(reasons) = plan.reasoning {
            ctx = ctx.with_reasoning(reasons);
        }
        dispatch::check(self.dialect, &req, &ctx).map_err(|e| e.message)?;
        let sent = dispatch::encode_request(self.dialect, &req, &mut ctx).map_err(|e| e.message)?;
        Ok(Sent {
            body: serde_json::from_slice(&sent.body).unwrap(),
            left_out: [plan.left_out, ctx.left_out].concat(),
            adapted: [plan.adapted, ctx.adapted].concat(),
        })
    }
}

fn plain_id(id: &str, longest: usize) -> bool {
    !id.is_empty()
        && id.len() <= longest
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn blank(content: &Value) -> bool {
    match content {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(parts) => parts.is_empty(),
        _ => false,
    }
}

/// The names a tool stands for: its own, those of a namespace's tools, or a hosted tool's type.
pub(crate) fn tool_names(tool: &Value) -> Vec<String> {
    let name = tool["name"].as_str().unwrap_or_else(|| text(&tool["type"]));
    if tool["type"] != "namespace" {
        return vec![name.to_owned()];
    }
    let members = list(&tool["tools"]).iter().map(|t| text(&t["name"]));
    if name == "functions" {
        members.map(str::to_owned).collect()
    } else {
        members.map(|own| format!("{name}__{own}")).collect()
    }
}

pub(crate) fn tools_offered(dialect: DialectId, body: &Value) -> Vec<String> {
    let tools = list(&body["tools"]).iter();
    match dialect {
        CHAT => tools
            .map(|t| text(&t[text(&t["type"])]["name"]).to_owned())
            .collect(),
        CONVERSE => list(&body["toolConfig"]["tools"])
            .iter()
            .map(|t| text(&t["toolSpec"]["name"]).to_owned())
            .collect(),
        GEMINI => tools
            .flat_map(|t| list(&t["functionDeclarations"]))
            .map(|f| text(&f["name"]).to_owned())
            .collect(),
        _ => tools.flat_map(tool_names).collect(),
    }
}

/// What the provider's API refuses about the conversation in `body`, or reads as something else.
pub(crate) fn faults(dialect: DialectId, body: &Value) -> BTreeSet<String> {
    let mut found = match dialect {
        CHAT => chat(body),
        ANTHROPIC => anthropic(body),
        CONVERSE => converse(body),
        GEMINI => gemini(body),
        _ => responses(body),
    };
    if body.to_string().contains("kpp:") {
        found.insert("reasoning in Kaeso's own wrapping".to_owned());
    }
    found
}

fn chat(body: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open: Vec<&str> = Vec::new();
    for m in list(&body["messages"]) {
        let role = text(&m["role"]);
        if role == "tool" {
            match open.iter().position(|id| *id == text(&m["tool_call_id"])) {
                Some(i) => drop(open.remove(i)),
                None => drop(found.insert("a tool result without its call".to_owned())),
            }
            continue;
        }
        if !open.is_empty() {
            found.insert(format!("a {role} message before a call's result"));
            open.clear();
        }
        let calls = list(&m["tool_calls"]);
        if blank(&m["content"]) && calls.is_empty() {
            found.insert(format!("an empty {role} message"));
        }
        for call in calls {
            let id = text(&call["id"]);
            if id.is_empty() || open.contains(&id) {
                found.insert(format!("the call id `{id}`"));
            }
            open.push(id);
            let arguments = text(&call["function"]["arguments"]);
            if !serde_json::from_str::<Value>(arguments).is_ok_and(|a| a.is_object()) {
                found.insert("arguments that are no JSON object".to_owned());
            }
        }
    }
    found
}

fn anthropic(body: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open: BTreeSet<&str> = BTreeSet::new();
    for m in list(&body["messages"]) {
        if blank(&m["content"]) {
            found.insert(format!("an empty {} message", text(&m["role"])));
        }
        let blocks = list(&m["content"]);
        for result in blocks.iter().filter(|b| b["type"] == "tool_result") {
            if !open.remove(text(&result["tool_use_id"])) {
                found.insert("a tool result without its call".to_owned());
            }
        }
        if !open.is_empty() {
            found.insert("a call without its result in the next message".to_owned());
            open.clear();
        }
        for b in blocks {
            match text(&b["type"]) {
                "text" if text(&b["text"]).trim().is_empty() => {
                    found.insert("an empty text block".to_owned());
                }
                "tool_use" => {
                    let id = text(&b["id"]);
                    if !plain_id(id, usize::MAX) {
                        found.insert(format!("the call id `{id}`"));
                    }
                    open.insert(id);
                }
                _ => {}
            }
        }
    }
    found
}

fn converse(body: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open: BTreeSet<&str> = BTreeSet::new();
    let mut last = "";
    for m in list(&body["messages"]) {
        let role = text(&m["role"]);
        if role == last {
            found.insert(format!("two {role} messages in a row"));
        }
        last = role;
        let blocks = list(&m["content"]);
        if blocks.is_empty() {
            found.insert(format!("an empty {role} message"));
        }
        for result in blocks.iter().filter_map(|b| b.get("toolResult")) {
            if !open.remove(text(&result["toolUseId"])) {
                found.insert("a tool result without its call".to_owned());
            }
        }
        if !open.is_empty() {
            found.insert("a call without its result in the next message".to_owned());
            open.clear();
        }
        for call in blocks.iter().filter_map(|b| b.get("toolUse")) {
            let id = text(&call["toolUseId"]);
            if !plain_id(id, 64) {
                found.insert(format!("the call id `{id}`"));
            }
            open.insert(id);
        }
        if blocks
            .iter()
            .filter_map(|b| b.get("text"))
            .any(|t| text(t).trim().is_empty())
        {
            found.insert("an empty text block".to_owned());
        }
    }
    found
}

// Gemini checks the signatures of the current turn alone, the contents after the last question:
// https://ai.google.dev/gemini-api/docs/thought-signatures
fn gemini(body: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let contents = list(&body["contents"]);
    let holds = |c: &Value, key: &str| {
        list(&c["parts"])
            .iter()
            .filter(|p| p.get(key).is_some())
            .count()
    };
    let asks =
        |c: &Value| c["role"] == "user" && list(&c["parts"]).iter().any(|p| !blank(&p["text"]));
    let turn = contents.iter().rposition(asks);
    let mut calls = 0;
    for (i, c) in contents.iter().enumerate() {
        let parts = list(&c["parts"]);
        if parts.is_empty() {
            found.insert(format!("an empty {} content", text(&c["role"])));
        }
        let results = holds(c, "functionResponse");
        if results != calls {
            found.insert(format!("{results} results to {calls} calls"));
        }
        calls = holds(c, "functionCall");
        let first = parts.iter().find(|p| p.get("functionCall").is_some());
        if turn.is_none_or(|t| i > t) && first.is_some_and(|p| p.get("thoughtSignature").is_none())
        {
            found.insert("a call without a thought signature in the current turn".to_owned());
        }
    }
    found
}

fn responses(body: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open: BTreeSet<&str> = BTreeSet::new();
    let mut answered: BTreeSet<&str> = BTreeSet::new();
    for item in list(&body["input"]) {
        let ty = item["type"].as_str().unwrap_or("message");
        let id = text(&item["call_id"]);
        match ty {
            "function_call" | "custom_tool_call" | "local_shell_call" => {
                if id.is_empty() || id.len() > 64 || !open.insert(id) {
                    found.insert(format!("the call id `{id}`"));
                }
            }
            "function_call_output" | "custom_tool_call_output" if !id.is_empty() => {
                if !open.remove(id) {
                    let what = if answered.contains(id) {
                        "a second output for a call"
                    } else {
                        "an output without its call"
                    };
                    found.insert(what.to_owned());
                }
                answered.insert(id);
            }
            _ => {}
        }
        // https://platform.openai.com/docs/api-reference/responses: an item's id begins with its type.
        let starts = match ty {
            "message" => "msg_",
            "reasoning" => "rs_",
            "function_call" => "fc_",
            _ => "",
        };
        if item["id"]
            .as_str()
            .is_some_and(|own| !own.starts_with(starts))
        {
            found.insert(format!("the id {} on a {ty}", item["id"]));
        }
    }
    if !open.is_empty() {
        found.insert("a call without its output".to_owned());
    }
    found
}

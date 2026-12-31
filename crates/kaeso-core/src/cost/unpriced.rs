use kaeso_codecs::cross::{HOSTED_SEARCH_TYPES, leaves_out_tool};
use kaeso_codecs::openai_responses::{ResponsesProfile, WebSearchTool, sent_tools};
use kaeso_kpp::{DialectId, Extras, GenerateRequest, RawJson, Request, ToolDef};
use serde_json::Value;

use crate::catalogue::Fields;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unpriced {
    pub param: &'static str,
    pub feature: String,
    pub lacks: Option<Lacks>,
}

/// The one thing a web search lacks for Kaeso to hold what it can cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lacks {
    /// The field that caps its searches, which the app can send.
    Cap(&'static str),
    /// The model's price per search, which whoever manages the project's prices can set.
    Price,
}

impl Unpriced {
    pub fn new(param: &'static str, feature: String) -> Unpriced {
        Unpriced {
            param,
            feature,
            lacks: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProviderRun {
    pub searches: u64,
    // The times the provider may call the model for the request, each reading up to the whole
    // context window; a request without searches is one call.
    pub calls: u64,
    pub long_context: bool,
}

// The context window Anthropic's `context-1m-…` beta opens, whatever the catalogue lists.
pub const LONG_CONTEXT_TOKENS: u64 = 1_000_000;

// Anthropic's server-side loop samples the model up to 10 times a request, also after a search
// past `max_uses` fails, before it pauses the turn:
// https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons#pause_turn
const ANTHROPIC_LOOP_CALLS: u64 = 10;

const PRICED_TIERS: &[&str] = &["auto", "default", "flex", "on_demand", "standard_only"];

const CLIENT_TOOLS: &[&str] = &[
    "custom",
    "namespace",
    "local_shell",
    "apply_patch",
    "computer",
    "computer_use_preview",
];

// `wait_…` only says that the model waits for a tool the app runs:
// https://platform.claude.com/docs/en/agents-and-tools/tool-use/async-tools
const CLIENT_TOOL_VERSIONS: &[&str] = &["bash_", "text_editor_", "computer_", "memory_", "wait_"];

// OpenAI's built-in tools the app runs, which `max_tool_calls` counts as well.
const BUILTIN_CLIENT_TOOLS: &[&str] = &[
    "local_shell",
    "shell",
    "apply_patch",
    "computer",
    "computer_use_preview",
];

const PROVIDER_RUN_FIELDS: &[&str] = &[
    "mcp_servers",
    "web_search_options",
    "plugins",
    "search_parameters",
];

const SERVICE_TIER: &str = "service_tier";

const BETA_HEADER: &str = "anthropic-beta";

const LONG_CONTEXT_BETAS: &[&str] = &["context-1m-"];

const ANTHROPIC_SEARCH: &str = "web_search_";

const PREVIEW_SEARCH: &str = "web_search_preview";

const MAX_USES: &str = "max_uses";

const MAX_TOOL_CALLS: &str = "max_tool_calls";

const SHOWN: usize = 40;

pub fn provider_run(
    request: &Request,
    egress: DialectId,
    responses: ResponsesProfile,
    prices: &Fields,
) -> Result<ProviderRun, Unpriced> {
    let Request::Generate(g) = request else {
        return Ok(ProviderRun::default());
    };
    let mut run = ProviderRun::default();
    for tool in sent_tools(g, egress, &responses).iter() {
        match provider_tool(tool, g, egress, responses, prices) {
            Tool::Client => {}
            Tool::Searches(n) => run.searches = run.searches.saturating_add(n),
            Tool::Unpriced(u) => return Err(u),
        }
    }
    run.calls = match (run.searches, egress) {
        (0, _) => 1,
        (_, DialectId::AnthropicMessages) => ANTHROPIC_LOOP_CALLS,
        // OpenAI ignores a tool call past `max_tool_calls`, so the model reads the context
        // again only after each search that ran.
        (n, _) => n.saturating_add(1),
    };
    run.long_context = request_field(&g.extras, egress, prices)?;
    Ok(run)
}

/// Caps the searches of each web search that only lacks its cap, so that a spend budget can hold
/// what it costs at most instead of refusing it: `max_uses` on Claude's tool, `max_tool_calls` on
/// an OpenAI Responses request. A field the app sent, even one that caps nothing, stays as sent;
/// `null` is a field left out. OpenAI counts every built-in tool against `max_tool_calls`, so a
/// request that also has one the app runs, such as `local_shell`, gets no cap there. Returns the
/// field it set.
pub fn cap_searches(
    request: &mut Request,
    egress: DialectId,
    responses: ResponsesProfile,
    prices: &Fields,
    cap: u64,
) -> Option<&'static str> {
    let Request::Generate(g) = request else {
        return None;
    };
    let tools = sent_tools(g, egress, &responses);
    let runs_builtin = tools.iter().any(|t| match t {
        ToolDef::Unknown(item) => item
            .raw
            .to_value()
            .ok()
            .and_then(|v| v.get("type").and_then(Value::as_str).map(str::to_owned))
            .is_some_and(|ty| BUILTIN_CLIENT_TOOLS.contains(&ty.as_str())),
        _ => false,
    });
    let uncapped: Vec<(usize, &'static str)> = tools
        .iter()
        .enumerate()
        .filter_map(
            |(i, tool)| match provider_tool(tool, g, egress, responses, prices) {
                Tool::Unpriced(Unpriced {
                    lacks: Some(Lacks::Cap(field)),
                    ..
                }) => Some((i, field)),
                _ => None,
            },
        )
        .collect();
    let mut set = None;
    for (i, field) in uncapped {
        if field == MAX_TOOL_CALLS {
            let sent = g
                .extras
                .fields
                .get(MAX_TOOL_CALLS)
                .is_some_and(|raw| raw.get().trim() != "null");
            if sent || runs_builtin {
                continue;
            }
            let Ok(raw) = RawJson::from_serialize(&cap) else {
                continue;
            };
            g.extras.fields.insert(MAX_TOOL_CALLS.to_owned(), raw);
            set = Some(MAX_TOOL_CALLS);
            continue;
        }
        let Some(ToolDef::Unknown(item)) = g.tools.get_mut(i) else {
            continue;
        };
        let Ok(Value::Object(mut tool)) = item.raw.to_value() else {
            continue;
        };
        if tool.get(MAX_USES).is_some_and(|v| !v.is_null()) {
            continue;
        }
        tool.insert(MAX_USES.to_owned(), Value::from(cap));
        if let Ok(raw) = RawJson::from_serialize(&tool) {
            item.raw = raw;
            set = Some(MAX_USES);
        }
    }
    set
}

pub fn unpriced(
    request: &Request,
    egress: DialectId,
    responses: ResponsesProfile,
) -> Option<Unpriced> {
    provider_run(request, egress, responses, &Fields::default()).err()
}

pub(super) fn shown(text: &str) -> String {
    if text.chars().count() <= SHOWN {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(SHOWN - 1).collect();
    cut.push('…');
    cut
}

pub(super) fn client_tool(ty: &str) -> bool {
    CLIENT_TOOLS.contains(&ty) || CLIENT_TOOL_VERSIONS.iter().any(|v| ty.starts_with(v))
}

enum Tool {
    Client,
    Searches(u64),
    Unpriced(Unpriced),
}

fn positive(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_u64).filter(|n| *n > 0)
}

// The field that caps the searches of the tool as `egress` receives it, and its value. Claude's
// `max_uses` stays on its tool and becomes `max_tool_calls` at OpenAI Responses, which caps the
// calls of every hosted tool. Nothing caps the searches of OpenAI's tool sent to Claude, nor
// those xAI runs.
fn search_cap(
    raw: Option<&Value>,
    from_anthropic: bool,
    g: &GenerateRequest,
    egress: DialectId,
    responses: ResponsesProfile,
) -> Option<(&'static str, &'static str, Option<u64>)> {
    if egress == DialectId::OpenAiResponses && responses.web_search == WebSearchTool::Xai {
        return None;
    }
    if from_anthropic {
        return Some((
            "tools",
            MAX_USES,
            positive(raw.and_then(|v| v.get(MAX_USES))),
        ));
    }
    if egress != DialectId::OpenAiResponses || !g.extras.is_from(DialectId::OpenAiResponses) {
        return None;
    }
    let cap = g
        .extras
        .fields
        .get(MAX_TOOL_CALLS)
        .and_then(|raw| raw.to_value().ok());
    Some((MAX_TOOL_CALLS, MAX_TOOL_CALLS, positive(cap.as_ref())))
}

fn provider_tool(
    tool: &ToolDef,
    g: &GenerateRequest,
    egress: DialectId,
    responses: ResponsesProfile,
    prices: &Fields,
) -> Tool {
    let ToolDef::Unknown(item) = tool else {
        return Tool::Client;
    };
    let raw = item.raw.to_value().ok();
    let ty = raw
        .as_ref()
        .and_then(|v| v.get("type"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let cached_only =
        raw.as_ref().and_then(|v| v.get("external_web_access")) == Some(&Value::Bool(false));
    let hosted_search =
        HOSTED_SEARCH_TYPES.contains(&ty) && item.origin.is(DialectId::OpenAiResponses);
    let can_leave_out =
        egress != DialectId::OpenAiResponses || responses.web_search == WebSearchTool::Xai;
    if hosted_search
        && can_leave_out
        && leaves_out_tool(
            DialectId::OpenAiResponses,
            "web_search",
            egress,
            cached_only,
        )
    {
        return Tool::Client;
    }
    let claudes_search =
        item.origin.is(DialectId::AnthropicMessages) && ty.starts_with(ANTHROPIC_SEARCH);
    let mapped_search = (hosted_search && egress == DialectId::AnthropicMessages)
        || (claudes_search && egress == DialectId::OpenAiResponses);
    if !item.origin.is(egress) && !mapped_search {
        return Tool::Client;
    }
    // Codex searches its tools itself.
    let searches_itself = ty == "tool_search"
        && raw.as_ref().and_then(|v| v.get("execution")) == Some(&Value::from("client"));
    if client_tool(ty) || searches_itself {
        return Tool::Client;
    }
    let unpriced =
        |param: &'static str, feature: String| Tool::Unpriced(Unpriced::new(param, feature));
    let by_type = || {
        unpriced(
            "tools",
            if ty.is_empty() {
                "tools".to_owned()
            } else {
                shown(ty)
            },
        )
    };
    // OpenAI bills `web_search_preview` on a model without reasoning at another price per call,
    // which the catalogue doesn't carry: https://developers.openai.com/api/docs/pricing
    let other_price =
        hosted_search && ty.starts_with(PREVIEW_SEARCH) && prices.reasoning != Some(true);
    // The searches' results are input of every model call the provider makes for the request,
    // which only the context window bounds.
    if !(hosted_search || claudes_search) || prices.context_limit.is_none() || other_price {
        return by_type();
    }
    let cap = search_cap(raw.as_ref(), claudes_search, g, egress, responses);
    if cap.is_some() && crate::cost::search_price(prices).is_none() {
        return Tool::Unpriced(Unpriced {
            param: "tools",
            feature: shown(ty),
            lacks: Some(Lacks::Price),
        });
    }
    match cap {
        Some((_, _, Some(n))) => Tool::Searches(n),
        Some((param, field, None)) => Tool::Unpriced(Unpriced {
            param,
            feature: shown(ty),
            lacks: Some(Lacks::Cap(field)),
        }),
        None => by_type(),
    }
}

fn is_unset(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

fn request_field(extras: &Extras, egress: DialectId, prices: &Fields) -> Result<bool, Unpriced> {
    if !extras.is_from(egress) {
        return Ok(false);
    }
    let tier = extras
        .fields
        .get(SERVICE_TIER)
        .and_then(|raw| raw.to_value().ok());
    match tier {
        None | Some(Value::Null) => {}
        Some(Value::String(t)) if PRICED_TIERS.contains(&t.as_str()) => {}
        Some(Value::String(t)) => {
            return Err(Unpriced::new(
                SERVICE_TIER,
                shown(&format!("{SERVICE_TIER}: {t}")),
            ));
        }
        Some(_) => {
            return Err(Unpriced::new(SERVICE_TIER, SERVICE_TIER.to_owned()));
        }
    }
    for field in PROVIDER_RUN_FIELDS {
        let set = extras
            .fields
            .get(*field)
            .and_then(|raw| raw.to_value().ok())
            .is_some_and(|v| !is_unset(&v));
        if set {
            return Err(Unpriced::new(field, (*field).to_owned()));
        }
    }
    let long_context = extras
        .headers()
        .filter(|(name, _)| *name == BETA_HEADER)
        .flat_map(|(_, value)| {
            value
                .split(',')
                .map(|b| b.trim().to_owned())
                .collect::<Vec<_>>()
        })
        .find(|beta| LONG_CONTEXT_BETAS.iter().any(|p| beta.starts_with(p)));
    let Some(beta) = long_context else {
        return Ok(false);
    };
    // Anthropic ignores the beta for a model whose window is already a million tokens, at the
    // prices the catalogue lists for it:
    // https://platform.claude.com/docs/en/build-with-claude/context-windows
    if prices
        .context_limit
        .is_some_and(|c| c >= LONG_CONTEXT_TOKENS)
    {
        return Ok(false);
    }
    let tiered = prices.price_tiers.as_ref().is_some_and(|t| !t.is_empty());
    if tiered {
        Ok(true)
    } else {
        Err(Unpriced::new(
            BETA_HEADER,
            shown(&format!("{BETA_HEADER}: {beta}")),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_codecs::{HeaderList, dispatch};
    use kaeso_kpp::RequestKind;
    use serde_json::json;

    fn decoded(dialect: DialectId, body: &Value, headers: &[(&str, &str)]) -> Request {
        let mut list = HeaderList::new();
        for &(n, v) in headers {
            list = list.with(n, v);
        }
        let bytes = serde_json::to_vec(body).unwrap();
        dispatch::decode_request(dialect, RequestKind::Generate, &bytes, &list).unwrap()
    }

    fn of(dialect: DialectId, body: Value) -> Option<Unpriced> {
        unpriced(
            &decoded(dialect, &body, &[]),
            dialect,
            ResponsesProfile::OPENAI,
        )
    }

    fn found(param: &'static str, feature: &str) -> Option<Unpriced> {
        Some(Unpriced::new(param, feature.to_owned()))
    }

    fn uncapped(param: &'static str, feature: &str, cap: &'static str) -> Option<Unpriced> {
        Some(Unpriced {
            param,
            feature: feature.to_owned(),
            lacks: Some(Lacks::Cap(cap)),
        })
    }

    fn fixture(path: &str) -> Value {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../kaeso-codecs/fixtures")
            .join(path);
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    #[test]
    fn anthropic_server_tools_and_mcp_servers_are_unpriced_and_client_tools_are_not() {
        let a = DialectId::AnthropicMessages;
        assert_eq!(
            of(
                a,
                fixture("anthropic_messages/requests/web-search-server-tool.json")
            ),
            found("tools", "web_search_20250305")
        );
        let with = |tool: Value| {
            json!({
                "model": "claude-haiku-4-5",
                "max_tokens": 64,
                "messages": [{ "role": "user", "content": "Hi" }],
                "tools": [{ "name": "lookup", "input_schema": { "type": "object" } }, tool],
            })
        };
        assert_eq!(
            of(
                a,
                with(json!({ "type": "code_execution_20250825", "name": "code_execution" }))
            ),
            found("tools", "code_execution_20250825")
        );
        for client in [
            json!({ "type": "bash_20250124", "name": "bash" }),
            json!({ "type": "text_editor_20250728", "name": "str_replace_based_edit_tool" }),
            json!({ "type": "computer_20250124", "name": "computer", "display_width_px": 1024, "display_height_px": 768 }),
            json!({ "type": "memory_20250818", "name": "memory" }),
            json!({ "type": "wait_20261101", "name": "wait", "max_wait_seconds": 600 }),
            json!({ "type": "custom", "name": "other", "input_schema": { "type": "object" } }),
        ] {
            assert_eq!(of(a, with(client.clone())), None, "{client}");
        }
        assert_eq!(
            of(a, fixture("anthropic_messages/requests/async-tools.json")),
            None,
            "a tool of the app's that keeps running, and Claude's wait for it"
        );
        let mut mcp = with(json!({ "type": "bash_20250124", "name": "bash" }));
        mcp["mcp_servers"] =
            json!([{ "type": "url", "url": "https://mcp.example.com/sse", "name": "example" }]);
        assert_eq!(of(a, mcp.clone()), found("mcp_servers", "mcp_servers"));
        mcp["mcp_servers"] = json!([]);
        assert_eq!(of(a, mcp), None);
    }

    #[test]
    fn responses_and_chat_provider_tools_and_search_fields_are_unpriced() {
        let r = DialectId::OpenAiResponses;
        assert_eq!(
            of(r, fixture("openai_responses/requests/web-search.json")),
            found("tools", "web_search")
        );
        for (ty, extra) in [
            ("image_generation", json!({})),
            (
                "code_interpreter",
                json!({ "container": { "type": "auto" } }),
            ),
            ("file_search", json!({ "vector_store_ids": ["vs_1"] })),
            (
                "mcp",
                json!({ "server_label": "x", "server_url": "https://mcp.example.com" }),
            ),
        ] {
            let mut tool = json!({ "type": ty });
            tool.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            let body = json!({ "model": "gpt-5.5", "input": "Hi", "tools": [tool] });
            assert_eq!(of(r, body), found("tools", ty), "{ty}");
        }
        let client = json!({
            "model": "gpt-5.5",
            "input": "Hi",
            "tools": [
                { "type": "function", "name": "f", "parameters": { "type": "object" } },
                { "type": "custom", "name": "apply_patch" },
                { "type": "local_shell" },
                { "type": "tool_search", "execution": "client", "parameters": { "type": "object" } },
            ],
        });
        assert_eq!(of(r, client), None);
        let hosted = json!({
            "model": "gpt-5.5",
            "input": "Hi",
            "tools": [{ "type": "tool_search" }],
        });
        assert_eq!(of(r, hosted), found("tools", "tool_search"));

        let c = DialectId::OpenAiChat;
        assert_eq!(
            of(c, fixture("openai_chat/requests/web-search.json")),
            found("web_search_options", "web_search_options")
        );
        assert_eq!(
            of(
                c,
                fixture("openai_chat/providers/xai/requests/live-search-deprecated.json")
            ),
            found("search_parameters", "search_parameters")
        );
        assert_eq!(
            of(c, fixture("openai_chat/requests/tools-custom-grammar.json")),
            None
        );
        let plugins = json!({
            "model": "openai/gpt-5.5",
            "messages": [{ "role": "user", "content": "Hi" }],
            "plugins": [{ "id": "web" }],
        });
        assert_eq!(of(c, plugins), found("plugins", "plugins"));
    }

    #[test]
    fn codex_namespaces_are_client_tools_and_its_web_search_is_unpriced_on_anthropic() {
        let codex = decoded(
            DialectId::OpenAiResponses,
            &fixture("openai_responses/requests/codex-namespace-tools.json"),
            &[],
        );
        let search = found("tools", "web_search");
        assert_eq!(
            unpriced(&codex, DialectId::OpenAiResponses, ResponsesProfile::OPENAI),
            search
        );
        assert_eq!(
            unpriced(
                &codex,
                DialectId::AnthropicMessages,
                ResponsesProfile::OPENAI
            ),
            search
        );
        assert_eq!(
            unpriced(&codex, DialectId::OpenAiChat, ResponsesProfile::OPENAI),
            None
        );
        let Request::Generate(mut g) = codex else {
            unreachable!()
        };
        g.tools
            .retain(|t| !matches!(t, ToolDef::Unknown(i) if i.raw.get().contains("web_search")));
        let without_search = Request::Generate(g);
        for egress in [DialectId::OpenAiResponses, DialectId::AnthropicMessages] {
            assert_eq!(
                unpriced(&without_search, egress, ResponsesProfile::OPENAI),
                None,
                "{egress}"
            );
        }
    }

    #[test]
    fn every_hosted_search_type_sent_to_claude_is_unpriced_unless_it_is_left_out() {
        let with_tool = |tool: Value| {
            decoded(
                DialectId::OpenAiResponses,
                &serde_json::json!({"model": "m", "input": "Hi", "tools": [tool]}),
                &[],
            )
        };
        for ty in HOSTED_SEARCH_TYPES {
            let live = with_tool(serde_json::json!({"type": ty}));
            assert_eq!(
                unpriced(
                    &live,
                    DialectId::AnthropicMessages,
                    ResponsesProfile::OPENAI
                ),
                found("tools", ty),
                "{ty}"
            );
        }
        let cached =
            with_tool(serde_json::json!({"type": "web_search", "external_web_access": false}));
        assert_eq!(
            unpriced(
                &cached,
                DialectId::AnthropicMessages,
                ResponsesProfile::OPENAI
            ),
            None
        );
        let xai = ResponsesProfile::compatible("SpaceX").xai_web_search();
        assert_eq!(unpriced(&cached, DialectId::OpenAiResponses, xai), None);
        assert_eq!(
            unpriced(
                &cached,
                DialectId::OpenAiResponses,
                ResponsesProfile::OPENAI
            ),
            found("tools", "web_search")
        );
    }

    #[test]
    fn service_tiers_other_than_standard_or_cheaper_are_unpriced() {
        let chat = |tier: Value| {
            json!({
                "model": "gpt-5.5",
                "messages": [{ "role": "user", "content": "Hi" }],
                "service_tier": tier,
            })
        };
        for priced in ["auto", "default", "flex", "on_demand"] {
            assert_eq!(
                of(DialectId::OpenAiChat, chat(json!(priced))),
                None,
                "{priced}"
            );
        }
        assert_eq!(of(DialectId::OpenAiChat, chat(Value::Null)), None);
        assert_eq!(
            of(DialectId::OpenAiChat, chat(json!("priority"))),
            found("service_tier", "service_tier: priority")
        );
        assert_eq!(
            of(DialectId::OpenAiChat, chat(json!("scale"))),
            found("service_tier", "service_tier: scale")
        );
        assert_eq!(
            of(DialectId::OpenAiChat, chat(json!(1))),
            found("service_tier", "service_tier")
        );
        assert_eq!(
            of(
                DialectId::OpenAiResponses,
                fixture("openai_responses/requests/sampling-and-ids.json")
            ),
            found("service_tier", "service_tier: priority")
        );
        assert_eq!(
            of(
                DialectId::OpenAiChat,
                fixture("openai_chat/requests/all-params-sdk.json")
            ),
            found("web_search_options", "web_search_options"),
            "an `auto` tier passes and the search options after it are judged"
        );
        assert_eq!(
            of(
                DialectId::AnthropicMessages,
                fixture("anthropic_messages/requests/service-tier-standard-only.json")
            ),
            None
        );
    }

    #[test]
    fn the_long_context_beta_is_unpriced_and_other_betas_are_not() {
        let a = DialectId::AnthropicMessages;
        let body = json!({
            "model": "claude-sonnet-4-5",
            "max_tokens": 64,
            "messages": [{ "role": "user", "content": "Hi" }],
        });
        let beta = |value: &str| {
            unpriced(
                &decoded(a, &body, &[("anthropic-beta", value)]),
                a,
                ResponsesProfile::OPENAI,
            )
        };
        assert_eq!(
            beta("claude-code-20250219, context-1m-2025-08-07"),
            found("anthropic-beta", "anthropic-beta: context-1m-2025-08-07")
        );
        assert_eq!(
            beta("claude-code-20250219,interleaved-thinking-2025-05-14"),
            None
        );
    }

    #[test]
    fn anthropics_web_search_is_unpriced_where_responses_runs_it() {
        let claude_code = decoded(
            DialectId::AnthropicMessages,
            &fixture("anthropic_messages/requests/claude-code-web-search.json"),
            &[],
        );
        let search = found("tools", "web_search_20250305");
        assert_eq!(
            unpriced(
                &claude_code,
                DialectId::AnthropicMessages,
                ResponsesProfile::OPENAI
            ),
            search
        );
        assert_eq!(
            unpriced(
                &claude_code,
                DialectId::OpenAiResponses,
                ResponsesProfile::OPENAI
            ),
            search
        );
        assert_eq!(
            unpriced(
                &claude_code,
                DialectId::OpenAiChat,
                ResponsesProfile::OPENAI
            ),
            None
        );
    }

    #[test]
    fn features_bound_to_another_dialect_or_outside_generation_are_not_judged() {
        let web = decoded(
            DialectId::AnthropicMessages,
            &fixture("anthropic_messages/requests/web-search-server-tool.json"),
            &[],
        );
        assert_eq!(
            unpriced(&web, DialectId::OpenAiChat, ResponsesProfile::OPENAI),
            None
        );
        assert_eq!(
            unpriced(&web, DialectId::OpenAiResponses, ResponsesProfile::OPENAI),
            found("tools", "web_search_20250305")
        );
        let Request::Generate(g) = web else {
            unreachable!()
        };
        assert_eq!(
            unpriced(
                &Request::CountTokens(g),
                DialectId::AnthropicMessages,
                ResponsesProfile::OPENAI
            ),
            None
        );
        let long = format!("web_search_{}", "9".repeat(60));
        let tool = json!({ "type": long, "name": "web_search" });
        let body = json!({
            "model": "claude-haiku-4-5",
            "max_tokens": 64,
            "messages": [{ "role": "user", "content": "Hi" }],
            "tools": [tool],
        });
        let u = of(DialectId::AnthropicMessages, body).unwrap();
        assert_eq!(u.feature.chars().count(), SHOWN);
        assert!(u.feature.ends_with('…'));
    }

    fn search_priced() -> Fields {
        Fields {
            context_limit: Some(200_000),
            unit_prices: Some(vec![crate::catalogue::UnitPrice {
                per: "search".into(),
                of: "input".into(),
                usd: rust_decimal::Decimal::new(1, 2),
                ..crate::catalogue::UnitPrice::default()
            }]),
            ..Fields::default()
        }
    }

    fn run_of(
        dialect: DialectId,
        egress: DialectId,
        body: &Value,
        prices: &Fields,
    ) -> Result<ProviderRun, Unpriced> {
        provider_run(
            &decoded(dialect, body, &[]),
            egress,
            ResponsesProfile::OPENAI,
            prices,
        )
    }

    fn searches(n: u64, calls: u64) -> Result<ProviderRun, Unpriced> {
        Ok(ProviderRun {
            searches: n,
            calls,
            long_context: false,
        })
    }

    #[test]
    fn a_capped_web_search_passes_with_a_price_per_search_and_is_refused_without() {
        let a = DialectId::AnthropicMessages;
        let r = DialectId::OpenAiResponses;
        let priced = search_priced();
        let claude = fixture("anthropic_messages/requests/web-search-server-tool.json");
        let openai = fixture("openai_responses/requests/web-search.json");
        assert_eq!(
            run_of(a, a, &claude, &priced),
            searches(5, 10),
            "Claude's loop calls the model up to ten times, whatever `max_uses` says"
        );
        assert_eq!(
            run_of(r, r, &openai, &priced),
            searches(2, 3),
            "OpenAI calls the model once more after each search"
        );
        assert_eq!(
            run_of(a, r, &claude, &priced),
            searches(5, 6),
            "Claude's cap reaches OpenAI as `max_tool_calls`"
        );
        let mut plain = claude.clone();
        plain.as_object_mut().unwrap().remove("tools");
        assert_eq!(run_of(a, a, &plain, &priced), searches(0, 1));
        for (dialect, body, ty) in [
            (a, &claude, "web_search_20250305"),
            (r, &openai, "web_search"),
        ] {
            assert_eq!(
                run_of(dialect, dialect, body, &Fields::default()).err(),
                found("tools", ty),
                "no price per search"
            );
            let without_price = Fields {
                unit_prices: None,
                ..search_priced()
            };
            assert_eq!(
                run_of(dialect, dialect, body, &without_price).err(),
                Some(Unpriced {
                    lacks: Some(Lacks::Price),
                    ..found("tools", ty).unwrap()
                }),
                "the price per search alone"
            );
            let windowless = Fields {
                context_limit: None,
                ..search_priced()
            };
            assert_eq!(
                run_of(dialect, dialect, body, &windowless).err(),
                found("tools", ty),
                "no context window bounds what the searches add"
            );
        }
        assert_eq!(
            run_of(r, a, &openai, &priced).err(),
            found("tools", "web_search"),
            "nothing caps OpenAI's search sent to Claude"
        );
        let xai = ResponsesProfile::compatible("SpaceX").xai_web_search();
        assert_eq!(
            provider_run(&decoded(a, &claude, &[]), r, xai, &priced).err(),
            found("tools", "web_search_20250305")
        );
    }

    #[test]
    fn openais_preview_search_passes_only_for_a_reasoning_model() {
        let r = DialectId::OpenAiResponses;
        let mut body = fixture("openai_responses/requests/web-search.json");
        for ty in ["web_search_preview", "web_search_preview_2025_03_11"] {
            body["tools"] = json!([{ "type": ty }]);
            let reasoning = Fields {
                reasoning: Some(true),
                ..search_priced()
            };
            assert_eq!(run_of(r, r, &body, &reasoning), searches(2, 3), "{ty}");
            for other in [Some(false), None] {
                let plain = Fields {
                    reasoning: other,
                    ..search_priced()
                };
                assert_eq!(
                    run_of(r, r, &body, &plain).err(),
                    found("tools", ty),
                    "{ty} at another price per call"
                );
            }
        }
        body["tools"] = json!([{ "type": "web_search" }]);
        assert_eq!(
            run_of(r, r, &body, &search_priced()),
            searches(2, 3),
            "`web_search` costs the catalogue's price on every model"
        );
    }

    #[test]
    fn a_web_search_without_a_cap_is_refused_and_names_the_field_to_send() {
        let a = DialectId::AnthropicMessages;
        let r = DialectId::OpenAiResponses;
        let priced = search_priced();
        let mut claude = fixture("anthropic_messages/requests/web-search-server-tool.json");
        claude["tools"][0]
            .as_object_mut()
            .unwrap()
            .remove("max_uses");
        assert_eq!(
            run_of(a, a, &claude, &priced).err(),
            uncapped("tools", "web_search_20250305", "max_uses")
        );
        claude["tools"][0]["max_uses"] = json!(0);
        assert_eq!(
            run_of(a, a, &claude, &priced).err(),
            uncapped("tools", "web_search_20250305", "max_uses"),
            "a cap of zero caps nothing Anthropic accepts"
        );
        let mut openai = fixture("openai_responses/requests/web-search.json");
        openai.as_object_mut().unwrap().remove("max_tool_calls");
        assert_eq!(
            run_of(r, r, &openai, &priced).err(),
            uncapped("max_tool_calls", "web_search", "max_tool_calls")
        );
        assert_eq!(
            run_of(r, r, &openai, &Fields::default()).err(),
            found("tools", "web_search"),
            "without a price per search the cap wouldn't let it pass"
        );
    }

    fn capped(
        dialect: DialectId,
        egress: DialectId,
        body: &Value,
        cap: u64,
    ) -> (Option<&'static str>, Request) {
        let mut request = decoded(dialect, body, &[]);
        let set = cap_searches(
            &mut request,
            egress,
            ResponsesProfile::OPENAI,
            &search_priced(),
            cap,
        );
        (set, request)
    }

    fn encoded(request: &Request, egress: DialectId) -> Value {
        let mut ctx = kaeso_codecs::EgressCtx::new(request);
        let out = dispatch::encode_request(egress, request, &mut ctx).unwrap();
        serde_json::from_slice(&out.body).unwrap()
    }

    #[test]
    fn kaeso_caps_an_uncapped_web_search_with_the_field_its_format_has() {
        let a = DialectId::AnthropicMessages;
        let r = DialectId::OpenAiResponses;
        let priced = search_priced();
        let mut claude = fixture("anthropic_messages/requests/web-search-server-tool.json");
        claude["tools"][0]
            .as_object_mut()
            .unwrap()
            .remove("max_uses");
        let (set, request) = capped(a, a, &claude, 5);
        assert_eq!(set, Some("max_uses"));
        assert_eq!(
            provider_run(&request, a, ResponsesProfile::OPENAI, &priced),
            searches(5, 10)
        );
        assert_eq!(encoded(&request, a)["tools"][0]["max_uses"], 5);

        let (set, request) = capped(a, r, &claude, 3);
        assert_eq!(set, Some("max_uses"), "Claude's tool takes its own cap");
        assert_eq!(
            provider_run(&request, r, ResponsesProfile::OPENAI, &priced),
            searches(3, 4)
        );
        assert_eq!(
            encoded(&request, r)["max_tool_calls"],
            3,
            "sent as OpenAI's cap"
        );

        claude["tools"][0]["max_uses"] = Value::Null;
        assert_eq!(
            capped(a, a, &claude, 5).0,
            Some("max_uses"),
            "null is left out"
        );

        let mut openai = fixture("openai_responses/requests/web-search.json");
        openai.as_object_mut().unwrap().remove("max_tool_calls");
        let (set, request) = capped(r, r, &openai, 5);
        assert_eq!(set, Some("max_tool_calls"));
        assert_eq!(
            provider_run(&request, r, ResponsesProfile::OPENAI, &priced),
            searches(5, 6)
        );
        assert_eq!(encoded(&request, r)["max_tool_calls"], 5);

        openai["max_tool_calls"] = Value::Null;
        assert_eq!(
            capped(r, r, &openai, 5).0,
            Some("max_tool_calls"),
            "null is left out"
        );
        openai["max_tool_calls"] = json!(0);
        assert_eq!(capped(r, r, &openai, 5).0, None, "the app's own 0 stays");
        openai.as_object_mut().unwrap().remove("max_tool_calls");
        let mut shell = openai.clone();
        shell["tools"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "type": "local_shell" }));
        assert_eq!(
            capped(r, r, &shell, 5).0,
            None,
            "max_tool_calls would also cap the shell the app runs"
        );
    }

    #[test]
    fn a_web_search_the_conversation_brings_along_costs_what_it_costs_in_tools() {
        let r = DialectId::OpenAiResponses;
        let body = fixture("openai_responses/requests/web-search.json");
        let mut brought = body.clone();
        let tools = brought.as_object_mut().unwrap().remove("tools").unwrap();
        brought["input"] = json!([
            { "type": "additional_tools", "role": "developer", "tools": tools },
            { "role": "user", "content": "Search." },
        ]);
        let a = DialectId::AnthropicMessages;
        for prices in [search_priced(), Fields::default()] {
            assert_eq!(
                run_of(r, a, &brought, &prices),
                run_of(r, a, &body, &prices)
            );
        }
        assert_ne!(
            run_of(r, a, &brought, &search_priced()),
            Ok(ProviderRun::default())
        );
        for mut body in [brought, body] {
            body.as_object_mut().unwrap().remove("max_tool_calls");
            assert_eq!(capped(r, a, &body, 5).0, None, "Claude's search has no cap");
            let mut request = decoded(r, &body, &[]);
            let other = ResponsesProfile::compatible("Example");
            assert_eq!(
                cap_searches(&mut request, r, other, &search_priced(), 5),
                Some("max_tool_calls")
            );
        }
    }

    #[test]
    fn kaeso_leaves_a_cap_the_app_sent_and_formats_without_one_as_they_are() {
        let a = DialectId::AnthropicMessages;
        let r = DialectId::OpenAiResponses;
        let c = DialectId::OpenAiChat;
        let claude = fixture("anthropic_messages/requests/web-search-server-tool.json");
        let (set, request) = capped(a, a, &claude, 9);
        assert_eq!(set, None, "capped already");
        assert_eq!(
            encoded(&request, a)["tools"][0]["max_uses"],
            claude["tools"][0]["max_uses"]
        );
        let mut zero = claude.clone();
        zero["tools"][0]["max_uses"] = json!(0);
        let (set, request) = capped(a, a, &zero, 9);
        assert_eq!(
            set, None,
            "a cap the app sent stays, even one Anthropic refuses"
        );
        assert!(provider_run(&request, a, ResponsesProfile::OPENAI, &search_priced()).is_err());

        let openai = fixture("openai_responses/requests/web-search.json");
        assert_eq!(
            capped(r, a, &openai, 5).0,
            None,
            "nothing caps OpenAI's search sent to Claude"
        );
        let chat = json!({
            "model": "gpt-4o-search-preview",
            "messages": [{ "role": "user", "content": "Hi" }],
            "web_search_options": { "search_context_size": "low" },
        });
        let (set, request) = capped(c, c, &chat, 5);
        assert_eq!(
            set, None,
            "Chat Completions has no field that caps its searches"
        );
        assert_eq!(
            provider_run(&request, c, ResponsesProfile::OPENAI, &search_priced()).err(),
            found("web_search_options", "web_search_options")
        );
    }

    #[test]
    fn a_priced_search_beside_an_unpriced_tool_or_field_is_still_refused() {
        let a = DialectId::AnthropicMessages;
        let priced = search_priced();
        let mut body = fixture("anthropic_messages/requests/web-search-server-tool.json");
        body["tools"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "type": "code_execution_20250825", "name": "code_execution" }));
        assert_eq!(
            run_of(a, a, &body, &priced).err(),
            found("tools", "code_execution_20250825")
        );
        let mut tier = fixture("openai_responses/requests/web-search.json");
        tier["service_tier"] = json!("priority");
        let r = DialectId::OpenAiResponses;
        assert_eq!(
            run_of(r, r, &tier, &priced).err(),
            found("service_tier", "service_tier: priority")
        );
    }

    #[test]
    fn the_long_context_beta_passes_for_a_model_with_long_context_prices() {
        let a = DialectId::AnthropicMessages;
        let body = json!({
            "model": "claude-sonnet-4-5",
            "max_tokens": 64,
            "messages": [{ "role": "user", "content": "Hi" }],
        });
        let request = decoded(a, &body, &[("anthropic-beta", "context-1m-2025-08-07")]);
        let tiered = Fields {
            price_tiers: Some(vec![crate::catalogue::PriceTier {
                context_above: 200_000,
                input_price: Some(rust_decimal::Decimal::from(6)),
                ..crate::catalogue::PriceTier::default()
            }]),
            ..Fields::default()
        };
        assert_eq!(
            provider_run(&request, a, ResponsesProfile::OPENAI, &tiered),
            Ok(ProviderRun {
                searches: 0,
                calls: 1,
                long_context: true
            })
        );
        let output_only = Fields {
            price_tiers: Some(vec![crate::catalogue::PriceTier {
                context_above: 200_000,
                output_price: Some(rust_decimal::Decimal::from(20)),
                ..crate::catalogue::PriceTier::default()
            }]),
            ..Fields::default()
        };
        assert!(
            provider_run(&request, a, ResponsesProfile::OPENAI, &output_only).is_ok(),
            "a tier that changes only the output price keeps the model's input price"
        );
        assert_eq!(
            provider_run(&request, a, ResponsesProfile::OPENAI, &search_priced()).err(),
            found("anthropic-beta", "anthropic-beta: context-1m-2025-08-07"),
            "a window of 200,000 tokens without long-context prices"
        );
    }

    #[test]
    fn the_long_context_beta_changes_nothing_for_a_model_whose_window_is_a_million_tokens() {
        let a = DialectId::AnthropicMessages;
        let body = json!({
            "model": "claude-sonnet-4-6",
            "max_tokens": 64,
            "messages": [{ "role": "user", "content": "Hi" }],
        });
        let request = decoded(a, &body, &[("anthropic-beta", "context-1m-2025-08-07")]);
        for window in [LONG_CONTEXT_TOKENS, 1_050_000] {
            let flat = Fields {
                context_limit: Some(window),
                ..Fields::default()
            };
            assert_eq!(
                provider_run(&request, a, ResponsesProfile::OPENAI, &flat),
                Ok(ProviderRun {
                    searches: 0,
                    calls: 1,
                    long_context: false
                }),
                "{window}"
            );
        }
        let short = Fields {
            context_limit: Some(LONG_CONTEXT_TOKENS - 1),
            ..Fields::default()
        };
        assert_eq!(
            provider_run(&request, a, ResponsesProfile::OPENAI, &short).err(),
            found("anthropic-beta", "anthropic-beta: context-1m-2025-08-07")
        );
    }
}

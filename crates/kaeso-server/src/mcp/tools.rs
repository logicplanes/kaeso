use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use axum::http::Method;
use kaeso_core::rights::Right;
use serde_json::{Map, Value, json};

use crate::platform::PREFIX;
use crate::services::agents::MODELS;

pub const AGENT_MODEL: &str = "agent_model";

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub title: String,
    pub description: String,
    pub method: Method,
    pub path: String,
    pub right: Right,
    pub path_params: Vec<String>,
    pub query_params: Vec<String>,
    pub body: bool,
    pub input_schema: Value,
}

// POST operations that change nothing: an agent may call them as freely as a GET.
const READS: &[&str] = &["post_orgs_org_projects_project_aliases_trace"];

impl Tool {
    pub fn read_only(&self) -> bool {
        self.method == Method::GET || READS.contains(&self.name.as_str())
    }

    pub fn listing(&self) -> Value {
        let read_only = self.read_only();
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.input_schema,
            "annotations": {
                "title": self.title,
                "readOnlyHint": read_only,
                "destructiveHint": self.method == Method::DELETE,
                "idempotentHint": read_only || self.method == Method::PUT || self.method == Method::DELETE,
                "openWorldHint": false,
            },
        })
    }
}

#[derive(Debug, Default)]
pub struct Tools {
    list: Vec<Tool>,
    by_name: HashMap<String, usize>,
}

impl Tools {
    pub fn all(&self) -> &[Tool] {
        &self.list
    }

    pub fn get(&self, name: &str) -> Option<&Tool> {
        self.by_name.get(name).and_then(|i| self.list.get(*i))
    }
}

pub fn catalogue() -> &'static Tools {
    static TOOLS: OnceLock<Tools> = OnceLock::new();
    TOOLS.get_or_init(|| {
        serde_json::to_value(crate::platform::openapi())
            .map(|doc| build(&doc))
            .unwrap_or_default()
    })
}

pub fn snake(operation_id: &str) -> String {
    let mut out = String::with_capacity(operation_id.len() + 8);
    for (i, c) in operation_id.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

// These check a right an agent can hold, but their handlers then refuse anything but a console
// session (minting platform keys) or answer with an image, not JSON.
const NOT_TOOLS: &[&str] = &[
    "get_me_avatars_hash",
    "post_orgs_org_platform_keys",
    "post_orgs_org_platform_keys_key_rotate",
];

// Clients show a tool's title in their tool lists and approval prompts, so it is the summary's
// first sentence, cut at its first clause when long; the description keeps the whole summary.
// A comma cuts only a very long sentence, since shorter ones end in lists such as "by day, week
// or month".
fn title(summary: &str) -> String {
    let mut title = summary.trim().trim_end_matches('.');
    if let Some(first) = title.find(". ").and_then(|end| title.get(..end)) {
        title = first;
    }
    for (longer_than, separators) in [(60, [": ", "; ", " ("].as_slice()), (90, [", "].as_slice())]
    {
        if title.len() > longer_than
            && let Some(clause) = separators
                .iter()
                .filter_map(|sep| title.find(sep))
                .filter(|at| *at >= 12)
                .min()
                .and_then(|end| title.get(..end))
        {
            title = clause;
        }
    }
    title.to_owned()
}

const STREAM_AS_TOOL: &str = "\n\nAs a tool, it answers at once with the data of the stream's \
    first event and waits for no more; call it again to look again.";

fn agent_usable(op: &Value) -> bool {
    op["security"]
        .as_array()
        .is_some_and(|s| s.iter().any(|req| req.get("agent").is_some()))
}

fn rewrite_refs(v: &mut Value, found: &mut BTreeSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(Value::String(r)) = map.get_mut("$ref")
                && let Some(name) = r.strip_prefix("#/components/schemas/")
            {
                found.insert(name.to_owned());
                *r = format!("#/$defs/{name}");
            }
            for child in map.values_mut() {
                rewrite_refs(child, found);
            }
        }
        Value::Array(items) => {
            for child in items {
                rewrite_refs(child, found);
            }
        }
        _ => {}
    }
}

fn defs(doc: &Value, mut pending: BTreeSet<String>) -> Map<String, Value> {
    let mut out = Map::new();
    while let Some(name) = pending.pop_first() {
        if out.contains_key(&name) {
            continue;
        }
        let mut schema = doc
            .pointer(&format!("/components/schemas/{name}"))
            .cloned()
            .unwrap_or(Value::Null);
        let mut more = BTreeSet::new();
        rewrite_refs(&mut schema, &mut more);
        pending.extend(more.into_iter().filter(|m| !out.contains_key(m)));
        out.insert(name, schema);
    }
    out
}

fn input_schema(doc: &Value, path: &str, op: &Value) -> (Value, Vec<String>, Vec<String>, bool) {
    let mut properties = Map::new();
    let mut required = Vec::new();
    let mut path_params = Vec::new();
    let mut query_params = Vec::new();
    let mut refs = BTreeSet::new();
    for p in op["parameters"].as_array().into_iter().flatten() {
        let Some(name) = p["name"].as_str() else {
            continue;
        };
        let place = p["in"].as_str().unwrap_or_default();
        if place != "path" && place != "query" {
            continue;
        }
        let mut schema = p["schema"].clone();
        rewrite_refs(&mut schema, &mut refs);
        if let (Some(obj), Some(d)) = (schema.as_object_mut(), p["description"].as_str()) {
            obj.entry("description").or_insert_with(|| json!(d));
        }
        properties.insert(name.to_owned(), schema);
        if place == "path" {
            required.push(name.to_owned());
            path_params.push(name.to_owned());
        } else {
            if p["required"].as_bool() == Some(true) {
                required.push(name.to_owned());
            }
            query_params.push(name.to_owned());
        }
    }
    let body = op.pointer("/requestBody/content/application~1json/schema");
    let has_body = body.is_some();
    if let Some(body) = body {
        let mut schema = body.clone();
        rewrite_refs(&mut schema, &mut refs);
        properties.insert("body".to_owned(), schema);
        if op.pointer("/requestBody/required").and_then(Value::as_bool) != Some(false) {
            required.push("body".to_owned());
        }
    }
    path_params.sort_by_key(|p| path.find(&format!("{{{p}}}")));
    properties.insert(
        AGENT_MODEL.to_owned(),
        json!({
            "type": "string",
            "enum": MODELS,
            "description": "The model family you are; `unknown` if none of these fits. Kaeso shows it next to what you do.",
        }),
    );
    required.push(AGENT_MODEL.to_owned());
    let mut schema = json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    });
    let defs = defs(doc, refs);
    if let (Some(obj), false) = (schema.as_object_mut(), defs.is_empty()) {
        obj.insert("$defs".to_owned(), Value::Object(defs));
    }
    (schema, path_params, query_params, has_body)
}

pub fn build(doc: &Value) -> Tools {
    let mut tools = BTreeMap::new();
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        for (method, op) in item.as_object().into_iter().flatten() {
            let Ok(method) = method.to_uppercase().parse::<Method>() else {
                continue;
            };
            let Some(right) = op["x-kaeso-access"]
                .as_str()
                .and_then(|a| a.strip_prefix("right:"))
                .and_then(|r| r.parse::<Right>().ok())
            else {
                continue;
            };
            if !agent_usable(op) {
                continue;
            }
            let Some(id) = op["operationId"].as_str() else {
                continue;
            };
            if NOT_TOOLS.contains(&snake(id).as_str()) {
                continue;
            }
            let short = path.trim_start_matches(PREFIX).to_owned();
            let (input_schema, path_params, query_params, body) = input_schema(doc, &short, op);
            let summary = op["summary"]
                .as_str()
                .unwrap_or_default()
                .replace('\n', " ");
            let details = op["description"].as_str().unwrap_or_default();
            let as_tool = if op
                .pointer("/responses/200/content/text~1event-stream")
                .is_some()
            {
                STREAM_AS_TOOL
            } else {
                ""
            };
            let tool = Tool {
                name: snake(id),
                title: title(&summary),
                description: format!(
                    "{summary}\n\n{details}{as_tool}\n\nPlatform API: `{method} {path}`."
                ),
                method,
                path: short,
                right,
                path_params,
                query_params,
                body,
                input_schema,
            };
            tools.insert(tool.name.clone(), tool);
        }
    }
    let list: Vec<Tool> = tools.into_values().collect();
    let by_name = list
        .iter()
        .enumerate()
        .map(|(i, t)| (t.name.clone(), i))
        .collect();
    Tools { list, by_name }
}

pub(crate) fn encode_segment(v: &str) -> String {
    url::form_urlencoded::byte_serialize(v.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Call {
    pub uri: String,
    pub body: Option<Value>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ArgumentError {
    #[error("`{0}` is required")]
    Missing(String),
    #[error("`{0}` must be a string, number or boolean")]
    NotScalar(String),
    #[error("`{0}` is not an argument of this tool")]
    Unknown(String),
}

pub fn call(tool: &Tool, args: &Map<String, Value>) -> Result<Call, ArgumentError> {
    for key in args.keys() {
        let known = key == AGENT_MODEL
            || tool.path_params.contains(key)
            || tool.query_params.contains(key)
            || (tool.body && key == "body");
        if !known {
            return Err(ArgumentError::Unknown(key.clone()));
        }
    }
    let mut path = tool.path.clone();
    for p in &tool.path_params {
        let value = args
            .get(p)
            .ok_or_else(|| ArgumentError::Missing(p.clone()))
            .and_then(|v| scalar(v).ok_or_else(|| ArgumentError::NotScalar(p.clone())))?;
        path = path.replace(&format!("{{{p}}}"), &encode_segment(&value));
    }
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    let mut any = false;
    for q in &tool.query_params {
        match args.get(q) {
            None | Some(Value::Null) => {}
            Some(Value::Array(items)) => {
                for item in items {
                    let v = scalar(item).ok_or_else(|| ArgumentError::NotScalar(q.clone()))?;
                    query.append_pair(q, &v);
                    any = true;
                }
            }
            Some(v) => {
                let v = scalar(v).ok_or_else(|| ArgumentError::NotScalar(q.clone()))?;
                query.append_pair(q, &v);
                any = true;
            }
        }
    }
    let mut uri = format!("{PREFIX}{path}");
    if any {
        uri.push('?');
        uri.push_str(&query.finish());
    }
    let body = if tool.body {
        Some(args.get("body").cloned().unwrap_or_else(|| json!({})))
    } else {
        None
    };
    Ok(Call { uri, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str) -> &'static Tool {
        catalogue()
            .get(name)
            .unwrap_or_else(|| panic!("no tool {name}"))
    }

    #[test]
    fn the_log_tools_list_every_format_a_request_is_logged_in() {
        let formats: Vec<Value> = kaeso_kpp::DialectId::ALL
            .iter()
            .map(|d| json!(d.as_str()))
            .collect();
        for name in [
            "get_orgs_org_projects_project_logs",
            "get_orgs_org_projects_project_logs_export",
        ] {
            let schema = &tool(name).input_schema;
            for field in ["ingress_dialect", "egress_dialect"] {
                assert_eq!(
                    schema["properties"][field]["$ref"], "#/$defs/RequestFormat",
                    "{name} {field}"
                );
            }
            assert_eq!(
                schema["$defs"]["RequestFormat"]["enum"],
                json!(formats),
                "{name}"
            );
        }
        assert!(formats.contains(&json!("openai_videos")) && formats.contains(&json!("veo")));
    }

    #[test]
    fn every_agent_route_is_a_tool_and_session_routes_are_not() {
        let tools = catalogue();
        assert!(tools.all().len() > 100, "{}", tools.all().len());
        assert!(tools.get("get_orgs_org_usage").is_some());
        assert!(tools.get("get_instance_system").is_some());
        assert!(tools.get("get_me").is_some());
        for session_only in [
            "get_me_agents",
            "post_me_password",
            "get_me_sessions",
            "put_instance_settings_admin_sso",
            "put_orgs_org_security_agents",
            "get_orgs_org_projects_project_playground_models",
            "post_orgs_org_projects_project_playground_responses",
            "post_orgs_org_projects_project_playground_images_generations",
            "post_orgs_org_projects_project_playground_decisions",
            "get_orgs_org_projects_project_playground_videos_video_content",
            "delete_orgs_org_projects_project_playground_videos_video",
        ]
        .into_iter()
        .chain(NOT_TOOLS.iter().copied())
        {
            assert!(tools.get(session_only).is_none(), "{session_only}");
        }
        for t in tools.all() {
            assert!(
                t.name.len() <= 128
                    && t.name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "{}",
                t.name
            );
            assert_eq!(t.input_schema["type"], "object", "{}", t.name);
            assert!(!t.title.is_empty(), "{}", t.name);
            assert_eq!(
                t.input_schema["properties"]["agent_model"]["enum"],
                json!(MODELS),
                "{}",
                t.name
            );
            assert!(
                t.input_schema["required"]
                    .as_array()
                    .is_some_and(|r| r.contains(&json!("agent_model"))),
                "{}",
                t.name
            );
        }
    }

    #[test]
    fn schemas_carry_their_definitions() {
        let t = tool("patch_orgs_org_projects_project_limits_limit");
        let schema = &t.input_schema;
        assert!(schema["properties"]["body"].is_object());
        let text = schema.to_string();
        assert!(!text.contains("#/components/"), "{text}");
        for r in text.match_indices("#/$defs/") {
            let name: String = text[r.0 + 8..].chars().take_while(|c| *c != '"').collect();
            assert!(schema["$defs"][&name].is_object(), "missing {name}");
        }
    }

    #[test]
    fn calls_fill_the_path_and_query_and_refuse_strangers() {
        let t = tool("get_orgs_org_audit_log");
        let args = json!({ "org": "org_1", "action": "project.", "limit": 5 });
        let c = call(t, args.as_object().unwrap()).unwrap();
        assert!(
            c.uri.starts_with("/platform/v1/orgs/org_1/audit-log?"),
            "{}",
            c.uri
        );
        assert!(c.uri.contains("action=project."), "{}", c.uri);
        assert!(c.uri.contains("limit=5"), "{}", c.uri);
        assert_eq!(c.body, None);
        let err = call(t, json!({ "org": "org_1", "x": 1 }).as_object().unwrap()).unwrap_err();
        assert_eq!(err, ArgumentError::Unknown("x".into()));
        let err = call(t, json!({}).as_object().unwrap()).unwrap_err();
        assert_eq!(err, ArgumentError::Missing("org".into()));
        let err = call(t, json!({ "org": {} }).as_object().unwrap()).unwrap_err();
        assert_eq!(err, ArgumentError::NotScalar("org".into()));
        let c = call(
            t,
            json!({ "org": "a/b c", "agent_model": "claude" })
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(c.uri, "/platform/v1/orgs/a%2Fb%20c/audit-log");
    }

    #[test]
    fn a_trace_reads_and_carries_the_whole_route_schema() {
        let trace = tool("post_orgs_org_projects_project_aliases_trace");
        assert!(trace.read_only());
        let listed = trace.listing();
        assert_eq!(listed["annotations"]["readOnlyHint"], true);
        assert_eq!(listed["annotations"]["idempotentHint"], true);
        let create = tool("post_orgs_org_projects_project_aliases");
        assert!(!create.read_only());
        for t in [trace, create] {
            for def in [
                "RouteStep",
                "RouteModelStep",
                "RouteConditionStep",
                "RouteSplitStep",
                "RouteRule",
            ] {
                assert!(
                    t.input_schema["$defs"][def].is_object(),
                    "{} lacks {def}",
                    t.name
                );
            }
        }
        for name in READS {
            assert!(catalogue().get(name).is_some(), "{name} is a tool");
        }
    }

    #[test]
    fn usage_tools_take_every_filter_and_say_what_their_numbers_mean() {
        for (name, org_wide, timeline) in [
            ("get_orgs_org_usage", true, false),
            ("get_orgs_org_projects_project_usage", false, false),
            ("get_orgs_org_usage_timeline", true, true),
            ("get_orgs_org_projects_project_usage_timeline", false, true),
        ] {
            let t = tool(name);
            for param in [
                "from", "to", "group_by", "model", "provider", "key", "member", "route",
            ] {
                assert!(t.query_params.iter().any(|p| p == param), "{name} {param}");
            }
            assert_eq!(
                t.query_params.iter().any(|p| p == "project"),
                org_wide,
                "{name}"
            );
            for param in ["step", "top", "failed"] {
                assert_eq!(
                    t.query_params.iter().any(|p| p == param),
                    timeline,
                    "{name} {param}"
                );
            }
            assert!(t.title.len() <= 90, "{name}: {}", t.title);
            for told in ["USD", "`null` without", "**Right:**"] {
                assert!(t.description.contains(told), "{name} says {told}");
            }
            if timeline {
                assert!(t.description.contains("milliseconds"), "{name}");
            }
        }
        let logs = tool("get_orgs_org_projects_project_logs");
        assert!(logs.query_params.iter().any(|p| p == "min_duration_ms"));
        assert!(logs.description.contains("milliseconds"));
    }

    #[test]
    fn titles_are_the_summarys_first_sentence_or_clause() {
        assert_eq!(
            title(
                "Archives a prompt: requests can no longer use it and its name is free again. Its versions stay."
            ),
            "Archives a prompt"
        );
        assert_eq!(
            title("Renames an org. Recorded in the org's audit log and the instance's."),
            "Renames an org"
        );
        assert_eq!(
            title(
                "The org's usage by day, week, month, model, provider, key, member, route or project."
            ),
            "The org's usage by day, week, month, model, provider, key, member, route or project"
        );
        assert_eq!(
            title("Rotates a key: a new key."),
            "Rotates a key: a new key"
        );
        assert_eq!(
            title(
                "Renames a provider key, and moves a service account key to another location, a key that calls a region to another region."
            ),
            "Renames a provider key"
        );
        for t in catalogue().all() {
            assert!(t.title.len() <= 100, "{}: {}", t.name, t.title);
            assert!(!t.title.ends_with('.'), "{}: {}", t.name, t.title);
        }
        assert_eq!(
            tool("delete_orgs_org").title,
            "Schedules the org for deletion"
        );
    }

    #[test]
    fn only_an_event_stream_says_it_answers_with_its_first_event() {
        let streams: Vec<&str> = catalogue()
            .all()
            .iter()
            .filter(|t| t.description.contains(STREAM_AS_TOOL))
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(streams, ["get_orgs_org_projects_project_logs_running"]);
    }

    #[test]
    fn names_are_snake_case_operation_ids() {
        assert_eq!(snake("getOrgsOrgProjects"), "get_orgs_org_projects");
        assert_eq!(snake("postMeTotpConfirm"), "post_me_totp_confirm");
    }
}

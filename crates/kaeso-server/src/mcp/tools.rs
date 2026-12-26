use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use axum::http::Method;
use kaeso_core::rights::Right;
use serde_json::{Map, Value, json};

use crate::platform::PREFIX;
use crate::platform::pagination::{DEFAULT_LIMIT, MAX_LIMIT, MAX_LIMIT_SHORT_ROWS};
use crate::services::agents::MODELS;

pub const AGENT_MODEL: &str = "agent_model";
// In every tool, and so in every model call; what it is for stands once, in the server's instructions.
pub const AGENT_MODEL_IS: &str = "The model family you are; `unknown` if none of these fits.";

// The console names many things at once with a list's `ids`. An agent gets one by its id with that thing's own tool, so the
// lists' tools leave it out. A route that only takes ids keeps it.
const NARROWS_TO_IDS: &str = "ids";

// The console reads a list of short rows whole. A model reads every row it asks for, so a tool's page stays at 100.
const LIMIT: &str = "limit";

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
    pub output_schema: Option<Value>,
}

// POST operations that change nothing: an agent may call them as freely as a GET.
const READS: &[&str] = &["post_project_aliases_trace"];

// Actions that end, replace or turn off what exists, beside every DELETE: clients ask before them,
// and Kaeso asks too where the client can answer it (elicitation).
const DESTRUCTIVE_ACTIONS: &[&str] = &[
    "_archive",
    "_rotate",
    "_revoke",
    "_disable",
    "_deactivate",
    "_clear",
    "_schedule_deletion",
    "_reset_2fa",
    "_logs_deletions",
    "_replace",
    "_secret",
];

impl Tool {
    pub fn read_only(&self) -> bool {
        self.method == Method::GET || READS.contains(&self.name.as_str())
    }

    pub fn destructive(&self) -> bool {
        self.method == Method::DELETE
            || (self.method == Method::POST
                && DESTRUCTIVE_ACTIONS.iter().any(|a| self.name.ends_with(a)))
    }

    pub fn listing(&self) -> Value {
        let read_only = self.read_only();
        let mut out = json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.input_schema,
            "annotations": {
                "title": self.title,
                "readOnlyHint": read_only,
                "destructiveHint": self.destructive(),
                "idempotentHint": read_only || self.method == Method::PUT || self.method == Method::DELETE,
                "openWorldHint": false,
            },
        });
        if let (Some(o), Some(schema)) = (out.as_object_mut(), &self.output_schema) {
            o.insert("outputSchema".to_owned(), schema.clone());
        }
        out
    }
}

#[derive(Debug, Default)]
pub struct Tools {
    list: Vec<Tool>,
    by_name: HashMap<String, usize>,
    recorded_names: HashMap<String, usize>,
}

impl Tools {
    pub fn all(&self) -> &[Tool] {
        &self.list
    }

    pub fn get(&self, name: &str) -> Option<&Tool> {
        self.by_name.get(name).and_then(|i| self.list.get(*i))
    }

    // Activity recorded on older versions still needs the route to decide what to redact.
    pub(crate) fn get_recorded(&self, name: &str) -> Option<&Tool> {
        self.get(name).or_else(|| {
            self.recorded_names
                .get(name)
                .and_then(|i| self.list.get(*i))
        })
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

fn snake(operation_id: &str) -> String {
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

// It checks a right an agent can hold, but answers with an image, not JSON.
const NOT_TOOLS: &[&str] = &["getMeAvatarsHash"];

// Clients put the server's name before a tool's (`mcp__kaeso__`, Gemini CLI's `mcp_kaeso_`) and
// models take names of at most 64 characters, which Gemini CLI enforces by shortening longer ones.
pub const MAX_NAME: usize = 48;

fn singular(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies") {
        format!("{stem}y")
    } else if let Some(stem) = word.strip_suffix("ases") {
        format!("{stem}as")
    } else if word.ends_with("ss") {
        word.to_owned()
    } else {
        word.strip_suffix('s').unwrap_or(word).to_owned()
    }
}

// The method and the route, with a collection and its id (`keys/{key}`) as one word (`key`) and the
// org left out before a project, which names its org anyway: `get_project_logs_running` for
// `GET /orgs/{org}/projects/{project}/logs/running`.
pub fn route_name(method: &Method, path: &str) -> String {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let mut words: Vec<String> = Vec::new();
    let mut rest = segments.as_slice();
    while let Some((first, tail)) = rest.split_first() {
        let param = tail
            .first()
            .and_then(|s| s.strip_prefix('{'))
            .and_then(|s| s.strip_suffix('}'));
        match (first.strip_prefix('{'), param) {
            (None, Some(param)) => {
                let one = singular(first);
                let plural = one != *first;
                words.push(one);
                if !plural {
                    words.push(param.to_owned());
                }
                rest = tail.get(1..).unwrap_or_default();
            }
            _ => {
                words.push(first.trim_matches(['{', '}']).to_owned());
                rest = tail;
            }
        }
    }
    if words.first().map(String::as_str) == Some("org")
        && words.get(1).map(String::as_str) == Some("project")
    {
        words.remove(0);
    }
    let mut name = method.as_str().to_ascii_lowercase();
    for w in words {
        name.push('_');
        name.push_str(&w.replace('-', "_"));
    }
    name
}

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

// Every agent pays for the tools' schemas on every turn. A longer list than this, such as the
// client apps', stays in the API reference; the route refuses a wrong value.
const LONGEST_ENUM: usize = 64;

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
        if let Some(obj) = schema.as_object_mut()
            && obj
                .get("enum")
                .and_then(Value::as_array)
                .is_some_and(|e| e.len() > LONGEST_ENUM)
        {
            obj.remove("enum");
            if let Some(Value::String(says)) = obj.get_mut("description") {
                says.push_str(" The API reference lists every value.");
            }
        }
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
        if name == NARROWS_TO_IDS && p["required"].as_bool() != Some(true) {
            continue;
        }
        let mut schema = p["schema"].clone();
        rewrite_refs(&mut schema, &mut refs);
        if let (Some(obj), Some(d)) = (schema.as_object_mut(), p["description"].as_str()) {
            obj.entry("description").or_insert_with(|| json!(d));
        }
        if let (LIMIT, Some(obj)) = (name, schema.as_object_mut())
            && obj.get("maximum") == Some(&json!(MAX_LIMIT_SHORT_ROWS))
        {
            let says =
                format!("How many items to return, 1 to {MAX_LIMIT}. Default {DEFAULT_LIMIT}.");
            obj.insert("maximum".to_owned(), json!(MAX_LIMIT));
            obj.insert("description".to_owned(), json!(says));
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
            "description": AGENT_MODEL_IS,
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
    super::schema::portable(&mut schema);
    (schema, path_params, query_params, has_body)
}

// The JSON the route answers with on success, when that is one object: clients check
// `structuredContent` against it and code-writing clients type the result with it. Its root is the
// object itself, as protocol versions before 2026-07-28 require `"type": "object"` there.
fn output_schema(doc: &Value, op: &Value) -> Option<Value> {
    let success: Vec<&Value> = op["responses"]
        .as_object()?
        .iter()
        .filter(|(status, _)| status.starts_with('2'))
        .map(|(_, r)| r)
        .collect();
    let [response] = success.as_slice() else {
        return None;
    };
    let schema = response.pointer("/content/application~1json/schema")?;
    let mut root = match schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.strip_prefix("#/components/schemas/"))
    {
        Some(name) => doc.pointer(&format!("/components/schemas/{name}"))?.clone(),
        None => schema.clone(),
    };
    if root.get("type").and_then(Value::as_str) != Some("object") {
        return None;
    }
    let mut refs = BTreeSet::new();
    rewrite_refs(&mut root, &mut refs);
    let defs = defs(doc, refs);
    if let (Some(obj), false) = (root.as_object_mut(), defs.is_empty()) {
        obj.insert("$defs".to_owned(), Value::Object(defs));
    }
    without_annotations(&mut root);
    super::schema::portable(&mut root);
    Some(root)
}

// A result's schema checks and types it; what its fields mean is in the tool's description. Some
// clients send it to the model with every call (Gemini CLI as `responseJsonSchema`), where the
// descriptions and examples would more than double it.
fn without_annotations(v: &mut Value) {
    match v {
        Value::Object(map) => {
            for annotation in ["description", "examples", "example"] {
                map.remove(annotation);
            }
            for (key, child) in map.iter_mut() {
                let named = [
                    "properties",
                    "patternProperties",
                    "$defs",
                    "dependentSchemas",
                ];
                match child {
                    Value::Object(by_name) if named.contains(&key.as_str()) => {
                        by_name.values_mut().for_each(without_annotations);
                    }
                    other => without_annotations(other),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(without_annotations),
        _ => {}
    }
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
            if NOT_TOOLS.contains(&id) {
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
                name: route_name(&method, &short),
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
                output_schema: output_schema(doc, op),
            };
            tools.insert(tool.name.clone(), (tool, snake(id)));
        }
    }
    let (list, recorded): (Vec<_>, Vec<_>) = tools.into_values().unzip();
    let by_name = list
        .iter()
        .enumerate()
        .map(|(i, t)| (t.name.clone(), i))
        .collect();
    let recorded_names = recorded
        .into_iter()
        .enumerate()
        .map(|(i, name)| (name, i))
        .collect();
    Tools {
        list,
        by_name,
        recorded_names,
    }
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
    #[error("`{0}` must be between 1 and {1}.")]
    TooHigh(String, u64),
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
                let most = tool
                    .input_schema
                    .pointer("/properties/limit/maximum")
                    .and_then(Value::as_u64);
                if let (LIMIT, Some(most)) = (q.as_str(), most)
                    && v.parse::<u64>().is_ok_and(|asked| asked > most)
                {
                    return Err(ArgumentError::TooHigh(q.clone(), most));
                }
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
    fn the_log_tools_describe_the_client_apps_without_listing_every_one() {
        let client = &tool("get_project_logs").input_schema["$defs"]["ClientApp"];
        assert_eq!(client["type"], "string");
        let says = client["description"].as_str().unwrap();
        assert!(
            says.ends_with("The API reference lists every value."),
            "{says}"
        );
        assert!(client.get("enum").is_none(), "{client}");
    }

    #[test]
    fn the_log_tools_list_every_format_a_request_is_logged_in() {
        let formats: Vec<Value> = kaeso_kpp::DialectId::ALL
            .iter()
            .map(|d| json!(d.as_str()))
            .collect();
        for name in ["get_project_logs", "get_project_logs_export"] {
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
        assert!(tools.get("get_org_usage").is_some());
        assert!(tools.get("get_instance_system").is_some());
        assert!(tools.get("get_me").is_some());
        for session_only in [
            "get_me_agents",
            "post_me_password",
            "get_me_sessions",
            "put_instance_settings_admin_sso",
            "put_org_security_agents",
            "get_project_playground_models",
            "post_project_playground_responses",
            "post_project_playground_images_generations",
            "post_project_playground_decisions",
            "get_project_playground_video_content",
            "delete_project_playground_video",
            "get_me_avatar",
            "post_org_platform_keys",
            "post_org_platform_key_rotate",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(NOT_TOOLS.iter().map(|id| snake(id)))
        {
            assert!(tools.get(&session_only).is_none(), "{session_only}");
        }
        for t in tools.all() {
            assert!(
                t.name.len() <= MAX_NAME
                    && t.name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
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

    // Such a call could only be refused, whatever the user approves.
    #[test]
    fn no_tool_needs_a_right_that_agents_never_get() {
        let doc = serde_json::to_value(crate::platform::openapi()).unwrap();
        let mut never = Vec::new();
        for (path, item) in doc["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                let right = op["x-kaeso-access"]
                    .as_str()
                    .and_then(|a| a.strip_prefix("right:"))
                    .map(|r| r.parse::<Right>().unwrap());
                if right.is_none_or(kaeso_core::rights::agents_can_get) {
                    continue;
                }
                assert!(!agent_usable(op), "{method} {path} lists agents");
                let method = method.to_uppercase().parse::<Method>().unwrap();
                let name = route_name(&method, path.trim_start_matches(PREFIX));
                assert!(catalogue().get(&name).is_none(), "{name}");
                never.push(name);
            }
        }
        for expected in [
            "post_org_webhooks",
            "post_org_ownership_transfer",
            "post_project_tool_call",
        ] {
            assert!(never.iter().any(|n| n == expected), "{expected}: {never:?}");
        }
        for t in catalogue().all() {
            assert!(kaeso_core::rights::agents_can_get(t.right), "{}", t.name);
        }
        assert!(catalogue().get("get_org_webhooks").is_some());
    }

    #[test]
    fn schemas_carry_their_definitions() {
        let t = tool("patch_project_limit");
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
        let t = tool("get_org_audit_log");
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
        let trace = tool("post_project_aliases_trace");
        assert!(trace.read_only());
        let listed = trace.listing();
        assert_eq!(listed["annotations"]["readOnlyHint"], true);
        assert_eq!(listed["annotations"]["idempotentHint"], true);
        let create = tool("post_project_aliases");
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
            ("get_org_usage", true, false),
            ("get_project_usage", false, false),
            ("get_org_usage_timeline", true, true),
            ("get_project_usage_timeline", false, true),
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
        let logs = tool("get_project_logs");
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
        assert_eq!(tool("delete_org").title, "Schedules the org for deletion");
    }

    #[test]
    fn only_an_event_stream_says_it_answers_with_its_first_event() {
        let streams: Vec<&str> = catalogue()
            .all()
            .iter()
            .filter(|t| t.description.contains(STREAM_AS_TOOL))
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(streams, ["get_project_logs_running"]);
    }

    #[test]
    fn names_are_the_route_with_each_collection_and_id_as_one_word() {
        for (method, path, name) in [
            (Method::GET, "/me/memberships", "get_me_memberships"),
            (Method::DELETE, "/orgs/{org}", "delete_org"),
            (Method::GET, "/orgs/{org}/projects", "get_org_projects"),
            (
                Method::GET,
                "/orgs/{org}/projects/{project}/logs/running",
                "get_project_logs_running",
            ),
            (
                Method::GET,
                "/orgs/{org}/projects/{project}/prompts/{prompt}/versions/{version}",
                "get_project_prompt_version",
            ),
            (
                Method::POST,
                "/orgs/{org}/projects/{project}/aliases/trace",
                "post_project_aliases_trace",
            ),
            (
                Method::GET,
                "/orgs/{org}/audit-log/{event}",
                "get_org_audit_log_event",
            ),
            (
                Method::PUT,
                "/orgs/{org}/security/require-2fa",
                "put_org_security_require_2fa",
            ),
            (
                Method::GET,
                "/orgs/{org}/webhooks/{webhook}/deliveries",
                "get_org_webhook_deliveries",
            ),
        ] {
            assert_eq!(route_name(&method, path), name, "{method} {path}");
        }
        assert_eq!(snake("getOrgsOrgProjects"), "get_orgs_org_projects");
        assert_eq!(snake("postMeTotpConfirm"), "post_me_totp_confirm");
    }

    #[test]
    fn every_route_has_a_name_of_its_own() {
        let doc = serde_json::to_value(crate::platform::openapi()).unwrap();
        let routes = doc["paths"]
            .as_object()
            .unwrap()
            .values()
            .flat_map(|item| item.as_object().unwrap().values())
            .filter(|op| {
                agent_usable(op)
                    && op["x-kaeso-access"]
                        .as_str()
                        .is_some_and(|a| a.starts_with("right:"))
                    && !NOT_TOOLS.contains(&op["operationId"].as_str().unwrap_or_default())
            })
            .count();
        let tools = catalogue();
        assert_eq!(tools.all().len(), routes, "two routes share a name");
        for (name, &index) in &tools.recorded_names {
            let tool = &tools.all()[index];
            assert_eq!(tools.get_recorded(name).map(|t| &t.name), Some(&tool.name));
            if name != &tool.name {
                assert!(tools.get(name).is_none(), "{name}");
            }
        }
        let longest = tools.all().iter().map(|t| t.name.len()).max().unwrap();
        assert!(longest <= MAX_NAME, "{longest}");
    }

    #[test]
    fn a_lists_ids_are_the_consoles_and_an_agent_gets_one_by_its_own_tool() {
        for (list, one) in [
            ("get_org_members", "get_org_member"),
            ("get_project_members", "get_project_member"),
            ("get_project_keys", "get_project_key"),
            (
                "get_project_service_accounts",
                "get_project_service_account",
            ),
        ] {
            assert!(
                tool(list).input_schema["properties"]["ids"].is_null(),
                "{list}"
            );
            assert!(
                !tool(list).query_params.iter().any(|p| p == "ids"),
                "{list}"
            );
            assert!(!tool(one).path_params.is_empty(), "{one}");
        }
        let by_id = &tool("get_org_service_accounts").input_schema;
        assert!(by_id["properties"]["ids"].is_object());
        assert!(
            by_id["required"]
                .as_array()
                .unwrap()
                .contains(&json!("ids"))
        );
    }

    #[test]
    fn a_tools_page_stays_at_a_hundred_where_the_api_answers_with_a_thousand() {
        for list in [
            "get_org_members",
            "get_org_projects",
            "get_project_members",
            "get_project_keys",
            "get_project_service_accounts",
        ] {
            let t = tool(list);
            let limit = &t.input_schema["properties"]["limit"];
            assert_eq!(limit["maximum"], json!(100), "{list}");
            assert_eq!(
                limit["description"], "How many items to return, 1 to 100. Default 20.",
                "{list}"
            );
            let asked = |limit: Value| {
                let args = json!({ "org": "org_1", "project": "proj_1", "limit": limit });
                let mut args = args.as_object().unwrap().clone();
                args.retain(|k, _| k == "limit" || t.path_params.contains(k));
                call(t, &args)
            };
            assert!(asked(json!(100)).unwrap().uri.contains("limit=100"));
            for limit in [json!(101), json!(1000), json!("1000")] {
                let refused = asked(limit).unwrap_err();
                assert_eq!(refused, ArgumentError::TooHigh("limit".into(), 100));
                assert_eq!(refused.to_string(), "`limit` must be between 1 and 100.");
            }
        }
    }

    #[test]
    fn tool_schemas_are_portable() {
        for t in catalogue().all() {
            let text = t.input_schema.to_string();
            assert!(!text.contains("\"type\":["), "{}: {text}", t.name);
            assert!(!text.contains(":{}"), "{}: {text}", t.name);
        }
        let item = &tool("post_project_dataset_items").input_schema;
        let create = &item["$defs"]["DatasetItemCreate"]["properties"];
        assert_eq!(create["input"]["additionalProperties"], true);
        assert_eq!(
            create["expected"]["anyOf"].as_array().map(Vec::len),
            Some(6)
        );
        assert_eq!(
            create["variables"]["anyOf"][1],
            json!({ "type": "null" }),
            "{create}"
        );
    }
    #[test]
    fn a_route_that_answers_with_one_object_declares_it_as_the_output_schema() {
        let schema = tool("get_project_key").output_schema.as_ref().unwrap();
        assert_eq!(schema["type"], "object");
        assert!(schema["properties"]["state"].is_object(), "{schema}");
        let text = schema.to_string();
        for annotation in ["examples", "example", "description"] {
            assert!(!text.contains(&format!("\"{annotation}\":")), "{text}");
        }
        assert!(!text.contains("\"type\":["), "{text}");
        for r in text.match_indices("#/$defs/") {
            let name: String = text[r.0 + 8..].chars().take_while(|c| *c != '"').collect();
            assert!(schema["$defs"][&name].is_object(), "missing {name}");
        }
        let logs = tool("get_project_logs").output_schema.as_ref().unwrap();
        assert!(logs["properties"]["data"].is_object(), "{logs}");
        for without in [
            "get_project_logs_export",
            "get_project_logs_running",
            "delete_org_role",
        ] {
            assert!(tool(without).output_schema.is_none(), "{without}");
        }
        let declared = catalogue()
            .all()
            .iter()
            .filter(|t| t.output_schema.is_some())
            .count();
        assert!(declared > 200, "{declared}");
        for t in catalogue().all() {
            if let Some(schema) = &t.output_schema {
                assert_eq!(schema["type"], "object", "{}", t.name);
                assert_eq!(t.listing()["outputSchema"], *schema, "{}", t.name);
            }
        }
    }

    #[test]
    fn destructive_tools_delete_or_end_replace_or_turn_off_something() {
        let actions: Vec<&str> = catalogue()
            .all()
            .iter()
            .filter(|t| t.destructive() && t.method != Method::DELETE)
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(
            actions,
            [
                "post_instance_org_schedule_deletion",
                "post_instance_user_deactivate",
                "post_instance_user_reset_2fa",
                "post_instance_user_sessions_revoke",
                "post_me_key_archive",
                "post_me_key_disable",
                "post_org_credential_replace",
                "post_org_guardrail_secret",
                "post_org_logs_deletions",
                "post_org_platform_key_archive",
                "post_org_platform_key_disable",
                "post_project_archive",
                "post_project_key_archive",
                "post_project_key_disable",
                "post_project_key_provision_revoke",
                "post_project_key_rotate",
                "post_project_response_cache_clear",
                "post_project_service_account_archive",
                "post_project_service_account_key_rotate",
                "post_project_source_archive",
                "post_project_source_rotate",
            ]
        );
        for t in catalogue().all() {
            assert_eq!(
                t.listing()["annotations"]["destructiveHint"],
                t.destructive(),
                "{}",
                t.name
            );
            assert!(!(t.destructive() && t.read_only()), "{}", t.name);
        }
        assert!(tool("delete_org").destructive());
        assert!(!tool("post_project_key_enable").destructive());
    }
}

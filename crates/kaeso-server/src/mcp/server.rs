use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::Extension;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_mcp::headers as mcp_headers;
use kaeso_mcp::{Kind, Message, RpcError, Version, apps, meta as meta_keys};
use kaeso_store::pg::agents;
use serde_json::{Map, Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use super::meta;
use super::oauth;
use super::stats;
use super::tools::{self, Tool};
use super::toolsets::Chosen;
use crate::auth::agents::{AgentCaller, Refusal};
use crate::auth::keys::{LookupError, bearer};
use crate::http::client_ip;
use crate::services::agents::{known_model, usable};
use crate::state::AppState;

// How long a 2026-07-28 client may keep a list before asking again; the tools an agent may use
// change only when its user approves a right, and a refused call names the link for that.
const LIST_TTL_MS: u64 = 300_000;
// Claude Code moves a tool result over 50,000 characters into a file instead of the conversation
// (https://code.claude.com/docs/en/mcp#mcp-output-limits-and-warnings), and other clients put all
// of it into the model's context.
const MAX_RESULT_BYTES: usize = 48_000;
// The running requests send their first event within a tick of 250 ms; a stream that stays quiet
// this long is answered as unavailable instead of holding the call open.
const FIRST_EVENT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
const MAX_EVENT_BYTES: usize = 4 << 20;
// A `subscriptions/listen` stream ends after this long, with a result that tells the client it
// ended on purpose, so idle streams don't pile up; a comment every so often keeps proxies from
// closing it as idle first.
const LISTEN_LASTS: std::time::Duration = std::time::Duration::from_secs(30 * 60);
const LISTEN_KEEPALIVE: std::time::Duration = std::time::Duration::from_secs(25);
const INSTRUCTIONS: &str = "Kaeso is a self-hosted AI gateway. These tools read and change it \
    for the user who connected you, with the rights they gave you; you see only tools you can use \
    now. Ids look like `org_…` and `proj_…`; list organizations with `get_me_memberships` \
    first. Every Kaeso tool takes `agent_model`, the model family you are, or `unknown`; \
    Kaeso shows it next to what you do. A call that \
    fails with `insufficient_rights` names a link where the user can grant the right; ask them to \
    open it. Your list starts with the core tools: organizations and projects, usage, the request \
    log and the requests running now (`get_project_logs_running`), and a project's models, aliases \
    and keys. Every other tool is in a toolset: `logs` (errors, client sessions, exports, tool \
    calls, feedback), `models`, `aliases`, `keys`, `limits`, `guardrails`, `caching`, `prompts`, \
    `evals` (and datasets), `mcp`, `members`, `providers`, `settings` and `instance`. Before you \
    decide Kaeso has no tool for something, look with `search_tools`; read a tool's arguments \
    with `describe_tools` and call it with `call_tool`, or add its toolset to your list with \
    `enable_toolsets`. When the user asks for a statistic to look at, such as this week's \
    spend, call `show_usage_stats`: \
    clients that support MCP Apps show it as an interactive view. To analyse usage, go from wide \
    to narrow: `get_org_usage_span` gives the days with usage; `get_org_usage` sums them by day, \
    week or month, or by model, provider, key, \
    member, route or project, and its filters take any `key` a grouping returns, so they combine; \
    `get_org_usage_timeline` reads the request log by minute or hour with the same filters, \
    a `group_by` and latency percentiles; `get_project_logs` lists the single \
    requests behind a spike. The `get_project_usage…` tools do the same for one \
    project. Costs are USD strings, `null` without the right to see costs.";

#[derive(Clone)]
pub struct Platform(pub Router);

fn resource_metadata(state: &AppState) -> String {
    oauth::endpoint(state, ".well-known/oauth-protected-resource/mcp")
}

fn challenge(state: &AppState, error: Option<&str>, message: &str) -> Response {
    let mut value = format!("Bearer resource_metadata=\"{}\"", resource_metadata(state));
    if let Some(e) = error {
        value.push_str(&format!(", error=\"{e}\""));
    }
    let mut r = (
        StatusCode::UNAUTHORIZED,
        axum::Json(json!({ "error": { "type": "authentication", "message": message } })),
    )
        .into_response();
    if let Ok(v) = HeaderValue::from_str(&value) {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
    }
    r
}

fn rpc(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn json_response(status: StatusCode, v: &Value) -> Response {
    let mut r = (status, axum::Json(v)).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub async fn not_allowed() -> Response {
    let mut r = (
        StatusCode::METHOD_NOT_ALLOWED,
        axum::Json(json!({ "error": { "type": "invalid_request", "message": "This MCP server answers POST requests only; it opens no event stream." } })),
    )
        .into_response();
    r.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static("POST"));
    r
}

// The MCP transport requires servers to check `Origin` against DNS rebinding; clients outside a
// browser send none.
pub(crate) fn origin_allowed(state: &AppState, headers: &HeaderMap) -> bool {
    match headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => true,
        Some(o) => {
            o == state.config.public_origin()
                || state.config.cors.origins.iter().any(|allowed| allowed == o)
        }
    }
}

pub(crate) fn client_address(
    state: &AppState,
    peer: Option<SocketAddr>,
    headers: &HeaderMap,
) -> Option<IpAddr> {
    client_ip::of(state, peer.map(|p| p.ip()), headers)
}

pub async fn post(
    State(state): State<AppState>,
    Extension(platform): Extension<Platform>,
    req: axum::extract::Request,
) -> Response {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().copied();
    let (parts, body) = req.into_parts();
    let chosen = Chosen::from_query(parts.uri.query());
    let headers = parts.headers;
    let limit = state.config.body_limits.platform_api.as_usize();
    let Ok(body) = axum::body::to_bytes(body, limit).await else {
        return json_response(
            StatusCode::PAYLOAD_TOO_LARGE,
            &rpc_error(&Value::Null, -32600, "The request is too large."),
        );
    };
    if !origin_allowed(&state, &headers) {
        return json_response(
            StatusCode::FORBIDDEN,
            &json!({ "error": { "type": "permission_denied", "message": "Requests from this origin are refused." } }),
        );
    }
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(bearer);
    let Some(token) = token else {
        return challenge(&state, None, "Sign in to Kaeso first.");
    };
    let ip = client_address(&state, peer.map(|c| c.0), &headers);
    let agent = match crate::auth::agents::authenticate(&state, token, ip).await {
        Ok(Ok(a)) => a,
        Ok(Err(refusal @ Refusal::NotAllowed)) => {
            return json_response(
                StatusCode::FORBIDDEN,
                &json!({ "error": { "type": "permission_denied", "message": refusal.message() } }),
            );
        }
        Ok(Err(refusal)) => return challenge(&state, Some("invalid_token"), refusal.message()),
        Err(LookupError::Throttled(t)) => {
            metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "agent", "reason" => "throttled").increment(1);
            let mut r = json_response(
                StatusCode::TOO_MANY_REQUESTS,
                &json!({ "error": { "type": "rate_limited", "message": t.message() } }),
            );
            r.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(t.retry_after));
            return r;
        }
        Err(LookupError::Store(e)) => {
            tracing::error!(error = %e, "an agent could not be signed in");
            return json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &rpc_error(
                    &Value::Null,
                    -32603,
                    "Kaeso can't reach its database right now.",
                ),
            );
        }
    };
    let message = match Message::parse(&body) {
        Ok(m) => m,
        Err(e) => return failed(StatusCode::BAD_REQUEST, None, &e),
    };
    if message.kind() != Kind::Request {
        return StatusCode::ACCEPTED.into_response();
    }
    let rh = crate::portal::request_headers(&headers);
    let version = match mcp_headers::version_of(&rh, &message)
        .and_then(|v| mcp_headers::check(v, &rh, &message).map(|()| v))
    {
        Ok(v) => v,
        Err(e) => return failed(StatusCode::BAD_REQUEST, message.id(), &e),
    };
    let id = message
        .id()
        .and_then(|raw| serde_json::from_str::<Value>(raw.get()).ok())
        .unwrap_or(Value::Null);
    let id = &id;
    let method = message.method().unwrap_or_default();
    let params: Map<String, Value> = message
        .params()
        .and_then(|p| serde_json::from_slice(&p.to_vec()).ok())
        .unwrap_or_default();
    let ctx = Call {
        state: &state,
        platform: &platform,
        agent: &agent,
        headers: &headers,
        peer: peer.map(|c| c.0),
        ip,
        token,
        chosen,
        elicits: version.is_stateless() && elicits(&params),
    };
    let reply = match method {
        "server/discover" => rpc(id, discover()),
        "initialize" => initialize(id, &params),
        "ping" => rpc(id, json!({})),
        "tools/list" => list(&ctx, id, version).await,
        "tools/call" => match params.get("name").and_then(Value::as_str) {
            Some(meta::ENABLE) => {
                let (reply, changed) = enable(&ctx, id, &params).await;
                if changed && !version.is_stateless() && accepts_stream(&headers) {
                    return events(vec![list_changed(None), complete(reply, version)]);
                }
                reply
            }
            Some(name @ (meta::SEARCH | meta::DESCRIBE)) => browse(&ctx, id, name, &params).await,
            Some(meta::CALL) => call_named(&ctx, id, &params).await,
            _ => call_tool(&ctx, id, &params).await,
        },
        "subscriptions/listen" if version.is_stateless() => {
            return listen(&state, agent.agent.id, id, &params);
        }
        "resources/list" => rpc(
            id,
            listing(json!({ "resources": [stats::resource()] }), version),
        ),
        "resources/templates/list" => rpc(id, listing(json!({ "resourceTemplates": [] }), version)),
        "resources/read" => match params.get("uri").and_then(Value::as_str) {
            Some(stats::VIEW) => rpc(id, listing(stats::contents(), version)),
            _ => rpc_error(id, resource_not_found(version), "Resource not found."),
        },
        _ if version.is_stateless() => {
            return failed(
                StatusCode::NOT_FOUND,
                message.id(),
                &RpcError::method_not_found(),
            );
        }
        _ => rpc_error(id, -32601, "Method not found."),
    };
    let reply = if method == "initialize" {
        reply
    } else {
        complete(reply, version)
    };
    json_response(StatusCode::OK, &reply)
}

fn failed(status: StatusCode, id: Option<&serde_json::value::RawValue>, e: &RpcError) -> Response {
    let mut r = (status, Body::from(e.response(id))).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn capabilities() -> Value {
    json!({
        "tools": { "listChanged": true },
        "resources": { "listChanged": false },
        "extensions": { apps::EXTENSION: {} },
    })
}

// 2026-07-28 moved "resource not found" from a code of its own to invalid params
// (https://modelcontextprotocol.io/specification/2026-07-28/changelog).
pub(crate) fn resource_not_found(version: Version) -> i64 {
    if version.is_stateless() {
        kaeso_mcp::code::INVALID_PARAMS
    } else {
        kaeso_mcp::code::RESOURCE_NOT_FOUND
    }
}

fn server_info() -> Value {
    json!({
        "name": "kaeso",
        "title": "Kaeso",
        "version": env!("CARGO_PKG_VERSION"),
        "websiteUrl": "https://kaeso.app",
    })
}

fn discover() -> Value {
    json!({
        "resultType": "complete",
        "supportedVersions": Version::names(),
        "capabilities": capabilities(),
        "instructions": INSTRUCTIONS,
        "ttlMs": LIST_TTL_MS,
        "cacheScope": "private",
        "_meta": { meta_keys::SERVER_INFO: server_info() },
    })
}

fn initialize(id: &Value, params: &Map<String, Value>) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    rpc(
        id,
        json!({
            "protocolVersion": Version::for_initialize(asked).as_str(),
            "capabilities": capabilities(),
            "serverInfo": server_info(),
            "instructions": INSTRUCTIONS,
        }),
    )
}

fn listing(mut out: Value, version: Version) -> Value {
    if version.is_stateless()
        && let Some(o) = out.as_object_mut()
    {
        o.insert("ttlMs".to_owned(), json!(LIST_TTL_MS));
        o.insert("cacheScope".to_owned(), json!("private"));
    }
    out
}

// 2026-07-28 has no `initialize`, so every result says which server answered it.
fn complete(mut reply: Value, version: Version) -> Value {
    if version.is_stateless()
        && let Some(result) = reply.get_mut("result").and_then(Value::as_object_mut)
    {
        result
            .entry("resultType")
            .or_insert_with(|| json!("complete"));
        if let Value::Object(meta) = result.entry("_meta").or_insert_with(|| json!({})) {
            meta.entry(meta_keys::SERVER_INFO)
                .or_insert_with(server_info);
        }
    }
    reply
}

// A 2026-07-28 request names the client's capabilities in `_meta`; form mode is what an empty
// `elicitation` object means.
fn elicits(params: &Map<String, Value>) -> bool {
    params
        .get("_meta")
        .and_then(|m| m.get(meta_keys::CLIENT_CAPABILITIES))
        .and_then(|c| c.get("elicitation"))
        .and_then(Value::as_object)
        .is_some_and(|e| e.is_empty() || e.contains_key("form"))
}

struct Call<'a> {
    state: &'a AppState,
    platform: &'a Platform,
    agent: &'a Arc<AgentCaller>,
    headers: &'a HeaderMap,
    peer: Option<SocketAddr>,
    ip: Option<IpAddr>,
    token: &'a str,
    chosen: Chosen,
    elicits: bool,
}

// What the agent may use, and the toolsets its list shows: core, the URL's and those it turned on.
async fn view(c: &Call<'_>, id: &Value) -> Result<(meta::Catalogue<'static>, Chosen), Value> {
    let usable = usable(c.state, c.agent).await.map_err(|e| {
        tracing::error!(error = %e, "an agent's tools could not be listed");
        rpc_error(
            id,
            -32603,
            "Kaeso couldn't list the tools; try again shortly.",
        )
    })?;
    let mut chosen = c.chosen.clone();
    match agents::toolsets(&c.state.pg, c.agent.agent.id).await {
        Ok(on) => chosen.add(&Chosen::parse(on.iter().map(String::as_str))),
        Err(e) => tracing::warn!(error = %e, "an agent's toolsets could not be read"),
    }
    Ok((meta::Catalogue::usable_by(&usable), chosen))
}

async fn list(c: &Call<'_>, id: &Value, version: Version) -> Value {
    match view(c, id).await {
        Ok((catalogue, chosen)) => rpc(
            id,
            listing(json!({ "tools": catalogue.listed(&chosen) }), version),
        ),
        Err(e) => e,
    }
}

async fn browse(c: &Call<'_>, id: &Value, name: &str, params: &Map<String, Value>) -> Value {
    let (catalogue, chosen) = match view(c, id).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    let args = arguments(params);
    let found = if name == meta::SEARCH {
        Ok(catalogue.search(&chosen, &args))
    } else {
        catalogue.describe(&args)
    };
    match found {
        Ok(v) => rpc(
            id,
            text_result(
                serde_json::to_string(&v).unwrap_or_default(),
                Some(v),
                false,
            ),
        ),
        Err(e) => rpc(
            id,
            text_result(format!("Invalid arguments: {e}."), None, true),
        ),
    }
}

async fn enable(c: &Call<'_>, id: &Value, params: &Map<String, Value>) -> (Value, bool) {
    let args = arguments(params);
    let asked = match meta::requested_toolsets(&args) {
        Ok(a) => a,
        Err(e) => {
            return (
                rpc(
                    id,
                    text_result(format!("Invalid arguments: {e}."), None, true),
                ),
                false,
            );
        }
    };
    let (catalogue, before) = match view(c, id).await {
        Ok(v) => v,
        Err(e) => return (e, false),
    };
    let names: Vec<String> = asked.iter().map(|s| (*s).to_owned()).collect();
    let stored =
        agents::enable_toolsets(&c.state.pg, c.agent.agent.id, &names, c.state.clock.now()).await;
    let on = match stored {
        Ok(on) => on,
        Err(e) => {
            tracing::error!(error = %e, "an agent's toolsets could not be stored");
            return (
                rpc_error(
                    id,
                    -32603,
                    "Kaeso couldn't turn the toolsets on; try again shortly.",
                ),
                false,
            );
        }
    };
    let mut after = before.clone();
    after.add(&Chosen::parse(asked.iter().copied()));
    let added: Vec<&str> = catalogue
        .tools
        .iter()
        .filter(|t| after.lists(&t.name) && !before.lists(&t.name))
        .map(|t| t.name.as_str())
        .collect();
    let changed = !added.is_empty();
    if changed {
        c.state
            .caches
            .agent_tools_changed(&c.state.valkey, c.agent.agent.id)
            .await;
    }
    record(
        c,
        meta::ENABLE,
        Some(names.join(",")),
        &args,
        StatusCode::OK,
        "ok",
    )
    .await;
    let text = if changed {
        format!(
            "Listed now: {}. If your tool list doesn't show them yet, call them with `call_tool`.",
            added.join(", ")
        )
    } else {
        "These toolsets' tools you may use are listed already.".to_owned()
    };
    let structured = json!({ "toolsets": on, "added": added });
    (rpc(id, text_result(text, Some(structured), false)), changed)
}

// `call_tool` reaches every tool by name, so a client that never lists again still calls what
// `enable_toolsets` or `search_tools` found, and the other meta tools too; not itself.
async fn call_named(c: &Call<'_>, id: &Value, params: &Map<String, Value>) -> Value {
    let args = arguments(params);
    let name = args.get("name").and_then(Value::as_str).unwrap_or_default();
    if name.is_empty() || name == meta::CALL {
        return rpc(
            id,
            text_result(
                "Invalid arguments: `name` is the Kaeso tool to call, such as one `search_tools` found.".to_owned(),
                None,
                true,
            ),
        );
    }
    let mut inner = Map::new();
    inner.insert("name".to_owned(), json!(name));
    inner.insert(
        "arguments".to_owned(),
        args.get("arguments").cloned().unwrap_or_else(|| json!({})),
    );
    for retried in ["inputResponses", "requestState"] {
        if let Some(v) = params.get(retried) {
            inner.insert(retried.to_owned(), v.clone());
        }
    }
    call_tool(c, id, &inner).await
}

async fn call_tool(c: &Call<'_>, id: &Value, params: &Map<String, Value>) -> Value {
    match params.get("name").and_then(Value::as_str) {
        Some(stats::TOOL) => show_stats(c, id, params).await,
        Some(name @ (meta::SEARCH | meta::DESCRIBE)) => browse(c, id, name, params).await,
        Some(meta::ENABLE) => enable(c, id, params).await.0,
        _ => call(c, id, params).await,
    }
}

fn accepts_stream(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.contains("text/event-stream"))
}

fn list_changed(subscription: Option<&Value>) -> Value {
    let mut params = json!({});
    if let Some(s) = subscription {
        params = json!({ "_meta": { meta_keys::SUBSCRIPTION_ID: s } });
    }
    json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed", "params": params })
}

fn event(message: &Value) -> Bytes {
    Bytes::from(format!("data: {message}\n\n"))
}

fn stream_response(body: Body) -> Response {
    let mut r = (StatusCode::OK, body).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    r
}

// Streamable HTTP lets a server answer a POST with an event stream that carries notifications
// before the response; a client that asked for the stream hears the list changed at once.
fn events(messages: Vec<Value>) -> Response {
    let body: Vec<u8> = messages.iter().flat_map(|m| event(m).to_vec()).collect();
    stream_response(Body::from(body))
}

enum Listening {
    Ack,
    Wait,
    End,
    Done,
}

struct Listener {
    step: Listening,
    id: Value,
    agent: Uuid,
    wants: bool,
    changes: tokio::sync::broadcast::Receiver<Uuid>,
    keepalive: tokio::time::Interval,
    ends: tokio::time::Instant,
    closing: tokio_util::sync::CancellationToken,
}

impl Listener {
    async fn next(&mut self) -> Option<Bytes> {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            match self.step {
                Listening::Ack => {
                    self.step = if self.wants {
                        Listening::Wait
                    } else {
                        Listening::End
                    };
                    let notifications = if self.wants {
                        json!({ "toolsListChanged": true })
                    } else {
                        json!({})
                    };
                    return Some(event(&json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/subscriptions/acknowledged",
                        "params": {
                            "_meta": { meta_keys::SUBSCRIPTION_ID: self.id },
                            "notifications": notifications,
                        },
                    })));
                }
                Listening::Wait => {
                    tokio::select! {
                        () = self.closing.cancelled() => self.step = Listening::End,
                        () = tokio::time::sleep_until(self.ends) => self.step = Listening::End,
                        _ = self.keepalive.tick() => {
                            return Some(Bytes::from_static(b": keepalive\n\n"));
                        }
                        got = self.changes.recv() => match got {
                            Ok(agent) if agent != self.agent => {}
                            Ok(_) | Err(RecvError::Lagged(_)) => {
                                return Some(event(&list_changed(Some(&self.id))));
                            }
                            Err(RecvError::Closed) => self.step = Listening::End,
                        },
                    }
                }
                Listening::End => {
                    self.step = Listening::Done;
                    return Some(event(&json!({
                        "jsonrpc": "2.0",
                        "id": self.id,
                        "result": {
                            "resultType": "complete",
                            "_meta": {
                                meta_keys::SUBSCRIPTION_ID: self.id,
                                meta_keys::SERVER_INFO: server_info(),
                            },
                        },
                    })));
                }
                Listening::Done => return None,
            }
        }
    }
}

// 2026-07-28 replaced the GET stream with `subscriptions/listen`: a POST whose answer is a stream
// of the change notifications the client asked for. Kaeso sends `toolsListChanged` when the
// agent turns on a toolset, on any gateway.
fn listen(state: &AppState, agent: Uuid, id: &Value, params: &Map<String, Value>) -> Response {
    let wants = params
        .get("notifications")
        .and_then(|n| n.get("toolsListChanged"))
        .and_then(Value::as_bool)
        == Some(true);
    let mut keepalive = tokio::time::interval(LISTEN_KEEPALIVE);
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    keepalive.reset();
    let listener = Listener {
        step: Listening::Ack,
        id: id.clone(),
        agent,
        wants,
        changes: state.caches.agent_tools.subscribe(),
        keepalive,
        ends: tokio::time::Instant::now() + LISTEN_LASTS,
        closing: state.running.closing(),
    };
    let stream = futures::stream::unfold(listener, |mut l| async move {
        let bytes = l.next().await?;
        Some((Ok::<Bytes, std::convert::Infallible>(bytes), l))
    });
    stream_response(Body::from_stream(stream))
}

fn text_result(text: String, structured: Option<Value>, is_error: bool) -> Value {
    let mut result = json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    });
    if let (Some(obj), Some(s)) = (result.as_object_mut(), structured.filter(Value::is_object)) {
        obj.insert("structuredContent".to_owned(), s);
    }
    result
}

fn approve_url(
    state: &AppState,
    agent: &AgentCaller,
    right: &str,
    args: &Map<String, Value>,
) -> String {
    let mut q = url::form_urlencoded::Serializer::new(String::new());
    q.append_pair("add", right);
    for scope in ["org", "project"] {
        if let Some(v) = args.get(scope).and_then(Value::as_str) {
            q.append_pair(scope, v);
        }
    }
    oauth::endpoint(
        state,
        &format!(
            "settings/account/agents/{}?{}",
            kaeso_core::id::AgentId::from_uuid(agent.agent.id),
            q.finish()
        ),
    )
}

fn target_of(tool: &Tool, args: &Map<String, Value>) -> Option<String> {
    tool.path_params
        .iter()
        .rev()
        .find(|p| *p != "org" && *p != "project")
        .and_then(|p| args.get(p))
        .and_then(Value::as_str)
        .map(|s| s.chars().take(200).collect())
}

async fn call(c: &Call<'_>, id: &Value, params: &Map<String, Value>) -> Value {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return rpc_error(id, -32602, "`name` is required.");
    };
    let Some(tool) = tools::catalogue().get(name) else {
        return rpc_error(id, -32602, &format!("Unknown tool: {name}."));
    };
    let args = arguments(params);
    report_model(c, &args).await;
    let request = match tools::call(tool, &args) {
        Ok(r) => r,
        Err(e) => {
            return rpc(
                id,
                text_result(format!("Invalid arguments: {e}."), None, true),
            );
        }
    };
    if tool.destructive() && c.elicits {
        match super::confirm::answer(c.state, c.agent.agent.id, tool, &args, params) {
            super::confirm::Answer::Allowed => {}
            super::confirm::Answer::Ask => {
                return rpc(
                    id,
                    super::confirm::ask(c.state, &c.agent.agent, tool, &args),
                );
            }
            super::confirm::Answer::Declined => {
                return rpc(
                    id,
                    text_result(
                        "The user didn't allow this call, so nothing changed; ask them before you try again.".to_owned(),
                        None,
                        true,
                    ),
                );
            }
        }
    }
    let (status, body) = dispatch(c, tool.method.clone(), request).await;
    let parsed: Option<Value> = serde_json::from_slice(&body).ok();
    let result_kind = result_kind(status, parsed.as_ref());
    record(
        c,
        &tool.name,
        target_of(tool, &args),
        &args,
        status,
        &result_kind,
    )
    .await;
    if status.is_success() {
        let text = match &parsed {
            Some(v) => serde_json::to_string(v).unwrap_or_default(),
            None if body.is_empty() => "Done.".to_owned(),
            None => String::from_utf8_lossy(&body).into_owned(),
        };
        let whole = text.len() <= MAX_RESULT_BYTES;
        // A tool with an output schema must send `structuredContent` with a result; one too big
        // to send whole goes as an error, which needs none, with the part that fits.
        let too_big = !whole && tool.output_schema.is_some();
        return rpc(
            id,
            text_result(cut(text), parsed.filter(|_| whole), too_big),
        );
    }
    rpc(id, failure(c, &args, &result_kind, parsed))
}

fn cut(mut text: String) -> String {
    if text.len() <= MAX_RESULT_BYTES {
        return text;
    }
    let mut end = MAX_RESULT_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push_str(&format!(
        "\n… (cut at {MAX_RESULT_BYTES} bytes; ask for a smaller page with `limit`, or narrow the filters)"
    ));
    text
}

enum Refused {
    Api(StatusCode, Option<Value>),
    Ask(String),
}

async fn platform_get(
    c: &Call<'_>,
    path: &str,
    query: &[(&str, String)],
) -> Result<Value, Refused> {
    let mut uri = format!("{}{path}", crate::platform::PREFIX);
    if !query.is_empty() {
        let mut q = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in query {
            q.append_pair(k, v);
        }
        uri.push('?');
        uri.push_str(&q.finish());
    }
    let (status, body) = dispatch(c, Method::GET, tools::Call { uri, body: None }).await;
    let parsed = serde_json::from_slice::<Value>(&body).ok();
    if status.is_success() {
        Ok(parsed.unwrap_or(Value::Null))
    } else {
        Err(Refused::Api(status, parsed))
    }
}

fn rows_of(v: Value) -> Vec<Value> {
    match v {
        Value::Object(mut m) => match m.remove("data") {
            Some(Value::Array(rows)) => rows,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn org_choice(memberships: &[Value]) -> String {
    memberships
        .iter()
        .filter_map(|m| {
            let id = m["org_id"].as_str()?;
            Some(match m["org_name"].as_str() {
                Some(name) => format!("`{id}` ({name})"),
                None => format!("`{id}`"),
            })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

async fn show_stats(c: &Call<'_>, id: &Value, params: &Map<String, Value>) -> Value {
    let mut args = arguments(params);
    report_model(c, &args).await;
    let ask = match stats::ask(&args) {
        Ok(a) => a,
        Err(e) => {
            return rpc(
                id,
                text_result(format!("Invalid arguments: {e}."), None, true),
            );
        }
    };
    let memberships = platform_get(c, "/me/memberships", &[])
        .await
        .map(rows_of)
        .unwrap_or_default();
    let org = match (&ask.org, memberships.as_slice()) {
        (Some(org), _) => Ok(org.clone()),
        (None, [one]) => one["org_id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Refused::Ask("Pass `org`, the organization to show.".to_owned())),
        (None, []) => Err(Refused::Ask(
            "Kaeso finds no organization you can open; pass `org`.".to_owned(),
        )),
        (None, many) => Err(Refused::Ask(format!(
            "Pass `org`, one of {}.",
            org_choice(many)
        ))),
    };
    let outcome = match org {
        Ok(org) => {
            args.insert("org".to_owned(), json!(org));
            stats_of(c, &ask, &org, &memberships).await
        }
        Err(refused) => Err(refused),
    };
    let (status, kind, result) = match outcome {
        Ok(result) => (StatusCode::OK, "ok".to_owned(), result),
        Err(Refused::Api(status, parsed)) => {
            let kind = result_kind(status, parsed.as_ref());
            let result = failure(c, &args, &kind, parsed);
            (status, kind, result)
        }
        Err(Refused::Ask(text)) => (
            StatusCode::BAD_REQUEST,
            "invalid_request".to_owned(),
            text_result(text, None, true),
        ),
    };
    let target = ask.project.clone().or_else(|| ask.org.clone());
    record(c, stats::TOOL, target, &args, status, &kind).await;
    rpc(id, result)
}

async fn stats_of(
    c: &Call<'_>,
    ask: &stats::Ask,
    org: &str,
    memberships: &[Value],
) -> Result<Value, Refused> {
    use stats::{Metric, Range};
    let org_name = memberships
        .iter()
        .find(|m| m["org_id"].as_str() == Some(org))
        .and_then(|m| m["org_name"].as_str())
        .unwrap_or(org)
        .to_owned();
    let mut base = format!("/orgs/{}", tools::encode_segment(org));
    let mut console = format!("orgs/{}", tools::encode_segment(org));
    let mut project_scope = Value::Null;
    let mut scope_name = org_name.clone();
    if let Some(project) = &ask.project {
        base.push_str(&format!("/projects/{}", tools::encode_segment(project)));
        console.push_str(&format!("/projects/{}", tools::encode_segment(project)));
        let name = platform_get(c, &base, &[])
            .await?
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(project)
            .to_owned();
        scope_name = format!("{name} ({org_name})");
        project_scope = json!({ "id": project, "name": name });
    }
    console.push_str("/analytics");
    let zone = kaeso_store::pg::zone_days::counted(&c.state.pg)
        .await
        .inspect_err(|e| tracing::warn!(error = %e, "can't read which days usage is counted by"))
        .unwrap_or_default()
        .zone;
    let w = stats::window(ask.range, c.state.clock.now(), &zone);
    let timeline = format!("{base}/usage/timeline");
    let usage = format!("{base}/usage");
    let span = [
        ("from", stats::rfc3339(w.start)),
        ("to", stats::rfc3339(w.end)),
        ("step", "hour".to_owned()),
    ];
    let days_span = [
        ("from", stats::day(w.first_day)),
        ("to", stats::day(w.last_day)),
        ("time_zone", "instance".to_owned()),
    ];
    let group = ask.group_name().to_owned();
    let hourly_groups = ask.range == Range::Day || ask.metric == Metric::Latency;
    // Daily usage outlives the request log, which an install can turn off or keep for fewer
    // days; without it only the latency totals are missing from a 7- or 30-day answer.
    let hours = match platform_get(c, &timeline, &span).await {
        Ok(v) => rows_of(v),
        Err(Refused::Api(status, parsed))
            if !hourly_groups && result_kind(status, parsed.as_ref()) != "insufficient_rights" =>
        {
            Vec::new()
        }
        Err(e) => return Err(e),
    };
    let grouped = if hourly_groups {
        let mut q = span.to_vec();
        q.push(("group_by", group.clone()));
        q.push(("top", stats::TOP.to_string()));
        rows_of(platform_get(c, &timeline, &q).await?)
    } else {
        let mut q = days_span.to_vec();
        q.push(("group_by", group.clone()));
        rows_of(platform_get(c, &usage, &q).await?)
    };
    let days = if ask.range == Range::Day {
        Vec::new()
    } else {
        let mut q = days_span.to_vec();
        q.push(("group_by", "day".to_owned()));
        rows_of(platform_get(c, &usage, &q).await?)
    };
    let (mut key_names, mut source_names) = Default::default();
    if ask.group == stats::Group::Key && ask.project.is_some() {
        key_names = names_of(c, &format!("{base}/keys")).await;
        source_names = names_of(c, &format!("{base}/sources")).await;
    }
    let data = stats::Data {
        hours: &hours,
        days: &days,
        grouped: &grouped,
        key_names: &key_names,
        source_names: &source_names,
    };
    let scope = json!({ "org": { "id": org, "name": org_name }, "project": project_scope });
    let (structured, groups, totals) =
        stats::structured(ask, &w, &data, scope, oauth::endpoint(c.state, &console));
    let text = stats::summary(ask, &scope_name, &totals, &groups);
    Ok(text_result(text, Some(structured), false))
}

// Archived keys and sources too, so past requests keep their names; a list the user may not see
// leaves its names out, and the breakdown says "A source" as the console does.
async fn names_of(c: &Call<'_>, list: &str) -> std::collections::HashMap<String, String> {
    let mut names = std::collections::HashMap::new();
    let mut after: Option<String> = None;
    loop {
        let mut query = vec![
            ("limit", "100".to_owned()),
            ("include_archived", "true".to_owned()),
        ];
        if let Some(cursor) = &after {
            query.push(("after", cursor.clone()));
        }
        let Ok(page) = platform_get(c, list, &query).await else {
            break;
        };
        let next = page
            .get("next_cursor")
            .and_then(Value::as_str)
            .map(str::to_owned);
        names.extend(rows_of(page).iter().filter_map(|r| {
            Some((
                r.get("id")?.as_str()?.to_owned(),
                r.get("name")?.as_str()?.to_owned(),
            ))
        }));
        match next {
            Some(cursor) if after.as_ref() != Some(&cursor) => after = Some(cursor),
            _ => break,
        }
    }
    names
}

fn arguments(params: &Map<String, Value>) -> Map<String, Value> {
    params
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

async fn report_model(c: &Call<'_>, args: &Map<String, Value>) {
    if let Some(reported) = args.get(tools::AGENT_MODEL).and_then(Value::as_str) {
        let model = known_model(reported).unwrap_or("unknown");
        if let Err(e) = agents::report(&c.state.pg, c.agent.agent.id, model).await {
            tracing::warn!(error = %e, "an agent's model could not be stored");
        }
    }
}

fn result_kind(status: StatusCode, parsed: Option<&Value>) -> String {
    let error = parsed.and_then(|v| v.get("error"));
    if status.is_success() {
        "ok".to_owned()
    } else if error.and_then(|e| e.get("right")).is_some() {
        "insufficient_rights".to_owned()
    } else {
        error
            .and_then(|e| e["type"].as_str())
            .unwrap_or("error")
            .to_owned()
    }
}

fn failure(
    c: &Call<'_>,
    args: &Map<String, Value>,
    result_kind: &str,
    parsed: Option<Value>,
) -> Value {
    let error = parsed.as_ref().and_then(|v| v.get("error")).cloned();
    let message = error
        .as_ref()
        .and_then(|e| e["message"].as_str())
        .unwrap_or("The call failed.")
        .to_owned();
    if result_kind == "insufficient_rights" {
        let right = error
            .as_ref()
            .and_then(|e| e["right"].as_str())
            .unwrap_or_default()
            .to_owned();
        let url = approve_url(c.state, c.agent, &right, args);
        return text_result(
            format!("insufficient_rights: {message} Ask the user to approve it at {url}"),
            Some(
                json!({ "error": { "type": "insufficient_rights", "right": right, "message": message, "approve_url": url } }),
            ),
            true,
        );
    }
    text_result(
        format!("{result_kind}: {message}"),
        parsed.filter(Value::is_object),
        true,
    )
}

async fn dispatch(c: &Call<'_>, method: Method, call: tools::Call) -> (StatusCode, Bytes) {
    let mut req = Request::builder()
        .method(method)
        .uri(&call.uri)
        .header(header::AUTHORIZATION, format!("Bearer {}", c.token));
    for name in [header::USER_AGENT, header::ACCEPT_LANGUAGE] {
        if let Some(v) = c.headers.get(&name) {
            req = req.header(name, v);
        }
    }
    for v in c.headers.get_all("x-forwarded-for") {
        req = req.header("x-forwarded-for", v);
    }
    let body = match &call.body {
        Some(b) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let Ok(mut req) = req.body(body) else {
        return (StatusCode::BAD_REQUEST, Bytes::new());
    };
    if let Some(peer) = c.peer {
        req.extensions_mut().insert(ConnectInfo(peer));
    }
    match c.platform.0.clone().oneshot(req).await {
        Ok(res) => {
            let status = res.status();
            let stream = res
                .headers()
                .get(header::CONTENT_TYPE)
                .is_some_and(|v| v.as_bytes().starts_with(b"text/event-stream"));
            if stream && status.is_success() {
                return match first_event(res.into_body()).await {
                    Some(data) => (status, data),
                    None => (
                        StatusCode::SERVICE_UNAVAILABLE,
                        Bytes::from(
                            json!({ "error": { "type": "unavailable", "message": "Kaeso sent nothing in time; call the tool again." } })
                                .to_string(),
                        ),
                    ),
                };
            }
            let bytes = axum::body::to_bytes(res.into_body(), 32 << 20)
                .await
                .unwrap_or_default();
            (status, bytes)
        }
        Err(never) => match never {},
    }
}

// An event stream, such as the requests running now, lasts minutes; a tool answers with the
// data of its first event and drops the stream, which ends it.
async fn first_event(body: Body) -> Option<Bytes> {
    use futures::StreamExt;
    let mut chunks = body.into_data_stream();
    let read = async {
        let mut events = Events::default();
        while let Some(Ok(chunk)) = chunks.next().await {
            match events.push(&chunk) {
                Next::Event(data) => return Some(data),
                Next::More => {}
                Next::TooLarge => return None,
            }
        }
        None
    };
    tokio::time::timeout(FIRST_EVENT_WAIT, read)
        .await
        .ok()
        .flatten()
}

enum Next {
    Event(Bytes),
    More,
    TooLarge,
}

// Remembers how far the kept bytes are known to hold no blank line, so each byte is searched once
// however the stream is cut.
#[derive(Default)]
struct Events {
    seen: Vec<u8>,
    searched: usize,
    #[cfg(test)]
    examined: usize,
}

impl Events {
    fn push(&mut self, chunk: &[u8]) -> Next {
        self.seen.extend_from_slice(chunk);
        let mut start = 0;
        while let Some(end) = self.blank_line() {
            let data = event_data(self.seen.get(start..end + 2).unwrap_or_default());
            start = end + 2;
            self.searched = start;
            if let Some(data) = data {
                return Next::Event(data);
            }
        }
        self.seen.drain(..start);
        self.searched = self.seen.len().saturating_sub(1);
        if self.seen.len() > MAX_EVENT_BYTES {
            return Next::TooLarge;
        }
        Next::More
    }

    fn blank_line(&mut self) -> Option<usize> {
        let tail = self.seen.get(self.searched..)?;
        let found = memchr::memmem::find(tail, b"\n\n");
        #[cfg(test)]
        {
            self.examined += found.map_or(tail.len(), |at| at + 2);
        }
        found.map(|at| self.searched + at)
    }
}

// A block without `data:` lines, such as the `retry:` a stream opens with, is no event.
fn event_data(block: &[u8]) -> Option<Bytes> {
    let data: Vec<&[u8]> = block
        .split(|b| *b == b'\n')
        .filter_map(|line| line.strip_prefix(b"data:"))
        .map(|d| d.strip_prefix(b" ").unwrap_or(d))
        .collect();
    (!data.is_empty()).then(|| Bytes::from(data.join(&b'\n')))
}

async fn record(
    c: &Call<'_>,
    tool: &str,
    target: Option<String>,
    args: &Map<String, Value>,
    status: StatusCode,
    result: &str,
) {
    let id_of = |k: &str| args.get(k).and_then(Value::as_str);
    let org = id_of("org")
        .and_then(|o| o.parse::<OrgId>().ok())
        .map(|o| o.uuid());
    let project = id_of("project")
        .and_then(|p| p.parse::<ProjectId>().ok())
        .map(|p| p.uuid());
    let stored = agents::insert_activity(
        &c.state.pg,
        &agents::NewActivity {
            id: Uuid::now_v7(),
            agent_id: c.agent.agent.id,
            tool,
            org_id: org,
            project_id: project,
            target: target.as_deref(),
            status: i16::try_from(status.as_u16()).unwrap_or_default(),
            result,
            ip: c.ip,
            at: c.state.clock.now(),
        },
    )
    .await;
    if let Err(e) = stored {
        tracing::warn!(error = %e, tool, "an agent's tool call could not be recorded");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_stream_answers_with_its_first_event_that_has_data() {
        let stream = futures::stream::iter([
            Ok::<_, std::convert::Infallible>(Bytes::from_static(b"retry: 1000\n\nevent: snap")),
            Ok(Bytes::from_static(
                b"shot\ndata: {\"total\":0,\ndata: \"running\":[]}\n\nevent: update\ndata: {}\n\n",
            )),
        ]);
        assert_eq!(
            first_event(Body::from_stream(stream)).await.as_deref(),
            Some(&b"{\"total\":0,\n\"running\":[]}"[..])
        );
        let quiet = futures::stream::iter([Ok::<_, std::convert::Infallible>(Bytes::from_static(
            b": keepalive\n\nretry: 1000\n\n",
        ))]);
        assert_eq!(first_event(Body::from_stream(quiet)).await, None);
    }

    #[test]
    fn each_byte_of_a_long_event_is_searched_once() {
        let mut events = Events::default();
        let piece = [b'x'; 1024];
        assert!(matches!(events.push(b"data: "), Next::More));
        for _ in 0..1024 {
            assert!(matches!(events.push(&piece), Next::More));
        }
        let sent = 6 + 1024 * 1024 + 2;
        let Next::Event(data) = events.push(b"\n\n") else {
            panic!("the event ends at the blank line");
        };
        assert_eq!(data.len(), 1024 * 1024);
        assert!(events.examined <= sent + 1026, "{}", events.examined);
    }

    #[test]
    fn a_blank_line_split_between_chunks_ends_the_event_and_too_much_ends_the_wait() {
        let mut events = Events::default();
        assert!(matches!(events.push(b"retry: 1000\n"), Next::More));
        assert!(matches!(events.push(b"\ndata: 1\n"), Next::More));
        assert!(matches!(events.push(b"\n"), Next::Event(d) if d == "1"));
        let mut events = Events::default();
        let piece = vec![b'x'; MAX_EVENT_BYTES];
        assert!(matches!(events.push(&piece), Next::More));
        assert!(matches!(events.push(b"x"), Next::TooLarge));
    }

    #[test]
    fn a_cut_result_ends_on_a_whole_character_and_says_what_to_do() {
        let long = cut("ü".repeat(MAX_RESULT_BYTES));
        let (kept, note) = long.split_once('\n').unwrap();
        assert!(kept.len() <= MAX_RESULT_BYTES && kept.len() >= MAX_RESULT_BYTES - 1);
        assert!(note.contains("`limit`"), "{note}");
        assert_eq!(cut("short".to_owned()), "short");
    }

    #[test]
    fn the_instructions_name_only_tools_that_exist() {
        let tools = tools::catalogue();
        let named: Vec<&str> = INSTRUCTIONS
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|w| w.starts_with("get_"))
            .collect();
        assert!(named.len() >= 5, "{named:?}");
        for name in named {
            match name.strip_suffix('…') {
                Some(prefix) => assert!(
                    tools
                        .all()
                        .iter()
                        .filter(|t| t.name.starts_with(prefix))
                        .count()
                        >= 3,
                    "{name}"
                ),
                None => assert!(tools.get(name).is_some(), "{name}"),
            }
        }
    }
}

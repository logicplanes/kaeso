use std::time::Duration;

use kaeso_mcp::{RpcError, apps, code, names};
use kaeso_upstream::UpstreamError;
use kaeso_upstream::mcp::{Client, Limits, McpError, SecretHeader};
use serde_json::{Map, Value, json};
use url::Url;

use super::auth::Caller;
use super::call::{connection_failure, handshake, handshake_key, owner, upstream_failure};
use super::snapshot::{PortalServer, PortalSnapshot};
use crate::services::mcp_connections::{self, Credential};
use crate::state::AppState;
use crate::telemetry::Said;

// A list asks every server at once and leaves out one that is slow, so one server can't hold up
// the others' prompts and resources.
const LIST_WAIT: Duration = Duration::from_secs(10);
// Each server's list is read up to this many pages.
const MAX_PAGES: usize = 5;

// A server's prompts and resources are the caller's when it may call one of the server's offered
// tools: the same switches and tool access that decide its tools.
pub(super) fn usable<'a>(
    snapshot: &'a PortalSnapshot,
    caller: &'a Caller,
) -> impl Iterator<Item = &'a PortalServer> {
    snapshot
        .servers
        .iter()
        .enumerate()
        .filter_map(move |(i, s)| {
            snapshot
                .offered()
                .any(|t| t.server == i && super::allowed(snapshot, caller, t.id))
                .then_some(s)
        })
}

// A resource's URI gets its server's handle after the scheme, as an MCP Apps view's does
// (`ui://x/…`), so two servers' `file:///notes.md` stay apart: `file://x//notes.md`.
pub(crate) fn exposed_uri(handle: &str, uri: &str) -> Option<String> {
    let (scheme, rest) = uri.split_once(':')?;
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return None;
    }
    Some(match rest.strip_prefix("//") {
        Some(after) => format!("{scheme}://{handle}/{after}"),
        None => format!("{scheme}:{handle}/{rest}"),
    })
}

pub(crate) fn upstream_uri(exposed: &str) -> Option<(&str, String)> {
    let (scheme, rest) = exposed.split_once(':')?;
    match rest.strip_prefix("//") {
        Some(after) => {
            let (handle, tail) = after.split_once('/')?;
            Some((handle, format!("{scheme}://{tail}")))
        }
        None => {
            let (handle, tail) = rest.split_once('/')?;
            Some((handle, format!("{scheme}:{tail}")))
        }
    }
}

pub(super) enum Asked {
    Answer(Value),
    NotOffered,
}

// One request to a server, as the caller: the server's shared sign-in, or the caller's own for a
// server where each person connects. `feature` is the capability the server must declare.
pub(super) async fn ask(
    state: &AppState,
    caller: &Caller,
    server: &PortalServer,
    feature: &str,
    method: &str,
    params: Value,
    wait: Duration,
) -> Result<Asked, RpcError> {
    let failed = |m: String| RpcError::new(code::INTERNAL_ERROR, m);
    let owner = owner(server, caller);
    let credential = mcp_connections::cached(state, server.id, owner)
        .await
        .map_err(|e| failed(connection_failure(server, &e).1))?;
    let url = Url::parse(&server.url).map_err(|_| {
        failed(format!(
            "{}'s address isn't a URL; an admin checks it under MCP servers.",
            server.name
        ))
    })?;
    let limit = state.config.mcp_portal.response_limit.as_usize();
    let upstream = Client {
        upstream: &state.mcp,
        url: &url,
        secret: credential.as_ref().map(|c: &Credential| SecretHeader {
            name: &c.header,
            value: &c.value,
        }),
        limits: Limits {
            first_byte: wait,
            idle: wait,
            max_body: limit,
        },
    };
    let key = handshake_key(server.id, owner);
    let answer = tokio::time::timeout(wait, async {
        let mut retried = false;
        loop {
            let hs = handshake(state, &upstream, &key).await?;
            let offered = hs
                .capabilities
                .as_ref()
                .is_some_and(|c| c.get(feature).is_some());
            if !offered {
                return Ok(None);
            }
            match upstream
                .request(&hs, method, Some(params.clone()), "kaeso-portal")
                .await
            {
                Err(McpError::SessionGone) if !retried => {
                    retried = true;
                    state.caches.mcp_handshakes.invalidate(&key).await;
                }
                other => return other.map(Some),
            }
        }
    })
    .await
    .unwrap_or(Err(McpError::Transport(UpstreamError::Timeout("portal"))));
    match answer {
        Ok(None) => Ok(Asked::NotOffered),
        Ok(Some(bytes)) => serde_json::from_slice(&bytes)
            .map(Asked::Answer)
            .map_err(|_| {
                failed(format!(
                    "{} answered with something that isn't MCP; try again later.",
                    server.name
                ))
            }),
        Err(McpError::Rpc { code, message }) => Err(RpcError::new(code, message)),
        Err(e) => {
            if matches!(e, McpError::Unauthorized { .. }) {
                state.caches.mcp_handshakes.invalidate(&key).await;
            }
            Err(failed(upstream_failure(server, &e, wait, limit).1))
        }
    }
}

// Every page of one list from one server, up to `MAX_PAGES`; a server that fails or is slow adds
// nothing, and the gateway's log says why.
async fn pages(
    state: &AppState,
    caller: &Caller,
    server: &PortalServer,
    feature: &str,
    method: &str,
    field: &str,
) -> Vec<Value> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let params = match &cursor {
            Some(c) => json!({ "cursor": c }),
            None => json!({}),
        };
        let page = match ask(state, caller, server, feature, method, params, LIST_WAIT).await {
            Ok(Asked::Answer(v)) => v,
            Ok(Asked::NotOffered) => break,
            Err(e) => {
                tracing::info!(server = %server.id, method, error = %Said(&e.message), "an MCP server's list was left out of its portal");
                break;
            }
        };
        if let Some(items) = page.get(field).and_then(Value::as_array) {
            out.extend(items.iter().cloned());
        }
        match page.get("nextCursor").and_then(Value::as_str) {
            Some(next) if cursor.as_deref() != Some(next) => cursor = Some(next.to_owned()),
            _ => break,
        }
    }
    out
}

async fn gathered<F>(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
    feature: &str,
    method: &str,
    field: &str,
    shown: F,
) -> Vec<Value>
where
    F: Fn(&PortalServer, Value) -> Option<Value>,
{
    let servers: Vec<&PortalServer> = usable(snapshot, caller).collect();
    let lists = futures::future::join_all(
        servers
            .iter()
            .map(|s| pages(state, caller, s, feature, method, field)),
    )
    .await;
    servers
        .iter()
        .zip(lists)
        .flat_map(|(server, items)| items.into_iter().filter_map(|item| shown(server, item)))
        .collect()
}

fn renamed(mut item: Value, key: &str, to: String) -> Value {
    if let Some(o) = item.as_object_mut() {
        o.insert(key.to_owned(), Value::String(to));
    }
    item
}

pub(super) async fn prompts(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
) -> Vec<Value> {
    gathered(
        state,
        caller,
        snapshot,
        "prompts",
        "prompts/list",
        "prompts",
        |server, p| {
            let name = p.get("name")?.as_str()?;
            let exposed = names::exposed(&server.handle, name);
            Some(renamed(p, "name", exposed))
        },
    )
    .await
}

// MCP Apps views go only through the views of the tools the caller may call, so a server's
// `ui://` resources never pass here; a view of a hidden tool stays unknown.
fn view(uri: &str) -> bool {
    uri.starts_with(apps::SCHEME)
}

pub(super) async fn resources(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
) -> Vec<Value> {
    gathered(
        state,
        caller,
        snapshot,
        "resources",
        "resources/list",
        "resources",
        |server, r| {
            let uri = r.get("uri")?.as_str()?;
            let shown = exposed_uri(&server.handle, uri).filter(|_| !view(uri))?;
            Some(renamed(r, "uri", shown))
        },
    )
    .await
}

pub(super) async fn templates(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
) -> Vec<Value> {
    gathered(
        state,
        caller,
        snapshot,
        "resources",
        "resources/templates/list",
        "resourceTemplates",
        |server, t| {
            let template = t.get("uriTemplate")?.as_str()?;
            let shown = exposed_uri(&server.handle, template).filter(|_| !view(template))?;
            Some(renamed(t, "uriTemplate", shown))
        },
    )
    .await
}

// A prompt's name starts with its server's handle as a tool's does; a long one is cut and hashed,
// so the server's own list says which prompt the name stands for.
pub(super) async fn prompt(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
    name: &str,
    arguments: Option<&Value>,
) -> Option<Result<Value, RpcError>> {
    let server = usable(snapshot, caller).find(|s| {
        let one = names::exposed(&s.handle, "a");
        let prefix = one.strip_suffix('a').unwrap_or(&one);
        name.starts_with(prefix) && name.len() > prefix.len()
    })?;
    let listed = pages(state, caller, server, "prompts", "prompts/list", "prompts").await;
    let upstream = listed.iter().find_map(|p| {
        let own = p.get("name")?.as_str()?;
        (names::exposed(&server.handle, own) == name).then(|| own.to_owned())
    })?;
    let mut params = Map::new();
    params.insert("name".to_owned(), json!(upstream));
    if let Some(a) = arguments {
        params.insert("arguments".to_owned(), a.clone());
    }
    let wait = state.config.mcp_portal.call_timeout;
    Some(
        match ask(
            state,
            caller,
            server,
            "prompts",
            "prompts/get",
            Value::Object(params),
            wait,
        )
        .await
        {
            Ok(Asked::Answer(v)) => Ok(v),
            Ok(Asked::NotOffered) => return None,
            Err(e) => Err(e),
        },
    )
}

// The server reads its own URI; every `uri` in its answer goes back under the portal's name.
pub(super) async fn read(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
    exposed: &str,
) -> Option<Result<Value, RpcError>> {
    if view(exposed) {
        return None;
    }
    let (handle, uri) = upstream_uri(exposed)?;
    let server = usable(snapshot, caller).find(|s| s.handle == handle)?;
    let wait = state.config.mcp_portal.call_timeout;
    let answer = match ask(
        state,
        caller,
        server,
        "resources",
        "resources/read",
        json!({ "uri": uri }),
        wait,
    )
    .await
    {
        Ok(Asked::Answer(v)) => v,
        Ok(Asked::NotOffered) => return None,
        Err(e) => return Some(Err(e)),
    };
    let mut answer = answer;
    if let Some(items) = answer.get_mut("contents").and_then(Value::as_array_mut) {
        for item in items {
            let shown = item
                .get("uri")
                .and_then(Value::as_str)
                .and_then(|u| exposed_uri(&server.handle, u));
            if let (Some(o), Some(shown)) = (item.as_object_mut(), shown) {
                o.insert("uri".to_owned(), Value::String(shown));
            }
        }
    }
    Some(Ok(answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resource_uri_takes_its_servers_handle_after_the_scheme_and_back() {
        for (uri, shown) in [
            ("file:///notes/today.md", "file://x//notes/today.md"),
            ("notes://topics/rust", "notes://x/topics/rust"),
            ("ui://views/stats", "ui://x/views/stats"),
            ("urn:isbn:0451450523", "urn:x/isbn:0451450523"),
            ("mailto:/a", "mailto:x//a"),
            ("notes://topics/{topic}", "notes://x/topics/{topic}"),
        ] {
            assert_eq!(exposed_uri("x", uri).as_deref(), Some(shown), "{uri}");
            assert_eq!(upstream_uri(shown), Some(("x", uri.to_owned())), "{shown}");
        }
        assert_eq!(exposed_uri("x", "no scheme"), None);
        assert_eq!(exposed_uri("x", ":nothing"), None);
        assert_eq!(upstream_uri("file:"), None);
    }
}

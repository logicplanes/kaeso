use std::borrow::Cow;
use std::collections::BTreeMap;

use axum::http::header::USER_AGENT;
use axum::http::{HeaderMap, HeaderName};
use serde::{Deserialize, Serialize};

/// The session, prompt and agent a client app says a request belongs to, such as the ones Claude
/// Code sends in its `x-claude-code-*` headers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClientSession {
    pub session: String,
    pub prompt: Option<String>,
    /// Absent for the session's main agent.
    pub agent: Option<String>,
    /// Absent unless the agent was started by another one.
    pub parent_agent: Option<String>,
    /// Such as `Explore` or `general-purpose`.
    pub agent_type: Option<String>,
    /// Such as `main`, `subagent`, `workflow`, `compaction` or `auxiliary`.
    pub request_class: Option<String>,
}

/// The headers a client sends them in, one row per client.
struct Headers {
    session: HeaderName,
    prompt: HeaderName,
    agent: HeaderName,
    parent_agent: HeaderName,
    agent_type: HeaderName,
    request_class: HeaderName,
}

// Every request reads these, so their names are built once rather than parsed per lookup.
static CLIENTS: [Headers; 2] = [
    // https://code.claude.com/docs/en/llm-gateway-protocol#request-headers
    Headers {
        session: HeaderName::from_static("x-claude-code-session-id"),
        prompt: HeaderName::from_static("x-claude-code-prompt-id"),
        agent: HeaderName::from_static("x-claude-code-agent-id"),
        parent_agent: HeaderName::from_static("x-claude-code-parent-agent-id"),
        agent_type: HeaderName::from_static("x-claude-code-agent-type"),
        request_class: HeaderName::from_static("x-claude-code-request-class"),
    },
    Headers {
        session: HeaderName::from_static("kaeso-session-id"),
        prompt: HeaderName::from_static("kaeso-prompt-id"),
        agent: HeaderName::from_static("kaeso-agent-id"),
        parent_agent: HeaderName::from_static("kaeso-parent-agent-id"),
        agent_type: HeaderName::from_static("kaeso-agent-type"),
        request_class: HeaderName::from_static("kaeso-request-class"),
    },
];
static OPENCODE_SESSION: HeaderName = HeaderName::from_static("x-opencode-session-id");
static OPENCODE_PARENT: HeaderName = HeaderName::from_static("x-opencode-parent-session-id");
static CODEX_SESSION: HeaderName = HeaderName::from_static("session-id");
static CODEX_THREAD: HeaderName = HeaderName::from_static("thread-id");
static CODEX_PARENT_THREAD: HeaderName = HeaderName::from_static("x-codex-parent-thread-id");
static CODEX_TURN: HeaderName = HeaderName::from_static("x-codex-turn-metadata");
static REPOSITORY: HeaderName = HeaderName::from_static("kaeso-repository");
static BRANCH: HeaderName = HeaderName::from_static("kaeso-branch");

fn header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

// A repository's folder or a branch can be named in any language; the tools send UTF-8.
fn text_header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| std::str::from_utf8(v.as_bytes()).ok())
}

const MAX_ID: usize = 128;
const MAX_NAME: usize = 64;
const MAX_CLASS: usize = 32;
// Codex's turn metadata can list its workspaces; a larger header isn't read.
const MAX_CODEX_METADATA: usize = 16 * 1024;

#[derive(Deserialize)]
struct CodexTurn<'a> {
    turn_id: Option<String>,
    root_turn_id: Option<String>,
    agent_name: Option<String>,
    request_kind: Option<String>,
    // Parsed with the rest, borrowed: a second pass when Kaeso's header names no repository
    // costs more than reading them with every Codex request.
    #[serde(borrow)]
    workspaces: Option<BTreeMap<Cow<'a, str>, CodexWorkspace<'a>>>,
}

// Codex lists one workspace, its repository's root, by its local path, which is never kept.
#[derive(Deserialize)]
struct CodexWorkspace<'a> {
    #[serde(borrow)]
    associated_remote_urls: Option<BTreeMap<Cow<'a, str>, Cow<'a, str>>>,
}

/// The repository and branch a coding tool says it works in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Workspace {
    /// Host and path, such as `git.example.com/acme/shop`, or a local repository's folder name.
    pub repository: Option<String>,
    pub branch: Option<String>,
}

/// What a request's headers say about the client app's session and workspace.
pub fn from_headers(headers: &HeaderMap) -> (Option<ClientSession>, Option<Workspace>) {
    let codex = codex_turn(headers);
    let session = ClientSession::named(headers).or_else(|| {
        codex
            .as_ref()
            .and_then(|(session, turn)| ClientSession::codex(headers, session, turn.as_ref()))
    });
    let get = |name: &HeaderName| text_header(headers, name);
    let workspace = Workspace {
        repository: get(&REPOSITORY).and_then(repository_name).or_else(|| {
            codex
                .as_ref()
                .and_then(|(_, turn)| turn.as_ref()?.workspaces.as_ref())
                .and_then(codex_repository)
        }),
        branch: get(&BRANCH).and_then(branch_name),
    };
    let workspace = (workspace != Workspace::default()).then_some(workspace);
    (session, workspace)
}

// `session-id` is a common name, so it counts only from Codex's own user agent.
fn codex_turn(headers: &HeaderMap) -> Option<(&str, Option<CodexTurn<'_>>)> {
    let get = |name: &HeaderName| header(headers, name);
    codex_user_agent(headers)?;
    let session = get(&CODEX_SESSION)?;
    let turn = get(&CODEX_TURN)
        .filter(|m| m.len() <= MAX_CODEX_METADATA)
        .and_then(|m| serde_json::from_str::<CodexTurn>(m).ok());
    Some((session, turn))
}

// `origin` comes first, then any remote, then the folder's name.
fn codex_repository(workspaces: &BTreeMap<Cow<'_, str>, CodexWorkspace<'_>>) -> Option<String> {
    let (path, workspace) = workspaces.iter().next()?;
    let remotes = workspace.associated_remote_urls.as_ref();
    remotes
        .and_then(|r| r.get("origin").or_else(|| r.values().next()))
        .and_then(|url| repository_name(url))
        .or_else(|| repository_name(path))
}

const MAX_REPOSITORY: usize = 200;
const MAX_BRANCH: usize = 200;

/// A repository as Kaeso keeps it: host and path of a remote's address without its scheme,
/// credentials, port, query or `.git`, or only the last folder of a local path.
pub fn repository_name(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.chars().any(unprintable) {
        return None;
    }
    let raw = raw.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = if let Some((scheme, rest)) = raw.split_once("://") {
        if scheme.eq_ignore_ascii_case("file") {
            return folder(rest);
        }
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        (host_of(authority)?, path)
    } else if let Some(path) = strip_prefix_ignoring_case(raw, "file:") {
        return folder(path);
    } else if let Some((authority, path)) = scp_like(raw) {
        (host_of(authority)?, path)
    } else if is_local(raw) {
        return folder(raw);
    } else {
        ("", raw)
    };
    let path = path.trim_matches('/');
    let path = path
        .strip_suffix(".git")
        .unwrap_or(path)
        .trim_end_matches('/');
    // Credentials end where the host begins; an `@` anywhere else may be a token.
    if path.contains('@')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let name = if host.is_empty() {
        path.to_owned()
    } else {
        format!("{host}/{path}")
    };
    (name.chars().count() <= MAX_REPOSITORY).then_some(name)
}

/// Whether a repository could have been kept, so a filter by one can match.
pub fn valid_repository(value: &str) -> bool {
    repository_name(value).is_some_and(|v| v == value)
}

/// A branch as Kaeso keeps it, without `refs/heads/`. Git refuses `:` in a branch's name, which
/// the breakdown by branch uses to join it to its repository.
pub fn branch_name(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let raw = raw.strip_prefix("refs/heads/").unwrap_or(raw);
    ((1..=MAX_BRANCH).contains(&raw.chars().count())
        && !raw.chars().any(|c| c == ':' || unprintable(c)))
    .then(|| raw.to_owned())
}

/// Whether a branch could have been kept.
pub fn valid_branch(value: &str) -> bool {
    branch_name(value).is_some_and(|v| v == value)
}

// Control characters, and format characters that reorder or hide text, such as U+202E.
fn unprintable(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}')
}

fn strip_prefix_ignoring_case<'a>(raw: &'a str, prefix: &str) -> Option<&'a str> {
    let head = raw.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| raw.get(prefix.len()..))
        .flatten()
}

// The host of `user:password@host:port`, an IPv6 address in its brackets.
fn host_of(authority: &str) -> Option<&str> {
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = if host.starts_with('[') {
        let end = host.find(']')?;
        host.get(..=end)?
    } else {
        host.split(':').next().unwrap_or_default()
    };
    (!host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._[]:".contains(c)))
    .then_some(host)
}

// `git@host:owner/repo.git`: `[user@]host`, a colon, then the path. One letter before the colon
// is a Windows drive.
fn scp_like(raw: &str) -> Option<(&str, &str)> {
    let (authority, path) = raw.split_once(':')?;
    let host = authority.rsplit('@').next().unwrap_or_default();
    (host.len() > 1
        && !host.starts_with('[')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
        && !authority.contains(['/', '\\'])
        && !path.starts_with('\\'))
    .then_some((authority, path))
}

fn is_local(raw: &str) -> bool {
    raw.starts_with(['/', '\\', '~', '.']) || raw.as_bytes().get(1) == Some(&b':')
}

fn folder(path: &str) -> Option<String> {
    let last = path.rsplit(['/', '\\']).find(|p| !p.is_empty())?;
    let last = last.strip_suffix(".git").unwrap_or(last);
    (!last.is_empty() && last != "." && last != ".." && last.chars().count() <= MAX_REPOSITORY)
        .then(|| last.to_owned())
}

impl ClientSession {
    #[cfg(test)]
    pub fn from_headers(headers: &HeaderMap) -> Option<ClientSession> {
        from_headers(headers).0
    }

    fn named(headers: &HeaderMap) -> Option<ClientSession> {
        let get = |name: &HeaderName| header(headers, name);
        CLIENTS
            .iter()
            .find_map(|h| {
                ClientSession::new(
                    get(&h.session)?,
                    get(&h.prompt),
                    get(&h.agent),
                    get(&h.parent_agent),
                    get(&h.agent_type),
                    get(&h.request_class),
                )
            })
            .or_else(|| Self::opencode(headers))
    }

    // OpenCode 1 and 2 send their session's id with every request, and a subagent's session
    // also the session that started it; that one is the session, the subagent its agent.
    fn opencode(headers: &HeaderMap) -> Option<ClientSession> {
        let get = |name: &HeaderName| header(headers, name);
        let own = get(&OPENCODE_SESSION)?;
        get(&OPENCODE_PARENT)
            .filter(|parent| parent.trim() != own.trim())
            .and_then(|parent| {
                ClientSession::new(parent, None, Some(own), None, None, Some("subagent"))
            })
            .or_else(|| ClientSession::new(own, None, None, None, None, None))
    }

    // Codex sends its session in `session-id`, the thread of the agent that asks in
    // `thread-id`, the thread that started it in `x-codex-parent-thread-id`, and in the JSON of
    // `x-codex-turn-metadata` the user's turn (`root_turn_id` for a subagent's), the agent's path
    // under `/root` and the kind of request (openai/codex `codex-rs/core/src/turn_metadata.rs`).
    fn codex(
        headers: &HeaderMap,
        session: &str,
        turn: Option<&CodexTurn>,
    ) -> Option<ClientSession> {
        let get = |name: &HeaderName| header(headers, name);
        let agent = get(&CODEX_THREAD).filter(|thread| thread.trim() != session.trim());
        let (prompt, agent_type, kind) = match turn {
            Some(t) => (
                t.root_turn_id.as_deref().or(t.turn_id.as_deref()),
                t.agent_name
                    .as_deref()
                    .map(|n| n.strip_prefix("/root/").unwrap_or(n))
                    .filter(|n| *n != "/root"),
                t.request_kind.as_deref(),
            ),
            None => (None, None, None),
        };
        let class = match kind {
            Some("turn") if agent.is_some() => Some("subagent"),
            Some("turn") => Some("main"),
            other => other,
        };
        ClientSession::new(
            session,
            prompt,
            agent,
            get(&CODEX_PARENT_THREAD).filter(|parent| parent.trim() != session.trim()),
            agent_type,
            class,
        )
    }

    /// A client session from the values a client reported, without those that aren't valid;
    /// `None` without a valid session id.
    pub fn new(
        session: &str,
        prompt: Option<&str>,
        agent: Option<&str>,
        parent_agent: Option<&str>,
        agent_type: Option<&str>,
        request_class: Option<&str>,
    ) -> Option<ClientSession> {
        Some(ClientSession {
            session: id(session)?,
            prompt: prompt.and_then(id),
            agent: agent.and_then(id),
            parent_agent: parent_agent.and_then(id),
            agent_type: agent_type.and_then(|t| text(t, MAX_NAME)),
            request_class: request_class.and_then(class),
        })
    }
}

// Each of Codex's apps puts its own name first, as in `codex_cli_rs/0.179.0 (Mac OS 26.1.0; arm64)`,
// `codex-tui/0.180.0 (…)`, `codex_exec/0.178.0 (…)` or `Codex Desktop/0.180.0-alpha.5 (…)`.
fn codex_user_agent(headers: &HeaderMap) -> Option<&str> {
    header(headers, &USER_AGENT).filter(|ua| {
        ["codex_", "codex-tui/", "Codex "]
            .iter()
            .any(|name| ua.starts_with(name))
    })
}

/// The `session-id` Codex sends, by which its provider finds the conversation's cached input.
pub(super) fn codex_session(headers: &HeaderMap) -> Option<String> {
    codex_user_agent(headers)?;
    header(headers, &CODEX_SESSION).and_then(id)
}

// Codex shows a gateway's own refusal from 0.178 on (openai/codex#66999); earlier ones read the
// same error as a ChatGPT plan's limit.
const CODEX_SHOWS_GATEWAY_REFUSALS: (u64, u64) = (0, 178);

pub fn error_reader(headers: &HeaderMap) -> kaeso_codecs::ErrorReader {
    let version = codex_user_agent(headers)
        .and_then(|ua| ua.split_once('/'))
        .and_then(|(_, rest)| {
            let mut parts = rest
                .split(|c: char| !c.is_ascii_digit())
                .map(str::parse::<u64>);
            Some((parts.next()?.ok()?, parts.next()?.ok()?))
        });
    match version {
        Some(v) if v >= CODEX_SHOWS_GATEWAY_REFUSALS => kaeso_codecs::ErrorReader::Codex,
        _ => kaeso_codecs::ErrorReader::App,
    }
}

/// Ids are opaque: Claude Code sends random UUIDs, and a teammate agent's id is built from its
/// name, so any printable ASCII up to the limit is kept as sent.
fn id(value: &str) -> Option<String> {
    text(value, MAX_ID)
}

/// Whether a session, prompt or agent id could have been kept, so a filter by one can match.
pub fn valid_id(value: &str) -> bool {
    id(value).is_some_and(|v| v == value)
}

/// Whether a request class could have been kept.
pub fn valid_class(value: &str) -> bool {
    class(value).is_some_and(|v| v == value)
}

fn text(value: &str, max: usize) -> Option<String> {
    let value = value.trim();
    ((1..=max).contains(&value.len()) && value.bytes().all(|b| (0x20..=0x7e).contains(&b)))
        .then(|| value.to_owned())
}

fn class(value: &str) -> Option<String> {
    let value = value.trim();
    ((1..=MAX_CLASS).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')))
    .then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(&'static str, &[u8])]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (name, value) in pairs {
            h.insert(*name, HeaderValue::from_bytes(value).unwrap());
        }
        h
    }

    #[test]
    fn codex_from_0_178_reads_errors_its_own_way_and_everyone_else_as_apps() {
        use kaeso_codecs::ErrorReader;
        let ua = "codex_cli_rs/0.179.0 (Mac OS 26.1.0; arm64) Ghostty/1.2.3";
        for codex in [
            headers(&[
                ("originator", b"codex_exec"),
                ("user-agent", b"codex_exec/0.178.0 (Debian 13.0.0; x86_64)"),
            ]),
            headers(&[("user-agent", ua.as_bytes())]),
            headers(&[("user-agent", b"codex_desktop/1.2.0")]),
            headers(&[("user-agent", CODEX_TUI_UA)]),
            headers(&[("user-agent", CODEX_DESKTOP_UA)]),
        ] {
            assert_eq!(error_reader(&codex), ErrorReader::Codex);
        }
        for app in [
            headers(&[]),
            headers(&[
                ("originator", b"codex_exec"),
                ("user-agent", b"codex_exec/0.177.2 (Debian 13.0.0; x86_64)"),
            ]),
            headers(&[("originator", b"codex_exec")]),
            headers(&[("user-agent", b"codex-tui/0.177.2 (Debian 13.0.0; x86_64)")]),
            headers(&[(
                "user-agent",
                b"Codex Desktop/0.177.0-alpha.2 (Mac OS 26.1.0; arm64)",
            )]),
            headers(&[("user-agent", b"codex-proxy/1.0")]),
            headers(&[("user-agent", b"CodexBar/3.1")]),
            headers(&[("user-agent", b"claude-cli/2.1.353 (external, cli)")]),
            headers(&[("user-agent", b"OpenAI/Python 2.8.1")]),
            headers(&[("originator", b"\xff\xfe")]),
        ] {
            assert_eq!(error_reader(&app), ErrorReader::App);
        }
    }

    const SESSION: &str = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1";

    #[test]
    fn a_main_agent_turn_names_its_session_prompt_and_class() {
        let h = headers(&[
            ("x-claude-code-session-id", SESSION.as_bytes()),
            (
                "x-claude-code-prompt-id",
                b"0d6a9f6e-5b7f-4a0e-9a3c-6f1e2b8d4c21",
            ),
            ("x-claude-code-request-class", b"main"),
        ]);
        assert_eq!(
            ClientSession::from_headers(&h),
            Some(ClientSession {
                session: SESSION.to_owned(),
                prompt: Some("0d6a9f6e-5b7f-4a0e-9a3c-6f1e2b8d4c21".to_owned()),
                agent: None,
                parent_agent: None,
                agent_type: None,
                request_class: Some("main".to_owned()),
            })
        );
    }

    #[test]
    fn a_nested_subagent_names_itself_its_parent_and_its_type() {
        let h = headers(&[
            ("x-claude-code-session-id", SESSION.as_bytes()),
            ("x-claude-code-agent-id", b"agent-7c2e"),
            ("x-claude-code-parent-agent-id", b"agent-41b9"),
            ("x-claude-code-agent-type", b"Explore"),
            ("x-claude-code-request-class", b"subagent"),
        ]);
        let s = ClientSession::from_headers(&h).unwrap();
        assert_eq!(s.agent.as_deref(), Some("agent-7c2e"));
        assert_eq!(s.parent_agent.as_deref(), Some("agent-41b9"));
        assert_eq!(s.agent_type.as_deref(), Some("Explore"));
        assert_eq!(s.request_class.as_deref(), Some("subagent"));
    }

    #[test]
    fn a_teammate_keeps_its_name_based_id() {
        let h = headers(&[
            ("x-claude-code-session-id", SESSION.as_bytes()),
            ("x-claude-code-agent-id", b"team:reviewer@alpha"),
        ]);
        assert_eq!(
            ClientSession::from_headers(&h).unwrap().agent.as_deref(),
            Some("team:reviewer@alpha")
        );
    }

    #[test]
    fn without_a_session_nothing_is_kept() {
        let h = headers(&[
            ("x-claude-code-prompt-id", b"0d6a9f6e"),
            ("x-claude-code-request-class", b"main"),
        ]);
        assert_eq!(ClientSession::from_headers(&h), None);
        assert_eq!(ClientSession::from_headers(&HeaderMap::new()), None);
    }

    #[test]
    fn values_that_are_not_ids_are_left_out_and_never_refuse_the_request() {
        let long = "a".repeat(MAX_ID + 1);
        let h = headers(&[
            (
                "x-claude-code-session-id",
                format!("  {SESSION}  ").as_bytes(),
            ),
            ("x-claude-code-prompt-id", long.as_bytes()),
            ("x-claude-code-agent-id", b"caf\xc3\xa9"),
            ("x-claude-code-parent-agent-id", b"   "),
            ("x-claude-code-agent-type", b"tab\there"),
            ("x-claude-code-request-class", b"Main Turn"),
        ]);
        assert_eq!(
            ClientSession::from_headers(&h),
            Some(ClientSession {
                session: SESSION.to_owned(),
                ..ClientSession::default()
            })
        );
        let h = headers(&[("x-claude-code-session-id", long.as_bytes())]);
        assert_eq!(ClientSession::from_headers(&h), None);
    }

    #[test]
    fn opencode_names_its_session_in_both_its_versions() {
        for ua in [
            "opencode/1.19.6 ai-sdk/provider-utils/4.0.23 runtime/bun/1.4.4",
            "opencode/latest/2.4.6/cli",
        ] {
            let h = headers(&[
                ("user-agent", ua.as_bytes()),
                ("x-opencode-session-id", b"ses_d6f52909fffeX7FajsLlXsvVWb"),
                ("x-session-affinity", b"ses_d6f52909fffeX7FajsLlXsvVWb"),
            ]);
            assert_eq!(
                ClientSession::from_headers(&h),
                Some(ClientSession {
                    session: "ses_d6f52909fffeX7FajsLlXsvVWb".to_owned(),
                    ..ClientSession::default()
                })
            );
        }
    }

    #[test]
    fn an_opencode_subagent_joins_the_session_that_started_it() {
        let h = headers(&[
            ("x-opencode-session-id", b"ses_child"),
            ("x-opencode-parent-session-id", b"ses_parent"),
        ]);
        assert_eq!(
            ClientSession::from_headers(&h),
            Some(ClientSession {
                session: "ses_parent".to_owned(),
                agent: Some("ses_child".to_owned()),
                request_class: Some("subagent".to_owned()),
                ..ClientSession::default()
            })
        );
        let own = headers(&[
            ("x-opencode-session-id", b"ses_child"),
            ("x-opencode-parent-session-id", b"   "),
        ]);
        assert_eq!(
            ClientSession::from_headers(&own),
            Some(ClientSession {
                session: "ses_child".to_owned(),
                ..ClientSession::default()
            })
        );
    }

    #[test]
    fn any_harness_can_name_its_session_prompt_and_agents_in_kaesos_own_headers() {
        let h = headers(&[
            ("kaeso-session-id", b"run-2026-12-20-01"),
            ("kaeso-prompt-id", b"step-4"),
            ("kaeso-agent-id", b"planner-2"),
            ("kaeso-parent-agent-id", b"planner"),
            ("kaeso-agent-type", b"Planner"),
            ("kaeso-request-class", b"subagent"),
        ]);
        assert_eq!(
            ClientSession::from_headers(&h),
            Some(ClientSession {
                session: "run-2026-12-20-01".to_owned(),
                prompt: Some("step-4".to_owned()),
                agent: Some("planner-2".to_owned()),
                parent_agent: Some("planner".to_owned()),
                agent_type: Some("Planner".to_owned()),
                request_class: Some("subagent".to_owned()),
            })
        );
    }

    const CODEX_UA: &[u8] = b"codex_cli_rs/0.179.0 (Mac OS 26.1.0; arm64) Ghostty/1.2.3";
    const CODEX_TUI_UA: &[u8] = b"codex-tui/0.180.0 (Mac OS 26.1.0; arm64) Ghostty/1.2.3";
    const CODEX_DESKTOP_UA: &[u8] =
        b"Codex Desktop/0.180.0-alpha.5.1 (Mac OS 26.1.0; arm64) unknown";
    const CODEX_SESSION: &[u8] = b"01a2904e-510f-7c40-ae42-2273cb9fdbbd";

    #[test]
    fn codex_names_its_session_the_users_turn_and_the_kind_of_request() {
        let meta = r#"{"installation_id":"e5f0cb6f","session_id":"01a2904e-510f-7c40-ae42-2273cb9fdbbd","thread_id":"01a2904e-510f-7c40-ae42-2273cb9fdbbd","agent_name":"/root","turn_id":"01a2904e-515f-7123-9d65-46f84acf4a1d","request_kind":"turn","workspaces":{"/home/ada/src/checkout-api":{"latest_git_commit_hash":"1ac55a2","has_changes":true}},"root_turn_id":"01a2904e-515f-7123-9d65-46f84acf4a1d"}"#;
        let h = headers(&[
            ("user-agent", CODEX_UA),
            ("session-id", CODEX_SESSION),
            ("thread-id", CODEX_SESSION),
            ("x-codex-turn-metadata", meta.as_bytes()),
        ]);
        assert_eq!(
            ClientSession::from_headers(&h),
            Some(ClientSession {
                session: "01a2904e-510f-7c40-ae42-2273cb9fdbbd".to_owned(),
                prompt: Some("01a2904e-515f-7123-9d65-46f84acf4a1d".to_owned()),
                agent: None,
                parent_agent: None,
                agent_type: None,
                request_class: Some("main".to_owned()),
            })
        );
    }

    #[test]
    fn every_codex_app_names_its_session() {
        for ua in [
            CODEX_UA,
            CODEX_TUI_UA,
            CODEX_DESKTOP_UA,
            b"codex_exec/0.180.0 (Debian 13.0.0; x86_64)",
            b"codex_vscode/0.180.0 (Mac OS 26.1.0; arm64)",
        ] {
            let h = headers(&[("user-agent", ua), ("session-id", CODEX_SESSION)]);
            assert_eq!(
                ClientSession::from_headers(&h).map(|s| s.session.into_bytes()),
                Some(CODEX_SESSION.to_vec()),
                "{}",
                String::from_utf8_lossy(ua)
            );
        }
        for ua in [b"codex-proxy/1.0".as_slice(), b"CodexBar/3.1"] {
            let h = headers(&[("user-agent", ua), ("session-id", CODEX_SESSION)]);
            assert_eq!(ClientSession::from_headers(&h), None);
        }
    }

    #[test]
    fn a_codex_subagent_names_its_thread_its_parent_its_name_and_the_users_turn() {
        let meta = r#"{"agent_name":"/root/explorer","turn_id":"turn-sub-1","root_turn_id":"turn-user-1","request_kind":"turn"}"#;
        let h = headers(&[
            ("user-agent", CODEX_UA),
            ("session-id", CODEX_SESSION),
            ("thread-id", b"01a2905f-0000-7000-8000-00000000beef"),
            ("x-codex-parent-thread-id", CODEX_SESSION),
            ("x-codex-turn-metadata", meta.as_bytes()),
        ]);
        let s = ClientSession::from_headers(&h).unwrap();
        assert_eq!(s.prompt.as_deref(), Some("turn-user-1"));
        assert_eq!(
            s.agent.as_deref(),
            Some("01a2905f-0000-7000-8000-00000000beef")
        );
        assert_eq!(
            s.parent_agent, None,
            "its parent is the main thread, not an agent"
        );
        assert_eq!(s.agent_type.as_deref(), Some("explorer"));

        let nested = headers(&[
            ("user-agent", CODEX_UA),
            ("session-id", CODEX_SESSION),
            ("thread-id", b"01a2906a-0000-7000-8000-00000000cafe"),
            (
                "x-codex-parent-thread-id",
                b"01a2905f-0000-7000-8000-00000000beef",
            ),
            ("x-codex-turn-metadata", meta.as_bytes()),
        ]);
        assert_eq!(
            ClientSession::from_headers(&nested)
                .unwrap()
                .parent_agent
                .as_deref(),
            Some("01a2905f-0000-7000-8000-00000000beef")
        );
        assert_eq!(s.request_class.as_deref(), Some("subagent"));

        let compaction = headers(&[
            ("user-agent", CODEX_UA),
            ("session-id", CODEX_SESSION),
            ("x-codex-turn-metadata", br#"{"request_kind":"compaction"}"#),
        ]);
        assert_eq!(
            ClientSession::from_headers(&compaction)
                .unwrap()
                .request_class
                .as_deref(),
            Some("compaction")
        );
    }

    #[test]
    fn a_session_id_counts_only_from_codex_and_bad_metadata_is_left_out() {
        let other = headers(&[("user-agent", b"my-app/1.0"), ("session-id", CODEX_SESSION)]);
        assert_eq!(ClientSession::from_headers(&other), None);
        let huge = format!(
            r#"{{"turn_id":"t","pad":"{}"}}"#,
            "x".repeat(MAX_CODEX_METADATA)
        );
        for meta in [
            b"not json".as_slice(),
            huge.as_bytes(),
            br#"{"turn_id": 7}"#,
        ] {
            let h = headers(&[
                ("user-agent", CODEX_UA),
                ("session-id", CODEX_SESSION),
                ("x-codex-turn-metadata", meta),
            ]);
            assert_eq!(
                ClientSession::from_headers(&h),
                Some(ClientSession {
                    session: "01a2904e-510f-7c40-ae42-2273cb9fdbbd".to_owned(),
                    ..ClientSession::default()
                })
            );
        }
    }

    #[test]
    fn a_repository_keeps_host_and_path_and_never_credentials_or_local_paths() {
        for (raw, kept) in [
            (
                "https://git.example.com/acme/shop.git",
                Some("git.example.com/acme/shop"),
            ),
            (
                "https://ada:ghp_example@git.example.com:8443/acme/shop/?token=x#readme",
                Some("git.example.com/acme/shop"),
            ),
            (
                "ssh://git@git.example.com:2222/acme/shop.git",
                Some("git.example.com/acme/shop"),
            ),
            (
                "git@git.example.com:acme/shop.git",
                Some("git.example.com/acme/shop"),
            ),
            (
                "git.example.com/acme/shop",
                Some("git.example.com/acme/shop"),
            ),
            ("acme/shop", Some("acme/shop")),
            (
                "https://[2001:db8::1]:8443/acme/shop",
                Some("[2001:db8::1]/acme/shop"),
            ),
            ("ghp_example@git.example.com/acme/shop", None),
            ("ada:ghp_example@git.example.com/acme/shop", None),
            ("git@git.example.com:acme/shop@ghp_example", None),
            (
                "git@git.example.com:acme/shop.git?token=x#readme",
                Some("git.example.com/acme/shop"),
            ),
            ("file:/home/ada/src/shop", Some("shop")),
            ("FILE:C:/Users/ada/src/shop", Some("shop")),
            ("git.example.com/acme/\u{202E}pohs", None),
            ("/home/ada/src/shop", Some("shop")),
            ("/home/ada/src/shop.git/", Some("shop")),
            ("~/src/shop", Some("shop")),
            ("./shop", Some("shop")),
            ("C:\\Users\\ada\\src\\shop", Some("shop")),
            ("C:/Users/ada/src/shop", Some("shop")),
            ("file:///home/ada/src/shop", Some("shop")),
            ("https://git.example.com", None),
            ("https://git.example.com/acme/../shop", None),
            ("acme//shop", None),
            ("", None),
            ("   ", None),
            ("acme/shop\nx", None),
            ("/", None),
        ] {
            assert_eq!(repository_name(raw).as_deref(), kept, "{raw:?}");
        }
        assert!(repository_name(&format!("acme/{}", "x".repeat(MAX_REPOSITORY))).is_none());
        for kept in [
            "git.example.com/acme/shop",
            "[2001:db8::1]/acme/shop",
            "acme/shop",
            "shop",
            "größe/shop",
        ] {
            assert!(valid_repository(kept), "{kept:?} is kept as it is");
        }
        assert!(valid_repository("git.example.com/acme/shop"));
        assert!(!valid_repository("/home/ada/src/shop"));
        assert!(!valid_repository("https://git.example.com/acme/shop"));
    }

    #[test]
    fn a_branch_is_kept_as_named_without_refs_heads() {
        assert_eq!(branch_name(" feat/totals ").as_deref(), Some("feat/totals"));
        assert_eq!(branch_name("refs/heads/main").as_deref(), Some("main"));
        assert_eq!(branch_name("größe").as_deref(), Some("größe"));
        assert_eq!(branch_name(""), None);
        assert_eq!(branch_name("a\tb"), None);
        assert_eq!(branch_name(&"b".repeat(MAX_BRANCH + 1)), None);
        assert_eq!(
            branch_name(&"ö".repeat(MAX_BRANCH)).map(|b| b.chars().count()),
            Some(MAX_BRANCH)
        );
        assert_eq!(branch_name("feat:totals"), None);
        assert_eq!(branch_name("feat/\u{202E}slatot"), None);
        assert_eq!(branch_name("feat/\u{200B}totals"), None);
        assert!(valid_branch("main"));
        assert!(!valid_branch("refs/heads/main"));
    }

    #[test]
    fn kaesos_headers_name_the_repository_and_branch_for_any_tool() {
        let h = headers(&[
            (
                "kaeso-repository",
                b"https://ada:ghp_example@git.example.com/acme/shop.git",
            ),
            ("kaeso-branch", "feat/größe".as_bytes()),
        ]);
        let (session, workspace) = from_headers(&h);
        assert_eq!(session, None);
        assert_eq!(
            workspace,
            Some(Workspace {
                repository: Some("git.example.com/acme/shop".to_owned()),
                branch: Some("feat/größe".to_owned()),
            })
        );
        assert_eq!(
            from_headers(&headers(&[("kaeso-repository", b"/")])).1,
            None
        );
        assert_eq!(from_headers(&headers(&[])), (None, None));
    }

    #[test]
    fn codex_names_its_repository_by_the_origin_remote_or_the_folder() {
        let with = |meta: &str| {
            let h = headers(&[
                ("user-agent", CODEX_UA),
                ("session-id", CODEX_SESSION),
                ("x-codex-turn-metadata", meta.as_bytes()),
            ]);
            from_headers(&h).1.and_then(|w| w.repository)
        };
        assert_eq!(
            with(
                r#"{"workspaces":{"/home/ada/src/shop":{"associated_remote_urls":{"fork":"https://git.example.com/ada/shop.git","origin":"git@git.example.com:acme/shop.git"}}}}"#
            )
            .as_deref(),
            Some("git.example.com/acme/shop")
        );
        assert_eq!(
            with(r#"{"workspaces":{"/home/ada/src/shop":{"associated_remote_urls":{"fork":"https://git.example.com/ada/shop.git"}}}}"#)
                .as_deref(),
            Some("git.example.com/ada/shop")
        );
        assert_eq!(
            with(r#"{"workspaces":{"/home/ada/src/shop":{"latest_git_commit_hash":"1ac55a2"}}}"#)
                .as_deref(),
            Some("shop")
        );
        assert_eq!(with(r#"{"workspaces":{}}"#), None);
        let mine = headers(&[
            ("user-agent", CODEX_UA),
            ("session-id", CODEX_SESSION),
            ("kaeso-repository", b"git.example.com/acme/site"),
            (
                "x-codex-turn-metadata",
                br#"{"workspaces":{"/home/ada/src/shop":{}}}"#,
            ),
        ]);
        assert_eq!(
            from_headers(&mine).1.and_then(|w| w.repository).as_deref(),
            Some("git.example.com/acme/site")
        );
    }

    #[test]
    fn claude_codes_headers_win_over_the_others() {
        let h = headers(&[
            ("x-claude-code-session-id", SESSION.as_bytes()),
            ("kaeso-session-id", b"other"),
            ("x-opencode-session-id", b"ses_other"),
        ]);
        assert_eq!(ClientSession::from_headers(&h).unwrap().session, SESSION);
    }

    #[test]
    fn an_id_may_be_as_long_as_the_limit() {
        let longest = "b".repeat(MAX_ID);
        let h = headers(&[("x-claude-code-session-id", longest.as_bytes())]);
        assert_eq!(ClientSession::from_headers(&h).unwrap().session, longest);
    }
}

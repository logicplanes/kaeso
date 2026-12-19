use axum::http::HeaderMap;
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
    session: &'static str,
    prompt: &'static str,
    agent: &'static str,
    parent_agent: &'static str,
    agent_type: &'static str,
    request_class: &'static str,
}

// https://code.claude.com/docs/en/llm-gateway-protocol#request-headers
const CLIENTS: [Headers; 1] = [Headers {
    session: "x-claude-code-session-id",
    prompt: "x-claude-code-prompt-id",
    agent: "x-claude-code-agent-id",
    parent_agent: "x-claude-code-parent-agent-id",
    agent_type: "x-claude-code-agent-type",
    request_class: "x-claude-code-request-class",
}];

const MAX_ID: usize = 128;
const MAX_NAME: usize = 64;
const MAX_CLASS: usize = 32;

impl ClientSession {
    /// The client session the request's headers name, if any. A value that isn't one is left out
    /// and never refuses the request: the headers belong to the client, which the app can't change.
    pub fn from_headers(headers: &HeaderMap) -> Option<ClientSession> {
        CLIENTS.iter().find_map(|h| {
            let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
            ClientSession::new(
                get(h.session)?,
                get(h.prompt),
                get(h.agent),
                get(h.parent_agent),
                get(h.agent_type),
                get(h.request_class),
            )
        })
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

// Codex shows a gateway's own refusal from 0.178 on (openai/codex#66999); earlier ones read the
// same error as a ChatGPT plan's limit. Its user agent names it and its version, as in
// `codex_cli_rs/0.179.0 (Mac OS 26.1.0; arm64)` or `codex_exec/0.178.0 (…)`.
const CODEX_SHOWS_GATEWAY_REFUSALS: (u64, u64) = (0, 178);

pub fn error_reader(headers: &HeaderMap) -> kaeso_codecs::ErrorReader {
    let version = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .filter(|ua| ua.starts_with("codex_"))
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
    fn an_id_may_be_as_long_as_the_limit() {
        let longest = "b".repeat(MAX_ID);
        let h = headers(&[("x-claude-code-session-id", longest.as_bytes())]);
        assert_eq!(ClientSession::from_headers(&h).unwrap().session, longest);
    }
}

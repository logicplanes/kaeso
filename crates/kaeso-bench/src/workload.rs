use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bytes::Bytes;
use hyper::Method;
use kaeso_testkit::guardrail::MockGuardrail;
use kaeso_testkit::mcp::{MockMcp, Options as McpOptions};
use kaeso_testkit::mock_provider::MockProvider;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use tokio::task::JoinSet;

use crate::agent;
use crate::client::{Call, Conn, connect, read_all};
use crate::harness::{AGENT_MODEL, Gateway, Platform, Program, Settings, portal, text};
use crate::{Result, fail};

const CLAUDE: &str = "claude-haiku-4-5";
const GPT: &str = "gpt-5.4-mini";
const GEMINI: &str = "gemini-3.6-flash";
const GPT_OSS: &str = "openai/gpt-oss-120b";
const EMBEDDING: &str = "text-embedding-3-small";
const SPEECH: &str = "eleven_flash_v2_5";
const RERANK: &str = "rerank-v4.0-pro";
const IMAGE: &str = "gpt-image-2.5-flare";
const ALIAS: &str = "bench-alias";
const EMAIL: &str = "ada@example.com";
const GUARDRAIL: &str = "guardrail";
const MASKING: &str = "masking-stream";
const PORTAL_CALL: &str = "portal-call";
const VOICE: &str = "JBFqnCBsd6RMkjVDRZzb";

const HELLO: &str = "Say hello in one short sentence. [mock:gen=32]";
// Sixteen deltas a millisecond apart: the gateway wakes for each, as it does for a model's.
const STREAMED: &str = "Tell me about the order in a few sentences. [mock:gen=64] [mock:tps=4000]";
const PERSONAL: &str = "Mail ada@example.com or call +4930123456 about 192.0.2.7, then tell me \
                        how the order is doing. [mock:gen=64] [mock:tps=4000]";

#[derive(Clone, Copy, Debug)]
enum End {
    Json,
    JsonRpc,
    Stream(&'static [u8]),
    Audio,
}

#[derive(Clone, Debug)]
pub(crate) struct Kind {
    pub(crate) name: &'static str,
    // The others are left out of a release's profile on purpose, to show what one does to
    // requests it has never seen.
    pub(crate) recorded: bool,
    method: Method,
    path: String,
    key: Option<String>,
    cookie: Option<String>,
    session: bool,
    body: Option<Bytes>,
    end: End,
    one_in: usize,
}

impl Kind {
    pub(crate) fn count(&self, requests: usize) -> usize {
        (requests / self.one_in).max(1)
    }

    pub(crate) fn direct(&self) -> Kind {
        Kind {
            key: Some("sk-ant-bench-anthropic-credential-0001".to_owned()),
            ..self.clone()
        }
    }

    fn complete(&self, body: &[u8]) -> bool {
        match self.end {
            End::Json => serde_json::from_slice::<serde::de::IgnoredAny>(body).is_ok(),
            End::JsonRpc => serde_json::from_slice::<Value>(body)
                .is_ok_and(|v| v.get("result").is_some() && v.get("error").is_none()),
            End::Stream(end) => body.windows(end.len()).any(|w| w == end),
            End::Audio => !body.is_empty(),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Load {
    pub(crate) seconds: f64,
    pub(crate) latency_ms: Vec<f64>,
    pub(crate) failures: BTreeMap<String, usize>,
}

pub(crate) async fn send(
    addr: SocketAddr,
    kind: &Kind,
    concurrency: usize,
    requests: usize,
) -> Load {
    let claimed = Arc::new(AtomicUsize::new(0));
    let started = Instant::now();
    let mut clients = JoinSet::new();
    for client in 0..concurrency.max(1) {
        let (claimed, kind) = (claimed.clone(), kind.clone());
        let headers = if kind.session {
            vec![
                (
                    "x-claude-code-session-id",
                    format!("6f1a2b3c-0000-4000-8000-{client:012}"),
                ),
                ("x-claude-code-request-class", "main".to_owned()),
            ]
        } else {
            Vec::new()
        };
        clients.spawn(async move {
            let mut load = Load::default();
            let mut conn = None;
            while claimed.fetch_add(1, Ordering::Relaxed) < requests {
                let began = Instant::now();
                match one(addr, &kind, &headers, &mut conn).await {
                    Ok(()) => load.latency_ms.push(began.elapsed().as_secs_f64() * 1000.0),
                    Err(e) => {
                        *load.failures.entry(e.to_string()).or_default() += 1;
                        conn = None;
                    }
                }
            }
            load
        });
    }
    let mut all = Load::default();
    while let Some(done) = clients.join_next().await {
        match done {
            Ok(load) => {
                all.latency_ms.extend(load.latency_ms);
                for (why, n) in load.failures {
                    *all.failures.entry(why).or_default() += n;
                }
            }
            Err(e) => *all.failures.entry(e.to_string()).or_default() += 1,
        }
    }
    all.seconds = started.elapsed().as_secs_f64();
    all
}

async fn one(
    addr: SocketAddr,
    kind: &Kind,
    headers: &[(&'static str, String)],
    conn: &mut Option<Conn>,
) -> Result<()> {
    if conn.is_none() {
        *conn = Some(connect(addr, None).await?);
    }
    let c = conn.as_mut().ok_or("no connection")?;
    let resp = c
        .send(Call {
            method: kind.method.clone(),
            path: &kind.path,
            bearer: kind.key.as_deref(),
            origin: None,
            cookie: kind.cookie.as_deref(),
            body: kind.body.clone(),
            headers,
        })
        .await?;
    let (status, _, body) = read_all(resp).await?;
    if status != 200 {
        let shown: String = String::from_utf8_lossy(&body).chars().take(300).collect();
        return Err(fail(&format!("status {status}: {shown}")));
    }
    if !kind.complete(&body) {
        return Err(fail("the answer is incomplete or an error"));
    }
    Ok(())
}

pub(crate) struct Workload {
    pub(crate) gateway: Gateway,
    pub(crate) provider_addr: SocketAddr,
    provider: MockProvider,
    pub(crate) kinds: Vec<Kind>,
    platform: Platform,
    project: String,
    request_logs: bool,
    provider_runtime: tokio::runtime::Runtime,
    services: TestServices,
    mcp: MockMcp,
    guardrail: MockGuardrail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Setup {
    pub(crate) request_logs: bool,
    pub(crate) tls: bool,
}

impl Workload {
    pub(crate) async fn start(program: Program, setup: Setup, out: &Path) -> Result<Workload> {
        std::fs::create_dir_all(out)?;
        let services = TestServices::start_always_dropped().await;
        let provider_runtime = tokio::runtime::Builder::new_multi_thread()
            .thread_name("mock-provider")
            .enable_all()
            .build()?;
        let mut environment = Vec::new();
        let provider = if setup.tls {
            let (provider, certificate) = provider_runtime
                .spawn(MockProvider::start_with_tls())
                .await?;
            let file = std::path::absolute(out.join("provider.pem"))?;
            std::fs::write(&file, certificate)?;
            environment.push(("SSL_CERT_FILE", file.to_string_lossy().into_owned()));
            provider
        } else {
            provider_runtime.spawn(MockProvider::start()).await?
        };
        let (_, port) = provider
            .base_url
            .rsplit_once(':')
            .ok_or_else(|| fail("the mock provider's address"))?;
        let provider_addr = SocketAddr::from(([127, 0, 0, 1], port.parse()?));
        for variable in [
            "KAESO_PROVIDERS_GOOGLE_BASE_URL",
            "KAESO_PROVIDERS_GROQ_BASE_URL",
            "KAESO_PROVIDERS_ELEVENLABS_BASE_URL",
            "KAESO_PROVIDERS_COHERE_BASE_URL",
        ] {
            environment.push((variable, provider.base_url.clone()));
        }
        environment.push(("KAESO_GUARDRAILS_ALLOWED_NETWORKS", "127.0.0.0/8".into()));
        environment.push(("KAESO_USAGE_REPORT", "off".into()));
        let spool = std::path::absolute(out.join("spool"))?;
        std::fs::create_dir_all(&spool)?;
        environment.push((
            "KAESO_USAGE_SPOOL_DIR",
            spool.to_string_lossy().into_owned(),
        ));
        let mcp = provider_runtime
            .spawn(MockMcp::start(McpOptions::default()))
            .await?;
        let guardrail = provider_runtime.spawn(MockGuardrail::start()).await?;
        let settings = Settings {
            program,
            idle_timeout: Duration::from_secs(30),
            max_connections: 10_000,
            request_logs: setup.request_logs,
            environment,
        };
        let log = out.join("gateway.log");
        let (gateway, token) =
            Gateway::start(&services, &provider.base_url, &settings, &log).await?;
        let token = token.ok_or_else(|| fail("the gateway printed no setup link"))?;
        let mut platform = Platform::set_up(gateway.addr, &token).await?;
        let (project, kinds) = set_up(&mut platform, &mcp.url(), &guardrail.url("/check")).await?;
        let mut workload = Workload {
            gateway,
            provider_addr,
            provider,
            kinds,
            platform,
            project,
            request_logs: setup.request_logs,
            provider_runtime,
            services,
            mcp,
            guardrail,
        };
        if setup.request_logs {
            workload.request_log("never answered", |_| true).await?;
        }
        Ok(workload)
    }

    // A log that silently took nothing would record a gateway nobody runs.
    pub(crate) async fn check_request_logs(&mut self) -> Result<()> {
        if self.request_logs {
            self.request_log("stayed empty", |rows| !rows.is_empty())
                .await?;
        }
        Ok(())
    }

    // An answer looks the same when the feature its kind is there for never ran.
    pub(crate) fn check_feature(&self, kind: &Kind, requests: usize) -> Result<()> {
        let (seen, what) = match kind.name {
            GUARDRAIL => (self.guardrail.seen().len(), "asked the guardrail"),
            PORTAL_CALL => (
                self.mcp
                    .seen()
                    .iter()
                    .filter(|s| s.body.get("method").is_some_and(|m| m == "tools/call"))
                    .count(),
                "reached the MCP server",
            ),
            MASKING => {
                let sent = self.provider.received();
                let has = |what: &str| {
                    sent.iter()
                        .filter(|r| r.body.windows(what.len()).any(|w| w == what.as_bytes()))
                        .count()
                };
                if has(EMAIL) > 0 {
                    return Err(fail("an address to mask reached the provider"));
                }
                (has("[EMAIL_1]"), "reached the provider masked")
            }
            _ => return Ok(()),
        };
        if seen < requests {
            return Err(fail(&format!(
                "{}: {seen} of {requests} requests {what}",
                kind.name
            )));
        }
        Ok(())
    }

    // ClickHouse's migrations run behind the gateway's start, and until they are done it has no log.
    async fn request_log(&mut self, otherwise: &str, wanted: fn(&[Value]) -> bool) -> Result<()> {
        let path = format!("orgs/{}/projects/{}/logs", self.platform.org, self.project);
        for _ in 0..300 {
            if let Ok(logs) = self.platform.call(Method::GET, &path, None).await
                && logs
                    .pointer("/data")
                    .and_then(Value::as_array)
                    .is_some_and(|rows| wanted(rows))
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(fail(&format!(
            "request logs are on, but the log {otherwise}"
        )))
    }

    pub(crate) async fn stop(self) -> Result<()> {
        let stopped = self.gateway.stop().await;
        self.services.cleanup().await;
        self.provider_runtime.shutdown_background();
        stopped
    }
}

struct Project {
    id: String,
    key: String,
}

async fn project(p: &mut Platform, name: &str, models: &[(&str, &str)]) -> Result<Project> {
    let org = p.org.clone();
    let made = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects"),
            Some(json!({ "name": name })),
        )
        .await?;
    let id = text(&made, "/id")?;
    for (provider, model) in models {
        p.call(
            Method::POST,
            &format!("orgs/{org}/projects/{id}/models"),
            Some(json!({ "provider": provider, "model_id": model })),
        )
        .await?;
    }
    let key = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects/{id}/keys"),
            Some(json!({ "name": "bench" })),
        )
        .await?;
    Ok(Project {
        key: text(&key, "/secret")?,
        id,
    })
}

async fn guarded(p: &mut Platform, name: &str, guardrail: Value) -> Result<Project> {
    let made = project(p, name, &[("anthropic", CLAUDE), ("openai", GPT)]).await?;
    let org = p.org.clone();
    let added = p
        .call(
            Method::POST,
            &format!("orgs/{org}/guardrails"),
            Some(guardrail),
        )
        .await?;
    p.call(
        Method::PUT,
        &format!("orgs/{org}/guardrails/projects"),
        Some(json!({ "project": made.id, "guardrails": [text(&added, "/guardrail/id")?] })),
    )
    .await?;
    Ok(made)
}

async fn set_up(p: &mut Platform, mcp: &str, guardrail: &str) -> Result<(String, Vec<Kind>)> {
    let org = p.org.clone();
    for (provider, secret) in [
        ("openai", "sk-bench-openai-credential-0001"),
        ("anthropic", "sk-ant-bench-anthropic-credential-0001"),
        ("google", "AIzaBenchGoogleCredential0001"),
        ("groq", "gsk_bench_groq_credential_0001"),
        ("elevenlabs", "sk_bench_elevenlabs_credential_0001"),
        ("cohere", "bench-cohere-credential-0001"),
    ] {
        p.call(
            Method::POST,
            &format!("orgs/{org}/credentials"),
            Some(json!({ "provider": provider, "name": "mock", "secret": secret })),
        )
        .await?;
    }
    let apps = project(
        p,
        "Apps",
        &[
            ("anthropic", CLAUDE),
            ("openai", GPT),
            ("google", GEMINI),
            ("groq", GPT_OSS),
            ("openai", EMBEDDING),
            ("elevenlabs", SPEECH),
            ("cohere", RERANK),
            ("openai", IMAGE),
        ],
    )
    .await?;
    let listed = p
        .call(
            Method::GET,
            &format!("orgs/{org}/projects/{}/models", apps.id),
            None,
        )
        .await?;
    let model = |id: &str| {
        listed
            .pointer("/data")
            .and_then(Value::as_array)
            .and_then(|all| all.iter().find(|m| m["model_id"] == id))
            .map(|m| m["id"].clone())
            .ok_or_else(|| fail(&format!("{id} is not in the project's models")))
    };
    for (name, first, second) in [
        (ALIAS, model(GPT)?, model(CLAUDE)?),
        (AGENT_MODEL, model(CLAUDE)?, model(GPT)?),
    ] {
        let route = json!({
            "type": "model",
            "model": first,
            "fallback": { "type": "model", "model": second },
        });
        p.call(
            Method::POST,
            &format!("orgs/{org}/projects/{}/aliases", apps.id),
            Some(json!({ "name": name, "route": route })),
        )
        .await?;
    }
    let limited = project(p, "Limited", &[("anthropic", CLAUDE), ("openai", GPT)]).await?;
    for (kind, period, amount) in [
        ("request_rate", "minute", json!(1_000_000_000)),
        ("token_rate", "minute", json!(1_000_000_000_000_u64)),
        ("spend_budget", "month", json!("1000000")),
    ] {
        p.call(
            Method::POST,
            &format!("orgs/{org}/projects/{}/limits", limited.id),
            Some(json!({ "level": "project", "kind": kind, "period": period, "amount": amount })),
        )
        .await?;
    }
    let masked = guarded(
        p,
        "Masked",
        json!({
            "kind": "rules",
            "name": "Personal data",
            "rules": {
                "detectors": { "email": "mask", "phone": "mask", "ip": "mask", "secrets": "mask" },
                "restore": true,
            },
        }),
    )
    .await?;
    let checked = guarded(p, "Checked", json!({ "name": "Policy", "url": guardrail })).await?;
    let tools = portal(p, &org, &apps.id, mcp).await?;
    let mut kinds = model_kinds(&apps.key, &limited.key, &masked.key, &checked.key);
    let tool = |name, message: Value| Kind {
        end: End::JsonRpc,
        ..json_kind(name, &tools.path, &tools.key, message)
    };
    kinds.push(tool(
        "portal-list",
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }),
    ));
    kinds.push(tool(
        PORTAL_CALL,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "bench__search_posts", "arguments": { "query": "kaeso" } },
        }),
    ));
    for (name, path) in [
        ("console-session", "auth/session".to_owned()),
        (
            "console-keys",
            format!("orgs/{org}/projects/{}/keys", apps.id),
        ),
    ] {
        kinds.push(Kind {
            name,
            recorded: false,
            method: Method::GET,
            path: format!("/platform/v1/{path}"),
            key: None,
            cookie: p.cookie.clone(),
            session: false,
            body: None,
            end: End::Json,
            one_in: 1,
        });
    }
    Ok((apps.id, kinds))
}

fn json_kind(name: &'static str, path: &str, key: &str, body: Value) -> Kind {
    Kind {
        name,
        recorded: true,
        method: Method::POST,
        path: path.to_owned(),
        key: Some(key.to_owned()),
        cookie: None,
        session: false,
        body: Some(Bytes::from(body.to_string())),
        end: End::Json,
        one_in: 1,
    }
}

fn messages(model: &str, content: &str, stream: bool) -> Value {
    json!({
        "model": model,
        "max_tokens": 256,
        "stream": stream,
        "messages": [{ "role": "user", "content": content }],
    })
}

fn chat(model: &str, content: &str, stream: bool) -> Value {
    json!({
        "model": model,
        "stream": stream,
        "messages": [
            { "role": "system", "content": "You answer customers of a small shop." },
            { "role": "user", "content": content },
        ],
    })
}

fn responses(model: &str, input: &str, stream: bool) -> Value {
    json!({ "model": model, "max_output_tokens": 256, "stream": stream, "input": input })
}

fn contents(content: &str) -> Value {
    json!({ "contents": [{ "role": "user", "parts": [{ "text": content }] }] })
}

fn with(mut body: Value, name: &str, value: Value) -> Value {
    if let Some(members) = body.as_object_mut() {
        members.insert(name.to_owned(), value);
    }
    body
}

fn weather_tool(schema: &str) -> Value {
    json!({
        "name": "get_weather",
        "description": "The weather in a city.",
        schema: {
            "type": "object",
            "properties": { "city": { "type": "string" } },
            "required": ["city"],
        },
    })
}

fn model_kinds(apps: &str, limited: &str, masked: &str, checked: &str) -> Vec<Kind> {
    const MESSAGES: &str = "/v1/messages";
    const CHAT: &str = "/v1/chat/completions";
    const RESPONSES: &str = "/v1/responses";
    const MESSAGE_END: End = End::Stream(b"event: message_stop");
    const CHAT_END: End = End::Stream(b"data: [DONE]");
    const RESPONSE_END: End = End::Stream(b"event: response.completed");
    const GEMINI_END: End = End::Stream(b"\"finishReason\"");
    let ask = json_kind;
    let stream = |name, path: &str, key: &str, end, body| Kind {
        end,
        ..json_kind(name, path, key, body)
    };
    let unseen = |kind: Kind| Kind {
        recorded: false,
        ..kind
    };
    let gemini = |model: &str| format!("/v1beta/models/{model}:generateContent");
    let gemini_stream =
        |model: &str| format!("/v1beta/models/{model}:streamGenerateContent?alt=sse");

    let called = with(
        messages(
            CLAUDE,
            "Weather in Zurich? [mock:fixture=tools-parallel]",
            true,
        ),
        "tools",
        json!([weather_tool("input_schema")]),
    );
    let function = with(weather_tool("parameters"), "type", json!("function"));
    let function_called = with(
        responses(
            GPT,
            "Weather in Zurich? [mock:fixture=tools-parallel-stream]",
            true,
        ),
        "tools",
        json!([function]),
    );

    vec![
        ask("messages", MESSAGES, apps, messages(CLAUDE, HELLO, false)),
        stream(
            "messages-stream",
            MESSAGES,
            apps,
            MESSAGE_END,
            messages(CLAUDE, STREAMED, true),
        ),
        ask("chat", CHAT, apps, chat(GPT, HELLO, false)),
        stream(
            "chat-stream",
            CHAT,
            apps,
            CHAT_END,
            chat(GPT, STREAMED, true),
        ),
        ask("responses", RESPONSES, apps, responses(GPT, HELLO, false)),
        stream(
            "responses-stream",
            RESPONSES,
            apps,
            RESPONSE_END,
            responses(GPT, STREAMED, true),
        ),
        ask(
            "gemini",
            &gemini(GEMINI),
            apps,
            contents("Say hello in one short sentence."),
        ),
        stream(
            "gemini-stream",
            &gemini_stream(GEMINI),
            apps,
            GEMINI_END,
            contents("Say hello in one short sentence."),
        ),
        ask("chat-provider", CHAT, apps, chat(GPT_OSS, HELLO, false)),
        stream(
            "chat-provider-stream",
            CHAT,
            apps,
            CHAT_END,
            chat(GPT_OSS, STREAMED, true),
        ),
        stream(
            "chat-to-claude-stream",
            CHAT,
            apps,
            CHAT_END,
            chat(CLAUDE, STREAMED, true),
        ),
        stream(
            "messages-to-openai-stream",
            MESSAGES,
            apps,
            MESSAGE_END,
            messages(GPT, STREAMED, true),
        ),
        stream("messages-tools-stream", MESSAGES, apps, MESSAGE_END, called),
        stream(
            "responses-tools-stream",
            RESPONSES,
            apps,
            RESPONSE_END,
            function_called,
        ),
        ask("alias", CHAT, apps, chat(ALIAS, HELLO, false)),
        stream(
            "alias-stream",
            CHAT,
            apps,
            CHAT_END,
            chat(ALIAS, STREAMED, true),
        ),
        ask("limits", MESSAGES, limited, messages(CLAUDE, HELLO, false)),
        stream(
            "limits-stream",
            CHAT,
            limited,
            CHAT_END,
            chat(GPT, STREAMED, true),
        ),
        stream(
            MASKING,
            MESSAGES,
            masked,
            MESSAGE_END,
            messages(CLAUDE, PERSONAL, true),
        ),
        ask(GUARDRAIL, CHAT, checked, chat(GPT, HELLO, false)),
        ask(
            "embeddings",
            "/v1/embeddings",
            apps,
            json!({ "model": EMBEDDING, "input": "Say hello." }),
        ),
        ask(
            "count-tokens",
            "/v1/messages/count_tokens",
            apps,
            json!({ "model": CLAUDE, "messages": [{ "role": "user", "content": "Say hello." }] }),
        ),
        Kind {
            end: End::Audio,
            ..ask(
                "speech",
                &format!("/v1/text-to-speech/{VOICE}"),
                apps,
                json!({ "text": "Hello.", "model_id": SPEECH }),
            )
        },
        Kind {
            end: End::Audio,
            ..ask(
                "speech-stream",
                &format!("/v1/text-to-speech/{VOICE}/stream"),
                apps,
                json!({ "text": "Hello.", "model_id": SPEECH }),
            )
        },
        Kind {
            method: Method::GET,
            body: None,
            ..ask("models", "/v1/models", apps, Value::Null)
        },
        Kind {
            body: Some(agent::responses_body(60, 16)),
            one_in: 20,
            ..stream("large-session", RESPONSES, apps, RESPONSE_END, Value::Null)
        },
        Kind {
            body: Some(agent::body(16)),
            session: true,
            ..stream("agent-session", MESSAGES, apps, MESSAGE_END, Value::Null)
        },
        unseen(stream(
            "responses-to-claude-stream",
            RESPONSES,
            apps,
            RESPONSE_END,
            responses(CLAUDE, STREAMED, true),
        )),
        unseen(ask(
            "gemini-to-claude",
            &gemini(CLAUDE),
            apps,
            contents(HELLO),
        )),
        unseen(stream(
            "gemini-to-openai-stream",
            &gemini_stream(GPT),
            apps,
            GEMINI_END,
            contents(STREAMED),
        )),
        unseen(ask(
            "rerank",
            "/v2/rerank",
            apps,
            json!({ "model": RERANK, "query": "Where is my order?", "documents": ["It left the dock.", "We close at six."] }),
        )),
        unseen(ask(
            "image",
            "/v1/images/generations",
            apps,
            json!({ "model": IMAGE, "prompt": "A parcel on a dock." }),
        )),
    ]
}

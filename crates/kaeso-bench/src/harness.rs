use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use bytes::Bytes;
use hyper::Method;
use hyper::header::SET_COOKIE;
use kaeso_testkit::mcp::{MockMcp, Options as McpOptions};
use kaeso_testkit::mock_provider::MockProvider;
use kaeso_testkit::services::TestServices;
use secrecy::ExposeSecret;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use crate::client::{Call, connect, read_all};
#[cfg(feature = "gateway")]
use crate::gateway::{READY, SETUP_TOKEN};
use crate::{Result, fail};

pub(crate) const MODEL: &str = "gpt-6-luna";
pub(crate) const AGENT_MODEL: &str = "bench-agent";
const DETECTORS: [&str; 6] = ["secrets", "email", "phone", "iban", "card", "ip"];
pub(crate) const LARGE_MODEL: &str = "claude-haiku-4-5";
const MASTER_KEY: &str = "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
const PASSWORD: &str = "correct horse battery staple";
const START_WAIT: Duration = Duration::from_secs(180);

#[derive(Clone, Debug)]
pub(crate) enum Program {
    #[cfg(feature = "gateway")]
    Itself,
    // A built `kaeso-instance`, on these CPUs only (`taskset -c`).
    Binary {
        path: PathBuf,
        cpus: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) program: Program,
    pub(crate) idle_timeout: Duration,
    pub(crate) max_connections: usize,
    pub(crate) request_logs: bool,
    pub(crate) environment: Vec<(&'static str, String)>,
}

pub(crate) struct Gateway {
    child: Child,
    stdin: Option<ChildStdin>,
    terminate: bool,
    #[cfg(feature = "gateway")]
    printed_token: Option<String>,
    environment: Vec<(&'static str, String)>,
    pub(crate) pid: u32,
    pub(crate) addr: SocketAddr,
    metrics: SocketAddr,
}

#[derive(Clone, Debug)]
pub(crate) struct Portal {
    pub(crate) path: String,
    pub(crate) key: String,
}

pub(crate) struct Install {
    pub(crate) gateway: Gateway,
    pub(crate) mock: MockProvider,
    mock_runtime: ProviderRuntime,
    pub(crate) mock_addr: SocketAddr,
    pub(crate) key: String,
    pub(crate) slow_key: String,
    pub(crate) masked_key: String,
    pub(crate) portal: Portal,
    _mcp: MockMcp,
    services: TestServices,
    settings: Settings,
    log: PathBuf,
}

// Tokio panics when a runtime is dropped inside another, which would hide why a start failed.
pub(crate) struct ProviderRuntime(Option<tokio::runtime::Runtime>);

impl ProviderRuntime {
    pub(crate) fn new() -> Result<ProviderRuntime> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .thread_name("mock-provider")
            .enable_all()
            .build()?;
        Ok(ProviderRuntime(Some(runtime)))
    }

    pub(crate) fn spawn<F>(&self, task: F) -> Result<tokio::task::JoinHandle<F::Output>>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let runtime = self.0.as_ref().ok_or("the mock provider stopped")?;
        Ok(runtime.spawn(task))
    }
}

impl Drop for ProviderRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}

// The address for apps and the one for metrics.
type Ports = [SocketAddr; 2];

fn free_ports() -> Result<Ports> {
    let (apps, metrics) = (
        TcpListener::bind("127.0.0.1:0")?,
        TcpListener::bind("127.0.0.1:0")?,
    );
    Ok([apps.local_addr()?, metrics.local_addr()?])
}

// How the system words a port that is in use, on Linux and macOS.
const PORT_TAKEN: &str = "Address already in use";
const STARTS: usize = 5;

enum Started {
    Ready(Gateway),
    PortTaken,
}

// Copies the gateway's output into its log until it ends; says whether it told of a taken port.
async fn keep_output(
    mut out: Lines<BufReader<ChildStdout>>,
    mut err: Lines<BufReader<ChildStderr>>,
    mut file: tokio::fs::File,
) -> bool {
    let (mut out_open, mut err_open) = (true, true);
    let mut taken = false;
    while out_open || err_open {
        let (open, line) = tokio::select! {
            line = out.next_line(), if out_open => (&mut out_open, line),
            line = err.next_line(), if err_open => (&mut err_open, line),
        };
        let Ok(Some(line)) = line else {
            *open = false;
            continue;
        };
        taken |= line.contains(PORT_TAKEN);
        if file.write_all(line.as_bytes()).await.is_err() || file.write_all(b"\n").await.is_err() {
            break;
        }
    }
    taken
}

impl Install {
    pub(crate) async fn start(settings: &Settings, log: &Path) -> Result<Install> {
        let services = match settings.program {
            #[cfg(feature = "gateway")]
            Program::Itself => TestServices::start_always_dropped().await,
            Program::Binary { .. } => TestServices::start_unmigrated().await,
        };
        // The mock answers on threads of its own, so the clients' load can't hold up its
        // accept loop: a full listen queue resets the gateway's connections to it.
        let mock_runtime = ProviderRuntime::new()?;
        let mock = mock_runtime.spawn(MockProvider::start())?.await?;
        let mock_addr: SocketAddr = mock
            .base_url
            .trim_start_matches("http://")
            .parse()
            .map_err(|_| fail("the mock provider's address"))?;
        let mcp = mock_runtime
            .spawn(MockMcp::start(McpOptions::default()))?
            .await?;
        let gateway = Gateway::start(&services, &mock.base_url, settings, log).await?;
        let token = gateway.setup_token(settings).await?;
        let keys = set_up(gateway.addr, &token, &mcp.url()).await?;
        Ok(Install {
            gateway,
            mock,
            mock_runtime,
            mock_addr,
            key: keys.serving,
            slow_key: keys.slow,
            masked_key: keys.masked,
            portal: keys.portal,
            _mcp: mcp,
            services,
            settings: settings.clone(),
            log: log.to_owned(),
        })
    }

    // A fresh process for every scenario, so each one's memory starts from the same place
    // instead of what the allocator kept from the one before.
    pub(crate) async fn restart(&mut self) -> Result<()> {
        let fresh = Gateway::start(
            &self.services,
            &self.mock.base_url,
            &self.settings,
            &self.log,
        )
        .await?;
        std::mem::replace(&mut self.gateway, fresh).stop().await
    }

    pub(crate) async fn stop(self) -> Result<()> {
        let Install {
            gateway,
            services,
            mock_runtime,
            ..
        } = self;
        let stopped = gateway.stop().await;
        services.cleanup().await;
        drop(mock_runtime);
        stopped
    }
}

#[cfg(feature = "gateway")]
async fn ready_line(
    lines: &mut Lines<BufReader<ChildStdout>>,
    file: &mut tokio::fs::File,
    log: &Path,
) -> Result<Option<String>> {
    tokio::time::timeout(START_WAIT, async {
        while let Some(line) = lines.next_line().await? {
            if let Some(rest) = line.strip_prefix(READY) {
                return Ok(rest.strip_prefix(SETUP_TOKEN).map(str::to_owned));
            }
            file.write_all(line.as_bytes()).await?;
            file.write_all(b"\n").await?;
        }
        Err(fail(&format!(
            "the gateway stopped before it was ready; see {}",
            log.display()
        )))
    })
    .await
    .map_err(|_| fail("the gateway did not start in time"))?
}

async fn setup_link(path: &Path, environment: &[(&'static str, String)]) -> Result<Option<String>> {
    let out = Command::new(path)
        .arg("setup-link")
        .env_clear()
        .envs(environment.iter().map(|(k, v)| (*k, v)))
        .stdin(Stdio::null())
        .output()
        .await?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .split_once("#token=")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .map(str::to_owned))
}

fn environment(
    services: &TestServices,
    mock: &str,
    settings: &Settings,
    addr: SocketAddr,
    metrics: SocketAddr,
) -> Vec<(&'static str, String)> {
    let mut all: Vec<(&'static str, String)> = ["PATH", "HOME", "LLVM_PROFILE_FILE", "TMPDIR"]
        .into_iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k, v)))
        .collect();
    all.extend([
        (
            "KAESO_PUBLIC_URL",
            format!("http://localhost:{}", addr.port()),
        ),
        ("KAESO_LISTEN", addr.to_string()),
        ("KAESO_METRICS_LISTEN", metrics.to_string()),
        (
            "KAESO_POSTGRES_URL",
            services.pg_url.expose_secret().to_owned(),
        ),
        (
            "KAESO_VALKEY_URL",
            services.valkey_url.expose_secret().to_owned(),
        ),
        ("KAESO_VALKEY_KEY_PREFIX", services.valkey_prefix.clone()),
        ("KAESO_MASTER_KEYS", MASTER_KEY.to_owned()),
        ("KAESO_MAIL_TRANSPORT", "log".to_owned()),
        ("KAESO_KPMR_SYNC", "false".to_owned()),
        ("KAESO_UPDATES_CHECK", "false".to_owned()),
        ("KAESO_PROVIDERS_OPENAI_BASE_URL", mock.to_owned()),
        ("KAESO_PROVIDERS_ANTHROPIC_BASE_URL", mock.to_owned()),
        (
            "KAESO_MCP_SERVERS_ALLOWED_NETWORKS",
            "127.0.0.0/8".to_owned(),
        ),
        (
            "KAESO_SERVER_MAX_CONNECTIONS",
            settings.max_connections.to_string(),
        ),
        (
            "KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT",
            format!("{}ms", settings.idle_timeout.as_millis()),
        ),
    ]);
    if settings.request_logs {
        all.push((
            "KAESO_CLICKHOUSE_URL",
            services.clickhouse_url.expose_secret().to_owned(),
        ));
        all.push((
            "KAESO_CLICKHOUSE_DATABASE",
            services.clickhouse_database.clone(),
        ));
    }
    all.extend(settings.environment.iter().cloned());
    all
}

impl Gateway {
    pub(crate) async fn start(
        services: &TestServices,
        mock: &str,
        settings: &Settings,
        log: &Path,
    ) -> Result<Gateway> {
        Gateway::start_on(services, mock, settings, log, free_ports).await
    }

    // The ports are free when they are chosen, and a connection of the load, whose own port comes
    // from the same range, can take one before the gateway listens.
    async fn start_on(
        services: &TestServices,
        mock: &str,
        settings: &Settings,
        log: &Path,
        mut ports: impl FnMut() -> Result<Ports>,
    ) -> Result<Gateway> {
        for _ in 0..STARTS {
            let started = Gateway::launch(services, mock, settings, log, ports()?).await?;
            if let Started::Ready(gateway) = started {
                return Ok(gateway);
            }
        }
        Err(fail(&format!(
            "the gateway found its port taken {STARTS} times; see {}",
            log.display()
        )))
    }

    async fn launch(
        services: &TestServices,
        mock: &str,
        settings: &Settings,
        log: &Path,
        [addr, metrics]: Ports,
    ) -> Result<Started> {
        let mut command = match &settings.program {
            #[cfg(feature = "gateway")]
            Program::Itself => {
                let mut command = Command::new(std::env::current_exe()?);
                command.arg("gateway");
                command
            }
            Program::Binary { path, cpus } => {
                let mut command = match cpus {
                    Some(cpus) => {
                        let mut taskset = Command::new("taskset");
                        taskset.args(["-c", cpus]).arg(path);
                        taskset
                    }
                    None => Command::new(path),
                };
                command.arg("serve");
                command
            }
        };
        let environment = environment(services, mock, settings, addr, metrics);
        command
            .env_clear()
            .envs(environment.iter().map(|(k, v)| (*k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn()?;
        let pid = child
            .id()
            .ok_or_else(|| fail("the gateway exited at once"))?;
        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| fail("no gateway output"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| fail("no gateway output"))?;
        let file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .await?;
        let lines = BufReader::new(stdout).lines();
        #[cfg(feature = "gateway")]
        let (lines, file, printed_token) = match settings.program {
            Program::Itself => {
                let (mut lines, mut file) = (lines, file);
                let token = ready_line(&mut lines, &mut file, log).await?;
                (lines, file, token)
            }
            Program::Binary { .. } => (lines, file, None),
        };
        let output = tokio::spawn(keep_output(lines, BufReader::new(stderr).lines(), file));
        let mut gateway = Gateway {
            child,
            stdin,
            terminate: matches!(settings.program, Program::Binary { .. }),
            #[cfg(feature = "gateway")]
            printed_token,
            environment,
            pid,
            addr,
            metrics,
        };
        if gateway.wait_ready().await? {
            return Ok(Started::Ready(gateway));
        }
        if matches!(
            tokio::time::timeout(Duration::from_secs(10), output).await,
            Ok(Ok(true))
        ) {
            return Ok(Started::PortTaken);
        }
        Err(fail(&format!(
            "the gateway stopped before it was ready; see {}",
            log.display()
        )))
    }

    pub(crate) async fn setup_token(&self, settings: &Settings) -> Result<String> {
        let token = match &settings.program {
            #[cfg(feature = "gateway")]
            Program::Itself => self.printed_token.clone(),
            Program::Binary { path, .. } => setup_link(path, &self.environment).await?,
        };
        token.ok_or_else(|| fail("the gateway printed no setup link"))
    }

    // Whether it answers; `false` when it stopped before it did. Its end is watched while it is
    // asked: whoever has its port instead may take the connection and never answer.
    async fn wait_ready(&mut self) -> Result<bool> {
        let deadline = Instant::now() + START_WAIT;
        let addr = self.addr;
        loop {
            let ready = async {
                let mut conn = connect(addr, None).await?;
                let resp = conn
                    .send(Call {
                        method: Method::GET,
                        path: "/healthz",
                        bearer: None,
                        origin: None,
                        cookie: None,
                        body: None,
                        headers: &[],
                    })
                    .await?;
                Ok::<_, crate::Error>(resp.status().is_success())
            };
            let ready = tokio::select! {
                biased;
                ended = self.child.wait() => {
                    ended?;
                    return Ok(false);
                }
                ready = ready => ready,
            };
            if matches!(ready, Ok(true)) {
                return Ok(true);
            }
            if Instant::now() > deadline {
                return Err(fail("the gateway did not answer /healthz in time"));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    pub(crate) async fn metrics(&self) -> Result<String> {
        let mut conn = connect(self.metrics, None).await?;
        let resp = conn
            .send(Call {
                method: Method::GET,
                path: "/metrics",
                bearer: None,
                origin: None,
                cookie: None,
                body: None,
                headers: &[],
            })
            .await?;
        let (_, _, body) = read_all(resp).await?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    pub(crate) async fn stop(mut self) -> Result<()> {
        drop(self.stdin.take());
        if self.terminate {
            // The shell's own `kill`: slim images have no program of that name.
            Command::new("sh")
                .args(["-c", "kill -TERM \"$0\"", &self.pid.to_string()])
                .status()
                .await?;
        }
        match tokio::time::timeout(Duration::from_secs(60), self.child.wait()).await {
            Ok(status) if status.as_ref().is_ok_and(|s| s.success()) => Ok(()),
            Ok(_) => Err(fail("the gateway stopped with an error")),
            Err(_) => {
                self.child.kill().await?;
                Err(fail("the gateway did not stop within a minute"))
            }
        }
    }
}

pub(crate) fn by_label(metrics: &str, name: &str, label: &str) -> BTreeMap<String, u64> {
    let prefix = format!("{name}{{");
    let key = format!("{label}=\"");
    let mut out = BTreeMap::new();
    for line in metrics.lines() {
        let Some((labels, value)) = line
            .strip_prefix(&prefix)
            .and_then(|rest| rest.split_once("} "))
        else {
            continue;
        };
        let Some(at) = labels.find(&key) else {
            continue;
        };
        let rest = labels.get(at + key.len()..).unwrap_or_default();
        let Some((name, _)) = rest.split_once('"') else {
            continue;
        };
        let Ok(value) = value.trim().parse::<f64>() else {
            continue;
        };
        *out.entry(name.to_owned()).or_default() += value as u64;
    }
    out
}

pub(crate) struct Platform {
    addr: SocketAddr,
    origin: String,
    pub(crate) cookie: Option<String>,
    pub(crate) org: String,
}

impl Platform {
    // Creates the owner and the organization with the setup link's token, and signs in.
    pub(crate) async fn set_up(addr: SocketAddr, token: &str) -> Result<Platform> {
        let mut p = Platform {
            addr,
            origin: format!("http://localhost:{}", addr.port()),
            cookie: None,
            org: String::new(),
        };
        p.call(
            Method::POST,
            "auth/setup",
            Some(json!({
                "token": token,
                "email": "owner@example.com",
                "name": "Owner",
                "org_name": "Benchmark",
                "password": PASSWORD,
            })),
        )
        .await?;
        let session = p.call(Method::GET, "auth/session", None).await?;
        p.org = text(&session, "/memberships/0/org_id")?;
        Ok(p)
    }

    pub(crate) async fn call(
        &mut self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value> {
        let mut conn = connect(self.addr, None).await?;
        let path = format!("/platform/v1/{path}");
        let resp = conn
            .send(Call {
                method,
                path: &path,
                bearer: None,
                origin: Some(&self.origin),
                cookie: self.cookie.as_deref(),
                body: body.map(|b| Bytes::from(b.to_string())),
                headers: &[],
            })
            .await?;
        let (status, headers, body) = read_all(resp).await?;
        for value in headers.get_all(SET_COOKIE) {
            let Ok(text) = value.to_str() else { continue };
            let pair = text.split(';').next().unwrap_or_default();
            if pair.starts_with("__Host-kaeso_session=") || pair.starts_with("kaeso_session=") {
                self.cookie = Some(pair.to_owned());
            }
        }
        if !(200..300).contains(&status) {
            return Err(fail(&format!(
                "{path} answered {status}: {}",
                String::from_utf8_lossy(&body)
            )));
        }
        if body.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&body)?)
    }
}

pub(crate) fn text(v: &Value, pointer: &str) -> Result<String> {
    v.pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| fail(&format!("no {pointer} in {v}")))
}

struct Keys {
    serving: String,
    slow: String,
    masked: String,
    portal: Portal,
}

async fn set_up(addr: SocketAddr, token: &str, mcp: &str) -> Result<Keys> {
    let mut p = Platform::set_up(addr, token).await?;
    let org = p.org.clone();
    let project = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects"),
            Some(json!({ "name": "Benchmark" })),
        )
        .await?;
    let project = text(&project, "/id")?;
    p.call(
        Method::POST,
        &format!("orgs/{org}/credentials"),
        Some(json!({ "provider": "openai", "name": "mock", "secret": "sk-bench-openai-credential-0001" })),
    )
    .await?;
    p.call(
        Method::POST,
        &format!("orgs/{org}/credentials"),
        Some(json!({ "provider": "anthropic", "name": "mock", "secret": "sk-ant-bench-anthropic-credential-0001" })),
    )
    .await?;
    let key = serving_key(&mut p, &org, &project).await?;
    p.call(
        Method::POST,
        &format!("orgs/{org}/projects/{project}/models"),
        Some(json!({ "provider": "anthropic", "model_id": LARGE_MODEL })),
    )
    .await?;
    agent_route(&mut p, &org, &project).await?;
    let slow = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects"),
            Some(json!({ "name": "Stalled apps" })),
        )
        .await?;
    let slow = text(&slow, "/id")?;
    // Slow streams send large deltas, and a project that logs content keeps every one Kaeso
    // delivered for the log; the memory check bounds what Kaeso buffers for a stalled app.
    p.call(
        Method::PATCH,
        &format!("orgs/{org}/projects/{slow}/logs/settings"),
        Some(json!({ "content_logging": false })),
    )
    .await?;
    let slow_key = serving_key(&mut p, &org, &slow).await?;
    let portal = portal(&mut p, &org, &project, mcp).await?;
    let masked = masked_key(&mut p, &org).await?;
    Ok(Keys {
        serving: key,
        slow: slow_key,
        masked,
        portal,
    })
}

// A project like the stalled apps' but for the built-in rules, every detector masking.
async fn masked_key(p: &mut Platform, org: &str) -> Result<String> {
    let project = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects"),
            Some(json!({ "name": "Built-in rules" })),
        )
        .await?;
    let project = text(&project, "/id")?;
    p.call(
        Method::PATCH,
        &format!("orgs/{org}/projects/{project}/logs/settings"),
        Some(json!({ "content_logging": false })),
    )
    .await?;
    let detectors: BTreeMap<&str, &str> = DETECTORS.iter().map(|d| (*d, "mask")).collect();
    let rules = p
        .call(
            Method::POST,
            &format!("orgs/{org}/guardrails"),
            Some(json!({
                "kind": "rules",
                "name": "Every detector",
                "rules": { "detectors": detectors, "mask_log": true, "restore": true },
            })),
        )
        .await?;
    p.call(
        Method::PUT,
        &format!("orgs/{org}/guardrails/projects"),
        Some(json!({ "project": project, "guardrails": [text(&rules, "/guardrail/id")?] })),
    )
    .await?;
    serving_key(p, org, &project).await
}

// A server without sign-in whose read-only tool the portal offers; Kaeso lists the tools in the
// background after the server is added.
pub(crate) async fn portal(
    p: &mut Platform,
    org: &str,
    project: &str,
    mcp: &str,
) -> Result<Portal> {
    p.call(
        Method::POST,
        &format!("orgs/{org}/mcp-servers"),
        Some(json!({ "handle": "bench", "name": "Bench", "url": mcp, "auth_method": "none", "projects": [project] })),
    )
    .await?;
    let mut tool = None;
    for _ in 0..100 {
        let tools = p
            .call(
                Method::GET,
                &format!("orgs/{org}/projects/{project}/tools"),
                None,
            )
            .await?;
        tool = tools
            .pointer("/data")
            .and_then(Value::as_array)
            .and_then(|all| all.iter().find(|t| t["name"] == "search_posts"))
            .map(|t| t["id"].clone());
        if tool.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let tool = tool.ok_or_else(|| fail("the MCP server's tools never appeared"))?;
    p.call(
        Method::PATCH,
        &format!("orgs/{org}/projects/{project}/tools"),
        Some(json!({ "tools": [{ "id": tool, "enabled": true }] })),
    )
    .await?;
    let key = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects/{project}/keys"),
            Some(json!({ "name": "portal", "tools": true })),
        )
        .await?;
    Ok(Portal {
        path: format!("/mcp/{project}"),
        key: text(&key, "/secret")?,
    })
}

// The alias the agent scenario asks for: a route of one step to the project's model.
async fn agent_route(p: &mut Platform, org: &str, project: &str) -> Result<()> {
    let models = p
        .call(
            Method::GET,
            &format!("orgs/{org}/projects/{project}/models"),
            None,
        )
        .await?;
    let model = models
        .pointer("/data")
        .and_then(Value::as_array)
        .and_then(|all| all.iter().find(|m| m["model_id"] == MODEL))
        .and_then(|m| m["id"].as_str())
        .ok_or_else(|| fail("the project's model is not in its catalogue"))?
        .to_owned();
    p.call(
        Method::POST,
        &format!("orgs/{org}/projects/{project}/aliases"),
        Some(json!({ "name": AGENT_MODEL, "route": { "type": "model", "model": model } })),
    )
    .await?;
    Ok(())
}

async fn serving_key(p: &mut Platform, org: &str, project: &str) -> Result<String> {
    p.call(
        Method::POST,
        &format!("orgs/{org}/projects/{project}/models"),
        Some(json!({ "provider": "openai", "model_id": MODEL })),
    )
    .await?;
    let key = p
        .call(
            Method::POST,
            &format!("orgs/{org}/projects/{project}/keys"),
            Some(json!({ "name": "bench" })),
        )
        .await?;
    text(&key, "/secret")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_are_summed_by_one_label() {
        let text = "# TYPE kaeso_stream_failures_total counter\n\
            kaeso_stream_failures_total{kind=\"client_stalled\",provider=\"openai\"} 4\n\
            kaeso_stream_failures_total{kind=\"timeout\",provider=\"openai\"} 1\n\
            kaeso_stream_failures_total{kind=\"timeout\",provider=\"anthropic\"} 2\n\
            kaeso_requests_total{kind=\"timeout\"} 9\n";
        let kinds = by_label(text, "kaeso_stream_failures_total", "kind");
        assert_eq!(
            kinds.into_iter().collect::<Vec<_>>(),
            [("client_stalled".to_owned(), 4), ("timeout".to_owned(), 3)]
        );
    }

    // Stands in for a built gateway: a script that ends with an error on some addresses, and
    // elsewhere runs until it is stopped.
    fn stand_in(name: &str, ends_on: &str, error: &str) -> (Settings, PathBuf) {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("kaeso-bench-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gateway");
        let script = format!(
            "#!/bin/sh\ncase \"$KAESO_LISTEN\" in {ends_on}) echo \"{error}\" >&2; exit 1;; esac\n\
             exec sleep 60\n"
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings {
            program: Program::Binary { path, cpus: None },
            idle_timeout: Duration::from_secs(1),
            max_connections: 1,
            request_logs: false,
            environment: Vec::new(),
        };
        (settings, dir)
    }

    // Answers `/healthz` where the stand-in would.
    fn answering() -> SocketAddr {
        use std::io::{Read as _, Write as _};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0; 1024]);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
            }
        });
        addr
    }

    #[tokio::test]
    async fn a_gateway_whose_port_was_taken_starts_on_another_and_other_ends_are_errors() {
        let services = TestServices::start_unmigrated().await;
        let held = TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = held.local_addr().unwrap();
        let metrics = free_ports().unwrap()[1];
        let free = answering();
        // What the system itself says, as the gateway passes it on.
        let refused = TcpListener::bind(taken).unwrap_err();
        let said = format!("Error: cannot listen on {taken}: {refused}");

        let (settings, dir) = stand_in("taken", &taken.to_string(), &said);
        let log = dir.join("gateway.log");
        let mut choices = vec![[free, metrics], [taken, metrics]];
        let gateway = Gateway::start_on(&services, "http://mock", &settings, &log, || {
            Ok(choices.pop().unwrap())
        })
        .await
        .unwrap();
        assert_eq!(gateway.addr, free);
        assert!(std::fs::read_to_string(&log).unwrap().contains(&said));
        drop(gateway);

        for (error, times, why) in [
            (said.as_str(), STARTS, "found its port taken 5 times"),
            (
                "Error: the database is gone",
                1,
                "stopped before it was ready",
            ),
        ] {
            let (settings, _) = stand_in("taken", "*", error);
            let mut starts = 0;
            let ended = Gateway::start_on(&services, "http://mock", &settings, &log, || {
                starts += 1;
                Ok([taken, metrics])
            })
            .await;
            let ended = ended.err().unwrap().to_string();
            assert!(ended.contains(why), "{ended}");
            assert_eq!(starts, times, "{error}");
        }
        let _ = std::fs::remove_dir_all(dir);
        services.cleanup().await;
    }
}

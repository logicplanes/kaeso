#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::process::Command;

const TOKEN: &str = "kso_at_test";
const ORG: &str = "org_northwind";
const PROJECT: &str = "proj_checkout";

#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    body: Value,
}

#[derive(Clone, Default)]
struct Mock {
    seen: Arc<Mutex<Vec<Seen>>>,
    keys: Arc<Mutex<u32>>,
    archived: Arc<Mutex<Vec<String>>>,
    checks: Arc<Mutex<Vec<String>>>,
    refuse_checks: Arc<std::sync::atomic::AtomicBool>,
    checks_unavailable: Arc<std::sync::atomic::AtomicBool>,
    others_keys: Arc<std::sync::atomic::AtomicBool>,
    narrowed: Arc<Mutex<std::collections::HashMap<String, Vec<String>>>>,
    // Milliseconds the answer to a new key and to a key's check takes.
    slow_keys: Arc<std::sync::atomic::AtomicU64>,
    slow_checks: Arc<std::sync::atomic::AtomicU64>,
    // An instance of 0.12.2: it names its zone, and refuses to be told whose day a key ends on.
    before_zones: Arc<std::sync::atomic::AtomicBool>,
    // The key is made, but its answer never arrives.
    lose_answer: Arc<std::sync::atomic::AtomicBool>,
    slow_archive: Arc<std::sync::atomic::AtomicU64>,
    refuse_archive: Arc<std::sync::atomic::AtomicBool>,
    // What the instance says of its model API's address; an older gateway doesn't name one.
    api_url: Arc<Mutex<Option<Value>>>,
}

impl Mock {
    fn calls(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.method != "GET")
            .map(|s| {
                format!(
                    "{} {}",
                    s.method,
                    s.path.trim_start_matches("/platform/v1/")
                )
            })
            .collect()
    }

    fn bodies(&self, path_end: &str) -> Vec<Value> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.method == "POST" && s.path.ends_with(path_end))
            .map(|s| s.body.clone())
            .collect()
    }
}

fn page(items: Value) -> Value {
    json!({ "data": items, "has_more": false, "next_cursor": null })
}

async fn answer(
    State(mock): State<Mock>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let seen = Seen {
        method: method.to_string(),
        path: uri.path().to_owned(),
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    };
    let path = seen.path.clone();
    if path == "/platform/v1/auth/methods" {
        let mut methods = json!({ "password": true, "setup_required": false });
        if let Some(url) = mock.api_url.lock().unwrap().clone() {
            methods["api_url"] = url;
        }
        let mut reply = axum::Json(methods).into_response();
        if mock.before_zones.load(std::sync::atomic::Ordering::SeqCst) {
            let zone = "Europe/Berlin".parse().unwrap();
            reply.headers_mut().insert("kaeso-time-zone", zone);
        }
        return reply;
    }
    let wait = if path.ends_with("/keys") {
        &mock.slow_keys
    } else {
        &mock.slow_checks
    };
    let wait = wait.load(std::sync::atomic::Ordering::SeqCst);
    // The model APIs, as each tool asks them for its models with its key.
    if path == "/v1/models" || path == "/v1beta/models" {
        let key = ["x-api-key", "x-goog-api-key", "authorization"]
            .iter()
            .find_map(|h| headers.get(*h).and_then(|v| v.to_str().ok()))
            .unwrap_or_default()
            .trim_start_matches("Bearer ")
            .to_owned();
        if key.is_empty() {
            return (StatusCode::UNAUTHORIZED, "{}").into_response();
        }
        mock.checks.lock().unwrap().push(format!("{path} {key}"));
        tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
        let id = key.replace("sk-kso-secret-", "key_");
        if mock
            .checks_unavailable
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return (StatusCode::SERVICE_UNAVAILABLE, "{}").into_response();
        }
        let refused = mock.refuse_checks.load(std::sync::atomic::Ordering::SeqCst)
            || !key.starts_with("sk-kso-secret-")
            || mock.archived.lock().unwrap().contains(&id);
        if refused {
            return (
                StatusCode::UNAUTHORIZED,
                axum::Json(json!({ "error": { "message": "This key is archived." } })),
            )
                .into_response();
        }
        let ids: Vec<String> = match mock.narrowed.lock().unwrap().get(&id) {
            Some(only) => only.clone(),
            None => vec!["claude-sonnet-5-5".into(), "gpt-5.6".into()],
        };
        let data: Vec<Value> = ids.iter().map(|i| json!({ "id": i })).collect();
        let gemini: Vec<Value> = ids
            .iter()
            .map(|i| json!({ "name": format!("models/{i}") }))
            .collect();
        return axum::Json(json!({ "data": data, "models": gemini })).into_response();
    }
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if bearer != format!("Bearer {TOKEN}") {
        return (StatusCode::UNAUTHORIZED, "{}").into_response();
    }
    mock.seen.lock().unwrap().push(seen.clone());
    if method == Method::POST && path.ends_with("/archive") {
        let wait = mock.slow_archive.load(std::sync::atomic::Ordering::SeqCst);
        tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
    }
    if method == Method::POST && path.ends_with("/keys") {
        tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
    }
    let keys = format!("/platform/v1/orgs/{ORG}/projects/{PROJECT}/keys");
    let reply = match (method.as_str(), path.as_str()) {
        ("GET", "/platform/v1/me/memberships") => page(json!([
            { "org_id": ORG, "org_name": "Northwind Labs", "org_state": "active", "role": { "kind": "builtin", "id": "developer", "name": "Developer" } }
        ])),
        ("GET", p) if p == format!("/platform/v1/orgs/{ORG}/projects") => page(json!([
            { "id": PROJECT, "name": "Checkout assistant", "created_at": "2026-01-15T09:00:00Z", "archived_at": null }
        ])),
        ("GET", p) if p == format!("/platform/v1/orgs/{ORG}/projects/{PROJECT}/models") => {
            page(json!([
                { "id": "mod_sonnet", "model_id": "claude-sonnet-5-5", "delisted_at": null, "effective": { "display_name": "Claude Sonnet 5.5", "output_modalities": ["text"] } },
                { "id": "mod_gpt", "model_id": "gpt-5.6", "delisted_at": null, "effective": { "display_name": "GPT-5.6", "output_modalities": ["text"] } },
                { "id": "mod_embed", "model_id": "text-embedding-3-small", "delisted_at": null, "effective": { "display_name": "Embeddings", "output_modalities": ["embedding"] } },
            ]))
        }
        ("POST", p)
            if p == keys
                && mock.before_zones.load(std::sync::atomic::Ordering::SeqCst)
                && seen.body.get("time_zone").is_some() =>
        {
            let error = json!({ "type": "invalid_request", "param": "time_zone",
                "message": "`time_zone` is not a field of this request." });
            let refused = axum::Json(json!({ "error": error }));
            return (StatusCode::BAD_REQUEST, refused).into_response();
        }
        ("POST", p) if p == keys => {
            let mut n = mock.keys.lock().unwrap();
            *n += 1;
            if mock.lose_answer.load(std::sync::atomic::Ordering::SeqCst) {
                return (StatusCode::BAD_GATEWAY, "").into_response();
            }
            if let Some(models) = seen.body["models"].as_array() {
                let ids = models
                    .iter()
                    .map(|m| match m.as_str().unwrap() {
                        "mod_gpt" => "gpt-5.6".to_owned(),
                        _ => "claude-sonnet-5-5".to_owned(),
                    })
                    .collect();
                mock.narrowed
                    .lock()
                    .unwrap()
                    .insert(format!("key_{n}"), ids);
            }
            json!({
                "id": format!("key_{n}"),
                "name": seen.body["name"],
                "secret": format!("sk-kso-secret-{n}"),
                "redacted": format!("sk-kso-…000{n}"),
            })
        }
        // Archiving a key of one's own needs no project right.
        ("POST", p) if p.starts_with("/platform/v1/me/keys/") && p.ends_with("/archive") => {
            if mock
                .refuse_archive
                .load(std::sync::atomic::Ordering::SeqCst)
            {
                return (StatusCode::FORBIDDEN, "{}").into_response();
            }
            let id = p.trim_end_matches("/archive").rsplit('/').next().unwrap();
            mock.archived.lock().unwrap().push(id.to_owned());
            json!({})
        }
        ("GET", p) if p.starts_with("/platform/v1/me/keys/") => {
            if mock.others_keys.load(std::sync::atomic::Ordering::SeqCst) {
                return (StatusCode::NOT_FOUND, "{}").into_response();
            }
            let id = p.rsplit('/').next().unwrap();
            let n = id.trim_start_matches("key_");
            let state = if mock.archived.lock().unwrap().iter().any(|a| a == id) {
                "archived"
            } else {
                "active"
            };
            json!({ "id": id, "name": "Codex · ada-laptop", "redacted": format!("sk-kso-…et-{n}"),
                    "project_id": PROJECT, "state": state, "expires_at": "2099-01-01T00:00:00Z" })
        }
        ("POST", p) if p.starts_with(&keys) && p.ends_with("/archive") => {
            return (StatusCode::FORBIDDEN, "{}").into_response();
        }
        ("GET", "/platform/v1/me") => {
            json!({ "id": "user_ada", "email": "ada@example.com", "name": "Ada" })
        }
        ("GET", p) if p == format!("/platform/v1/orgs/{ORG}/projects/{PROJECT}/limits") => {
            page(json!([
                { "kind": "request_budget", "period": "day", "subject": { "type": "key", "id": "key_1" }, "used": "16", "amount": "20",
                  "currency": null, "models": [], "providers": [], "resets_at": "2099-01-01T00:00:00Z" },
                { "kind": "spend_budget", "period": "month", "subject": { "type": "project", "id": PROJECT }, "used": "5", "amount": "50",
                  "currency": "USD", "models": [], "providers": [], "resets_at": "2099-01-01T00:00:00Z" },
            ]))
        }
        _ => return (StatusCode::NOT_FOUND, "{}").into_response(),
    };
    axum::Json(reply).into_response()
}

struct Stand {
    dir: PathBuf,
    home: PathBuf,
    mock: Mock,
    origin: String,
}

async fn stand(name: &str) -> Stand {
    let mock = Mock::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(answer).with_state(mock.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    let dir = std::env::temp_dir().join(format!("kaeso-cli-setup-{name}-{}", uuid::Uuid::now_v7()));
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let stand = Stand {
        dir,
        home,
        mock,
        origin,
    };
    let added = stand.run(&["instance", "add", &stand.origin.clone()]).await;
    assert_eq!(added.code, 0, "{}", added.err);
    stand
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Ran {
    fn of(output: Output) -> Ran {
        Ran {
            code: output.status.code().unwrap(),
            out: String::from_utf8(output.stdout).unwrap(),
            err: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.out)
            .unwrap_or_else(|_| panic!("not JSON: {}\n{}", self.out, self.err))
    }
}

fn kaeso(dir: &Path, home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kaeso"));
    command
        .args(args)
        .env_clear()
        .env("KAESO_CONFIG_DIR", dir.join("config"))
        .env("KAESO_CREDENTIAL_STORE", "file")
        .env("KAESO_TOKEN", TOKEN)
        .env("KAESO_LANG", "en")
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("HOSTNAME", "ada-laptop.example.com")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command
}

impl Stand {
    async fn run(&self, args: &[&str]) -> Ran {
        Ran::of(kaeso(&self.dir, &self.home, args).output().await.unwrap())
    }

    async fn run_in(&self, cwd: &Path, args: &[&str]) -> Ran {
        let mut command = kaeso(&self.dir, &self.home, args);
        command
            .current_dir(cwd)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default());
        Ran::of(command.output().await.unwrap())
    }

    fn read(&self, rest: &str) -> Option<String> {
        std::fs::read_to_string(self.home.join(rest)).ok()
    }
}

#[tokio::test]
async fn setup_gives_each_tool_a_key_of_its_own_writes_its_settings_and_undo_puts_everything_back()
{
    let s = stand("all").await;
    std::fs::create_dir_all(s.home.join(".claude")).unwrap();
    let before = "{\n  \"theme\": \"dark\"\n}\n";
    std::fs::write(s.home.join(".claude/settings.json"), before).unwrap();

    let ran = s
        .run(&[
            "setup",
            "claude-code",
            "codex",
            "opencode",
            "gemini-cli",
            "--json",
        ])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let out = ran.json();
    assert_eq!(out["project"], PROJECT);
    assert_eq!(out["tools"].as_array().unwrap().len(), 4);
    assert_eq!(out["tools"][0]["key"]["name"], "Claude Code · ada-laptop");
    assert!(
        !ran.out.contains("sk-kso-secret"),
        "the reply shows only the redacted key"
    );

    let made = s.mock.bodies("/keys");
    assert_eq!(made.len(), 4);
    assert_eq!(
        made[1],
        json!({ "name": "Codex · ada-laptop", "expires_in_days": 90 })
    );

    let claude: Value = serde_json::from_str(&s.read(".claude/settings.json").unwrap()).unwrap();
    assert_eq!(claude["theme"], "dark");
    assert_eq!(claude["env"]["ANTHROPIC_BASE_URL"], s.origin.as_str());
    let helper = claude["apiKeyHelper"].as_str().unwrap();
    assert!(helper.ends_with("setup key claude-code"), "{helper}");
    assert!(!s.read(".claude/settings.json").unwrap().contains("sk-kso"));

    let codex = s.read(".codex/config.toml").unwrap();
    assert!(codex.contains("model_provider = \"kaeso\""), "{codex}");
    assert!(
        codex.contains(&format!("base_url = \"{}/v1\"", s.origin)),
        "{codex}"
    );
    assert!(!codex.contains("sk-kso"));
    assert!(
        !codex.contains("web_search"),
        "web search stays as Codex has it"
    );

    let opencode: Value =
        serde_json::from_str(&s.read(".config/opencode/opencode.json").unwrap()).unwrap();
    let provider = &opencode["provider"]["kaeso"];
    assert_eq!(provider["options"]["baseURL"], format!("{}/v1", s.origin));
    assert_eq!(
        provider["models"],
        json!({ "claude-sonnet-5-5": { "name": "Claude Sonnet 5.5" }, "gpt-5.6": { "name": "GPT-5.6" } }),
        "chat models only"
    );
    assert_eq!(opencode["model"], "kaeso/claude-sonnet-5-5");
    let key_file = provider["options"]["apiKey"].as_str().unwrap();
    let key_file = key_file.trim_start_matches("{file:").trim_end_matches('}');
    assert_eq!(
        std::fs::read_to_string(key_file).unwrap(),
        "sk-kso-secret-3"
    );

    let env = s.read(".gemini/.env").unwrap();
    assert!(env.contains("GEMINI_API_KEY=sk-kso-secret-4"));
    assert!(env.contains(&format!("GOOGLE_GEMINI_BASE_URL={}", s.origin)));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&s.home.join(".gemini/.env")), 0o600);
        assert_eq!(mode(Path::new(key_file)), 0o600);
    }

    // The tool gets its key through a pipe, as Claude Code and Codex call the helper.
    let key = s.run(&["setup", "key", "codex"]).await;
    assert_eq!(
        (key.code, key.out.as_str()),
        (0, "sk-kso-secret-2\n"),
        "{}",
        key.err
    );
    let none = s
        .run(&["setup", "key", "claude-code", "--instance", "elsewhere"])
        .await;
    assert_ne!(none.code, 0);

    let undone = s.run(&["setup", "--undo", "--json"]).await;
    assert_eq!(undone.code, 0, "{}", undone.err);
    assert_eq!(
        std::fs::read_to_string(s.home.join(".claude/settings.json")).unwrap(),
        before
    );
    for gone in [".codex", ".config/opencode", ".gemini"] {
        assert!(!s.home.join(gone).exists(), "{gone}");
    }
    assert!(!Path::new(key_file).exists());
    let archived: Vec<String> = s
        .mock
        .calls()
        .into_iter()
        .filter(|c| c.ends_with("/archive"))
        .collect();
    assert_eq!(archived.len(), 4, "{archived:?}");
    assert!(
        archived.iter().all(|c| c.starts_with("POST me/keys/")),
        "{archived:?}"
    );
    let after_undo = s.run(&["setup", "key", "codex"]).await;
    assert_eq!(
        after_undo.code, 6,
        "the key is gone with the setup: {}",
        after_undo.err
    );
}

fn shown(rest: &str) -> String {
    if cfg!(windows) {
        format!("%USERPROFILE%\\{}", rest.replace('/', "\\"))
    } else {
        format!("~/{rest}")
    }
}

#[tokio::test]
async fn a_dry_run_shows_the_settings_and_makes_no_key() {
    let s = stand("dry").await;
    let ran = s.run(&["setup", "codex", "--dry-run"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        ran.out
            .contains(&format!("{} (would create):", shown(".codex/config.toml"))),
        "{}",
        ran.out
    );
    assert!(ran.out.contains("[model_providers.kaeso]"));
    assert!(s.mock.bodies("/keys").is_empty());
    assert!(!s.home.join(".codex").exists());

    let json = s.run(&["setup", "codex", "--dry-run", "--json"]).await;
    assert_eq!(json.code, 0, "{}", json.err);
    let planned = &json.json()["tools"][0];
    assert_eq!(planned["tool"], "codex");
    assert_eq!(planned["dry_run"], true);
    let change = &planned["changes"][0];
    assert_eq!(change["shown"], shown(".codex/config.toml"));
    assert_eq!(change["creates"], true);
    assert!(
        change["sets"]
            .as_str()
            .is_some_and(|s| s.contains("[model_providers.kaeso]")),
        "{planned}"
    );
    assert!(!s.home.join(".codex").exists());
}

#[tokio::test]
async fn at_an_older_instance_a_tools_key_ends_on_a_day_of_utc_and_kaeso_says_so() {
    let s = stand("older-zone").await;
    let older = &s.mock.before_zones;
    older.store(true, std::sync::atomic::Ordering::SeqCst);
    let ran = s.run(&["setup", "codex", "--expires", "2027-03-31"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        s.mock.bodies("/keys").last().unwrap(),
        &json!({ "name": "Codex · ada-laptop", "expires_on": "2027-03-31" })
    );
    assert!(
        ran.err.contains("ends when its day starts in UTC"),
        "{}",
        ran.err
    );
    assert_eq!(*s.mock.keys.lock().unwrap(), 1, "one key is made");
    assert_eq!(s.mock.bodies("/keys").len(), 2, "and asked for twice");
}

#[tokio::test]
async fn a_key_for_some_models_and_a_set_expiry_go_to_the_instance_as_asked() {
    let s = stand("narrow").await;
    let ran = s
        .run(&[
            "setup",
            "codex",
            "--models",
            "gpt-5.6",
            "--expires",
            "2027-03-31",
            "--no-web-search",
        ])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        s.mock.bodies("/keys")[0],
        json!({ "name": "Codex · ada-laptop", "expires_on": "2027-03-31", "models": ["mod_gpt"] })
    );
    assert!(
        s.read(".codex/config.toml")
            .unwrap()
            .contains("web_search = \"disabled\"")
    );

    let unknown = s.run(&["setup", "codex", "--models", "gpt-9"]).await;
    assert_eq!(unknown.code, 6, "{}", unknown.err);
    assert!(
        unknown
            .err
            .contains("The project has no model called \"gpt-9\"."),
        "{}",
        unknown.err
    );
    let bad = s.run(&["setup", "codex", "--expires", "45"]).await;
    assert_eq!(bad.code, 2);
}

#[tokio::test]
async fn without_a_tool_on_the_machine_it_says_how_to_name_one() {
    let s = stand("none").await;
    let ran = s.run(&["setup"]).await;
    assert_eq!(ran.code, 6, "{}", ran.err);
    assert!(
        ran.err.contains("Found no coding tool on this machine."),
        "{}",
        ran.err
    );
    assert!(s.mock.bodies("/keys").is_empty());
}

#[tokio::test]
async fn one_tools_broken_settings_never_stop_the_others() {
    let s = stand("broken").await;
    std::fs::create_dir_all(s.home.join(".claude")).unwrap();
    let claude = "{ \"theme\": ";
    std::fs::write(s.home.join(".claude/settings.json"), claude).unwrap();
    std::fs::create_dir_all(s.home.join(".config/opencode")).unwrap();
    let opencode = "{\n  \"theme\": \"dark\",\n  \"provider\": {\"kaeso\": \"mine\"}\n}\n";
    std::fs::write(s.home.join(".config/opencode/opencode.json"), opencode).unwrap();

    let ran = s.run(&["setup", "claude-code", "codex", "opencode"]).await;
    assert_eq!(ran.code, 1, "{}\n{}", ran.out, ran.err);
    assert!(
        ran.out.contains(&format!(
            "✗ Claude Code isn't set up: {} isn't valid JSON (line 1, column 12), so kaeso leaves it alone.",
            shown(".claude/settings.json")
        )),
        "{}",
        ran.out
    );
    assert!(
        ran.out.contains("Codex now uses Checkout assistant"),
        "{}",
        ran.out
    );
    assert!(
        ran.out.contains(&format!(
            "✗ OpenCode isn't set up: {} sets provider.kaeso to something other than an object (line 3, column 16)",
            shown(".config/opencode/opencode.json")
        )),
        "{}",
        ran.out
    );
    assert!(
        ran.err.contains("2 of 3 tools couldn't be set up."),
        "{}",
        ran.err
    );
    assert_eq!(s.mock.bodies("/keys").len(), 1, "a key for Codex alone");
    assert_eq!(s.read(".claude/settings.json").unwrap(), claude);
    assert_eq!(s.read(".config/opencode/opencode.json").unwrap(), opencode);
    assert!(
        s.read(".codex/config.toml")
            .unwrap()
            .contains("model_provider = \"kaeso\"")
    );

    let json = s.run(&["setup", "claude-code", "opencode", "--json"]).await;
    assert_eq!(json.code, 1, "{}", json.err);
    let tools = json.json()["tools"].clone();
    assert_eq!(tools[0]["tool"], "claude-code");
    assert_eq!(tools[0]["outcome"], "failed");
    assert_eq!(tools[0]["error"]["code"], "failed");
    assert_eq!(
        (
            tools[0]["error"]["line"].clone(),
            tools[0]["error"]["column"].clone()
        ),
        (json!(1), json!(12))
    );
    assert!(
        tools[0]["error"]["file"]
            .as_str()
            .unwrap()
            .ends_with("settings.json")
    );
    assert_eq!(tools[1]["outcome"], "failed");
    assert_eq!(
        (
            tools[1]["error"]["line"].clone(),
            tools[1]["error"]["column"].clone()
        ),
        (json!(3), json!(16))
    );
    let error: Value = serde_json::from_str(&json.err).unwrap();
    assert_eq!(error["error"]["exit_code"], 1);

    let undone = s.run(&["setup", "--undo"]).await;
    assert_eq!(undone.code, 0, "{}", undone.err);
    assert!(!s.home.join(".codex").exists());
    assert_eq!(s.read(".claude/settings.json").unwrap(), claude);
    assert_eq!(s.read(".config/opencode/opencode.json").unwrap(), opencode);
}

#[tokio::test]
async fn tools_not_on_the_machine_are_named_as_skipped() {
    let s = stand("skipped").await;
    std::fs::create_dir_all(s.home.join(".claude")).unwrap();
    let ran = s.run(&["setup"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        ran.out
            .contains("Not found on this machine: Codex, OpenCode, Gemini CLI."),
        "{}",
        ran.out
    );
    let json = s.run(&["setup", "--json", "--dry-run"]).await;
    let tools = json.json()["tools"].clone();
    assert_eq!(tools[0]["outcome"], "planned");
    assert_eq!(
        tools[1],
        json!({ "tool": "codex", "outcome": "skipped", "reason": "not_found" })
    );
}

#[tokio::test]
async fn a_dry_run_shows_only_what_kaeso_sets_never_the_files_other_secrets() {
    let s = stand("masked").await;
    std::fs::create_dir_all(s.home.join(".claude")).unwrap();
    std::fs::write(
        s.home.join(".claude/settings.json"),
        "{\"env\": {\"GITHUB_TOKEN\": \"ghp_mine0000\"}, \"model\": \"opus\"}",
    )
    .unwrap();
    let ran = s.run(&["setup", "claude-code", "--dry-run"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("ANTHROPIC_BASE_URL"), "{}", ran.out);
    assert!(
        !ran.out.contains("ghp_mine0000") && !ran.out.contains("opus"),
        "{}",
        ran.out
    );

    std::fs::create_dir_all(s.home.join(".config/opencode")).unwrap();
    std::fs::write(
        s.home.join(".config/opencode/opencode.jsonc"),
        "{ // mine\n}",
    )
    .unwrap();
    let commented = s.run(&["setup", "opencode", "--dry-run"]).await;
    assert_eq!(commented.code, 0, "{}", commented.err);
    assert!(
        commented.out.contains(&format!(
            "{} (would add):",
            shown(".config/opencode/opencode.jsonc")
        )),
        "{}",
        commented.out
    );
    assert!(commented.out.contains("\"baseURL\""), "{}", commented.out);
    assert!(s.mock.bodies("/keys").is_empty());
}

#[tokio::test]
async fn a_repositorys_setup_keeps_its_own_key_beside_yours() {
    let s = stand("repo").await;
    let repo = s.home.join("src/shop");
    std::fs::create_dir_all(&repo).unwrap();
    let git = std::process::Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["init", "-q"])
        .status();
    assert!(git.unwrap().success());
    let mine = s.run(&["setup", "codex"]).await;
    assert_eq!(mine.code, 0, "{}", mine.err);
    let ran = s.run_in(&repo, &["setup", "codex", "--repo"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("git doesn't ignore"), "{}", ran.out);
    let config = std::fs::read_to_string(repo.join(".codex/config.toml")).unwrap();
    assert!(config.contains("\"--slot\""), "{config}");
    let slot = config
        .split('"')
        .find(|part| part.starts_with("codex@"))
        .unwrap_or_else(|| panic!("{config}"))
        .to_owned();

    let theirs = s.run(&["setup", "key", "codex", "--slot", &slot]).await;
    assert_eq!(theirs.out, "sk-kso-secret-2\n", "{}", theirs.err);
    let yours = s.run(&["setup", "key", "codex"]).await;
    assert_eq!(yours.out, "sk-kso-secret-1\n", "{}", yours.err);

    let undone = s.run_in(&repo, &["setup", "--undo", "--repo"]).await;
    assert_eq!(undone.code, 0, "{}", undone.err);
    assert_eq!(
        s.run(&["setup", "key", "codex", "--slot", &slot])
            .await
            .code,
        6
    );
    assert_eq!(
        s.run(&["setup", "key", "codex"]).await.out,
        "sk-kso-secret-1\n"
    );
}

#[tokio::test]
async fn the_administrators_settings_need_no_sign_in_or_project() {
    let s = stand("managed").await;
    let ran = s.run(&["setup", "--managed", "--dry-run"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("ANTHROPIC_BASE_URL"), "{}", ran.out);
    assert!(
        s.mock.seen.lock().unwrap().is_empty(),
        "no call that needs a sign-in"
    );
}

async fn not_kaeso() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, Router::new()).await });
    address
}

const FILES: [&str; 4] = [
    ".claude/settings.json",
    ".codex/config.toml",
    ".config/opencode/opencode.json",
    ".gemini/.env",
];

#[tokio::test]
async fn tools_move_to_the_model_apis_own_address_and_keep_their_keys() {
    let s = stand("moves").await;
    let api = Mock {
        checks: Arc::default(),
        ..s.mock.clone()
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(answer).with_state(api.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    let tools = ["setup", "claude-code", "codex", "opencode", "gemini-cli"];

    for nothing_of_its_own in [None, Some(Value::Null), Some(json!(s.origin))] {
        *s.mock.api_url.lock().unwrap() = nothing_of_its_own;
        let ran = s.run(&tools).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(!ran.out.contains("sends its requests to"), "{}", ran.out);
        for file in FILES {
            assert!(s.read(file).unwrap().contains(&s.origin), "{file}");
        }
    }
    let codex = s.home.join(".codex/config.toml");
    let elsewhere = "\n[model_providers.other]\nbase_url = \"https://other.example.com/v1\"\n";
    let with_another = s.read(".codex/config.toml").unwrap() + elsewhere;
    std::fs::write(&codex, with_another).unwrap();

    // An address that isn't ready yet moves no tool.
    for (named, said) in [
        ("http://127.0.0.1:1".to_owned(), "127.0.0.1:1"),
        (
            format!("{}/", not_kaeso().await),
            "doesn't answer as one (404)",
        ),
    ] {
        *s.mock.api_url.lock().unwrap() = Some(json!(named));
        let ran = s.run(&[&tools[..], &["--force"]].concat()).await;
        assert_ne!(ran.code, 0, "{}", ran.out);
        assert!(ran.err.contains(said), "{}", ran.err);
        for file in FILES {
            assert!(s.read(file).unwrap().contains(&s.origin), "{file}");
        }
    }

    *s.mock.api_url.lock().unwrap() = Some(json!(address));
    let asked_here = s.mock.checks.lock().unwrap().len();
    let planned = s.run(&["setup", "claude-code", "--dry-run"]).await;
    assert!(planned.out.contains(&address), "{}", planned.out);
    let forced = [&tools[..], &["--force", "--json"]].concat();
    let moved = s.run(&forced).await;
    assert_eq!(moved.code, 0, "{}", moved.err);
    for t in moved.json()["tools"].as_array().unwrap() {
        assert_eq!(t["outcome"], "set_up", "{t}");
        assert_eq!(t["key"]["reused"], true, "{t}");
        assert_eq!(t["replaces"], json!([]), "{t}");
        assert_eq!(t["overridden_by"], json!([]), "{t}");
        assert_eq!(t["check"], json!({ "ok": true, "models": 2 }), "{t}");
    }
    for file in FILES {
        let text = s.read(file).unwrap();
        assert!(text.contains(&address), "{file}: {text}");
        assert!(!text.contains(&s.origin), "{file}: {text}");
    }
    assert!(s.read(".codex/config.toml").unwrap().contains(elsewhere));
    assert_eq!(
        s.mock.checks.lock().unwrap().len(),
        asked_here,
        "the keys are checked at the model API's address"
    );
    assert_eq!(api.checks.lock().unwrap().len(), 4);
    // A repository's own settings at the address before it still win, so they are named.
    let repo = s.home.join("src/shop");
    std::fs::create_dir_all(repo.join(".claude")).unwrap();
    std::fs::write(
        repo.join(".claude/settings.json"),
        format!(r#"{{"env": {{"ANTHROPIC_BASE_URL": "{}"}}}}"#, s.origin),
    )
    .unwrap();
    let again = s.run_in(&repo, &tools).await;
    assert!(
        again.out.contains("already uses Checkout assistant"),
        "{}",
        again.out
    );
    assert!(
        again
            .out
            .contains("settings.json sets env.ANTHROPIC_BASE_URL"),
        "{}",
        again.out
    );

    let undone = s.run(&["setup", "--undo"]).await;
    assert_eq!(undone.code, 0, "{}", undone.err);
    for file in FILES {
        assert_eq!(s.read(file), None, "{file}");
    }
}

#[tokio::test]
async fn a_new_setup_says_where_a_tool_sends_its_requests() {
    let s = stand("own-address").await;
    *s.mock.api_url.lock().unwrap() = Some(json!("https://llm.example.com"));
    let ran = s.run(&["setup", "--managed", "--dry-run"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        ran.out
            .contains(r#""ANTHROPIC_BASE_URL": "https://llm.example.com""#),
        "{}",
        ran.out
    );
    *s.mock.api_url.lock().unwrap() = Some(json!("http://llm.example.com"));
    let ran = s.run(&["setup", "codex"]).await;
    assert_ne!(ran.code, 0, "{}", ran.out);
    assert!(
        ran.err
            .contains("names an address for its model API that kaeso can't use"),
        "{}",
        ran.err
    );
    assert_eq!(s.mock.calls(), Vec::<String>::new(), "no key is made");
}

#[tokio::test]
async fn claude_codes_status_line_shows_the_binding_budget_and_keeps_one_the_person_has() {
    let s = stand("status").await;
    let ran = s.run(&["setup", "claude-code"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let claude: Value = serde_json::from_str(&s.read(".claude/settings.json").unwrap()).unwrap();
    let command = claude["statusLine"]["command"].as_str().unwrap();
    assert!(command.ends_with("status --line claude-code"), "{command}");

    let line = s.run(&["setup", "status", "--line", "claude-code"]).await;
    assert_eq!(line.code, 0, "{}", line.err);
    assert!(
        line.out.contains("Kaeso · 80 % of today's 20 requests"),
        "{:?}",
        line.out
    );
    assert!(
        line.out.starts_with("\u{1b}[33m"),
        "a warning at 80 %: {:?}",
        line.out
    );
    let asked = |s: &Stand| {
        s.mock
            .seen
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.path.ends_with("/limits"))
            .count()
    };
    let before = asked(&s);
    s.run(&["setup", "status", "--line", "claude-code"]).await;
    assert_eq!(
        asked(&s),
        before,
        "the last answer is reused for 30 seconds"
    );

    let overview = s.run(&["setup", "status"]).await;
    assert!(
        overview
            .out
            .contains("Claude Code: Kaeso · 80 % of today's 20 requests"),
        "{}",
        overview.out
    );

    let other = stand("status-kept").await;
    std::fs::create_dir_all(other.home.join(".claude")).unwrap();
    std::fs::write(
        other.home.join(".claude/settings.json"),
        "{\"statusLine\": {\"type\": \"command\", \"command\": \"echo mine\"}}",
    )
    .unwrap();
    let kept = other.run(&["setup", "claude-code"]).await;
    assert!(
        kept.out.contains("Your status line stays as it was"),
        "{}",
        kept.out
    );
    let claude: Value =
        serde_json::from_str(&other.read(".claude/settings.json").unwrap()).unwrap();
    assert_eq!(claude["statusLine"]["command"], "echo mine");
    let chained = other
        .run(&["setup", "claude-code", "--chain-status-line"])
        .await;
    assert_eq!(chained.code, 0, "{}", chained.err);
    let claude: Value =
        serde_json::from_str(&other.read(".claude/settings.json").unwrap()).unwrap();
    assert!(
        claude["statusLine"]["command"]
            .as_str()
            .unwrap()
            .ends_with("--then 'echo mine'")
    );
    let undone = other.run(&["setup", "--undo"]).await;
    assert_eq!(undone.code, 0, "{}", undone.err);
    assert_eq!(
        other.read(".claude/settings.json").unwrap(),
        "{\"statusLine\": {\"type\": \"command\", \"command\": \"echo mine\"}}"
    );
}

#[tokio::test]
async fn running_setup_again_keeps_a_working_key_and_changes_nothing() {
    let s = stand("again").await;
    let tools = [
        "setup",
        "claude-code",
        "codex",
        "opencode",
        "gemini-cli",
        "--json",
    ];
    let first = s.run(&tools).await;
    assert_eq!(first.code, 0, "{}", first.err);
    let first = first.json();
    for t in first["tools"].as_array().unwrap() {
        assert_eq!(t["outcome"], "set_up", "{t}");
        assert_eq!(t["check"], json!({ "ok": true, "models": 2 }), "{t}");
    }
    let checks = s.mock.checks.lock().unwrap().clone();
    assert_eq!(
        checks,
        [
            "/v1/models sk-kso-secret-1",
            "/v1/models sk-kso-secret-2",
            "/v1/models sk-kso-secret-3",
            "/v1beta/models sk-kso-secret-4",
        ],
        "one request per tool, in the tool's own format"
    );
    let files = || {
        [
            ".claude/settings.json",
            ".codex/config.toml",
            ".config/opencode/opencode.json",
            ".gemini/.env",
        ]
        .map(|f| s.read(f).unwrap())
    };
    let written = files();

    let again = s.run(&tools).await;
    assert_eq!(again.code, 0, "{}", again.err);
    let again = again.json();
    for t in again["tools"].as_array().unwrap() {
        assert_eq!(t["outcome"], "unchanged", "{t}");
        assert_eq!(t["key"]["reused"], true, "{t}");
    }
    assert_eq!(files(), written, "nothing changed");
    assert_eq!(s.mock.bodies("/keys").len(), 4, "no new key");
    assert!(
        s.mock.archived.lock().unwrap().is_empty(),
        "no key archived"
    );
    let text = s.run(&["setup", "codex"]).await;
    assert!(
        text.out
            .contains("Codex already uses Checkout assistant on 127.0.0.1"),
        "{}",
        text.out
    );
    assert!(
        text.out
            .contains("Checked: the key works and can call 2 models."),
        "{}",
        text.out
    );

    // A key archived in the console, or one asked for other models, is replaced.
    s.mock.archived.lock().unwrap().push("key_2".into());
    let replaced = s.run(&["setup", "codex", "--json"]).await;
    assert_eq!(replaced.json()["tools"][0]["key"]["id"], "key_5");
    let narrowed = s
        .run(&["setup", "opencode", "--models", "gpt-5.6", "--json"])
        .await;
    assert_eq!(narrowed.json()["tools"][0]["key"]["id"], "key_6");
    assert!(
        s.mock
            .archived
            .lock()
            .unwrap()
            .contains(&"key_3".to_owned())
    );
    let again = s
        .run(&["setup", "opencode", "--models", "gpt-5.6", "--json"])
        .await;
    assert_eq!(
        again.json()["tools"][0]["key"]["id"],
        "key_7",
        "--models always makes a key"
    );
    let everything = s.run(&["setup", "opencode", "--json"]).await;
    assert_eq!(
        everything.json()["tools"][0]["key"]["id"],
        "key_8",
        "a key for some models isn't kept for settings that list them all"
    );
    assert_eq!(
        std::fs::read_to_string(
            s.read(".config/opencode/opencode.json")
                .unwrap()
                .split("{file:")
                .nth(1)
                .unwrap()
                .split('}')
                .next()
                .unwrap()
        )
        .unwrap(),
        "sk-kso-secret-8"
    );

    // An instance that doesn't answer for a moment is no reason to replace a key.
    s.mock
        .checks_unavailable
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let busy = s.run(&["setup", "codex", "--json"]).await;
    let busy = busy.json();
    assert_eq!(busy["tools"][0]["outcome"], "unchanged");
    assert_eq!(busy["tools"][0]["check"]["status"], 503);
    s.mock
        .checks_unavailable
        .store(false, std::sync::atomic::Ordering::SeqCst);

    // Another person signed in on this machine gets a key of their own.
    s.mock
        .others_keys
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let other = s.run(&["setup", "codex", "--json"]).await;
    assert_eq!(other.json()["tools"][0]["key"]["reused"], false);
    let all = format!("{}{}", other.out, other.err);
    assert!(!all.contains("sk-kso-secret"), "{all}");
}

#[tokio::test]
async fn a_key_the_instance_refuses_and_settings_that_win_elsewhere_are_named() {
    let s = stand("wins").await;
    let repo = s.home.join("src/shop");
    std::fs::create_dir_all(repo.join(".claude")).unwrap();
    let git = std::process::Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["init", "-q"])
        .status();
    assert!(git.unwrap().success());
    std::fs::write(
        repo.join(".claude/settings.json"),
        r#"{"env": {"ANTHROPIC_BASE_URL": "https://gw.example.com"}}"#,
    )
    .unwrap();
    s.mock
        .refuse_checks
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let ran = s.run_in(&repo, &["setup", "claude-code", "--yes"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        ran.out.contains(&format!(
            "Note: {} sets env.ANTHROPIC_BASE_URL, which Claude Code uses instead of these settings there.",
            shown("src/shop/.claude/settings.json")
        )),
        "{}",
        ran.out
    );
    assert!(
        ran.out
            .contains("Note: a request with the key was refused (401): This key is archived."),
        "{}",
        ran.out
    );
    let json = s.run_in(&repo, &["setup", "claude-code", "--json"]).await;
    let tool = &json.json()["tools"][0];
    assert_eq!(
        tool["overridden_by"][0]["setting"],
        "env.ANTHROPIC_BASE_URL"
    );
    assert_eq!(tool["check"]["status"], 401);
    assert_eq!(tool["key"]["reused"], false, "a refused key isn't kept");
}

#[cfg(unix)]
mod ctrl_c {
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use super::*;

    async fn until(what: &str, reached: impl Fn() -> bool) {
        for _ in 0..400 {
            if reached() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("never reached: {what}");
    }

    fn interrupt(child: &tokio::process::Child) {
        let sent = std::process::Command::new("kill")
            .args(["-INT", &child.id().unwrap().to_string()])
            .status();
        assert!(sent.unwrap().success());
    }

    fn set_up_two(stand: &Stand) -> tokio::process::Child {
        kaeso(&stand.dir, &stand.home, &["setup", "claude-code", "codex"])
            .spawn()
            .unwrap()
    }

    fn key_asked(stand: &Stand) -> bool {
        !stand.mock.bodies("/keys").is_empty()
    }

    #[tokio::test]
    async fn while_a_key_is_made_archives_it_again_and_changes_no_file() {
        let stand = stand("stop-making").await;
        stand.mock.slow_keys.store(3000, Ordering::SeqCst);
        let child = set_up_two(&stand);
        until("the first key", || key_asked(&stand)).await;
        interrupt(&child);
        let ran = Ran::of(child.wait_with_output().await.unwrap());
        assert_eq!(ran.code, 11, "{}", ran.err);
        assert_eq!(*stand.mock.archived.lock().unwrap(), ["key_1"]);
        assert_eq!(stand.mock.bodies("/keys").len(), 1, "Codex gets no key");
        assert_eq!(stand.read(".claude/settings.json"), None);
        assert_eq!(stand.read(".codex/config.toml"), None);
        assert!(
            ran.out
                .contains("Claude Code isn't set up: stopped before its settings were written.")
                && ran.out.contains("Stopped before: Codex."),
            "{}",
            ran.out
        );
        assert!(
            ran.err.contains("Stopping as soon as the key"),
            "{}",
            ran.err
        );
        assert!(!ran.err.contains("may be left"), "{}", ran.err);
    }

    #[tokio::test]
    async fn names_a_key_it_could_not_archive_with_the_command_that_does() {
        let stand = stand("stop-refused").await;
        stand.mock.slow_keys.store(3000, Ordering::SeqCst);
        stand.mock.refuse_archive.store(true, Ordering::SeqCst);
        let child = set_up_two(&stand);
        until("the first key", || key_asked(&stand)).await;
        interrupt(&child);
        let ran = Ran::of(child.wait_with_output().await.unwrap());
        assert_eq!(ran.code, 11, "{}", ran.err);
        assert!(
            ran.out
                .contains("`kaeso key archive key_1 --mine` archives it"),
            "{}",
            ran.out
        );
    }

    #[tokio::test]
    async fn twice_ends_at_once_and_names_the_key_that_may_be_left() {
        let stand = stand("stop-twice").await;
        stand.mock.slow_keys.store(20_000, Ordering::SeqCst);
        let mut child = set_up_two(&stand);
        until("the first key", || key_asked(&stand)).await;
        twice(&mut child, "`kaeso key archive ID --mine` archives it").await;
    }

    #[tokio::test]
    async fn after_the_settings_are_written_still_tells_what_was_set_up() {
        let stand = stand("stop-check").await;
        stand.mock.slow_checks.store(10_000, Ordering::SeqCst);
        let child = set_up_two(&stand);
        until("the check of the key", || {
            !stand.mock.checks.lock().unwrap().is_empty()
        })
        .await;
        interrupt(&child);
        let ended = tokio::time::timeout(Duration::from_secs(5), child.wait_with_output()).await;
        let ran = Ran::of(ended.unwrap().unwrap());
        assert_eq!(ran.code, 11, "{}", ran.err);
        assert!(stand.mock.archived.lock().unwrap().is_empty());
        assert!(stand.read(".claude/settings.json").is_some());
        assert!(
            ran.out.contains("✓ Claude Code")
                && ran.out.contains("Undo it with `kaeso setup --undo`.")
                && ran.out.contains("Stopped before: Codex."),
            "{}",
            ran.out
        );
    }

    fn run_one(stand: &Stand, args: &[&str]) -> tokio::process::Child {
        kaeso(&stand.dir, &stand.home, args).spawn().unwrap()
    }

    fn archive_asked(stand: &Stand) -> bool {
        stand.mock.calls().iter().any(|c| c.ends_with("/archive"))
    }

    #[tokio::test]
    async fn on_the_only_tool_still_exits_as_stopped() {
        let stand = stand("stop-one").await;
        stand.mock.slow_checks.store(10_000, Ordering::SeqCst);
        let child = run_one(&stand, &["setup", "codex"]);
        until("the check of the key", || {
            !stand.mock.checks.lock().unwrap().is_empty()
        })
        .await;
        interrupt(&child);
        let ran = Ran::of(child.wait_with_output().await.unwrap());
        assert_eq!(ran.code, 11, "{}", ran.err);
        assert!(ran.out.contains("✓ Codex"), "{}", ran.out);
    }

    #[tokio::test]
    async fn twice_while_the_replaced_key_is_archived_names_that_key() {
        let stand = stand("stop-replaced").await;
        let first = stand.run(&["setup", "codex"]).await;
        assert_eq!(first.code, 0, "{}", first.err);
        stand.mock.slow_archive.store(20_000, Ordering::SeqCst);
        let mut child = run_one(&stand, &["setup", "codex", "--expires", "30"]);
        until("the archive of the first key", || archive_asked(&stand)).await;
        twice(&mut child, "`kaeso key archive key_1 --mine` archives it").await;
    }

    #[tokio::test]
    async fn during_undo_finishes_the_tool_it_is_at_or_names_its_key() {
        let stand = stand("stop-undo").await;
        let first = stand.run(&["setup", "claude-code", "codex"]).await;
        assert_eq!(first.code, 0, "{}", first.err);
        stand.mock.slow_archive.store(3000, Ordering::SeqCst);
        let child = run_one(&stand, &["setup", "--undo"]);
        until("the archive of the first key", || archive_asked(&stand)).await;
        interrupt(&child);
        let ran = Ran::of(child.wait_with_output().await.unwrap());
        assert_eq!(ran.code, 11, "{}", ran.err);
        assert_eq!(stand.mock.archived.lock().unwrap().len(), 1);
        assert!(
            ran.out.contains("settings are back as they were.")
                && ran.out.contains("Stopped before "),
            "{}",
            ran.out
        );
        stand.mock.slow_archive.store(20_000, Ordering::SeqCst);
        let asked = stand.mock.calls().len();
        let mut child = run_one(&stand, &["setup", "--undo"]);
        until("the archive of the other key", || {
            stand.mock.calls().len() > asked
        })
        .await;
        twice(&mut child, " --mine` archives it").await;
    }

    async fn twice(child: &mut tokio::process::Child, named: &str) {
        interrupt(child);
        let mut err = tokio::io::BufReader::new(child.stderr.take().unwrap());
        let mut said = String::new();
        tokio::io::AsyncBufReadExt::read_line(&mut err, &mut said)
            .await
            .unwrap();
        assert!(said.contains("Ctrl+C once more stops now"), "{said}");
        interrupt(child);
        let ended = tokio::time::timeout(Duration::from_secs(5), child.wait()).await;
        assert_eq!(ended.unwrap().unwrap().code(), Some(11));
        let mut rest = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut err, &mut rest)
            .await
            .unwrap();
        assert!(rest.contains("Stopped.") && rest.contains(named), "{rest}");
    }
}

#[tokio::test]
async fn a_key_whose_answer_never_came_is_named_too() {
    let stand = stand("lost-answer").await;
    stand
        .mock
        .lose_answer
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let ran = stand.run(&["setup", "codex"]).await;
    assert_ne!(ran.code, 0);
    assert!(
        ran.out
            .contains("A key named \"Codex · ada-laptop\" that nothing uses may be left"),
        "{}",
        ran.out
    );
}

#[tokio::test]
async fn a_replaced_key_that_cant_be_archived_is_named() {
    let stand = stand("replaced-left").await;
    assert_eq!(stand.run(&["setup", "codex"]).await.code, 0);
    stand
        .mock
        .refuse_archive
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let ran = stand.run(&["setup", "codex", "--expires", "30"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        ran.out
            .contains("`kaeso key archive key_1 --mine` archives it"),
        "{}",
        ran.out
    );
}

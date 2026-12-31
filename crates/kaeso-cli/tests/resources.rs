#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

const TOKEN: &str = "kso_at_test";

#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    query: String,
    body: Value,
}

struct Answer {
    status: u16,
    kind: &'static str,
    body: String,
}

fn ok(body: Value) -> Answer {
    Answer {
        status: 200,
        kind: "application/json",
        body: body.to_string(),
    }
}

fn empty() -> Answer {
    Answer {
        status: 204,
        kind: "application/json",
        body: String::new(),
    }
}

fn text(kind: &'static str, body: &str) -> Answer {
    Answer {
        status: 200,
        kind,
        body: body.to_owned(),
    }
}

fn refused(status: u16, code: &str, message: &str) -> Answer {
    Answer {
        status,
        kind: "application/json",
        body: json!({ "error": { "type": "invalid_request", "code": code, "message": message } })
            .to_string(),
    }
}

fn page(items: Value) -> Answer {
    ok(json!({ "data": items, "has_more": false, "next_cursor": null }))
}

type Rule = Arc<dyn Fn(&Seen) -> Option<Answer> + Send + Sync>;

#[derive(Clone)]
struct Mock {
    seen: Arc<Mutex<Vec<Seen>>>,
    rule: Rule,
    // The time zone every answer names, as an instance's does.
    zone: Arc<Mutex<Option<&'static str>>>,
}

impl Mock {
    fn in_zone(&self, zone: &'static str) {
        *self.zone.lock().unwrap() = Some(zone);
    }

    fn calls(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|s| !s.path.ends_with("/auth/methods"))
            .map(|s| {
                let query = if s.query.is_empty() {
                    String::new()
                } else {
                    format!("?{}", s.query)
                };
                format!(
                    "{} {}{query}",
                    s.method,
                    s.path.trim_start_matches("/platform/v1/")
                )
            })
            .collect()
    }

    fn last(&self) -> Seen {
        self.seen.lock().unwrap().last().cloned().unwrap()
    }

    fn forget(&self) {
        self.seen.lock().unwrap().clear();
    }
}

async fn answer(
    State(mock): State<Mock>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let zone = *mock.zone.lock().unwrap();
    let mut reply = answer_to(&mock, &method, &uri, &headers, &body);
    if let Some(zone) = zone {
        reply
            .headers_mut()
            .insert("kaeso-time-zone", zone.parse().unwrap());
    }
    reply
}

fn answer_to(
    mock: &Mock,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    body: &Bytes,
) -> Response {
    let seen = Seen {
        method: method.to_string(),
        path: uri.path().to_owned(),
        query: uri.query().unwrap_or_default().to_owned(),
        body: serde_json::from_slice(body).unwrap_or(Value::Null),
    };
    if seen.path == "/platform/v1/auth/methods" {
        return axum::Json(json!({ "password": true, "setup_required": false })).into_response();
    }
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let reply = if bearer == format!("Bearer {TOKEN}") {
        (mock.rule)(&seen).unwrap_or_else(|| refused(404, "not_found", "Nothing is here."))
    } else {
        refused(401, "unauthenticated", "Sign in first.")
    };
    mock.seen.lock().unwrap().push(seen);
    (
        StatusCode::from_u16(reply.status).unwrap(),
        [(header::CONTENT_TYPE, reply.kind)],
        reply.body,
    )
        .into_response()
}

const ORG: &str = "org_northwind";
const PROJECT: &str = "prj_console";

fn org_path(rest: &str) -> String {
    format!("/platform/v1/orgs/{ORG}/{rest}")
}

fn project_path(rest: &str) -> String {
    format!("/platform/v1/orgs/{ORG}/projects/{PROJECT}/{rest}")
}

// One organization with one project, so no command needs --org or --project.
fn scope(seen: &Seen) -> Option<Answer> {
    match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", "/platform/v1/me/memberships") => Some(page(json!([
            { "org_id": ORG, "org_name": "Northwind", "org_state": "active", "role": { "kind": "builtin", "id": "owner", "name": "Owner" } }
        ]))),
        ("GET", path) if path == format!("/platform/v1/orgs/{ORG}/projects") => Some(page(json!([
            { "id": PROJECT, "name": "Console", "created_at": "2026-01-15T09:00:00Z", "archived_at": null }
        ]))),
        _ => None,
    }
}

struct Stand {
    dir: std::path::PathBuf,
    mock: Mock,
}

async fn stand(
    name: &str,
    rule: impl Fn(&Seen) -> Option<Answer> + Send + Sync + 'static,
) -> Stand {
    let mock = Mock {
        seen: Arc::default(),
        rule: Arc::new(move |seen| rule(seen).or_else(|| scope(seen))),
        zone: Arc::default(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(answer).with_state(mock.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    let dir = std::env::temp_dir().join(format!("kaeso-cli-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let stand = Stand { dir, mock };
    let added = stand.run(&["instance", "add", &origin]).await;
    assert_eq!(added.code, 0, "{}", added.err);
    stand.mock.forget();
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

    fn error(&self) -> Value {
        serde_json::from_str::<Value>(&self.err)
            .unwrap_or_else(|_| panic!("not JSON: {}", self.err))["error"]
            .clone()
    }
}

fn kaeso(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kaeso"));
    command
        .args(args)
        .env_clear()
        .env("KAESO_CONFIG_DIR", dir)
        .env("KAESO_CREDENTIAL_STORE", "file")
        .env("KAESO_TOKEN", TOKEN)
        .env("KAESO_LANG", "en")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // `cargo llvm-cov` counts the lines the command ran only when it knows where to write them.
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    // Windows can't open a socket without it.
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command
}

impl Stand {
    async fn run(&self, args: &[&str]) -> Ran {
        Ran::of(kaeso(&self.dir, args).output().await.unwrap())
    }

    async fn run_in(&self, lang: &str, args: &[&str]) -> Ran {
        Ran::of(
            kaeso(&self.dir, args)
                .env("KAESO_LANG", lang)
                .output()
                .await
                .unwrap(),
        )
    }

    async fn fed(&self, input: &str, args: &[&str]) -> Ran {
        let mut child = kaeso(&self.dir, args)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).await.unwrap();
        drop(stdin);
        Ran::of(child.wait_with_output().await.unwrap())
    }
}

fn key(id: &str, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "redacted": "sk-kso-AbCdEf…wxyz",
        "state": "active",
        "access": "inference",
        "owner": { "kind": "user", "id": "usr_ada" },
        "allowed_networks": [],
        "created_at": "2026-02-01T10:00:00Z",
        "last_used_at": null,
        "expires_at": "2027-02-01T10:00:00Z"
    })
}

const SECRET: &str = "sk-kso-AbCdEfGhIjKlMnOpQrStUvWxYz012345";

fn keys(seen: &Seen) -> Option<Answer> {
    let list = project_path("keys");
    match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", p) if p == list => Some(page(json!([key("key_1", "Laptop"), key("key_2", "CI")]))),
        ("GET", p) if p == format!("{list}/key_1") => Some(ok(key("key_1", "Laptop"))),
        ("POST", p) if p == list => Some(ok(
            json!({ "key": key("key_3", "Deploy"), "secret": SECRET }),
        )),
        ("POST", p) if p == format!("{list}/key_1/archive") => {
            let mut archived = key("key_1", "Laptop");
            archived["state"] = json!("archived");
            Some(ok(archived))
        }
        _ => None,
    }
}

#[tokio::test]
async fn a_key_of_ones_own_is_archived_without_the_right_to_manage_the_projects_keys() {
    let stand = stand("key-mine", |seen| {
        let key = json!({ "id": "key_7", "name": "Codex", "state": "archived" });
        match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", "/platform/v1/me/keys") => Some(page(json!([key]))),
            ("POST", "/platform/v1/me/keys/key_7/archive") => Some(ok(key)),
            _ => None,
        }
    })
    .await;
    let ran = stand
        .run(&["key", "archive", "codex", "--mine", "--yes"])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        stand.mock.calls(),
        ["GET me/keys?limit=100", "POST me/keys/key_7/archive"]
    );
    let gone = stand
        .run(&["key", "archive", "other", "--mine", "--yes"])
        .await;
    assert!(
        gone.err.contains("`kaeso key list --mine` shows"),
        "{}",
        gone.err
    );
}

#[tokio::test]
async fn a_list_is_a_table_for_people_and_an_object_for_scripts() {
    let stand = stand("list", keys).await;

    let table = stand.run(&["key", "list"]).await;
    assert_eq!(table.code, 0, "{}", table.err);
    let lines: Vec<&str> = table.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", table.out);
    for head in ["NAME", "KEY", "STATE", "LAST USED", "EXPIRES", "ID"] {
        assert!(lines[0].contains(head), "{}", table.out);
    }
    assert!(lines[1].starts_with("Laptop"), "{}", table.out);
    assert!(lines[1].contains("sk-kso-AbCdEf…wxyz"), "{}", table.out);
    assert!(lines[1].contains("2027-02-01"), "{}", table.out);
    assert!(lines[1].ends_with("key_1"), "{}", table.out);
    assert_eq!(
        stand.mock.calls(),
        [
            "GET me/memberships",
            &format!("GET orgs/{ORG}/projects?limit=2"),
            &format!("GET orgs/{ORG}/projects/{PROJECT}/keys?limit=100"),
        ]
    );

    let json = stand.run(&["key", "list", "--json"]).await;
    assert_eq!(json.code, 0, "{}", json.err);
    assert_eq!(json.err, "");
    let data = json.json();
    assert_eq!(data["keys"][0], key("key_1", "Laptop"));
    assert_eq!(data["keys"][1]["id"], "key_2");
    assert_eq!(data["next_cursor"], Value::Null);
    assert_eq!(data["organization"], ORG);
    assert_eq!(data["project"], PROJECT);

    let german = stand.run_in("de", &["key", "list"]).await;
    assert!(german.out.starts_with("NAME"), "{}", german.out);
    assert!(german.out.contains("SCHLÜSSEL"), "{}", german.out);
    let chinese = stand.run_in("zh-CN", &["key", "list"]).await;
    assert!(chinese.out.contains("密钥"), "{}", chinese.out);
}

#[tokio::test]
async fn control_characters_in_an_answer_never_reach_the_terminal() {
    let name = "Laptop\u{1b}]0;mine\u{7}\n\u{9b}2J";
    let stand = stand("control", move |seen| {
        let list = project_path("keys");
        match seen.path.as_str() {
            p if p == list => Some(page(json!([key("key_1", name)]))),
            p if p == format!("{list}/key_1") => {
                Some(refused(404, "not_found", &format!("No key {name}.")))
            }
            _ => None,
        }
    })
    .await;
    let steers = |text: &str| text.contains(|c: char| c.is_control() && c != '\n');

    let table = stand.run(&["key", "list"]).await;
    assert_eq!(table.code, 0, "{}", table.err);
    assert_eq!(table.out.lines().count(), 2, "{:?}", table.out);
    assert!(table.out.contains("Laptop"), "{:?}", table.out);
    assert!(!steers(&table.out), "{:?}", table.out);

    let json = stand.run(&["key", "list", "--json"]).await;
    assert!(!steers(&json.out), "{:?}", json.out);
    assert_eq!(
        json.json()["keys"][0]["name"],
        name,
        "a script gets it whole"
    );

    let gone = stand.run(&["key", "show", "key_1"]).await;
    assert_ne!(gone.code, 0);
    assert!(gone.err.contains("Laptop"), "{:?}", gone.err);
    assert!(!steers(&gone.err), "{:?}", gone.err);
}

#[tokio::test]
async fn a_list_stops_at_the_limit_and_says_how_to_go_on() {
    let stand = stand("pages", |seen| {
        if seen.method != "GET" || seen.path != project_path("keys") {
            return None;
        }
        let after = seen.query.contains("after=c2");
        Some(ok(if after {
            json!({ "data": [key("key_3", "Third")], "has_more": false, "next_cursor": null })
        } else {
            json!({ "data": [key("key_1", "First"), key("key_2", "Second")], "has_more": true, "next_cursor": "c2" })
        }))
    })
    .await;

    let all = stand.run(&["key", "list", "--json"]).await;
    let all = all.json();
    let ids: Vec<&str> = all["keys"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|k| k["id"].as_str())
        .collect();
    assert_eq!(ids, ["key_1", "key_2", "key_3"]);

    let some = stand.run(&["key", "list", "--limit", "2"]).await;
    assert_eq!(some.code, 0, "{}", some.err);
    assert_eq!(some.out.lines().count(), 4, "{}", some.out);
    assert!(some.out.contains("--after c2"), "{}", some.out);
    let some = stand.run(&["key", "list", "--limit", "2", "--json"]).await;
    assert_eq!(some.json()["next_cursor"], "c2");
    assert_eq!(some.err, "");

    stand.mock.forget();
    let rest = stand.run(&["key", "list", "--after", "c2"]).await;
    assert!(rest.out.contains("Third"), "{}", rest.out);
    assert!(stand.mock.last().query.contains("after=c2"));
}

#[tokio::test]
async fn an_empty_list_says_so_and_is_an_empty_array_as_json() {
    let stand = stand("empty", |seen| {
        (seen.path == project_path("keys")).then(|| page(json!([])))
    })
    .await;
    let none = stand.run(&["key", "list"]).await;
    assert_eq!(none.code, 0);
    assert_eq!(none.out.trim(), "There is nothing to list.");
    assert_eq!(
        stand.run(&["key", "list", "--json"]).await.json()["keys"],
        json!([])
    );
}

#[tokio::test]
async fn a_thing_is_found_by_its_name_or_its_id() {
    let stand = stand("show", keys).await;

    let named = stand.run(&["key", "show", "Laptop"]).await;
    assert_eq!(named.code, 0, "{}", named.err);
    assert!(named.out.contains("NAME"), "{}", named.out);
    assert!(named.out.contains("Laptop"), "{}", named.out);
    assert!(named.out.contains("key_1"), "{}", named.out);
    assert!(!named.out.contains(SECRET));

    stand.mock.forget();
    let by_id = stand.run(&["key", "show", "key_1", "--json"]).await;
    assert_eq!(by_id.json(), key("key_1", "Laptop"));
    assert_eq!(
        stand.mock.last().path,
        format!("{}/key_1", project_path("keys"))
    );

    let missing = stand.run(&["key", "show", "Nope"]).await;
    assert_eq!(missing.code, 6, "{}", missing.err);
    assert!(missing.err.contains("\"Nope\""), "{}", missing.err);
    assert!(missing.err.contains("kaeso key list"), "{}", missing.err);
    let missing = stand.run(&["key", "show", "Nope", "--json"]).await;
    assert_eq!(missing.out, "");
    assert_eq!(missing.error()["code"], "not_found");
    assert_eq!(missing.error()["exit_code"], 6);
}

#[tokio::test]
async fn a_new_secret_is_shown_once_and_apart_from_the_rest() {
    let stand = stand("secret", keys).await;

    let made = stand
        .run(&[
            "key",
            "create",
            "Deploy",
            "--expires-in-days",
            "30",
            "--models",
            "a,b",
        ])
        .await;
    assert_eq!(made.code, 0, "{}", made.err);
    assert_eq!(made.out.matches(SECRET).count(), 1, "{}", made.out);
    assert!(!made.err.contains(SECRET), "{}", made.err);
    assert!(made.out.contains("can't be read again"), "{}", made.out);
    assert_eq!(
        stand.mock.last().body,
        json!({ "name": "Deploy", "expires_in_days": 30, "models": ["a", "b"] })
    );

    let made = stand.run(&["key", "create", "Deploy", "--json"]).await;
    assert_eq!(made.err, "");
    assert_eq!(made.json()["secret"], SECRET);
    assert_eq!(made.json()["key"]["id"], "key_3");

    for args in [
        &["key", "list"][..],
        &["key", "show", "Laptop"],
        &["key", "list", "--json"],
    ] {
        let seen = stand.run(args).await;
        assert!(!seen.out.contains(SECRET) && !seen.err.contains(SECRET));
    }
}

#[tokio::test]
async fn a_keys_end_is_given_as_days_a_day_or_never() {
    let stand = stand("key-expires", keys).await;
    for (given, sent) in [
        ("30", json!({ "name": "Deploy", "expires_in_days": 30 })),
        (
            "2027-03-31",
            json!({ "name": "Deploy", "expires_on": "2027-03-31" }),
        ),
        ("never", json!({ "name": "Deploy" })),
    ] {
        let made = stand
            .run(&["key", "create", "Deploy", "--expires", given])
            .await;
        assert_eq!(made.code, 0, "{given}: {}", made.err);
        assert_eq!(stand.mock.last().body, sent, "{given}");
    }

    stand.mock.forget();
    for args in [
        &["--expires", "45"][..],
        &["--expires", "30", "--expires-on", "2027-03-31"],
    ] {
        let refused = stand
            .run(&[&["key", "create", "Deploy"], args].concat())
            .await;
        assert_eq!(refused.code, 2, "{args:?}: {}", refused.err);
        assert!(
            !stand.mock.calls().iter().any(|c| c.starts_with("POST")),
            "{args:?}"
        );
    }
}

#[tokio::test]
async fn a_destructive_command_asks_first_and_takes_yes_from_scripts() {
    let stand = stand("confirm", keys).await;
    let archive = format!("POST orgs/{ORG}/projects/{PROJECT}/keys/key_1/archive");

    let unasked = stand.run(&["key", "archive", "Laptop"]).await;
    assert_eq!(unasked.code, 2, "{}", unasked.err);
    assert!(unasked.err.contains("--yes"), "{}", unasked.err);
    assert!(!stand.mock.calls().contains(&archive));

    let unasked = stand.run(&["key", "archive", "Laptop", "--json"]).await;
    assert_eq!(unasked.code, 2);
    assert_eq!(unasked.error()["code"], "usage");
    assert!(!stand.mock.calls().contains(&archive));

    let done = stand.run(&["key", "archive", "Laptop", "--yes"]).await;
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains("Archived."), "{}", done.out);
    assert!(done.out.contains("archived"), "{}", done.out);
    assert!(stand.mock.calls().contains(&archive));

    let done = stand
        .run(&["key", "archive", "key_1", "--yes", "--json"])
        .await;
    assert_eq!(done.json()["state"], "archived");
}

#[tokio::test]
async fn a_delete_answers_with_what_went() {
    let stand = stand("delete", |seen| {
        let one = org_path("roles/role_1");
        match (seen.method.as_str(), seen.path.as_str()) {
            ("DELETE", p) if p == one => Some(empty()),
            _ => None,
        }
    })
    .await;
    let gone = stand.run(&["role", "delete", "role_1", "--yes"]).await;
    assert_eq!(gone.code, 0, "{}", gone.err);
    assert_eq!(gone.out.trim(), "✓ Deleted.");
    let gone = stand
        .run(&["role", "delete", "role_1", "--yes", "--json"])
        .await;
    assert_eq!(gone.json(), json!({ "deleted": true, "id": "role_1" }));
}

// A newer Kaeso saved it: the gateway lists it apart, and deleting is all it can do with it.
#[tokio::test]
async fn an_alias_the_gateway_cannot_read_is_deleted_by_its_name() {
    let stand = stand("unreadable", |seen| {
        let (all, one) = (project_path("aliases"), project_path("aliases/alias_2"));
        match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", p) if p == all => Some(ok(json!({
                "data": [{ "id": "alias_1", "name": "fast" }], "has_more": false, "next_cursor": null,
                "unreadable": [{ "id": "alias_2", "name": "private", "models": [] }],
            }))),
            ("DELETE", p) if p == one => Some(empty()),
            _ => scope(seen),
        }
    })
    .await;
    let gone = stand
        .run(&["alias", "delete", "private", "--yes", "--json"])
        .await;
    assert_eq!(gone.code, 0, "{}", gone.err);
    assert_eq!(gone.json(), json!({ "deleted": true, "id": "alias_2" }));
}

#[tokio::test]
async fn what_no_sign_in_can_do_is_said_before_any_request() {
    let stand = stand("in-console", |seen| {
        match (seen.method.as_str(), seen.path.as_str()) {
            ("DELETE", p) if p == org_path("webhooks/whk_1") => Some(empty()),
            _ => scope(seen),
        }
    })
    .await;
    for args in [
        &[
            "webhook",
            "create",
            "Ops",
            "--url",
            "https://hooks.example.com",
            "--events",
            "spikes",
        ][..],
        &["webhook", "update", "Ops", "--enabled", "false"],
        &["webhook", "test", "Ops"],
        &["webhook", "secret", "Ops"],
        &["webhook", "delete", "Ops"],
    ] {
        let ran = stand.run(args).await;
        assert_eq!(ran.code, 5, "{args:?}: {}", ran.err);
        assert!(
            ran.err.contains("it's done in the console")
                && ran
                    .err
                    .contains("(Settings › your organization › Webhooks)")
                && ran.err.contains("KAESO_TOKEN to a platform key"),
            "{args:?}: {}",
            ran.err
        );
    }
    let ran = stand
        .run(&[
            "webhook", "delete", "whk_1", "--org", ORG, "--yes", "--json",
        ])
        .await;
    assert_eq!(ran.error()["code"], "permission_denied");
    let hint = ran.error()["hint"].to_string();
    assert!(
        hint.contains(&format!("/settings/orgs/{ORG}/webhooks (")),
        "{hint}"
    );
    assert!(stand.mock.calls().is_empty(), "{:?}", stand.mock.calls());

    // A platform key isn't an agent, so its request goes out; this instance knows no such key.
    let mut command = kaeso(
        &stand.dir,
        &["webhook", "delete", "whk_1", "--org", ORG, "--yes"],
    );
    command.env("KAESO_TOKEN", "sk-kso-org-test");
    let ran = Ran::of(command.output().await.unwrap());
    assert_eq!(ran.code, 4, "{}", ran.err);

    let listed = stand.run(&["webhook", "--help"]).await.out;
    let line = |verb: &str| {
        listed
            .lines()
            .find(|l| l.trim_start().starts_with(verb))
            .unwrap()
            .to_owned()
    };
    assert!(
        line("create").ends_with("(needs a platform key)"),
        "{listed}"
    );
    assert!(!line("deliveries").contains("platform key"), "{listed}");
}

#[tokio::test]
async fn a_right_no_sign_in_gets_is_never_asked_for_again() {
    let stand = stand("never-granted", |seen| {
        if seen.method == "POST" {
            let right = if seen.path.ends_with("webhooks") {
                "webhooks.manage"
            } else {
                "projects.create"
            };
            return Some(Answer {
                status: 403,
                kind: "application/json",
                body: json!({ "error": { "type": "permission_denied", "code": "missing_right", "message": "No.", "right": right } })
                    .to_string(),
            });
        }
        scope(seen)
    })
    .await;
    let never = stand
        .run(&[
            "api",
            "post",
            &format!("orgs/{ORG}/webhooks"),
            "--body",
            "{}",
        ])
        .await;
    assert!(
        never
            .err
            .contains("do this in the console or with a platform key in KAESO_TOKEN."),
        "{}",
        never.err
    );
    let other = stand
        .run(&[
            "api",
            "post",
            &format!("orgs/{ORG}/projects"),
            "--body",
            "{}",
        ])
        .await;
    assert!(
        other.err.contains("and allow projects.create"),
        "{}",
        other.err
    );
}

#[tokio::test]
async fn an_update_sends_only_what_changed_and_wants_a_change() {
    let stand = stand("update", |seen| {
        let one = format!("/platform/v1/orgs/{ORG}/projects/{PROJECT}");
        match (seen.method.as_str(), seen.path.as_str()) {
            ("PATCH", p) if p == one => Some(ok(json!({
                "id": PROJECT, "name": "Console 2", "created_at": "2026-01-15T09:00:00Z", "archived_at": null
            }))),
            _ => None,
        }
    })
    .await;
    let renamed = stand
        .run(&["project", "update", "Console", "--name", "Console 2"])
        .await;
    assert_eq!(renamed.code, 0, "{}", renamed.err);
    assert!(renamed.out.contains("Saved."), "{}", renamed.out);
    assert!(renamed.out.contains("Console 2"), "{}", renamed.out);
    assert_eq!(stand.mock.last().body, json!({ "name": "Console 2" }));

    stand.mock.forget();
    let nothing = stand.run(&["project", "update", "Console"]).await;
    assert_eq!(nothing.code, 2, "{}", nothing.err);
    assert!(
        nothing.err.contains("Say what to change."),
        "{}",
        nothing.err
    );
    assert!(stand.mock.calls().iter().all(|c| c.starts_with("GET")));
}

#[tokio::test]
async fn a_refusal_is_told_with_its_exit_code_and_request_id() {
    let stand = stand("refused", |seen| {
        (seen.path == org_path("members")).then(|| {
            refused(
                403,
                "permission_denied",
                "You don't have the right `members.view`.",
            )
        })
    })
    .await;
    let denied = stand.run(&["member", "list"]).await;
    assert_eq!(denied.code, 5);
    assert_eq!(denied.out, "");
    assert!(denied.err.contains("members.view"), "{}", denied.err);
    let denied = stand.run(&["member", "list", "--json"]).await;
    assert_eq!(denied.error()["code"], "permission_denied");
    assert_eq!(denied.error()["exit_code"], 5);
}

#[tokio::test]
async fn an_export_goes_to_standard_output_or_a_file_as_it_came() {
    const LINES: &str = "{\"id\":\"req_1\"}\n{\"id\":\"req_2\"}\n";
    let stand = stand("export", |seen| {
        (seen.path == project_path("logs/export")).then(|| text("application/x-ndjson", LINES))
    })
    .await;
    let piped = stand.run(&["request", "export", "--failed", "true"]).await;
    assert_eq!(piped.code, 0, "{}", piped.err);
    assert_eq!(piped.out, LINES);
    assert!(stand.mock.last().query.contains("failed=true"));
    let scripted = stand.run(&["request", "export", "--json"]).await;
    assert_eq!(scripted.out, LINES);

    let file = stand.dir.join("requests.jsonl");
    let saved = stand
        .run(&[
            "request",
            "export",
            "--output",
            file.to_str().unwrap(),
            "--json",
        ])
        .await;
    assert_eq!(saved.code, 0, "{}", saved.err);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), LINES);
    assert_eq!(saved.json()["bytes"], LINES.len());
    assert_eq!(saved.json()["output"], file.to_str().unwrap());
}

#[tokio::test]
async fn following_stops_at_an_event_larger_than_the_gateway_ever_sends() {
    let stream = format!("event: update\ndata: {}", "x".repeat(16 << 20));
    let stand = stand("follow-large", move |seen| {
        (seen.path == project_path("logs/running")).then(|| text("text/event-stream", &stream))
    })
    .await;

    for (lang, message) in [
        (
            "en",
            "sent an event larger than 16 MiB; kaeso stopped reading it.",
        ),
        (
            "de",
            "hat ein Ereignis über 16 MiB gesendet; kaeso liest es nicht weiter.",
        ),
        ("zh", "发送的事件超过 16 MiB；kaeso 已停止读取。"),
    ] {
        let ran = tokio::time::timeout(
            std::time::Duration::from_secs(120),
            stand.run_in(lang, &["request", "follow", "--json"]),
        )
        .await
        .expect("kaeso stops instead of reading on");
        assert_eq!(ran.code, 10, "{}", ran.err);
        let error = ran.error();
        assert_eq!(error["code"], "instance_error");
        let said = error["message"].as_str().unwrap();
        assert!(
            said.starts_with("127.0.0.1:") && said.ends_with(message),
            "{error}"
        );
        assert!(!error["hint"].as_str().unwrap().is_empty(), "{error}");
    }
}

#[tokio::test]
async fn following_requests_prints_each_as_it_starts_and_ends() {
    let running = json!({
        "id": "req_1", "started_at": "2026-03-04T08:30:00Z", "model": "gpt-6-sol",
        "provider": "openai", "endpoint": "chat/completions", "stream": true
    });
    let ended = json!({
        "id": "req_1", "at": "2026-03-04T08:30:02Z", "status": 200, "model": "gpt-6-sol",
        "provider": "openai", "duration_ms": 2000, "input_tokens": 10, "output_tokens": 20,
        "cost": "0.0012"
    });
    let stream = format!(
        "event: snapshot\ndata: {}\n\nevent: update\ndata: {}\n\n",
        json!({ "kind": "snapshot", "running": [running], "ended": [], "progress": [], "total": 1 }),
        json!({ "kind": "update", "running": [], "ended": [ended], "progress": [], "total": 0 }),
    );
    let stand = stand("follow", move |seen| {
        (seen.path == project_path("logs/running")).then(|| text("text/event-stream", &stream))
    })
    .await;

    let mut child = kaeso(&stand.dir, &["request", "follow", "--model", "gpt-6-sol"])
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let started = lines.next_line().await.unwrap().unwrap();
    assert!(
        started.contains("req_1") && started.contains("gpt-6-sol"),
        "{started}"
    );
    let finished = lines.next_line().await.unwrap().unwrap();
    assert!(
        finished.contains("req_1") && finished.contains("200"),
        "{finished}"
    );
    child.kill().await.unwrap();
    assert!(stand.mock.last().query.contains("model=gpt-6-sol"));

    let mut child = kaeso(&stand.dir, &["request", "follow", "--json"])
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let first: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(first["kind"], "snapshot");
    assert_eq!(first["running"][0]["id"], "req_1");
    let second: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(second["ended"][0]["status"], 200);
    child.kill().await.unwrap();
}

#[tokio::test]
async fn any_endpoint_is_reachable_through_api() {
    let stand = stand("api", |seen| {
        match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", "/platform/v1/me") => Some(ok(json!({ "id": "usr_ada", "name": "Ada" }))),
            ("POST", "/platform/v1/orgs") => {
                Some(ok(json!({ "id": "org_new", "sent": seen.body })))
            }
            ("DELETE", "/platform/v1/me/keys/key_1") => Some(empty()),
            ("GET", "/platform/v1/report") => Some(text("text/csv", "a,b\n1,2\n")),
            _ => None,
        }
    })
    .await;

    let me = stand
        .run(&[
            "api",
            "get",
            "/platform/v1/me",
            "-q",
            "limit=5",
            "-q",
            "x=a b",
        ])
        .await;
    assert_eq!(me.code, 0, "{}", me.err);
    assert_eq!(me.json(), json!({ "id": "usr_ada", "name": "Ada" }));
    assert_eq!(stand.mock.last().query, "limit=5&x=a+b");
    assert_eq!(
        stand.run(&["api", "GET", "me", "--json"]).await.json()["id"],
        "usr_ada"
    );

    let inline = stand
        .run(&["api", "post", "orgs", "--body", r#"{"name":"New"}"#])
        .await;
    assert_eq!(inline.json()["sent"], json!({ "name": "New" }));
    let file = stand.dir.join("body.json");
    std::fs::write(&file, r#"{"name":"File"}"#).unwrap();
    let from_file = stand
        .run(&[
            "api",
            "post",
            "orgs",
            "--body",
            &format!("@{}", file.display()),
        ])
        .await;
    assert_eq!(from_file.json()["sent"], json!({ "name": "File" }));
    let piped = stand
        .fed(
            r#"{"name":"Piped"}"#,
            &["api", "post", "orgs", "--body", "-"],
        )
        .await;
    assert_eq!(piped.json()["sent"], json!({ "name": "Piped" }));

    let broken = stand.run(&["api", "post", "orgs", "--body", "{name"]).await;
    assert_eq!(broken.code, 2, "{}", broken.err);
    assert!(broken.err.contains("--body"), "{}", broken.err);

    let gone = stand.run(&["api", "delete", "me/keys/key_1"]).await;
    assert_eq!(gone.code, 0);
    assert_eq!(gone.out.trim(), "✓ Done.");
    assert_eq!(
        stand
            .run(&["api", "delete", "me/keys/key_1", "--json"])
            .await
            .json(),
        Value::Null
    );

    let before = stand.mock.calls().len();
    for outside in [
        "https://elsewhere.example/platform/v1/me",
        "../../v1/models",
    ] {
        let refused = stand.run(&["api", "get", outside]).await;
        assert_eq!(refused.code, 2, "{outside}: {}", refused.err);
        assert!(refused.err.contains("Platform API"), "{}", refused.err);
    }
    assert_eq!(stand.mock.calls().len(), before);

    let csv = stand.run(&["api", "get", "report"]).await;
    assert_eq!(csv.out, "a,b\n1,2\n");
    let to = stand.dir.join("report.csv");
    let saved = stand
        .run(&["api", "get", "report", "-o", to.to_str().unwrap()])
        .await;
    assert_eq!(saved.code, 0, "{}", saved.err);
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "a,b\n1,2\n");

    let missing = stand.run(&["api", "get", "nowhere"]).await;
    assert_eq!(missing.code, 6);
    let unknown = stand.run(&["api", "head", "me"]).await;
    assert_eq!(unknown.code, 2);
}

#[tokio::test]
async fn every_group_explains_itself_in_three_languages() {
    let stand = stand("help", |_| None).await;
    let top = stand.run(&["--help"]).await;
    for group in [
        "org",
        "project",
        "member",
        "invite",
        "role",
        "key",
        "service-account",
        "platform-key",
        "provider",
        "provider-key",
        "model",
        "alias",
        "limit",
        "usage",
        "request",
        "audit",
        "guardrail",
        "mcp-server",
        "prompt",
        "dataset",
        "eval",
        "source",
        "webhook",
        "shared-link",
        "security",
        "scim",
        "system",
        "api",
    ] {
        assert!(
            top.out.contains(&format!("\n  {group} ")),
            "{group}\n{}",
            top.out
        );
        for lang in ["en", "de", "zh-CN"] {
            let help = stand.run_in(lang, &[group, "--help"]).await;
            assert_eq!(help.code, 0, "{group} {lang}: {}", help.err);
            assert!(help.out.contains(&format!(" {group} [")), "{}", help.out);
        }
    }
    let german = stand.run_in("de", &["key", "create", "--help"]).await;
    assert!(german.out.contains("Einen API-Schlüssel"), "{}", german.out);
    let english = stand.run(&["key", "create", "--help"]).await;
    let help = english.out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        help.contains("Stop working when this day starts in the instance's time zone"),
        "{help}"
    );
    let chinese = stand.run_in("zh-CN", &["key", "create", "--help"]).await;
    assert!(chinese.out.contains("密钥"), "{}", chinese.out);
    assert_eq!(stand.mock.calls(), Vec::<String>::new());
}

#[tokio::test]
async fn a_price_is_set_listed_and_ended_for_a_project() {
    let version = json!({
        "id": "price_01kayzgn2c3cbb5yqv7d4cs8tq", "provider": "openai", "model_id": "gpt-4o",
        "starts_at": "2027-01-01T00:00:00Z", "prices": { "input_price": "2", "currency": "EUR" },
        "percent": "80", "removed": false, "note": "Contract 2027", "catalogue": null,
        "created_by": { "kind": "user", "id": null }, "created_at": "2026-12-20T09:00:00Z"
    });
    let answered = version.clone();
    let stand = stand("price", move |seen| {
        let all = project_path("prices");
        match (seen.method.as_str(), seen.path.as_str()) {
            ("POST", p) if p == all => Some(ok(answered.clone())),
            ("DELETE", p) if p == project_path("prices/price_02") => Some(empty()),
            ("GET", p) if p == all => Some(page(json!([{
                "provider": "openai", "model_id": "gpt-4o", "current": answered.clone(), "scheduled": [],
                "catalogue": { "input_price": "2.5" }, "effective": { "input_price": "2.2", "output_price": "8" },
                "source": "project", "catalogue_changed": false
            }]))),
            _ => None,
        }
    })
    .await;
    let set = stand
        .run(&[
            "price",
            "set",
            "openai",
            "--model",
            "gpt-4o",
            "--input",
            "2",
            "--currency",
            "EUR",
            "--percent",
            "80",
            "--starts",
            "2027-01-01T00:00:00Z",
            "--note",
            "Contract 2027",
        ])
        .await;
    assert_eq!(set.code, 0, "{}", set.err);
    assert!(set.out.contains("Saved."), "{}", set.out);
    assert_eq!(
        stand.mock.last().body,
        json!({
            "provider": "openai", "model_id": "gpt-4o", "percent": "80", "note": "Contract 2027",
            "prices": { "input_price": "2", "currency": "EUR" }, "starts_at": "2027-01-01T00:00:00Z"
        })
    );

    let listed = stand.run(&["price", "list"]).await;
    assert_eq!(listed.code, 0, "{}", listed.err);
    assert!(listed.out.contains("gpt-4o"), "{}", listed.out);
    assert!(listed.out.contains("Contract 2027"), "{}", listed.out);

    let ended = stand
        .run(&["price", "unset", "openai", "--model", "gpt-4o"])
        .await;
    assert_eq!(ended.code, 0, "{}", ended.err);
    assert_eq!(
        stand.mock.last().body,
        json!({ "provider": "openai", "model_id": "gpt-4o", "removed": true })
    );

    let tiers = r#"{"prices":{"price_tiers":[{"above":128000,"input_price":"4"}]}}"#;
    let with_body = stand
        .run(&[
            "price", "set", "openai", "--model", "gpt-4o", "--input", "2", "--body", tiers,
        ])
        .await;
    assert_eq!(with_body.code, 0, "{}", with_body.err);
    assert_eq!(
        stand.mock.last().body,
        json!({
            "provider": "openai", "model_id": "gpt-4o",
            "prices": { "input_price": "2", "price_tiers": [{ "above": 128000, "input_price": "4" }] }
        })
    );

    let search = json!({ "per": "search", "of": "input", "usd": "0.01" });
    let image = json!({ "per": "image", "of": "output", "usd": "0.04" });
    let units = json!({ "prices": { "unit_prices": [search, image] } }).to_string();
    for (body, unit_prices) in [
        (None, json!([search])),
        (Some(units.replace("0.01", "0.02")), json!([image, search])),
    ] {
        let mut args = vec![
            "price", "set", "openai", "--model", "gpt-4o", "--search", "0.01",
        ];
        if let Some(body) = &body {
            args.extend(["--body", body]);
        }
        let searched = stand.run(&args).await;
        assert_eq!(searched.code, 0, "{}", searched.err);
        assert_eq!(
            stand.mock.last().body,
            json!({ "provider": "openai", "model_id": "gpt-4o", "prices": { "unit_prices": unit_prices } })
        );
    }
    let help = stand.run(&["price", "set", "--help"]).await;
    let help = help.out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains("Price per web search"), "{help}");
    assert!(
        help.contains("it replaces the whole price in force"),
        "{help}"
    );

    let cancelled = stand.run(&["price", "cancel", "price_02"]).await;
    assert_eq!(cancelled.code, 0, "{}", cancelled.err);
    let last = stand.mock.last();
    assert_eq!(
        (last.method.as_str(), last.path.as_str()),
        ("DELETE", project_path("prices/price_02").as_str())
    );
}

#[tokio::test]
async fn a_session_kaeso_doesnt_carry_is_not_stopped_and_the_command_says_why() {
    const SESSION: &str = "4e1f7a1c-2b3d-4c5e-8f9a-0b1c2d3e4f5a";
    let message = "No request of this session goes through Kaeso, so it can't stop it.";
    let stand = stand("session-stop", move |seen| {
        (seen.method == "POST" && seen.path == project_path(&format!("sessions/{SESSION}/stop")))
            .then(|| Answer {
                status: 409,
                kind: "application/json",
                body: json!({ "error": { "type": "session_not_carried", "message": message, "param": "session" } })
                    .to_string(),
            })
    })
    .await;
    let refused = stand.run(&["session", "stop", SESSION]).await;
    assert_eq!(refused.code, 7, "{}", refused.err);
    assert_eq!(refused.out, "");
    assert!(refused.err.contains(message), "{}", refused.err);
    let refused = stand.run(&["session", "stop", SESSION, "--json"]).await;
    assert_eq!(refused.error()["code"], "conflict");
    assert_eq!(refused.error()["message"], message);
}

#[tokio::test]
async fn days_and_times_are_checked_before_they_are_sent() {
    let stand = stand("days", |seen| {
        (seen.path == org_path("usage") || seen.path == project_path("logs"))
            .then(|| page(json!([])))
    })
    .await;
    let typo = stand.run(&["usage", "show", "--from", "yesterdy"]).await;
    assert_eq!(typo.code, 2, "{}", typo.err);
    assert!(
        typo.err.contains(
            "--from takes a day such as 2026-01-31, today or yesterday, not \"yesterdy\"."
        ),
        "{}",
        typo.err
    );
    assert!(
        !stand.mock.calls().iter().any(|c| c.contains("usage")),
        "nothing was sent"
    );

    stand.mock.forget();
    let yesterday = time::OffsetDateTime::now_utc()
        .date()
        .previous_day()
        .unwrap();
    stand
        .run(&["usage", "show", "--from", "yesterday", "--to", "2026-01-31"])
        .await;
    let query = stand.mock.last().query;
    assert!(query.contains(&format!("from={yesterday}")), "{query}");
    assert!(query.contains("to=2026-01-31"), "{query}");

    stand.mock.forget();
    stand
        .run(&[
            "request",
            "list",
            "--from",
            "2026-01-30",
            "--to",
            "2026-01-30",
        ])
        .await;
    let query = stand.mock.last().query;
    assert!(
        query.contains("from=2026-01-30T00%3A00%3A00Z")
            && query.contains("to=2026-01-31T00%3A00%3A00Z"),
        "a day ends a range with that whole day: {query}"
    );
    let bad = stand.run(&["request", "list", "--to", "noon"]).await;
    assert_eq!(bad.code, 2, "{}", bad.err);
}

// An instance of 0.12.2 names its zone with every answer too, but knows no other day than UTC's.
#[tokio::test]
async fn an_older_instance_still_makes_a_key_that_ends_on_a_day_and_kaeso_says_whose_day() {
    let stand = stand("older-zone", |seen| {
        if seen.method == "POST" && seen.body.get("time_zone").is_some() {
            let error = json!({
                "type": "invalid_request",
                "message": "`time_zone` is not a field of this request.",
                "param": "time_zone",
            });
            return Some(Answer {
                status: 400,
                kind: "application/json",
                body: json!({ "error": error }).to_string(),
            });
        }
        keys(seen)
    })
    .await;
    stand.mock.in_zone("Europe/Berlin");
    for (end, given) in [("--expires", "2027-03-31"), ("--expires-on", "2027-03-31")] {
        let made = stand.run(&["key", "create", "Deploy", end, given]).await;
        assert_eq!(made.code, 0, "{end}: {}", made.err);
        assert_eq!(
            stand.mock.last().body,
            json!({ "name": "Deploy", "expires_on": "2027-03-31" })
        );
        assert!(made.out.contains(SECRET), "{}", made.out);
        assert!(
            made.err.contains("ends when its day starts in UTC"),
            "{}",
            made.err
        );
    }
    let days = stand
        .run(&["key", "create", "Deploy", "--expires", "30"])
        .await;
    assert_eq!(days.code, 0, "{}", days.err);
    assert!(!days.err.contains("UTC"), "{}", days.err);

    let args = ["key", "create", "Deploy", "--expires", "2027-03-31"];
    let told = stand.run(&[&args[..], &["--json"]].concat()).await;
    assert_eq!(told.code, 0, "{}", told.err);
    let note: Value = serde_json::from_str(&told.err).unwrap();
    assert_eq!(note["event"], "note", "{note}");
}

// `time_zone` is no field of a guardrail, whatever the instance's version.
#[tokio::test]
async fn a_refusal_of_a_time_zone_that_dates_no_key_is_told_as_it_is() {
    let stand = stand("no-date", |seen| {
        (seen.method == "POST").then(|| Answer {
            status: 400,
            kind: "application/json",
            body: json!({ "error": {
                "type": "invalid_request",
                "message": "`time_zone` is not a field of this request.",
                "param": "time_zone",
            } })
            .to_string(),
        })
    })
    .await;
    let body = r#"{"name":"Rules","kind":"rules","time_zone":"instance"}"#;
    let ran = stand.run(&["guardrail", "create", "--body", body]).await;
    assert_ne!(ran.code, 0, "{}", ran.out);
    assert!(
        ran.err.contains("`time_zone` is not a field"),
        "{}",
        ran.err
    );
    let sent = stand.mock.seen.lock().unwrap().clone();
    assert_eq!(sent.iter().filter(|s| s.method == "POST").count(), 1);
}

#[tokio::test]
async fn days_are_those_of_the_instances_zone() {
    let stand = stand("zone", |seen| {
        if seen.path == org_path("usage") || seen.path == project_path("logs") {
            return Some(page(json!([])));
        }
        if seen.method == "GET" && seen.path == project_path("keys") {
            // Midnight in Berlin, where the last day of March has begun.
            let key =
                json!({ "id": "key_1", "name": "Deploy", "expires_at": "2027-03-30T22:00:00Z" });
            return Some(page(json!([key])));
        }
        keys(seen)
    })
    .await;
    // Fourteen hours ahead of UTC all year, so its day is another one for most of UTC's.
    stand.mock.in_zone("Pacific/Kiritimati");
    let ahead = || (time::OffsetDateTime::now_utc() + time::Duration::hours(14)).date();
    let before = ahead();
    let ran = stand.run(&["usage", "show", "--from", "today"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let query = stand.mock.last().query;
    assert!(
        [before, ahead()]
            .iter()
            .any(|day| query.contains(&format!("from={day}"))),
        "{query}"
    );
    assert!(query.contains("time_zone=instance"), "{query}");

    stand.mock.in_zone("Europe/Berlin");
    let ran = stand
        .run(&[
            "request",
            "list",
            "--from",
            "2026-03-29",
            "--to",
            "2026-03-29",
        ])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let query = stand.mock.last().query;
    assert!(
        query.contains("from=2026-03-28T23%3A00%3A00Z")
            && query.contains("to=2026-03-29T22%3A00%3A00Z"),
        "the day the clocks go forward has 23 hours: {query}"
    );

    for end in ["--expires", "--expires-on"] {
        let made = stand
            .run(&["key", "create", "Deploy", end, "2027-03-31"])
            .await;
        assert_eq!(made.code, 0, "{end}: {}", made.err);
        assert_eq!(
            stand.mock.last().body,
            json!({ "name": "Deploy", "expires_on": "2027-03-31", "time_zone": "instance" }),
            "{end}"
        );
    }
    let listed = stand.run(&["key", "list"]).await;
    assert!(listed.out.contains("2027-03-31"), "{}", listed.out);
}

#[tokio::test]
async fn a_sign_in_without_an_organization_says_how_to_get_one() {
    let stand = stand("noorg", |seen| {
        (seen.path == "/platform/v1/me/memberships").then(|| page(json!([])))
    })
    .await;
    let listed = stand.run(&["org", "list"]).await;
    assert_eq!(listed.code, 0, "{}", listed.err);
    let keys = stand.run(&["key", "list"]).await;
    assert_eq!(keys.code, 6, "{}", keys.err);
    for said in [&listed.out, &keys.err] {
        assert!(
            said.contains("Sign in again with `kaeso login` and allow an organization, or ask to be invited to one."),
            "{said}"
        );
    }
}

#[tokio::test]
async fn a_command_that_takes_only_json_says_so_when_it_gets_none() {
    let stand = stand("onlybody", |_| None).await;
    let ran = stand.run(&["mcp-server", "create"]).await;
    assert_eq!(ran.code, 2, "{}", ran.err);
    assert!(
        ran.err
            .contains("This command takes its fields as JSON with --body."),
        "{}",
        ran.err
    );
    assert!(
        !stand.mock.calls().iter().any(|c| c.starts_with("POST")),
        "nothing was sent"
    );
}

fn group_limits(seen: &Seen) -> Option<Answer> {
    let limit = |id: &str, group: Value, each: bool, projects: Value| {
        json!({ "id": id, "kind": "spend_budget", "amount": "50", "used": if each { Value::Null } else { json!("0") }, "currency": "USD",
                "period": "month", "hard": true, "group": group, "each_member": each,
                "projects": projects, "models": [], "providers": [] })
    };
    let together = limit("lim_1", json!("grp_eng"), false, json!([]));
    match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", p) if p == org_path("limits") => Some(page(json!([
            together,
            limit("lim_2", json!("grp_eng"), true, json!([PROJECT])),
            limit("lim_3", json!("grp_gone"), false, json!([])),
            limit("lim_4", Value::Null, false, json!([PROJECT])),
        ]))),
        ("GET", p) if p == org_path("limits/lim_1") => Some(ok(together)),
        ("POST", p) if p == org_path("limits") => Some(ok(together)),
        _ => scope(seen),
    }
}

#[tokio::test]
async fn a_groups_limit_names_the_group_and_whether_each_member_counts() {
    let stand = stand("group-limits", |seen| {
        if seen.method == "GET" && seen.path == org_path("groups") {
            return Some(page(json!([{ "id": "grp_eng", "name": "Engineers" }])));
        }
        group_limits(seen)
    })
    .await;
    let listed = stand.run(&["limit", "list"]).await;
    assert_eq!(listed.code, 0, "{}", listed.err);
    let line = |id: &str| {
        listed
            .out
            .lines()
            .find(|l| l.ends_with(id))
            .unwrap_or_else(|| panic!("{}", listed.out))
    };
    assert!(
        line("lim_1").contains("  group Engineers  "),
        "{}",
        listed.out
    );
    assert!(
        line("lim_2").contains(&format!("  each member of Engineers in {PROJECT}  ")),
        "{}",
        listed.out
    );
    assert!(
        line("lim_3").contains("  group grp_gone  "),
        "{}",
        listed.out
    );
    assert!(
        line("lim_4").contains(&format!("  {PROJECT}  ")),
        "{}",
        listed.out
    );

    let shown = stand.run(&["limit", "show", "lim_1"]).await;
    assert!(shown.out.contains("group Engineers"), "{}", shown.out);

    let german = Ran::of(
        kaeso(&stand.dir, &["limit", "list"])
            .env("KAESO_LANG", "de")
            .output()
            .await
            .unwrap(),
    );
    assert!(
        german.out.contains("Gruppe Engineers")
            && german.out.contains("jedes Mitglied von Engineers in"),
        "{}",
        german.out
    );

    stand.mock.forget();
    let json = stand.run(&["limit", "list", "--json"]).await.json();
    assert_eq!(json["limits"][0]["group"], "grp_eng");
    assert!(json["limits"][0].get("group_name").is_none(), "{json}");
    assert!(
        !stand.mock.calls().iter().any(|c| c.contains("groups")),
        "scripts get the answer as it came, with no extra call"
    );
}

fn events(seen: &Seen) -> Option<Answer> {
    let event = |id: &str, actor: Value| {
        json!({
            "id": id, "at": "2026-12-01T09:00:00Z", "action": "project.create", "actor": actor,
            "target_kind": "project", "target_id": PROJECT
        })
    };
    let user = |id: &str| json!({ "id": id, "email": format!("{}@example.com", &id[4..]) });
    match (seen.method.as_str(), seen.path.as_str()) {
        ("GET", path) if path == org_path("members") => {
            // The second page, as a large organization answers.
            Some(if seen.query.contains("after=") {
                let mut desk = user("usr_desk");
                desk["email"] = json!("key_desk@example.com");
                page(json!([{ "user": user("usr_ada") }, { "user": desk }]))
            } else {
                ok(json!({
                    "data": [{ "user": user("usr_grace") }], "has_more": true, "next_cursor": "usr_grace"
                }))
            })
        }
        ("GET", "/platform/v1/instance/users") => {
            let mut desk = user("usr_desk");
            desk["email"] = json!("key_desk@example.com");
            Some(page(json!([user("usr_ada"), desk])))
        }
        ("GET", path) if path.ends_with("/audit-log/evt_1") => Some(ok(event(
            "evt_1",
            json!({ "kind": "user", "id": "usr_ada" }),
        ))),
        ("GET", path) if path.ends_with("/audit-log") => Some(page(json!([
            event(
                "evt_4",
                json!({ "kind": "agent", "id": "usr_ada", "agent": { "id": "agt_1", "name": "Release helper" } })
            ),
            event(
                "evt_3",
                json!({ "kind": "org_platform_key", "id": "opk_1" })
            ),
            event("evt_2", json!({ "kind": "user", "id": "usr_gone" })),
            event("evt_1", json!({ "kind": "user", "id": "usr_ada" })),
        ]))),
        _ => scope(seen),
    }
}

#[tokio::test]
async fn an_audit_event_names_who_acted() {
    let stand = stand("audit-actors", events).await;
    for args in [&["audit", "list"][..], &["system", "audit"]] {
        let listed = stand.run(args).await;
        assert_eq!(listed.code, 0, "{}", listed.err);
        for (id, by) in [
            ("evt_1", "ada@example.com"),
            ("evt_2", "usr_gone"),
            ("evt_3", "opk_1"),
            ("evt_4", "Release helper"),
        ] {
            let line = listed.out.lines().find(|l| l.ends_with(id)).unwrap();
            assert!(line.contains(&format!("  {by}  ")), "{}", listed.out);
        }
    }
    let shown = stand.run(&["audit", "show", "evt_1"]).await;
    assert!(shown.out.contains("ada@example.com"), "{}", shown.out);

    stand.mock.forget();
    let json = stand.run(&["audit", "list", "--json"]).await.json();
    assert_eq!(
        json["events"][3]["actor"],
        json!({ "kind": "user", "id": "usr_ada" })
    );
    assert!(!stand.mock.calls().iter().any(|c| c.contains("/members?")));
}

#[tokio::test]
async fn an_audit_event_shows_the_id_of_who_acted_when_members_cant_be_listed() {
    let stand = stand("audit-actors-narrow", |seen| {
        if seen.path == org_path("members") {
            return Some(refused(403, "permission_denied", "Not for you."));
        }
        events(seen)
    })
    .await;
    let listed = stand.run(&["audit", "list"]).await;
    assert_eq!(listed.code, 0, "{}", listed.err);
    let line = listed.out.lines().find(|l| l.ends_with("evt_1")).unwrap();
    assert!(line.contains("  usr_ada  "), "{}", listed.out);
}

#[tokio::test]
async fn a_members_limit_and_a_request_name_the_member() {
    let stand = stand("member-names", |seen| {
        if seen.path == org_path("limits") {
            return Some(page(json!([{
                "id": "lim_1", "kind": "requests_per_minute", "amount": "60",
                "subject": { "type": "member", "id": "usr_ada" }
            }])));
        }
        if seen.path == project_path("logs/req_1") {
            return Some(ok(json!({ "id": "req_1", "principal_id": "usr_ada" })));
        }
        events(seen)
    })
    .await;
    let limits = stand.run(&["limit", "list"]).await;
    assert!(
        limits.out.contains("  member ada@example.com  "),
        "{}{}",
        limits.out,
        limits.err
    );
    let request = stand.run(&["request", "show", "req_1"]).await;
    assert!(
        request.out.contains("ada@example.com"),
        "{}{}",
        request.out,
        request.err
    );
}

#[tokio::test]
async fn audit_events_are_filtered_by_a_members_email_or_a_keys_id() {
    let stand = stand("audit-filter", events).await;
    for (actor, id) in [
        ("ada@example.com", "usr_ada"),
        ("usr_gone", "usr_gone"),
        ("key_desk@example.com", "usr_desk"),
        ("opk_1", "opk_1"),
        ("key_1", "key_1"),
    ] {
        for args in [
            &["audit", "list", "--json", "--actor", actor][..],
            &["system", "audit", "--json", "--actor", actor],
        ] {
            let listed = stand.run(args).await;
            assert_eq!(listed.code, 0, "{}", listed.err);
            assert!(
                stand.mock.last().query.contains(&format!("actor={id}")),
                "{}",
                stand.mock.last().query
            );
        }
    }
}

#[tokio::test]
async fn a_sign_in_that_may_not_see_groups_still_sees_and_makes_their_limits() {
    let stand = stand("group-limits-narrow", |seen| {
        if seen.path == org_path("groups") {
            return Some(refused(403, "permission_denied", "You can't see groups."));
        }
        group_limits(seen)
    })
    .await;
    let listed = stand.run(&["limit", "list"]).await;
    assert_eq!(listed.code, 0, "{}", listed.err);
    assert!(listed.out.contains("group grp_eng"), "{}", listed.out);
    let made = stand
        .run(&[
            "limit",
            "create",
            "--group",
            "grp_eng",
            "--kind",
            "spend_budget",
            "--amount",
            "50",
            "--period",
            "month",
        ])
        .await;
    assert_eq!(made.code, 0, "{}", made.err);
    assert!(made.out.contains("group grp_eng"), "{}", made.out);
}

#[cfg(unix)]
#[tokio::test]
async fn ctrl_c_ends_following_requests_as_it_says_without_an_error() {
    let stream = format!(
        "event: snapshot\ndata: {}\n\nevent: update\ndata: {}\n\n",
        json!({ "kind": "snapshot", "running": [], "ended": [], "progress": [], "total": 0 }),
        json!({ "kind": "update", "running": [], "ended": [{ "id": "req_7", "status": 200, "duration_ms": 7 }], "progress": [], "total": 0 }),
    );
    let stand = stand("follow-stop", move |seen| {
        (seen.path == project_path("logs/running")).then(|| text("text/event-stream", &stream))
    })
    .await;
    let mut child = kaeso(&stand.dir, &["request", "follow"]).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    assert_eq!(
        lines.next_line().await.unwrap().unwrap(),
        "req_7  ended  200  7 ms",
        "a request that ran between two events is told too"
    );
    let pid = child.id().unwrap().to_string();
    let sent = std::process::Command::new("kill")
        .args(["-INT", &pid])
        .status();
    assert!(sent.unwrap().success());
    let ended = child.wait_with_output().await.unwrap();
    let err = String::from_utf8(ended.stderr).unwrap();
    assert_eq!(ended.status.code(), Some(0), "{err}");
    assert!(!err.contains("Error"), "{err}");
}

#[tokio::test]
async fn an_eval_is_found_by_its_name_like_everything_else() {
    let stand = stand("eval-name", |seen| {
        let eval = json!({ "id": "eval_1", "name": "Nightly", "state": "completed" });
        match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", p) if p == project_path("evals") => Some(page(json!([eval]))),
            ("GET", p) if p == project_path("evals/eval_1") => Some(ok(eval)),
            ("GET", p) if p == project_path("evals/eval_1/export") => {
                Some(text("text/csv", "item,score\n"))
            }
            ("POST", p) if p == project_path("evals/eval_1/cancel") => Some(ok(eval)),
            _ => scope(seen),
        }
    })
    .await;
    for verb in ["show", "export", "cancel"] {
        let ran = stand.run(&["eval", verb, "nightly"]).await;
        assert_eq!(ran.code, 0, "{verb}: {}", ran.err);
    }
}

#[tokio::test]
async fn checks_say_what_they_found_and_never_that_a_refused_key_is_fine() {
    let stand = stand("checks", |seen| {
        let model = |id: &str, availability: &str| json!({ "id": format!("model_{id}"), "model_id": id, "availability": availability });
        match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", p) if p == org_path("credentials") => {
                Some(page(json!([{ "id": "cred_1", "name": "Main" }])))
            }
            ("POST", p) if p == org_path("credentials/cred_1/check") => Some(ok(
                json!({ "result": "refused", "models": null, "detail": "Incorrect API key provided." }),
            )),
            ("POST", p) if p == project_path("models/check") => Some(ok(json!({
                "models": [model("gpt-5.6", "available"), model("gpt-5.4-mini", "available"), model("o4-mini", "unavailable"), model("claude-sonnet-5-5", "available"), model("llama-local", "unchecked")],
                "failed": [{ "catalogue_model_id": "model_claude-sonnet-5-5", "model_id": "claude-sonnet-5-5", "message": "The provider didn't answer." }],
            }))),
            _ => scope(seen),
        }
    })
    .await;
    let key = stand.run(&["provider-key", "check", "Main"]).await;
    assert_eq!(key.code, 0, "{}", key.err);
    assert!(!key.out.contains('✓'), "{}", key.out);
    assert!(
        key.out.contains("refused") && key.out.contains("Incorrect API key provided."),
        "{}",
        key.out
    );
    let models = stand.run(&["model", "check"]).await;
    assert_eq!(models.code, 0, "{}", models.err);
    let line = |head: &str| {
        models
            .out
            .lines()
            .find(|l| l.starts_with(head))
            .unwrap_or_else(|| panic!("{}", models.out))
            .to_owned()
    };
    assert!(line("AVAILABLE").ends_with("  gpt-5.6, gpt-5.4-mini"));
    assert!(line("UNAVAILABLE").ends_with("  o4-mini"));
    assert!(line("UNDECIDED").ends_with("  claude-sonnet-5-5 (The provider didn't answer)"));
    assert!(line("NOT CHECKED").ends_with("  llama-local"));
}

#[tokio::test]
async fn a_file_that_cant_be_read_and_usage_without_a_model_read_right() {
    let stand = stand("small-words", |seen| {
        if seen.path == org_path("usage") {
            return Some(page(
                json!([{ "key": "/", "name": null, "requests": 3, "errors": 3 }]),
            ));
        }
        scope(seen)
    })
    .await;
    let ran = stand
        .run(&[
            "provider-key",
            "create",
            "Main",
            "--provider",
            "openai",
            "--secret-file",
            "nowhere.txt",
        ])
        .await;
    assert_eq!(ran.code, 2, "{}", ran.err);
    assert!(
        ran.err.contains("Can't read nowhere.txt")
            && ran
                .err
                .contains("Check the path, and that the file is text you may read."),
        "{}",
        ran.err
    );
    let usage = stand.run(&["usage", "show", "--by", "model"]).await;
    assert_eq!(usage.code, 0, "{}", usage.err);
    let row = usage.out.lines().nth(1).unwrap();
    assert!(row.starts_with("-  "), "{}", usage.out);
}

#[tokio::test]
async fn a_model_kaeso_doesnt_know_names_the_option_that_adds_it() {
    let stand = stand("model-custom", |seen| {
        if seen.method == "POST" && seen.path == project_path("models") {
            return Some(refused(
                400,
                "invalid_request",
                "The model `gpt-x` is not in KPMR for `openai`; send `custom: true` to add it anyway.",
            ));
        }
        scope(seen)
    })
    .await;
    let ran = stand
        .run(&["model", "add", "gpt-x", "--provider", "openai"])
        .await;
    assert_ne!(ran.code, 0);
    assert!(ran.err.contains("Here that is --custom."), "{}", ran.err);
}

#[tokio::test]
async fn a_role_that_uses_tools_names_the_way_to_leave_that_right_out() {
    let stand = stand("tools-use", |seen| {
        let account = json!({ "id": "svc_1", "name": "ci" });
        match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", p) if p == project_path("service-accounts") => Some(page(json!([account]))),
            ("POST" | "PATCH", p) if p.starts_with(&project_path("service-accounts")) => {
                Some(refused(
                    403,
                    "permission_denied",
                    "You can't grant `tools.use`: you don't hold it yourself.",
                ))
            }
            _ => scope(seen),
        }
    })
    .await;
    let made = stand
        .run(&["service-account", "create", "ci", "--role", "viewer"])
        .await;
    assert_eq!(made.code, 5, "{}", made.err);
    assert!(
        made.err
            .contains("Leave it out with --remove-right tools.use"),
        "{}",
        made.err
    );
    let changed = stand
        .run(&["service-account", "update", "ci", "--role", "viewer"])
        .await;
    assert_eq!(changed.code, 5, "{}", changed.err);
    assert!(
        changed.err.contains("do this in the console") && !changed.err.contains("--remove-right"),
        "{}",
        changed.err
    );
}

#[tokio::test]
async fn a_key_only_an_admins_session_can_add_is_not_offered_and_says_so() {
    let stand = stand("aws-role", scope).await;
    let help = stand.run(&["provider-key", "create", "--help"]).await.out;
    assert!(
        help.contains("aws_access_key") && !help.contains("aws_role"),
        "{help}"
    );
    stand.mock.forget();
    let ran = stand
        .run(&[
            "provider-key",
            "create",
            "Bedrock",
            "--provider",
            "amazon-bedrock",
            "--auth-method",
            "aws_role",
            "--secret-file",
            "unread.json",
            "--org",
            ORG,
        ])
        .await;
    assert_eq!(ran.code, 5, "{}", ran.err);
    assert!(
        ran.err
            .contains(&format!("/orgs/{ORG}/providers (Providers)."))
            && !ran.err.contains("platform key"),
        "{}",
        ran.err
    );
    assert!(stand.mock.calls().is_empty(), "{:?}", stand.mock.calls());
}

#[tokio::test]
async fn refusals_for_what_no_sign_in_holds_name_the_console() {
    let stand = stand("holds-more", |seen| {
        match (seen.method.as_str(), seen.path.as_str()) {
            ("POST", p) if p == org_path("invites") => Some(refused(
                403,
                "permission_denied",
                "You can't grant `webhooks.manage` and 2 more rights: you don't hold them yourself.",
            )),
            ("DELETE", p) if p == project_path("members/usr_1") => Some(refused(
                403,
                "permission_denied",
                "You can't change a member who holds rights you don't hold.",
            )),
            _ => scope(seen),
        }
    })
    .await;
    let invite = stand
        .run(&["invite", "create", "lin@example.com", "--role", "admin"])
        .await;
    assert!(
        invite
            .err
            .contains("No sign-in of kaeso can grant `webhooks.manage`; do this in the console."),
        "{}",
        invite.err
    );
    let removed = stand
        .run(&["member", "remove", "usr_1", "--project", "Console", "--yes"])
        .await;
    assert!(
        removed
            .err
            .contains("No sign-in of kaeso holds `tools.use`"),
        "{}",
        removed.err
    );
}

#[tokio::test]
async fn an_invitation_no_email_leaves_for_is_not_said_to_be_on_its_way() {
    for (name, sends) in [("invites", true), ("invites-unsent", false)] {
        let stand = stand(name, move |seen| {
            match (seen.method.as_str(), seen.path.as_str()) {
                ("POST", p) if p == org_path("invites") => Some(ok(json!({
                    "id": "inv_1", "email": "lin@example.com", "status": "pending",
                    "role": { "id": "member", "kind": "builtin", "name": "Member" },
                    "sends_email": sends, "expires_at": "2026-11-05T12:00:00Z",
                }))),
                _ => scope(seen),
            }
        })
        .await;
        let invite = stand
            .run(&["invite", "create", "lin@example.com", "--role", "member"])
            .await;
        assert_eq!(invite.code, 0, "{}", invite.err);
        assert_eq!(
            invite.out.contains("on its way by email"),
            sends,
            "{}",
            invite.out
        );
        assert_eq!(
            invite.out.contains("this install sends no email"),
            !sends,
            "{}",
            invite.out
        );
    }
}

#[tokio::test]
async fn usage_today_and_split_say_how_it_stands_and_what_changed() {
    let stand = stand("overview", |seen| {
        if seen.path == org_path("overview") {
            return Some(ok(json!({
                "currency": "EUR",
                "today": {
                    "day": "2026-12-28",
                    "so_far": { "requests": 1825, "errors": 122, "cost": "2.74" },
                    "usual": { "by_now": { "requests": 1654, "errors": 6, "cost": "1.77" } },
                },
                "month": { "cost": "161.86", "projected_cost": "181.8", "budget": { "currency": "USD", "amount": "200" } },
                "needs": { "data": [], "total": 3, "missing": [] },
            })));
        }
        if seen.path == project_path("overview") {
            return Some(ok(json!({
                "currency": "EUR", "today": null, "month": null,
                "needs": { "data": [], "total": 0, "missing": [] },
            })));
        }
        if seen.path == org_path("usage/split") {
            let group = |key: Value, name: Value, requests: i64, change: i64| {
                json!({
                    "key": key, "name": name,
                    "sum": { "requests": requests, "errors": 1, "input_tokens": 10, "output_tokens": 2, "cost": "3.5" },
                    "change": { "requests": change, "cost": "-1.25" },
                })
            };
            return Some(ok(json!({
                "currency": "EUR",
                "groups": [group(json!("anthropic/claude-haiku-5-5"), json!("Claude Haiku 5.5"), 40, -12)],
                "other": group(Value::Null, Value::Null, 7, 7),
            })));
        }
        scope(seen)
    })
    .await;
    let today = stand.run(&["usage", "today"]).await;
    assert_eq!(today.code, 0, "{}", today.err);
    for words in [
        "1,825 (usually 1,654)",
        "122 (usually 6)",
        "2.74 EUR (usually 1.77 EUR)",
        "161.86 EUR",
        "181.80 EUR",
        "200.00 USD",
    ] {
        assert!(today.out.contains(words), "{words}: {}", today.out);
    }
    let hidden = stand.run(&["usage", "today", "--project", PROJECT]).await;
    assert_eq!(hidden.code, 0, "{}", hidden.err);
    assert!(!hidden.out.contains("EUR"), "{}", hidden.out);

    let split = stand
        .run(&[
            "usage", "split", "--by", "model", "--top", "1", "--top-by", "cost",
        ])
        .await;
    assert_eq!(split.code, 0, "{}", split.err);
    let rows: Vec<&str> = split.out.lines().collect();
    assert_eq!(rows.len(), 3, "{}", split.out);
    assert!(
        rows[1].contains("Claude Haiku 5.5") && rows[1].contains("-12"),
        "{}",
        split.out
    );
    assert!(
        rows[1].contains("3.50 EUR") && rows[1].contains("-1.25 EUR"),
        "{}",
        split.out
    );
    assert!(rows[2].starts_with("all others"), "{}", split.out);
    let asked = stand.mock.seen.lock().unwrap();
    let query = &asked
        .iter()
        .find(|s| s.path == org_path("usage/split"))
        .unwrap()
        .query;
    assert!(
        query.contains("by=model") && query.contains("top_by=cost"),
        "{query}"
    );
}

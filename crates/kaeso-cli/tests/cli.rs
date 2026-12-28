#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::HashMap;
use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::{Arc, Mutex};

use axum::extract::{Path as Segment, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

#[derive(Default)]
struct Instance {
    tokens: Vec<String>,
    revoked: Vec<String>,
    approved: bool,
    denied: bool,
    limited: bool,
    polls: u32,
    challenge: String,
    refreshes: u32,
}

type Shared = Arc<Mutex<Instance>>;

fn oauth_refusal(error: &str) -> (StatusCode, Json<Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": error })))
}

fn issue(shared: &Shared) -> (StatusCode, Json<Value>) {
    let mut i = shared.lock().unwrap();
    let n = i.tokens.len() + 1;
    let access = format!("kso_at_{n}");
    i.tokens.push(access.clone());
    (
        StatusCode::OK,
        Json(json!({
            "access_token": access,
            "refresh_token": format!("kso_rt_{n}"),
            "token_type": "Bearer",
            "expires_in": 3600,
        })),
    )
}

async fn token(
    State(shared): State<Shared>,
    Form(form): Form<HashMap<String, String>>,
) -> (StatusCode, Json<Value>) {
    match form["grant_type"].as_str() {
        "authorization_code" => {
            use base64::Engine;
            use sha2::Digest;
            let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .encode(sha2::Sha256::digest(form["code_verifier"].as_bytes()));
            if form["code"] != "kso_ac_1" || challenge != shared.lock().unwrap().challenge {
                return oauth_refusal("invalid_grant");
            }
            issue(&shared)
        }
        "refresh_token" => {
            shared.lock().unwrap().refreshes += 1;
            if form["refresh_token"] == "kso_rt_ended" {
                return oauth_refusal("invalid_grant");
            }
            issue(&shared)
        }
        _ => {
            let (approved, denied) = {
                let mut i = shared.lock().unwrap();
                i.polls += 1;
                (i.approved, i.denied)
            };
            if denied {
                oauth_refusal("access_denied")
            } else if approved {
                issue(&shared)
            } else {
                shared.lock().unwrap().approved = true;
                oauth_refusal("authorization_pending")
            }
        }
    }
}

const KEY: &str = "sk-kso-projects";

fn signed_in(
    shared: &Shared,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, HeaderMap, Json<Value>)> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    let i = shared.lock().unwrap();
    let known = bearer == "kso_at_env" || bearer == KEY || i.tokens.iter().any(|t| t == bearer);
    if known && !i.revoked.iter().any(|t| t == bearer) {
        return Ok(());
    }
    let mut id = HeaderMap::new();
    id.insert("kaeso-request-id", "req_test".parse().unwrap());
    Err((
        StatusCode::UNAUTHORIZED,
        id,
        Json(
            json!({ "error": { "type": "unauthenticated", "message": "Sign in first.", "param": null } }),
        ),
    ))
}

type Answer = Result<Json<Value>, (StatusCode, HeaderMap, Json<Value>)>;

async fn me(State(shared): State<Shared>, headers: HeaderMap) -> Answer {
    signed_in(&shared, &headers)?;
    Ok(Json(json!({
        "id": "usr_owner",
        "name": "Ada Okafor",
        "email": "owner@example.com",
        "is_instance_admin": true,
    })))
}

async fn memberships(State(shared): State<Shared>, headers: HeaderMap) -> Answer {
    signed_in(&shared, &headers)?;
    if headers[header::AUTHORIZATION] == format!("Bearer {KEY}") {
        return Err((
            StatusCode::FORBIDDEN,
            HeaderMap::new(),
            Json(
                json!({ "error": { "type": "forbidden", "message": "A key has no account.", "right": null } }),
            ),
        ));
    }
    Ok(Json(json!({ "data": [
        { "org_id": "org_northwind", "org_name": "Northwind", "org_state": "active", "role": { "kind": "builtin", "id": "owner", "name": "Owner" } },
        { "org_id": "org_contoso", "org_name": "Contoso 团队", "org_state": "scheduled_for_deletion", "role": { "kind": "custom", "id": "rol_member", "name": "Member" } },
    ] })))
}

async fn projects(
    State(shared): State<Shared>,
    Segment(org): Segment<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Answer {
    signed_in(&shared, &headers)?;
    if org != "org_northwind" {
        return Err((
            StatusCode::FORBIDDEN,
            HeaderMap::new(),
            Json(
                json!({ "error": { "type": "forbidden", "message": "You need View projects; ask an owner for it.", "right": "projects.view" } }),
            ),
        ));
    }
    let second = query.get("after").is_some_and(|a| a == "cur_2");
    let mut data = if second {
        vec![
            json!({ "id": "prj_docs", "name": "Docs", "created_at": "2026-03-01T09:00:00Z", "archived_at": null }),
        ]
    } else {
        vec![
            json!({ "id": "prj_console", "name": "Console", "created_at": "2026-01-15T09:00:00Z", "archived_at": null }),
        ]
    };
    if second && query.get("include_archived").is_some_and(|v| v == "true") {
        data.push(json!({ "id": "prj_old", "name": "Old site", "created_at": "2025-06-01T09:00:00Z", "archived_at": "2026-02-01T09:00:00Z" }));
    }
    Ok(Json(
        json!({ "data": data, "has_more": !second, "next_cursor": if second { Value::Null } else { json!("cur_2") } }),
    ))
}

async fn start() -> (String, Shared) {
    let shared = Shared::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let issuer = origin.clone();
    let device_origin = origin.clone();
    let app = Router::new()
        .route(
            "/platform/v1/auth/methods",
            get(|| async { Json(json!({ "password": true, "setup_required": false })) }),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(move || async move { Json(json!({ "issuer": issuer })) }),
        )
        .route(
            "/oauth/register",
            post({
                let shared = shared.clone();
                move |Json(body): Json<Value>| async move {
                    assert_eq!(body["client_name"], "Kaeso CLI");
                    assert_eq!(body["redirect_uris"][0], "http://127.0.0.1/callback");
                    if shared.lock().unwrap().limited {
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            [(header::RETRY_AFTER, "3360")],
                            Json(json!({ "error": "temporarily_unavailable" })),
                        )
                            .into_response();
                    }
                    (StatusCode::CREATED, Json(json!({ "client_id": "agc_cli" }))).into_response()
                }
            }),
        )
        .route(
            "/oauth/device_authorization",
            post(move || async move {
                Json(json!({
                    "device_code": "kso_dc_1",
                    "user_code": "BCDF-GHJK",
                    "verification_uri": format!("{device_origin}/device"),
                    "verification_uri_complete": format!("{device_origin}/device#user_code=BCDF-GHJK"),
                    "expires_in": 900,
                    "interval": 1,
                }))
            }),
        )
        .route("/oauth/token", post(token))
        .route(
            "/oauth/revoke",
            post(|State(shared): State<Shared>, Form(form): Form<HashMap<String, String>>| async move {
                let n = form["token"].trim_start_matches("kso_rt_").to_owned();
                shared.lock().unwrap().revoked.push(format!("kso_at_{n}"));
                StatusCode::OK
            }),
        )
        .route("/platform/v1/me", get(me))
        .route("/platform/v1/me/memberships", get(memberships))
        .route("/platform/v1/orgs/{org}/projects", get(projects))
        .with_state(shared.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    (origin, shared)
}

fn kaeso(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kaeso"));
    command
        .args(args)
        .env_clear()
        .env("KAESO_CONFIG_DIR", dir)
        .env("KAESO_CREDENTIAL_STORE", "file")
        .env("KAESO_LANG", "en")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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
        serde_json::from_str(&self.out).unwrap_or_else(|_| panic!("not JSON: {}", self.out))
    }

    fn error(&self) -> Value {
        serde_json::from_str::<Value>(&self.err)
            .unwrap_or_else(|_| panic!("not JSON: {}", self.err))["error"]
            .clone()
    }
}

async fn run(dir: &Path, args: &[&str]) -> Ran {
    Ran::of(kaeso(dir, args).output().await.unwrap())
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kaeso-cli-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn device_login(dir: &Path, origin: &str) -> Ran {
    run(dir, &["login", origin, "--device", "--json"]).await
}

#[tokio::test]
async fn an_instance_added_beside_the_current_one_is_current_only_in_an_empty_list() {
    let dir = temp("no-use");
    let add = async |name: &str| {
        let (origin, _) = start().await;
        let args = [
            "instance", "add", &origin, "--name", name, "--no-use", "--json",
        ];
        let added = run(&dir, &args).await;
        assert_eq!(added.code, 0, "{}", added.err);
        added.json()["current"].clone()
    };
    assert_eq!(add("First").await, true);
    assert_eq!(add("Second").await, false);
    let current = run(&dir, &["instance", "current", "--json"]).await;
    assert_eq!(current.json()["name"], "First");

    let removed = run(&dir, &["instance", "remove", "First", "--yes"]).await;
    assert_eq!(removed.code, 0, "{}", removed.err);
    assert_eq!(add("Third").await, false);
    let none = run(&dir, &["instance", "current"]).await;
    assert_eq!(
        none.code, 3,
        "nobody is moved to another instance: {}",
        none.out
    );
}

#[tokio::test]
async fn the_instance_list_is_added_to_switched_renamed_and_emptied() {
    let (origin, _) = start().await;
    let (other, _) = start().await;
    let dir = temp("list");

    let empty = run(&dir, &["instance", "list"]).await;
    assert_eq!(empty.code, 0);
    assert_eq!(
        empty.out,
        "Your instance list is empty. Add one with `kaeso instance add <address>`.\n"
    );
    let none = run(&dir, &["whoami"]).await;
    assert_eq!(none.code, 3);
    assert_eq!(
        none.err,
        "Error: Your instance list is empty.\nAdd one with `kaeso instance add <address>`, or sign in right away with `kaeso login <address>`.\n"
    );

    let host = origin.trim_start_matches("http://");
    let added = run(&dir, &["instance", "add", host, "--name", "Work"]).await;
    assert_eq!(added.code, 0, "{}", added.err);
    assert_eq!(
        added.out,
        format!("✓ Added Work ({host}).\nSign in with `kaeso login`.\n")
    );
    let twice = run(&dir, &["instance", "add", &origin, "--json"]).await;
    assert_eq!(twice.json()["added"], false);
    assert_eq!(twice.json()["name"], "Work");

    let other_host = other.trim_start_matches("http://");
    let second = run(&dir, &["instance", "add", &other, "--no-use", "--json"]).await;
    assert_eq!(second.json()["current"], false);
    assert_eq!(second.json()["name"], other_host);

    let listed = run(&dir, &["instance", "list"]).await;
    assert_eq!(
        listed.out,
        format!(
            "   {:<15}  {:<22}  SIGNED IN  LAST USED\n\
             *  {:<15}  {origin:<22}  no         -\n   \
             {other_host:<15}  {other:<22}  no         -\n",
            "NAME", "ADDRESS", "Work"
        ),
        "{}",
        listed.out
    );

    let switched = run(&dir, &["instance", "use", other_host]).await;
    assert_eq!(switched.out, format!("✓ Now using {other_host}.\n"));
    let renamed = run(&dir, &["instance", "rename", other_host, "Staging"]).await;
    assert_eq!(
        renamed.out,
        format!("✓ {other_host} is now called Staging.\n")
    );
    let current = run(&dir, &["instance", "current", "--json"]).await;
    assert_eq!(current.json()["name"], "Staging");
    let taken = run(&dir, &["instance", "rename", "Staging", "work"]).await;
    assert_eq!(taken.code, 7);
    assert_eq!(
        taken.err,
        "Error: Another instance is already called \"work\".\nChoose another name; `kaeso instance list` shows the ones in use.\n"
    );
    let flagged = run(&dir, &["instance", "current", "-i", "work", "--json"]).await;
    assert_eq!(flagged.json()["name"], "Work");
    let by_env = Ran::of(
        kaeso(&dir, &["instance", "current", "--json"])
            .env("KAESO_INSTANCE", "Work")
            .output()
            .await
            .unwrap(),
    );
    assert_eq!(by_env.json()["url"], origin);

    let unknown = run(&dir, &["instance", "use", "nowhere", "--json"]).await;
    assert_eq!(unknown.code, 3);
    assert_eq!(unknown.error()["code"], "no_instance");
    assert_eq!(unknown.out, "");

    let removed = run(&dir, &["instance", "remove", "Staging"]).await;
    assert_eq!(removed.code, 0, "{}", removed.err);
    assert_eq!(
        removed.out,
        format!(
            "✓ Removed Staging ({other_host}).\nNo instance is the current one now; choose one with `kaeso instance use <instance>`.\n"
        )
    );
    let file: Value =
        serde_json::from_slice(&std::fs::read(dir.join("instances.json")).unwrap()).unwrap();
    assert_eq!(file["version"], 1);
    assert_eq!(file["current"], Value::Null);
    assert_eq!(file["instances"].as_array().unwrap().len(), 1);
    assert_eq!(file["instances"][0]["url"], origin);
}

#[tokio::test]
async fn an_address_that_is_no_kaeso_instance_is_not_added() {
    let dir = temp("probe");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(|| async { (StatusCode::NOT_FOUND, "nothing here") });
    tokio::spawn(async move { axum::serve(listener, app).await });
    let other = run(&dir, &["instance", "add", &origin, "--json"]).await;
    assert_eq!(other.code, 9, "{}", other.err);
    assert_eq!(other.error()["code"], "unreachable");

    let closed = run(&dir, &["instance", "add", "http://127.0.0.1:1"]).await;
    assert_eq!(closed.code, 9);
    assert!(
        closed.err.starts_with("Error: Can't reach 127.0.0.1:1"),
        "{}",
        closed.err
    );

    let plain = run(&dir, &["instance", "add", "http://kaeso.example.com"]).await;
    assert_eq!(plain.code, 2);
    assert!(!dir.join("instances.json").exists());
}

#[tokio::test]
async fn a_device_sign_in_shows_its_code_keeps_the_tokens_apart_and_signs_out() {
    let (origin, shared) = start().await;
    let dir = temp("device");
    let host = origin.trim_start_matches("http://");

    let signed = device_login(&dir, &origin).await;
    assert_eq!(signed.code, 0, "{}", signed.err);
    let event: Value = serde_json::from_str(signed.err.lines().next().unwrap()).unwrap();
    assert_eq!(event["event"], "device_code");
    assert_eq!(event["user_code"], "BCDF-GHJK");
    assert_eq!(event["verification_uri"], format!("{origin}/device"));
    let result = signed.json();
    assert_eq!(result["user"]["email"], "owner@example.com");
    assert_eq!(result["credential_store"], "file");
    assert_eq!(result["instance"]["signed_in"], true);
    assert_eq!(shared.lock().unwrap().polls, 2);

    let instances = std::fs::read_to_string(dir.join("instances.json")).unwrap();
    assert!(!instances.contains("kso_"), "{instances}");
    let credentials = std::fs::read_to_string(dir.join("credentials.json")).unwrap();
    assert!(credentials.contains("kso_at_1") && credentials.contains("kso_rt_1"));

    let who = run(&dir, &["whoami"]).await;
    assert_eq!(
        who.out,
        format!(
            "Ada Okafor <owner@example.com>\nInstance         {host}\nSign-in kept in  a file only you can read\nOrganizations    Northwind (Owner), Contoso 团队 (Member)\n"
        )
    );
    let german = Ran::of(
        kaeso(&dir, &["whoami"])
            .env("KAESO_LANG", "de")
            .output()
            .await
            .unwrap(),
    );
    assert!(
        german
            .out
            .contains("Northwind (Inhaber), Contoso 团队 (Member)"),
        "{}",
        german.out
    );
    let orgs = run(&dir, &["org", "list"]).await;
    assert_eq!(
        orgs.out,
        "NAME                                   ROLE    ID\n\
         Northwind                              Owner   org_northwind\n\
         Contoso 团队 (scheduled for deletion)  Member  org_contoso\n"
    );

    let out = run(&dir, &["logout"]).await;
    assert_eq!(out.out, format!("✓ Signed out of {host}.\n"));
    assert_eq!(shared.lock().unwrap().revoked, ["kso_at_1"]);
    assert!(!dir.join("credentials.json").exists());
    let again = run(&dir, &["logout", "--json"]).await;
    assert_eq!(again.json()["signed_out"], false);

    let nobody = run(&dir, &["whoami"]).await;
    assert_eq!(nobody.code, 4);
    assert_eq!(
        nobody.err,
        format!(
            "Error: You aren't signed in to {host}.\nSign in with `kaeso login --instance \"{host}\"`.\n"
        )
    );
}

#[tokio::test]
async fn a_throttled_sign_in_says_when_to_try_again() {
    let (origin, shared) = start().await;
    shared.lock().unwrap().limited = true;
    let dir = temp("limited");
    let host = origin.trim_start_matches("http://");
    let limited = run(&dir, &["login", &origin, "--device"]).await;
    assert_eq!(limited.code, 8, "{}", limited.err);
    assert_eq!(
        limited.err,
        format!(
            "Error: {host} got too many sign-in attempts from your address.\nTry again in 56 min.\n"
        )
    );
}

#[tokio::test]
async fn a_denied_device_sign_in_stops_with_its_own_exit_code() {
    let (origin, shared) = start().await;
    shared.lock().unwrap().denied = true;
    let dir = temp("denied");
    let denied = device_login(&dir, &origin).await;
    assert_eq!(denied.code, 11, "{}", denied.err);
    assert_eq!(denied.out, "");
    assert!(
        denied
            .err
            .contains("Nothing was changed; run `kaeso login` again if you meant to allow it."),
        "{}",
        denied.err
    );
    assert!(!dir.join("credentials.json").exists());
}

#[tokio::test]
async fn the_browser_sign_in_takes_only_its_own_callback_and_proves_its_verifier() {
    let (origin, shared) = start().await;
    let dir = temp("browser");
    let mut child = kaeso(&dir, &["login", &origin, "--json"]).spawn().unwrap();
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    let event: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(event["event"], "authorize_url");
    let url = url::Url::parse(event["url"].as_str().unwrap()).unwrap();
    assert!(
        url.as_str()
            .starts_with(&format!("{origin}/oauth/authorize?"))
    );
    let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["client_id"], "agc_cli");
    assert_eq!(q["code_challenge_method"], "S256");
    assert_eq!(q["scope"], "kaeso");
    shared.lock().unwrap().challenge = q["code_challenge"].clone();
    let redirect = &q["redirect_uri"];
    assert!(redirect.starts_with("http://127.0.0.1:") && redirect.ends_with("/callback"));

    let port = redirect
        .trim_start_matches("http://127.0.0.1:")
        .trim_end_matches("/callback");
    let _silent = tokio::net::TcpStream::connect(format!("127.0.0.1:{port}"))
        .await
        .unwrap();

    let http = reqwest::Client::new();
    let forged = http
        .get(format!("{redirect}?code=kso_ac_evil&state=guess"))
        .send()
        .await
        .unwrap();
    assert_eq!(forged.status(), StatusCode::NOT_FOUND);
    let answered = http
        .get(format!(
            "{redirect}?code=kso_ac_1&state={}&iss={origin}",
            q["state"]
        ))
        .send()
        .await
        .unwrap();
    let page = answered.text().await.unwrap();
    assert!(page.contains("You're signed in"), "{page}");
    assert!(page.contains("<html lang=\"en\">"), "{page}");

    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .await
        .unwrap();
    assert!(child.wait().await.unwrap().success());
    let result: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(result["user"]["name"], "Ada Okafor");
    assert_eq!(result["instance"]["current"], true);
}

#[tokio::test]
async fn projects_page_through_the_api_and_errors_keep_their_meaning() {
    let (origin, shared) = start().await;
    let dir = temp("projects");
    device_login(&dir, &origin).await;

    let ambiguous = run(&dir, &["project", "list"]).await;
    assert_eq!(ambiguous.code, 2);
    assert_eq!(
        ambiguous.err,
        "Error: You belong to more than one organization; say which with --org.\n`kaeso org list` shows the organizations and their ids.\n"
    );
    let listed = run(&dir, &["project", "list", "--org", "northwind"]).await;
    assert_eq!(
        listed.out,
        "NAME     CREATED     ID\nConsole  2026-01-15  prj_console\nDocs     2026-03-01  prj_docs\n",
        "{}",
        listed.err
    );
    let archived = run(
        &dir,
        &[
            "project",
            "list",
            "--org",
            "org_northwind",
            "--archived",
            "--json",
        ],
    )
    .await;
    let all = archived.json();
    assert_eq!(all["organization"], "org_northwind");
    assert_eq!(all["projects"].as_array().unwrap().len(), 3);
    let limited = run(
        &dir,
        &[
            "project",
            "list",
            "--org",
            "Northwind",
            "--limit",
            "1",
            "--json",
        ],
    )
    .await;
    assert_eq!(limited.json()["projects"].as_array().unwrap().len(), 1);

    let forbidden = run(
        &dir,
        &["project", "list", "--org", "Contoso 团队", "--json"],
    )
    .await;
    assert_eq!(forbidden.code, 5);
    assert_eq!(forbidden.error()["code"], "permission_denied");
    assert_eq!(
        forbidden.error()["message"],
        format!(
            "This sign-in to {} doesn't have the right projects.view.",
            origin.trim_start_matches("http://")
        )
    );
    assert_eq!(
        forbidden.error()["hint"],
        "Sign in again with `kaeso login` and allow projects.view, or ask an admin of the organization."
    );

    let by_key = Ran::of(
        kaeso(
            &dir,
            &["project", "list", "--org", "org_northwind", "--json"],
        )
        .env("KAESO_TOKEN", KEY)
        .output()
        .await
        .unwrap(),
    );
    assert_eq!(by_key.code, 0, "{}", by_key.err);
    assert_eq!(by_key.json()["organization"], "org_northwind");
    let key_by_name = Ran::of(
        kaeso(&dir, &["project", "list", "--org", "Northwind", "--json"])
            .env("KAESO_TOKEN", format!(" {KEY}"))
            .output()
            .await
            .unwrap(),
    );
    assert_eq!(key_by_name.code, 5);
    assert_eq!(
        key_by_name.error()["message"],
        "The key in KAESO_TOKEN belongs to one organization and can't list the organizations of an account."
    );
    assert_eq!(
        key_by_name.error()["hint"],
        "Name the organization by its id, as in `--org org_…`."
    );

    let key_orgs = Ran::of(
        kaeso(&dir, &["org", "list", "--json"])
            .env("KAESO_TOKEN", KEY)
            .output()
            .await
            .unwrap(),
    );
    let hint = key_orgs.error()["hint"].as_str().unwrap().to_owned();
    assert!(
        hint.starts_with("Unset KAESO_TOKEN and sign in with `kaeso login --instance \"")
            && hint.ends_with("\"` to see your organizations."),
        "{hint}"
    );

    let by_token = Ran::of(
        kaeso(&dir, &["whoami", "--json"])
            .env("KAESO_TOKEN", "kso_at_env")
            .output()
            .await
            .unwrap(),
    );
    assert_eq!(by_token.json()["credential_store"], "environment");
    let bad_token = Ran::of(
        kaeso(&dir, &["org", "list", "--json"])
            .env("KAESO_TOKEN", "kso_at_wrong")
            .output()
            .await
            .unwrap(),
    );
    assert_eq!(bad_token.code, 4);
    assert_eq!(bad_token.error()["request_id"], "req_test");
    assert_eq!(shared.lock().unwrap().refreshes, 0);

    shared.lock().unwrap().revoked.push("kso_at_1".into());
    let renewed = run(&dir, &["org", "list", "--json"]).await;
    assert_eq!(renewed.code, 0, "{}", renewed.err);
    assert_eq!(shared.lock().unwrap().refreshes, 1);
    assert!(
        std::fs::read_to_string(dir.join("credentials.json"))
            .unwrap()
            .contains("kso_at_2")
    );
}

#[tokio::test]
async fn help_usage_errors_and_completions_read_the_same_for_people_and_agents() {
    let dir = temp("help");
    let help = run(&dir, &["--help"]).await;
    assert_eq!(help.code, 0);
    for word in [
        "instance",
        "login",
        "logout",
        "whoami",
        "org",
        "project",
        "completions",
        "KAESO_INSTANCE",
        "NO_COLOR",
        "--json",
    ] {
        assert!(
            help.out.contains(word),
            "{word} is missing from:\n{}",
            help.out
        );
    }
    assert!(!help.out.contains('\u{1b}'));
    let bare = run(&dir, &[]).await;
    assert_eq!(bare.code, 2);

    let typo = run(&dir, &["instnce"]).await;
    assert_eq!(typo.code, 2);
    assert!(typo.err.starts_with("Error: "), "{}", typo.err);
    assert!(typo.err.contains("instance"), "{}", typo.err);
    let bare_json = run(&dir, &["instance", "--json"]).await;
    assert_eq!(bare_json.code, 2);
    assert_eq!(bare_json.error()["code"], "usage");
    let typo_json = run(&dir, &["whoami", "--nope", "--json"]).await;
    assert_eq!(typo_json.code, 2);
    assert_eq!(typo_json.error()["code"], "usage");
    assert_eq!(typo_json.error()["exit_code"], 2);
    let close = run(&dir, &["completions", "tcsh"]).await;
    assert_eq!(close.code, 2);
    assert!(close.err.contains("Did you mean `zsh`?"), "{}", close.err);
    let far = run(&dir, &["completions", "nushell-on-windows"]).await;
    assert_eq!(far.code, 2);
    assert!(
        far.err
            .contains("It takes one of: bash, elvish, fish, powershell, zsh."),
        "{}",
        far.err
    );

    let german = Ran::of(
        kaeso(&dir, &["instance", "list"])
            .env("KAESO_LANG", "de")
            .output()
            .await
            .unwrap(),
    );
    assert!(german.out.starts_with("Ihre Instanzliste ist leer."));
    let chinese = Ran::of(
        kaeso(&dir, &["instance", "--help"])
            .env("LANG", "zh_CN.UTF-8")
            .env_remove("KAESO_LANG")
            .output()
            .await
            .unwrap(),
    );
    assert!(chinese.out.contains("用法："), "{}", chinese.out);
    assert!(chinese.out.contains("[选项] <命令>"), "{}", chinese.out);
    assert!(chinese.out.contains("[别名：ls]"), "{}", chinese.out);
    assert!(!chinese.out.contains("alias"), "{}", chinese.out);
    let shells = Ran::of(
        kaeso(&dir, &["completions", "--help"])
            .env("KAESO_LANG", "de")
            .output()
            .await
            .unwrap(),
    );
    assert!(shells.out.contains("[OPTIONEN]"), "{}", shells.out);
    assert!(
        shells.out.contains("[mögliche Werte: bash"),
        "{}",
        shells.out
    );

    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let script = run(&dir, &["completions", shell]).await;
        assert_eq!(script.code, 0);
        assert!(script.out.contains("kaeso"), "{shell}");
    }
}

#[tokio::test]
async fn signing_in_to_a_read_only_demo_says_that_it_is_one() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route(
        "/platform/v1/auth/methods",
        get(|| async { Json(json!({ "password": true, "setup_required": false, "demo": true })) }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await });
    let dir = temp("demo");
    let added = run(&dir, &["instance", "add", &origin, "--name", "Demo"]).await;
    assert_eq!(added.code, 0, "{}", added.err);
    for how in ["--device", "--no-browser"] {
        let ran = run(&dir, &["login", how]).await;
        assert_eq!(ran.code, 5, "{how}: {}", ran.err);
        assert!(
            ran.err
                .contains("Demo is a read-only demo, which kaeso can't sign in to.")
                && ran.err.contains(&format!("Open {origin} in a browser")),
            "{how}: {}",
            ran.err
        );
    }
}

// An app keeps the command's input open, and the command asks Docker while it waits for that to close.
#[test]
fn a_command_whose_input_stays_open_goes_on() {
    let folder = temp("input");
    // A program that knows no `info` stands in for Docker.
    let docker = folder.join(format!("docker{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_kaeso"), docker).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_kaeso"))
        .args(["--json", "--events", "up", "local", "--no-open"])
        .env("KAESO_CONFIG_DIR", &folder)
        .env("KAESO_DOCKER_FOLDERS", &folder)
        .env("KAESO_LANG", "en")
        .env("PATH", &folder)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut output = child.stdout.take().unwrap();
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut output, &mut text);
        let _ = said.send(text);
    });
    let text = heard.recv_timeout(std::time::Duration::from_secs(30));
    let _ = child.kill();
    let _ = child.wait();
    let text = text.unwrap();
    assert!(text.contains(r#""event":"failed""#), "{text}");
}

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use crate::common;

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use common::{App, Owner};
use ed25519_dalek::{Signature, VerifyingKey};
use kaeso_crypto::proof::{self, Work};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const RUNNING: &str = env!("CARGO_PKG_VERSION");
const WORK: Work = Work {
    memory_kib: 64,
    passes: 1,
    bits: 3,
};
const SALT: [u8; 16] = [7; 16];

#[derive(Default)]
struct Receiver {
    registrations: Vec<Value>,
    known: HashSet<String>,
    challenges: u32,
    feedback: Vec<(HeaderMap, Vec<u8>)>,
    agents: Vec<(&'static str, Option<String>)>,
    forget_once: bool,
    refuse: Option<(u16, &'static str, Option<&'static str>)>,
}

type Shared = Arc<Mutex<Receiver>>;

fn refusal(status: u16, code: &str, retry: Option<&str>) -> Response {
    let mut resp = (
        StatusCode::from_u16(status).unwrap(),
        axum::Json(json!({ "error": format!("refused: {code}"), "code": code })),
    )
        .into_response();
    if let Some(r) = retry {
        resp.headers_mut()
            .insert(header::RETRY_AFTER, r.parse().unwrap());
    }
    resp
}

// The receiver's checks, as update.kaeso.app makes them: the profile, the digest, the signature.
fn verified(uri: &Uri, headers: &HeaderMap, body: &[u8], extra: &[&str]) -> Result<String, String> {
    let value = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| format!("no {name}"))
    };
    let digest = value("content-digest")?;
    if digest != format!("sha-256=:{}:", STANDARD.encode(Sha256::digest(body))) {
        return Err("digest".into());
    }
    let input = value("signature-input")?;
    let params = input.strip_prefix("kaeso=").ok_or("label")?;
    let mut components = vec!["\"@method\"", "\"@path\"", "\"content-digest\""];
    components.extend(extra);
    let list = format!("({})", components.join(" "));
    if !params.starts_with(&format!("{list};created="))
        || !params.ends_with(";alg=\"ed25519\";tag=\"kaeso-feedback\"")
    {
        return Err(format!("profile: {params}"));
    }
    let keyid = params
        .split(";keyid=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .ok_or("keyid")?
        .to_owned();
    let mut lines = vec![
        "\"@method\": POST".to_owned(),
        format!("\"@path\": {}", uri.path()),
        format!("\"content-digest\": {digest}"),
    ];
    for name in extra {
        let name = name.trim_matches('"');
        lines.push(format!("\"{name}\": {}", value(name)?));
    }
    lines.push(format!("\"@signature-params\": {params}"));
    let signature = value("signature")?;
    let raw = signature
        .strip_prefix("kaeso=:")
        .and_then(|s| s.strip_suffix(':'))
        .ok_or("signature form")?;
    let sig = Signature::from_slice(&STANDARD.decode(raw).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let public: [u8; 32] = URL_SAFE_NO_PAD
        .decode(&keyid)
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| "key length")?;
    VerifyingKey::from_bytes(&public)
        .map_err(|e| e.to_string())?
        .verify_strict(lines.join("\n").as_bytes(), &sig)
        .map_err(|e| e.to_string())?;
    Ok(keyid)
}

fn saw(r: &Shared, path: &'static str, headers: &HeaderMap) {
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    r.lock().unwrap().agents.push((path, agent));
}

async fn releases(State(r): State<Shared>, headers: HeaderMap) -> Response {
    saw(&r, "releases", &headers);
    ([(header::ETAG, "\"empty\"")], axum::Json(json!([]))).into_response()
}

async fn register(
    State(r): State<Shared>,
    uri: Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    saw(&r, "keys", &headers);
    let keyid = match verified(&uri, &headers, &body, &[]) {
        Ok(k) => k,
        Err(e) => return refusal(401, &format!("bad_signature {e}"), None),
    };
    let mut r = r.lock().unwrap();
    r.registrations.push(serde_json::from_slice(&body).unwrap());
    r.known.insert(keyid);
    (
        StatusCode::CREATED,
        axum::Json(
            json!({ "key": "0000", "registered_at": "2026-12-04T12:00:00Z", "established": false }),
        ),
    )
        .into_response()
}

async fn challenge(
    State(r): State<Shared>,
    uri: Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    saw(&r, "challenge", &headers);
    let keyid = match verified(&uri, &headers, &body, &[]) {
        Ok(k) => k,
        Err(e) => return refusal(401, &format!("bad_signature {e}"), None),
    };
    let mut r = r.lock().unwrap();
    if r.forget_once {
        r.forget_once = false;
        r.known.clear();
    }
    if !r.known.contains(&keyid) {
        return refusal(401, "unknown_key", None);
    }
    r.challenges += 1;
    axum::Json(json!({
        "challenge": format!("v1.test.{}", r.challenges),
        "algorithm": "argon2id",
        "salt": URL_SAFE_NO_PAD.encode(SALT),
        "memory_kib": WORK.memory_kib,
        "passes": WORK.passes,
        "bits": WORK.bits,
        "expires_at": "2026-12-04T12:10:00Z",
    }))
    .into_response()
}

async fn take(
    State(r): State<Shared>,
    uri: Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    saw(&r, "feedback", &headers);
    let keyid = match verified(
        &uri,
        &headers,
        &body,
        &["\"kaeso-challenge\"", "\"kaeso-proof\""],
    ) {
        Ok(k) => k,
        Err(e) => return refusal(401, &format!("bad_signature {e}"), None),
    };
    let token = headers["kaeso-challenge"].to_str().unwrap().to_owned();
    let nonce: u64 = headers["kaeso-proof"].to_str().unwrap().parse().unwrap();
    if !proof::verify(WORK, &SALT, &token, &body, nonce) {
        return refusal(400, "bad_proof", None);
    }
    let mut r = r.lock().unwrap();
    if !r.known.contains(&keyid) {
        return refusal(401, "unknown_key", None);
    }
    if let Some((status, code, retry)) = r.refuse {
        return refusal(status, code, retry);
    }
    r.feedback.push((headers, body.to_vec()));
    let id = format!("fb_{}", r.feedback.len());
    (
        StatusCode::CREATED,
        axum::Json(json!({ "id": id, "received_at": "2026-12-04T12:00:01Z" })),
    )
        .into_response()
}

async fn receiver() -> (Shared, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let shared = Shared::default();
    let router = Router::new()
        .route("/v1/releases.json", get(releases))
        .route("/v1/feedback/keys", post(register))
        .route("/v1/feedback/challenge", post(challenge))
        .route("/v1/feedback", post(take))
        .with_state(shared.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (shared, format!("{base}/v1/releases.json"))
}

// The usage report on by configuration, so every test shows feedback working beside a report that goes out.
async fn start(s: &TestServices, url: &str, extra: &[(&str, &str)]) -> App {
    let mut env = vec![
        ("KAESO_UPDATES_RELEASES_URL", url),
        ("KAESO_UPDATES_CHECK", "true"),
        ("KAESO_USAGE_REPORT", "on"),
    ];
    env.extend_from_slice(extra);
    App::start_with(s, &env).await
}

fn feedback(message: &str) -> Value {
    json!({
        "schema": 1,
        "kind": "problem",
        "message": message,
        "reply_to": null,
        "details": null,
    })
}

fn with_details(message: &str, page: &str) -> Value {
    json!({
        "schema": 1,
        "kind": "idea",
        "message": message,
        "reply_to": "owner@example.com",
        "details": {
            "version": RUNNING,
            "deploy": "other",
            "browser": "Firefox 140",
            "system": "macOS",
            "page": page,
        },
    })
}

async fn send(app: &App, cookie: &str, body: Value) -> common::Resp {
    app.post("/me/feedback", body, Some(cookie)).await
}

async fn offered(app: &App, owner: &Owner) -> bool {
    app.get("/auth/session", &owner.cookie).await.body["feedback"]
        .as_bool()
        .unwrap()
}

#[tokio::test]
async fn a_feedback_goes_signed_with_proof_and_exactly_the_body_the_console_showed() {
    let s = TestServices::start().await;
    let (r, url) = receiver().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;
    assert!(offered(&app, &owner).await);

    let info = app
        .get("/me/feedback", &owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(info["state"], "ready");
    assert_eq!(info["version"], RUNNING);
    assert_eq!(info["deploy"], "other");
    assert_eq!(info["reply_to"], "owner@example.com");
    assert_eq!(info["max_message"], 2000);
    assert_eq!(info["destination"], "127.0.0.1");

    let before = kaeso_store::pg::credentials::key_id_usage(&app.state.pg)
        .await
        .unwrap();
    let message = "Löschen geht nicht 🙂\nZweite Zeile";
    let body = with_details(message, "/orgs/$org/projects/$project/logs");
    let sent = send(&app, &owner.cookie, body.clone())
        .await
        .expect_status(StatusCode::CREATED)
        .body;
    assert_eq!(sent["id"], "fb_1");
    assert_eq!(sent["destination"], "127.0.0.1");

    let (headers, raw, registrations) = {
        let r = r.lock().unwrap();
        (
            r.feedback[0].0.clone(),
            r.feedback[0].1.clone(),
            r.registrations.clone(),
        )
    };
    let expected = format!(
        "{{\"schema\":1,\"kind\":\"idea\",\"message\":{},\"reply_to\":\"owner@example.com\",\"details\":{{\"version\":\"{RUNNING}\",\"deploy\":\"other\",\"browser\":\"Firefox 140\",\"system\":\"macOS\",\"page\":\"/orgs/$org/projects/$project/logs\"}}}}",
        serde_json::to_string(message).unwrap()
    );
    assert_eq!(
        String::from_utf8(raw.clone()).unwrap(),
        expected,
        "the console's fields, in the console's order, and nothing else"
    );
    assert_eq!(
        registrations,
        [json!({ "schema": 1 })],
        "the key alone, which its own signature vouches for"
    );
    assert_eq!(
        headers[header::USER_AGENT].to_str().unwrap(),
        "kaeso-gateway"
    );
    let agents = r.lock().unwrap().agents.clone();
    for path in ["keys", "challenge", "feedback"] {
        assert!(agents.iter().any(|(p, _)| *p == path), "{path}: {agents:?}");
    }
    assert!(
        agents
            .iter()
            .all(|(_, a)| a.as_deref() == Some("kaeso-gateway")),
        "every request to the release server names the gateway, never its version: {agents:?}"
    );
    for private in [
        header::COOKIE,
        header::AUTHORIZATION,
        header::REFERER,
        header::ORIGIN,
    ] {
        assert!(headers.get(&private).is_none(), "{private}");
    }
    let text = String::from_utf8(raw).unwrap();
    for never in [
        owner.org_id.as_str(),
        owner.user_id.as_str(),
        "Checkout",
        "kaeso_session",
    ] {
        assert!(!text.contains(never), "{never} in {text}");
    }

    let after = kaeso_store::pg::credentials::key_id_usage(&app.state.pg)
        .await
        .unwrap();
    let count = |usage: &[(String, i64)]| usage.iter().map(|(_, n)| n).sum::<i64>();
    assert_eq!(
        count(&after),
        count(&before) + 1,
        "the sealed seed counts for master key rotation"
    );

    let view = app
        .get("/instance/feedback", &owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(view["enabled"], true);
    assert_eq!(view["offered"], true);
    assert_eq!(view["key"]["fingerprint"].as_str().unwrap().len(), 16);
    assert!(view["key"]["registered_at"].is_string());
    assert!(view["last_sent_at"].is_string());

    send(&app, &owner.cookie, feedback("Second one"))
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(
        r.lock().unwrap().registrations.len(),
        1,
        "the key is registered once"
    );

    let audit = app
        .get(
            "/instance/audit-log?action=instance.feedback_sent",
            &owner.cookie,
        )
        .await
        .body;
    let events = audit["data"].as_array().unwrap();
    assert_eq!(events.len(), 2, "{audit}");
    let logged = events.iter().map(Value::to_string).collect::<String>();
    assert!(
        !logged.contains("Second one") && !logged.contains("Zweite"),
        "never the message: {logged}"
    );
    assert!(logged.contains("\"kind\":\"idea\""), "{logged}");
    s.cleanup().await;
}

#[tokio::test]
async fn every_member_may_send_but_keys_may_not_and_wrong_fields_never_leave() {
    let s = TestServices::start().await;
    let (r, url) = receiver().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;
    let (member, _) = common::join(
        &app,
        &owner,
        json!({ "email": "ada@example.com", "role": "member" }),
        "Ada",
    )
    .await;
    assert_eq!(
        app.get("/auth/session", &member).await.body["feedback"],
        true
    );
    send(&app, &member, feedback("From a member"))
        .await
        .expect_status(StatusCode::CREATED);

    let key = app
        .post(
            &format!(
                "/orgs/{}/projects/{}/keys",
                owner.org_id,
                common::first_project(&app, &owner).await
            ),
            json!({ "name": "app" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let refused = app
        .with_key(
            Method::POST,
            "/me/feedback",
            Some(feedback("From a key")),
            &key,
        )
        .await;
    assert!(matches!(refused.status.as_u16(), 401 | 403), "{refused:?}");

    for (body, param) in [
        (
            with_details("x", "/orgs/org_7k2m9q4x/projects"),
            "details.page",
        ),
        (with_details("x", "/orgs/$org?tab=keys"), "details.page"),
        (
            json!({ "schema": 1, "kind": "problem", "message": "x", "reply_to": null, "details": { "version": "0.0.1", "deploy": "other", "browser": null, "system": null, "page": "/" } }),
            "details",
        ),
        (
            json!({ "schema": 1, "kind": "problem", "message": "x", "reply_to": null, "details": { "version": RUNNING, "deploy": "helm", "browser": null, "system": null, "page": "/" } }),
            "details",
        ),
        (
            json!({ "schema": 1, "kind": "rant", "message": "x", "reply_to": null, "details": null }),
            "kind",
        ),
        (feedback("   "), "message"),
        (feedback(&"a".repeat(2001)), "message"),
        (feedback("bell\u{7}"), "message"),
        (
            json!({ "schema": 1, "kind": "idea", "message": "x", "reply_to": "not an address", "details": null }),
            "reply_to",
        ),
    ] {
        let resp = send(&app, &owner.cookie, body)
            .await
            .expect_status(StatusCode::BAD_REQUEST);
        assert_eq!(resp.body["error"]["param"], param, "{resp:?}");
    }
    let extra = send(&app, &owner.cookie, json!({ "schema": 1, "kind": "idea", "message": "x", "reply_to": null, "details": null, "org": "Acme" })).await;
    assert_eq!(extra.status, StatusCode::BAD_REQUEST, "{extra:?}");
    assert_eq!(
        r.lock().unwrap().feedback.len(),
        1,
        "nothing refused reached the release server"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn it_is_off_with_its_setting_and_without_release_checks_but_not_without_the_usage_report() {
    let (_r, url) = receiver().await;
    let s = TestServices::start().await;
    let app = start(&s, &url, &[("KAESO_USAGE_REPORT", "off")]).await;
    let owner = app.setup().await;
    let report = app.get("/instance/usage-report", &owner.cookie).await.body;
    assert_eq!(report["sending"], false, "`off` turns the report off");
    assert_eq!(report["stopped_by"], "config");
    assert!(
        offered(&app, &owner).await,
        "feedback doesn't ride on the report"
    );
    assert_eq!(
        app.get("/me/feedback", &owner.cookie).await.body["stopped_by"],
        Value::Null
    );
    send(&app, &owner.cookie, feedback("x"))
        .await
        .expect_status(StatusCode::CREATED);
    s.cleanup().await;

    for (env, why) in [
        (("KAESO_FEEDBACK", "off"), "config"),
        (("KAESO_UPDATES_CHECK", "false"), "update_checks"),
    ] {
        let s = TestServices::start().await;
        let app = start(&s, &url, &[env]).await;
        let owner = app.setup().await;
        assert!(!offered(&app, &owner).await, "{why}");
        let info = app.get("/me/feedback", &owner.cookie).await.body;
        assert_eq!(info["state"], "off");
        assert_eq!(info["stopped_by"], why);
        send(&app, &owner.cookie, feedback("x"))
            .await
            .expect_status(StatusCode::CONFLICT);
        assert_eq!(
            app.get("/instance/feedback", &owner.cookie).await.body["stopped_by"],
            why
        );
        s.cleanup().await;
    }
}

#[tokio::test]
async fn instance_admins_turn_it_off_for_everyone_and_the_reports_switch_leaves_it_alone() {
    let s = TestServices::start().await;
    let (_r, url) = receiver().await;
    // `KAESO_USAGE_REPORT` unset, so the report's console switch decides and isn't overridden by the configuration.
    let app = start(&s, &url, &[("KAESO_USAGE_REPORT", "")]).await;
    let owner = app.setup().await;
    let (member, _) = common::join(
        &app,
        &owner,
        json!({ "email": "ada@example.com", "role": "member" }),
        "Ada",
    )
    .await;
    app.call(
        Method::PATCH,
        "/instance/feedback",
        Some(json!({ "enabled": false })),
        Some(&member),
    )
    .await
    .expect_status(StatusCode::FORBIDDEN);
    let view = app
        .call(
            Method::PATCH,
            "/instance/feedback",
            Some(json!({ "enabled": false })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(view["enabled"], false);
    assert_eq!(view["offered"], false);
    assert_eq!(
        view["stopped_by"],
        Value::Null,
        "only what overrides the switch"
    );
    assert!(!offered(&app, &owner).await);
    assert_eq!(
        app.get("/me/feedback", &owner.cookie).await.body["stopped_by"],
        "admin"
    );
    send(&app, &member, feedback("x"))
        .await
        .expect_status(StatusCode::CONFLICT);

    app.call(
        Method::PATCH,
        "/instance/feedback",
        Some(json!({ "enabled": true })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    assert!(offered(&app, &owner).await);
    for enabled in [true, false] {
        let report = app
            .call(
                Method::PATCH,
                "/instance/usage-report",
                Some(json!({ "enabled": enabled })),
                Some(&owner.cookie),
            )
            .await
            .expect_status(StatusCode::OK)
            .body;
        assert_eq!(report["sending"], enabled, "the switch decides the report");
        assert!(
            offered(&app, &owner).await,
            "the usage report's switch is the report's alone"
        );
    }
    let audit = app
        .get(
            "/instance/audit-log?action=instance.feedback",
            &owner.cookie,
        )
        .await
        .body;
    let switched = audit["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["action"] == "instance.feedback")
        .count();
    assert_eq!(switched, 2, "{audit}");
    s.cleanup().await;
}

#[tokio::test]
async fn a_person_sends_five_an_hour_and_refusals_dont_count() {
    let s = TestServices::start().await;
    let (r, url) = receiver().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;

    r.lock().unwrap().refuse = Some((503, "feedback_closed", Some("120")));
    let closed = send(&app, &owner.cookie, feedback("x"))
        .await
        .expect_status(StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        closed.body["error"]["message"],
        "127.0.0.1 isn't taking feedback right now; try again later."
    );
    let info = app.get("/me/feedback", &owner.cookie).await.body;
    assert_eq!(info["state"], "closed");
    assert!(info["retry_at"].is_string());
    send(&app, &owner.cookie, feedback("x"))
        .await
        .expect_status(StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        r.lock().unwrap().challenges,
        1,
        "a closed release server isn't asked again until it said"
    );

    app.clock.advance(time::Duration::minutes(3));
    r.lock().unwrap().refuse = None;
    for i in 0..5 {
        send(&app, &owner.cookie, feedback(&format!("number {i}")))
            .await
            .expect_status(StatusCode::CREATED);
    }
    let limited = send(&app, &owner.cookie, feedback("six"))
        .await
        .expect_status(StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.get(header::RETRY_AFTER).is_some());
    assert_eq!(r.lock().unwrap().feedback.len(), 5);
    s.cleanup().await;
}

#[tokio::test]
async fn a_forgotten_key_registers_again_as_the_same_key() {
    let s = TestServices::start().await;
    let (r, url) = receiver().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;
    send(&app, &owner.cookie, feedback("one"))
        .await
        .expect_status(StatusCode::CREATED);
    let first =
        app.get("/instance/feedback", &owner.cookie).await.body["key"]["fingerprint"].clone();

    r.lock().unwrap().forget_once = true;
    send(&app, &owner.cookie, feedback("two"))
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(
        r.lock().unwrap().registrations.len(),
        2,
        "registered again after unknown_key"
    );
    assert_eq!(
        app.get("/instance/feedback", &owner.cookie).await.body["key"]["fingerprint"],
        first
    );
    {
        let r = r.lock().unwrap();
        assert_eq!(r.known.len(), 1, "one key, registered twice");
        assert!(r.registrations.iter().all(|b| *b == json!({ "schema": 1 })));
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_release_server_that_cant_be_reached_is_named() {
    let s = TestServices::start().await;
    let app = start(&s, "http://127.0.0.1:9/v1/releases.json", &[]).await;
    let owner = app.setup().await;
    let resp = send(&app, &owner.cookie, feedback("x"))
        .await
        .expect_status(StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        resp.body["error"]["message"],
        "127.0.0.1 can't be reached right now; try again later."
    );
    s.cleanup().await;
}

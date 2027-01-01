#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use crate::common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use common::{App, Owner};
use kaeso_server::jobs::Ran;
use kaeso_store::pg::updates::{self, ReleaseRow};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

static TOKEN_TEXT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| "t".repeat(32));

fn token() -> &'static str {
    TOKEN_TEXT.as_str()
}
const RUNNING: &str = env!("CARGO_PKG_VERSION");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn next_patch() -> String {
    let v = semver::Version::parse(RUNNING).unwrap();
    format!("{}.{}.{}", v.major, v.minor, v.patch + 1)
}

fn next_minor_rc() -> String {
    let v = semver::Version::parse(RUNNING).unwrap();
    format!("{}.{}.0-rc.1", v.major, v.minor + 1)
}

fn next_major() -> String {
    let v = semver::Version::parse(RUNNING).unwrap();
    format!("{}.0.0", v.major + 1)
}

fn manifest(version: &str, manual: bool) -> Value {
    let digest = format!("sha256:{}", hex(&Sha256::digest(version.as_bytes())));
    let image =
        |s: &str| json!({ "name": format!("ghcr.io/logicplanes/kaeso-{s}"), "digest": digest });
    json!({
        "schema": 1,
        "version": version,
        "commit": "5388ad0b98aa3d957fea99e200259842bf746680",
        "manual": manual,
        "manual_since": if manual { json!(version) } else { Value::Null },
        "migrations": { "postgres": "20261017140001_updates", "clickhouse": "0002_usage_rollups" },
        "updater_protocol": 1,
        "images": { "gateway": image("gateway"), "console": image("console"), "updater": image("updater") },
        "compose": { "name": "compose.yaml", "sha256": hex(&Sha256::digest(b"compose")) },
    })
}

#[derive(Default)]
struct GitHub {
    releases: Vec<(String, bool, bool)>,
    status: Option<(u16, Option<&'static str>)>,
    requests: Vec<Option<String>>,
    agents: Vec<Option<String>>,
    base: String,
    download_base: Option<String>,
    downloads: u32,
    manual_since: Option<String>,
    art: Vec<(String, Value)>,
    stars: Option<&'static str>,
    protocols: Vec<(String, u32)>,
    withdrawn: Option<String>,
}

fn etag_of(releases: &[(String, bool, bool)]) -> String {
    let versions: Vec<String> = releases.iter().map(|(v, _, m)| format!("{v}{m}")).collect();
    format!("W/\"{}\"", versions.join(","))
}

async fn list(
    State(gh): State<Arc<Mutex<GitHub>>>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let page: usize = url::form_urlencoded::parse(uri.query().unwrap_or("").as_bytes())
        .find(|(k, _)| k == "page")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(1);
    let mut gh = gh.lock().unwrap();
    let conditional = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    gh.requests.push(conditional.clone());
    gh.agents.push(user_agent(&headers));
    if let Some((status, retry)) = gh.status {
        let mut resp = StatusCode::from_u16(status).unwrap().into_response();
        if let Some(r) = retry {
            resp.headers_mut()
                .insert(header::RETRY_AFTER, r.parse().unwrap());
        }
        return resp;
    }
    let mut etag = etag_of(&gh.releases);
    if gh.withdrawn.is_some() {
        etag = etag.replacen('"', "\"withdrawn-", 1);
    }
    let mut stars = HeaderMap::new();
    if let Some(count) = gh.stars {
        stars.insert("kaeso-stars", count.parse().unwrap());
    }
    if conditional.as_deref() == Some(etag.as_str()) {
        return (StatusCode::NOT_MODIFIED, stars).into_response();
    }
    let base = gh.download_base.clone().unwrap_or_else(|| gh.base.clone());
    let body: Vec<Value> = gh
        .releases
        .iter()
        .map(|(version, prerelease, _)| {
            let art = gh.art.iter().find(|(v, _)| v == version).map(|(_, a)| a.clone());
            json!({
                "tag_name": format!("v{version}"),
                "name": format!("Kaeso {version}{}", if gh.withdrawn.as_ref() == Some(version) { " (withdrawn)" } else { "" }),
                "draft": false,
                "prerelease": prerelease,
                "published_at": "2026-10-20T10:00:00Z",
                "body": format!("## Added\n\n- Everything in {version}."),
                "html_url": format!("https://github.com/logicplanes/kaeso/releases/tag/v{version}"),
                "assets": [{ "name": "release.json", "browser_download_url": format!("{base}download/v{version}/release.json") }],
                "art": art,
            })
        })
        .chain([json!({ "tag_name": "v9.9.9", "draft": true, "html_url": "x" }), json!({ "tag_name": "v9.9.8", "name": "Kaeso 9.9.8 (withdrawn)", "prerelease": true, "html_url": "x" }), json!({ "tag_name": "nightly", "html_url": "x" })])
        .collect();
    let pages: Vec<&[Value]> = body.chunks(50).collect();
    let this = pages.get(page - 1).map(|p| p.to_vec()).unwrap_or_default();
    let mut resp = (stars, [(header::ETAG, etag)], axum::Json(this)).into_response();
    if page < pages.len() {
        let next = format!(
            "<{}repos/logicplanes/kaeso/releases?per_page=50&page={}>; rel=\"next\"",
            gh.base,
            page + 1
        );
        resp.headers_mut()
            .insert(header::LINK, next.parse().unwrap());
    }
    resp
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

async fn download(
    State(gh): State<Arc<Mutex<GitHub>>>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let mut gh = gh.lock().unwrap();
    gh.downloads += 1;
    gh.agents.push(user_agent(&headers));
    let tag = uri.path().split('/').nth(2).unwrap_or_default().to_owned();
    let version = tag.trim_start_matches('v');
    match gh.releases.iter().find(|(v, _, _)| v == version) {
        Some((v, _, manual)) => {
            let mut m = manifest(v, *manual);
            if let Some(since) = gh.manual_since.clone() {
                m["manual_since"] = json!(since);
            }
            if let Some((_, protocol)) = gh.protocols.iter().find(|(p, _)| p == v) {
                m["updater_protocol"] = json!(protocol);
            }
            axum::Json(m).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn github(releases: Vec<(String, bool, bool)>) -> (Arc<Mutex<GitHub>>, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let gh = Arc::new(Mutex::new(GitHub {
        releases,
        base: base.clone(),
        ..GitHub::default()
    }));
    let router = Router::new()
        .route("/repos/logicplanes/kaeso/releases", get(list))
        .route("/download/{tag}/release.json", get(download))
        .with_state(gh.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (gh, format!("{base}repos/logicplanes/kaeso/releases"))
}

#[derive(Default)]
struct Updater {
    started: Vec<Value>,
    finish_as: Option<&'static str>,
    also_says: Option<Value>,
    refuse: bool,
    fail_start: Option<u16>,
    garbled: bool,
    down: bool,
    docker_down: bool,
    unauthorized: u32,
    protocol: Option<u32>,
}

fn job(id: &str, to: &str, state: &str, step: &str, reason: Option<&str>) -> Value {
    json!({
        "id": id, "from": RUNNING, "to": to, "state": state, "step": step,
        "reason": reason, "detail": reason.map(|_| "the new gateway reported itself unhealthy"),
        "started_at": "2026-10-20T10:00:00Z",
        "finished_at": if state == "running" { Value::Null } else { json!("2026-10-20T10:01:00Z") },
    })
}

fn authorized(u: &mut Updater, headers: &HeaderMap) -> bool {
    let ok = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        == Some(&format!("Bearer {}", token()));
    if !ok {
        u.unauthorized += 1;
    }
    ok
}

async fn updater_status(State(u): State<Arc<Mutex<Updater>>>, headers: HeaderMap) -> Response {
    let mut u = u.lock().unwrap();
    if !authorized(&mut u, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let protocol = u.protocol.unwrap_or(kaeso_update::protocol::VERSION);
    axum::Json(
        json!({ "version": "40.9.0", "protocol": protocol, "docker": !u.docker_down, "job": null }),
    )
    .into_response()
}

async fn updater_start(
    State(u): State<Arc<Mutex<Updater>>>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> Response {
    let mut u = u.lock().unwrap();
    if !authorized(&mut u, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if u.refuse {
        return StatusCode::CONFLICT.into_response();
    }
    if let Some(status) = u.fail_start {
        return StatusCode::from_u16(status).unwrap().into_response();
    }
    u.started.push(body.clone());
    if u.garbled {
        return (StatusCode::ACCEPTED, "{\"half").into_response();
    }
    let j = job(
        body["id"].as_str().unwrap(),
        body["version"].as_str().unwrap(),
        "running",
        "verifying",
        None,
    );
    (StatusCode::ACCEPTED, axum::Json(j)).into_response()
}

async fn updater_job(
    State(u): State<Arc<Mutex<Updater>>>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let mut u = u.lock().unwrap();
    if !authorized(&mut u, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if u.down {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let id = uri.path().rsplit('/').next().unwrap_or_default().to_owned();
    let Some(started) = u.started.iter().find(|s| s["id"] == id.as_str()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let to = started["version"].as_str().unwrap();
    let mut j = match u.finish_as {
        None => job(&id, to, "running", "migrating", None),
        Some("succeeded") => job(&id, to, "succeeded", "online", None),
        Some(other) => job(&id, to, other, "migrating", Some("unhealthy")),
    };
    for (key, value) in u.also_says.iter().filter_map(Value::as_object).flatten() {
        j[key] = value.clone();
    }
    axum::Json(j).into_response()
}

async fn updater() -> (Arc<Mutex<Updater>>, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let u = Arc::new(Mutex::new(Updater::default()));
    let router = Router::new()
        .route("/v1/status", get(updater_status))
        .route("/v1/updates", post(updater_start))
        .route("/v1/updates/{id}", get(updater_job))
        .with_state(u.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (u, base)
}

fn stable() -> Vec<(String, bool, bool)> {
    vec![
        (RUNNING.to_owned(), false, false),
        (next_patch(), false, false),
        (next_minor_rc(), true, false),
    ]
}

async fn audit(app: &App, owner: &Owner, action: &str) -> Vec<Value> {
    app.get(
        &format!("/instance/audit-log?action={action}"),
        &owner.cookie,
    )
    .await
    .body["data"]
        .as_array()
        .unwrap()
        .clone()
}

#[tokio::test]
async fn checking_finds_newer_releases_with_their_notes_and_asks_github_conditionally() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;

    let before = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(before.status, StatusCode::OK, "{:?}", before.body);
    assert_eq!(before.body["state"], "unknown");
    assert_eq!(before.body["current"], RUNNING);
    assert_eq!(before.body["updater"]["state"], "not_installed");
    assert_eq!(
        before.body["updated_at"],
        Value::Null,
        "the running version wasn't installed through the updater"
    );
    let settings = &before.body["settings"];
    assert_eq!(settings["check"], false);
    assert_eq!(settings["channel"], "stable");
    assert_eq!(settings["mode"], "automatic");
    assert_eq!(
        settings["schedule"],
        json!({ "frequency": "daily", "weekday": "monday", "hour": 3, "timezone": "UTC" })
    );
    assert_eq!(
        settings["next_auto_update_at"],
        Value::Null,
        "with checks off and no updater nothing installs by itself"
    );
    assert_eq!(before.body["can_apply"], false);
    assert_eq!(
        before.body["upgrade_guide"],
        "https://docs.kaeso.app/self-hosting/upgrades"
    );

    let checked = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(checked.status, StatusCode::OK, "{:?}", checked.body);
    assert_eq!(checked.body["state"], "available");
    assert_eq!(checked.body["manual"], Value::Null);
    assert_eq!(checked.body["latest"]["version"], next_patch());
    assert_eq!(checked.body["latest"]["major"], false);
    assert_eq!(checked.body["latest"]["manual_steps"], false);
    assert!(
        checked.body["latest"]["notes"]
            .as_str()
            .unwrap()
            .contains("## Added")
    );
    assert_eq!(checked.body["releases"].as_array().unwrap().len(), 1);
    assert_eq!(checked.body["check"]["error"], Value::Null);
    assert!(checked.body["check"]["last_checked_at"].is_string());
    assert_eq!(
        checked.body["check"]["next_check_at"],
        Value::Null,
        "checking is off"
    );
    assert_eq!(checked.body["can_apply"], false);

    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let requests = gh.lock().unwrap().requests.clone();
    assert_eq!(requests, [None, Some(etag_of(&stable()))]);
    let agents = gh.lock().unwrap().agents.clone();
    assert!(
        agents.len() > requests.len(),
        "the list and the manifests: {agents:?}"
    );
    assert!(
        agents.iter().all(|a| a.as_deref() == Some("kaeso-gateway")),
        "the gateway's name and never its version: {agents:?}"
    );
    let again = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(again.body["latest"]["version"], next_patch());

    let events = audit(&app, &owner, "instance.update_check").await;
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["after"]["found"], next_patch());

    let pre = app
        .call(
            Method::PATCH,
            "/instance/updates/settings",
            Some(json!({ "channel": "prerelease" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(pre.status, StatusCode::OK, "{:?}", pre.body);
    assert_eq!(pre.body["latest"]["version"], next_minor_rc());
    assert_eq!(pre.body["latest"]["prerelease"], true);
    assert_eq!(pre.body["releases"].as_array().unwrap().len(), 2);
    let changed = audit(&app, &owner, "instance.update_settings").await;
    assert_eq!(changed[0]["before"]["channel"], "stable");
    assert_eq!(
        changed[0]["after"],
        json!({
            "channel": "prerelease",
            "mode": "automatic",
            "window": { "frequency": "daily", "weekday": 1, "hour": 3 },
        })
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_major_or_manual_release_is_never_installed_through_the_updater() {
    let s = TestServices::start().await;
    let (gh, url) = github(vec![(next_major(), false, false)]).await;
    let (_, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["manual"], "major");
    assert_eq!(r.body["latest"]["major"], true);
    assert_eq!(r.body["updater"]["state"], "ready");
    assert_eq!(r.body["can_apply"], false);
    let refused = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_major() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{:?}", refused.body);
    assert_eq!(
        refused.body["error"]["message"],
        "This release needs steps by hand; follow the upgrade guide."
    );

    gh.lock().unwrap().releases = vec![(next_patch(), false, true)];
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["manual"], "manual_steps");
    assert_eq!(r.body["latest"]["manual_steps"], true);
    s.cleanup().await;
}

#[tokio::test]
async fn a_release_with_steps_by_hand_the_gateway_never_saw_still_counts() {
    let s = TestServices::start().await;
    let v = semver::Version::parse(RUNNING).unwrap();
    let skipped = format!("{}.{}.{}", v.major, v.minor, v.patch + 1);
    let target = format!("{}.{}.{}", v.major, v.minor, v.patch + 2);
    let (gh, url) = github(vec![(target.clone(), false, false)]).await;
    gh.lock().unwrap().manual_since = Some(skipped);
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["latest"]["version"], target);
    assert_eq!(r.body["manual"], "manual_steps");
    assert_eq!(r.body["can_apply"], false);
    s.cleanup().await;
}

#[tokio::test]
async fn every_page_is_read_whatever_order_github_lists_releases_in() {
    let s = TestServices::start().await;
    let v = semver::Version::parse(RUNNING).unwrap();
    let mut releases: Vec<(String, bool, bool)> = vec![(RUNNING.to_owned(), false, false)];
    releases.extend((1..=55).rev().map(|p| {
        (
            format!("{}.{}.{}", v.major, v.minor, v.patch + p),
            false,
            false,
        )
    }));
    let (gh, url) = github(releases).await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["releases"].as_array().unwrap().len(), 55);
    assert_eq!(gh.lock().unwrap().requests.len(), 2, "two pages");
    s.cleanup().await;
}

#[tokio::test]
async fn the_star_count_comes_from_the_feed_on_every_successful_check() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    gh.lock().unwrap().stars = Some("1234");
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let check = || app.post("/instance/updates/check", json!({}), Some(&owner.cookie));

    let before = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(before.body["github_stars"], Value::Null);
    assert_eq!(check().await.body["github_stars"], 1234);

    gh.lock().unwrap().stars = Some("1240");
    let unchanged = check().await;
    assert_eq!(
        gh.lock().unwrap().requests.last().unwrap(),
        &Some(etag_of(&stable()))
    );
    assert_eq!(unchanged.body["github_stars"], 1240, "a 304 carries it too");
    assert_eq!(
        app.get("/instance/updates", &owner.cookie).await.body["github_stars"],
        1240
    );

    gh.lock().unwrap().status = Some((502, None));
    let failed = check().await;
    assert!(failed.body["check"]["error"].is_string());
    assert_eq!(failed.body["github_stars"], 1240, "a failed check keeps it");

    {
        let mut feed = gh.lock().unwrap();
        feed.status = None;
        feed.stars = Some("many");
        feed.releases.push((next_minor_rc(), true, false));
    }
    let garbled = check().await;
    assert_eq!(garbled.body["check"]["error"], Value::Null);
    assert_eq!(garbled.body["github_stars"], Value::Null);

    gh.lock().unwrap().stars = None;
    let mirror = check().await;
    assert_eq!(mirror.body["check"]["error"], Value::Null);
    assert_eq!(
        mirror.body["github_stars"],
        Value::Null,
        "a mirror may not say"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_release_github_marks_as_a_pre_release_is_not_stable() {
    let s = TestServices::start().await;
    let (_, url) = github(vec![(next_patch(), true, false)]).await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["state"], "up_to_date", "{:?}", r.body);
    let pre = app
        .call(
            Method::PATCH,
            "/instance/updates/settings",
            Some(json!({ "channel": "prerelease" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(pre.body["latest"]["version"], next_patch());
    assert_eq!(pre.body["latest"]["prerelease"], true);
    s.cleanup().await;
}

#[tokio::test]
async fn an_updater_is_lost_an_hour_after_it_last_answered_not_after_the_start() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let started = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    let id = started.body["id"].as_str().unwrap().to_owned();
    let path = format!("/instance/updates/jobs/{id}");
    app.clock.advance(time::Duration::minutes(50));
    assert_eq!(app.get(&path, &owner.cookie).await.body["state"], "running");
    app.clock.advance(time::Duration::minutes(30));
    updater.lock().unwrap().down = true;
    assert_eq!(
        app.get(&path, &owner.cookie).await.body["state"],
        "running",
        "80 minutes after the start, but 30 after the last answer"
    );
    app.clock.advance(time::Duration::minutes(40));
    let lost = app.get(&path, &owner.cookie).await;
    assert_eq!(lost.body["state"], "failed");
    assert_eq!(lost.body["reason"], "updater_unreachable");
    s.cleanup().await;
}

#[tokio::test]
async fn failed_checks_are_recorded_and_retried_when_the_feed_allows_not_at_once() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    gh.lock().unwrap().status = Some((403, Some("7200")));
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
        ],
    )
    .await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["state"], "unknown");
    let error = r.body["check"]["error"].as_str().unwrap();
    assert!(error.contains("refused more requests"), "{error}");
    let checked = time::OffsetDateTime::parse(
        r.body["check"]["last_checked_at"].as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    let next = time::OffsetDateTime::parse(
        r.body["check"]["next_check_at"].as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    assert!(
        next - checked >= time::Duration::hours(1)
            && next - checked < time::Duration::hours(1) + time::Duration::minutes(1),
        "honours Retry-After for at most an hour, not {}",
        next - checked
    );

    assert!(
        !kaeso_server::services::updates::due(&app.state)
            .await
            .unwrap()
    );
    app.clock.advance(time::Duration::hours(4));
    assert!(
        kaeso_server::services::updates::due(&app.state)
            .await
            .unwrap()
    );

    gh.lock().unwrap().status = Some((500, None));
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert!(
        r.body["check"]["error"]
            .as_str()
            .unwrap()
            .contains("answered 500")
    );

    gh.lock().unwrap().status = None;
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap();
    app.clock.advance(time::Duration::hours(2));
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::worked("release list fetched"));
    let r = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(r.body["check"]["error"], Value::Null);
    assert_eq!(r.body["state"], "available");
    let at = |field: &str| {
        time::OffsetDateTime::parse(
            r.body["check"][field].as_str().unwrap(),
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap()
    };
    let wait = at("next_check_at") - at("last_checked_at");
    assert!(
        wait >= time::Duration::minutes(5) && wait < time::Duration::minutes(6),
        "the next check is due in about 5 minutes, not {wait}"
    );
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::idle("check not due"));
    app.clock.advance(time::Duration::minutes(6));
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::idle("releases unchanged"));
    assert_eq!(job.every, std::time::Duration::from_secs(60));
    s.cleanup().await;
}

#[tokio::test]
async fn an_install_without_internet_records_the_failure_quietly() {
    let s = TestServices::start().await;
    let app = App::start_with(
        &s,
        &[("KAESO_UPDATES_RELEASES_URL", "http://127.0.0.1:9/releases")],
    )
    .await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.body["check"]["error"],
        "127.0.0.1 cannot be reached (no connection)"
    );
    assert_eq!(r.body["state"], "unknown");
    s.cleanup().await;
}

#[tokio::test]
async fn updating_now_and_changing_the_update_window_need_a_recent_sign_in() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (_, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let checked = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(
        checked.body["can_apply"], true,
        "a ready updater is all it takes"
    );

    app.clock.advance(time::Duration::minutes(16));
    let stale = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    assert_eq!(stale.error_type(), "recent_sign_in_required");
    let later = update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": 4 } }),
    )
    .await;
    assert_eq!(later.status, StatusCode::FORBIDDEN);
    assert_eq!(later.error_type(), "recent_sign_in_required");
    let unchanged = update_settings(&app, &owner, json!({ "mode": "automatic" })).await;
    assert_eq!(
        unchanged.status,
        StatusCode::OK,
        "asking for how updates already install changes nothing"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn without_the_updater_the_admin_is_told_to_update_by_hand() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let r = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(
        r.body["error"]["message"],
        "The updater isn't installed; update this install by hand."
    );
    let view = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(view.body["installed_with"], "compose", "{:?}", view.body);
    s.cleanup().await;
}

#[tokio::test]
async fn the_updates_view_says_when_the_updater_installed_the_running_version() {
    use kaeso_core::clock::Clock;
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let at = app.clock.now().replace_nanosecond(0).unwrap();
    for (state, started) in [
        ("succeeded", at - time::Duration::hours(2)),
        ("rolled_back", at - time::Duration::hours(1)),
    ] {
        sqlx::query(
            "INSERT INTO update_jobs (id, from_version, to_version, state, step, automatic, started_at, finished_at) \
             VALUES (gen_random_uuid(), '0.0.1', $1, $2, 'online', true, $3, $3 + interval '3 minutes')",
        )
        .bind(RUNNING)
        .bind(state)
        .bind(started)
        .execute(&app.state.pg)
        .await
        .unwrap();
        let view = app.get("/instance/updates", &owner.cookie).await;
        let expected = (state == "succeeded").then(|| {
            (started + time::Duration::minutes(3))
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap()
        });
        assert_eq!(view.body["updated_at"], json!(expected), "{state}");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn an_install_from_the_helm_chart_says_so() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_INSTALLED_WITH", "helm"),
        ],
    )
    .await;
    let owner = app.setup().await;
    let status = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(status.body["installed_with"], "helm", "{:?}", status.body);
    assert_eq!(
        status.body["can_apply"], false,
        "Helm, not the updater, updates it"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn an_update_runs_once_is_audited_and_its_result_is_recorded() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let status = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(status.body["can_apply"], true, "{:?}", status.body);
    assert_eq!(
        status.body["settings"]["mode"], "automatic",
        "Update now installs at once in either mode"
    );
    assert_eq!(
        status.body["updater"],
        json!({ "state": "ready", "version": "40.9.0" })
    );

    let wrong = app
        .post(
            "/instance/updates/apply",
            json!({ "version": "40.0.1" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::BAD_REQUEST);

    let started = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    assert_eq!(started.body["state"], "running");
    assert_eq!(started.body["from"], RUNNING);
    assert_eq!(started.body["to"], next_patch());
    assert_eq!(started.body["started_by"]["name"], "Owner");
    let id = started.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        updater.lock().unwrap().started[0],
        json!({ "id": id, "version": next_patch() })
    );

    let again = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(
        again.body["error"]["message"],
        "An update is already running; wait for it to finish."
    );
    let busy = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(busy.body["can_apply"], false);
    assert_eq!(busy.body["job"]["step"], "migrating");

    updater.lock().unwrap().finish_as = Some("succeeded");
    let done = app
        .get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
        .await;
    assert_eq!(done.status, StatusCode::OK);
    assert_eq!(done.body["state"], "succeeded");
    assert_eq!(done.body["step"], "online");
    assert!(done.body["finished_at"].is_string());

    let history = app.get("/instance/updates/jobs", &owner.cookie).await;
    assert_eq!(history.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(history.body["data"][0]["id"], id.as_str());

    let start = audit(&app, &owner, "instance.update_start").await;
    assert_eq!(start.len(), 1);
    assert_eq!(start[0]["before"], json!({ "version": RUNNING }));
    assert_eq!(start[0]["after"], json!({ "version": next_patch() }));
    assert_eq!(start[0]["target_id"], id.as_str());
    let finish = audit(&app, &owner, "instance.update_finish").await;
    assert_eq!(finish.len(), 1, "the result is recorded once");
    assert_eq!(finish[0]["after"]["result"], "succeeded");
    app.get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
        .await;
    assert_eq!(audit(&app, &owner, "instance.update_finish").await.len(), 1);
    assert_eq!(updater.lock().unwrap().unauthorized, 0);

    let missing = app
        .get(
            "/instance/updates/jobs/upd_01k7a3f8m2xq4v9c5r6t8w0yz1",
            &owner.cookie,
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let malformed = app.get("/instance/updates/jobs/nope", &owner.cookie).await;
    assert_eq!(malformed.status, StatusCode::NOT_FOUND);
    s.cleanup().await;
}

#[tokio::test]
async fn a_rolled_back_update_and_an_updater_that_refuses_are_failures() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let version = json!({ "version": next_patch() });

    updater.lock().unwrap().refuse = true;
    let busy = app
        .post(
            "/instance/updates/apply",
            version.clone(),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(busy.status, StatusCode::CONFLICT);
    assert_eq!(
        busy.body["error"]["message"],
        "The updater is busy with another update; try again later."
    );
    let first = app.get("/instance/updates/jobs", &owner.cookie).await;
    assert_eq!(first.body["data"][0]["state"], "failed");
    assert_eq!(first.body["data"][0]["reason"], "updater_refused");

    updater.lock().unwrap().refuse = false;
    updater.lock().unwrap().fail_start = Some(503);
    let unavailable = app
        .post(
            "/instance/updates/apply",
            version.clone(),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(unavailable.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        unavailable.body["error"]["message"],
        "The updater refused the update; nothing was changed."
    );
    let second = app.get("/instance/updates/jobs", &owner.cookie).await;
    assert_eq!(second.body["data"][0]["state"], "failed");
    assert_eq!(second.body["data"][0]["reason"], "updater_refused");
    updater.lock().unwrap().fail_start = None;

    updater.lock().unwrap().refuse = false;
    updater.lock().unwrap().finish_as = Some("rolled_back");
    let started = app
        .post("/instance/updates/apply", version, Some(&owner.cookie))
        .await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap();
    kaeso_server::jobs::run_once(&app.state, job).await.unwrap();
    let r = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(r.body["job"]["state"], "rolled_back");
    assert_eq!(r.body["job"]["reason"], "unhealthy");
    assert_eq!(
        r.body["job"]["detail"],
        "the new gateway reported itself unhealthy"
    );
    assert_eq!(r.body["can_apply"], true);
    s.cleanup().await;
}

#[tokio::test]
async fn a_running_update_the_updater_forgot_is_marked_interrupted() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let started = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    let id = started.body["id"].as_str().unwrap().to_owned();
    updater.lock().unwrap().started.clear();
    let r = app
        .get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
        .await;
    assert_eq!(
        r.body["state"], "running",
        "an update the updater hasn't taken up yet gets a grace period"
    );
    app.clock.advance(time::Duration::minutes(3));
    let r = app
        .get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
        .await;
    assert_eq!(r.body["state"], "failed");
    assert_eq!(r.body["reason"], "interrupted");
    s.cleanup().await;
}

#[tokio::test]
async fn a_failed_update_says_githubs_limit_and_takes_a_reason_only_the_updater_knows() {
    let detail = "GitHub answers no more requests from this address for now; it answers again at 2026-12-23T16:25:00Z";
    let cases = [
        (
            json!({ "reason": "manifest_unavailable", "rate_limited": true, "detail": detail }),
            json!("rate_limited"),
            detail,
        ),
        (
            json!({ "reason": "gremlins", "detail": "gremlins ate the release" }),
            Value::Null,
            "gremlins ate the release",
        ),
    ];
    for (says, reason, detail) in cases {
        let s = TestServices::start().await;
        let (_, url) = github(stable()).await;
        let (updater, updater_url) = updater().await;
        let app = App::start_with(
            &s,
            &[
                ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
                ("KAESO_UPDATER_URL", updater_url.as_str()),
                ("KAESO_UPDATER_TOKEN", token()),
            ],
        )
        .await;
        let owner = app.setup().await;
        app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
            .await;
        let started = app
            .post(
                "/instance/updates/apply",
                json!({ "version": next_patch() }),
                Some(&owner.cookie),
            )
            .await;
        let id = started.body["id"].as_str().unwrap().to_owned();
        {
            let mut u = updater.lock().unwrap();
            u.finish_as = Some("failed");
            u.also_says = Some(says);
        }
        let r = app
            .get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
            .await;
        assert_eq!(r.body["state"], "failed", "{:?}", r.body);
        assert_eq!(r.body["reason"], reason);
        assert_eq!(r.body["detail"], detail);
        s.cleanup().await;
    }
}

#[tokio::test]
async fn a_start_the_updater_does_not_confirm_stays_running_until_it_reports() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    updater.lock().unwrap().garbled = true;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let started = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    assert_eq!(started.body["state"], "running");
    let id = started.body["id"].as_str().unwrap().to_owned();
    let r = app
        .get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
        .await;
    assert_eq!(r.body["state"], "running");
    assert_eq!(r.body["step"], "migrating");
    updater.lock().unwrap().finish_as = Some("needs_attention");
    let r = app
        .get(&format!("/instance/updates/jobs/{id}"), &owner.cookie)
        .await;
    assert_eq!(r.body["state"], "needs_attention");
    assert_eq!(r.body["reason"], "unhealthy");
    let finish = audit(&app, &owner, "instance.update_finish").await;
    assert_eq!(finish[0]["after"]["result"], "needs_attention");
    s.cleanup().await;
}

fn update_check_job() -> kaeso_server::jobs::Job {
    kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap()
}

#[tokio::test]
async fn a_feed_that_asks_to_wait_for_ages_holds_checks_back_an_hour_and_an_admin_a_minute() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    gh.lock().unwrap().status = Some((429, Some("9223372036854775807")));
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
        ],
    )
    .await;
    let owner = app.setup().await;
    let job = update_check_job();
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::worked("check failed"));
    let first = app.get("/instance/updates", &owner.cookie).await;
    let error = first.body["check"]["error"].as_str().unwrap();
    assert!(error.contains("refused more requests"), "{error}");
    let at = |field: &str| {
        time::OffsetDateTime::parse(
            first.body["check"][field].as_str().unwrap(),
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap()
    };
    let wait = at("next_check_at") - at("last_checked_at");
    assert!(
        wait >= time::Duration::hours(1)
            && wait < time::Duration::hours(1) + time::Duration::minutes(1),
        "the next check is due in about an hour, not {wait}"
    );

    gh.lock().unwrap().status = None;
    let waiting = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(waiting.status, StatusCode::OK);
    assert_eq!(waiting.body["check"]["error"], first.body["check"]["error"]);
    assert_eq!(
        gh.lock().unwrap().requests.len(),
        1,
        "a second click right away waits"
    );

    app.clock.advance(time::Duration::minutes(2));
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::idle("check not due"));
    let after = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(after.body["check"]["error"], Value::Null);
    assert_eq!(after.body["state"], "available");
    assert_eq!(gh.lock().unwrap().requests.len(), 2);
    s.cleanup().await;
}

#[tokio::test]
async fn a_wait_stored_by_an_older_version_holds_checks_back_an_hour_at_most() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
        ],
    )
    .await;
    let owner = app.setup().await;
    let now = kaeso_core::clock::Clock::now(&app.clock);
    let far = time::PrimitiveDateTime::MAX.assume_utc();
    updates::record_check(
        &app.state.pg,
        now,
        None,
        Some("update.kaeso.app refused more requests for now"),
        far,
        Some(far),
    )
    .await
    .unwrap();
    let r = app.get("/instance/updates", &owner.cookie).await;
    let next = time::OffsetDateTime::parse(
        r.body["check"]["next_check_at"].as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    assert!(next - now <= time::Duration::hours(1) + time::Duration::minutes(1));

    let job = update_check_job();
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::idle("check not due"));
    app.clock
        .advance(time::Duration::hours(1) + time::Duration::minutes(1));
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary, Ran::worked("release list fetched"));
    assert_eq!(gh.lock().unwrap().requests.len(), 1);
    s.cleanup().await;
}

fn explode() -> kaeso_server::jobs::JobError {
    panic!("the feed sent nonsense")
}

#[tokio::test]
async fn a_job_that_panics_fails_and_runs_again() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[]).await;
    let job = kaeso_server::jobs::Job {
        name: "panics",
        every: std::time::Duration::from_secs(60),
        lock: 99,
        run: |_| Box::pin(async { Err(explode()) }),
    };
    for _ in 0..2 {
        let e = kaeso_server::jobs::run_once(&app.state, job)
            .await
            .unwrap_err();
        assert_eq!(e.to_string(), "the job panicked: the feed sent nonsense");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_release_manifest_from_elsewhere_is_ignored() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    let elsewhere = gh.lock().unwrap().base.replace("127.0.0.1", "localhost");
    gh.lock().unwrap().download_base = Some(elsewhere);
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["latest"]["version"], next_patch());
    assert_eq!(r.body["manual"], "not_prepared");
    assert_eq!(gh.lock().unwrap().downloads, 0);
    s.cleanup().await;
}

#[tokio::test]
async fn many_new_releases_are_fetched_a_dozen_at_a_time() {
    let s = TestServices::start().await;
    let v = semver::Version::parse(RUNNING).unwrap();
    let releases: Vec<(String, bool, bool)> = (1..=15)
        .map(|p| {
            (
                format!("{}.{}.{}", v.major, v.minor, v.patch + p),
                false,
                false,
            )
        })
        .collect();
    let (gh, url) = github(releases).await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(
        r.body["manual"],
        Value::Null,
        "the newest are fetched first"
    );
    assert_eq!(gh.lock().unwrap().downloads, 12);
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(gh.lock().unwrap().downloads, 15);
    assert_eq!(
        gh.lock().unwrap().requests.last().unwrap(),
        &None,
        "an incomplete list is fetched again in full"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn an_updater_older_than_a_crossed_release_needs_is_outdated() {
    let s = TestServices::start().await;
    let (gh, url) = github(vec![
        (RUNNING.to_owned(), false, false),
        (next_patch(), false, false),
        (next_minor_rc(), true, false),
    ])
    .await;
    gh.lock().unwrap().protocols = vec![(next_patch(), 2)];
    let (updater, updater_url) = updater().await;
    updater.lock().unwrap().protocol = Some(1);
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHANNEL", "prerelease"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["latest"]["version"], next_minor_rc(), "{:?}", r.body);
    assert_eq!(
        r.body["updater"],
        json!({ "state": "outdated", "version": "40.9.0" }),
        "{} needs protocol 2 though the target asks for 1",
        next_patch()
    );
    assert_eq!(r.body["can_apply"], false);
    let refused = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_minor_rc() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(
        refused.body["error"]["message"],
        "The updater is too old for this release; update it by hand first."
    );
    assert!(updater.lock().unwrap().started.is_empty());

    updater.lock().unwrap().protocol = Some(kaeso_update::protocol::VERSION);
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.body["updater"]["state"], "ready", "{:?}", r.body);
    assert_eq!(r.body["can_apply"], true);
    s.cleanup().await;
}

#[tokio::test]
async fn an_unreachable_updater_changes_nothing() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", "http://127.0.0.1:9/"),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let r = app
        .post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(
        r.body["updater"],
        json!({ "state": "unreachable", "version": null })
    );
    assert_eq!(r.body["can_apply"], false);
    let refused = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(refused.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        refused.body["error"]["message"],
        "The updater couldn't be reached; nothing was changed."
    );
    let history = app.get("/instance/updates/jobs", &owner.cookie).await;
    assert_eq!(history.body["data"], json!([]));
    s.cleanup().await;
}

#[tokio::test]
async fn only_instance_admins_see_or_change_updates() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let (member, _) = common::join(
        &app,
        &owner,
        json!({ "email": "grace@example.com", "role": "admin", "project_roles": [] }),
        "Grace Hopper",
    )
    .await;
    for (method, path, body) in [
        (Method::GET, "/instance/updates", None),
        (Method::POST, "/instance/updates/check", Some(json!({}))),
        (
            Method::PATCH,
            "/instance/updates/settings",
            Some(json!({ "channel": "prerelease" })),
        ),
        (
            Method::POST,
            "/instance/updates/apply",
            Some(json!({ "version": "9.9.9" })),
        ),
        (Method::GET, "/instance/updates/jobs", None),
    ] {
        let r = app.call(method.clone(), path, body, Some(&member)).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{method} {path}");
    }
    s.cleanup().await;
}

fn next_hour(app: &App) -> time::OffsetDateTime {
    use kaeso_core::clock::Clock;
    let now = app.clock.now();
    now.replace_minute(0).unwrap().replace_second(0).unwrap() + time::Duration::hours(1)
}

async fn update_settings(app: &App, owner: &Owner, body: Value) -> common::Resp {
    app.call(
        Method::PATCH,
        "/instance/updates/settings",
        Some(body),
        Some(&owner.cookie),
    )
    .await
}

#[tokio::test]
async fn updates_install_in_a_window_in_the_instance_time_zone() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (_, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;

    let fresh = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(fresh.body["settings"]["mode"], "automatic");
    assert_eq!(
        fresh.body["settings"]["schedule"],
        json!({ "frequency": "daily", "weekday": "monday", "hour": 3, "timezone": "UTC" })
    );
    let first = time::OffsetDateTime::parse(
        fresh.body["settings"]["next_auto_update_at"]
            .as_str()
            .unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    assert_eq!((first.hour(), first.minute()), (3, 0), "{first}");

    let late = update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "weekly", "weekday": "sunday", "hour": 24 } }),
    )
    .await;
    assert_eq!(late.status, StatusCode::BAD_REQUEST);
    assert_eq!(late.body["error"]["param"], "schedule.hour");
    app.call(
        Method::PATCH,
        "/instance/settings",
        Some(json!({ "timezone": "Europe/Berlin" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);

    let on = update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "weekly", "weekday": "sunday", "hour": 4 } }),
    )
    .await;
    assert_eq!(on.status, StatusCode::OK, "{:?}", on.body);
    assert_eq!(
        on.body["settings"]["schedule"],
        json!({ "frequency": "weekly", "weekday": "sunday", "hour": 4, "timezone": "Europe/Berlin" })
    );
    let next = time::OffsetDateTime::parse(
        on.body["settings"]["next_auto_update_at"].as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    assert_eq!(next.weekday(), time::Weekday::Sunday);
    assert!([2, 3].contains(&next.hour()), "04:00 in Berlin is {next}");

    let changed = audit(&app, &owner, "instance.update_settings").await;
    assert_eq!(
        changed[0]["before"]["window"],
        json!({ "frequency": "daily", "weekday": 1, "hour": 3 })
    );
    assert_eq!(
        changed[0]["after"]["window"],
        json!({ "frequency": "weekly", "weekday": 7, "hour": 4 })
    );
    assert_eq!(changed[0]["after"]["mode"], "automatic");
    s.cleanup().await;
}

#[tokio::test]
async fn with_manual_updates_the_window_installs_nothing_and_update_now_still_does() {
    let (s, app, owner, _, updater, window) = automatic_in_the_next_hour(stable()).await;
    let manual = update_settings(&app, &owner, json!({ "mode": "manual" })).await;
    assert_eq!(manual.status, StatusCode::OK, "{:?}", manual.body);
    assert_eq!(manual.body["settings"]["mode"], "manual");
    assert_eq!(
        manual.body["settings"]["next_auto_update_at"],
        Value::Null,
        "no window opens while updates are manual"
    );
    assert_eq!(
        manual.body["settings"]["schedule"]["hour"],
        window.hour(),
        "the window stays for when updates install by themselves again"
    );
    let changed = audit(&app, &owner, "instance.update_settings").await;
    assert_eq!(changed[0]["before"]["mode"], "automatic");
    assert_eq!(changed[0]["after"]["mode"], "manual");

    app.clock.set(window + time::Duration::minutes(1));
    let during = run_update_check(&app).await;
    assert!(
        !during.summary.contains("update window"),
        "{}",
        during.summary
    );
    assert!(updater.lock().unwrap().started.is_empty());
    let waiting = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(waiting.body["latest"]["version"], next_patch());
    assert_eq!(waiting.body["can_apply"], true, "{:?}", waiting.body);

    let fresh = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    let started = app
        .post(
            "/instance/updates/apply",
            json!({ "version": next_patch() }),
            Some(fresh.cookie().unwrap().as_str()),
        )
        .await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    assert_eq!(started.body["automatic"], false);
    let sent = updater.lock().unwrap().started.clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["version"], next_patch());
    s.cleanup().await;
}

#[tokio::test]
async fn switching_back_to_automatic_inside_an_open_window_waits_for_the_next_one() {
    let (s, app, owner, _, updater, window) = automatic_in_the_next_hour(stable()).await;
    update_settings(&app, &owner, json!({ "mode": "manual" }))
        .await
        .expect_status(StatusCode::OK);
    app.clock.set(window + time::Duration::minutes(5));
    let fresh = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    let back = app
        .call(
            Method::PATCH,
            "/instance/updates/settings",
            Some(json!({ "mode": "automatic" })),
            Some(fresh.cookie().unwrap().as_str()),
        )
        .await;
    assert_eq!(back.status, StatusCode::OK, "{:?}", back.body);
    assert_eq!(
        back.body["settings"]["next_auto_update_at"],
        (window + time::Duration::days(1))
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap(),
        "the open window counts as passed"
    );
    app.clock.advance(time::Duration::minutes(1));
    let during = run_update_check(&app).await;
    assert!(
        !during.summary.contains("updating to"),
        "{}",
        during.summary
    );
    assert!(updater.lock().unwrap().started.is_empty());
    app.clock
        .set(window + time::Duration::days(1) + time::Duration::minutes(1));
    let next = run_update_check(&app).await;
    assert!(
        next.summary
            .ends_with(&format!("update window: updating to {}", next_patch())),
        "{}",
        next.summary
    );
    assert_eq!(updater.lock().unwrap().started.len(), 1);
    s.cleanup().await;
}

#[tokio::test]
async fn the_update_mode_takes_only_automatic_or_manual() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let fresh = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(
        fresh.body["settings"]["mode"], "automatic",
        "a new install updates by itself"
    );
    let unknown = update_settings(&app, &owner, json!({ "mode": "sometimes" })).await;
    assert_eq!(
        unknown.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        unknown.body
    );
    let unchanged = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(unchanged.body["settings"]["mode"], "automatic");
    s.cleanup().await;

    let s = TestServices::start().await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_MODE", "manual")]).await;
    let owner = app.setup().await;
    let seeded = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(
        seeded.body["settings"]["mode"], "manual",
        "the setting chooses how a new install updates"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn the_gateway_updates_by_itself_in_the_window_and_only_once() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let window = next_hour(&app);
    let on = update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": window.hour() } }),
    )
    .await;
    assert_eq!(on.status, StatusCode::OK, "{:?}", on.body);
    assert_eq!(
        on.body["settings"]["next_auto_update_at"],
        window
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    );
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap();

    let before = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap()
        .summary;
    assert!(before.ends_with("; no update window"), "{before}");
    assert!(updater.lock().unwrap().started.is_empty());

    app.clock.set(window + time::Duration::minutes(5));
    let during = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap()
        .summary;
    assert!(
        during.ends_with(&format!("update window: updating to {}", next_patch())),
        "{during}"
    );
    let started = updater.lock().unwrap().started.clone();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["version"], next_patch());

    let history = app.get("/instance/updates/jobs", &owner.cookie).await;
    assert_eq!(history.body["data"][0]["automatic"], true);
    assert_eq!(history.body["data"][0]["started_by"], Value::Null);
    let start = audit(&app, &owner, "instance.update_start").await;
    assert_eq!(start[0]["after"]["automatic"], true);

    updater.lock().unwrap().finish_as = Some("succeeded");
    app.clock.advance(time::Duration::minutes(10));
    let later = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap()
        .summary;
    assert!(later.ends_with("; no update window"), "{later}");
    assert_eq!(
        updater.lock().unwrap().started.len(),
        1,
        "one update per window"
    );
    let next = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(
        next.body["settings"]["next_auto_update_at"],
        (window + time::Duration::days(1))
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_major_release_waits_for_an_admin_even_in_the_window() {
    let s = TestServices::start().await;
    let (_, url) = github(vec![(next_major(), false, false)]).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let window = next_hour(&app);
    update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": window.hour() } }),
    )
    .await;
    app.clock.set(window + time::Duration::minutes(1));
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap();
    let summary = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap()
        .summary;
    assert!(
        summary.ends_with("update window: the release needs steps by hand"),
        "{summary}"
    );
    app.clock.advance(time::Duration::minutes(1));
    let again = run_update_check(&app).await;
    assert!(
        again.idle,
        "a release that waits for an admin isn't news every minute: {}",
        again.summary
    );
    assert!(updater.lock().unwrap().started.is_empty());
    s.cleanup().await;
}

// On Linux, `kaeso up` sets up the updater beside an install too, and the window opens as anywhere else.
#[tokio::test]
async fn an_install_on_a_persons_computer_says_so_and_keeps_its_updaters_window() {
    let (_, url) = github(stable()).await;
    let (_updater, updater_url) = updater().await;
    let local = ("KAESO_UPDATES_INSTALLED_WITH", "local");
    for (with_updater, env) in [
        (false, vec![local]),
        (
            true,
            vec![
                local,
                ("KAESO_UPDATER_URL", updater_url.as_str()),
                ("KAESO_UPDATER_TOKEN", token()),
            ],
        ),
    ] {
        let s = TestServices::start().await;
        let mut env = env;
        env.push(("KAESO_UPDATES_RELEASES_URL", url.as_str()));
        env.push(("KAESO_UPDATES_CHECK", "true"));
        let app = App::start_with(&s, &env).await;
        let owner = app.setup().await;
        let view = app.get("/instance/updates", &owner.cookie).await;
        assert_eq!(view.body["installed_with"], "local", "{:?}", view.body);
        let next = &view.body["settings"]["next_auto_update_at"];
        assert_eq!(!next.is_null(), with_updater, "{:?}", view.body);
        s.cleanup().await;
    }
}

#[tokio::test]
async fn where_nothing_installs_by_itself_the_window_does_nothing() {
    let (gh, url) = github(stable()).await;
    let (updater, updater_url) = updater().await;
    for extra in [
        vec![("KAESO_UPDATES_CHECK", "true")],
        vec![
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATES_INSTALLED_WITH", "helm"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
        vec![
            ("KAESO_UPDATES_CHECK", "false"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    ] {
        let s = TestServices::start().await;
        let mut env = vec![("KAESO_UPDATES_RELEASES_URL", url.as_str())];
        env.extend(extra.iter().copied());
        let app = App::start_with(&s, &env).await;
        let owner = app.setup().await;
        let view = app.get("/instance/updates", &owner.cookie).await;
        assert_eq!(
            view.body["settings"]["next_auto_update_at"],
            Value::Null,
            "{extra:?}"
        );
        let window = next_hour(&app);
        update_settings(
            &app,
            &owner,
            json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": window.hour() } }),
        )
        .await
        .expect_status(StatusCode::OK);
        let asked = gh.lock().unwrap().requests.len();
        app.clock.set(window + time::Duration::minutes(1));
        let ran = run_update_check(&app).await;
        assert!(
            !ran.summary.contains("update window"),
            "{extra:?}: {}",
            ran.summary
        );
        if extra.contains(&("KAESO_UPDATES_CHECK", "false")) {
            assert!(ran.idle, "{}", ran.summary);
            assert_eq!(
                gh.lock().unwrap().requests.len(),
                asked,
                "with checks off the gateway talks to no release server, not even in the window"
            );
        }
        assert!(updater.lock().unwrap().started.is_empty(), "{extra:?}");
        s.cleanup().await;
    }
}

async fn automatic_in_the_next_hour(
    stable: Vec<(String, bool, bool)>,
) -> (
    TestServices,
    App,
    Owner,
    Arc<Mutex<GitHub>>,
    Arc<Mutex<Updater>>,
    time::OffsetDateTime,
) {
    let s = TestServices::start().await;
    let (gh, url) = github(stable).await;
    let (updater, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    // Half an hour before the window at any time of day, so a check made now is due again once it opens.
    app.clock.set(next_hour(&app) + time::Duration::minutes(30));
    let owner = app.setup().await;
    let window = next_hour(&app);
    update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": window.hour() } }),
    )
    .await
    .expect_status(StatusCode::OK);
    (s, app, owner, gh, updater, window)
}

async fn run_update_check(app: &App) -> kaeso_server::jobs::Ran {
    kaeso_server::jobs::run_once(&app.state, update_check_job())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_window_that_couldnt_start_an_update_tries_again_until_it_closes() {
    let (s, app, _owner, gh, updater, window) = automatic_in_the_next_hour(stable()).await;
    gh.lock().unwrap().status = Some((503, None));
    app.clock.set(window + time::Duration::minutes(1));
    let failed = run_update_check(&app).await;
    assert!(
        !failed.idle
            && failed
                .summary
                .ends_with("update window: releases couldn't be fetched"),
        "{failed:?}"
    );
    app.clock.set(window + time::Duration::minutes(5));
    let waiting = run_update_check(&app).await;
    assert!(
        waiting.idle
            && waiting
                .summary
                .ends_with("update window: releases couldn't be fetched"),
        "{waiting:?}"
    );
    assert_eq!(
        gh.lock().unwrap().requests.len(),
        1,
        "a failed check waits for its next turn"
    );

    gh.lock().unwrap().status = None;
    updater.lock().unwrap().docker_down = true;
    app.clock.set(window + time::Duration::minutes(17));
    let not_ready = run_update_check(&app).await;
    assert!(
        !not_ready.idle
            && not_ready
                .summary
                .ends_with("update window: the updater isn't ready"),
        "{not_ready:?}"
    );
    assert!(updater.lock().unwrap().started.is_empty());

    updater.lock().unwrap().docker_down = false;
    app.clock.set(window + time::Duration::minutes(59));
    let started = run_update_check(&app).await;
    assert!(
        !started.idle
            && started
                .summary
                .ends_with(&format!("update window: updating to {}", next_patch())),
        "{started:?}"
    );
    assert_eq!(updater.lock().unwrap().started.len(), 1);
    s.cleanup().await;
}

#[tokio::test]
async fn a_window_that_passes_without_an_update_waits_for_the_next() {
    let (s, app, owner, _gh, updater, window) = automatic_in_the_next_hour(stable()).await;
    updater.lock().unwrap().docker_down = true;
    app.clock.set(window + time::Duration::minutes(30));
    let not_ready = run_update_check(&app).await;
    assert!(
        !not_ready.idle && not_ready.summary.ends_with("the updater isn't ready"),
        "{not_ready:?}"
    );
    let shown = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(
        shown.body["settings"]["next_auto_update_at"],
        window
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap(),
        "the open window is still the next one"
    );

    updater.lock().unwrap().docker_down = false;
    app.clock.set(window + time::Duration::minutes(61));
    let closed = run_update_check(&app).await;
    assert!(
        closed.idle && closed.summary.ends_with("; no update window"),
        "{closed:?}"
    );
    assert!(updater.lock().unwrap().started.is_empty());
    s.cleanup().await;
}

#[tokio::test]
async fn a_release_that_rolled_back_is_left_to_an_admin_until_a_newer_one_comes() {
    let (s, app, _owner, gh, updater, window) = automatic_in_the_next_hour(stable()).await;
    let day = time::Duration::days(1);
    let minute = time::Duration::minutes(1);
    let skipped = format!(
        "update window: the last update to {} didn't end well",
        next_patch()
    );
    updater.lock().unwrap().finish_as = Some("rolled_back");
    app.clock.set(window + minute);
    let first = run_update_check(&app).await;
    assert!(
        !first.idle
            && first
                .summary
                .ends_with(&format!("updating to {}", next_patch())),
        "{first:?}"
    );
    app.clock.set(window + minute * 2);
    let rolled = run_update_check(&app).await;
    assert!(
        !rolled.idle
            && rolled
                .summary
                .starts_with(&format!("update {} is rolled_back", next_patch())),
        "{rolled:?}"
    );

    app.clock.set(window + day + minute);
    let next_day = run_update_check(&app).await;
    assert!(
        next_day.idle && next_day.summary.ends_with(&skipped),
        "the rollback was news when it happened: {next_day:?}"
    );
    assert_eq!(updater.lock().unwrap().started.len(), 1);

    let admin = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .cookie()
        .unwrap();
    let status = app
        .post("/instance/updates/check", json!({}), Some(&admin))
        .await;
    assert_eq!(status.body["can_apply"], true, "{:?}", status.body);
    app.post(
        "/instance/updates/apply",
        json!({ "version": next_patch() }),
        Some(&admin),
    )
    .await
    .expect_status(StatusCode::ACCEPTED);
    app.clock.set(window + day + minute * 2);
    let by_hand = run_update_check(&app).await;
    assert!(
        !by_hand.idle && by_hand.summary.ends_with(&skipped),
        "{by_hand:?}"
    );
    app.clock.set(window + day * 2 + minute);
    let still = run_update_check(&app).await;
    assert!(still.idle && still.summary.ends_with(&skipped), "{still:?}");
    assert_eq!(updater.lock().unwrap().started.len(), 2);

    let v = semver::Version::parse(RUNNING).unwrap();
    let newer = format!("{}.{}.{}", v.major, v.minor, v.patch + 2);
    gh.lock()
        .unwrap()
        .releases
        .push((newer.clone(), false, false));
    app.clock.set(window + day * 3 + minute);
    let newest = run_update_check(&app).await;
    assert!(
        !newest.idle && newest.summary.ends_with(&format!("updating to {newer}")),
        "{newest:?}"
    );
    let started = updater.lock().unwrap().started.clone();
    assert_eq!(started.len(), 3);
    assert_eq!(started[2]["version"], newer);
    s.cleanup().await;
}

fn minimal() -> kaeso_server::config::MapSource {
    kaeso_server::config::MapSource::new()
        .set("KAESO_PUBLIC_URL", "https://kaeso.example.com")
        .set("KAESO_POSTGRES_URL", "postgres://x")
        .set("KAESO_CLICKHOUSE_URL", "http://x")
        .set("KAESO_VALKEY_URL", "redis://x")
        .set(
            "KAESO_MASTER_KEYS",
            "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=",
        )
        .set("KAESO_MAIL_TRANSPORT", "log")
}

#[test]
fn the_updater_token_must_be_long() {
    let s = minimal().set("KAESO_UPDATER_TOKEN", "short");
    let err = kaeso_server::config::load(&s).unwrap_err().to_string();
    assert!(err.contains("at least 32 characters"), "{err}");
    assert!(!err.contains("short"), "{err}");
}

#[test]
fn the_updater_token_comes_from_a_compose_secret_too() {
    let s = minimal()
        .set("KAESO_UPDATER_TOKEN", "")
        .set("KAESO_UPDATER_TOKEN_FILE", "/run/secrets/updater_token")
        .file("/run/secrets/updater_token", format!("{}\n", token()));
    let config = kaeso_server::config::load(&s).unwrap();
    assert_eq!(
        secrecy::ExposeSecret::expose_secret(config.updater.token.as_ref().unwrap()),
        token()
    );
}

fn art_of(rows: &[ReleaseRow], version: &str) -> Option<Value> {
    rows.iter()
        .find(|r| r.version == version)
        .and_then(|r| r.art.clone())
}

#[tokio::test]
async fn a_releases_artwork_is_kept_as_the_feed_first_gave_it() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    let first =
        json!({ "version": 1, "seed": 2_886_621_037_u32, "style": "stripes", "palette": 6 });
    gh.lock().unwrap().art = vec![
        (next_patch(), first.clone()),
        (
            next_minor_rc(),
            json!({ "version": 2, "seed": 1, "style": "future", "palette": 12 }),
        ),
    ];
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;

    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let rows = updates::releases(&app.state.pg).await.unwrap();
    assert_eq!(art_of(&rows, &next_patch()), Some(first.clone()));
    assert_eq!(
        art_of(&rows, &next_minor_rc()),
        None,
        "art it can't read is left out"
    );

    {
        let mut g = gh.lock().unwrap();
        g.art = vec![(
            next_patch(),
            json!({ "version": 1, "seed": 7, "style": "waves", "palette": 2 }),
        )];
        g.releases.push((next_major(), false, false));
    }
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let rows = updates::releases(&app.state.pg).await.unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        art_of(&rows, &next_patch()),
        Some(first),
        "a release's artwork never changes"
    );
    assert_eq!(art_of(&rows, &next_major()), None);
    s.cleanup().await;
}

#[tokio::test]
async fn after_an_update_the_list_is_read_whole_once_so_artwork_an_earlier_version_dropped_is_kept()
{
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    let glow = json!({ "version": 1, "seed": 2_516_674_756_u32, "style": "glow", "palette": 11 });
    gh.lock().unwrap().art = vec![(next_patch(), glow.clone())];
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;

    sqlx::query("UPDATE update_releases SET art = NULL")
        .execute(&app.state.pg)
        .await
        .unwrap();
    sqlx::query("UPDATE update_settings SET etag_version = '0.0.1'")
        .execute(&app.state.pg)
        .await
        .unwrap();
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let rows = updates::releases(&app.state.pg).await.unwrap();
    assert_eq!(
        art_of(&rows, &next_patch()),
        Some(glow.clone()),
        "the artwork a gateway that didn't know its style left out"
    );

    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await;
    let requests = gh.lock().unwrap().requests.clone();
    assert_eq!(
        requests,
        [None, None, Some(etag_of(&stable()))],
        "the list is read whole once after an update, then conditionally again"
    );
    let rows = updates::releases(&app.state.pg).await.unwrap();
    assert_eq!(art_of(&rows, &next_patch()), Some(glow));
    s.cleanup().await;
}

async fn announced(app: &App) -> kaeso_mail::Rendered {
    run_update_check(app).await;
    app.state.mailer.flush().await;
    app.mail
        .to("owner@example.com")
        .into_iter()
        .find(|m| m.kind.as_str() == "instance_updates")
        .unwrap()
}

#[tokio::test]
async fn a_withdrawn_release_is_neither_installed_nor_makes_the_one_before_news_again() {
    let running = semver::Version::parse(RUNNING).unwrap();
    let withdrawn = format!("{}.{}.0", running.major, running.minor + 1);
    let (s, app, owner, gh, updater, window) = automatic_in_the_next_hour(vec![
        (RUNNING.to_owned(), false, false),
        (next_patch(), false, false),
        (withdrawn.clone(), true, false),
    ])
    .await;
    update_settings(&app, &owner, json!({ "channel": "prerelease" }))
        .await
        .expect_status(StatusCode::OK);
    run_update_check(&app).await;
    let offered = app.get("/instance/updates", &owner.cookie).await;
    assert_eq!(offered.body["latest"]["version"], withdrawn);

    gh.lock().unwrap().withdrawn = Some(withdrawn.clone());
    app.clock.set(window + time::Duration::minutes(5));
    let ran = run_update_check(&app).await.summary;
    assert!(
        ran.ends_with(&format!("update window: updating to {}", next_patch())),
        "{ran}"
    );
    let started = updater.lock().unwrap().started.clone();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["version"], next_patch());

    app.state.mailer.flush().await;
    let news: Vec<String> = app
        .mail
        .to("owner@example.com")
        .into_iter()
        .map(|m| m.subject)
        .filter(|subject| subject.ends_with(" is out"))
        .collect();
    assert_eq!(news, [format!("Kaeso {withdrawn} is out")]);
    s.cleanup().await;
}

#[tokio::test]
async fn a_new_release_is_announced_with_what_changed_and_how_it_installs() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (_, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let owner = app.setup().await;
    let window = next_hour(&app);
    update_settings(
        &app,
        &owner,
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": window.hour() } }),
    )
    .await
    .expect_status(StatusCode::OK);
    let mail = announced(&app).await;
    let version = next_patch();
    assert_eq!(mail.subject, format!("Kaeso {version} is out"));
    for line in [
        "It installs by itself in the next update window.\n".to_owned(),
        format!("Version: {version}\n"),
        format!("Running now: {RUNNING}\n"),
        format!("What changed\n- Everything in {version}.\n"),
        format!(
            "Read the release notes:\nhttps://github.com/logicplanes/kaeso/releases/tag/v{version}\n"
        ),
    ] {
        assert!(mail.text.contains(&line), "{line}\n{}", mail.text);
    }
    assert!(mail.text.contains("Installs: By itself, "), "{}", mail.text);
    assert!(mail.html.contains(r#"src="cid:cover-release@kaeso""#));
    assert_eq!(mail.images, vec![kaeso_mail::assets::COVER_RELEASE]);
    s.cleanup().await;
}

#[tokio::test]
async fn without_the_updater_a_new_release_is_announced_as_an_update_by_hand() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
        ],
    )
    .await;
    app.setup().await;
    let mail = announced(&app).await;
    assert!(
        mail.text
            .contains("It needs steps by hand; the upgrade guide lists them.\n"),
        "{}",
        mail.text
    );
    assert!(
        mail.text
            .contains("Installs: By hand, with the upgrade guide\n"),
        "{}",
        mail.text
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_new_release_is_announced_with_its_own_glow_as_the_cover() {
    let s = TestServices::start().await;
    let (gh, url) = github(stable()).await;
    gh.lock().unwrap().art = vec![(
        next_patch(),
        json!({ "version": 1, "seed": 2_516_674_756_u32, "style": "glow", "palette": 11 }),
    )];
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
        ],
    )
    .await;
    app.setup().await;
    let mail = announced(&app).await;
    let own = kaeso_mail::glow::cover_jpeg(kaeso_mail::glow::Glow {
        seed: 2_516_674_756,
        palette: 11,
    })
    .unwrap();
    assert!(mail.html.contains(r#"src="cid:cover-release@kaeso""#));
    assert!(mail.html.contains("lit by a pink glow"), "{}", mail.html);
    assert_eq!(mail.images.len(), 1);
    assert_eq!(mail.images[0].cid, kaeso_mail::assets::COVER_RELEASE.cid);
    assert_eq!(mail.images[0].jpeg.as_ref(), own.as_slice());
    s.cleanup().await;
}

#[tokio::test]
async fn with_the_updater_a_new_release_installs_by_itself_without_a_setting() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (_, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    app.setup().await;
    let mail = announced(&app).await;
    assert!(
        mail.text
            .contains("It installs by itself in the next update window.\n"),
        "{}",
        mail.text
    );
    assert!(mail.text.contains("Installs: By itself, "), "{}", mail.text);
    s.cleanup().await;
}

#[tokio::test]
async fn with_manual_updates_a_new_release_is_installed_from_the_console() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let (_, updater_url) = updater().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATES_MODE", "manual"),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    app.setup().await;
    let mail = announced(&app).await;
    assert!(
        mail.text
            .contains("Install it from the updates page when it suits you.\n"),
        "{}",
        mail.text
    );
    assert!(
        mail.text.contains("Installs: From the updates page\n"),
        "{}",
        mail.text
    );
    s.cleanup().await;
}

#[tokio::test]
async fn the_update_metric_names_the_newer_release_and_is_absent_while_checks_are_off() {
    let s = TestServices::start().await;
    let (_gh, url) = github(stable()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATES_CHECK", "true"),
        ],
    )
    .await;
    let owner = app.setup().await;
    assert_eq!(
        kaeso_server::services::updates::offered(&app.state)
            .await
            .unwrap(),
        Some(None),
        "up to date before the first check"
    );
    app.post("/instance/updates/check", json!({}), Some(&owner.cookie))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        kaeso_server::services::updates::offered(&app.state)
            .await
            .unwrap(),
        Some(Some(next_patch()))
    );

    let off = app
        .second_instance_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())])
        .await;
    assert_eq!(
        kaeso_server::services::updates::offered(&off.state)
            .await
            .unwrap(),
        None,
        "a list nothing keeps current says nothing"
    );
    s.cleanup().await;
}

async fn sign_in_instance_agent(app: &App, owner: &Owner, instance_rights: &[&str]) -> String {
    const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    const REDIRECT: &str = "http://127.0.0.1:33418/callback";
    let reg = app
        .raw(
            axum::http::Request::builder()
                .method(Method::POST)
                .uri("/oauth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(axum::body::Body::from(
                    json!({
                        "client_name": "Ops tool",
                        "redirect_uris": [REDIRECT],
                        "token_endpoint_auth_method": "none",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let client = reg.body["client_id"].as_str().unwrap();
    let mut q = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in [
        ("response_type", "code"),
        ("client_id", client),
        ("redirect_uri", REDIRECT),
        ("state", "st4te"),
        ("code_challenge", CHALLENGE),
        ("code_challenge_method", "S256"),
        ("resource", "https://kaeso.test/mcp"),
        ("scope", "kaeso"),
    ] {
        q.append_pair(k, v);
    }
    let auth = app
        .raw(
            axum::http::Request::builder()
                .uri(format!("/oauth/authorize?{}", q.finish()))
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::SEE_OTHER);
    let request = auth.headers[header::LOCATION]
        .to_str()
        .unwrap()
        .split_once("#request=")
        .unwrap()
        .1;
    let approved = app
        .post(
            "/me/agent-requests/approve",
            json!({
                "request": request,
                "name": "Ops tool",
                "grant": {
                    "preset": "builder",
                    "customized": true,
                    "instance": instance_rights,
                    "account": ["account.view"],
                    "orgs": [],
                    "future_orgs": null,
                }
            }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let code: String = url::Url::parse(approved.body["redirect_to"].as_str().unwrap())
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("client_id", client),
        ("redirect_uri", REDIRECT),
        ("code_verifier", VERIFIER),
    ] {
        form.append_pair(k, v);
    }
    let exchanged = app
        .raw(
            axum::http::Request::builder()
                .method(Method::POST)
                .uri("/oauth/token")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(axum::body::Body::from(form.finish()))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::OK);
    exchanged.body["access_token"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn automatic_update_settings_need_the_apply_right_and_a_recent_sign_in() {
    let s = TestServices::start().await;
    let (_, url) = github(stable()).await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_RELEASES_URL", url.as_str())]).await;
    let owner = app.setup().await;

    let configure_agent = sign_in_instance_agent(
        &app,
        &owner,
        &[
            "instance.system.view",
            "instance.settings.manage",
            "instance.updates.manage",
        ],
    )
    .await;

    app.with_key(
        Method::PATCH,
        "/instance/updates/settings",
        Some(json!({ "mode": "automatic" })),
        &configure_agent,
    )
    .await
    .expect_status(StatusCode::OK);

    for change in [
        json!({ "channel": "prerelease" }),
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": 5 } }),
    ] {
        let r = app
            .with_key(
                Method::PATCH,
                "/instance/updates/settings",
                Some(change.clone()),
                &configure_agent,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{change}: {:?}", r.body);
        assert_eq!(r.body["error"]["right"], "instance.updates.apply");
    }

    let tz_refused = app
        .with_key(
            Method::PATCH,
            "/instance/settings",
            Some(json!({ "timezone": "Pacific/Midway" })),
            &configure_agent,
        )
        .await;
    assert_eq!(
        tz_refused.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        tz_refused.body
    );
    assert_eq!(tz_refused.body["error"]["right"], "instance.updates.apply");

    app.with_key(
        Method::PATCH,
        "/instance/updates/settings",
        Some(json!({ "mode": "manual" })),
        &configure_agent,
    )
    .await
    .expect_status(StatusCode::OK);
    app.with_key(
        Method::PATCH,
        "/instance/updates/settings",
        Some(json!({
            "channel": "prerelease",
            "schedule": { "frequency": "weekly", "weekday": "sunday", "hour": 4 },
        })),
        &configure_agent,
    )
    .await
    .expect_status(StatusCode::OK);
    for zone in ["Europe/Lisbon", "UTC"] {
        app.with_key(
            Method::PATCH,
            "/instance/settings",
            Some(json!({ "timezone": zone })),
            &configure_agent,
        )
        .await
        .expect_status(StatusCode::OK);
    }
    let refused_auto = app
        .with_key(
            Method::PATCH,
            "/instance/updates/settings",
            Some(json!({ "mode": "automatic" })),
            &configure_agent,
        )
        .await;
    assert_eq!(
        refused_auto.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        refused_auto.body
    );
    assert_eq!(
        refused_auto.body["error"]["right"],
        "instance.updates.apply"
    );
    update_settings(
        &app,
        &owner,
        json!({ "channel": "stable", "mode": "automatic" }),
    )
    .await
    .expect_status(StatusCode::OK);

    let (updater, updater_url) = updater().await;
    let live = App::start_with(
        &s,
        &[
            ("KAESO_UPDATES_RELEASES_URL", url.as_str()),
            ("KAESO_UPDATER_URL", updater_url.as_str()),
            ("KAESO_UPDATER_TOKEN", token()),
        ],
    )
    .await;
    let t0 = next_hour(&live) + time::Duration::minutes(5);
    live.clock.set(t0);
    let fresh_t0 = live
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    let live_owner = Owner {
        cookie: fresh_t0.cookie().unwrap(),
        user_id: owner.user_id.clone(),
        org_id: owner.org_id.clone(),
    };
    let lagos_hour = (t0.hour() + 3) % 24;
    update_settings(
        &live,
        &live_owner,
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": lagos_hour } }),
    )
    .await
    .expect_status(StatusCode::OK);
    live.clock.set(t0 + time::Duration::hours(2));
    let fresh_t1 = live
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    live.call(
        Method::PATCH,
        "/instance/settings",
        Some(json!({ "timezone": "Africa/Lagos" })),
        Some(fresh_t1.cookie().unwrap().as_str()),
    )
    .await
    .expect_status(StatusCode::OK);
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap();
    kaeso_server::jobs::run_once(&live.state, job)
        .await
        .unwrap();
    assert!(
        updater.lock().unwrap().started.is_empty(),
        "moving the time zone into the current hour resets auto_window_at instead of starting at once"
    );

    app.clock.advance(time::Duration::minutes(16));
    for change in [
        json!({ "channel": "prerelease" }),
        json!({ "schedule": { "frequency": "daily", "weekday": "monday", "hour": (lagos_hour + 1) % 24 } }),
    ] {
        let stale = update_settings(&app, &owner, change.clone()).await;
        assert_eq!(
            stale.status,
            StatusCode::FORBIDDEN,
            "{change}: {:?}",
            stale.body
        );
        assert_eq!(stale.error_type(), "recent_sign_in_required");
    }
    let stale_tz = app
        .call(
            Method::PATCH,
            "/instance/settings",
            Some(json!({ "timezone": "Pacific/Midway" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(
        stale_tz.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        stale_tz.body
    );
    assert_eq!(stale_tz.error_type(), "recent_sign_in_required");
    update_settings(&app, &owner, json!({ "mode": "automatic" }))
        .await
        .expect_status(StatusCode::OK);
    update_settings(&app, &owner, json!({ "mode": "manual" }))
        .await
        .expect_status(StatusCode::OK);
    let stale_auto = update_settings(&app, &owner, json!({ "mode": "automatic" })).await;
    assert_eq!(
        stale_auto.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        stale_auto.body
    );
    assert_eq!(stale_auto.error_type(), "recent_sign_in_required");

    let fresh = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    let owner = Owner {
        cookie: fresh.cookie().unwrap(),
        ..owner
    };
    app.call(
        Method::PUT,
        "/instance/settings/agents",
        Some(json!({ "allowed": true, "max": "admin" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let admin_agent = sign_in_instance_agent(
        &app,
        &owner,
        &[
            "instance.system.view",
            "instance.settings.manage",
            "instance.updates.manage",
            "instance.updates.apply",
        ],
    )
    .await;
    app.with_key(
        Method::PATCH,
        "/instance/updates/settings",
        Some(json!({
            "channel": "prerelease",
            "schedule": { "frequency": "daily", "weekday": "monday", "hour": 2 },
        })),
        &admin_agent,
    )
    .await
    .expect_status(StatusCode::OK);
    app.with_key(
        Method::PATCH,
        "/instance/settings",
        Some(json!({ "timezone": "UTC" })),
        &admin_agent,
    )
    .await
    .expect_status(StatusCode::OK);

    s.cleanup().await;
}

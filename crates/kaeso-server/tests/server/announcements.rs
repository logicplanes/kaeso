#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use crate::avatars::PNG;
use crate::common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _, ML_DSA_87_SIGNING, PqdsaKeyPair};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::{App, Owner};
use kaeso_crypto::signature::PublicKey;
use kaeso_server::platform::params::Path;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

const RUNNING: &str = env!("CARGO_PKG_VERSION");
const PREFIX: &str = "kaeso-announcement\n";

/// Both halves of a key, as Kaeso's maintainers hold them.
struct Signer {
    id: &'static str,
    ed: Ed25519KeyPair,
    ml: PqdsaKeyPair,
}

impl Signer {
    fn new(id: &'static str, seed: u8) -> Signer {
        Signer {
            id,
            ed: Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap(),
            ml: PqdsaKeyPair::from_seed(&ML_DSA_87_SIGNING, &[seed; 32]).unwrap(),
        }
    }

    fn public(&self) -> Vec<PublicKey> {
        let ed = STANDARD.encode(self.ed.public_key());
        let ml = STANDARD.encode(self.ml.public_key());
        [
            format!("{}:{ed}", self.id),
            format!("{}:ml-dsa-87:{ml}", self.id),
        ]
        .iter()
        .map(|k| PublicKey::parse(k).unwrap())
        .collect()
    }

    fn sign_as(&self, prefix: &str, document: &Value) -> Value {
        let document = document.to_string();
        let message = format!("{prefix}{document}");
        let mut ml = vec![0; self.ml.algorithm().signature_len()];
        self.ml.sign(message.as_bytes(), &mut ml).unwrap();
        let ed = STANDARD.encode(self.ed.sign(message.as_bytes()));
        let ml = STANDARD.encode(ml);
        let id = self.id;
        json!({ "document": document, "signature": format!("ed25519={id}:{ed}, ml-dsa-87={id}:{ml}") })
    }

    fn sign(&self, document: &Value) -> Value {
        self.sign_as(PREFIX, document)
    }
}

/// update.kaeso.app, as far as a gateway asks it.
#[derive(Default)]
struct Release {
    announcements: Vec<Value>,
    pictures: HashMap<String, Vec<u8>>,
    status: Option<u16>,
    padding: usize,
    asked: Vec<Option<String>>,
    asked_pictures: usize,
}

type Shared = Arc<Mutex<Release>>;

async fn list(State(r): State<Shared>, headers: HeaderMap) -> Response {
    let mut r = r.lock().unwrap();
    let tag = headers
        .get(header::IF_NONE_MATCH)
        .map(|v| v.to_str().unwrap().to_owned());
    r.asked.push(tag.clone());
    if let Some(status) = r.status {
        return StatusCode::from_u16(status).unwrap().into_response();
    }
    let body = json!({ "schema": 1, "announcements": r.announcements }).to_string();
    let etag = format!("\"{}\"", hash_of(body.as_bytes()));
    if tag.as_deref() == Some(etag.as_str()) {
        return StatusCode::NOT_MODIFIED.into_response();
    }
    let padded = format!("{body}{}", " ".repeat(r.padding));
    ([(header::ETAG, etag)], padded).into_response()
}

async fn picture(State(r): State<Shared>, Path(hash): Path<String>) -> Response {
    let mut r = r.lock().unwrap();
    r.asked_pictures += 1;
    match r.pictures.get(&hash) {
        Some(bytes) => bytes.clone().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn release_server() -> (Shared, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let shared = Shared::default();
    let router = Router::new()
        .route("/v1/releases.json", get(async || axum::Json(json!([]))))
        .route("/v1/announcements.json", get(list))
        .route("/v1/announcements/pictures/{hash}", get(picture))
        .with_state(shared.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (shared, base)
}

fn hash_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn words(title: &str) -> Value {
    json!({ "title": title, "text": "Something **new**.", "picture": null, "button": null })
}

fn moment(at: OffsetDateTime) -> String {
    at.replace_nanosecond(0).unwrap().format(&Rfc3339).unwrap()
}

struct Install {
    s: TestServices,
    app: App,
    owner: Owner,
    server: Shared,
    maintainers: Signer,
}

impl Install {
    /// An install whose owner has been there for a month.
    async fn start_with(extra: &[(&str, &str)]) -> Install {
        let s = TestServices::start().await;
        let (server, base) = release_server().await;
        let list = format!("{base}/v1/releases.json");
        let mut settings = vec![
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_UPDATES_RELEASES_URL", list.as_str()),
        ];
        settings.extend_from_slice(extra);
        let app = App::start_with(&s, &settings).await;
        let maintainers = Signer::new("maintainers", 7);
        app.state.announcement_keys.trust(maintainers.public());
        let owner = app.setup().await;
        sqlx::query("UPDATE users SET created_at = $1")
            .bind(now(&app) - time::Duration::days(30))
            .execute(&app.state.pg)
            .await
            .unwrap();
        Install {
            s,
            app,
            owner,
            server,
            maintainers,
        }
    }

    async fn start() -> Install {
        Install::start_with(&[]).await
    }

    /// One that has been out for an hour and stays for ten days.
    fn announcement(&self, title: &str) -> Value {
        let now = now(&self.app);
        json!({
            "schema": 1,
            "kind": "announcement",
            "id": Uuid::new_v4(),
            "from": moment(now - time::Duration::hours(1)),
            "until": moment(now + time::Duration::days(10)),
            "from_version": RUNNING,
            "picture": null,
            "pictures": [],
            "words": { "en": words(title), "de": words(&format!("{title} (de)")), "zh-CN": words(&format!("{title} (zh)")) },
        })
    }

    fn with_picture(&self, title: &str) -> Value {
        let mut a = self.announcement(title);
        let hash = hash_of(PNG);
        a["picture"] = json!(hash);
        a["pictures"] = json!([{ "sha256": hash, "type": "image/png", "bytes": PNG.len(), "width": 1, "height": 1 }]);
        for language in ["en", "de", "zh-CN"] {
            a["words"][language]["picture"] = json!("One dot");
        }
        a
    }

    fn withdrawal(&self, a: &Value) -> Value {
        json!({ "schema": 1, "kind": "withdrawal", "id": a["id"], "until": a["until"] })
    }

    fn serve(&self, signed: Vec<Value>) {
        self.server.lock().unwrap().announcements = signed;
    }

    /// The release check, as it comes every five minutes.
    async fn check(&self) {
        self.app.clock.advance(time::Duration::minutes(7));
        let job = kaeso_server::jobs::all()
            .into_iter()
            .find(|j| j.name == "update_check")
            .unwrap();
        kaeso_server::jobs::run_once(&self.app.state, job)
            .await
            .unwrap()
            .unwrap();
    }

    async fn sign_in(&self) -> String {
        let as_owner = json!({ "email": "owner@example.com", "password": common::PASSWORD });
        let r = self.app.post("/auth/password", as_owner, None).await;
        r.cookie().unwrap()
    }

    async fn titles_for(&self, cookie: &str) -> Vec<String> {
        let r = self.app.get("/me/announcements", cookie).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let titles: Vec<String> = r.body["announcements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["title"].as_str().unwrap().to_owned())
            .collect();
        let session = self.app.get("/auth/session", cookie).await;
        assert_eq!(session.body["announcements"], !titles.is_empty());
        titles
    }

    async fn titles(&self) -> Vec<String> {
        self.titles_for(&self.owner.cookie).await
    }

    async fn see(&self, id: &Value, cookie: &str) {
        let path = format!("/me/announcements/{}/seen", id.as_str().unwrap());
        let r = self.app.post(&path, json!({}), Some(cookie)).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    }

    async fn switch(&self, enabled: bool) -> common::Resp {
        self.app
            .call(
                Method::PATCH,
                "/instance/announcements",
                Some(json!({ "enabled": enabled })),
                Some(&self.owner.cookie),
            )
            .await
    }
}

fn now(app: &App) -> OffsetDateTime {
    kaeso_core::clock::Clock::now(&app.clock)
}

#[tokio::test]
async fn an_announcement_comes_with_the_release_check_and_each_person_sees_it_once() {
    let i = Install::start().await;
    let a = i.with_picture("A good start");
    i.server
        .lock()
        .unwrap()
        .pictures
        .insert(hash_of(PNG), PNG.to_vec());
    i.serve(vec![i.maintainers.sign(&a)]);
    assert!(i.titles().await.is_empty(), "nothing was read yet");
    i.check().await;
    assert_eq!(i.titles().await, ["A good start"]);

    let german = i
        .app
        .get("/me/announcements?locale=de", &i.owner.cookie)
        .await;
    let shown = &german.body["announcements"][0];
    assert_eq!(shown["title"], "A good start (de)");
    assert_eq!(shown["picture_description"], "One dot");
    let hash = shown["picture"].as_str().unwrap();
    let picture = i
        .app
        .get(
            &format!("/me/announcements/pictures/{hash}"),
            &i.owner.cookie,
        )
        .await;
    assert_eq!(picture.status, StatusCode::OK);
    assert_eq!(picture.headers["content-type"], "image/png");
    assert_eq!(picture.headers["x-content-type-options"], "nosniff");
    let stranger = i
        .app
        .call(
            Method::GET,
            &format!("/me/announcements/pictures/{hash}"),
            None,
            None,
        )
        .await;
    assert_eq!(stranger.status, StatusCode::UNAUTHORIZED);

    let device = i.sign_in().await;
    let (lin, _) = common::join(
        &i.app,
        &i.owner,
        json!({ "email": "lin@example.com", "role": "member" }),
        "Lin",
    )
    .await;
    assert_eq!(i.titles_for(&device).await, ["A good start"]);
    assert!(
        i.titles_for(&lin).await.is_empty(),
        "who joins later sees no old ones"
    );
    i.see(&a["id"], &i.owner.cookie).await;
    i.see(&a["id"], &i.owner.cookie).await;
    assert!(i.titles_for(&device).await.is_empty(), "on every device");
    i.check().await;
    assert!(i.titles().await.is_empty());

    {
        let r = i.server.lock().unwrap();
        assert_eq!(r.asked_pictures, 1, "kept, not fetched again");
        assert_eq!(r.asked.first(), Some(&None));
        assert!(r.asked.last().unwrap().is_some(), "only asked for changes");
    }
    i.s.cleanup().await;
}

#[tokio::test]
async fn nothing_shows_that_kaeso_did_not_sign_just_so() {
    let i = Install::start().await;
    let a = i.with_picture("Real");
    // There, so that only its signature can keep it back.
    i.server
        .lock()
        .unwrap()
        .pictures
        .insert(hash_of(PNG), PNG.to_vec());
    let mut changed = i.maintainers.sign(&a);
    changed["document"] = json!(
        changed["document"]
            .as_str()
            .unwrap()
            .replace("Something", "Anything")
    );
    let mut stripped = i
        .maintainers
        .sign(&i.announcement("Without its second signature"));
    stripped["signature"] = json!(
        stripped["signature"]
            .as_str()
            .unwrap()
            .split(", ")
            .next()
            .unwrap()
    );
    let mut html = i.announcement("HTML");
    html["words"]["de"]["text"] = json!("<img src=x onerror=alert(1)>");
    let mut link = i.announcement("Link");
    link["words"]["de"]["text"] = json!("[here](javascript:alert(1))");
    let mut later = i.announcement("Later");
    later["schema"] = json!(2);
    let good = i.announcement("Good");
    i.serve(vec![
        changed,
        stripped,
        Signer::new("maintainers", 8).sign(&i.announcement("Another's key under the same name")),
        Signer::new("stranger", 8).sign(&i.announcement("A key nobody knows")),
        i.maintainers
            .sign_as("", &i.announcement("Another kind of file")),
        i.maintainers.sign(&html),
        i.maintainers.sign(&link),
        i.maintainers.sign(&later),
        json!({ "document": "{}", "signature": "" }),
        i.maintainers.sign(&good),
    ]);
    i.check().await;
    assert_eq!(i.titles().await, ["Good"], "one bad entry spoils no other");
    i.s.cleanup().await;
}

#[tokio::test]
async fn a_changed_picture_keeps_its_announcement_back_until_the_right_one_is_there() {
    let i = Install::start().await;
    i.serve(vec![i.maintainers.sign(&i.with_picture("With a picture"))]);
    let mut other = PNG.to_vec();
    *other.last_mut().unwrap() ^= 1;
    for bytes in [None, Some(other), Some(vec![0; 600 * 1024])] {
        if let Some(bytes) = bytes {
            i.server
                .lock()
                .unwrap()
                .pictures
                .insert(hash_of(PNG), bytes);
        }
        i.check().await;
        assert!(i.titles().await.is_empty());
    }
    i.server
        .lock()
        .unwrap()
        .pictures
        .insert(hash_of(PNG), PNG.to_vec());
    i.check().await;
    assert_eq!(i.titles().await, ["With a picture"]);
    i.s.cleanup().await;
}

#[tokio::test]
async fn one_taken_back_never_returns_though_an_older_list_does() {
    let i = Install::start().await;
    let a = i.with_picture("Taken back");
    let b = i.announcement("Stays");
    i.server
        .lock()
        .unwrap()
        .pictures
        .insert(hash_of(PNG), PNG.to_vec());
    let older = vec![i.maintainers.sign(&a), i.maintainers.sign(&b)];
    i.serve(older.clone());
    i.check().await;
    assert_eq!(i.titles().await.len(), 2);

    i.serve(vec![
        i.maintainers.sign(&i.withdrawal(&a)),
        i.maintainers.sign(&b),
    ]);
    i.check().await;
    assert_eq!(i.titles().await, ["Stays"]);
    let picture = i
        .app
        .get(
            &format!("/me/announcements/pictures/{}", hash_of(PNG)),
            &i.owner.cookie,
        )
        .await;
    assert_eq!(picture.status, StatusCode::NOT_FOUND);

    i.serve(older);
    i.check().await;
    assert_eq!(i.titles().await, ["Stays"], "an older list changes nothing");

    let never_seen_here = i.announcement("Taken back before it came");
    i.serve(vec![
        i.maintainers.sign(&never_seen_here),
        i.maintainers.sign(&i.withdrawal(&never_seen_here)),
    ]);
    i.check().await;
    assert!(i.titles().await.is_empty());
    i.serve(vec![
        i.maintainers.sign(&never_seen_here),
        i.maintainers.sign(&b),
    ]);
    i.check().await;
    assert_eq!(
        i.titles().await,
        ["Stays"],
        "one that was only missing for a while is back"
    );
    i.s.cleanup().await;
}

#[tokio::test]
async fn it_shows_from_its_hour_to_its_last_day_and_only_where_the_version_fits() {
    let i = Install::start().await;
    let start = now(&i.app);
    let mut planned = i.announcement("Planned");
    planned["from"] = json!(moment(start + time::Duration::days(2)));
    let mut newer = i.announcement("For a newer Kaeso");
    newer["from_version"] = json!("999.0.0");
    let mut older = i.announcement("Newest first");
    older["from_version"] = json!("0.1.0");
    older["from"] = json!(moment(start - time::Duration::minutes(5)));
    i.serve(
        [&planned, &newer, &older, &i.announcement("Out")]
            .into_iter()
            .map(|a| i.maintainers.sign(a))
            .collect(),
    );
    i.check().await;
    assert_eq!(i.titles().await, ["Newest first", "Out"]);
    i.app.clock.advance(time::Duration::days(2));
    assert_eq!(i.titles().await, ["Planned", "Newest first", "Out"]);
    i.app.clock.advance(time::Duration::days(9));
    let again = i.sign_in().await;
    assert!(
        i.titles_for(&again).await.is_empty(),
        "ended, though nothing was fetched"
    );
    let asked = i.server.lock().unwrap().asked.len();
    i.check().await;
    assert_eq!(
        i.server.lock().unwrap().asked.len(),
        asked,
        "a clock that is days off decides nothing"
    );
    kaeso_server::jobs::cleanup::run(i.app.state.clone())
        .await
        .unwrap();
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM announcements")
        .fetch_one(&i.app.state.pg)
        .await
        .unwrap();
    assert_eq!(kept, 0);
    i.s.cleanup().await;
}

#[tokio::test]
async fn one_that_has_ended_is_left_where_it_is() {
    let i = Install::start().await;
    let mut ended = i.with_picture("Ended");
    let start = now(&i.app);
    ended["from"] = json!(moment(start - time::Duration::days(3)));
    ended["until"] = json!(moment(start - time::Duration::days(1)));
    i.serve(vec![
        i.maintainers.sign(&ended),
        i.maintainers.sign(&i.announcement("Out")),
    ]);
    i.check().await;
    assert_eq!(i.titles().await, ["Out"]);
    i.check().await;
    {
        let r = i.server.lock().unwrap();
        assert_eq!(r.asked_pictures, 0);
        assert!(r.asked.last().unwrap().is_some(), "the list counts as read");
    }
    i.s.cleanup().await;
}

#[tokio::test]
async fn a_picture_that_is_none_and_a_language_nobody_speaks_are_refused_as_json() {
    let i = Install::start().await;
    for (path, status) in [
        ("/me/announcements/pictures/%00", StatusCode::NOT_FOUND),
        ("/me/announcements/pictures/abc", StatusCode::NOT_FOUND),
        ("/me/announcements?locale=xx", StatusCode::BAD_REQUEST),
    ] {
        let r = i.app.get(path, &i.owner.cookie).await;
        assert_eq!(r.status, status, "{path}");
        assert!(
            r.body["error"]["message"].is_string(),
            "{path}: {:?}",
            r.body
        );
    }
    i.s.cleanup().await;
}

#[tokio::test]
async fn a_server_in_trouble_leaves_everything_as_it_is_and_a_mirror_without_a_list_has_none() {
    let i = Install::start().await;
    i.serve(vec![i.maintainers.sign(&i.announcement("Kept"))]);
    i.check().await;
    i.serve(Vec::new());
    for status in [500, 503, 429, 403] {
        i.server.lock().unwrap().status = Some(status);
        i.check().await;
        assert_eq!(i.titles().await, ["Kept"], "{status}");
    }
    i.server.lock().unwrap().status = None;
    i.server.lock().unwrap().padding = 1 << 20;
    i.check().await;
    assert_eq!(i.titles().await, ["Kept"], "a list without end isn't read");
    let updates = i.app.get("/instance/updates", &i.owner.cookie).await;
    assert_eq!(updates.body["check"]["error"], Value::Null);
    i.server.lock().unwrap().status = Some(404);
    i.check().await;
    assert!(i.titles().await.is_empty());
    i.s.cleanup().await;
}

#[tokio::test]
async fn instance_admins_turn_them_off_and_then_nothing_is_even_fetched() {
    let i = Install::start().await;
    i.serve(vec![i.maintainers.sign(&i.announcement("Out"))]);
    i.check().await;
    let on = i.app.get("/instance/announcements", &i.owner.cookie).await;
    assert_eq!(
        on.body,
        json!({ "enabled": true, "shown": true, "stopped_by": null })
    );
    let off = i.switch(false).await;
    assert_eq!(off.status, StatusCode::OK, "{:?}", off.body);
    assert_eq!(off.body["shown"], false);
    assert!(i.titles().await.is_empty());
    let asked = i.server.lock().unwrap().asked.len();
    i.check().await;
    assert_eq!(i.server.lock().unwrap().asked.len(), asked);
    i.switch(true).await;
    assert!(
        i.titles().await.is_empty(),
        "it may have been taken back meanwhile"
    );
    i.check().await;
    assert_eq!(
        i.titles().await,
        ["Out"],
        "the list is read, though it is the same"
    );
    let log = i
        .app
        .get(
            "/instance/audit-log?action=instance.announcements",
            &i.owner.cookie,
        )
        .await;
    assert_eq!(log.body["data"].as_array().unwrap().len(), 2);
    i.s.cleanup().await;
}

#[tokio::test]
async fn an_install_that_turns_them_off_or_checks_no_releases_asks_for_none() {
    for (setting, by) in [
        (("KAESO_ANNOUNCEMENTS", "false"), "config"),
        (("KAESO_UPDATES_CHECK", "false"), "update_checks"),
        (
            (
                "KAESO_UPDATES_RELEASES_URL",
                "https://api.github.com/repos/logicplanes/kaeso/releases",
            ),
            "release_server",
        ),
    ] {
        let i = Install::start_with(&[setting]).await;
        i.serve(vec![i.maintainers.sign(&i.announcement("Out"))]);
        let view = i.app.get("/instance/announcements", &i.owner.cookie).await;
        assert_eq!(
            view.body,
            json!({ "enabled": true, "shown": false, "stopped_by": by })
        );
        // A test asks GitHub for nothing, so there the check itself is left out.
        if by == "release_server" {
            kaeso_server::services::announcements::refresh(&i.app.state).await;
        } else {
            i.check().await;
        }
        assert!(i.titles().await.is_empty());
        assert!(i.server.lock().unwrap().asked.is_empty(), "{by}");
        i.s.cleanup().await;
    }
}

#[tokio::test]
async fn check_now_waits_for_no_announcement() {
    let i = Install::start().await;
    i.serve(vec![i.maintainers.sign(&i.announcement("Out"))]);
    i.app
        .post("/instance/updates/check", json!({}), Some(&i.owner.cookie))
        .await
        .expect_status(StatusCode::OK);
    assert!(i.server.lock().unwrap().asked.is_empty());
    i.s.cleanup().await;
}

#[tokio::test]
async fn what_was_kept_before_the_configuration_turned_them_off_waits_for_a_new_list() {
    let i = Install::start().await;
    i.serve(vec![i.maintainers.sign(&i.announcement("Out"))]);
    i.check().await;
    assert_eq!(i.titles().await, ["Out"]);
    let off = App::start_with(&i.s, &[("KAESO_ANNOUNCEMENTS", "false")]).await;
    kaeso_server::jobs::cleanup::run(off.state.clone())
        .await
        .unwrap();
    assert!(i.titles().await.is_empty());
    i.check().await;
    assert_eq!(i.titles().await, ["Out"]);
    i.s.cleanup().await;
}

#[tokio::test]
async fn a_demo_shows_none_though_one_is_kept() {
    let i = Install::start().await;
    i.serve(vec![i.maintainers.sign(&i.announcement("Out"))]);
    i.check().await;
    assert_eq!(i.titles().await, ["Out"]);
    let demo = App::start_with(&i.s, &[("KAESO_AUTH_DEMO_USER", "owner@example.com")]).await;
    let visitor = demo
        .post("/auth/demo", json!({}), None)
        .await
        .cookie()
        .unwrap();
    let session = demo.get("/auth/session", &visitor).await;
    assert_eq!(session.body["demo"], true);
    assert_eq!(session.body["announcements"], false);
    i.s.cleanup().await;
}

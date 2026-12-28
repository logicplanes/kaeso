#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{App, ORIGIN, Owner};
use kaeso_core::clock::Clock;
use kaeso_store::pg::oidc;
use kaeso_store::pg::saml as saml_settings;
use kaeso_testkit::saml::{MockSamlIdp, Posted, Signed, Tamper};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const COOKIE: &str = "__Host-kaeso_saml";

async fn save(app: &App, owner: &Owner, body: Value) -> common::Resp {
    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/sso", owner.org_id),
        Some(body),
        Some(&owner.cookie),
    )
    .await
}

async fn verify_domain(app: &App, owner: &Owner) {
    let mut conn = app.state.pg.acquire().await.unwrap();
    oidc::mark_verified(
        &mut *conn,
        common::uuid(&owner.org_id),
        "acme.example",
        app.clock.now(),
    )
    .await
    .unwrap();
}

/// Connects the organization to the provider through its metadata address, with the domain
/// `acme.example` verified.
async fn connect(app: &App, owner: &Owner, idp: &MockSamlIdp, extra: Value) -> Value {
    let mut saml = json!({
        "metadata_url": idp.metadata_url(),
        "email_attribute": "email",
        "name_attribute": "displayName",
        "groups_attribute": "groups",
    });
    saml.as_object_mut()
        .unwrap()
        .extend(extra.as_object().cloned().unwrap_or_default());
    let r = save(
        app,
        owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": saml }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    verify_domain(app, owner).await;
    r.body
}

struct Flow {
    url: String,
    binding: String,
}

async fn start(app: &App, email: &str) -> Flow {
    let r = app
        .post("/auth/oidc/start", json!({ "email": email }), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    Flow {
        url: r.body["authorization_url"].as_str().unwrap().to_owned(),
        binding: r.set_cookie(COOKIE).unwrap(),
    }
}

async fn post(app: &App, posted: &Posted, binding: Option<&str>) -> common::Resp {
    post_in(app, posted, binding, None).await
}

/// Posts the answer as the provider's page does, without the `SameSite=Lax` session cookie,
/// then follows Kaeso's hand-over to its same-site finish in a browser signed in as `session`.
async fn post_in(
    app: &App,
    posted: &Posted,
    binding: Option<&str>,
    session: Option<&str>,
) -> common::Resp {
    let handed = post_only(app, posted, binding).await;
    let Some(finish) = finish_of(&handed) else {
        return handed;
    };
    let cookie = handed.set_cookie(COOKIE).unwrap();
    follow(app, &finish, Some(&cookie), session).await
}

async fn post_only(app: &App, posted: &Posted, binding: Option<&str>) -> common::Resp {
    let path = posted.acs_url.strip_prefix(ORIGIN).unwrap();
    let mut req =
        Request::post(path).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(b) = binding {
        req = req.header(header::COOKIE, format!("{COOKIE}={b}"));
    }
    app.raw(req.body(Body::from(posted.form())).unwrap()).await
}

fn finish_of(r: &common::Resp) -> Option<String> {
    r.headers
        .get(header::LOCATION)
        .and_then(|l| l.to_str().ok())
        .and_then(|l| l.strip_prefix(ORIGIN))
        .filter(|l| l.ends_with("/finish"))
        .map(str::to_owned)
}

async fn follow(
    app: &App,
    finish: &str,
    binding: Option<&str>,
    session: Option<&str>,
) -> common::Resp {
    let cookies: Vec<String> = binding
        .map(|b| format!("{COOKIE}={b}"))
        .into_iter()
        .chain(session.map(|s| format!("__Host-kaeso_session={s}")))
        .collect();
    let mut req = Request::get(finish);
    if !cookies.is_empty() {
        req = req.header(header::COOKIE, cookies.join("; "));
    }
    app.raw(req.body(Body::empty()).unwrap()).await
}

fn location(r: &common::Resp) -> String {
    r.headers[header::LOCATION].to_str().unwrap().to_owned()
}

fn now(app: &App) -> i64 {
    app.clock.now().unix_timestamp()
}

/// Starts a sign-in for `email`, lets the provider answer it and posts the answer.
async fn sign_in(app: &App, idp: &MockSamlIdp, email: &str) -> common::Resp {
    let flow = start(app, email).await;
    let posted = idp.answer(&flow.url, email, "Ada Lovelace", now(app));
    post(app, &posted, Some(&flow.binding)).await
}

#[track_caller]
fn assert_refused(r: &common::Resp, code: &str, why: &str) {
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{why}");
    assert!(
        location(r).ends_with(&format!("#sso_error={code}")),
        "{why}: {}",
        location(r)
    );
    assert!(r.cookie().is_none(), "{why}: no session");
}

struct Setup {
    s: TestServices,
    app: App,
    owner: Owner,
    idp: MockSamlIdp,
}

async fn setup() -> Setup {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let idp = MockSamlIdp::start().await;
    connect(&app, &owner, &idp, json!({})).await;
    Setup { s, app, owner, idp }
}

#[tokio::test]
async fn a_saml_connection_is_read_from_metadata_and_signs_a_new_user_in() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let idp = MockSamlIdp::start().await;

    let before = app
        .get(&format!("/orgs/{}/security", owner.org_id), &owner.cookie)
        .await;
    let acs = format!("{ORIGIN}/platform/v1/auth/saml/{}/acs", owner.org_id);
    let entity = format!("{ORIGIN}/platform/v1/auth/saml/{}/metadata", owner.org_id);
    assert_eq!(before.body["saml_acs_url"], acs);
    assert_eq!(before.body["saml_entity_id"], entity);

    let view = connect(&app, &owner, &idp, json!({})).await;
    let sso = &view["sso"];
    assert_eq!(sso["protocol"], "saml");
    assert_eq!(sso["issuer"], idp.entity_id());
    assert_eq!(sso["client_id"], "");
    assert_eq!(sso["saml"]["sso_url"], idp.sso_url());
    assert_eq!(sso["saml"]["metadata_url"], idp.metadata_url());
    assert_eq!(sso["saml"]["name_id_format"], "email");
    assert_eq!(sso["saml"]["idp_initiated"], false);
    assert_eq!(sso["saml"]["certificates"].as_array().unwrap().len(), 1);
    assert_eq!(
        sso["saml"]["certificates"][0]["sha256"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    assert!(sso["saml"]["certificates"][0]["not_after"].is_string());

    let flow = start(&app, "ada@ACME.example").await;
    assert!(
        flow.url
            .starts_with(&format!("{}?SAMLRequest=", idp.sso_url()))
    );
    assert!(flow.url.contains("&RelayState="));
    let posted = idp.answer(&flow.url, "ada@acme.example", "Ada Lovelace", now(&app));
    assert_eq!(posted.acs_url, acs);
    let r = post(&app, &posted, Some(&flow.binding)).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{:?}", r.headers);
    assert_eq!(location(&r), format!("{ORIGIN}/"));
    let cleared = r
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.starts_with(&format!("{COOKIE}=;")))
        .expect("the flow cookie is cleared");
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    let cookie = r.cookie().unwrap();
    let who = app.get("/auth/session", &cookie).await;
    assert_eq!(who.body["user"]["email"], "ada@acme.example");
    assert_eq!(who.body["user"]["name"], "Ada Lovelace");
    assert_eq!(who.body["memberships"][0]["preset"], "developer");

    let again = post(&app, &posted, Some(&flow.binding)).await;
    assert_refused(&again, "expired", "the request is answered once");
    s.cleanup().await;
}

#[tokio::test]
async fn the_flow_cookie_reaches_a_post_from_the_providers_site() {
    let t = setup().await;
    let r = t
        .app
        .post(
            "/auth/oidc/start",
            json!({ "email": "ada@acme.example" }),
            None,
        )
        .await;
    let set = r
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.starts_with(COOKIE))
        .unwrap()
        .to_owned();
    assert!(
        set.contains("; Secure") && set.contains("SameSite=None") && set.contains("HttpOnly"),
        "{set}"
    );
    let url = r.body["authorization_url"].as_str().unwrap();
    let posted = t.idp.answer(url, "ada@acme.example", "Ada", now(&t.app));
    let r = post(&t.app, &posted, None).await;
    assert_refused(&r, "expired", "another browser has no flow cookie");
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_unsigned_assertion_is_refused() {
    let t = setup().await;
    t.idp.set_signed(Signed::Nothing);
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "answer_unverified", "nothing is signed");
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_answer_with_a_doctype_is_refused() {
    let t = setup().await;
    t.idp.set_tamper(Tamper::Doctype);
    let flow = start(&t.app, "ada@acme.example").await;
    let posted = t
        .idp
        .answer(&flow.url, "ada@acme.example", "Ada", now(&t.app));
    assert!(posted.xml().starts_with("<!DOCTYPE"));
    let r = post(&t.app, &posted, Some(&flow.binding)).await;
    assert_refused(&r, "answer_unverified", "a DOCTYPE");
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_wrapped_signature_is_refused() {
    let t = setup().await;
    t.idp
        .set_tamper(Tamper::Wrapped("owner@acme.example".into()));
    let flow = start(&t.app, "ada@acme.example").await;
    let posted = t
        .idp
        .answer(&flow.url, "ada@acme.example", "Ada", now(&t.app));
    let xml = posted.xml();
    assert_eq!(xml.matches("<saml:Assertion ").count(), 2);
    assert!(xml.contains("<samlp:Extensions><saml:Assertion "));
    let r = post(&t.app, &posted, Some(&flow.binding)).await;
    assert_refused(&r, "answer_unverified", "wrapped");
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&t.app.state.pg)
        .await
        .unwrap();
    assert_eq!(users, 1, "nobody was created");
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_answer_that_fails_a_check_is_refused() {
    let t = setup().await;
    for (tamper, code) in [
        (Tamper::Altered, "answer_unverified"),
        (Tamper::UnknownKey, "answer_unverified"),
        (Tamper::WrongAudience, "answer_unverified"),
        (Tamper::WrongRecipient, "answer_unverified"),
        (Tamper::WrongDestination, "answer_unverified"),
        (Tamper::WrongIssuer, "answer_unverified"),
        (Tamper::OtherRequest, "answer_unverified"),
        (Tamper::Expired, "answer_unverified"),
        (Tamper::NotYetValid, "answer_unverified"),
        (
            Tamper::Refused("urn:oasis:names:tc:SAML:2.0:status:Responder".into()),
            "provider_refused",
        ),
    ] {
        t.idp.set_tamper(tamper.clone());
        let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
        assert_refused(&r, code, &format!("{tamper:?}"));
    }
    t.idp.set_tamper(Tamper::None);
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(location(&r), format!("{ORIGIN}/"));
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_small_clock_difference_is_allowed() {
    let t = setup().await;
    for (offset, accepted) in [(50, true), (-340, true), (90, false), (-400, false)] {
        let flow = start(&t.app, "ada@acme.example").await;
        let posted = t
            .idp
            .answer(&flow.url, "ada@acme.example", "Ada", now(&t.app) + offset);
        let r = post(&t.app, &posted, Some(&flow.binding)).await;
        assert_eq!(
            r.cookie().is_some(),
            accepted,
            "{offset}s: {}",
            location(&r)
        );
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_signature_on_the_response_covers_the_assertion() {
    let t = setup().await;
    t.idp.set_signed(Signed::Response);
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(location(&r), format!("{ORIGIN}/"));
    assert!(r.cookie().is_some());
    t.idp.set_tamper(Tamper::Altered);
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(
        &r,
        "answer_unverified",
        "altered under the response's signature",
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_sign_in_started_at_the_provider_needs_the_admins_switch() {
    let t = setup().await;
    let acs = format!("{ORIGIN}/platform/v1/auth/saml/{}/acs", t.owner.org_id);
    let audience = format!("{ORIGIN}/platform/v1/auth/saml/{}/metadata", t.owner.org_id);
    let unsolicited = |email: &str| {
        t.idp
            .unsolicited(&acs, &audience, email, "Ada Lovelace", now(&t.app))
    };
    let r = post(&t.app, &unsolicited("ada@acme.example"), None).await;
    assert_refused(&r, "expired", "off unless the admin turns it on");

    let r = save(
        &t.app,
        &t.owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "idp_initiated": true } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["sso"]["saml"]["idp_initiated"], true);
    assert_eq!(r.body["sso"]["saml"]["metadata_url"], t.idp.metadata_url());
    assert_eq!(r.body["sso"]["saml"]["email_attribute"], "email");

    let posted = unsolicited("ada@acme.example");
    let r = post(&t.app, &posted, None).await;
    assert_eq!(location(&r), format!("{ORIGIN}/"));
    let who = t.app.get("/auth/session", &r.cookie().unwrap()).await;
    assert_eq!(who.body["user"]["email"], "ada@acme.example");

    let replayed = post(&t.app, &posted, None).await;
    assert_refused(
        &replayed,
        "answer_unverified",
        "an assertion id is taken once",
    );

    let flow = start(&t.app, "ada@acme.example").await;
    let mut stray = unsolicited("ada@acme.example");
    stray.relay_state = url::Url::parse(&flow.url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "RelayState")
        .map(|(_, v)| v.into_owned());
    let r = post(&t.app, &stray, Some(&flow.binding)).await;
    assert_refused(
        &r,
        "answer_unverified",
        "a request's answer must name the request",
    );
    t.s.cleanup().await;
}

async fn certificates(app: &App, owner: &Owner) -> Vec<String> {
    let r = app
        .get(&format!("/orgs/{}/security", owner.org_id), &owner.cookie)
        .await;
    r.body["sso"]["saml"]["certificates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["sha256"].as_str().unwrap().to_owned())
        .collect()
}

async fn sso_updates(app: &App) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT after FROM audit_events WHERE action = 'security.sso_update' ORDER BY at, id",
    )
    .fetch_all(&app.state.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_certificate_change_is_read_from_the_metadata_address_when_a_signature_fails() {
    let t = setup().await;
    let reads = t.idp.metadata_reads();
    let before = certificates(&t.app, &t.owner).await;
    t.idp.replace_key();
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "answer_unverified", "read at most every five minutes");
    assert_eq!(t.idp.metadata_reads(), reads, "the admin read it just now");
    t.app.clock.advance(time::Duration::minutes(6));
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(
        location(&r),
        format!("{ORIGIN}/"),
        "the metadata is read again and lists the new certificate"
    );
    assert_eq!(t.idp.metadata_reads(), reads + 1);
    let after = certificates(&t.app, &t.owner).await;
    assert_eq!(after.len(), 1);
    assert_ne!(after, before);
    let updates = sso_updates(&t.app).await;
    let last = updates.last().unwrap();
    assert_eq!(last["by"], "metadata", "{updates:?}");
    assert_eq!(last["saml"]["certificates"], json!(after));

    t.idp.set_tamper(Tamper::UnknownKey);
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "answer_unverified", "a key nobody lists");
    assert_eq!(
        t.idp.metadata_reads(),
        reads + 1,
        "read again at most every five minutes"
    );
    t.app.clock.advance(time::Duration::minutes(6));
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "answer_unverified", "still a key nobody lists");
    assert_eq!(t.idp.metadata_reads(), reads + 2);
    assert_eq!(
        sso_updates(&t.app).await.len(),
        updates.len(),
        "nothing changed"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn the_job_reads_the_metadata_address_every_six_hours() {
    use kaeso_server::services::saml_metadata;
    let t = setup().await;
    t.idp.rotate();
    let ran = saml_metadata::run(t.app.state.clone()).await.unwrap();
    assert!(ran.idle, "{}", ran.summary);
    t.app
        .clock
        .advance(time::Duration::hours(6) + time::Duration::minutes(1));
    let ran = saml_metadata::run(t.app.state.clone()).await.unwrap();
    assert_eq!(ran.summary, "1 read, 1 changed, 0 failed");
    assert_eq!(certificates(&t.app, &t.owner).await.len(), 2);
    let reads = t.idp.metadata_reads();
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(location(&r), format!("{ORIGIN}/"));
    assert_eq!(
        t.idp.metadata_reads(),
        reads,
        "the new certificate was there already"
    );
    let view = t
        .app
        .get(
            &format!("/orgs/{}/security", t.owner.org_id),
            &t.owner.cookie,
        )
        .await;
    let read_at = view.body["sso"]["saml"]["metadata_read_at"].clone();
    assert!(read_at.is_string());

    // Metadata that names another entity id is another provider: only an admin switches to it.
    sqlx::query("UPDATE org_oidc SET issuer = 'https://idp.example.com/other'")
        .execute(&t.app.state.pg)
        .await
        .unwrap();
    t.idp.rotate();
    t.app.clock.advance(time::Duration::hours(7));
    let ran = saml_metadata::run(t.app.state.clone()).await.unwrap();
    assert_eq!(ran.summary, "1 read, 0 changed, 1 failed");
    assert_eq!(certificates(&t.app, &t.owner).await.len(), 2);
    let view = t
        .app
        .get(
            &format!("/orgs/{}/security", t.owner.org_id),
            &t.owner.cookie,
        )
        .await;
    assert_eq!(view.body["sso"]["saml"]["metadata_read_at"], read_at);
    let ran = saml_metadata::run(t.app.state.clone()).await.unwrap();
    assert!(
        ran.idle,
        "a failed read waits its turn too: {}",
        ran.summary
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn pasted_metadata_is_pasted_again_while_the_provider_lists_both_certificates() {
    let t = setup().await;
    let paste = |xml: String| json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_xml": xml } });
    let r = save(&t.app, &t.owner, paste(t.idp.metadata_xml())).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["sso"]["saml"]["metadata_url"], Value::Null);
    assert_eq!(r.body["sso"]["saml"]["metadata_read_at"], Value::Null);
    let old = t.idp.certificates();
    t.idp.rotate();
    let reads = t.idp.metadata_reads();
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(
        &r,
        "answer_unverified",
        "the new certificate isn't stored yet",
    );
    assert_eq!(
        t.idp.metadata_reads(),
        reads,
        "pasted metadata has no address"
    );

    let r = save(&t.app, &t.owner, paste(t.idp.metadata_xml())).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let listed = r.body["sso"]["saml"]["certificates"].as_array().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(t.idp.certificates().first(), old.first());
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(
        location(&r),
        format!("{ORIGIN}/"),
        "signed with the new one"
    );
    t.s.cleanup().await;
}

/// An admin of the organization who isn't its owner.
async fn admin(t: &Setup) -> Owner {
    let (cookie, user_id) = common::join(
        &t.app,
        &t.owner,
        json!({ "email": "grace@example.com", "role": "admin" }),
        "Grace",
    )
    .await;
    Owner {
        org_id: t.owner.org_id.clone(),
        cookie,
        user_id,
    }
}

async fn disconnect(app: &App, who: &Owner) {
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/security/sso", who.org_id),
        None,
        Some(&who.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
}

async fn user_signed_in(app: &App, r: &common::Resp) -> String {
    let cookie = r.cookie();
    assert!(cookie.is_some(), "{}", location(r));
    let cookie = cookie.unwrap();
    let who = app.get("/auth/session", &cookie).await;
    who.body["user"]["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn only_an_owner_adds_what_a_connected_provider_signs_with() {
    let t = setup().await;
    let admin = admin(&t).await;
    let with = |saml: Value| json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": saml });
    let pasted = |t: &Setup| with(json!({ "metadata_xml": t.idp.metadata_xml() }));
    let ada = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    let ada = user_signed_in(&t.app, &ada).await;

    let elsewhere = with(json!({ "metadata_url": format!("{}?v=2", t.idp.metadata_url()) }));
    for (what, body) in [
        ("another address", elsewhere),
        ("both certificates", {
            t.idp.rotate();
            pasted(&t)
        }),
        ("only a new certificate", {
            t.idp.replace_key();
            pasted(&t)
        }),
    ] {
        let r = save(&t.app, &admin, body).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{what}: {:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            "Only owners can add a certificate or metadata address to a connected provider.",
            "{what}"
        );
    }
    let r = save(
        &t.app,
        &admin,
        with(json!({ "name_attribute": "displayName" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "the rest is theirs: {:?}", r.body);
    let stored = with(json!({ "metadata_url": t.idp.metadata_url() }));
    let r = save(&t.app, &admin, stored).await;
    assert_eq!(r.status, StatusCode::OK, "the stored address: {:?}", r.body);
    let r = save(&t.app, &admin, pasted(&t)).await;
    assert_eq!(r.status, StatusCode::OK, "nothing new in it: {:?}", r.body);

    t.idp.replace_key();
    let r = save(&t.app, &t.owner, pasted(&t)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let again = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(
        user_signed_in(&t.app, &again).await,
        ada,
        "links stay when an owner changes the certificate"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn accounts_follow_to_a_newly_connected_provider_only_when_an_owner_connects_it() {
    let t = setup().await;
    let admin = admin(&t).await;
    let ada = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    let ada = user_signed_in(&t.app, &ada).await;

    disconnect(&t.app, &t.owner).await;
    connect(&t.app, &t.owner, &t.idp, json!({})).await;
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(user_signed_in(&t.app, &r).await, ada);

    disconnect(&t.app, &admin).await;
    connect(&t.app, &admin, &t.idp, json!({})).await;
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "link_required", "linked under the same entity id");
    let last = sso_updates(&t.app).await;
    assert_eq!(last.last().unwrap()["accounts_unlinked"], 1, "{last:?}");

    let waiting = "INSERT INTO sso_identities (org_id, user_id) VALUES ($1, $2)";
    let other = MockSamlIdp::start().await;
    for (who, follows) in [(&admin, false), (&t.owner, true)] {
        sqlx::query(waiting)
            .bind(common::uuid(&t.owner.org_id))
            .bind(common::uuid(&ada))
            .execute(&t.app.state.pg)
            .await
            .unwrap();
        disconnect(&t.app, who).await;
        connect(&t.app, who, &other, json!({})).await;
        let r = sign_in(&t.app, &other, "ada@acme.example").await;
        if follows {
            assert_eq!(user_signed_in(&t.app, &r).await, ada);
        } else {
            assert_refused(
                &r,
                "link_required",
                "an account waiting for its first sign-in",
            );
        }
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn unusable_saml_settings_are_refused() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let idp = MockSamlIdp::start().await;
    let xml = idp.metadata_xml();
    let certificate = idp.certificates().remove(0);
    let key = format!(
        "<md:KeyDescriptor use=\"signing\"><ds:KeyInfo xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"><ds:X509Data><ds:X509Certificate>{certificate}</ds:X509Certificate></ds:X509Data></ds:KeyInfo></md:KeyDescriptor>"
    );
    assert!(xml.contains(&key));
    for (saml, param, message) in [
        (
            json!({}),
            "saml.metadata_url",
            "Send `metadata_url` or `metadata_xml` for a new SAML connection.",
        ),
        (
            json!({ "metadata_url": idp.metadata_url(), "metadata_xml": xml }),
            "saml.metadata_xml",
            "Send either `metadata_url` or `metadata_xml`, not both.",
        ),
        (
            json!({ "metadata_url": "ftp://idp.example/metadata" }),
            "saml.metadata_url",
            "`metadata_url` must be an https URL.",
        ),
        (
            json!({ "metadata_url": format!("{}/missing", idp.metadata_url()) }),
            "saml.metadata_url",
            "The identity provider could not be reached.",
        ),
        (
            json!({ "metadata_xml": format!("<!DOCTYPE x [<!ENTITY e \"1\">]>{xml}") }),
            "saml.metadata_xml",
            "The identity provider's SAML metadata can't be used.",
        ),
        (
            json!({ "metadata_xml": xml.replace(&key, "") }),
            "saml.metadata_xml",
            "The identity provider's SAML metadata can't be used.",
        ),
        (
            json!({ "metadata_xml": xml.replace("HTTP-Redirect", "HTTP-Artifact") }),
            "saml.metadata_xml",
            "The identity provider's SAML metadata can't be used.",
        ),
        (
            json!({ "metadata_xml": xml, "name_id_format": "transient" }),
            "saml.name_id_format",
            "`name_id_format` is `email`, `persistent` or `unspecified`.",
        ),
    ] {
        let r = save(
            &app,
            &owner,
            json!({ "protocol": "saml", "domains": ["acme.example"], "saml": saml }),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{saml}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{saml}");
        assert_eq!(r.body["error"]["message"], message, "{saml}");
    }
    let r = save(
        &app,
        &owner,
        json!({ "protocol": "saml", "issuer": "https://idp.example", "domains": ["acme.example"], "saml": { "metadata_xml": xml } }),
    )
    .await;
    assert_eq!(r.body["error"]["param"], "protocol", "{:?}", r.body);
    let r = save(
        &app,
        &owner,
        json!({ "protocol": "ldap", "domains": ["acme.example"] }),
    )
    .await;
    assert_eq!(
        r.body["error"]["message"],
        "`protocol` is `oidc` or `saml`."
    );
    let r = app
        .get(&format!("/orgs/{}/security", owner.org_id), &owner.cookie)
        .await;
    assert_eq!(r.body["sso"], Value::Null);
    s.cleanup().await;
}

#[tokio::test]
async fn the_service_provider_metadata_names_the_acs_address() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let path = format!("/platform/v1/auth/saml/{}/metadata", owner.org_id);
    let (status, headers, body) = app
        .raw_bytes(Request::get(&path).body(Body::empty()).unwrap())
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "application/samlmetadata+xml"
    );
    let xml = String::from_utf8(body).unwrap();
    assert!(
        xml.contains(&format!("entityID=\"{ORIGIN}{path}\"")),
        "{xml}"
    );
    assert!(xml.contains(&format!(
        "Binding=\"urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST\" Location=\"{ORIGIN}/platform/v1/auth/saml/{}/acs\"",
        owner.org_id
    )));
    assert!(xml.contains("WantAssertionsSigned=\"true\""));
    let (status, _, _) = app
        .raw_bytes(
            Request::get("/platform/v1/auth/saml/nonsense/metadata")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    s.cleanup().await;
}

#[tokio::test]
async fn groups_from_the_attribute_set_the_role() {
    let t = setup().await;
    let r = t
        .app
        .call(
            Method::PUT,
            &format!("/orgs/{}/security/sso/groups", t.owner.org_id),
            Some(
                json!({ "mode": "sync", "rules": [{ "group": "kaeso-admins", "role": "admin" }] }),
            ),
            Some(&t.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    t.idp
        .set_groups("ada@acme.example", Some(&["kaeso-admins", "everyone"]));
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    let who = t.app.get("/auth/session", &r.cookie().unwrap()).await;
    assert_eq!(
        who.body["memberships"][0]["preset"], "admin",
        "{:?}",
        who.body
    );

    t.idp.set_groups("ada@acme.example", Some(&["everyone"]));
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    let who = t.app.get("/auth/session", &r.cookie().unwrap()).await;
    assert_eq!(
        who.body["memberships"][0]["preset"], "developer",
        "{:?}",
        who.body
    );
    let groups = t
        .app
        .get(&format!("/orgs/{}/groups", t.owner.org_id), &t.owner.cookie)
        .await
        .body;
    let members: Vec<(&str, &str, i64)> = groups["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["name"].as_str().unwrap(),
                g["source"].as_str().unwrap(),
                g["members"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        members,
        [("everyone", "sso", 1), ("kaeso-admins", "sso", 0)],
        "the attribute's values are groups, and the last sign-in sets who is in them"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_saml_connection_carries_require_sso_and_ends_with_its_sessions() {
    let t = setup().await;
    let security = format!("/orgs/{}/security", t.owner.org_id);
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    let ada = r.cookie().unwrap();

    let r = t
        .app
        .call(
            Method::PUT,
            &format!("{security}/require-sso"),
            Some(json!({ "enabled": true })),
            Some(&t.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["require_sso"], true);
    let methods = t
        .app
        .post(
            "/auth/methods",
            json!({ "email": "ada@acme.example" }),
            None,
        )
        .await;
    assert_eq!(methods.body["sso_required"], true, "{:?}", methods.body);
    assert_eq!(methods.body["password"], false);
    assert_eq!(
        t.app.get("/auth/session", &ada).await.body["memberships"][0]["access"],
        "ok"
    );

    let other = MockSamlIdp::start().await;
    let another = json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_url": other.metadata_url() } });
    let r = save(&t.app, &t.owner, another.clone()).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "SSO is required in this organization; stop requiring it first."
    );
    let r = t.app.get("/auth/session", &ada).await;
    assert_eq!(r.status, StatusCode::OK, "nothing changed");
    t.app
        .call(
            Method::PUT,
            &format!("{security}/require-sso"),
            Some(json!({ "enabled": false })),
            Some(&t.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r = save(&t.app, &t.owner, another).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["sso"]["issuer"], other.entity_id());
    assert_eq!(
        t.app.get("/auth/session", &ada).await.status,
        StatusCode::UNAUTHORIZED,
        "another provider ends the sessions the previous one signed in"
    );
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "answer_unverified", "the previous provider's answer");
    let r = sign_in(&t.app, &other, "ada@acme.example").await;
    assert!(
        location(&r).contains("sso_error="),
        "another identity for the same address"
    );
    t.s.cleanup().await;
}

/// Connects the owner's org over SAML for `domain`, verified by the operator's command.
async fn connect_for(app: &App, owner: &Owner, idp: &MockSamlIdp, domain: &str) {
    let r = save(
        app,
        owner,
        json!({ "protocol": "saml", "domains": [domain], "default_role": "developer", "saml": { "metadata_url": idp.metadata_url(), "email_attribute": "email" } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let verified = kaeso_server::services::sso::operator_verify_domain(&app.state, domain, None)
        .await
        .unwrap();
    assert_eq!(
        verified,
        kaeso_server::services::sso::OperatorVerify::Verified(owner.org_id.parse().unwrap()),
        "`kaeso-instance sso verify-domain` verifies a SAML org's domain"
    );
}

/// Starts a flow from an endpoint that answers `authorization_url` and sets the flow cookie.
async fn started(r: common::Resp) -> Flow {
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    Flow {
        url: r.body["authorization_url"].as_str().unwrap().to_owned(),
        binding: r.set_cookie(COOKIE).unwrap(),
    }
}

async fn add_provider_key(app: &App, org: &str, cookie: &str) -> common::Resp {
    app.post(
        &format!("/orgs/{org}/credentials"),
        json!({ "provider": "openai", "name": "Production", "secret": "sk-test-confirmed-000000000000" }),
        Some(cookie),
    )
    .await
}

#[tokio::test]
async fn an_account_links_to_saml_confirms_with_a_forced_sign_in_and_administers_the_instance() {
    use kaeso_server::services::admin_sso::{OperatorAdminSso, operator_set};
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let idp = MockSamlIdp::start().await;
    connect_for(&app, &owner, &idp, "example.com").await;

    let flow = started(
        app.post(
            "/me/sso-links",
            json!({ "org": owner.org_id, "next": "/settings/account/security" }),
            Some(&owner.cookie),
        )
        .await,
    )
    .await;
    let posted = idp.answer(&flow.url, "owner@example.com", "Owner", now(&app));
    let r = post(&app, &posted, Some(&flow.binding)).await;
    assert_eq!(location(&r), format!("{ORIGIN}/settings/account/security"));
    let linked: (String, String) =
        sqlx::query_as("SELECT issuer, subject FROM sso_identities WHERE subject IS NOT NULL")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert_eq!(linked, (idp.entity_id(), "owner@example.com".to_owned()));

    let sso = sign_in(&app, &idp, "owner@example.com")
        .await
        .cookie()
        .unwrap();
    let who = app.get("/auth/session", &sso).await;
    assert_eq!(who.body["user"]["email"], "owner@example.com");
    assert_eq!(who.body["session"]["sso_org"], owner.org_id.as_str());
    assert_eq!(
        who.body["can_administer_instance"], false,
        "no org is chosen"
    );
    assert_eq!(
        kaeso_server::services::notifications::dispatch::notifying(
            &app.state,
            operator_set(&app.state, &owner.org_id),
        )
        .await
        .unwrap(),
        OperatorAdminSso::Chosen {
            org: owner.org_id.parse().unwrap(),
            name: "Acme".into()
        },
        "`kaeso-instance sso instance-admins` takes a SAML org"
    );
    let who = app.get("/auth/session", &sso).await;
    assert_eq!(who.body["can_administer_instance"], true);
    app.get("/instance/users", &sso)
        .await
        .expect_status(StatusCode::OK);

    app.clock.advance(time::Duration::minutes(16));
    assert_eq!(
        add_provider_key(&app, &owner.org_id, &sso)
            .await
            .error_type(),
        "recent_sign_in_required"
    );
    let confirm = |cookie: String| {
        let app = &app;
        let org = owner.org_id.clone();
        async move {
            started(
                app.post(
                    "/me/sign-in-again/sso",
                    json!({ "org": org, "next": "/orgs/x/providers" }),
                    Some(&cookie),
                )
                .await,
            )
            .await
        }
    };
    idp.set_tamper(Tamper::StaleSignIn);
    let flow = confirm(sso.clone()).await;
    let posted = idp.answer(&flow.url, "owner@example.com", "Owner", now(&app));
    let r = post(&app, &posted, Some(&flow.binding)).await;
    assert!(
        location(&r).ends_with("#sso_error=cannot_confirm"),
        "an older sign-in at the provider doesn't confirm: {}",
        location(&r)
    );
    idp.set_tamper(Tamper::None);
    let flow = confirm(sso.clone()).await;
    assert!(
        MockSamlIdp::asked(&flow.url).force_authn,
        "the provider asks the person again"
    );
    let posted = idp.answer(&flow.url, "owner@example.com", "Owner", now(&app));
    let r = post(&app, &posted, Some(&flow.binding)).await;
    assert_eq!(location(&r), format!("{ORIGIN}/orgs/x/providers"));
    let confirmed = r.cookie().expect("a new session");
    let added = add_provider_key(&app, &owner.org_id, &confirmed).await;
    assert_eq!(added.status, StatusCode::CREATED, "{:?}", added.body);
    let audited: Value =
        sqlx::query_scalar("SELECT after FROM audit_events WHERE action = 'user.sign_in_confirm'")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert_eq!(audited["method"], "saml");
    s.cleanup().await;
}

#[tokio::test]
async fn switching_from_openid_connect_to_saml_ends_the_old_sessions_and_keeps_the_rules() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let oidc_idp = kaeso_testkit::oidc::MockIdp::start("kaeso", "client-secret").await;
    crate::oidc::connect_org(&app, &owner.org_id, &oidc_idp, "acme.example", None, false).await;
    sqlx::query("UPDATE organizations SET sso_default_preset = 'developer'")
        .execute(&app.state.pg)
        .await
        .unwrap();
    let alice = crate::oidc::sso_as(&app, &oidc_idp, "sub-alice", "alice@acme.example")
        .await
        .cookie()
        .unwrap();
    assert_eq!(
        app.get("/auth/session", &alice).await.status,
        StatusCode::OK
    );

    let idp = MockSamlIdp::start().await;
    let r = save(
        &app,
        &owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_url": idp.metadata_url(), "email_attribute": "email" } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["sso"]["protocol"], "saml");
    assert_eq!(
        r.body["sso"]["domains"][0]["verified"], true,
        "the domain stays verified"
    );
    assert_eq!(
        app.get("/auth/session", &alice).await.status,
        StatusCode::UNAUTHORIZED,
        "the previous provider no longer vouches for its sessions"
    );
    let audited: Value = sqlx::query_scalar(
        "SELECT after FROM audit_events WHERE action = 'security.sso_update' ORDER BY at DESC, id DESC LIMIT 1",
    )
    .fetch_one(&app.state.pg)
    .await
    .unwrap();
    assert_eq!(audited["protocol"], "saml");
    assert_eq!(audited["saml"]["metadata_url"], idp.metadata_url());

    let r = sign_in(&app, &idp, "bob@acme.example").await;
    let bob = r.cookie().expect("a new person joins through SAML");
    let who = app.get("/auth/session", &bob).await;
    assert_eq!(who.body["memberships"][0]["preset"], "developer");
    let r = sign_in(&app, &idp, "alice@acme.example").await;
    assert_refused(
        &r,
        "link_required",
        "an account linked to the previous provider links again, as with a new issuer",
    );

    let r = save(
        &app,
        &owner,
        json!({ "protocol": "oidc", "issuer": oidc_idp.issuer(), "client_id": "kaeso", "client_secret": "client-secret", "domains": ["acme.example"], "saml": { "idp_initiated": true } }),
    )
    .await;
    assert_eq!(r.body["error"]["param"], "saml", "{:?}", r.body);
    let r = save(
        &app,
        &owner,
        json!({ "protocol": "oidc", "issuer": oidc_idp.issuer(), "client_id": "kaeso", "client_secret": "client-secret", "domains": ["acme.example"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["sso"]["saml"], Value::Null);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM org_saml")
        .fetch_one(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(left, 0, "switching back drops the SAML settings");
    assert_eq!(
        app.get("/auth/session", &bob).await.status,
        StatusCode::UNAUTHORIZED
    );
    s.cleanup().await;
}

#[tokio::test]
async fn an_account_scim_provisioned_binds_at_its_first_saml_sign_in() {
    let t = setup().await;
    let r = t
        .app
        .post(
            &format!("/orgs/{}/scim/token", t.owner.org_id),
            json!({}),
            Some(&t.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let token = r.body["token"].as_str().unwrap().to_owned();
    let scim = |method: Method, path: String, body: Option<Value>| {
        let app = &t.app;
        let org = t.owner.org_id.clone();
        let token = token.clone();
        async move {
            let mut req = Request::builder()
                .method(method)
                .uri(format!("/platform/v1/orgs/{org}/scim/v2{path}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"));
            if body.is_some() {
                req = req.header(header::CONTENT_TYPE, "application/scim+json");
            }
            let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
            app.raw(req.body(body).unwrap()).await
        }
    };
    let r = scim(
        Method::POST,
        "/Users".into(),
        Some(json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
            "userName": "carol@acme.example",
            "emails": [{ "primary": true, "value": "carol@acme.example" }],
            "displayName": "Carol",
            "active": true
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["id"].as_str().unwrap().to_owned();

    let r = sign_in(&t.app, &t.idp, "carol@acme.example").await;
    let carol = r.cookie().expect("the provisioned account signs in");
    let who = t.app.get("/auth/session", &carol).await;
    assert_eq!(who.body["user"]["id"], id.as_str());
    let bound: String = sqlx::query_scalar(
        "SELECT subject FROM sso_identities WHERE user_id = (SELECT id FROM users WHERE email = 'carol@acme.example')",
    )
    .fetch_one(&t.app.state.pg)
    .await
    .unwrap();
    assert_eq!(bound, "carol@acme.example");

    let r = scim(
        Method::PATCH,
        format!("/Users/{id}"),
        Some(json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "replace", "value": { "active": false } }]
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        t.app.get("/auth/session", &carol).await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = sign_in(&t.app, &t.idp, "carol@acme.example").await;
    assert_refused(
        &r,
        "no_access",
        "a deprovisioned member doesn't get back in",
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_temporary_name_id_signs_nobody_in() {
    let t = setup().await;
    t.idp
        .set_name_id(Some((kaeso_testkit::saml::TRANSIENT_FORMAT, "_5a1f0c9e")));
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(&r, "answer_unverified", "a transient name id");
    t.idp
        .set_name_id(Some((kaeso_testkit::saml::PERSISTENT_FORMAT, "00u-ada")));
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert!(r.cookie().is_some(), "{}", location(&r));
    let subject: String =
        sqlx::query_scalar("SELECT subject FROM sso_identities WHERE subject IS NOT NULL")
            .fetch_one(&t.app.state.pg)
            .await
            .unwrap();
    assert_eq!(subject, "00u-ada", "the persistent id links the account");
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_answer_posted_from_another_site_never_replaces_another_accounts_session() {
    let t = setup().await;
    let r = save(
        &t.app,
        &t.owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "idp_initiated": true } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let acs = format!("{ORIGIN}/platform/v1/auth/saml/{}/acs", t.owner.org_id);
    let audience = format!("{ORIGIN}/platform/v1/auth/saml/{}/metadata", t.owner.org_id);
    let posted = t.idp.unsolicited(
        &acs,
        &audience,
        "mallory@acme.example",
        "Mallory",
        now(&t.app),
    );

    let handed = post_only(&t.app, &posted, None).await;
    assert_eq!(handed.status, StatusCode::SEE_OTHER);
    assert!(
        handed.cookie().is_none(),
        "the cross-site POST sets no session"
    );
    let finish = finish_of(&handed).expect("a hand-over to the same-site finish");
    assert!(
        !location(&handed).contains('?'),
        "the one-time token stays out of the address"
    );
    let binding = handed.set_cookie(COOKIE).unwrap();

    let elsewhere = follow(&t.app, &finish, None, None).await;
    assert_refused(
        &elsewhere,
        "expired",
        "the hand-over works only in the browser that posted",
    );
    let r = follow(&t.app, &finish, Some(&binding), Some(&t.owner.cookie)).await;
    assert_refused(&r, "signed_in_as_other", "the browser's own session stays");
    let who = t.app.get("/auth/session", &t.owner.cookie).await;
    assert_eq!(who.body["user"]["email"], "owner@example.com");
    let r = follow(&t.app, &finish, Some(&binding), None).await;
    assert_refused(&r, "expired", "a hand-over is taken once");
    let mallory: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE email = 'mallory@acme.example'")
            .fetch_one(&t.app.state.pg)
            .await
            .unwrap();
    assert_eq!(mallory, 0, "nobody was created");
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_certificate_removed_while_an_answer_is_in_flight_signs_nobody_in() {
    let t = setup().await;
    t.idp.rotate();
    let paste = json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_xml": t.idp.metadata_xml() } });
    let r = save(&t.app, &t.owner, paste).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let flow = start(&t.app, "ada@acme.example").await;
    let posted = t
        .idp
        .answer(&flow.url, "ada@acme.example", "Ada", now(&t.app));
    let handed = post_only(&t.app, &posted, Some(&flow.binding)).await;
    let finish = finish_of(&handed).expect("verified with the new certificate");
    let binding = handed.set_cookie(COOKIE).unwrap();

    let only_old =
        t.idp
            .metadata_xml()
            .replacen(&t.idp.certificates()[1], &t.idp.certificates()[0], 1);
    let r = save(
        &t.app,
        &t.owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_xml": only_old } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body["sso"]["saml"]["certificates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let r = follow(&t.app, &finish, Some(&binding), None).await;
    assert_refused(&r, "expired", "the certificate that verified it is gone");
    t.s.cleanup().await;
}

/// Waits until a request blocks on a row lock `held` has, then commits `held` and lets it go on.
async fn once_it_waits(
    app: &App,
    held: sqlx::Transaction<'static, sqlx::Postgres>,
    request: impl std::future::Future<Output = common::Resp>,
) -> common::Resp {
    tokio::pin!(request);
    let waiting = async {
        loop {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
            if waiting > 0 {
                return;
            }
            tokio::task::yield_now().await;
        }
    };
    let early = tokio::select! {
        r = &mut request => Some(r.body),
        () = waiting => None,
    };
    assert!(
        early.is_none(),
        "the save did not wait for the refresh: {early:?}"
    );
    held.commit().await.unwrap();
    request.await
}

// The metadata refresh can commit between a save's first read and its write. A save that keeps
// the stored metadata must keep the refreshed sign-in address and certificates, not its copy.
#[tokio::test]
async fn a_save_that_keeps_the_metadata_keeps_a_refresh_committed_meanwhile() {
    let t = setup().await;
    let org = common::uuid(&t.owner.org_id);
    let moved = format!("{}/moved", t.idp.sso_url());
    // A refresh in flight: it holds the connection row, as the job does, and has written.
    let mut refresh = t.app.state.pg.begin().await.unwrap();
    oidc::lock_pointer(&mut *refresh, org)
        .await
        .unwrap()
        .unwrap();
    let locked = saml_settings::lock(&mut *refresh, org)
        .await
        .unwrap()
        .unwrap();
    saml_settings::record_read(
        &mut *refresh,
        org,
        &moved,
        &locked.certificates,
        t.app.clock.now(),
    )
    .await
    .unwrap();

    let saving = save(
        &t.app,
        &t.owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "name_attribute": "cn" } }),
    );
    let r = once_it_waits(&t.app, refresh, saving).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["sso"]["saml"]["sso_url"], moved.as_str());
    assert_eq!(r.body["sso"]["saml"]["name_attribute"], "cn");
    let stored = saml_settings::get(&t.app.state.pg, org)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.sso_url, moved, "the refresh isn't undone");
    assert_eq!(stored.name_attribute.as_deref(), Some("cn"));
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_saml_connection_holds_no_secret_for_the_master_key() {
    use kaeso_server::services::master_key;
    let t = setup().await;
    let usage = master_key::usage(&t.app.state.pg).await.unwrap();
    assert!(!usage.contains_key(""), "{usage:?}");
    master_key::check(&t.app.state.pg, &t.app.state.keyring)
        .await
        .unwrap();
    master_key::rewrap(&t.app.state.pg, &t.app.state.keyring)
        .await
        .unwrap();
    let view = t
        .app
        .get(
            &format!("/orgs/{}/security", t.owner.org_id),
            &t.owner.cookie,
        )
        .await;
    assert_eq!(
        view.body["sso"]["redirect_url"], view.body["saml_acs_url"],
        "the address to register at the provider is the ACS URL"
    );
    t.s.cleanup().await;
}

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{App, ORIGIN, Owner};
use kaeso_core::clock::Clock;
use kaeso_store::pg::oidc;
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
    let path = posted.acs_url.strip_prefix(ORIGIN).unwrap();
    let mut req =
        Request::post(path).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(b) = binding {
        req = req.header(header::COOKIE, format!("{COOKIE}={b}"));
    }
    app.raw(req.body(Body::from(posted.form())).unwrap()).await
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
    for signed in [Signed::Assertion, Signed::Response] {
        t.idp.set_signed(signed);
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
        assert_refused(&r, "answer_unverified", &format!("wrapped, {signed:?}"));
    }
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

#[tokio::test]
async fn two_certificates_are_accepted_while_the_provider_changes_its_certificate() {
    let t = setup().await;
    let old = t.idp.certificates();
    t.idp.rotate();
    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_refused(
        &r,
        "answer_unverified",
        "the new certificate isn't stored yet",
    );

    let r = save(
        &t.app,
        &t.owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_xml": t.idp.metadata_xml() } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let listed = r.body["sso"]["saml"]["certificates"].as_array().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(r.body["sso"]["saml"]["metadata_url"], Value::Null);
    assert_eq!(t.idp.certificates().first(), old.first());

    let r = sign_in(&t.app, &t.idp, "ada@acme.example").await;
    assert_eq!(
        location(&r),
        format!("{ORIGIN}/"),
        "signed with the new one"
    );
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
    let r = save(
        &t.app,
        &t.owner,
        json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": { "metadata_url": other.metadata_url() } }),
    )
    .await;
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

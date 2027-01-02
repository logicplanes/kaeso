#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use kaeso_testkit::oidc::{Fault, MockIdp};
use kaeso_testkit::saml::{MockSamlIdp, Posted, Tamper};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

use crate::common::{self, App, ORIGIN, Owner};
use crate::oidc::connect_org;

const FIRST: &str = "first@acme.example";
const SECOND: &str = "second@acme.example";
const SESSION: &str = "__Host-kaeso_session";
const SIGNED_OUT: &str = "__Host-kaeso_signed_out";

/// One browser: keeps the cookies Kaeso sets, and sends on a post from another site only those
/// marked `SameSite=None`.
struct Browser<'a> {
    app: &'a App,
    cookies: BTreeMap<String, (String, bool)>,
}

impl<'a> Browser<'a> {
    fn new(app: &'a App) -> Browser<'a> {
        Browser {
            app,
            cookies: BTreeMap::new(),
        }
    }

    async fn send(&mut self, mut req: Request<Body>, from_another_site: bool) -> common::Resp {
        let sent: Vec<String> = self
            .cookies
            .iter()
            .filter(|(_, (_, cross_site))| *cross_site || !from_another_site)
            .map(|(name, (value, _))| format!("{name}={value}"))
            .collect();
        if !sent.is_empty() {
            req.headers_mut()
                .insert(header::COOKIE, sent.join("; ").parse().unwrap());
        }
        let r = self.app.raw(req).await;
        for set in r.headers.get_all(header::SET_COOKIE) {
            let set = set.to_str().unwrap();
            let (name, rest) = set.split_once('=').unwrap();
            let (value, attributes) = rest.split_once(';').unwrap();
            if attributes.contains("Max-Age=0") {
                self.cookies.remove(name);
            } else {
                let cross_site = attributes.contains("SameSite=None");
                self.cookies
                    .insert(name.to_owned(), (value.to_owned(), cross_site));
            }
        }
        r
    }

    async fn call(&mut self, method: Method, path: &str, body: Option<Value>) -> common::Resp {
        let req = Request::builder()
            .method(method)
            .uri(format!("/platform/v1{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        self.send(req, false).await
    }

    /// Starts at one of Kaeso's pages; answers with the provider's page to open.
    async fn start(&mut self, path: &str, body: Value) -> Page {
        let r = self.call(Method::POST, path, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        Page(r.body["authorization_url"].as_str().unwrap().to_owned())
    }

    /// Enters an address on the sign-in page.
    async fn enter(&mut self, email: &str) -> Page {
        self.start("/auth/oidc/start", json!({ "email": email }))
            .await
    }

    /// Links the account signed in here to the organization's provider.
    async fn link(&mut self, org: &str) -> Page {
        self.start("/me/sso-links", json!({ "org": org })).await
    }

    /// Signs in with a link from an email, without the provider.
    async fn by_email(&mut self, email: &str) {
        let seen = self.app.mail.to(email).len();
        self.app
            .post("/auth/magic-link", json!({ "email": email }), None)
            .await
            .expect_status(StatusCode::OK);
        let token = self.app.wait_for_token(email, seen).await;
        let token = json!({ "token": token });
        self.call(Method::POST, "/auth/magic-link/verify", Some(token))
            .await;
        assert_eq!(self.signed_in_as().await.as_deref(), Some(email));
    }

    async fn open(&mut self, url: &str) -> common::Resp {
        let req = Request::get(url.strip_prefix(ORIGIN).unwrap())
            .body(Body::empty())
            .unwrap();
        self.send(req, false).await
    }

    /// Comes back from the OpenID Connect provider signed in there as `email`.
    async fn back_as(&mut self, idp: &MockIdp, page: &Page, email: &str) -> common::Resp {
        let url = back_address(idp, page, email);
        self.open(&url).await
    }

    /// Posts a SAML answer from the provider's site and follows Kaeso's redirect to itself.
    async fn post(&mut self, posted: &Posted) -> common::Resp {
        let req = Request::post(posted.acs_url.strip_prefix(ORIGIN).unwrap())
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(posted.form()))
            .unwrap();
        let handed = self.send(req, true).await;
        let to = location(&handed);
        if to.ends_with("/finish") {
            self.open(&to).await
        } else {
            handed
        }
    }

    async fn sign_out(&mut self) {
        let r = self.call(Method::POST, "/auth/logout", None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
    }

    async fn signed_in_as(&mut self) -> Option<String> {
        let r = self.call(Method::GET, "/auth/session", None).await;
        r.body["user"]["email"].as_str().map(str::to_owned)
    }
}

/// The address of the identity provider's page a sign-in opens.
struct Page(String);

impl Page {
    /// Where a refused or repeated answer sends the browser, when that is the provider's page.
    fn of(r: &common::Resp, idp: &str) -> Page {
        assert_eq!(r.status, StatusCode::SEE_OTHER);
        assert!(r.cookie().is_none(), "nobody is signed in yet");
        let to = location(r);
        assert!(to.starts_with(idp), "{to}");
        Page(to)
    }

    fn param(&self, name: &str) -> Option<String> {
        url::Url::parse(&self.0)
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    }

    fn asks_to_sign_in_again(&self) -> bool {
        self.param("prompt").as_deref() == Some("login")
            && self.param("max_age").as_deref() == Some("0")
    }
}

fn location(r: &common::Resp) -> String {
    r.headers[header::LOCATION].to_str().unwrap().to_owned()
}

fn back_address(idp: &MockIdp, page: &Page, email: &str) -> String {
    let auth = idp.authorize(&page.0, email, "Someone");
    format!(
        "{}?code={}&state={}",
        auth.redirect_uri.unwrap(),
        auth.code,
        auth.state
    )
}

fn refused(r: &common::Resp, code: &str) {
    let to = location(r);
    assert!(to.ends_with(&format!("#sso_error={code}")), "{to}");
    assert!(r.cookie().is_none(), "{to}");
}

struct Setup {
    s: TestServices,
    app: App,
    owner: Owner,
}

impl Setup {
    /// A browser where the first person is signed in by email, with an account that isn't linked.
    async fn unlinked_first(&self, signed_in: Browser<'_>) -> Browser<'_> {
        let mut browser = signed_in;
        let link = format!("/me/sso-links/{}", self.owner.org_id);
        let r = browser.call(Method::DELETE, &link, None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
        let mut browser = Browser::new(&self.app);
        browser.by_email(FIRST).await;
        browser
    }

    async fn links(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM sso_identities WHERE subject IS NOT NULL")
            .fetch_one(&self.app.state.pg)
            .await
            .unwrap()
    }
}

async fn admit_everyone(app: &App) {
    sqlx::query("UPDATE organizations SET sso_default_preset = 'developer'")
        .execute(&app.state.pg)
        .await
        .unwrap();
}

async fn with_openid_connect() -> (Setup, MockIdp) {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let idp = MockIdp::start("kaeso", "client-secret").await;
    connect_org(&app, &owner.org_id, &idp, "acme.example", None, false).await;
    admit_everyone(&app).await;
    (Setup { s, app, owner }, idp)
}

async fn with_saml(extra: Value) -> (Setup, MockSamlIdp) {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let idp = MockSamlIdp::start().await;
    let mut saml = json!({ "metadata_url": idp.metadata_url(), "email_attribute": "email" });
    saml.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let r = app
        .call(
            Method::PUT,
            &format!("/orgs/{}/security/sso", owner.org_id),
            Some(json!({ "protocol": "saml", "domains": ["acme.example"], "default_role": "developer", "saml": saml })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut conn = app.state.pg.acquire().await.unwrap();
    kaeso_store::pg::oidc::mark_verified(
        &mut *conn,
        common::uuid(&owner.org_id),
        "acme.example",
        app.state.clock.now(),
    )
    .await
    .unwrap();
    (Setup { s, app, owner }, idp)
}

#[tokio::test]
async fn after_a_sign_out_the_provider_signs_the_next_person_in_itself() {
    let (t, idp) = with_openid_connect().await;
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    assert!(
        !page.asks_to_sign_in_again(),
        "without a sign-out the provider's own session is enough"
    );
    assert_eq!(page.param("login_hint").as_deref(), Some(FIRST));
    browser.back_as(&idp, &page, FIRST).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));

    browser.sign_out().await;
    assert_eq!(browser.signed_in_as().await, None);
    for _ in 0..2 {
        let page = browser.enter(SECOND).await;
        assert!(
            page.asks_to_sign_in_again(),
            "a sign-in that was only started changes nothing"
        );
        assert_eq!(page.param("login_hint").as_deref(), Some(SECOND));
    }
    let page = browser.enter(SECOND).await;
    browser.back_as(&idp, &page, SECOND).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(SECOND));
    assert!(
        !browser.cookies.contains_key(SIGNED_OUT),
        "the next sign-in may use the provider's session, which is the second person's now"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_provider_that_never_asks_again_signs_in_only_the_address_entered() {
    let (t, idp) = with_openid_connect().await;
    for reuse in [Fault::StaleAuthTime, Fault::NoAuthTime] {
        idp.set_fault(reuse);
        let mut browser = Browser::new(&t.app);
        let page = browser.enter(FIRST).await;
        browser.back_as(&idp, &page, FIRST).await;
        assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));
        browser.sign_out().await;

        let page = browser.enter(SECOND).await;
        assert!(page.asks_to_sign_in_again());
        let r = browser.back_as(&idp, &page, FIRST).await;
        refused(&r, "other_address");
        assert_eq!(browser.signed_in_as().await, None);

        let page = browser.enter(FIRST).await;
        assert!(
            page.asks_to_sign_in_again(),
            "a refused answer changes nothing"
        );
        browser.back_as(&idp, &page, FIRST).await;
        assert_eq!(
            browser.signed_in_as().await.as_deref(),
            Some(FIRST),
            "nobody is locked out at such a provider"
        );
        assert!(!browser.cookies.contains_key(SIGNED_OUT));
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_sign_in_begun_before_the_sign_out_asks_the_provider_once_more() {
    let (t, idp) = with_openid_connect().await;
    for reuse in [Fault::StaleAuthTime, Fault::NoAuthTime] {
        idp.set_fault(reuse);
        let mut browser = Browser::new(&t.app);
        let page = browser.enter(FIRST).await;
        browser.back_as(&idp, &page, FIRST).await;
        let other_tab = browser.enter(FIRST).await;
        assert!(!other_tab.asks_to_sign_in_again());
        browser.sign_out().await;

        let r = browser.back_as(&idp, &other_tab, FIRST).await;
        let again = Page::of(&r, idp.issuer());
        assert!(again.asks_to_sign_in_again());
        assert_eq!(browser.signed_in_as().await, None);
        browser.back_as(&idp, &again, FIRST).await;
        assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn without_an_address_a_reused_sign_in_counts_only_for_the_account_signed_in_here() {
    let (t, idp) = with_openid_connect().await;
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    browser.back_as(&idp, &page, FIRST).await;
    browser.sign_out().await;
    browser.by_email(FIRST).await;
    assert!(browser.cookies.contains_key(SIGNED_OUT));

    idp.set_fault(Fault::StaleAuthTime);
    let org = json!({ "org": t.owner.org_id });
    let page = browser.start("/auth/oidc/start", org.clone()).await;
    assert!(page.asks_to_sign_in_again());
    let r = browser.back_as(&idp, &page, SECOND).await;
    refused(&r, "not_asked_again");
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));

    let page = browser.start("/auth/oidc/start", org).await;
    browser.back_as(&idp, &page, FIRST).await;
    let session = browser.call(Method::GET, "/auth/session", None).await;
    assert_eq!(session.body["user"]["email"], FIRST);
    assert_eq!(session.body["session"]["sso_org"], t.owner.org_id.as_str());
    t.s.cleanup().await;
}

#[tokio::test]
async fn another_persons_session_at_the_provider_never_signs_in_for_the_address_entered() {
    let (t, idp) = with_openid_connect().await;
    for reuse in [Fault::StaleAuthTime, Fault::NoAuthTime] {
        let mut browser = Browser::new(&t.app);
        idp.set_fault(reuse.clone());
        let page = browser.enter(SECOND).await;
        assert!(!page.asks_to_sign_in_again());
        let r = browser.back_as(&idp, &page, FIRST).await;
        let again = Page::of(&r, idp.issuer());
        assert!(again.asks_to_sign_in_again());
        assert_eq!(again.param("login_hint").as_deref(), Some(SECOND));
        assert_eq!(browser.signed_in_as().await, None);

        let r = browser.back_as(&idp, &again, FIRST).await;
        refused(&r, "other_address");
        let created: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email = $1")
            .bind(FIRST)
            .fetch_one(&t.app.state.pg)
            .await
            .unwrap();
        assert_eq!(created, 0, "a refused answer creates no account");

        idp.set_fault(Fault::None);
        let page = browser.enter(SECOND).await;
        idp.set_fault(reuse);
        let r = browser.back_as(&idp, &page, FIRST).await;
        let again = Page::of(&r, idp.issuer());
        idp.set_fault(Fault::None);
        browser.back_as(&idp, &again, SECOND).await;
        assert_eq!(browser.signed_in_as().await.as_deref(), Some(SECOND));
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_alias_of_the_providers_address_signs_in_once_the_person_did_there() {
    let (t, idp) = with_openid_connect().await;
    let alias = "f.irst@acme.example";
    let mut browser = Browser::new(&t.app);
    idp.set_fault(Fault::StaleAuthTime);
    let page = browser.enter(alias).await;
    let r = browser.back_as(&idp, &page, FIRST).await;
    let again = Page::of(&r, idp.issuer());
    idp.set_fault(Fault::None);
    browser.back_as(&idp, &again, FIRST).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));

    browser.sign_out().await;
    let page = browser.enter(alias).await;
    browser.back_as(&idp, &page, FIRST).await;
    assert_eq!(
        browser.signed_in_as().await.as_deref(),
        Some(FIRST),
        "who just signed in there isn't asked a second time"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_account_signs_in_by_its_own_address_when_the_provider_sends_a_new_one() {
    let (t, idp) = with_openid_connect().await;
    let mut browser = Browser::new(&t.app);
    let answer = |page: &Page, email: &str| {
        let auth = idp.authorize_as(&page.0, "sub-first", email, "First");
        format!(
            "{}?code={}&state={}",
            auth.redirect_uri.unwrap(),
            auth.code,
            auth.state
        )
    };
    let page = browser.enter(FIRST).await;
    browser.open(&answer(&page, FIRST)).await;

    let mut other = Browser::new(&t.app);
    idp.set_fault(Fault::StaleAuthTime);
    let page = other.enter(FIRST).await;
    let r = other.open(&answer(&page, "first.new@acme.example")).await;
    assert_eq!(location(&r), format!("{ORIGIN}/"));
    assert_eq!(
        other.signed_in_as().await.as_deref(),
        Some("first.new@acme.example")
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_session_ended_from_elsewhere_counts_as_a_sign_out() {
    let (t, idp) = with_openid_connect().await;
    let signed_in = async || {
        let mut browser = Browser::new(&t.app);
        let page = browser.enter(FIRST).await;
        browser.back_as(&idp, &page, FIRST).await;
        browser
    };
    let mut noticed = signed_in().await;
    let mut unnoticed = signed_in().await;
    let mut here = signed_in().await;
    let r = here
        .call(Method::POST, "/auth/sessions/revoke-all", None)
        .await;
    assert_eq!(r.body["revoked"], 2, "{:?}", r.body);

    assert_eq!(noticed.signed_in_as().await, None);
    assert!(!noticed.cookies.contains_key(SESSION));
    for browser in [&mut noticed, &mut unnoticed] {
        let page = browser.enter(FIRST).await;
        assert!(page.asks_to_sign_in_again());
        assert!(browser.cookies.contains_key(SIGNED_OUT));
        browser.back_as(&idp, &page, FIRST).await;
        assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));
    }
    assert!(
        !here.cookies.contains_key(SIGNED_OUT),
        "this browser stays signed in"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn deleting_the_account_signs_out_and_a_password_sign_in_ends_no_providers_session() {
    let (t, idp) = with_openid_connect().await;
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    browser.back_as(&idp, &page, FIRST).await;
    let r = browser.call(Method::DELETE, "/me", None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    assert!(browser.cookies.contains_key(SIGNED_OUT));

    let r = browser
        .call(
            Method::POST,
            "/auth/password",
            Some(json!({ "email": "owner@example.com", "password": common::PASSWORD })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    browser.cookies.remove(SESSION);
    assert!(browser.enter(FIRST).await.asks_to_sign_in_again());
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_second_tab_or_the_back_button_ends_in_a_page_to_start_again_from() {
    let (t, idp) = with_openid_connect().await;
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    browser.back_as(&idp, &page, FIRST).await;
    browser.sign_out().await;

    let tab = browser.enter(SECOND).await;
    let newer_tab = browser.enter(SECOND).await;
    browser.back_as(&idp, &newer_tab, SECOND).await;
    let r = browser.back_as(&idp, &tab, FIRST).await;
    refused(&r, "expired");
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(SECOND));
    browser.sign_out().await;
    browser.cookies.clear();

    idp.set_fault(Fault::StaleAuthTime);
    let page = browser.enter(SECOND).await;
    let first_answer = back_address(&idp, &page, FIRST);
    let r = browser.open(&first_answer).await;
    Page::of(&r, idp.issuer());
    let r = browser.open(&first_answer).await;
    refused(&r, "expired");
    idp.set_fault(Fault::None);
    let page = browser.enter(SECOND).await;
    browser.back_as(&idp, &page, SECOND).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(SECOND));
    t.s.cleanup().await;
}

#[tokio::test]
async fn clocks_minutes_apart_neither_lock_out_nor_let_an_earlier_sign_in_pass() {
    let (t, idp) = with_openid_connect().await;
    for ahead in [-4, 8] {
        t.app.clock.advance(time::Duration::minutes(ahead));
        idp.set_fault(Fault::None);
        let mut browser = Browser::new(&t.app);
        let page = browser.enter(FIRST).await;
        browser.back_as(&idp, &page, FIRST).await;
        browser.sign_out().await;
        idp.set_fault(Fault::StaleAuthTime);
        let page = browser.enter(SECOND).await;
        let r = browser.back_as(&idp, &page, FIRST).await;
        refused(&r, "other_address");
        idp.set_fault(Fault::None);
        let page = browser.enter(SECOND).await;
        browser.back_as(&idp, &page, FIRST).await;
        assert_eq!(
            browser.signed_in_as().await.as_deref(),
            Some(FIRST),
            "signed in there just now, if under another address"
        );
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn linking_asks_for_a_new_sign_in_unless_the_provider_answers_for_the_accounts_address() {
    let (t, idp) = with_openid_connect().await;
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    browser.back_as(&idp, &page, FIRST).await;
    let mut browser = t.unlinked_first(browser).await;

    idp.set_fault(Fault::StaleAuthTime);
    let page = browser.link(&t.owner.org_id).await;
    assert!(page.asks_to_sign_in_again());
    let r = browser.back_as(&idp, &page, SECOND).await;
    refused(&r, "link_needs_sign_in");
    assert_eq!(t.links().await, 0);
    for (works, as_whom) in [
        (Fault::StaleAuthTime, FIRST),
        (Fault::NoAuthTime, SECOND),
        (Fault::None, SECOND),
    ] {
        idp.set_fault(works);
        let page = browser.link(&t.owner.org_id).await;
        let r = browser.back_as(&idp, &page, as_whom).await;
        assert!(!location(&r).contains("sso_error"), "{}", location(&r));
        assert_eq!(t.links().await, 1);
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_saml_provider_is_asked_to_sign_the_next_person_in_too() {
    let (t, idp) = with_saml(json!({})).await;
    let answer = |page: &Page, email: &str| {
        let now = t.app.state.clock.now().unix_timestamp();
        idp.answer(&page.0, email, "Someone", now)
    };
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    assert!(!MockSamlIdp::asked(&page.0).force_authn);
    browser.post(&answer(&page, FIRST)).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));
    browser.sign_out().await;

    let page = browser.enter(SECOND).await;
    assert!(MockSamlIdp::asked(&page.0).force_authn);
    browser.post(&answer(&page, SECOND)).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(SECOND));

    idp.set_tamper(Tamper::StaleSignIn);
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(SECOND).await;
    let r = browser.post(&answer(&page, FIRST)).await;
    let again = Page::of(&r, &idp.sso_url());
    assert!(MockSamlIdp::asked(&again.0).force_authn);
    let r = browser.post(&answer(&again, FIRST)).await;
    refused(&r, "other_address");
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_saml_provider_that_never_asks_again_signs_in_only_the_address_entered() {
    let (t, idp) = with_saml(json!({})).await;
    let answer = |page: &Page, email: &str| {
        let now = t.app.state.clock.now().unix_timestamp();
        idp.answer(&page.0, email, "Someone", now)
    };
    idp.set_tamper(Tamper::StaleSignIn);
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    browser.post(&answer(&page, FIRST)).await;
    let other_tab = browser.enter(FIRST).await;
    browser.sign_out().await;

    let page = browser.enter(SECOND).await;
    let r = browser.post(&answer(&page, FIRST)).await;
    refused(&r, "other_address");
    let page = browser.enter(FIRST).await;
    assert!(MockSamlIdp::asked(&page.0).force_authn);
    browser.post(&answer(&page, FIRST)).await;
    assert_eq!(
        browser.signed_in_as().await.as_deref(),
        Some(FIRST),
        "nobody is locked out at such a provider"
    );
    assert!(!MockSamlIdp::asked(&other_tab.0).force_authn);
    t.s.cleanup().await;
}

#[tokio::test]
async fn linking_over_saml_takes_a_reused_sign_in_only_for_the_accounts_address() {
    let (t, idp) = with_saml(json!({})).await;
    let answer = |page: &Page, email: &str| {
        let now = t.app.state.clock.now().unix_timestamp();
        idp.answer(&page.0, email, "Someone", now)
    };
    let mut browser = Browser::new(&t.app);
    let page = browser.enter(FIRST).await;
    browser.post(&answer(&page, FIRST)).await;
    let mut browser = t.unlinked_first(browser).await;

    idp.set_tamper(Tamper::StaleSignIn);
    let page = browser.link(&t.owner.org_id).await;
    assert!(MockSamlIdp::asked(&page.0).force_authn);
    let r = browser.post(&answer(&page, SECOND)).await;
    refused(&r, "link_needs_sign_in");
    assert_eq!(t.links().await, 0);
    let page = browser.link(&t.owner.org_id).await;
    let r = browser.post(&answer(&page, FIRST)).await;
    assert!(!location(&r).contains("sso_error"), "{}", location(&r));
    assert_eq!(t.links().await, 1);
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_sign_in_started_at_the_provider_is_asked_for_again_after_a_sign_out() {
    let (t, idp) = with_saml(json!({ "idp_initiated": true })).await;
    let base = format!("{ORIGIN}/platform/v1/auth/saml/{}", t.owner.org_id);
    let now = || t.app.state.clock.now().unix_timestamp();
    let launched = || {
        idp.unsolicited(
            &format!("{base}/acs"),
            &format!("{base}/metadata"),
            FIRST,
            "First",
            now(),
        )
    };
    let answer = |page: &Page| idp.answer(&page.0, FIRST, "First", now());
    idp.set_tamper(Tamper::StaleSignIn);
    let mut browser = Browser::new(&t.app);
    browser.post(&launched()).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));
    browser.sign_out().await;

    let r = browser.post(&launched()).await;
    let again = Page::of(&r, &idp.sso_url());
    assert!(MockSamlIdp::asked(&again.0).force_authn);
    assert_eq!(browser.signed_in_as().await, None);
    let r = browser.post(&answer(&again)).await;
    refused(&r, "not_asked_again");
    let page = browser.enter(FIRST).await;
    browser.post(&answer(&page)).await;
    assert_eq!(
        browser.signed_in_as().await.as_deref(),
        Some(FIRST),
        "the address entered on Kaeso's page is the way in"
    );
    browser.sign_out().await;

    let r = browser.post(&launched()).await;
    let again = Page::of(&r, &idp.sso_url());
    idp.set_tamper(Tamper::None);
    browser.post(&answer(&again)).await;
    assert_eq!(browser.signed_in_as().await.as_deref(), Some(FIRST));
    browser.sign_out().await;

    idp.set_tamper(Tamper::StaleSignIn);
    browser.by_email(FIRST).await;
    let r = browser.post(&launched()).await;
    let again = Page::of(&r, &idp.sso_url());
    browser.post(&answer(&again)).await;
    let session = browser.call(Method::GET, "/auth/session", None).await;
    assert_eq!(
        session.body["session"]["sso_org"],
        t.owner.org_id.as_str(),
        "whoever is signed in here needn't enter an address"
    );
    t.s.cleanup().await;
}

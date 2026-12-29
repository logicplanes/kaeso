#![allow(
    dead_code,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

pub mod clients;
pub mod copy;
pub mod flaky_postgres;
pub mod flaky_valkey;
pub mod kpmr;
pub mod statements;
pub mod v1;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use kaeso_core::clock::{ManualClock, SharedClock};
use kaeso_mail::MemorySink;
use kaeso_server::config::{self, Config, MapSource};
use kaeso_server::serve::Overrides;
use kaeso_server::services::dns::StaticRecords;
use kaeso_server::state::AppState;
use kaeso_testkit::services::TestServices;
use secrecy::ExposeSecret;
use serde_json::{Value, json};
use tower::ServiceExt;

pub const ORIGIN: &str = "https://kaeso.test";
pub const PASSWORD: &str = "correct horse battery";

/// A pool as an install has it: for tests that race requests against each other, which one
/// connection would put in line, that keep a connection busy on purpose, or that show what the
/// pool does when PostgreSQL goes away.
pub const RACING: (&str, &str) = ("KAESO_POSTGRES_POOL_SIZE", "10");

pub fn config(s: &TestServices, extra: &[(&str, &str)]) -> Config {
    config_result(s, extra).unwrap()
}

pub fn config_result(
    s: &TestServices,
    extra: &[(&str, &str)],
) -> Result<Config, kaeso_server::config::ConfigError> {
    let mut source = MapSource::new()
        .set("KAESO_PUBLIC_URL", ORIGIN)
        .set("KAESO_POSTGRES_URL", s.pg_url.expose_secret())
        // One connection, so whatever asks for a second while it holds one waits for itself and
        // fails here instead of on an install whose pool is busy.
        .set("KAESO_POSTGRES_POOL_SIZE", "1")
        .set("KAESO_CLICKHOUSE_URL", s.clickhouse_url.expose_secret())
        .set("KAESO_CLICKHOUSE_DATABASE", s.clickhouse_database.clone())
        .set("KAESO_VALKEY_URL", s.valkey_url.expose_secret())
        .set("KAESO_VALKEY_KEY_PREFIX", s.valkey_prefix.clone())
        .set(
            "KAESO_MASTER_KEYS",
            "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=",
        )
        .set("KAESO_MAIL_TRANSPORT", "log")
        .set("KAESO_KPMR_SYNC", "false")
        .set("KAESO_KPMR_PUBLIC_KEYS", kpmr::PUBLIC_KEYS.as_str())
        .set("KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS", "true")
        .set("KAESO_UPDATES_CHECK", "false")
        .set("KAESO_USAGE_REPORT", "off")
        .set("KAESO_USAGE_SPOOL_DIR", "off")
        .set("KAESO_UPDATES_RELEASES_URL", "http://127.0.0.1:9/releases")
        .set("KAESO_EXCHANGE_RATES_URL", "http://127.0.0.1:9/ecb/");
    for (k, v) in extra {
        source = source.set(k, *v);
    }
    config::load(&source)
}

pub async fn state(s: &TestServices) -> AppState {
    state_with(s, &[]).await
}

pub async fn state_with(s: &TestServices, extra: &[(&str, &str)]) -> AppState {
    let overrides = Overrides {
        kpmr: Some(kpmr::snapshot()),
        ..Overrides::default()
    };
    kaeso_server::serve::prepare_with(config(s, extra), overrides)
        .await
        .unwrap()
}

pub fn manual_clock() -> (ManualClock, SharedClock) {
    let clock = ManualClock::new(
        time::OffsetDateTime::now_utc()
            .replace_nanosecond(0)
            .unwrap(),
    );
    (clock.clone(), Arc::new(clock))
}

/// As once KPMR has answered at the gateway's `now` and said that it is `at`.
pub fn kpmr_says(state: &AppState, at: time::OffsetDateTime) {
    let date = at
        .format(&time::format_description::well_known::Rfc2822)
        .unwrap();
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("date", date.parse().unwrap());
    let now = state.clock.now();
    state.server_clock.heard("kpmr.example.com", now, &headers);
}

pub async fn eventually<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    while !check().await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what} did not happen within 10 seconds"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

pub async fn until_a_lock_is_awaited(pool: &sqlx::PgPool) {
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting > 0 {
            return;
        }
        tokio::task::yield_now().await;
    }
}

/// Waits until `request` blocks on a lock `held` has, then commits `held` and lets it go on.
pub async fn once_it_waits(
    s: &TestServices,
    held: sqlx::Transaction<'static, sqlx::Postgres>,
    request: impl std::future::Future<Output = Resp>,
) -> Resp {
    tokio::pin!(request);
    let early = tokio::select! {
        r = &mut request => Some((r.status, r.body)),
        () = until_a_lock_is_awaited(&s.pg) => None,
    };
    assert!(
        early.is_none(),
        "the request did not wait for the change under way: {early:?}"
    );
    held.commit().await.unwrap();
    request.await
}

/// Starts `removal` while another change holds the person's account, and checks that it waits there
/// before it takes their membership: the other change takes the two in that order as well.
pub async fn waits_for_the_account_first(
    s: &TestServices,
    person: &str,
    removal: impl std::future::Future<Output = Resp>,
) -> Resp {
    let mut held = s.pg.begin().await.unwrap();
    let user = uuid(person);
    kaeso_store::pg::users::hold(&mut held, user)
        .await
        .unwrap()
        .unwrap();
    tokio::pin!(removal);
    let early = tokio::select! {
        r = &mut removal => Some((r.status, r.body)),
        () = until_a_lock_is_awaited(&s.pg) => None,
    };
    assert!(
        early.is_none(),
        "the removal did not wait for the account: {early:?}"
    );
    let membership =
        sqlx::query("SELECT 1 FROM org_memberships WHERE user_id = $1 FOR UPDATE NOWAIT")
            .bind(user)
            .fetch_one(&mut *held)
            .await;
    assert!(
        membership.is_ok(),
        "the removal took the membership before the account: {membership:?}"
    );
    held.commit().await.unwrap();
    removal.await
}

pub struct App {
    pub state: AppState,
    pub router: Router,
    pub mail: MemorySink,
    pub clock: ManualClock,
    pub dns: StaticRecords,
    pub accounts: Option<kaeso_server::services::provider_accounts::Endpoints>,
}

#[derive(Debug)]
pub struct Resp {
    pub status: StatusCode,
    pub body: Value,
    pub headers: HeaderMap,
}

impl Resp {
    pub fn cookie(&self) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|c| c.strip_prefix("__Host-kaeso_session="))
            .and_then(|rest| rest.split(';').next())
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    }

    pub fn set_cookie(&self, name: &str) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|c| {
                c.strip_prefix(&format!("{name}="))
                    .map(|rest| rest.split(';').next().unwrap_or("").to_owned())
            })
    }

    #[track_caller]
    pub fn expect_status(self, status: StatusCode) -> Resp {
        assert_eq!(self.status, status, "{:?}", self.body);
        self
    }

    pub fn error_type(&self) -> &str {
        self.body["error"]["type"].as_str().unwrap_or("")
    }
}

impl App {
    pub async fn start(s: &TestServices) -> App {
        App::start_with(s, &[]).await
    }

    pub async fn start_with(s: &TestServices, extra: &[(&str, &str)]) -> App {
        App::start_hooked(s, extra, None, None).await
    }

    pub async fn start_signing_in(
        s: &TestServices,
        oauth: &kaeso_testkit::oauth::MockOAuth,
    ) -> App {
        App::start_full(s, &[], None, None, Some(accounts_at(oauth.base_url()))).await
    }

    pub async fn start_with_grok(s: &TestServices, grok: &kaeso_testkit::grok::MockGrok) -> App {
        App::start_full(s, &[], None, None, Some(accounts_at(grok.base_url()))).await
    }

    pub async fn start_hooked(
        s: &TestServices,
        extra: &[(&str, &str)],
        limits: Option<Arc<dyn kaeso_server::model_api::hooks::Limits>>,
        sink: Option<Arc<dyn kaeso_server::model_api::hooks::Sink>>,
    ) -> App {
        App::start_full(s, extra, limits, sink, None).await
    }

    pub async fn start_full(
        s: &TestServices,
        extra: &[(&str, &str)],
        limits: Option<Arc<dyn kaeso_server::model_api::hooks::Limits>>,
        sink: Option<Arc<dyn kaeso_server::model_api::hooks::Sink>>,
        accounts: Option<kaeso_server::services::provider_accounts::Endpoints>,
    ) -> App {
        let (clock, shared) = manual_clock();
        let mail = MemorySink::new();
        let dns = StaticRecords::default();
        let state = kaeso_server::serve::prepare_with(
            config(s, extra),
            Overrides {
                clock: Some(shared),
                mail: Some(kaeso_mail::Transport::Memory(mail.clone())),
                limits,
                sink,
                dns: Some(Arc::new(dns.clone())),
                accounts: accounts.clone(),
                kpmr: Some(kpmr::snapshot()),
            },
        )
        .await
        .unwrap();
        let valkey_reachable = !extra.iter().any(|(k, _)| *k == "KAESO_VALKEY_URL");
        App::from_state(state, mail, clock, dns, accounts, valkey_reachable).await
    }

    /// An install as the installer makes it, with `KAESO_MAIL_TRANSPORT=log`: no email leaves it.
    pub async fn start_without_mail(s: &TestServices) -> App {
        let (clock, shared) = manual_clock();
        let dns = StaticRecords::default();
        let state = kaeso_server::serve::prepare_with(
            config(s, &[]),
            Overrides {
                clock: Some(shared),
                dns: Some(Arc::new(dns.clone())),
                kpmr: Some(kpmr::snapshot()),
                ..Overrides::default()
            },
        )
        .await
        .unwrap();
        App::from_state(state, MemorySink::new(), clock, dns, None, true).await
    }

    pub async fn second_instance(&self, s: &TestServices) -> App {
        self.second_instance_with(s, &[]).await
    }

    pub async fn second_instance_with(&self, s: &TestServices, extra: &[(&str, &str)]) -> App {
        let state = kaeso_server::serve::prepare_with(
            config(s, extra),
            Overrides {
                clock: Some(Arc::new(self.clock.clone())),
                mail: Some(kaeso_mail::Transport::Memory(self.mail.clone())),
                dns: Some(Arc::new(self.dns.clone())),
                accounts: self.accounts.clone(),
                kpmr: Some(kpmr::snapshot()),
                ..Overrides::default()
            },
        )
        .await
        .unwrap();
        App::from_state(
            state,
            self.mail.clone(),
            self.clock.clone(),
            self.dns.clone(),
            self.accounts.clone(),
            true,
        )
        .await
    }

    pub async fn from_state(
        state: AppState,
        mail: MemorySink,
        clock: ManualClock,
        dns: StaticRecords,
        accounts: Option<kaeso_server::services::provider_accounts::Endpoints>,
        valkey_reachable: bool,
    ) -> App {
        kaeso_server::services::kpmr::spawn_reloader(&state);
        kaeso_server::setup::announce(&state).await;
        let router = kaeso_server::app::router(state.clone());
        if valkey_reachable {
            eventually("the cache invalidation subscription", || {
                let subscribed = state.caches.is_subscribed();
                async move { subscribed }
            })
            .await;
        }
        App {
            state,
            router,
            mail,
            clock,
            dns,
            accounts,
        }
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        cookie: Option<&str>,
    ) -> Resp {
        self.call_with(method, path, body, cookie, Some(ORIGIN))
            .await
    }

    pub async fn call_with(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> Resp {
        let mut req = Request::builder()
            .method(method)
            .uri(format!("/platform/v1{path}"));
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, format!("__Host-kaeso_session={c}"));
        }
        if let Some(o) = origin {
            req = req.header(header::ORIGIN, o);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&b).unwrap()))
                .unwrap(),
            None => req.body(Body::empty()).unwrap(),
        };
        self.raw(req).await
    }

    pub async fn raw(&self, req: Request<Body>) -> Resp {
        let (status, headers, bytes) = self.raw_bytes(req).await;
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status,
            body,
            headers,
        }
    }

    pub async fn raw_bytes(&self, req: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let path = req.uri().path().to_owned();
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = axum::body::to_bytes(res.into_body(), 16 << 20)
            .await
            .unwrap()
            .to_vec();
        if path.starts_with("/platform/")
            && let Ok(body) = serde_json::from_slice::<Value>(&bytes)
        {
            for message in [&body["error"]["message"], &body["message"]] {
                if let Some(m) = message.as_str()
                    && let Some(problem) = copy::sent_problem(m)
                {
                    panic!("{path}: message breaks the copy rule ({problem}): {m}");
                }
            }
        }
        (status, headers, bytes)
    }

    pub async fn with_key(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        key: &str,
    ) -> Resp {
        let req = Request::builder()
            .method(method)
            .uri(format!("/platform/v1{path}"))
            .header(header::AUTHORIZATION, format!("Bearer {key}"));
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&b).unwrap()))
                .unwrap(),
            None => req.body(Body::empty()).unwrap(),
        };
        self.raw(req).await
    }

    pub async fn get(&self, path: &str, cookie: &str) -> Resp {
        self.call(Method::GET, path, None, Some(cookie)).await
    }

    pub async fn post(&self, path: &str, body: Value, cookie: Option<&str>) -> Resp {
        self.call(Method::POST, path, Some(body), cookie).await
    }

    pub async fn setup(&self) -> Owner {
        let owner = self.setup_without_projects().await;
        self.post(
            &format!("/orgs/{}/projects", owner.org_id),
            json!({ "name": "Checkout" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
        owner
    }

    pub async fn setup_without_projects(&self) -> Owner {
        let url = kaeso_server::setup::issue_link(&self.state)
            .await
            .unwrap()
            .unwrap();
        let token = url.split("#token=").nth(1).unwrap();
        let mut body = json!({
            "token": token,
            "email": "owner@example.com",
            "name": "Owner",
            "org_name": "Acme",
        });
        if self.state.config.auth.password {
            body["password"] = json!(PASSWORD);
        }
        let r = self.post("/auth/setup", body, None).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let cookie = r.cookie().unwrap();
        let who = self.get("/auth/session", &cookie).await;
        Owner {
            cookie,
            user_id: r.body["user"]["id"].as_str().unwrap().to_owned(),
            org_id: who.body["memberships"][0]["org_id"]
                .as_str()
                .unwrap()
                .to_owned(),
        }
    }

    /// The token of the newest link that asks the person to act, such as a reset or an
    /// invitation. Notices sent in the background carry an unsubscribe link with a token too, and
    /// may arrive after the email a test waits for.
    pub fn last_token(&self, to: &str) -> String {
        self.mail
            .to(to)
            .iter()
            .rev()
            .find_map(|m| action_token(&m.text))
            .expect("an email with a link that carries a token")
    }

    /// Waits for an email to `to` beyond the first `seen` with a link that asks the person to
    /// act, and returns its token.
    pub async fn wait_for_token(&self, to: &str, seen: usize) -> String {
        for _ in 0..200 {
            if let Some(token) = self
                .mail
                .to(to)
                .iter()
                .skip(seen)
                .rev()
                .find_map(|m| action_token(&m.text))
            {
                return token;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("no email to {to} with a link that carries a token");
    }

    pub async fn wait_for_mail(&self, to: &str, n: usize) {
        for _ in 0..200 {
            if self.mail.to(to).len() >= n {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!(
            "expected {n} emails to {to}, got {}",
            self.mail.to(to).len()
        );
    }
}

fn action_token(text: &str) -> Option<String> {
    text.match_indices("#token=")
        .find(|(at, _)| !text[..*at].ends_with("unsubscribe"))
        .and_then(|(at, link)| text[at + link.len()..].split_whitespace().next())
        .map(str::to_owned)
}

pub struct Owner {
    pub cookie: String,
    pub user_id: String,
    pub org_id: String,
}

pub fn uuid(public: &str) -> uuid::Uuid {
    let raw = public.split_once('_').unwrap().1;
    uuid::Uuid::from_u128(kaeso_core::id::decode_base32(raw).unwrap())
}

fn base32_decode(s: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = ALPHABET.iter().position(|a| *a == c).unwrap() as u32;
        buffer = (buffer << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

pub fn totp_code(secret: &str, app: &App) -> String {
    use kaeso_core::clock::Clock;
    let now = app.clock.now().unix_timestamp() as u64;
    let secret = kaeso_crypto::SecretBox::new(Box::new(base32_decode(secret)));
    kaeso_crypto::totp::code_at(&secret, now).unwrap()
}

pub async fn join(app: &App, owner: &Owner, invite: Value, name: &str) -> (String, String) {
    let email = kaeso_core::email::normalize(invite["email"].as_str().unwrap()).unwrap();
    let before = app.mail.to(&email).len();
    app.post(
        &format!("/orgs/{}/invites", owner.org_id),
        invite,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    app.wait_for_mail(&email, before + 1).await;
    let accepted = app
        .post(
            "/auth/invites/accept",
            json!({ "token": app.last_token(&email), "name": name, "password": PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    (
        accepted.cookie().unwrap(),
        accepted.body["user"]["id"].as_str().unwrap().to_owned(),
    )
}

pub async fn first_project(app: &App, owner: &Owner) -> String {
    let r = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    r.body["data"][0]["id"].as_str().unwrap().to_owned()
}

pub async fn create_project(app: &App, org: &str, cookie: &str, name: &str) -> String {
    app.post(
        &format!("/orgs/{org}/projects"),
        json!({ "name": name }),
        Some(cookie),
    )
    .await
    .expect_status(StatusCode::CREATED)
    .body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub async fn join_first_project(
    app: &App,
    owner: &Owner,
    mut invite: Value,
    name: &str,
) -> (String, String) {
    let project = first_project(app, owner).await;
    let role = match invite["role"].as_str().or(invite["preset"].as_str()) {
        Some("owner" | "admin") => "admin",
        Some("developer") => "developer",
        _ => "viewer",
    };
    let roles = invite["project_roles"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !roles.iter().any(|r| r["project_id"] == project.as_str()) {
        let mut roles = roles;
        roles.push(json!({ "project_id": project, "role": role }));
        invite["project_roles"] = Value::Array(roles);
    }
    join(app, owner, invite, name).await
}

pub async fn manage_domain(app: &App, org: &str, domain: &str) {
    sqlx::query(
        "INSERT INTO org_oidc (org_id, issuer, client_id, secret_ciphertext, secret_nonce, \
         wrapped_key, key_id, verification_token) \
         VALUES ($1, 'https://idp.example', 'kaeso', '', '', '', 'none', 'token') \
         ON CONFLICT (org_id) DO NOTHING",
    )
    .bind(uuid(org))
    .execute(&app.state.pg)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO org_oidc_domains (org_id, domain, verified_at) VALUES ($1, $2, now())",
    )
    .bind(uuid(org))
    .bind(domain)
    .execute(&app.state.pg)
    .await
    .unwrap();
}

pub fn accounts_at(base: &str) -> kaeso_server::services::provider_accounts::Endpoints {
    let hosts = kaeso_server::services::provider_accounts::Hosts {
        auth: base.to_owned(),
        api: base.to_owned(),
    };
    kaeso_server::services::provider_accounts::Endpoints {
        chatgpt: hosts.clone(),
        grok: hosts,
        google_token: kaeso_core::google::TOKEN_URI.to_owned(),
        azure_login: kaeso_core::azure::LOGIN.to_owned(),
        entra: kaeso_server::auth::entra::clouds(),
    }
}

pub async fn begin_sign_in(app: &App, owner: &Owner, name: &str) -> (String, String) {
    let r = app
        .post(
            &format!("/orgs/{}/credentials/oauth", owner.org_id),
            json!({ "provider": "openai", "name": name }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    (
        r.body["attempt"].as_str().unwrap().to_owned(),
        r.body["authorize_url"].as_str().unwrap().to_owned(),
    )
}

pub async fn finish_sign_in(app: &App, owner: &Owner, attempt: &str, callback: &str) -> Resp {
    app.post(
        &format!("/orgs/{}/credentials/oauth/{attempt}", owner.org_id),
        json!({ "callback_url": callback }),
        Some(&owner.cookie),
    )
    .await
}

pub async fn sign_in_chatgpt(
    app: &App,
    owner: &Owner,
    oauth: &kaeso_testkit::oauth::MockOAuth,
    name: &str,
    email: &str,
) -> Value {
    let (attempt, url) = begin_sign_in(app, owner, name).await;
    let back = oauth.approve(&url, &format!("sub-{email}"), email);
    finish_sign_in(app, owner, &attempt, &back)
        .await
        .expect_status(StatusCode::CREATED)
        .body
}

pub async fn account_tokens(
    app: &App,
    owner: &Owner,
    credential: &str,
) -> kaeso_server::services::provider_accounts::Tokens {
    let row =
        kaeso_store::pg::credentials::sealed(&app.state.pg, uuid(&owner.org_id), uuid(credential))
            .await
            .unwrap()
            .unwrap();
    kaeso_server::services::credentials::tokens(&app.state.keyring, &row).unwrap()
}

pub struct DeviceAttempt {
    pub attempt: String,
    pub user_code: String,
    pub body: Value,
}

pub async fn begin_grok(app: &App, owner: &Owner, name: &str) -> DeviceAttempt {
    let r = app
        .post(
            &format!("/orgs/{}/credentials/oauth", owner.org_id),
            json!({ "provider": "xai", "name": name }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    DeviceAttempt {
        attempt: r.body["attempt"].as_str().unwrap().to_owned(),
        user_code: r.body["device"]["user_code"].as_str().unwrap().to_owned(),
        body: r.body,
    }
}

pub async fn poll_grok(app: &App, owner: &Owner, attempt: &str) -> Resp {
    app.post(
        &format!("/orgs/{}/credentials/oauth/{attempt}", owner.org_id),
        json!({}),
        Some(&owner.cookie),
    )
    .await
}

pub async fn sign_in_grok(
    app: &App,
    owner: &Owner,
    grok: &kaeso_testkit::grok::MockGrok,
    name: &str,
    email: &str,
) -> Value {
    let started = begin_grok(app, owner, name).await;
    grok.approve(&started.user_code, &format!("sub-{email}"), email);
    app.clock.advance(time::Duration::seconds(5));
    poll_grok(app, owner, &started.attempt)
        .await
        .expect_status(StatusCode::CREATED)
        .body
}

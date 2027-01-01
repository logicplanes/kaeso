use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use kaeso_core::provider::PROVIDERS;
use kaeso_server::model_api::hooks::{Limits, Outcome, Sink};
use kaeso_testkit::mock_provider::{Gate, MockProvider, kpp_fixtures};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{App, Owner};

pub const OPENAI_SECRET: &str = "sk-test-openai-credential-0001";
pub const ANTHROPIC_SECRET: &str = "sk-ant-test-credential-0002";

#[derive(Debug, Default)]
pub struct Capture(pub Mutex<Vec<Outcome>>, tokio::sync::Notify);

impl Sink for Capture {
    fn finish<'a>(
        &'a self,
        _state: &'a kaeso_server::state::AppState,
        outcome: Outcome,
    ) -> futures::future::BoxFuture<'a, ()> {
        self.0.lock().unwrap().push(outcome);
        self.1.notify_waiters();
        Box::pin(async {})
    }
}

// Charges each outcome to the usage totals and limit counters, as the gateway's own sink does,
// and keeps it, for tests that watch budgets.
#[derive(Debug)]
pub struct ChargedCapture(pub Arc<Capture>);

impl Sink for ChargedCapture {
    fn finish<'a>(
        &'a self,
        state: &'a kaeso_server::state::AppState,
        outcome: Outcome,
    ) -> futures::future::BoxFuture<'a, ()> {
        Box::pin(async move {
            kaeso_server::services::usage::account(state, &outcome).await;
            self.0.finish(state, outcome).await;
        })
    }
}

// Keeps the outcomes `holds` names waiting until `let_go`, so an app can leave while one of them
// is being charged, and then hands them on as the capture's.
#[derive(Debug)]
pub struct Waiting {
    capture: Arc<Capture>,
    holds: fn(&Outcome) -> bool,
    arrived: tokio::sync::watch::Sender<bool>,
    open: tokio::sync::watch::Sender<bool>,
}

impl Waiting {
    pub async fn holds_one(&self) {
        let _ = self.arrived.subscribe().wait_for(|a| *a).await;
    }

    pub fn let_go(&self) {
        self.open.send_replace(true);
    }
}

impl Sink for Waiting {
    fn finish<'a>(
        &'a self,
        state: &'a kaeso_server::state::AppState,
        outcome: Outcome,
    ) -> futures::future::BoxFuture<'a, ()> {
        Box::pin(async move {
            if (self.holds)(&outcome) {
                self.arrived.send_replace(true);
                let _ = self.open.subscribe().wait_for(|o| *o).await;
            }
            self.capture.finish(state, outcome).await;
        })
    }
}

/// Sends `asked` and leaves, as an app that hangs up does, once `then` has come.
pub async fn leaves<T>(asked: impl Future<Output = T>, then: impl Future<Output = ()>) {
    tokio::select! {
        _ = asked => panic!("answered before the app left"),
        () = then => {}
    }
}

impl Capture {
    pub fn all(&self) -> Vec<Outcome> {
        self.0.lock().unwrap().clone()
    }

    pub async fn recorded(&self, request_id: &str) -> Outcome {
        loop {
            let recorded = self.1.notified();
            tokio::pin!(recorded);
            recorded.as_mut().enable();
            if let Some(o) = self
                .all()
                .into_iter()
                .find(|o| o.request_id.to_string() == request_id)
            {
                return o;
            }
            recorded.await;
        }
    }
}

pub struct Env {
    pub app: App,
    pub mock: MockProvider,
    pub owner: Owner,
    pub project: String,
    pub key: String,
    pub capture: Arc<Capture>,
    pub services: TestServices,
    pub extra: Vec<(String, String)>,
}

impl Env {
    // Another gateway of the same install: the same databases, Valkey, clock and mock provider.
    pub async fn second_gateway(&self) -> App {
        self.second_gateway_with(&[]).await
    }

    pub async fn second_gateway_with(&self, own: &[(&str, &str)]) -> App {
        let extra: Vec<(&str, &str)> = self
            .extra
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .chain(own.iter().copied())
            .collect();
        self.app.second_instance_with(&self.services, &extra).await
    }

    pub async fn outcomes(&self) -> Vec<Outcome> {
        self.app.state.in_flight.settled().await;
        self.capture.all()
    }
}

pub async fn env(capture: Option<Arc<Capture>>, extra: Option<&[(&str, &str)]>) -> Env {
    env_hooked(capture, None, extra).await
}

pub async fn env_hooked(
    capture: Option<Arc<Capture>>,
    limits: Option<Arc<dyn Limits>>,
    extra: Option<&[(&str, &str)]>,
) -> Env {
    let sink = capture.clone().map(|c| c as Arc<dyn Sink>);
    env_with(capture, limits, sink, extra, false).await
}

pub async fn env_charged(capture: Arc<Capture>) -> Env {
    let sink: Arc<dyn Sink> = Arc::new(ChargedCapture(capture.clone()));
    env_with(Some(capture), None, Some(sink), None, false).await
}

pub async fn env_waiting(holds: fn(&Outcome) -> bool) -> (Env, Arc<Waiting>) {
    let capture = Arc::new(Capture::default());
    let waiting = Arc::new(Waiting {
        capture: capture.clone(),
        holds,
        arrived: tokio::sync::watch::Sender::new(false),
        open: tokio::sync::watch::Sender::new(false),
    });
    let env = env_with(Some(capture), None, Some(waiting.clone()), None, false).await;
    (env, waiting)
}

pub async fn env_sunk(sink: Arc<dyn Sink>, extra: Option<&[(&str, &str)]>) -> Env {
    env_with(None, None, Some(sink), extra, false).await
}

// Google's token endpoint answered by the mock provider, which the token exchange reaches as an
// allowed private network.
pub async fn env_with_google_token(capture: Option<Arc<Capture>>) -> Env {
    let sink = capture.clone().map(|c| c as Arc<dyn Sink>);
    env_with(
        capture,
        None,
        sink,
        Some(&[
            ("KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS", "127.0.0.0/8"),
            super::RACING,
        ]),
        true,
    )
    .await
}

async fn env_with(
    capture: Option<Arc<Capture>>,
    limits: Option<Arc<dyn Limits>>,
    sink: Option<Arc<dyn Sink>>,
    extra: Option<&[(&str, &str)]>,
    google_token_at_mock: bool,
) -> Env {
    env_on(
        TestServices::start().await,
        capture,
        limits,
        sink,
        extra,
        google_token_at_mock,
    )
    .await
}

// An environment on services the caller started, so it can put its own wiring, such as fault
// proxies in front of the databases, into `extra`.
pub async fn env_on(
    s: TestServices,
    capture: Option<Arc<Capture>>,
    limits: Option<Arc<dyn Limits>>,
    sink: Option<Arc<dyn Sink>>,
    extra: Option<&[(&str, &str)]>,
    google_token_at_mock: bool,
) -> Env {
    let mock = MockProvider::start().await;
    let accounts =
        google_token_at_mock.then(|| kaeso_server::services::provider_accounts::Endpoints {
            google_token: format!(
                "{}{}",
                mock.base_url,
                kaeso_testkit::mock_provider::GOOGLE_TOKEN_PATH
            ),
            azure_login: mock.base_url.clone(),
            ..Default::default()
        });
    let names: Vec<String> = PROVIDERS
        .iter()
        .map(|p| format!("KAESO_PROVIDERS_{}_BASE_URL", p.provider_id().env_segment()))
        .collect();
    let mut settings: Vec<(&str, &str)> = names
        .iter()
        .map(|name| (name.as_str(), mock.base_url.as_str()))
        .collect();
    settings.extend_from_slice(extra.unwrap_or(&[]));
    let app = App::start_full(&s, &settings, limits, sink, accounts).await;
    let extra: Vec<(String, String)> = settings
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let capture = capture.unwrap_or_default();
    let owner = app.setup().await;
    let project = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for (provider, secret) in [("openai", OPENAI_SECRET), ("anthropic", ANTHROPIC_SECRET)] {
        let r = app
            .post(
                &format!("/orgs/{}/credentials", owner.org_id),
                json!({ "provider": provider, "name": provider, "secret": secret }),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let base = format!("/orgs/{}/projects/{project}", owner.org_id);
    for (provider, model) in [
        ("anthropic", "claude-haiku-4-5"),
        ("openai", "gpt-4o"),
        ("openai", "text-embedding-3-small"),
    ] {
        let r = app
            .post(
                &format!("{base}/models"),
                json!({ "provider": provider, "model_id": model }),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let r = app
        .post(&format!("{base}/models"), json!({ "provider": "openai", "model_id": "gpt-4o-mini", "overrides": { "timeout_seconds": 1 } }), Some(&owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let key = app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "app" }),
            Some(&owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    Env {
        app,
        mock,
        owner,
        project,
        key,
        capture,
        services: s,
        extra,
    }
}

pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(&self.body)))
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }
    pub fn estimated_count(&self) -> u64 {
        assert_eq!(self.status, StatusCode::OK, "{}", self.text());
        assert!(
            self.header("kaeso-adapted")
                .is_some_and(|a| a.split(',').any(|x| x.trim() == "count_estimated")),
            "{:?}",
            self.headers
        );
        let v = self.json();
        v["input_tokens"]
            .as_u64()
            .or_else(|| v["totalTokens"].as_u64())
            .unwrap_or_else(|| panic!("no count in {v}"))
    }
}

pub async fn call(
    env: &Env,
    path: &str,
    auth: Option<&str>,
    anthropic: bool,
    body: Option<Value>,
) -> Answer {
    call_app(&env.app, path, auth, anthropic, body).await
}

pub async fn call_app(
    app: &App,
    path: &str,
    auth: Option<&str>,
    anthropic: bool,
    body: Option<Value>,
) -> Answer {
    call_app_as(app, path, auth, anthropic, &[], body).await
}

/// As [`call_app`], with the headers an app sends of its own.
pub async fn call_app_as(
    app: &App,
    path: &str,
    auth: Option<&str>,
    anthropic: bool,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Answer {
    let mut req = Request::builder()
        .uri(path)
        .method(if body.is_some() { "POST" } else { "GET" });
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    if let Some(k) = auth {
        req = if anthropic {
            req.header("x-api-key", k)
        } else {
            req.header("authorization", format!("Bearer {k}"))
        };
    }
    if anthropic {
        req = req.header("anthropic-version", "2023-06-01");
    }
    let req = match body {
        Some(b) => req
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap()))
            .unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };
    let resp = app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    Answer {
        status,
        headers,
        body,
    }
}

pub fn messages(model: &str, text: &str) -> Value {
    json!({ "model": model, "max_tokens": 256, "messages": [{ "role": "user", "content": text }] })
}

pub fn chat(model: &str, text: &str) -> Value {
    json!({ "model": model, "messages": [{ "role": "user", "content": text }] })
}

// Over HTTP/2: only there may whoever holds the reply leave it unread. Over HTTP/1.1 the connection
// asks for the rest of a stream right after its first bytes.
pub async fn open_stream(env: &Env, path: &str, anthropic: bool, body: &Value) -> (String, Body) {
    let req = Request::builder()
        .uri(path)
        .version(axum::http::Version::HTTP_2)
        .method("POST")
        .header("content-type", "application/json");
    let req = if anthropic {
        req.header("x-api-key", &env.key)
            .header("anthropic-version", "2023-06-01")
    } else {
        req.header("authorization", format!("Bearer {}", env.key))
    };
    let req = req
        .body(Body::from(serde_json::to_vec(body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let id = resp.headers()["kaeso-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    (id, resp.into_body())
}

pub fn hold_back_the_end(env: &Env, dialect: &str, fixture: &str) -> Gate {
    let path = kpp_fixtures()
        .join(dialect)
        .join("streams")
        .join(format!("{fixture}.sse"));
    let events = std::fs::read_to_string(path)
        .unwrap()
        .replace("\r\n", "\n")
        .split_inclusive("\n\n")
        .count();
    let gate = env.mock.gate();
    for _ in 1..events {
        gate.step();
    }
    gate
}

pub async fn read_until(body: &mut Body, last: &str) -> String {
    let mut seen = String::new();
    while !seen.contains(last) {
        let frame = body.frame().await.unwrap().unwrap();
        if let Ok(data) = frame.into_data() {
            seen.push_str(&String::from_utf8_lossy(&data));
        }
    }
    seen
}

pub async fn stored_responses(env: &Env, on: bool) {
    let org = format!("/orgs/{}/stored-responses", env.owner.org_id);
    if on {
        let r = env
            .app
            .call(
                axum::http::Method::PATCH,
                &org,
                Some(json!({ "allowed": true })),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    let project = format!(
        "/orgs/{}/projects/{}/stored-responses",
        env.owner.org_id, env.project
    );
    let r = env
        .app
        .call(
            axum::http::Method::PATCH,
            &project,
            Some(json!({ "enabled": on })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["effective"], on);
}

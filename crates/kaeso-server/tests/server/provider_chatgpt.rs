#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::v1::{Answer, Capture, call_app, chat, messages};
use common::{App, ORIGIN, Owner};
use kaeso_server::model_api::hooks::Sink;
use kaeso_testkit::mock_provider::MockProvider;
use kaeso_testkit::oauth::{Fault, MockOAuth, Reply};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const USAGE: &str = "Your ChatGPT plan has reached a usage limit, or Kaeso has used up its share of the plan. See when it resets, or change Kaeso's share, at https://chatgpt.com/settings/usage.";
const SIGNED_OUT: &str = "The ChatGPT account of this project's OpenAI key is signed out. Ask an organization admin to sign in again under Providers.";
const HELLO: &str = "Hi there! How can I assist you today?";

const CODEX: [&str; 2] = [
    "codex-tui/0.180.0 (Mac OS 27.3.0; arm64) ghostty/1.3.0 (codex-tui; 0.180.0)",
    "Codex Desktop/0.180.0-alpha.5.1 (Mac OS 27.3.0; arm64) unknown (Codex Desktop; 26.1229.10412)",
];

pub(crate) struct Plan {
    pub(crate) app: App,
    pub(crate) oauth: MockOAuth,
    pub(crate) api: MockProvider,
    pub(crate) owner: Owner,
    pub(crate) project: String,
    pub(crate) credential: String,
    pub(crate) key: String,
    capture: Arc<Capture>,
    pub(crate) services: TestServices,
}

impl Plan {
    pub(crate) fn base(&self) -> String {
        format!("/orgs/{}/projects/{}", self.owner.org_id, self.project)
    }

    async fn call(&self, path: &str, anthropic: bool, body: Value) -> Answer {
        call_app(&self.app, path, Some(&self.key), anthropic, Some(body)).await
    }

    // A streamed Responses request, as Codex sends its turns.
    async fn turn(&self, model: &str, user_agent: &str) -> Answer {
        use http_body_util::BodyExt;
        use tower::ServiceExt;
        let body = json!({ "model": model, "input": "Hi", "stream": true });
        let request = Request::builder()
            .uri("/v1/responses")
            .method(Method::POST)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.key))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::USER_AGENT, user_agent)
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = self.app.router.clone().oneshot(request).await.unwrap();
        let (status, headers) = (reply.status(), reply.headers().clone());
        let body = reply.into_body().collect().await.unwrap().to_bytes();
        Answer {
            status,
            headers,
            body: body.to_vec(),
        }
    }

    async fn access_token(&self) -> String {
        common::account_tokens(&self.app, &self.owner, &self.credential)
            .await
            .access_token
    }

    async fn expect_an_answer(&self) {
        let hi = chat("openai/gpt-6.2-sol", "Hi");
        let r = self.call("/v1/chat/completions", false, hi).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }

    // An alias that asks the account for `seconds`, then an Anthropic key.
    pub(crate) async fn alias_with_fallback(&self, name: &str, seconds: u32) {
        let cookie = Some(self.owner.cookie.as_str());
        let base = self.base();
        self.app
            .post(
                &format!("/orgs/{}/credentials", self.owner.org_id),
                json!({ "provider": "anthropic", "name": "Claude", "secret": "sk-ant-test-credential-0009" }),
                cookie,
            )
            .await
            .expect_status(StatusCode::CREATED);
        self.app
            .post(
                &format!("{base}/models"),
                json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5" }),
                cookie,
            )
            .await
            .expect_status(StatusCode::CREATED);
        let models = self
            .app
            .get(&format!("{base}/models"), &self.owner.cookie)
            .await;
        let id = |model: &str| {
            let models = models.body["data"].as_array().unwrap();
            let found = models.iter().find(|m| m["model_id"] == model);
            found.unwrap()["id"].clone()
        };
        self.app
            .post(
                &format!("{base}/aliases"),
                json!({ "name": name, "route": { "type": "model", "model": id("gpt-6.2-sol"), "timeout_seconds": seconds, "fallback": { "type": "model", "model": id("claude-haiku-4-5") } } }),
                cookie,
            )
            .await
            .expect_status(StatusCode::CREATED);
    }

    // An OpenAI API key in the same project, which answers what the plan can't.
    pub(crate) async fn api_key_behind_it(&self) {
        let org = &self.owner.org_id;
        let api_key = self
            .app
            .post(
                &format!("/orgs/{org}/credentials"),
                json!({ "provider": "openai", "name": "API key", "secret": "sk-test-pool-api-key-000011112222" }),
                Some(&self.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED)
            .body["id"]
            .as_str()
            .unwrap()
            .to_owned();
        for (credential, priority) in [(&self.credential, 1), (&api_key, 2)] {
            self.app
                .call(
                    Method::PUT,
                    &format!("/orgs/{org}/credentials/{credential}/projects"),
                    Some(json!({ "projects": [self.project], "priorities": { self.project.clone(): priority } })),
                    Some(&self.owner.cookie),
                )
                .await
                .expect_status(StatusCode::OK);
        }
    }

    pub(crate) fn sent(&self) -> Vec<kaeso_testkit::mock_provider::Received> {
        self.oauth
            .received()
            .into_iter()
            .filter(|r| r.path.starts_with("/v1/"))
            .collect()
    }
}

pub(crate) async fn plan() -> Plan {
    plan_with(&[]).await
}

async fn plan_with(env: &[(&str, &str)]) -> Plan {
    plan_whose_requests(env, false).await
}

// A plan whose requests go to the request log, the traces and the usage journal, not to `capture`.
pub(crate) async fn logged_plan(env: &[(&str, &str)]) -> Plan {
    plan_whose_requests(env, true).await
}

async fn plan_whose_requests(env: &[(&str, &str)], are_logged: bool) -> Plan {
    let s = TestServices::start().await;
    let oauth = MockOAuth::start().await;
    let api = MockProvider::start().await;
    let capture = Arc::new(Capture::default());
    let mut env = env.to_vec();
    env.push(("KAESO_PROVIDERS_OPENAI_BASE_URL", api.base_url.as_str()));
    // For a test that falls back to another provider.
    env.push(("KAESO_PROVIDERS_ANTHROPIC_BASE_URL", api.base_url.as_str()));
    env.push(("KAESO_PROVIDERS_XAI_BASE_URL", api.base_url.as_str()));
    let app = App::start_full(
        &s,
        &env,
        None,
        (!are_logged).then(|| capture.clone() as Arc<dyn Sink>),
        Some(common::accounts_at(oauth.base_url())),
    )
    .await;
    if are_logged {
        let ch = app.state.clickhouse.as_ref().unwrap();
        ch.migrate(&app.state.pg).await.unwrap();
    }
    let owner = app.setup().await;
    let project = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let created =
        common::sign_in_chatgpt(&app, &owner, &oauth, "Ada's plan", "ada@example.com").await;
    let base = format!("/orgs/{}/projects/{project}", owner.org_id);
    for model in [
        "gpt-6.2-sol",
        "gpt-6.1-terra",
        "gpt-4o",
        "text-embedding-3-small",
    ] {
        app.post(
            &format!("{base}/models"),
            json!({ "provider": "openai", "model_id": model }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    }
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
    Plan {
        app,
        oauth,
        api,
        owner,
        project,
        credential: created["id"].as_str().unwrap().to_owned(),
        key,
        capture,
        services: s,
    }
}

fn sse(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect()
}

#[tokio::test]
async fn every_request_goes_to_the_responses_api_as_a_stream_without_refused_fields() {
    let p = plan().await;
    let mut asked = chat("openai/gpt-4o", "Hi");
    asked["temperature"] = json!(0.2);
    asked["top_p"] = json!(0.9);
    asked["max_completion_tokens"] = json!(64);
    asked["user"] = json!("end-user-7");
    let r = p.call("/v1/chat/completions", false, asked).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let answer = r.json();
    assert_eq!(answer["object"], "chat.completion");
    assert_eq!(answer["choices"][0]["message"]["content"], HELLO);
    assert_eq!(r.header("kaeso-provider"), Some("openai"));
    assert!(
        p.api.received().is_empty(),
        "the configured base URL is never used"
    );
    let sent = p.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (sent[0].method.as_str(), sent[0].path.as_str()),
        ("POST", "/v1/responses")
    );
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {}", p.access_token().await).as_str())
    );
    let body = sent[0].json();
    assert_eq!(body["stream"], true);
    assert_eq!(body["store"], false);
    assert_eq!(body["model"], "gpt-4o");
    assert!(body["input"].is_array());
    for field in [
        "temperature",
        "top_p",
        "max_output_tokens",
        "user",
        "safety_identifier",
    ] {
        assert!(body.get(field).is_none(), "{field} in {body}");
    }

    let r = p
        .call(
            "/v1/responses",
            false,
            json!({
                "model": "openai/gpt-4o",
                "instructions": "Be brief.",
                "input": "Hi",
                "store": false,
                "temperature": 0.5,
                "top_p": 0.5,
                "max_output_tokens": 64,
                "max_tool_calls": 2,
                "metadata": { "ticket": "42" },
                "prompt_cache_retention": "24h",
                "safety_identifier": "end-user-7",
                "top_logprobs": 2,
                "truncation": "auto",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["output"][0]["content"][0]["text"], HELLO);
    let body = p.sent().pop().unwrap().json();
    assert_eq!(body["store"], false);
    assert_eq!(body["stream"], true);
    assert_eq!(body["instructions"], "Be brief.");
    assert!(body["input"].is_array(), "{body}");
    for field in [
        "temperature",
        "top_p",
        "max_output_tokens",
        "max_tool_calls",
        "metadata",
        "prompt_cache_retention",
        "safety_identifier",
        "top_logprobs",
        "truncation",
        "user",
    ] {
        assert!(body.get(field).is_none(), "{field} in {body}");
    }

    let r = p
        .call("/v1/messages", true, messages("openai/gpt-6.2-sol", "Hi"))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["content"][0]["text"], HELLO);

    let mut streamed = chat("openai/gpt-6.2-sol", "Hi");
    streamed["stream"] = json!(true);
    let r = p.call("/v1/chat/completions", false, streamed).await;
    assert_eq!(r.status, StatusCode::OK);
    let text: String = sse(&r.text())
        .iter()
        .filter_map(|e| e["choices"][0]["delta"]["content"].as_str())
        .collect();
    assert_eq!(text, HELLO);
    assert_eq!(p.sent().len(), 4, "no request is retried");

    let models = p
        .app
        .get(&format!("{}/models", p.base()), &p.owner.cookie)
        .await;
    let gpt = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "gpt-6.2-sol")
        .unwrap()["id"]
        .clone();
    p.app
        .post(
            &format!("{}/aliases", p.base()),
            json!({ "name": "plan", "route": { "type": "model", "model": gpt } }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    p.oauth.reply_with(Reply::UsageLimit);
    let r = p.call("/v1/messages", true, messages("plan", "Hi")).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.header("retry-after"),
        Some("300"),
        "the hold Kaeso keeps on the plan"
    );
    assert_eq!(r.header("x-should-retry"), Some("false"));
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_tool_call_from_the_plan_stops_for_tool_use_in_every_format() {
    let p = plan().await;
    p.oauth.reply_with(Reply::ToolCall);
    let r = p
        .call(
            "/v1/chat/completions",
            false,
            chat("openai/gpt-6.2-sol", "Weather in Paris?"),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let choice = &r.json()["choices"][0];
    assert_eq!(choice["finish_reason"], "tool_calls", "{choice}");
    assert_eq!(
        choice["message"]["tool_calls"][0]["function"],
        json!({ "name": "get_weather", "arguments": "{\"city\":\"Paris\"}" })
    );

    let mut streamed = chat("openai/gpt-6.2-sol", "Weather in Paris?");
    streamed["stream"] = json!(true);
    let r = p.call("/v1/chat/completions", false, streamed).await;
    assert_eq!(r.status, StatusCode::OK);
    let events = sse(&r.text());
    let finished: Vec<&str> = events
        .iter()
        .filter_map(|e| e["choices"][0]["finish_reason"].as_str())
        .collect();
    assert_eq!(finished, ["tool_calls"], "{events:?}");

    let r = p
        .call(
            "/v1/messages",
            true,
            messages("openai/gpt-6.2-sol", "Weather in Paris?"),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["stop_reason"], "tool_use", "{}", r.text());
    assert_eq!(r.json()["content"][0]["type"], "tool_use");
    assert_eq!(r.json()["content"][0]["input"], json!({ "city": "Paris" }));

    let mut streamed = messages("openai/gpt-6.2-sol", "Weather in Paris?");
    streamed["stream"] = json!(true);
    let r = p.call("/v1/messages", true, streamed).await;
    assert_eq!(r.status, StatusCode::OK);
    let events = sse(&r.text());
    let stopped: Vec<&str> = events
        .iter()
        .filter_map(|e| e["delta"]["stop_reason"].as_str())
        .collect();
    assert_eq!(stopped, ["tool_use"], "{events:?}");
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_reply_that_runs_past_the_apps_output_limit_ends_there_in_every_format() {
    let p = plan().await;
    p.oauth.reply_with(Reply::EndlessToolCall);
    let mut streamed = messages("openai/gpt-6.2-sol", "Weather in Paris?");
    streamed["max_tokens"] = json!(40);
    streamed["stream"] = json!(true);
    let r = p.call("/v1/messages", true, streamed).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("max_tokens"));
    let events = sse(&r.text());
    let kinds: Vec<&str> = events.iter().filter_map(|e| e["type"].as_str()).collect();
    let stopped = kinds.iter().position(|k| *k == "content_block_stop");
    let delta = kinds.iter().position(|k| *k == "message_delta");
    assert!(stopped.is_some() && stopped < delta, "{kinds:?}");
    assert_eq!(kinds.last(), Some(&"message_stop"));
    let stops: Vec<&str> = events
        .iter()
        .filter_map(|e| e["delta"]["stop_reason"].as_str())
        .collect();
    assert_eq!(stops, ["max_tokens"]);
    let args: String = events
        .iter()
        .filter_map(|e| e["delta"]["partial_json"].as_str())
        .collect();
    assert!(args.starts_with("get_weather get_weather "), "{args}");
    assert!(
        events
            .iter()
            .filter(|e| e["delta"]["type"] == "input_json_delta")
            .count()
            > 1,
        "the arguments stream as they come"
    );

    let r = p
        .call(
            "/v1/responses",
            false,
            json!({ "model": "openai/gpt-6.2-sol", "input": "Weather in Paris?", "max_output_tokens": 40 }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("max_output_tokens"));
    let answer = r.json();
    assert_eq!(answer["status"], "incomplete", "{answer}");
    assert_eq!(answer["incomplete_details"]["reason"], "max_output_tokens");

    let mut asked = chat("openai/gpt-6.2-sol", "Weather in Paris?");
    asked["max_tokens"] = json!(40);
    asked["stream"] = json!(true);
    let r = p.call("/v1/chat/completions", false, asked).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.header("kaeso-adapted"), Some("max_tokens"));
    let events = sse(&r.text());
    let finished: Vec<&str> = events
        .iter()
        .filter_map(|e| e["choices"][0]["finish_reason"].as_str())
        .collect();
    assert_eq!(finished, ["length"]);

    common::eventually("the plan's replies are cancelled and logged", || async {
        p.oauth.endless_open() == 0 && p.capture.all().len() == 3
    })
    .await;
    let logged = p.capture.all();
    for o in &logged {
        let usage = o.usage.as_ref().unwrap();
        assert!(o.usage_estimated, "{o:?}");
        assert!((40..60).contains(&usage.output_tokens), "{usage:?}");
        assert_eq!(o.status, 200);
    }
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_web_search_without_a_stream_answers_with_the_items_openai_would_send() {
    let p = plan().await;
    p.oauth.reply_with(Reply::WebSearch);
    let r = p
        .call(
            "/v1/responses",
            false,
            json!({
                "model": "openai/gpt-6.2-sol",
                "tools": [{ "type": "web_search" }],
                "input": "Latest stable Rust version? Use web search. One line.",
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let output = r.json()["output"].as_array().unwrap().clone();
    let types: Vec<&str> = output
        .iter()
        .map(|i| i["type"].as_str().unwrap_or("none"))
        .collect();
    assert_eq!(
        types,
        ["reasoning", "web_search_call", "message"],
        "{output:?}"
    );
    assert_eq!(output[1]["status"], "completed");
    assert_eq!(output[1]["action"]["type"], "search");

    let limit = p
        .app
        .post(
            &format!("{}/limits", p.base()),
            json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "100" }),
            Some(&p.owner.cookie),
        )
        .await;
    assert_eq!(limit.status, StatusCode::CREATED, "{:?}", limit.body);
    let search = json!({ "model": "openai/gpt-6.2-sol", "tools": [{ "type": "web_search" }], "input": "Hi" });
    let r = p.call("/v1/responses", false, search).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The project has a spend budget that can't price `web_search`; ask an admin.",
        "a price alone wouldn't let it through"
    );
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_reply_without_a_stream_is_the_response_openai_ends_its_stream_with() {
    let p = plan().await;
    for (reply, stream) in [
        (Reply::Text, "text-basic-stream"),
        (Reply::TextAmongOtherEvents, "text-basic-stream"),
        (Reply::ToolCall, "plan-function-call-stream"),
    ] {
        let path = kaeso_testkit::mock_provider::kpp_fixtures()
            .join(format!("openai_responses/streams/{stream}.sse"));
        let events = sse(&std::fs::read_to_string(path).unwrap());
        let mut want = events.last().unwrap()["response"].clone();
        // The plan's own streams end without the output, which their items hold.
        assert_eq!(want["output"] == json!([]), stream.starts_with("plan-"));
        if want["output"] == json!([]) {
            want["output"] = events
                .iter()
                .filter(|e| e["type"] == "response.output_item.done")
                .map(|e| e["item"].clone())
                .collect();
        }
        assert_eq!(want["output"].as_array().unwrap().len(), 1);

        p.oauth.reply_with(reply);
        let hi = json!({ "model": "openai/gpt-6.2-sol", "input": "Hi" });
        let r = p.call("/v1/responses", false, hi).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let got = r.json();
        for field in ["id", "created_at", "instructions", "status", "output"] {
            assert_eq!(got[field], want[field], "{stream}, {field}: {got}");
        }
        assert_eq!(got["response"], Value::Null, "{got}");
        if stream.starts_with("plan-") {
            let call = &got["output"][0];
            assert!(call["id"].as_str().unwrap().starts_with("fc_"), "{call}");
            assert!(call["call_id"].as_str().unwrap().starts_with("call_"));
        }
    }
    p.services.cleanup().await;
}

#[tokio::test]
async fn explicit_defaults_and_later_system_items_never_reach_the_plan_route() {
    let p = plan().await;
    let r = p
        .call(
            "/v1/responses",
            false,
            json!({
                "model": "openai/gpt-4o",
                "input": [
                    { "role": "user", "content": "Hi" },
                    { "role": "system", "content": "be brief" },
                    { "role": "user", "content": "Go" },
                ],
                "background": false,
                "metadata": {},
                "truncation": "disabled",
                "temperature": null,
                "max_output_tokens": null,
                "user": null,
                "previous_response_id": null,
            }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let body = p.sent().pop().unwrap().json();
    for field in [
        "background",
        "metadata",
        "truncation",
        "temperature",
        "max_output_tokens",
        "user",
        "previous_response_id",
    ] {
        assert!(body.get(field).is_none(), "{field} in {body}");
    }
    let roles: Vec<&str> = body["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["role"].as_str())
        .collect();
    assert_eq!(roles, ["user", "developer", "user"], "{body}");
    assert_eq!(
        (body["store"].clone(), body["stream"].clone()),
        (json!(false), json!(true))
    );
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_plan_opens_no_realtime_session() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let p = plan().await;
    p.app
        .post(
            &format!("{}/models", p.base()),
            json!({ "provider": "openai", "model_id": "gpt-realtime-2.1" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = p.app.router.clone();
    tokio::spawn(async move { axum::serve(listener, router).await });
    let mut req = format!("ws://{addr}/v1/realtime?model=gpt-realtime-2.1")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "authorization",
        format!("Bearer {}", p.key).parse().unwrap(),
    );
    let Err(tokio_tungstenite::tungstenite::Error::Http(resp)) =
        tokio_tungstenite::connect_async(req).await
    else {
        panic!("a plan opened a realtime session");
    };
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&resp.into_body().unwrap_or_default()).unwrap();
    assert_eq!(
        body["error"]["message"],
        "A ChatGPT account can't open realtime sessions. Use an API key for OpenAI in this project instead."
    );
    assert!(p.sent().is_empty());
    assert!(p.api.received().is_empty());
    p.services.cleanup().await;
}

#[tokio::test]
async fn embeddings_and_token_counts_need_an_api_key() {
    let p = plan().await;
    let r = p
        .call(
            "/v1/embeddings",
            false,
            json!({ "model": "openai/text-embedding-3-small", "input": "hi" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "A ChatGPT account can't create embeddings. Use an API key for OpenAI in this project instead."
    );
    assert_eq!(r.json()["error"]["param"], "model");
    let r = p
        .call(
            "/v1/responses/input_tokens",
            false,
            json!({ "model": "openai/gpt-6.2-sol", "input": "hi" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "A ChatGPT account can't count tokens. Use an API key for OpenAI in this project instead."
    );
    let r = p
        .call(
            "/v1/messages/count_tokens",
            true,
            json!({ "model": "openai/gpt-6.2-sol", "messages": [{ "role": "user", "content": "hi" }] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(p.sent().is_empty());
    assert!(p.api.received().is_empty());
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_plan_request_holds_the_models_whole_output_limit_whatever_cap_it_asked_for() {
    let p = plan_with(&[("KAESO_UPSTREAM_REQUEST_TIMEOUT", "2s")]).await;
    p.app
        .post(
            &format!("/orgs/{}/projects/{}/limits", p.owner.org_id, p.project),
            json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 200_000 }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    p.oauth.reply_with(Reply::Trickle);
    let capped = json!({ "model": "openai/gpt-6.2-sol", "input": "Hi", "max_output_tokens": 16 });
    let first = p.call("/v1/responses", false, capped.clone());
    let second = async {
        common::eventually("the first request reaches the plan", || async {
            !p.sent().is_empty()
        })
        .await;
        p.call("/v1/responses", false, capped.clone()).await
    };
    let (first, second) = tokio::join!(first, second);
    assert_eq!(
        first.status,
        StatusCode::GATEWAY_TIMEOUT,
        "{}",
        first.text()
    );
    assert_eq!(
        second.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        second.text()
    );
    assert_eq!(
        second.json()["error"]["message"],
        "The project's daily token budget of 200000 tokens is nearly used up by requests in progress; retry in a moment."
    );
    assert_eq!(p.sent().len(), 1);
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_reply_that_keeps_trickling_ends_at_the_request_timeout() {
    let p = plan_with(&[("KAESO_UPSTREAM_REQUEST_TIMEOUT", "1s")]).await;
    p.oauth.reply_with(Reply::Trickle);
    let started = std::time::Instant::now();
    let r = p
        .call(
            "/v1/responses",
            false,
            json!({ "model": "openai/gpt-6.2-sol", "input": "Hi" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::GATEWAY_TIMEOUT, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The provider did not answer in time (request). Kaeso does not retry; try again or raise the model's timeout."
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_reached_usage_limit_answers_429_with_the_usage_page() {
    let p = plan().await;
    p.oauth.reply_with(Reply::UsageLimit);
    let r = p
        .call(
            "/v1/chat/completions",
            false,
            chat("openai/gpt-6.2-sol", "Hi"),
        )
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], USAGE);
    assert_eq!(r.json()["error"]["code"], "insufficient_quota");
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert_eq!(r.header("retry-after"), None);
    let r = p
        .call("/v1/messages", true, messages("openai/gpt-6.2-sol", "Hi"))
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], USAGE);
    assert_eq!(r.json()["error"]["type"], "rate_limit_error");
    assert_eq!(r.header("x-should-retry"), Some("false"));

    p.oauth.reply_with(Reply::UsageLimitInStream);
    let r = p
        .call(
            "/v1/responses",
            false,
            json!({ "model": "openai/gpt-6.2-sol", "input": "Hi" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], USAGE);
    // A stream that fails before any output answers with the status too, as the app asked for
    // nothing it could have read yet.
    let mut streamed = chat("openai/gpt-6.2-sol", "Hi");
    streamed["stream"] = json!(true);
    let r = p.call("/v1/chat/completions", false, streamed).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], USAGE);
    assert_eq!(p.sent().len(), 4, "no request is retried");
    let logged = p.capture.all();
    assert!(
        logged
            .iter()
            .all(|o| o.error_message.as_deref() == Some(USAGE)),
        "{logged:?}"
    );
    p.services.cleanup().await;
}

// OpenAI repeats a request's tools in every event before the failure, more than 64 KiB for Codex.
#[tokio::test]
async fn a_limit_behind_a_long_start_answers_codex_with_the_usage_page_at_once() {
    let p = plan().await;
    p.oauth.reply_with(Reply::UsageLimitAfterLargeStart);
    for user_agent in CODEX {
        let r = p.turn("openai/gpt-6.2-sol", user_agent).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
        assert_eq!(
            r.json()["error"],
            json!({ "message": USAGE, "type": "usage_limit_reached", "param": null, "code": "spend_limit_reached" }),
            "{user_agent}"
        );
        assert_eq!(r.header("x-should-retry"), Some("false"));
    }
    let r = p.turn("openai/gpt-6.2-sol", "my-app/1.0").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], USAGE);
    assert_eq!(r.json()["error"]["code"], "insufficient_quota");
    assert_eq!(p.sent().len(), 3, "no request is retried");
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_limit_after_the_first_words_ends_the_stream_with_a_failed_response() {
    let p = plan().await;
    p.oauth.reply_with(Reply::UsageLimitAfterOutput);
    for user_agent in CODEX {
        let r = p.turn("openai/gpt-6.2-sol", user_agent).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let text = r.text();
        let events: Vec<Value> = text
            .lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .map(|data| serde_json::from_str(data).unwrap())
            .collect();
        let [.., output, error, failed] = events.as_slice() else {
            panic!("{text}");
        };
        assert_eq!(output["type"], "response.output_text.delta");
        assert_eq!(error["type"], "error");
        assert_eq!(error["message"], USAGE);
        assert_eq!(failed["type"], "response.failed");
        assert_eq!(failed["response"]["id"], events[0]["response"]["id"]);
        assert_eq!(failed["response"]["status"], "failed");
        assert_eq!(
            failed["response"]["error"],
            json!({ "code": "insufficient_quota", "message": USAGE })
        );
    }
    p.services.cleanup().await;
}

#[tokio::test]
async fn other_errors_reach_the_app_as_openai_sent_them() {
    let p = plan().await;
    p.oauth.reply_with(Reply::ModelNotFound);
    let r = p
        .call(
            "/v1/chat/completions",
            false,
            chat("openai/gpt-6.2-sol", "Hi"),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The requested model does not exist."
    );
    p.oauth.reply_with(Reply::Text);
    p.oauth.end_sessions();
    let r = p
        .call(
            "/v1/chat/completions",
            false,
            chat("openai/gpt-6.2-sol", "Hi"),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The ChatGPT account of this project's OpenAI key is signed out. Ask an organization admin to sign in again under Providers."
    );
    p.services.cleanup().await;
}

#[tokio::test]
async fn only_models_the_account_lists_are_served() {
    let p = plan().await;
    p.oauth.reply_with(Reply::ModelNotFound);
    for (model, listed) in [
        ("gpt-6.1-terra", false),
        ("gpt-4o", false),
        ("gpt-6.2-sol", true),
    ] {
        let r = p
            .call(
                "/v1/chat/completions",
                false,
                chat(&format!("openai/{model}"), "Hi"),
            )
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
        let message = r.json()["error"]["message"].as_str().unwrap().to_owned();
        assert_eq!(
            message.starts_with("OpenAI does not serve"),
            !listed,
            "{model}: {message}"
        );
    }
    let listings = p
        .sent()
        .into_iter()
        .filter(|r| r.method == "GET")
        .map(|r| r.path)
        .collect::<Vec<_>>();
    assert!(
        listings.iter().all(|path| path == "/v1/models"),
        "{listings:?}"
    );

    let check = p
        .app
        .post(
            &format!("{}/models/check", p.base()),
            json!({}),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let availability = |id: &str| {
        check.body["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["model_id"] == id)
            .unwrap()["availability"]
            .clone()
    };
    assert_eq!(availability("gpt-6.2-sol"), "available");
    assert_eq!(
        availability("gpt-6.1-terra"),
        "unavailable",
        "hidden models aren't offered"
    );
    assert_eq!(availability("gpt-4o"), "unavailable");
    p.services.cleanup().await;
}

// The renewal noted the token as good until ten days later than it is.
#[tokio::test]
async fn an_account_renewed_by_a_clock_that_was_ahead_is_renewed_again_when_its_token_runs_out() {
    let p = plan().await;
    let right = kaeso_core::clock::Clock::now(&p.app.clock);
    p.app.clock.set(right + time::Duration::days(10));
    p.expect_an_answer().await;
    assert_eq!(p.oauth.refreshes(), 1, "due by the wrong clock");
    p.app.clock.set(right + time::Duration::hours(2));
    p.oauth.end_access_tokens();
    p.expect_an_answer().await;
    assert_eq!(p.oauth.refreshes(), 2);
    // The new token's date is right, so it is renewed before it runs out, as ever.
    p.app.clock.advance(time::Duration::hours(1));
    p.expect_an_answer().await;
    assert_eq!(p.oauth.refreshes(), 3);
    p.services.cleanup().await;
}

#[tokio::test]
async fn requests_whose_token_is_refused_at_once_share_one_renewal_and_all_get_their_answer() {
    let p = plan_with(&[common::RACING]).await;
    p.expect_an_answer().await;
    p.oauth.end_access_tokens();
    let ask = || p.call("/v1/messages", true, messages("openai/gpt-6.2-sol", "Hi"));
    let answers = futures::future::join_all((0..8).map(|_| ask())).await;
    for r in answers {
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    assert_eq!(p.oauth.refreshes(), 1);
    p.services.cleanup().await;
}

#[tokio::test]
async fn an_account_whose_new_token_is_refused_as_well_is_not_renewed_at_every_request() {
    let p = plan().await;
    let ask = async || {
        let hi = chat("openai/gpt-6.2-sol", "Hi");
        p.call("/v1/chat/completions", false, hi).await
    };
    p.oauth.end_access_tokens();
    assert_eq!(ask().await.status, StatusCode::OK);
    for _ in 0..3 {
        p.oauth.end_access_tokens();
        let r = ask().await;
        assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
        assert_eq!(
            r.json()["error"]["message"],
            "The provider refused this project's provider key. Ask an organization admin to check it under Providers."
        );
    }
    assert_eq!(p.oauth.refreshes(), 1);
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_refused_token_that_cannot_be_renewed_right_now_is_tried_again_by_the_next_request() {
    let p = plan().await;
    let ask = async || {
        let hi = chat("openai/gpt-6.2-sol", "Hi");
        p.call("/v1/chat/completions", false, hi).await
    };
    p.oauth.end_access_tokens();
    p.oauth.set_fault(Fault::Down);
    assert_eq!(ask().await.status, StatusCode::BAD_GATEWAY);
    p.oauth.set_fault(Fault::None);
    assert_eq!(ask().await.status, StatusCode::OK);
    p.services.cleanup().await;
}

#[tokio::test]
async fn requests_that_waited_for_a_renewal_that_failed_take_its_result() {
    for refused in [true, false] {
        let p = plan_with(&[common::RACING]).await;
        if refused {
            p.oauth.end_access_tokens();
        } else {
            p.app.clock.advance(time::Duration::minutes(61));
        }
        let mut held = p.oauth.hold_next_refresh();
        let asks = futures::future::join_all((0..8).map(|_| {
            p.call(
                "/v1/chat/completions",
                false,
                chat("openai/gpt-6.2-sol", "Hi"),
            )
        }));
        let id: kaeso_core::id::CredentialId = p.credential.parse().unwrap();
        let id = id.uuid().to_string();
        let service = async {
            held.reached().await;
            common::eventually("all eight waiting for the renewal", || async {
                p.app.state.caches.refreshes.aboard(&id).await == 8
            })
            .await;
            p.oauth.set_fault(Fault::DownSlowly);
            held.release();
            std::time::Instant::now()
        };
        let (answers, released) = tokio::join!(asks, service);
        assert!(released.elapsed() < Duration::from_secs(2), "one failure");
        assert_eq!(p.oauth.refreshes(), 1, "one question");
        for r in answers {
            assert!(r.status.is_server_error(), "{}: {}", r.status, r.text());
        }
        // One that comes later asks again.
        p.oauth.set_fault(Fault::None);
        p.expect_an_answer().await;
        assert_eq!(p.oauth.refreshes(), 2);
        p.services.cleanup().await;
    }
}

// The renewal hangs. A step goes on to the next in its own time, or with the token it has while
// that still works, and the renewal ends in the background.
#[tokio::test]
async fn a_renewal_that_hangs_keeps_a_step_no_longer_than_its_timeout() {
    for (refused, minutes, model) in [
        (true, 0, "claude-haiku-4-5"),
        (false, 61, "claude-haiku-4-5"),
        (false, 56, "gpt-6.2-sol"),
    ] {
        let p = plan_with(&[common::RACING]).await;
        p.alias_with_fallback("quick", 1).await;
        if refused {
            p.oauth.end_access_tokens();
        }
        p.app.clock.advance(time::Duration::minutes(minutes));
        let held = p.oauth.hold_next_refresh();
        let began = std::time::Instant::now();
        let r = p
            .call("/v1/chat/completions", false, chat("quick", "Hi"))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(r.header("kaeso-model"), Some(model), "{minutes}");
        assert!(began.elapsed() < Duration::from_secs(4), "{minutes}");

        held.release();
        p.app.state.in_flight.settled().await;
        p.expect_an_answer().await;
        assert_eq!(p.oauth.refreshes(), 1, "the new token was kept");
        p.services.cleanup().await;
    }
}

#[tokio::test]
async fn a_signed_out_account_asks_for_a_new_sign_in_everywhere() {
    let p = plan().await;
    p.app.clock.advance(time::Duration::minutes(56));
    p.oauth.set_fault(Fault::SignedOut);
    let r = p
        .call(
            "/v1/chat/completions",
            false,
            chat("openai/gpt-6.2-sol", "Hi"),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], SIGNED_OUT);
    let view = p
        .app
        .get(
            &format!("/orgs/{}/credentials/{}", p.owner.org_id, p.credential),
            &p.owner.cookie,
        )
        .await;
    assert_eq!(view.body["auth_error"], "signed_out");
    assert!(p.sent().is_empty(), "nothing reached OpenAI");

    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/platform/v1{}/playground/responses", p.base()))
        .header(
            header::COOKIE,
            format!("__Host-kaeso_session={}", p.owner.cookie),
        )
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(
                &json!({ "model": "openai/gpt-6.2-sol", "input": "Hi", "stream": true }),
            )
            .unwrap(),
        ))
        .unwrap();
    let r = p.app.raw(req).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "The ChatGPT account of this project's provider key is signed out; sign in again."
    );
    let check = p
        .app
        .post(
            &format!("{}/models/check", p.base()),
            json!({}),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        check.body["failed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["reason"].clone())
            .collect::<Vec<_>>(),
        vec![json!("key_refused"); 4]
    );
    assert_eq!(p.oauth.refreshes(), 1);
    p.services.cleanup().await;
}

fn audio_upload(path: &str) -> (axum::http::request::Builder, Body) {
    let mut form = b"--kb\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nwhisper-1\r\n--kb\r\nContent-Disposition: form-data; name=\"file\"; filename=\"standup.mp3\"\r\nContent-Type: audio/mpeg\r\n\r\n".to_vec();
    form.extend_from_slice(b"ID3\x04\0\0\0\0\0\x23TSSE\r\n--kb--\r\n");
    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=kb");
    (request, Body::from(form))
}

#[tokio::test]
async fn images_speech_and_transcriptions_need_an_api_key() {
    let p = plan().await;
    let mut image_model = String::new();
    for model in ["gpt-image-2", "tts-1", "whisper-1"] {
        let added = p
            .app
            .post(
                &format!("{}/models", p.base()),
                json!({ "provider": "openai", "model_id": model }),
                Some(&p.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
        if model == "gpt-image-2" {
            image_model = added.body["id"].as_str().unwrap().to_owned();
        }
    }
    p.app
        .post(
            &format!("{}/aliases", p.base()),
            json!({ "name": "pictures", "route": { "type": "model", "model": image_model } }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let needs_key = |what: &str| {
        format!(
            "A ChatGPT account can't {what}. Use an API key for OpenAI in this project instead."
        )
    };
    for model in ["gpt-image-2", "pictures"] {
        let r = p
            .call(
                "/v1/images/generations",
                false,
                json!({ "model": model, "prompt": "A sea otter" }),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{model}: {}", r.text());
        assert_eq!(
            r.json()["error"]["message"],
            needs_key("make images"),
            "{model}"
        );
        assert_eq!(r.json()["error"]["param"], "model");
    }
    let r = p
        .call(
            "/v1/audio/speech",
            false,
            json!({ "model": "tts-1", "input": "Your parcel left the dock.", "voice": "alloy" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], needs_key("create speech"));
    let (request, form) = audio_upload("/v1/audio/transcriptions");
    let (status, _, body) = p
        .app
        .raw_bytes(
            request
                .header(header::AUTHORIZATION, format!("Bearer {}", p.key))
                .body(form)
                .unwrap(),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap()["error"]["message"],
        needs_key("transcribe audio")
    );

    let playground = format!("{}/playground", p.base());
    let refused = |api: &str| {
        format!("OpenAI's {api} needs an API key; this project's key for it is a ChatGPT account.")
    };
    for model in ["gpt-image-2", "pictures"] {
        let r = p
            .app
            .post(
                &format!("{playground}/images/generations"),
                json!({ "model": model, "prompt": "Generate a picture" }),
                Some(&p.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{model}: {:?}", r.body);
        assert_eq!(r.body["error"]["message"], refused("Images API"), "{model}");
    }
    let r = p
        .app
        .post(
            &format!("{playground}/audio/speech"),
            json!({ "model": "tts-1", "input": "Your parcel left the dock.", "voice": "alloy" }),
            Some(&p.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(r.body["error"]["message"], refused("Speech API"));
    let (request, form) = audio_upload(&format!("/platform/v1{playground}/audio/transcriptions"));
    let r = p
        .app
        .raw(
            request
                .header(
                    header::COOKIE,
                    format!("__Host-kaeso_session={}", p.owner.cookie),
                )
                .header(header::ORIGIN, ORIGIN)
                .body(form)
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(r.body["error"]["message"], refused("Transcriptions API"));

    assert!(p.sent().is_empty(), "{:?}", p.sent());
    assert!(p.api.received().is_empty());

    let listed = p
        .app
        .get(&format!("{playground}/models"), &p.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    for (model, needs) in [
        ("gpt-6.2-sol", false),
        ("gpt-image-2", true),
        ("tts-1", true),
        ("whisper-1", true),
    ] {
        let listed = listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["model_id"] == model)
            .unwrap();
        assert_eq!(listed["needs_api_key"], needs, "{model}");
    }

    let key = p
        .app
        .post(
            &format!("/orgs/{}/credentials", p.owner.org_id),
            json!({ "provider": "openai", "name": "API", "secret": "sk-test-images-0123456789ABCDEFGH" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(key.body["is_default"], false);
    p.app
        .call(
            Method::PUT,
            &format!(
                "/orgs/{}/credentials/{}/projects",
                p.owner.org_id,
                key.body["id"].as_str().unwrap()
            ),
            Some(json!({ "projects": [p.project] })),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let listed = p
        .app
        .get(&format!("{playground}/models"), &p.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert!(
        listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["needs_api_key"] == false)
    );
    let r = p
        .app
        .post(
            &format!("{playground}/images/generations"),
            json!({ "model": "pictures", "prompt": "A sea otter", "n": 1, "quality": "low" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert!(r.body["data"][0]["b64_json"].is_string());
    let sent = p.api.received();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].path, "/v1/images/generations");
    let body: Value = serde_json::from_slice(&sent[0].body).unwrap();
    assert_eq!(
        (&body["model"], &body["prompt"], &body["input"]),
        (&json!("gpt-image-2"), &json!("A sea otter"), &Value::Null)
    );
    assert!(p.sent().is_empty(), "{:?}", p.sent());
    p.services.cleanup().await;
}

#[tokio::test]
async fn decisions_need_an_api_key() {
    let p = plan().await;
    p.app
        .post(
            &format!("{}/models", p.base()),
            json!({ "provider": "openai", "model_id": "gpt-6-luna" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let r = p
        .call(
            "/v1/decisions",
            false,
            json!({ "model": "gpt-6-luna", "input": "I was charged twice.",
                    "questions": [{ "type": "predicate", "instructions": "A refund?" }] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "A ChatGPT account can't make decisions. Use an API key for OpenAI in this project instead."
    );
    assert_eq!(r.json()["error"]["param"], "model");
    assert!(p.sent().is_empty(), "{:?}", p.sent());
}

#[tokio::test]
async fn a_reached_plan_limit_keeps_every_model_of_the_account_out_of_routes() {
    let p = plan().await;
    let base = p.base();
    // Another provider to fall back on, served by the same mock as the API.
    let anthropic = p
        .app
        .post(
            &format!("/orgs/{}/credentials", p.owner.org_id),
            json!({ "provider": "anthropic", "name": "Claude", "secret": "sk-ant-test-credential-0009" }),
            Some(&p.owner.cookie),
        )
        .await;
    assert_eq!(
        anthropic.status,
        StatusCode::CREATED,
        "{:?}",
        anthropic.body
    );
    p.app
        .post(
            &format!("{base}/models"),
            json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5" }),
            Some(&p.owner.cookie),
        )
        .await;
    let models = p.app.get(&format!("{base}/models"), &p.owner.cookie).await;
    let id = |model: &str| {
        models.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["model_id"] == model)
            .unwrap_or_else(|| panic!("{model}: {:?}", models.body))["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    for (name, first) in [("plan", "gpt-6.2-sol"), ("plan-mini", "gpt-6.1-terra")] {
        p.app
            .post(
                &format!("{base}/aliases"),
                json!({ "name": name, "route": { "type": "model", "model": id(first), "fallback": { "type": "model", "model": id("claude-haiku-4-5") } } }),
                Some(&p.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
    }

    p.oauth.reply_with(Reply::UsageLimit);
    let r = p
        .call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(p.sent().len(), 1);

    // The account's other model waits too, also for a streamed request.
    let mut streamed = chat("plan-mini", "Hi");
    streamed["stream"] = json!(true);
    let r = p.call("/v1/chat/completions", false, streamed).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(p.sent().len(), 1, "the account was skipped");

    p.app.clock.advance(time::Duration::minutes(4));
    p.call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(p.sent().len(), 1, "still within the account's hold");
    p.app.clock.advance(time::Duration::minutes(2));
    p.oauth.reply_with(Reply::UsageLimitInStream);
    let mut streamed = chat("plan", "Hi");
    streamed["stream"] = json!(true);
    let r = p.call("/v1/chat/completions", false, streamed).await;
    assert_eq!(
        r.header("kaeso-model"),
        Some("claude-haiku-4-5"),
        "{}",
        r.text()
    );
    assert_eq!(
        p.sent().len(),
        2,
        "tried again after the hold, and held again"
    );
    p.app.clock.advance(time::Duration::minutes(1));
    p.call("/v1/chat/completions", false, chat("plan-mini", "Hi"))
        .await;
    assert_eq!(
        p.sent().len(),
        2,
        "a stream that failed before output holds it too"
    );

    // The plan names no reset, so each hit in a row holds three times as long: 15 minutes now.
    p.app.clock.advance(time::Duration::minutes(13));
    p.call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(p.sent().len(), 2, "the second hold lasts 15 minutes");
    p.app.clock.advance(time::Duration::minutes(2));
    p.call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(p.sent().len(), 3);
    p.app.clock.advance(time::Duration::minutes(44));
    p.call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(p.sent().len(), 3, "the third hold lasts 45 minutes");

    // An answer from the plan ends the backoff, and the next limit holds 5 minutes again.
    p.app.clock.advance(time::Duration::minutes(2));
    p.oauth.reply_with(Reply::Text);
    let r = p
        .call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(r.header("kaeso-model"), Some("gpt-6.2-sol"), "{}", r.text());
    p.oauth.reply_with(Reply::UsageLimit);
    p.call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(p.sent().len(), 5);
    p.app.clock.advance(time::Duration::minutes(6));
    p.call("/v1/chat/completions", false, chat("plan", "Hi"))
        .await;
    assert_eq!(p.sent().len(), 6, "held 5 minutes after the plan answered");
    p.services.cleanup().await;
}

#[tokio::test]
async fn limits_count_a_request_that_moved_on_from_the_plan_to_an_api_key_of_the_pool() {
    let p = plan().await;
    let base = p.base();
    let org = &p.owner.org_id;
    let api_key = p
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "openai", "name": "API key", "secret": "sk-test-pool-api-key-000011112222" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for credential in [&p.credential, &api_key] {
        p.app
            .call(
                Method::PUT,
                &format!("/orgs/{org}/credentials/{credential}/projects"),
                Some(json!({ "projects": [p.project] })),
                Some(&p.owner.cookie),
            )
            .await
            .expect_status(StatusCode::OK);
    }
    p.app
        .post(
            &format!("{base}/models"),
            json!({ "provider": "openai", "model_id": "gpt-image-2" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    p.app
        .post(
            &format!("{base}/limits"),
            json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1 }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);

    let pool = [&p.credential, &api_key].map(|id| kaeso_store::pg::credentials::PoolMember {
        credential_id: common::uuid(id),
        priority: 1,
        weight: 1,
    });
    let plan_first = |key: &str| {
        let seed = format!("{}:openai", common::uuid(key));
        kaeso_server::services::key_pool::order(&pool, &seed).first()
            == Some(&common::uuid(&p.credential))
    };
    let mut secret = None;
    for n in 0..64 {
        let key = p
            .app
            .post(
                &format!("{base}/keys"),
                json!({ "name": format!("app {n}") }),
                Some(&p.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
        if plan_first(key.body["id"].as_str().unwrap()) {
            secret = key.body["secret"].as_str().map(str::to_owned);
            break;
        }
    }
    let secret = secret.expect("a key that draws the plan first");
    let picture = || {
        call_app(
            &p.app,
            "/v1/images/generations",
            Some(&secret),
            false,
            Some(json!({ "model": "gpt-image-2", "prompt": "A sea otter" })),
        )
    };
    let first = picture().await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    let second = picture().await;
    assert_eq!(
        second.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        second.text()
    );
    assert_eq!(p.api.received().len(), 1, "only the first reached OpenAI");
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_plan_tried_first_gives_way_to_an_api_key_when_it_cannot_answer() {
    let p = plan().await;
    p.api_key_behind_it().await;
    let ask = || {
        p.call(
            "/v1/chat/completions",
            false,
            chat("openai/gpt-6.2-sol", "Hi"),
        )
    };
    let counts = || (p.sent().len(), p.api.received().len());

    let r = ask().await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (1, 0), "the plan answers first");

    let r = p
        .call(
            "/v1/embeddings",
            false,
            json!({ "model": "openai/text-embedding-3-small", "input": "hi" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (1, 1), "the plan makes no embeddings");

    p.oauth.reply_with(Reply::UsageLimit);
    let r = ask().await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (2, 2), "the used-up plan gives way");
    let r = ask().await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (2, 3), "and waits");

    p.oauth.reply_with(Reply::UsageLimitAfterLargeStart);
    p.app.clock.advance(time::Duration::minutes(6));
    let r = p.turn("openai/gpt-6.2-sol", CODEX[0]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.text().contains("response.completed"), "{}", r.text());
    assert_eq!(
        counts(),
        (3, 4),
        "a plan that fails after it started its reply gives way too"
    );

    p.oauth.reply_with(Reply::Text);
    p.app.clock.advance(time::Duration::minutes(16));
    ask().await;
    assert_eq!(counts(), (4, 4), "after its wait the plan is back");

    p.app.clock.advance(time::Duration::minutes(56));
    p.oauth.set_fault(Fault::SignedOut);
    for answered in [5, 6] {
        let r = ask().await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(counts(), (4, answered), "a signed-out plan gives way");
    }
    p.app.clock.advance(time::Duration::minutes(6));
    let r = ask().await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (4, 7), "also once its wait is over");
    p.services.cleanup().await;
}

fn codex(name: &str, model: &str) -> Value {
    let path = kaeso_testkit::mock_provider::kpp_fixtures()
        .join("openai_responses/requests")
        .join(format!("{name}.json"));
    let mut body: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    body["model"] = json!(model);
    body
}

const CODEX_AGENTS: [&str; 2] = ["codex-subagent-encrypted-task", "codex-root-agent-messages"];

fn codex_changed_to(effort: &str, model: &str) -> Value {
    let mut body = codex("codex-named-openai-gpt", model);
    let input = body["input"].as_array_mut().unwrap();
    for item in input
        .iter_mut()
        .filter(|i| i["type"] == "configuration_update")
    {
        item["reasoning"]["effort"] = json!(effort);
    }
    body
}

// Codex keeps the thread's first effort in the request and says each later one in the
// conversation, which the plan's route refuses.
#[tokio::test]
async fn an_effort_changed_in_a_codex_thread_is_fitted_to_the_plans_model() {
    let p = plan().await;
    p.app
        .post(
            &format!("{}/models", p.base()),
            json!({ "provider": "openai", "model_id": "gpt-5" }),
            Some(&p.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    // `gpt-5` lists no level above `high`.
    for (model, effort, adapted) in [("gpt-5", "high", true), ("gpt-6.2-sol", "max", false)] {
        let body = codex_changed_to("max", &format!("openai/{model}"));
        let r = p.call("/v1/responses", false, body).await;
        assert_eq!(r.status, StatusCode::OK, "{model}: {}", r.text());
        let named = r.headers.get("kaeso-adapted");
        let named = named.is_some_and(|h| h.to_str().unwrap().contains("reasoning.effort"));
        assert_eq!(named, adapted, "{model}");

        let sent: Value = serde_json::from_slice(&p.sent().last().unwrap().body).unwrap();
        assert_eq!(sent["reasoning"]["effort"], effort, "{model}: {sent}");
        let input = sent["input"].as_array().unwrap();
        assert!(input.iter().all(|i| i["type"] != "configuration_update"));
    }
    p.services.cleanup().await;
}

// Codex writes `disabled` for its persistent mode, which is no level of the model.
#[tokio::test]
async fn codexs_persistent_mode_is_answered_by_the_plan_without_an_effort() {
    let p = plan().await;
    p.api_key_behind_it().await;
    let asked = p.api.received().len();
    let changed = codex_changed_to("disabled", "openai/gpt-6.2-sol");
    let mut from_the_start = codex("codex-additional-tools", "openai/gpt-6.2-sol");
    from_the_start["reasoning"]["effort"] = json!("disabled");
    for (n, body) in [changed, from_the_start].into_iter().enumerate() {
        let r = p.call("/v1/responses", false, body).await;
        assert_eq!(r.status, StatusCode::OK, "{n}: {}", r.text());
        let named = r.headers["kaeso-left-out"].to_str().unwrap();
        assert!(named.contains("reasoning.effort"), "{n}: {named}");
        assert_eq!(p.sent().len(), n + 1, "the plan answers");
        let sent: Value = serde_json::from_slice(&p.sent().last().unwrap().body).unwrap();
        assert_eq!(sent["reasoning"].get("effort"), None, "{n}: {sent}");
        let input = sent["input"].as_array().unwrap();
        assert!(input.iter().all(|i| i["type"] != "configuration_update"));
    }
    assert_eq!(p.api.received().len(), asked, "the API key isn't asked");
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_changed_effort_the_plans_model_does_not_know_goes_to_an_api_key() {
    let p = plan().await;
    let body = codex_changed_to("turbo", "openai/gpt-6.2-sol");
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(
        r.text().contains("`turbo` is not one of them"),
        "{}",
        r.text()
    );

    p.api_key_behind_it().await;
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(p.sent().is_empty(), "the plan was asked");
    let changes = |input: &[Value]| -> Vec<Value> {
        let changes = input.iter().filter(|i| i["type"] == "configuration_update");
        changes.cloned().collect()
    };
    let sent = changes(&input_of(p.api.received().last().unwrap()));
    assert_eq!(sent, changes(body["input"].as_array().unwrap()));
    p.expect_an_answer().await;
    assert_eq!(p.sent().len(), 1, "the plan isn't held for other requests");
    p.services.cleanup().await;
}

#[tokio::test]
async fn codex_agents_work_on_a_plan() {
    let p = plan().await;
    for name in CODEX_AGENTS {
        for stream in [true, false] {
            let mut body = codex(name, "openai/gpt-6.2-sol");
            body["stream"] = json!(stream);
            let r = p.call("/v1/responses", false, body.clone()).await;
            assert_eq!(r.status, StatusCode::OK, "{name}: {}", r.text());
            assert!(r.text().contains(HELLO), "{name}: {}", r.text());
            let adapted = r.headers["kaeso-adapted"].to_str().unwrap();
            assert!(adapted.contains("agent message amsg_"), "{adapted}");

            let sent: Value = serde_json::from_slice(&p.sent().last().unwrap().body).unwrap();
            let kinds: Vec<&str> = sent["input"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|i| i["type"].as_str())
                .collect();
            assert!(!kinds.contains(&"agent_message"), "{kinds:?}");
            assert_eq!(sent["input"][0], body["input"][0], "the tools as sent");
        }
    }
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_codex_session_with_agents_moves_from_the_plan_to_an_api_key_and_back() {
    let p = plan().await;
    p.api_key_behind_it().await;
    let counts = || (p.sent().len(), p.api.received().len());
    let body = codex("codex-root-agent-messages", "openai/gpt-6.2-sol");

    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (1, 0), "the plan answers first");

    p.oauth.reply_with(Reply::UsageLimit);
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (2, 1), "the used-up plan gives way");
    let sent: Value = serde_json::from_slice(&p.api.received().last().unwrap().body).unwrap();
    assert_eq!(
        sent["input"], body["input"],
        "an API key gets every item as sent"
    );
    assert!(r.headers.get("kaeso-adapted").is_none());

    p.oauth.reply_with(Reply::Text);
    p.app.clock.advance(time::Duration::minutes(6));
    let r = p.call("/v1/responses", false, body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(counts(), (3, 1), "after its wait the plan goes on");
    p.services.cleanup().await;
}

#[tokio::test]
async fn a_codex_session_with_agents_falls_back_to_another_provider_but_not_with_an_encrypted_task()
{
    let p = plan().await;
    p.alias_with_fallback("codex", 60).await;
    p.oauth.reply_with(Reply::UsageLimit);
    let task = codex("codex-subagent-encrypted-task", "codex");
    let r = p.call("/v1/responses", false, task).await;
    assert!(!r.status.is_success(), "{}", r.text());
    assert_eq!(p.api.received().len(), 0, "Claude can't read the task");

    let body = codex("codex-root-agent-messages", "codex");
    let r = p.call("/v1/responses", false, body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = p.api.received().last().unwrap().body.clone();
    let sent = String::from_utf8(sent.to_vec()).unwrap();
    for text in [
        "This message from /root/prices is encrypted",
        "Two of the 40 prices have no currency.",
    ] {
        assert!(sent.contains(text), "{sent}");
    }
    p.services.cleanup().await;
}

fn input_of(received: &kaeso_testkit::mock_provider::Received) -> Vec<Value> {
    let body: Value = serde_json::from_slice(&received.body).unwrap();
    body["input"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_codex_session_with_agents_moves_from_the_plan_to_grok_and_back() {
    // The encrypted message's `id`, as a call on the plan.
    const ENCRYPTED: &str = "call_amsg_019a0e5b-7c05-7000-8000-000000000001";
    let p = plan().await;
    let cookie = Some(p.owner.cookie.as_str());
    for (path, body) in [
        (
            format!("/orgs/{}/credentials", p.owner.org_id),
            json!({ "provider": "xai", "name": "Grok", "secret": "xai-test-credential-0010" }),
        ),
        (
            format!("{}/models", p.base()),
            json!({ "provider": "xai", "model_id": "grok-4.3" }),
        ),
    ] {
        let r = p.app.post(&path, body, cookie).await;
        r.expect_status(StatusCode::CREATED);
    }
    let gpt = "openai/gpt-6.2-sol";
    let mut body = codex("codex-root-agent-messages", gpt);
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());

    let task = codex("codex-subagent-encrypted-task", "xai/grok-4.3");
    let r = p.call("/v1/responses", false, task).await;
    // Codex shows a 400 at once and doesn't send the request again.
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let error = r.json()["error"]["message"].to_string();
    assert!(
        error.contains("Start the subagent on an OpenAI model"),
        "{error}"
    );
    assert_eq!(p.api.received().len(), 0, "Grok can't read the task");

    body["model"] = json!("xai/grok-4.3");
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let received = p.api.received();
    let kinds: Vec<Value> = input_of(received.last().unwrap())
        .iter()
        .map(|i| i["type"].clone())
        .collect();
    for openais in ["agent_message", "additional_tools"] {
        assert!(!kinds.contains(&json!(openais)), "{kinds:?}");
    }
    let sent: Value = serde_json::from_slice(&received.last().unwrap().body).unwrap();
    let tools = sent["tools"].to_string();
    assert!(tools.contains("spawn_agent"), "{tools}");

    // Codex adds Grok's items to the conversation, then the person switches back.
    let input = body["input"].as_array_mut().unwrap();
    let before = input.len();
    input.extend(
        sse(&r.text())
            .into_iter()
            .filter(|e| e["type"] == "response.output_item.done")
            .map(|e| e["item"].clone()),
    );
    assert!(input.len() > before, "{}", r.text());
    input.push(json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Thanks. Anything left?" }] }));
    body["model"] = json!(gpt);
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let theirs = |items: Vec<Value>| -> Vec<Value> {
        let agents = |i: &Value| {
            i["type"] == "agent_message"
                || i["call_id"] == ENCRYPTED
                || i.to_string().contains("Sender: /root/prices")
        };
        items.into_iter().filter(|i| !agents(i)).collect()
    };
    let original = body["input"].as_array().unwrap().clone();
    let on_the_plan = input_of(p.sent().last().unwrap());
    let carried = on_the_plan.iter().filter(|i| i["call_id"] == ENCRYPTED);
    assert_eq!(
        carried.map(|i| i["type"].clone()).collect::<Vec<_>>(),
        ["function_call", "function_call_output"],
        "the plan gets the encrypted message as a call"
    );
    assert_eq!(
        theirs(on_the_plan),
        theirs(original.clone()),
        "the plan gets everything but the agents' messages as Codex sent it"
    );

    p.api_key_behind_it().await;
    p.oauth.reply_with(Reply::UsageLimit);
    let r = p.call("/v1/responses", false, body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(input_of(p.api.received().last().unwrap()), original);
    p.services.cleanup().await;
}

#[tokio::test]
async fn an_input_the_plan_does_not_take_goes_to_an_api_key() {
    let p = plan().await;
    let mut body = codex("codex-hook-encrypted", "openai/gpt-6.2-sol");
    body["stream"] = json!(false);
    let r = p.call("/v1/responses", false, body.clone()).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let error = &r.json()["error"];
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("use an API key instead"),
        "{error}"
    );

    p.api_key_behind_it().await;
    let counts = || (p.sent().len(), p.api.received().len());
    for (sent, answered) in [(2, 1), (3, 2)] {
        let r = p.call("/v1/responses", false, body.clone()).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(counts(), (sent, answered));
    }
    p.expect_an_answer().await;
    assert_eq!(counts(), (4, 2), "the plan isn't held for other requests");
    p.services.cleanup().await;
}

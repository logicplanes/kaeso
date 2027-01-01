#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::v1::{Env, messages};
use http_body_util::BodyExt;
use kaeso_core::clock::Clock;
use serde_json::{Value, json};
use time::OffsetDateTime;
use tower::ServiceExt;

const SESSION: &str = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1";
const OTHER_SESSION: &str = "7a1d2c3b-0e4f-4a5b-8c6d-9e0f1a2b3c4d";
const PROMPT: &str = "0d6a9f6e-5b7f-4a0e-9a3c-6f1e2b8d4c21";
const AGENT: &str = "agent-7c2e";

async fn env() -> Env {
    let e = common::v1::env(None, None).await;
    // The middle of an hour: every request moves the clock by a second, and the timelines by hour
    // expect them all in one bucket.
    crate::videos::at(&e, time::macros::time!(12:30));
    e.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&e.app.state.pg)
        .await
        .unwrap();
    e
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn flush(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
    assert_eq!(env.app.state.logs.len(), 0, "the buffer drained");
}

/// A Claude Code request through the Messages API with these `x-claude-code-*` headers.
async fn send(env: &Env, headers: &[(&str, &str)]) {
    let mut req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json");
    for (name, value) in headers {
        req = req.header(format!("x-claude-code-{name}"), *value);
    }
    let req = req
        .body(Body::from(
            serde_json::to_vec(&messages("claude-haiku-4-5", "Hi")).unwrap(),
        ))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    env.app.clock.advance(time::Duration::seconds(1));
}

async fn get(env: &Env, path: &str) -> common::Resp {
    env.app
        .get(&format!("{}{path}", base(env)), &env.owner.cookie)
        .await
}

async fn data(env: &Env, path: &str) -> Vec<Value> {
    let r = get(env, path).await;
    assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
    r.body["data"].as_array().unwrap().clone()
}

/// The session above: a main turn and two turns of a subagent it started for one prompt, then a
/// compaction and a session title tied to no prompt; another session; and a request of no session.
async fn a_claude_code_session(env: &Env) {
    let session = ("session-id", SESSION);
    let prompt = ("prompt-id", PROMPT);
    send(env, &[session, prompt, ("request-class", "main")]).await;
    for _ in 0..2 {
        send(
            env,
            &[
                session,
                prompt,
                ("agent-id", AGENT),
                ("agent-type", "Explore"),
                ("request-class", "subagent"),
            ],
        )
        .await;
    }
    send(env, &[session, ("request-class", "compaction")]).await;
    send(env, &[session, ("request-class", "auxiliary")]).await;
    send(
        env,
        &[
            ("session-id", OTHER_SESSION),
            ("prompt-id", "b2c3d4e5-0000-4000-8000-000000000001"),
            ("request-class", "main"),
        ],
    )
    .await;
    send(env, &[]).await;
    flush(env).await;
}

#[tokio::test]
async fn the_request_log_keeps_a_client_sessions_ids_and_filters_by_them() {
    let env = env().await;
    a_claude_code_session(&env).await;

    let session = data(&env, &format!("/logs?client_session={SESSION}")).await;
    assert_eq!(session.len(), 5);
    let subagent = data(&env, &format!("/logs?client_agent={AGENT}")).await;
    assert_eq!(subagent.len(), 2);
    assert_eq!(
        subagent[0]["client_session"],
        json!({
            "id": SESSION,
            "prompt_id": PROMPT,
            "agent_id": AGENT,
            "parent_agent_id": null,
            "agent_type": "Explore",
            "request_class": "subagent",
        })
    );
    assert_eq!(
        data(&env, &format!("/logs?client_prompt={PROMPT}"))
            .await
            .len(),
        3,
        "the subagent's turns serve the prompt too"
    );
    let compaction = data(&env, "/logs?client_request_class=compaction").await;
    assert_eq!(compaction.len(), 1);
    assert_eq!(compaction[0]["client_session"]["prompt_id"], Value::Null);
    let all = data(&env, "/logs").await;
    assert_eq!(all.len(), 7);
    assert_eq!(
        all.iter().filter(|r| r["client_session"].is_null()).count(),
        1
    );

    let long = "a".repeat(129);
    for (query, param) in [
        (format!("client_session={long}"), "client_session"),
        ("client_prompt=caf%C3%A9".to_owned(), "client_prompt"),
        ("client_agent=".to_owned(), "client_agent"),
        (
            "client_request_class=Main".to_owned(),
            "client_request_class",
        ),
    ] {
        let r = get(&env, &format!("/logs?{query}")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param);
    }
}

#[tokio::test]
async fn values_that_are_not_ids_are_left_out_and_the_request_goes_through() {
    let env = env().await;
    let long = "p".repeat(129);
    send(
        &env,
        &[
            ("session-id", SESSION),
            ("prompt-id", &long),
            ("agent-id", "   "),
            ("request-class", "Not A Class"),
        ],
    )
    .await;
    send(&env, &[("prompt-id", PROMPT), ("request-class", "main")]).await;
    flush(&env).await;
    let rows = data(&env, "/logs").await;
    assert_eq!(rows.len(), 2);
    let kept: Vec<&Value> = rows.iter().map(|r| &r["client_session"]).collect();
    assert!(
        kept.contains(&&json!({
            "id": SESSION,
            "prompt_id": null,
            "agent_id": null,
            "parent_agent_id": null,
            "agent_type": null,
            "request_class": null,
        })),
        "{kept:?}"
    );
    assert!(kept.contains(&&Value::Null), "no session, nothing kept");
}

#[tokio::test]
async fn sessions_sum_their_requests_and_split_by_prompt_and_agent() {
    let env = env().await;
    a_claude_code_session(&env).await;
    let log = data(&env, &format!("/logs?client_session={SESSION}")).await;
    let tokens: u64 = log
        .iter()
        .map(|r| r["usage"]["input_tokens"].as_u64().unwrap())
        .sum();
    let cost: rust_decimal::Decimal = log
        .iter()
        .map(|r| {
            r["cost"]
                .as_str()
                .unwrap()
                .parse::<rust_decimal::Decimal>()
                .unwrap()
        })
        .sum();

    let sessions = data(&env, "/logs/sessions").await;
    let ids: Vec<&str> = sessions.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [OTHER_SESSION, SESSION], "latest request first");
    let s = &sessions[1];
    assert_eq!(s["session_id"], SESSION);
    assert_eq!(s["requests"], 5);
    assert_eq!(s["failed"], 0);
    assert_eq!(s["input_tokens"].as_u64().unwrap(), tokens);
    assert_eq!(
        s["cost"]
            .as_str()
            .unwrap()
            .parse::<rust_decimal::Decimal>()
            .unwrap(),
        cost
    );
    assert_eq!(s["cost_unknown"], 0);
    assert_eq!(s["currency"], "USD");
    assert_eq!(
        s["request_classes"],
        json!(["auxiliary", "compaction", "main", "subagent"])
    );
    assert_eq!(s["models"], json!(["claude-haiku-4-5"]));
    let span = |at: &Value| {
        OffsetDateTime::parse(
            at.as_str().unwrap(),
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap()
    };
    assert_eq!(
        span(&s["last_at"]) - span(&s["first_at"]),
        time::Duration::seconds(4)
    );
    let ended = log
        .iter()
        .map(|r| {
            span(&r["started_at"])
                + time::Duration::milliseconds(r["duration_ms"].as_i64().unwrap())
        })
        .max()
        .unwrap();
    assert_eq!(
        span(&s["ended_at"]),
        ended,
        "the last request to finish ends the session"
    );
    assert!(span(&s["ended_at"]) >= span(&s["last_at"]));

    let by_agent = data(
        &env,
        &format!("/logs/sessions?client_session={SESSION}&by=agent&sort=started"),
    )
    .await;
    let agents: Vec<(Value, Value, Value)> = by_agent
        .iter()
        .map(|a| {
            (
                a["id"].clone(),
                a["requests"].clone(),
                a["agent_type"].clone(),
            )
        })
        .collect();
    assert_eq!(
        agents,
        [
            (Value::Null, json!(3), Value::Null),
            (json!(AGENT), json!(2), json!("Explore")),
        ],
        "the main agent's turn, compaction and title, then the subagent's turns"
    );

    let by_prompt = data(
        &env,
        &format!("/logs/sessions?client_session={SESSION}&by=prompt&sort=started"),
    )
    .await;
    let prompts: Vec<(Value, Value)> = by_prompt
        .iter()
        .map(|p| (p["id"].clone(), p["requests"].clone()))
        .collect();
    assert_eq!(
        prompts,
        [(json!(PROMPT), json!(3)), (Value::Null, json!(2))],
        "the requests of no prompt come together"
    );

    let first = data(&env, "/logs/sessions?limit=1&sort=started").await;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["id"], SESSION);
    for (query, param) in [
        ("limit=0", "limit"),
        ("limit=501", "limit"),
        ("by=tag", "by"),
        ("sort=name", "sort"),
    ] {
        let r = get(&env, &format!("/logs/sessions?{query}")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{query}");
    }
}

#[tokio::test]
async fn usage_splits_by_client_session_and_the_export_names_it() {
    let env = env().await;
    let from = env.app.clock.now() - time::Duration::minutes(1);
    a_claude_code_session(&env).await;
    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let timeline = data(
        &env,
        &format!(
            "/usage/timeline?from={}&to={}&step=hour&group_by=client_session",
            rfc(from),
            rfc(from + time::Duration::hours(1))
        ),
    )
    .await;
    let mut groups: Vec<(String, u64)> = timeline
        .iter()
        .map(|b| {
            (
                b["key"].as_str().unwrap().to_owned(),
                b["requests"].as_u64().unwrap(),
            )
        })
        .collect();
    groups.sort();
    assert_eq!(
        groups,
        [
            (String::new(), 1),
            (SESSION.to_owned(), 5),
            (OTHER_SESSION.to_owned(), 1),
        ]
    );

    let req = Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?format=csv&client_agent={AGENT}",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let text = std::str::from_utf8(&body).unwrap();
    let mut lines = text.lines();
    assert!(lines.next().unwrap().ends_with(
        ",client_session,client_prompt,client_agent,client_parent_agent,client_agent_type,client_request_class,repository,branch,price_source,price_id,groups,chosen_model"
    ));
    // The line without its price source, price version, groups and chosen model.
    let row = lines.next().unwrap().rsplitn(5, ',').last().unwrap();
    assert!(
        row.ends_with(&format!(
            ",\"{SESSION}\",\"{PROMPT}\",\"{AGENT}\",\"\",\"Explore\",\"subagent\",\"\",\"\""
        )),
        "{text}"
    );
    assert_eq!(lines.count(), 1, "the subagent's other turn");
}

/// A request through the Messages API with these headers as sent.
async fn send_as(env: &Env, headers: &[(&str, &str)]) {
    let mut req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let req = req
        .body(Body::from(
            serde_json::to_vec(&messages("claude-haiku-4-5", "Hi")).unwrap(),
        ))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    env.app.clock.advance(time::Duration::seconds(1));
}

const CODEX_SESSION: &str = "01a2904e-510f-7c40-ae42-2273cb9fdbbd";
const OPENCODE_UA: &str = "opencode/1.19.6 ai-sdk/provider-utils/4.0.23 runtime/bun/1.4.4";

#[tokio::test]
async fn opencode_codex_and_any_harness_name_their_sessions_and_the_tool() {
    let env = env().await;
    let parent = ("x-opencode-parent-session-id", "ses_parent");
    send_as(
        &env,
        &[
            ("user-agent", OPENCODE_UA),
            ("x-opencode-session-id", "ses_parent"),
        ],
    )
    .await;
    for _ in 0..2 {
        send_as(
            &env,
            &[
                ("user-agent", OPENCODE_UA),
                ("x-opencode-session-id", "ses_child"),
                parent,
            ],
        )
        .await;
    }
    let meta = json!({"turn_id": "turn-1", "request_kind": "turn"}).to_string();
    send_as(
        &env,
        &[
            (
                "user-agent",
                "codex_cli_rs/0.179.0 (Debian 13.0.0; x86_64) xterm-256color",
            ),
            ("session-id", CODEX_SESSION),
            ("thread-id", CODEX_SESSION),
            ("x-codex-turn-metadata", &meta),
        ],
    )
    .await;
    send_as(
        &env,
        &[
            ("user-agent", "release-bot/1.0"),
            ("kaeso-session-id", "run-2026-12-20"),
            ("kaeso-prompt-id", "step-1"),
        ],
    )
    .await;
    flush(&env).await;

    let sessions = data(&env, "/logs/sessions").await;
    let of = |id: &str| sessions.iter().find(|s| s["id"] == id).unwrap().clone();
    assert_eq!(of("ses_parent")["requests"], 3);
    assert_eq!(of("ses_parent")["clients"], json!(["opencode"]));
    assert_eq!(of(CODEX_SESSION)["clients"], json!(["codex"]));
    assert_eq!(
        of("run-2026-12-20")["clients"],
        json!([]),
        "a client Kaeso doesn't know"
    );
    assert_eq!(
        of("run-2026-12-20")["other_clients"],
        json!(["release-bot"]),
        "goes by the name it gives itself"
    );
    assert_eq!(of("ses_parent")["other_clients"], json!([]));
    assert!(
        sessions.iter().all(|s| s["id"] != "ses_child"),
        "{sessions:?}"
    );

    let agents = data(&env, "/logs/sessions?by=agent&client_session=ses_parent").await;
    let child = agents.iter().find(|a| a["id"] == "ses_child").unwrap();
    assert_eq!(child["requests"], 2);
    assert_eq!(child["request_classes"], json!(["subagent"]));
    let prompts = data(
        &env,
        &format!("/logs/sessions?by=prompt&client_session={CODEX_SESSION}"),
    )
    .await;
    assert_eq!(prompts[0]["id"], "turn-1");
    assert_eq!(prompts[0]["request_classes"], json!(["main"]));
    let bot = data(&env, "/logs?client_prompt=step-1").await;
    assert_eq!(bot.len(), 1);
    assert_eq!(bot[0]["client"], "other");
}

const SHOP: &str = "git.example.com/acme/shop";

#[tokio::test]
async fn coding_tools_name_their_session_repository_and_branch_without_credentials_or_paths() {
    let env = env().await;
    let from = env.app.clock.now() - time::Duration::minutes(1);
    send_as(
        &env,
        &[
            (
                "user-agent",
                "opencode/1.19.6 ai-sdk/provider-utils/4.0.23 runtime/bun/1.4.4",
            ),
            ("x-opencode-session-id", "ses_d6f52909fffeX7FajsLlXsvVWb"),
            (
                "kaeso-repository",
                "https://ada:ghp_example@git.example.com/acme/shop.git",
            ),
            ("kaeso-branch", "feat/totals"),
        ],
    )
    .await;
    let meta = json!({
        "turn_id": "turn-1",
        "request_kind": "turn",
        "workspaces": {"/home/ada/src/shop": {
            "associated_remote_urls": {"origin": "git@git.example.com:acme/shop.git"},
        }},
    })
    .to_string();
    send_as(
        &env,
        &[
            (
                "user-agent",
                "codex_cli_rs/0.179.0 (Debian 13.0.0; x86_64) xterm-256color",
            ),
            ("session-id", CODEX_SESSION),
            ("thread-id", CODEX_SESSION),
            ("x-codex-turn-metadata", &meta),
        ],
    )
    .await;
    send_as(&env, &[]).await;
    flush(&env).await;

    let all = data(&env, "/logs").await;
    let text = serde_json::to_string(&all).unwrap();
    assert!(!text.contains("ghp_example"), "{text}");
    assert!(!text.contains("/home/ada"), "{text}");

    let shop = data(&env, &format!("/logs?repository={SHOP}")).await;
    assert_eq!(shop.len(), 2);
    let opencode = data(&env, "/logs?branch=feat/totals").await;
    assert_eq!(opencode.len(), 1);
    assert_eq!(opencode[0]["client"], "opencode");
    assert_eq!(opencode[0]["client_version"], "1.19.6");
    assert_eq!(opencode[0]["repository"], SHOP);
    assert_eq!(
        opencode[0]["client_session"]["id"],
        "ses_d6f52909fffeX7FajsLlXsvVWb"
    );
    let codex = data(&env, "/logs?client=codex").await;
    assert_eq!(codex[0]["repository"], SHOP);
    assert_eq!(codex[0]["branch"], Value::Null);
    assert_eq!(codex[0]["client_session"]["prompt_id"], "turn-1");
    assert_eq!(codex[0]["client_session"]["request_class"], "main");

    let sessions = data(&env, "/logs/sessions").await;
    let of = |id: &str| sessions.iter().find(|s| s["id"] == id).unwrap().clone();
    assert_eq!(
        of("ses_d6f52909fffeX7FajsLlXsvVWb")["clients"],
        json!(["opencode"])
    );
    assert_eq!(
        of("ses_d6f52909fffeX7FajsLlXsvVWb")["branches"],
        json!(["feat/totals"])
    );
    assert_eq!(of(CODEX_SESSION)["clients"], json!(["codex"]));
    assert_eq!(of(CODEX_SESSION)["repositories"], json!([SHOP]));

    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    for (by, want) in [
        ("repository", vec![(String::new(), 1), (SHOP.to_owned(), 2)]),
        (
            "branch",
            vec![(String::new(), 2), (format!("{SHOP}:feat/totals"), 1)],
        ),
    ] {
        let timeline = data(
            &env,
            &format!(
                "/usage/timeline?from={}&to={}&step=hour&group_by={by}",
                rfc(from),
                rfc(from + time::Duration::hours(1))
            ),
        )
        .await;
        let mut groups: Vec<(String, u64)> = timeline
            .iter()
            .map(|b| {
                (
                    b["key"].as_str().unwrap().to_owned(),
                    b["requests"].as_u64().unwrap(),
                )
            })
            .collect();
        groups.sort();
        assert_eq!(groups, want, "{by}");
    }

    let refused = get(&env, "/logs?repository=/home/ada/src/shop").await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.body["error"]["param"], "repository");

    let req = Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?format=csv&branch=feat/totals",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let text = std::str::from_utf8(&body).unwrap();
    // The line without what follows the branch.
    let row = text.lines().nth(1).unwrap().rsplitn(5, ',').last().unwrap();
    assert!(
        row.ends_with(&format!(",\"{SHOP}\",\"feat/totals\"")),
        "{text}"
    );
}

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::v1::{Answer, Env};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const SESSION: &str = "4e1f7a1c-2b3d-4c5e-8f9a-0b1c2d3e4f5a";
const OTHER: &str = "9a8b7c6d-5e4f-4a3b-8c2d-1e0f9a8b7c6d";

async fn env() -> Env {
    let e = common::v1::env(None, None).await;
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
    format!(
        "/orgs/{}/projects/{}/agent-protection",
        env.owner.org_id, env.project
    )
}

async fn protect(env: &Env, body: Value) -> common::Resp {
    env.app
        .call(
            Method::PATCH,
            &base(env),
            Some(body),
            Some(&env.owner.cookie),
        )
        .await
}

fn rules(repeats: (&str, u16), errors: (&str, u16), stalls: (&str, u16)) -> Value {
    json!({
        "repeats": { "action": repeats.0, "after": repeats.1 },
        "errors": { "action": errors.0, "after": errors.1 },
        "stalls": { "action": stalls.0, "after": stalls.1 },
        "bursts": { "action": "off", "per_minute": 60, "factor": 5 },
        "slow_seconds": 1,
    })
}

/// One agent step in `session`: the model called `call` with `args` and the client sends back
/// `result`, failed or not.
async fn step(
    env: &Env,
    session: Option<&str>,
    (call, args, result, failed): (&str, Value, &str, bool),
) -> Answer {
    let body = json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 18,
        "messages": [
            { "role": "user", "content": "Fix the failing build." },
            { "role": "assistant", "content": [
                { "type": "tool_use", "id": format!("toolu_{}", uuid::Uuid::now_v7().simple()), "name": call, "input": args },
            ] },
            { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_x", "content": result, "is_error": failed },
            ] },
        ],
    });
    next(env, session, body).await
}

async fn send(env: &Env, session: Option<&str>, mut body: Value) -> Answer {
    // The tool result names the call it answers.
    if let Some(id) = body["messages"][1]["content"][0]["id"]
        .as_str()
        .map(str::to_owned)
    {
        body["messages"][2]["content"][0]["tool_use_id"] = json!(id);
    }
    let mut req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json");
    if let Some(s) = session {
        req = req.header("x-claude-code-session-id", s);
    }
    let req = req
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    env.app.state.in_flight.settled().await;
    Answer {
        status,
        headers,
        body,
    }
}

/// A request a few seconds after the one before, as an agent sends them.
async fn next(env: &Env, session: Option<&str>, body: Value) -> Answer {
    let r = send(env, session, body).await;
    env.app.clock.advance(time::Duration::seconds(5));
    r
}

async fn prompt(env: &Env, session: Option<&str>, text: &str) -> Answer {
    next(
        env,
        session,
        json!({ "model": "claude-haiku-4-5", "max_tokens": 18, "messages": [{ "role": "user", "content": text }] }),
    )
    .await
}

async fn tripped(env: &Env, rule: &str) -> Vec<Value> {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
    let r = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/logs?agent_rule={rule}",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["data"].as_array().unwrap().clone()
}

#[tokio::test]
async fn protection_is_off_until_set_and_checks_what_it_is_sent() {
    let env = env().await;
    let r = env.app.get(&base(&env), &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["on"], false);
    assert_eq!(r.body["revision"], 0);
    assert_eq!(r.body["repeats"], json!({ "action": "off", "after": 8 }));
    assert_eq!(
        r.body["recommended"]["repeats"],
        json!({ "action": "stop", "after": 8 })
    );
    assert_eq!(
        r.body["recommended"]["stalls"],
        json!({ "action": "alert", "after": 8 })
    );
    assert_eq!(
        r.body["recommended"]["bursts"],
        json!({ "action": "slow", "per_minute": 60, "factor": 5 })
    );

    let r = protect(&env, rules(("stop", 2), ("off", 6), ("off", 8))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "repeats.after");
    let r = protect(&env, rules(("halt", 8), ("off", 6), ("off", 8))).await;
    assert_eq!(r.body["error"]["param"], "repeats.action");

    let r = protect(&env, rules(("stop", 8), ("alert", 6), ("off", 8))).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["on"], true);
    assert_eq!(r.body["revision"], 1);
    let stale = env
        .app
        .raw(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/platform/v1{}", base(&env)))
                .header(
                    "cookie",
                    format!("__Host-kaeso_session={}", env.owner.cookie),
                )
                .header("origin", common::ORIGIN)
                .header("content-type", "application/json")
                .header("if-match", "\"0\"")
                .body(Body::from(
                    serde_json::to_vec(&rules(("off", 8), ("off", 6), ("off", 8))).unwrap(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(
        stale.status,
        StatusCode::PRECONDITION_FAILED,
        "{:?}",
        stale.body
    );
    let audit = env
        .app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=agent_protection.update",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    let entries = audit.body["data"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{audit:?}");
    assert_eq!(entries[0]["after"]["repeats"]["action"], "stop");

    // A change names only what changes; `recommended` starts from Kaeso's settings.
    let r = protect(&env, json!({ "stalls": { "action": "slow" } })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["repeats"], json!({ "action": "stop", "after": 8 }));
    assert_eq!(r.body["errors"], json!({ "action": "alert", "after": 6 }));
    assert_eq!(r.body["stalls"], json!({ "action": "slow", "after": 8 }));
    let r = protect(
        &env,
        json!({ "recommended": true, "bursts": { "action": "off" } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut want = r.body["recommended"].clone();
    want["bursts"]["action"] = json!("off");
    for field in ["repeats", "errors", "stalls", "bursts", "slow_seconds"] {
        assert_eq!(r.body[field], want[field], "{field}");
    }
    let r = protect(&env, json!({ "errors": { "after": 2 } })).await;
    assert_eq!(r.body["error"]["param"], "errors.after");
    let r = protect(&env, json!({ "errors": { "times": 2 } })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "errors.times");
}

#[tokio::test]
async fn only_requests_in_a_session_read_the_projects_protection() {
    let env = env().await;
    assert_eq!(
        protect(&env, rules(("stop", 4), ("off", 6), ("off", 8)))
            .await
            .status,
        StatusCode::OK
    );
    let project = common::uuid(&env.project).to_string();
    let protection = &env.app.state.caches.agent_protection;
    for _ in 0..5 {
        let r = prompt(&env, None, "the same question").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    assert!(
        protection.cached(&project).await.is_none(),
        "a request outside a session read the project's agent protection"
    );
    let same = (
        "bash",
        json!({ "command": "make" }),
        "error: missing semicolon",
        false,
    );
    for _ in 0..4 {
        let r = step(&env, Some(SESSION), same.clone()).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    assert!(protection.cached(&project).await.is_some());
    let r = step(&env, Some(SESSION), same).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
}

#[tokio::test]
async fn a_session_repeating_the_same_step_is_stopped_and_only_it() {
    let env = env().await;
    assert_eq!(
        protect(&env, rules(("stop", 4), ("off", 6), ("off", 8)))
            .await
            .status,
        StatusCode::OK
    );
    let same = (
        "bash",
        json!({ "command": "make" }),
        "error: missing semicolon",
        false,
    );
    for _ in 0..4 {
        let r = step(&env, Some(SESSION), same.clone()).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    let r = step(&env, Some(SESSION), same.clone()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "Session stopped: it repeated the same tool calls 4 times; start a new session."
    );
    assert_eq!(
        step(&env, Some(OTHER), same.clone()).await.status,
        StatusCode::OK
    );
    assert_eq!(step(&env, None, same.clone()).await.status, StatusCode::OK);
    // Its refused retries say nothing of what the agent does: they trip nothing more.
    for _ in 0..3 {
        let r = step(&env, Some(SESSION), same.clone()).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    }
    let logged = tripped(&env, "repeats").await;
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert_eq!(
        logged[0]["agent_tripped"],
        json!([{ "rule": "repeats", "count": 4, "action": "stop" }])
    );
    assert_eq!(logged[0]["client_session"]["id"], SESSION);
    // A rule's stop lasts a day unless someone resumes the session first.
    env.app.clock.advance(time::Duration::hours(25));
    assert_eq!(
        step(&env, Some(SESSION), same.clone()).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn polling_with_changing_results_and_new_prompts_never_trip() {
    let env = env().await;
    assert_eq!(
        protect(&env, rules(("stop", 3), ("stop", 3), ("off", 8)))
            .await
            .status,
        StatusCode::OK
    );
    // A shape of normal agent work: the same wait-and-look command, each time with what changed.
    for i in 0..12 {
        let polled = format!("12:{i:02} build #{} running", 40 + i);
        let r = step(
            &env,
            Some(SESSION),
            (
                "bash",
                json!({ "command": "sleep 60; gh run view" }),
                &polled,
                false,
            ),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{i}: {}", r.text());
        env.app.clock.advance(time::Duration::seconds(60));
    }
    // The same step after a new prompt starts a new run each time.
    let same = ("bash", json!({ "command": "make" }), "ok", false);
    for _ in 0..4 {
        assert_eq!(
            step(&env, Some(SESSION), same.clone()).await.status,
            StatusCode::OK
        );
        assert_eq!(
            step(&env, Some(SESSION), same.clone()).await.status,
            StatusCode::OK
        );
        assert_eq!(
            prompt(&env, Some(SESSION), "Next task.").await.status,
            StatusCode::OK
        );
    }
    assert!(tripped(&env, "repeats").await.is_empty());
}

#[tokio::test]
async fn the_same_error_again_and_again_alerts_those_who_manage_limits() {
    let env = env().await;
    assert_eq!(
        protect(&env, rules(("off", 8), ("alert", 3), ("off", 8)))
            .await
            .status,
        StatusCode::OK
    );
    for file in ["a.rs", "b.rs", "c.rs", "d.rs"] {
        let r = step(
            &env,
            Some(SESSION),
            ("read", json!({ "path": file }), "permission denied", true),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    env.app.wait_for_mail("owner@example.com", 1).await;
    env.app.state.mailer.flush().await;
    let mail = env
        .app
        .mail
        .to("owner@example.com")
        .into_iter()
        .find(|m| m.subject.contains("agent session"))
        .unwrap();
    assert!(
        mail.text.contains("got the same error 3 times in a row"),
        "{}",
        mail.text
    );
    assert!(mail.text.contains(SESSION), "{}", mail.text);
    let logged = tripped(&env, "errors").await;
    assert_eq!(logged[0]["agent_tripped"][0]["action"], "alert");
}

#[tokio::test]
async fn replies_that_add_nothing_trip_only_in_quick_succession() {
    let env = env().await;
    assert_eq!(
        protect(&env, rules(("off", 8), ("off", 6), ("alert", 4)))
            .await
            .status,
        StatusCode::OK
    );
    // The mock answers "Hi" the same way every time; minutes apart, as an agent waiting on a
    // person, they are no stall.
    for _ in 0..5 {
        assert_eq!(
            prompt(&env, Some(SESSION), "Hi").await.status,
            StatusCode::OK
        );
        env.app.clock.advance(time::Duration::minutes(3));
    }
    assert!(tripped(&env, "stalls").await.is_empty());
    for _ in 0..4 {
        assert_eq!(
            prompt(&env, Some(SESSION), "Hi").await.status,
            StatusCode::OK
        );
    }
    let logged = tripped(&env, "stalls").await;
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert_eq!(logged[0]["agent_tripped"][0]["count"], 4);
}

#[tokio::test]
async fn a_burst_far_above_the_sessions_own_minutes_slows_it_down() {
    let env = env().await;
    let mut body = rules(("off", 8), ("off", 6), ("off", 8));
    body["bursts"] = json!({ "action": "slow", "per_minute": 10, "factor": 3 });
    assert_eq!(protect(&env, body).await.status, StatusCode::OK);
    use kaeso_core::clock::Clock;
    let start = env.app.clock.now();
    let whole = time::Duration::seconds(60 - i64::from(start.second()));
    env.app.clock.advance(whole);
    for _ in 0..6 {
        for t in ["one", "two"] {
            assert_eq!(prompt(&env, Some(SESSION), t).await.status, StatusCode::OK);
        }
        env.app.clock.advance(time::Duration::seconds(50));
    }
    for i in 0..10 {
        let r = send(
            &env,
            Some(SESSION),
            json!({ "model": "claude-haiku-4-5", "max_tokens": 18, "messages": [{ "role": "user", "content": format!("burst {i}") }] }),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
    }
    let logged = tripped(&env, "bursts").await;
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert_eq!(logged[0]["agent_tripped"][0]["action"], "slow");
    let started = std::time::Instant::now();
    assert_eq!(
        prompt(&env, Some(SESSION), "after").await.status,
        StatusCode::OK
    );
    assert!(
        started.elapsed() >= Duration::from_millis(900),
        "{:?}",
        started.elapsed()
    );
    let quick = std::time::Instant::now();
    assert_eq!(
        prompt(&env, Some(OTHER), "after").await.status,
        StatusCode::OK
    );
    assert!(quick.elapsed() < Duration::from_millis(900));
}

// Synthetic long sessions of coding agents, shaped like normal work: per request the seconds
// since the one before, and for its step, its failed results and its reply 0 for none (an empty
// reply), 1 for the same as the request before and 2 for anything else. They poll with the same
// command (new results each time), repeat a step up to 3 times, hit the same error twice, send up
// to 3 replies that add nothing in quick succession and up to 9 hours apart, pause for hours, and
// burst to 20 requests in a minute, several times their usual minute.
fn shapes(seed: u64) -> Vec<Vec<(i64, u8, u8, u8)>> {
    let mut x = seed;
    let mut next = move |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    (0..12)
        .map(|_| {
            let mut s = Vec::new();
            while s.len() < 600 {
                match next(20) {
                    0 => {
                        s.push((2 + next(5) as i64, 2, 0, 2));
                        s.extend((0..1 + next(2)).map(|_| (2 + next(5) as i64, 1, 0, 2)));
                    }
                    1 => s.extend([
                        (3 + next(10) as i64, 2, 2, 2),
                        (3 + next(10) as i64, 2, 1, 2),
                    ]),
                    2 => {
                        s.push((5 + next(30) as i64, 2, 0, 2));
                        s.extend((0..1 + next(2)).map(|_| (5 + next(30) as i64, 2, 0, 1)));
                    }
                    3 => s.extend((0..1 + next(9)).map(|_| (180 + next(1300) as i64, 0, 0, 1))),
                    4 => s.push((3600 + next(30_000) as i64, 0, 0, 2)),
                    5 => s.extend((0..10 + next(10)).map(|_| (next(3) as i64, 2, 0, 2))),
                    6 => s.extend((0..3 + next(6)).map(|_| (60 + next(900) as i64, 2, 0, 2))),
                    _ => s.push((2 + next(60) as i64, 2, 0, 2)),
                }
            }
            s
        })
        .collect()
}

#[tokio::test]
async fn long_sessions_shaped_like_normal_work_trip_no_recommended_rule() {
    use kaeso_core::agent_protection::{Action, Protection};
    use kaeso_core::limits::SessionKey;
    use kaeso_server::services::agent_protection::{Inputs, count};
    let env = common::v1::env(None, None).await;
    let tight = {
        let mut p = Protection::RECOMMENDED;
        p.repeats = kaeso_core::agent_protection::InARow {
            action: Action::Stop,
            after: 6,
        };
        p.errors = kaeso_core::agent_protection::InARow {
            action: Action::Stop,
            after: 4,
        };
        p.stalls = kaeso_core::agent_protection::InARow {
            action: Action::Stop,
            after: 6,
        };
        p.bursts.per_minute = 40;
        p
    };
    let start = time::OffsetDateTime::now_utc();
    let mut requests = 0;
    for (n, session) in shapes(0x5eed_cafe).into_iter().enumerate() {
        for (rules, name) in [(Protection::RECOMMENDED, "recommended"), (tight, "tight")] {
            let key = SessionKey::of(&format!("{name}-{n}"), None, None);
            let owner = SessionKey::overflow(None, None);
            let mut now = start;
            let mut last = [0u64; 3];
            let mut fresh = 0u64;
            let mut hex = |code: u8, slot: usize| -> String {
                match code {
                    0 => String::new(),
                    1 => format!("{:016x}", last[slot]),
                    _ => {
                        fresh += 1;
                        last[slot] = fresh;
                        format!("{fresh:016x}")
                    }
                }
            };
            for &(gap, step, error, reply) in &session {
                now += time::Duration::seconds(gap);
                let inputs = Inputs {
                    step: hex(step, 0),
                    step_error: hex(error, 1),
                    error: String::new(),
                    said: hex(reply, 2),
                };
                let tripped = count(&env.app.state, (&key, &owner), now, &rules, &inputs)
                    .await
                    .unwrap();
                assert!(
                    tripped.is_empty(),
                    "session {n} ({name}) tripped {tripped:?} at {gap},{step},{error},{reply}"
                );
                requests += 1;
            }
        }
    }
    assert!(requests > 10_000, "{requests}");
}

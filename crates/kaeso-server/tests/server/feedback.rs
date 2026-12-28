#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::v1::{Env, call, messages};
use kaeso_store::clickhouse::feedback as store;
use serde_json::{Value, json};

async fn env() -> Env {
    let e = common::v1::env(None, Some(&[])).await;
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
}

async fn request(env: &Env, text: &str) -> String {
    let r = call(
        env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", text)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r.header("kaeso-request-id").unwrap().to_owned()
}

async fn send(env: &Env, key: &str, body: Value) -> (StatusCode, Value) {
    let r = call(env, "/v1/feedback", Some(key), false, Some(body)).await;
    (r.status, r.json())
}

async fn scores(env: &Env, id: &str, cookie: &str) -> Value {
    let r = env
        .app
        .get(&format!("{}/logs/{id}/feedback", base(env)), cookie)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["data"].clone()
}

fn names(list: &Value) -> Vec<(String, f64)> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_owned(),
                f["score"].as_f64().unwrap(),
            )
        })
        .collect()
}

async fn ids(env: &Env, query: &str) -> Vec<String> {
    let r = env
        .app
        .get(&format!("{}/logs{query}", base(env)), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect()
}

async fn export(env: &Env, query: &str) -> String {
    let req = axum::http::Request::builder()
        .uri(format!("/platform/v1{}/logs/export{query}", base(env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    String::from_utf8(body.to_vec()).unwrap()
}

#[tokio::test]
async fn an_app_scores_its_request_and_a_score_with_the_same_name_replaces_the_first() {
    let env = env().await;
    let id = request(&env, "Is this helpful?").await;

    // The log entry is still waiting to be written: an app scores a reply as soon as it has it.
    let (status, body) = send(&env, &env.key, json!({ "request_id": id, "score": 0.25 })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (
            &body["object"],
            &body["request_id"],
            &body["name"],
            &body["score"]
        ),
        (
            &json!("feedback"),
            &json!(id),
            &json!("score"),
            &json!(0.25)
        )
    );
    flush(&env).await;

    env.app.clock.advance(time::Duration::seconds(1));
    let (status, body) = send(
        &env,
        &env.key,
        json!({ "request_id": id, "score": true, "name": "helpful", "comment": "Exactly right", "user": "user-4821" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["score"], 1.0);
    let (status, _) = send(&env, &env.key, json!({ "request_id": id, "score": 0.75 })).await;
    assert_eq!(status, StatusCode::OK);

    let list = scores(&env, &id, &env.owner.cookie).await;
    assert_eq!(
        names(&list),
        [("helpful".to_owned(), 1.0), ("score".to_owned(), 0.75)]
    );
    let helpful = &list[0];
    assert_eq!(helpful["kind"], "boolean");
    assert_eq!(helpful["comment"], "Exactly right");
    assert_eq!(helpful["user"], "user-4821");
    assert_eq!(helpful["author_kind"], "key");
    assert!(helpful["author_id"].as_str().unwrap().starts_with("key_"));
    assert_eq!(list[1]["kind"], "number");
    assert_eq!(list[1]["comment"], Value::Null);

    let entry = env
        .app
        .get(&format!("{}/logs/{id}", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(entry.body["feedback"], list);
    let listed = env
        .app
        .get(&format!("{}/logs", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(listed.body["data"][0]["feedback"], list);
}

#[tokio::test]
async fn a_request_is_scored_while_its_log_entry_is_being_written() {
    let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut url = url::Url::parse(&kaeso_testkit::services::clickhouse_url()).unwrap();
    let upstream = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port_or_known_default().unwrap()
    );
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(proxy.local_addr().unwrap().port()))
        .unwrap();
    let held = tokio::spawn(crate::logs::hold_the_first_log_insert(proxy, upstream));
    let env = common::v1::env(None, Some(&[("KAESO_CLICKHOUSE_URL", url.as_str())])).await;
    let state = &env.app.state;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    let id = request(&env, "Scored while it is written").await;
    state.in_flight.settled().await;
    let rows = state.logs.len();
    assert!(rows > 0);
    // The writer takes the request's log entry, and ClickHouse never answers its insert.
    let writer = {
        let state = state.clone();
        tokio::spawn(async move {
            kaeso_server::services::logs::flush_within(&state, Duration::from_secs(4)).await
        })
    };
    common::eventually("the writer took the rows", || async {
        state.logs.is_empty()
    })
    .await;

    let (status, body) = send(&env, &env.key, json!({ "request_id": id, "score": 0.5 })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let path = format!("{}/logs/{id}/feedback", base(&env));
    let r = env
        .app
        .post(
            &path,
            json!({ "score": true, "name": "helpful" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let list = scores(&env, &id, &env.owner.cookie).await;
    assert_eq!(
        names(&list),
        [("helpful".to_owned(), 1.0), ("score".to_owned(), 0.5)]
    );
    assert!(
        !writer.is_finished(),
        "the entry was still being written while it was scored"
    );

    assert_eq!(writer.await.unwrap().unwrap(), 0);
    assert_eq!(state.logs.len(), rows, "the entry is queued again");
    env.app.clock.advance(time::Duration::seconds(1));
    let (status, body) = send(&env, &env.key, json!({ "request_id": id, "score": 0.75 })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    flush(&env).await;
    assert_eq!(state.logs.held(), 0);
    let list = scores(&env, &id, &env.owner.cookie).await;
    assert_eq!(
        names(&list),
        [("helpful".to_owned(), 1.0), ("score".to_owned(), 0.75)]
    );
    held.abort();
}

#[tokio::test]
async fn feedback_an_app_cannot_send_is_refused_in_openais_error_format_naming_the_field() {
    let env = env().await;
    let id = request(&env, "Hi").await;
    flush(&env).await;
    for (body, param) in [
        (json!({ "request_id": id, "score": 1.5 }), "score"),
        (json!({ "request_id": id, "score": -0.1 }), "score"),
        (json!({ "request_id": id }), "score"),
        (json!({ "request_id": id, "score": "good" }), "score"),
        (
            json!({ "request_id": id, "score": 1, "name": "Not A Name" }),
            "name",
        ),
        (json!({ "request_id": id, "score": 1, "name": 7 }), "name"),
        (
            json!({ "request_id": id, "score": 1, "comment": "x".repeat(2001) }),
            "comment",
        ),
        (
            json!({ "request_id": id, "score": 1, "user": "x".repeat(257) }),
            "user",
        ),
        (
            json!({ "request_id": id, "score": 1, "extra": true }),
            "extra",
        ),
        (json!({ "score": 1 }), "request_id"),
        (
            json!({ "request_id": "not-an-id", "score": 1 }),
            "request_id",
        ),
    ] {
        let (status, answer) = send(&env, &env.key, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert_eq!(answer["error"]["type"], "invalid_request_error");
        assert_eq!(answer["error"]["param"], param, "{answer}");
    }
    let r = call(
        &env,
        "/v1/feedback",
        Some(&env.key),
        false,
        Some(json!([1])),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        r.json()["error"]["message"],
        "The body must be a JSON object."
    );

    // An id from long ago is simply unknown; a young one may still be on its way to the log.
    let old = kaeso_core::id::RequestId::from_uuid(uuid::Uuid::new_v7(uuid::Timestamp::from_unix(
        uuid::NoContext,
        1_700_000_000,
        0,
    )));
    let r = call(
        &env,
        "/v1/feedback",
        Some(&env.key),
        false,
        Some(json!({ "request_id": old.to_string(), "score": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "request_id");
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert_eq!(r.header("retry-after"), None);
    let young = kaeso_core::id::RequestId::new().to_string();
    let r = call(
        &env,
        "/v1/feedback",
        Some(&env.key),
        false,
        Some(json!({ "request_id": young, "score": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(r.header("x-should-retry"), Some("true"));
    assert_eq!(r.header("retry-after"), Some("1"));
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("yet; send the score once its reply has ended."),
        "{}",
        r.text()
    );

    let r = call(
        &env,
        "/v1/feedback",
        None,
        false,
        Some(json!({ "request_id": id, "score": 1 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(
        scores(&env, &id, &env.owner.cookie)
            .await
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn sending_the_same_score_again_changes_nothing_but_its_time() {
    let env = env().await;
    let id = request(&env, "Hi").await;
    flush(&env).await;
    let body = json!({ "request_id": id, "score": 0.5, "name": "accuracy", "comment": "Close" });
    let (status, first) = send(&env, &env.key, body.clone()).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["kind"], "number");
    // Nanoseconds the stored microseconds drop: the answer must say what a later read says.
    env.app
        .clock
        .advance(time::Duration::nanoseconds(5_000_000_789));
    let (status, again) = send(&env, &env.key, body).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_ne!(first["updated_at"], again["updated_at"]);
    let list = scores(&env, &id, &env.owner.cookie).await;
    assert_eq!(names(&list), [("accuracy".to_owned(), 0.5)]);
    assert_eq!(list[0]["comment"], "Close");
    assert_eq!(list[0]["updated_at"], again["updated_at"]);
}

#[tokio::test]
async fn the_request_log_filters_by_score_and_exports_scores() {
    let env = env().await;
    let good = request(&env, "good").await;
    env.app.clock.advance(time::Duration::seconds(1));
    let bad = request(&env, "bad").await;
    env.app.clock.advance(time::Duration::seconds(1));
    let unscored = request(&env, "unscored").await;
    flush(&env).await;
    for (id, name, score) in [
        (&good, "helpful", json!(true)),
        (&good, "accuracy", json!(0.9)),
        (&bad, "helpful", json!(false)),
    ] {
        let (status, body) = send(
            &env,
            &env.key,
            json!({ "request_id": id, "score": score, "name": name }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    assert_eq!(
        ids(&env, "").await,
        [unscored.clone(), bad.clone(), good.clone()]
    );
    let listed = env
        .app
        .get(&format!("{}/logs", base(&env)), &env.owner.cookie)
        .await
        .body;
    assert_eq!(
        ids(&env, "?feedback=helpful").await,
        [bad.clone(), good.clone()]
    );
    assert_eq!(ids(&env, "?feedback=accuracy").await, [good.as_str()]);
    assert_eq!(
        ids(&env, "?feedback=helpful&min_score=0.5").await,
        [good.as_str()]
    );
    assert_eq!(
        ids(&env, "?feedback=helpful&max_score=0.5").await,
        [bad.as_str()]
    );
    assert_eq!(ids(&env, "?max_score=0").await, [bad.as_str()]);
    assert_eq!(ids(&env, "?min_score=0.8").await, [good.as_str()]);
    assert!(ids(&env, "?feedback=unused").await.is_empty());
    let started = |id: &str| {
        let entry = &listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == id)
            .unwrap()["started_at"];
        entry.as_str().unwrap().replace('+', "%2B")
    };
    assert_eq!(
        ids(
            &env,
            &format!(
                "?feedback=helpful&from={}&to={}",
                started(&bad),
                started(&unscored)
            )
        )
        .await,
        [bad.as_str()],
        "a score counts only inside the range its request started in"
    );
    for (query, param) in [
        ("?min_score=2", "min_score"),
        ("?max_score=-1", "max_score"),
        ("?feedback=Not%20A%20Name", "feedback"),
    ] {
        let r = env
            .app
            .get(&format!("{}/logs{query}", base(&env)), &env.owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        assert_eq!(r.body["error"]["param"], param);
    }

    let csv = export(&env, "?format=csv").await;
    let mut lines = csv.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .ends_with(",reasoning_effort,feedback,prompt,prompt_version,eval_run,route_labels,routed_for,client_session,client_prompt,client_agent,client_parent_agent,client_agent_type,client_request_class,repository,branch,price_source,price_id,groups,chosen_model")
    );
    // A request's line without its price source, price version, groups and chosen model.
    let of = |id: &str| {
        let line = csv.lines().find(|l| l.contains(id)).unwrap();
        line.rsplitn(5, ',').last().unwrap().to_owned()
    };
    assert!(
        of(&good).ends_with(
            ",\"accuracy=0.9, helpful=1\",\"\",,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\""
        ),
        "{csv}"
    );
    assert!(
        of(&bad).ends_with(
            ",\"helpful=0\",\"\",,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\""
        ),
        "{csv}"
    );
    assert!(
        of(&unscored)
            .ends_with(",\"\",\"\",,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\""),
        "{csv}"
    );

    let only_bad = export(&env, "?feedback=helpful&max_score=0").await;
    let exported: Vec<Value> = only_bad
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0]["id"], bad.as_str());
    assert_eq!(exported[0]["feedback"][0]["name"], "helpful");
    assert_eq!(exported[0]["feedback"][0]["score"], 0.0);
}

#[tokio::test]
async fn members_score_and_unscore_requests_only_with_the_right_and_each_change_is_audited() {
    let env = env().await;
    let id = request(&env, "Hi").await;
    flush(&env).await;
    let path = format!("{}/logs/{id}/feedback", base(&env));
    let (viewer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "viewer@example.com", "preset": "member" }),
        "Viewer",
    )
    .await;
    let (dev, dev_id) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "dev@example.com", "preset": "developer" }),
        "Developer",
    )
    .await;

    let r = env
        .app
        .post(&path, json!({ "score": 1 }), Some(&viewer))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(r.body["error"]["right"], "logs.feedback.manage");

    let r = env
        .app
        .post(
            &path,
            json!({ "score": false, "name": "accuracy", "comment": "Wrong year" }),
            Some(&dev),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (&r.body["name"], &r.body["score"], &r.body["kind"]),
        (&json!("accuracy"), &json!(0.0), &json!("boolean"))
    );
    assert_eq!(r.body["author_kind"], "user");
    assert_eq!(r.body["author_id"], dev_id.as_str());

    for (body, param) in [
        (json!({ "score": 3 }), "score"),
        (json!({ "score": 1, "name": "" }), "name"),
    ] {
        let r = env.app.post(&path, body, Some(&dev)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        assert_eq!(r.body["error"]["param"], param);
    }
    let missing = format!(
        "{}/logs/req_01m7h88803ep3sk3rt84ynzy2c/feedback",
        base(&env)
    );
    let r = env
        .app
        .post(&missing, json!({ "score": 1 }), Some(&dev))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    assert_eq!(
        env.app.get(&missing, &dev).await.status,
        StatusCode::NOT_FOUND
    );

    // A viewer sees scores but not prompts and outputs, so not the comment either.
    let seen = scores(&env, &id, &viewer).await;
    assert_eq!(names(&seen), [("accuracy".to_owned(), 0.0)]);
    assert_eq!(seen[0]["comment"], Value::Null);
    assert_eq!(scores(&env, &id, &dev).await[0]["comment"], "Wrong year");
    let entry = env
        .app
        .get(&format!("{}/logs/{id}", base(&env)), &viewer)
        .await;
    assert_eq!(entry.body["feedback"][0]["comment"], Value::Null);

    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{path}/accuracy"),
            None,
            Some(&viewer),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(r.body["error"]["right"], "logs.feedback.manage");
    env.app.clock.advance(time::Duration::seconds(1));
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{path}/accuracy"),
            None,
            Some(&dev),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    assert!(scores(&env, &id, &dev).await.as_array().unwrap().is_empty());
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{path}/accuracy"),
            None,
            Some(&dev),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);

    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=logs.feedback", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["logs.feedback_delete", "logs.feedback_set"]);
}

#[tokio::test]
async fn a_request_is_scored_and_read_only_inside_its_own_org_and_project() {
    let env = env().await;
    let id = request(&env, "Hi").await;
    flush(&env).await;
    let (status, _) = send(&env, &env.key, json!({ "request_id": id, "score": 1 })).await;
    assert_eq!(status, StatusCode::OK);

    let other_org = env
        .app
        .post(
            "/me/orgs",
            json!({ "name": "Other" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let elsewhere = [
        (
            other_org.clone(),
            common::create_project(&env.app, &other_org, &env.owner.cookie, "Theirs").await,
        ),
        (
            env.owner.org_id.clone(),
            common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Second").await,
        ),
    ];
    for (org, project) in &elsewhere {
        let there = format!("/orgs/{org}/projects/{project}");
        let key = env
            .app
            .post(
                &format!("{there}/keys"),
                json!({ "name": "app" }),
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED)
            .body["secret"]
            .as_str()
            .unwrap()
            .to_owned();
        let (status, answer) = send(&env, &key, json!({ "request_id": id, "score": 0 })).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");

        let path = format!("{there}/logs/{id}/feedback");
        let r = env.app.get(&path, &env.owner.cookie).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
        let r = env
            .app
            .post(&path, json!({ "score": 0 }), Some(&env.owner.cookie))
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
        let r = env
            .app
            .call(
                Method::DELETE,
                &format!("{path}/score"),
                None,
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
        let r = env
            .app
            .get(&format!("{there}/logs?min_score=0"), &env.owner.cookie)
            .await;
        assert_eq!(r.body["data"], json!([]), "{:?}", r.body);
    }
    assert_eq!(
        names(&scores(&env, &id, &env.owner.cookie).await),
        [("score".to_owned(), 1.0)]
    );
}

#[tokio::test]
async fn a_score_is_kept_as_long_as_its_request_and_deleted_with_it() {
    let env = env().await;
    let id = request(&env, "Hi").await;
    flush(&env).await;
    let (status, _) = send(&env, &env.key, json!({ "request_id": id, "score": 1 })).await;
    assert_eq!(status, StatusCode::OK);

    let ch = env.app.state.clickhouse.as_ref().unwrap();
    let (org, project, request) = (
        common::uuid(&env.owner.org_id),
        common::uuid(&env.project),
        common::uuid(&id),
    );
    let logged = kaeso_store::clickhouse::logs::get(ch, org, project, request)
        .await
        .unwrap()
        .unwrap();
    let kept = store::of_requests(ch, org, project, &[request])
        .await
        .unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].expires_at, logged.expires_at);
    assert_eq!(kept[0].started_at, logged.started_at);

    let rfc = |t: time::OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let r = env
        .app
        .post(
            &format!("/orgs/{}/logs/deletions", env.owner.org_id),
            json!({
                "from": rfc(logged.started_at - time::Duration::minutes(1)),
                "to": rfc(logged.started_at + time::Duration::minutes(1)),
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    kaeso_server::services::logs::run_jobs(&env.app.state)
        .await
        .unwrap();
    common::eventually("the score is deleted with its request", || async {
        store::of_requests(ch, org, project, &[request])
            .await
            .unwrap()
            .is_empty()
    })
    .await;
}

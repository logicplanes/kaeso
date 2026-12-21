#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;
use crate::limits::{MOCK_OUTPUT_TOKENS, TOKENS, base, capped, limits_of};

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Env, call, messages};
use serde_json::{Value, json};

fn org_path(env: &Env) -> String {
    format!("/orgs/{}/limits", env.owner.org_id)
}

async fn org_limit(env: &Env, body: Value) -> Value {
    let r = env
        .app
        .post(&org_path(env), body, Some(&env.owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

async fn settle(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
}

async fn org_view(env: &Env, id: &str) -> common::Resp {
    env.app
        .get(&format!("{}/{id}", org_path(env)), &env.owner.cookie)
        .await
}

/// A second project with the same models and a key of its own.
async fn second_project(env: &Env) -> (String, String) {
    let project =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Support").await;
    let base = format!("/orgs/{}/projects/{project}", env.owner.org_id);
    for (provider, model) in [("anthropic", "claude-haiku-4-5"), ("openai", "gpt-4o")] {
        env.app
            .post(
                &format!("{base}/models"),
                json!({ "provider": provider, "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
    }
    let key = env
        .app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "support" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    (project, key)
}

async fn claude(env: &Env, key: &str) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(capped("Hi", MOCK_OUTPUT_TOKENS)),
    )
    .await
}

async fn gpt(env: &Env, key: &str) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(messages("gpt-4o", "Hi")),
    )
    .await
}

fn message(r: &Answer) -> String {
    r.json()["error"]["message"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn an_organization_budget_counts_every_projects_requests_and_refuses_in_each() {
    let env = common::v1::env(None, None).await;
    let (_, other) = second_project(&env).await;
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(claude(&env, &other).await.status, StatusCode::OK);
    settle(&env).await;
    // Its counter is rebuilt from both projects' usage.
    let lim = org_limit(
        &env,
        json!({ "kind": "token_budget", "period": "day", "amount": 2 * TOKENS }),
    )
    .await;
    let id = lim["id"].as_str().unwrap();
    assert_eq!(
        (&lim["projects"], &lim["models"], &lim["providers"]),
        (&json!([]), &json!([]), &json!([]))
    );
    assert_eq!(
        org_view(&env, id).await.body["used"],
        (2 * TOKENS).to_string()
    );

    for key in [&env.key, &other] {
        let r = claude(&env, key).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
        assert!(
            message(&r).starts_with(
                "Budget used up: the organization's daily token budget of 56 tokens; it resets at "
            ),
            "{}",
            message(&r)
        );
        let told = limits_of(&r);
        assert!(
            told.len() == 1 && told[0].starts_with("\"org.tokens.day\";limit=56;remaining=0;"),
            "{told:?}"
        );
    }
}

#[tokio::test]
async fn an_organization_limit_on_chosen_projects_and_models_counts_only_those() {
    let env = common::v1::env(None, None).await;
    let (other_project, other) = second_project(&env).await;
    let lim = org_limit(&env, json!({ "kind": "request_rate", "period": "minute", "amount": 1, "projects": [env.project], "models": ["anthropic/claude-haiku-4-5"] })).await;
    let id = lim["id"].as_str().unwrap();
    assert_eq!(lim["models"], json!(["anthropic/claude-haiku-4-5"]));
    assert_eq!(lim["projects"], json!([env.project]));

    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        message(&r)
            .contains("the organization's request rate of 1 requests per minute for this model"),
        "{}",
        message(&r)
    );
    assert_eq!(
        gpt(&env, &env.key).await.status,
        StatusCode::OK,
        "another model"
    );
    assert_eq!(
        claude(&env, &other).await.status,
        StatusCode::OK,
        "another project"
    );

    let listed = |query: String| {
        let env = &env;
        async move {
            let r = env
                .app
                .get(&format!("{}?{query}", org_path(env)), &env.owner.cookie)
                .await;
            assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
            r.body["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(listed(format!("project={}", env.project)).await, [id]);
    assert!(listed(format!("project={other_project}")).await.is_empty());
    assert_eq!(
        listed("model=anthropic/claude-haiku-4-5".into()).await,
        [id]
    );
    assert_eq!(listed("provider=anthropic".into()).await, [id]);
    assert!(listed("provider=openai".into()).await.is_empty());
}

#[tokio::test]
async fn every_limit_in_a_project_stays_within_the_organizations_that_count_it() {
    let env = common::v1::env(None, None).await;
    let (other_project, _) = second_project(&env).await;
    let org = org_limit(&env, json!({ "kind": "token_budget", "period": "month", "amount": 1000, "providers": ["anthropic"] })).await;
    let org_id = org["id"].as_str().unwrap();
    let project_limits = format!("{}/limits", base(&env));
    let r = env
        .app
        .post(
            &project_limits,
            json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 2000, "providers": ["anthropic"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "amount");
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("of the organization (1000)"),
        "{:?}",
        r.body
    );
    let r = env
        .app
        .post(
            &project_limits,
            json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 2000, "providers": ["openai"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::CREATED,
        "another provider: {:?}",
        r.body
    );
    let r = env
        .app
        .post(
            &project_limits,
            json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 500, "providers": ["anthropic"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);

    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/{org_id}", org_path(&env)),
            Some(json!({ "amount": 400 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "First lower the limits that allow more than this one: the project in Checkout (500)."
    );
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/{org_id}", org_path(&env)),
            Some(json!({ "amount": 400, "projects": [other_project] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "it no longer counts Checkout: {:?}",
        r.body
    );
    assert_eq!(r.body["projects"], json!([other_project]));
    assert_eq!(r.body["amount"], "400");
}

#[tokio::test]
async fn the_organization_limits_api_checks_what_it_is_sent() {
    let env = common::v1::env(None, None).await;
    for (body, param, said) in [
        (
            json!({ "kind": "token_budget", "period": "month", "amount": 10, "models": ["claude-haiku-4-5"] }),
            "models",
            "`claude-haiku-4-5` is not a model as `provider/model`, such as `openai/gpt-5.4`.",
        ),
        (
            json!({ "kind": "token_budget", "period": "month", "amount": 10, "models": ["nope/model"] }),
            "models",
            "No provider `nope` in this organization.",
        ),
        (
            json!({ "kind": "token_budget", "period": "month", "amount": 10, "providers": ["nope"] }),
            "providers",
            "No provider `nope` in this organization.",
        ),
        (
            json!({ "kind": "token_budget", "period": "month", "amount": 10, "projects": ["proj_00000000000000000000000000"] }),
            "projects",
            "No active project `proj_00000000000000000000000000` in this organization.",
        ),
        (
            json!({ "kind": "tool_call_rate", "period": "minute", "amount": 10, "providers": ["anthropic"] }),
            "providers",
            "A tool call rate counts every tool; name no models or providers.",
        ),
    ] {
        let r = env
            .app
            .post(&org_path(&env), body.clone(), Some(&env.owner.cookie))
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {:?}", r.body);
        assert_eq!(
            (&r.body["error"]["param"], &r.body["error"]["message"]),
            (&json!(param), &json!(said)),
            "{body}"
        );
    }
    let body = json!({ "kind": "spend_budget", "period": "month", "amount": "200", "providers": ["anthropic"] });
    let lim = org_limit(&env, body.clone()).await;
    let id = lim["id"].as_str().unwrap();
    assert_eq!(
        (&lim["currency"], &lim["description"]),
        (&json!("USD"), &json!("monthly spend budget of 200 USD"))
    );
    let r = env
        .app
        .post(&org_path(&env), body, Some(&env.owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);

    let stale = axum::http::Request::builder()
        .method(Method::PATCH)
        .uri(format!("/platform/v1{}/{id}", org_path(&env)))
        .header(
            axum::http::header::COOKIE,
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .header(axum::http::header::ORIGIN, common::ORIGIN)
        .header(axum::http::header::IF_MATCH, "\"7\"")
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(r#"{"amount":"150"}"#))
        .unwrap();
    let r = env.app.raw(stale).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_FAILED, "{:?}", r.body);
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/{id}", org_path(&env)),
            Some(json!({ "models": ["openai/gpt-4o"], "providers": [] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (&r.body["models"], &r.body["providers"]),
        (&json!(["openai/gpt-4o"]), &json!([]))
    );
    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=limit.update", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        audit.body["data"][0]["after"]["scope"]["models"],
        json!(["openai/gpt-4o"])
    );
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/{id}", org_path(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    assert_eq!(org_view(&env, id).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_models_an_organization_limit_offers_are_its_projects_models_once_each() {
    let env = common::v1::env(None, None).await;
    second_project(&env).await;
    let r = env
        .app
        .get(&format!("{}/models", org_path(&env)), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let models: Vec<&str> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["model"].as_str().unwrap())
        .collect();
    assert_eq!(
        models,
        [
            "anthropic/claude-haiku-4-5",
            "openai/gpt-4o",
            "openai/gpt-4o-mini",
            "openai/text-embedding-3-small"
        ]
    );
}

#[tokio::test]
async fn members_see_the_organizations_limits_only_with_their_right() {
    let env = common::v1::env(None, None).await;
    org_limit(
        &env,
        json!({ "kind": "token_budget", "period": "month", "amount": 1000 }),
    )
    .await;
    let (member, _) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "member@example.com", "role": "member" }),
        "Member",
    )
    .await;
    let r = env.app.get(&org_path(&env), &member).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let (auditor, _) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "auditor@example.com", "role": "auditor" }),
        "Auditor",
    )
    .await;
    let r = env.app.get(&org_path(&env), &auditor).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    let r = env
        .app
        .post(
            &org_path(&env),
            json!({ "kind": "token_budget", "period": "day", "amount": 10 }),
            Some(&auditor),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
}

#[tokio::test]
async fn a_soft_organization_budget_alerts_its_owners_and_admins() {
    let env = common::v1::env(None, None).await;
    let (_, other) = second_project(&env).await;
    org_limit(&env, json!({ "kind": "token_budget", "period": "month", "amount": 2 * TOKENS, "hard": false, "alert_thresholds": [50, 100] })).await;
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(claude(&env, &other).await.status, StatusCode::OK);
    assert_eq!(
        claude(&env, &other).await.status,
        StatusCode::OK,
        "soft: it only alerts"
    );
    assert_eq!(
        env.app
            .state
            .in_flight
            .end(std::time::Duration::from_secs(10))
            .await,
        0
    );
    env.app.state.mailer.flush().await;
    let alerts: Vec<_> = env
        .app
        .mail
        .to("owner@example.com")
        .into_iter()
        .filter(|m| m.subject.contains("monthly token budget"))
        .collect();
    assert_eq!(alerts.len(), 2, "{alerts:?}");
    assert!(
        alerts.iter().all(|m| m.text.contains("/limits")),
        "{alerts:?}"
    );
}

#[tokio::test]
async fn a_custom_provider_leaves_the_organizations_limits_with_it() {
    let env = common::v1::env(
        None,
        Some(&[(
            "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
            "127.0.0.0/8,::1/128",
        )]),
    )
    .await;
    let org = env.owner.org_id.clone();
    env.app
        .post(
            &format!("/orgs/{org}/custom-providers"),
            json!({ "id": "lab", "name": "Lab", "base_url": env.mock.base_url, "auth": "bearer", "generation": "openai_chat" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let only_lab = org_limit(
        &env,
        json!({ "kind": "request_rate", "period": "minute", "amount": 5, "providers": ["lab"] }),
    )
    .await;
    let lab_and_more = org_limit(&env, json!({ "kind": "request_rate", "period": "minute", "amount": 6, "providers": ["lab", "openai"], "models": ["lab/house"] })).await;
    env.app
        .call(
            Method::DELETE,
            &format!("/orgs/{org}/custom-providers/lab"),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(
        org_view(&env, only_lab["id"].as_str().unwrap())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let kept = org_view(&env, lab_and_more["id"].as_str().unwrap()).await;
    assert_eq!(
        (&kept.body["providers"], &kept.body["models"]),
        (&json!(["openai"]), &json!([]))
    );
}

#[tokio::test]
async fn changing_which_projects_a_budget_counts_counts_afresh() {
    let env = common::v1::env(None, None).await;
    let (other_project, other) = second_project(&env).await;
    for key in [&env.key, &other, &other] {
        assert_eq!(claude(&env, key).await.status, StatusCode::OK);
        settle(&env).await;
    }
    let both = json!([env.project, other_project]);
    let lim = org_limit(
        &env,
        json!({ "kind": "token_budget", "period": "day", "amount": 3 * TOKENS, "projects": both }),
    )
    .await;
    let id = lim["id"].as_str().unwrap();
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());

    // Without the other project, only this one's tokens count.
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/{id}", org_path(&env)),
            Some(json!({ "projects": [env.project] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["used"], TOKENS.to_string());
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    settle(&env).await;
    assert_eq!(
        org_view(&env, id).await.body["used"],
        (2 * TOKENS).to_string()
    );
    assert_eq!(
        claude(&env, &other).await.status,
        StatusCode::OK,
        "not counted any more"
    );
}

#[tokio::test]
async fn archived_projects_neither_hold_back_nor_block_an_organization_limit() {
    let env = common::v1::env(None, None).await;
    let (other_project, _) = second_project(&env).await;
    let other_limits = format!("/orgs/{}/projects/{other_project}/limits", env.owner.org_id);
    env.app
        .post(
            &other_limits,
            json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 2000 }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let chosen = org_limit(
        &env,
        json!({ "kind": "token_budget", "period": "month", "amount": 5000, "projects": [env.project, other_project] }),
    )
    .await;
    env.app
        .post(
            &format!(
                "/orgs/{}/projects/{other_project}/archive",
                env.owner.org_id
            ),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);

    // The archived project's 2000 no longer asks to be lowered first.
    org_limit(
        &env,
        json!({ "kind": "token_budget", "period": "month", "amount": 1000 }),
    )
    .await;
    // A limit that counts the archived project still takes other changes.
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/{}", org_path(&env), chosen["id"].as_str().unwrap()),
            Some(json!({ "amount": 4000, "projects": [env.project, other_project] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    // But it can't start counting another archived project.
    let r = env
        .app
        .post(
            &org_path(&env),
            json!({ "kind": "token_budget", "period": "day", "amount": 10, "projects": [other_project] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "projects");
}

#[tokio::test]
async fn one_organization_budget_per_provider_and_set_of_projects() {
    let env = common::v1::env(None, None).await;
    let (other_project, _) = second_project(&env).await;
    let budget = |projects: Value| json!({ "kind": "spend_budget", "period": "month", "amount": "100", "providers": ["anthropic"], "projects": projects });
    org_limit(&env, budget(json!([env.project]))).await;
    let other = org_limit(&env, budget(json!([other_project]))).await;
    let r = env
        .app
        .post(
            &org_path(&env),
            budget(json!([env.project])),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/{}", org_path(&env), other["id"].as_str().unwrap()),
            Some(json!({ "projects": [env.project] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn the_models_offered_are_those_of_the_projects_whose_catalogue_the_member_reads() {
    let env = common::v1::env(None, None).await;
    let (other_project, _) = second_project(&env).await;
    env.app
        .post(
            &format!("/orgs/{}/projects/{other_project}/models", env.owner.org_id),
            json!({ "provider": "anthropic", "model_id": "claude-sonnet-4-5" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let offered = |cookie: String| {
        let env = &env;
        async move {
            let r = env
                .app
                .get(&format!("{}/models", org_path(env)), &cookie)
                .await;
            assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
            r.body["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["model"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    assert!(
        offered(env.owner.cookie.clone())
            .await
            .contains(&"anthropic/claude-sonnet-4-5".to_owned())
    );
    let (billing, _) = common::join(
        &env.app,
        &env.owner,
        json!({
            "email": "billing@example.com",
            "role": "billing",
            "project_roles": [{ "project_id": env.project, "role": "viewer" }],
        }),
        "Billing",
    )
    .await;
    // Billing sees every project but reads only the catalogue of the one it is a viewer in, also
    // once that project is archived.
    let first = [
        "anthropic/claude-haiku-4-5",
        "openai/gpt-4o",
        "openai/gpt-4o-mini",
        "openai/text-embedding-3-small",
    ];
    assert_eq!(offered(billing.clone()).await, first);
    env.app
        .post(
            &format!(
                "/orgs/{}/projects/{}/archive",
                env.owner.org_id, env.project
            ),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(offered(billing).await, first);
}

/// Grace, a developer of the project with a key of her own, and a group of her and the owner.
async fn group_of_two(env: &Env) -> (String, String, String) {
    let (grace_cookie, grace) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "grace@example.com", "role": "developer" }),
        "Grace",
    )
    .await;
    let key = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project),
            json!({ "name": "grace" }),
            Some(&grace_cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let groups = format!("/orgs/{}/groups", env.owner.org_id);
    let group = env
        .app
        .post(
            &groups,
            json!({ "name": "Platform" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for user in [&env.owner.user_id, &grace] {
        env.app
            .call(
                Method::PUT,
                &format!("{groups}/{group}/members/{user}"),
                None,
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::OK);
    }
    (group, grace, key)
}

#[tokio::test]
async fn a_groups_limit_counts_its_members_together_or_each_on_their_own() {
    let env = common::v1::env(None, None).await;
    let (group, grace, grace_key) = group_of_two(&env).await;

    // Together: two requests a minute for both of them.
    let together = org_limit(
        &env,
        json!({ "group": group, "kind": "request_rate", "period": "minute", "amount": 2 }),
    )
    .await;
    assert_eq!(
        (&together["group"], &together["each_member"]),
        (&json!(group), &json!(false))
    );
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(claude(&env, &grace_key).await.status, StatusCode::OK);
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        message(&r)
            .starts_with("Rate limit reached: your group's request rate of 2 requests per minute"),
        "{}",
        message(&r)
    );
    let told = limits_of(&r);
    assert!(
        told.iter()
            .any(|t| t.starts_with("\"group.requests.minute\";limit=2;remaining=0;")),
        "{told:?}"
    );
    env.app
        .call(
            Method::DELETE,
            &format!("{}/{}", org_path(&env), together["id"].as_str().unwrap()),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::NO_CONTENT);

    // Each on their own: a request a minute for each of them.
    env.app.clock.advance(time::Duration::minutes(1));
    let each = org_limit(
        &env,
        json!({ "group": group, "each_member": true, "kind": "request_rate", "period": "minute", "amount": 1 }),
    )
    .await;
    assert_eq!(each["used"], Value::Null);
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(claude(&env, &grace_key).await.status, StatusCode::OK);
    let r = claude(&env, &grace_key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        limits_of(&r)
            .iter()
            .any(|t| t.starts_with("\"group_each.requests.minute\";limit=1;remaining=0;")),
        "{:?}",
        limits_of(&r)
    );

    // Out of the group, Grace's requests no longer count against it.
    env.app
        .call(
            Method::DELETE,
            &format!("/orgs/{}/groups/{group}/members/{grace}", env.owner.org_id),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(claude(&env, &grace_key).await.status, StatusCode::OK);
    assert_eq!(
        claude(&env, &env.key).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn a_groups_limit_stays_within_the_organizations_and_names_a_group_of_it() {
    let env = common::v1::env(None, None).await;
    let (group, _, _) = group_of_two(&env).await;
    let post = |body: Value| {
        let env = &env;
        async move {
            env.app
                .post(&org_path(env), body, Some(&env.owner.cookie))
                .await
        }
    };
    let r = post(
        json!({ "each_member": true, "kind": "request_rate", "period": "minute", "amount": 1 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "each_member");
    let r = post(json!({ "group": "grp_00000000000000000000000000", "kind": "request_rate", "period": "minute", "amount": 1 })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "group");

    org_limit(
        &env,
        json!({ "kind": "spend_budget", "period": "month", "amount": "100" }),
    )
    .await;
    let r =
        post(json!({ "group": group, "kind": "spend_budget", "period": "month", "amount": "150" }))
            .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let within = org_limit(
        &env,
        json!({ "group": group, "kind": "spend_budget", "period": "month", "amount": "50" }),
    )
    .await;
    assert_eq!(within["description"], "monthly spend budget of 50 USD");
    let each = org_limit(
        &env,
        json!({ "group": group, "each_member": true, "kind": "spend_budget", "period": "month", "amount": "10" }),
    )
    .await;
    assert_eq!(
        each["description"],
        "monthly spend budget of 10 USD per member"
    );
    // The organization's budget can't go below a group's it spans.
    let r = env
        .app
        .post(
            &org_path(&env),
            json!({ "kind": "spend_budget", "period": "month", "amount": "20", "providers": ["anthropic"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::CREATED,
        "a narrower scope doesn't span it: {:?}",
        r.body
    );
    assert!(
        env.app
            .get(
                &format!("{}/{}", org_path(&env), within["id"].as_str().unwrap()),
                &env.owner.cookie
            )
            .await
            .body["group"]
            == json!(group)
    );
}

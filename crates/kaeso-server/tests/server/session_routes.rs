#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::{App, clients};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const SESSION_ONLY: &str = "Only a console session can do this; API keys and agents can't.";

// Every project route the OpenAPI document gives to console sessions alone.
fn session_only_project_routes() -> Vec<(Method, String)> {
    let doc = serde_json::to_value(kaeso_server::platform::openapi()).unwrap();
    let mut routes = Vec::new();
    for (path, ops) in doc["paths"].as_object().unwrap() {
        if !path.contains("/projects/{project}") {
            continue;
        }
        for (method, op) in ops.as_object().unwrap() {
            if op["security"] == json!([{ "session": [] }]) {
                let path = path.strip_prefix("/platform/v1").unwrap_or(path);
                routes.push((method.to_uppercase().parse().unwrap(), path.to_owned()));
            }
        }
    }
    routes
}

async fn secret(app: &App, path: &str, body: Value, cookie: &str) -> String {
    let r = app
        .post(path, body, Some(cookie))
        .await
        .expect_status(StatusCode::CREATED);
    r.body["secret"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn session_only_project_routes_refuse_every_kind_of_key_and_agents() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&app, &owner).await;
    let base = format!("/orgs/{org}/projects/{project}");

    let routes = session_only_project_routes();
    assert!(
        routes.contains(&(
            Method::POST,
            "/orgs/{org}/projects/{project}/playground/responses".to_owned()
        )),
        "{routes:?}"
    );

    let member_key = secret(
        &app,
        &format!("{base}/keys"),
        json!({ "name": "script", "access": "both" }),
        &owner.cookie,
    )
    .await;
    let account = app
        .post(
            &format!("{base}/service-accounts"),
            json!({ "name": "ci", "preset": "developer" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let account_key = secret(
        &app,
        &format!(
            "{base}/service-accounts/{}/keys",
            account.body["id"].as_str().unwrap()
        ),
        json!({ "name": "ci", "access": "platform" }),
        &owner.cookie,
    )
    .await;
    let platform_key = secret(
        &app,
        &format!("/orgs/{org}/platform-keys"),
        json!({ "name": "terraform", "expires_in_days": 30 }),
        &owner.cookie,
    )
    .await;
    let agent = clients::agent_with(
        &app,
        &owner.cookie,
        &org,
        &["project.view", "playground.use"],
    )
    .await;

    let callers = [
        ("a member's key with platform access", member_key.as_str()),
        ("a service account's key", account_key.as_str()),
        ("an org platform key", platform_key.as_str()),
        ("an agent granted playground.use", agent.access_token()),
    ];
    for (method, route) in &routes {
        let path = route
            .replace("{org}", &org)
            .replace("{project}", &project)
            .replace("{video}", "video_abc");
        let body = (*method == Method::POST).then(|| json!({}));
        for (who, token) in callers {
            let r = app
                .with_key(method.clone(), &path, body.clone(), token)
                .await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{who}, {method} {route}: {:?}",
                r.body
            );
            assert_eq!(
                r.body["error"]["message"], SESSION_ONLY,
                "{who}, {method} {route}"
            );
        }
    }

    app.get(&format!("{base}/playground/models"), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
}

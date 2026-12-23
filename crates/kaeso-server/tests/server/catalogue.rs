#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::{App, Owner};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

async fn project(app: &App, owner: &Owner) -> String {
    let r = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await;
    r.body["data"][0]["id"].as_str().unwrap().to_owned()
}

fn embedded_model_count() -> usize {
    kaeso_core::kpmr::embedded().unwrap().model_count()
}

fn base(owner: &Owner, project: &str) -> String {
    format!("/orgs/{}/projects/{project}", owner.org_id)
}

async fn add(app: &App, owner: &Owner, project: &str, body: Value) -> Value {
    let r = app
        .post(
            &format!("{}/models", base(owner, project)),
            body,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

async fn patch(app: &App, owner: &Owner, path: &str, body: Value) -> common::Resp {
    app.call(Method::PATCH, path, Some(body), Some(&owner.cookie))
        .await
}

#[tokio::test]
async fn entries_store_only_overrides_and_merge_with_kpmr() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let p = project(&app, &owner).await;
    let b = base(&owner, &p);

    let status = app.get("/instance/system", &owner.cookie).await;
    let model_data = &status.body["model_data"];
    assert_eq!(model_data["built_in"], true, "{:?}", status.body);
    assert_eq!(model_data["model_count"], embedded_model_count());
    assert_eq!(model_data["url"], kaeso_core::kpmr::DEFAULT_URL);
    assert_eq!(model_data["last_attempt_at"], model_data["fetched_at"]);

    let hits = app
        .get(
            &format!("{b}/models/search?q=haiku&provider=anthropic"),
            &owner.cookie,
        )
        .await;
    let ids: Vec<&str> = hits.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["model_id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"claude-haiku-4-5"), "{ids:?}");
    let routers = app
        .get(
            &format!("{b}/models/search?provider=standardcompute&limit=1"),
            &owner.cookie,
        )
        .await;
    let first = &routers.body["data"][0];
    assert_eq!(
        (&first["model_id"], &first["router"], &first["input_price"]),
        (&json!("standardcompute"), &json!(true), &Value::Null),
        "{:?}",
        routers.body
    );
    assert_eq!(routers.body["has_more"], true);
    let preview = app
        .get(
            &format!("{b}/models/preview?provider=anthropic&model=claude-haiku-4-5"),
            &owner.cookie,
        )
        .await;
    assert_eq!(preview.body["fields"]["input_price"], "1");
    assert_eq!(preview.body["fields"]["adaptive_thinking"], false);
    assert_eq!(preview.body["egress_dialect"], "anthropic_messages");
    let missing = app
        .get(
            &format!("{b}/models/preview?provider=openai&model=nope"),
            &owner.cookie,
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let haiku = add(
        &app,
        &owner,
        &p,
        json!({
            "provider": "anthropic", "model_id": "claude-haiku-4-5",
            "overrides": { "input_price": "0.80", "display_name": "Support model" }
        }),
    )
    .await;
    assert!(haiku["id"].as_str().unwrap().starts_with("model_"));
    assert_eq!(
        haiku["overrides"],
        json!({ "display_name": "Support model", "input_price": "0.8" })
    );
    assert_eq!(haiku["effective"]["input_price"], "0.8");
    assert_eq!(haiku["effective"]["output_price"], "5");
    assert_eq!(haiku["effective"]["output_limit"], 64000);
    assert_eq!(haiku["listed"], true);
    let entry = format!("{b}/models/{}", haiku["id"].as_str().unwrap());

    let stored: Value = sqlx::query_scalar("SELECT overrides FROM catalogue_models")
        .fetch_one(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(
        stored,
        json!({ "display_name": "Support model", "input_price": "0.8" })
    );

    let r = patch(
        &app,
        &owner,
        &entry,
        json!({ "overrides": { "input_price": null, "timeout_seconds": 120 } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["effective"]["input_price"], "1");
    assert_eq!(
        r.body["overrides"],
        json!({ "display_name": "Support model", "timeout_seconds": 120 })
    );
    let bad = patch(
        &app,
        &owner,
        &entry,
        json!({ "overrides": { "egress_dialect": "openai_chat" } }),
    )
    .await;
    assert_eq!(
        bad.body["error"]["param"], "egress_dialect",
        "{:?}",
        bad.body
    );
    let bad = patch(
        &app,
        &owner,
        &entry,
        json!({ "overrides": { "colour": 1 } }),
    )
    .await;
    assert_eq!(bad.body["error"]["param"], "colour");

    let dup = app
        .post(
            &format!("{b}/models"),
            json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    for dots in ["..", ".", "a/../b", "openai/./x", "../"] {
        let r = app
            .post(
                &format!("{b}/models"),
                json!({
                    "provider": "openai", "model_id": dots, "custom": true,
                    "overrides": {
                        "input_modalities": ["text"], "output_modalities": ["text"],
                        "context_limit": 32000, "output_limit": 4000,
                        "input_price": "1", "output_price": "1", "egress_dialect": "openai_chat"
                    }
                }),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{dots}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "model_id");
        assert_eq!(
            r.body["error"]["message"],
            "`model_id` can't be `.` or `..`, or have either between slashes."
        );
    }
    let unknown = app
        .post(
            &format!("{b}/models"),
            json!({ "provider": "openai", "model_id": "gpt-internal" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(unknown.body["error"]["param"], "model_id");
    let incomplete = app.post(&format!("{b}/models"), json!({ "provider": "openai", "model_id": "gpt-internal", "custom": true, "overrides": { "input_price": "1" } }), Some(&owner.cookie)).await;
    assert_eq!(
        incomplete.body["error"]["param"], "input_modalities",
        "{:?}",
        incomplete.body
    );
    assert!(
        incomplete.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("egress_dialect")
    );
    let custom = add(
        &app,
        &owner,
        &p,
        json!({
            "provider": "openai", "model_id": "gpt-internal", "custom": true,
            "overrides": {
                "input_modalities": ["text"], "output_modalities": ["text"],
                "context_limit": 32000, "output_limit": 4000,
                "input_price": "0.5", "output_price": "1.5", "egress_dialect": "openai_chat"
            }
        }),
    )
    .await;
    assert_eq!(custom["custom"], true);
    assert_eq!(custom["egress_dialect"], "openai_chat");
    for refused in ["+0.5", "5.", "1_000", " 1", "1 ", "-1", "free"] {
        let r = app
            .post(
                &format!("{b}/models"),
                json!({
                    "provider": "openai", "model_id": "gpt-bad-price", "custom": true,
                    "overrides": { "input_price": refused }
                }),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{refused:?}");
        assert_eq!(r.body["error"]["param"], "input_price", "{refused:?}");
        let message = r.body["error"]["message"].as_str().unwrap();
        assert_eq!(
            message, "`input_price` has a value of the wrong type or form.",
            "{refused:?}"
        );
        assert!(message.chars().count() <= 90, "{message}");
    }
    let r = patch(
        &app,
        &owner,
        &format!("{b}/models/{}", custom["id"].as_str().unwrap()),
        json!({ "overrides": { "output_price": null } }),
    )
    .await;
    assert_eq!(r.body["error"]["param"], "output_price", "{:?}", r.body);

    let current = format!("{b}/models/search?provider=anthropic&current=true&limit=1");
    let before = app.get(&current, &owner.cookie).await;
    assert_eq!(before.body["total"], 19, "{:?}", before.body);
    assert_eq!(before.body["not_in_catalogue"], 18);
    assert_eq!(before.body["has_more"], true);
    let first = &before.body["data"][0];
    assert_eq!(before.body["data"].as_array().unwrap().len(), 1);
    assert!(first["input_price"].is_string(), "{first:?}");
    assert!(first["output_price"].is_string(), "{first:?}");
    assert!(first["context_limit"].as_u64().unwrap() > 0, "{first:?}");
    let all = app
        .get(
            &format!("{b}/models/search?provider=anthropic&include_deprecated=true&limit=200"),
            &owner.cookie,
        )
        .await;
    assert_eq!(all.body["has_more"], false);
    assert_eq!(
        all.body["total"].as_u64().unwrap(),
        all.body["data"].as_array().unwrap().len() as u64
    );

    let r = app
        .post(
            &format!("{b}/models/batch"),
            json!({ "provider": "anthropic", "all_current": true }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["skipped"], json!(["claude-haiku-4-5"]));
    assert_eq!(r.body["added"].as_array().unwrap().len(), 18);
    let list = app.get(&format!("{b}/models"), &owner.cookie).await;
    assert_eq!(list.body["data"].as_array().unwrap().len(), 20);
    let after = app.get(&current, &owner.cookie).await;
    assert_eq!(after.body["not_in_catalogue"], 0, "{:?}", after.body);

    let audit = app
        .get(
            &format!("/orgs/{}/audit-log?limit=100", owner.org_id),
            &owner.cookie,
        )
        .await;
    let text = audit.body.to_string();
    assert!(text.contains("catalogue_model.create") && text.contains("catalogue_model.update"));
}

#[tokio::test]
async fn aliases_resolve_first_and_warn_when_they_shadow() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let p = project(&app, &owner).await;
    let b = base(&owner, &p);
    let sonnet = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "anthropic", "model_id": "claude-sonnet-4-5" }),
    )
    .await;
    let gpt = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "openai", "model_id": "gpt-4o" }),
    )
    .await;
    let sonnet_id = sonnet["id"].as_str().unwrap();
    let r = app
        .post(
            &format!("{b}/aliases"),
            json!({ "name": "chat-default", "route": { "type": "model", "model": sonnet_id } }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["shadows_model"], false);
    assert_eq!(r.body["models"][0]["target"], "anthropic/claude-sonnet-4-5");
    assert_eq!(
        r.body["route"]["fall_back_on"],
        json!(["unavailable", "limited", "unsupported"])
    );
    let shadow = app
        .post(
            &format!("{b}/aliases"),
            json!({ "name": "gpt-5", "route": { "type": "model", "model": sonnet_id } }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(shadow.body["shadows_model"], true);
    let dup = app
        .post(
            &format!("{b}/aliases"),
            json!({ "name": "chat-default", "route": { "type": "model", "model": sonnet_id } }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    let slash = app
        .post(
            &format!("{b}/aliases"),
            json!({ "name": "a/b", "route": { "type": "model", "model": sonnet_id } }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(slash.body["error"]["param"], "name");

    let project_id: kaeso_core::id::ProjectId = p.parse().unwrap();
    let models = kaeso_server::services::catalogue::project_models(&app.state, project_id.uuid())
        .await
        .unwrap();
    let resolve = |n: &str| {
        models.catalogue.resolve(n).map(|r| match r {
            kaeso_core::catalogue::resolve::Resolved::Model(e, _) => e.model_id.clone(),
            kaeso_core::catalogue::resolve::Resolved::Alias(a) => models
                .catalogue
                .model(a.route.primary().unwrap())
                .unwrap()
                .model_id
                .clone(),
        })
    };
    assert_eq!(resolve("chat-default").unwrap(), "claude-sonnet-4-5");
    assert_eq!(resolve("gpt-5").unwrap(), "claude-sonnet-4-5");
    assert_eq!(resolve("openai/gpt-4o").unwrap(), "gpt-4o");
    assert!(resolve("claude-opus-4-6").is_err());

    let alias = r.body["id"].as_str().unwrap();
    let moved = patch(
        &app,
        &owner,
        &format!("{b}/aliases/{alias}"),
        json!({ "route": { "type": "model", "model": gpt["id"] } }),
    )
    .await;
    assert_eq!(
        moved.body["models"][0]["target"], "openai/gpt-4o",
        "{:?}",
        moved.body
    );
    let models = kaeso_server::services::catalogue::project_models(&app.state, project_id.uuid())
        .await
        .unwrap();
    let Ok(kaeso_core::catalogue::resolve::Resolved::Alias(moved)) =
        models.catalogue.resolve("chat-default")
    else {
        panic!("chat-default is an alias");
    };
    assert_eq!(
        models
            .catalogue
            .model(moved.route.primary().unwrap())
            .unwrap()
            .model_id,
        "gpt-4o"
    );
    let routed = app
        .post(
            &format!("{b}/aliases"),
            json!({
                "name": "sturdy",
                "route": {
                    "type": "model", "model": sonnet_id,
                    "fallback": { "type": "model", "model": gpt["id"] }
                }
            }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(routed.status, StatusCode::CREATED, "{:?}", routed.body);
    let refused = app
        .post(
            &format!("{b}/aliases"),
            json!({
                "name": "broken",
                "route": {
                    "type": "split", "by": "request",
                    "branches": [
                        { "weight": 60, "step": { "type": "model", "model": sonnet_id } },
                        { "weight": 30, "step": { "type": "model", "model": gpt["id"] } }
                    ]
                }
            }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.body["error"]["param"], "route.branches");
    assert_eq!(
        refused.body["error"]["message"],
        "A split's weights add up to 100 percent."
    );
    let gone = app
        .call(
            Method::DELETE,
            &format!("{b}/models/{}", gpt["id"].as_str().unwrap()),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let aliases = app.get(&format!("{b}/aliases"), &owner.cookie).await;
    let names: Vec<&str> = aliases.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["gpt-5", "sturdy"]);
    let sturdy = &aliases.body["data"][1];
    assert_eq!(sturdy["models"][0]["target"], "anthropic/claude-sonnet-4-5");
    assert_eq!(sturdy["models"][1]["target"], serde_json::Value::Null);
}

#[tokio::test]
async fn model_access_narrows_from_catalogue_to_member_to_key() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let p = project(&app, &owner).await;
    let b = base(&owner, &p);
    let a = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "openai", "model_id": "gpt-4o" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let m = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "openai", "model_id": "gpt-4o-mini" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let c = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5" }),
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let member = format!("{b}/members/{}/models", owner.user_id);
    let r = app.get(&member, &owner.cookie).await;
    assert_eq!(r.body["all"], true, "{:?}", r.body);
    assert_eq!(r.body["effective"].as_array().unwrap().len(), 3);
    let r = patch(&app, &owner, &member, json!({ "models": [a, m] })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["all"], false);
    let r = patch(
        &app,
        &owner,
        &member,
        json!({ "models": ["model_00000000000000000000000000"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    let r = patch(&app, &owner, &member, json!({ "all": true, "models": [a] })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    let outside = app
        .post(
            &format!("{b}/keys"),
            json!({ "name": "k", "models": [c] }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(
        outside.body["error"]["param"], "models",
        "{:?}",
        outside.body
    );
    let key = app
        .post(
            &format!("{b}/keys"),
            json!({ "name": "k", "models": [a, m] }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(key.status, StatusCode::CREATED, "{:?}", key.body);
    let key_id = key.body["id"].as_str().unwrap().to_owned();
    let key_models = format!("{b}/keys/{key_id}/models");
    let r = app.get(&key_models, &owner.cookie).await;
    assert_eq!(
        r.body["models"].as_array().unwrap().len(),
        2,
        "{:?}",
        r.body
    );

    patch(&app, &owner, &member, json!({ "models": [a] })).await;
    let r = app.get(&key_models, &owner.cookie).await;
    assert_eq!(r.body["models"], json!([a]), "{:?}", r.body);
    assert_eq!(r.body["effective"], json!([a]));

    let project_uuid = p.parse::<kaeso_core::id::ProjectId>().unwrap().uuid();
    let key_uuid = key_id.parse::<kaeso_core::id::ApiKeyId>().unwrap().uuid();
    let user_uuid = owner
        .user_id
        .parse::<kaeso_core::id::UserId>()
        .unwrap()
        .uuid();
    let models = kaeso_server::services::catalogue::project_models(&app.state, project_uuid)
        .await
        .unwrap();
    let access = models.access(Some(key_uuid), Some(user_uuid), None);
    let id = |s: &str| {
        s.parse::<kaeso_core::id::CatalogueModelId>()
            .unwrap()
            .uuid()
    };
    assert_eq!(access.check(id(&a)), Ok(()));
    assert_eq!(
        access.check(id(&c)),
        Err(kaeso_core::catalogue::resolve::AccessLevel::Member)
    );
    patch(&app, &owner, &member, json!({ "all": true })).await;
    let models = kaeso_server::services::catalogue::project_models(&app.state, project_uuid)
        .await
        .unwrap();
    let access = models.access(Some(key_uuid), Some(user_uuid), None);
    assert_eq!(
        access.check(id(&c)),
        Err(kaeso_core::catalogue::resolve::AccessLevel::Key)
    );

    let r = app
        .call(
            Method::DELETE,
            &format!("{b}/models/{a}"),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = app.get(&key_models, &owner.cookie).await;
    assert_eq!(r.body["models"], json!([]), "{:?}", r.body);
    let (left,): (i64,) = sqlx::query_as("SELECT count(*) FROM model_access")
        .fetch_one(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

async fn sync(app: &App) -> Result<kaeso_server::services::kpmr::Synced, String> {
    kaeso_server::services::kpmr::sync(&app.state)
        .await
        .map_err(|e| e.to_string())
}

#[tokio::test]
async fn once_kpmrs_ml_dsa_key_is_trusted_a_catalogue_needs_both_signatures() {
    let s = TestServices::start().await;
    let mut data = common::kpmr::built_in();
    common::kpmr::model(&mut data, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("1.25");
    let served = common::kpmr::Served::new(data.to_string());
    served.lock().unwrap().ml_dsa = true;
    let url = common::kpmr::serve(served.clone()).await;
    let both = format!(
        "{},{}",
        common::kpmr::PUBLIC_KEYS.as_str(),
        common::kpmr::ML_DSA_KEY.as_str()
    );
    let hybrid = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_PUBLIC_KEYS", both.as_str()),
        ],
    )
    .await;
    assert!(
        matches!(
            sync(&hybrid).await,
            Ok(kaeso_server::services::kpmr::Synced::Applied(_))
        ),
        "a catalogue with both signatures applies"
    );

    common::kpmr::model(&mut data, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("0");
    {
        let mut s = served.lock().unwrap();
        s.body = data.to_string();
        s.ml_dsa = false;
    }
    assert_eq!(
        sync(&hybrid).await.unwrap_err(),
        "refused the KPMR catalogue: it lacks the ML-DSA-87 signature of `kaeso-tests`, which this install requires"
    );
    let price = |app: &App| {
        app.state
            .kpmr
            .current()
            .snapshot
            .model("anthropic", "claude-haiku-4-5")
            .unwrap()
            .pricing
            .as_ref()
            .unwrap()
            .input
            .map(|d| d.to_string())
    };
    assert_eq!(
        price(&hybrid).as_deref(),
        Some("1.25"),
        "the refused catalogue changed nothing"
    );

    let classical = App::start_with(&s, &[("KAESO_KPMR_URL", url.as_str())]).await;
    assert!(
        sync(&classical).await.is_ok(),
        "a gateway that trusts only the Ed25519 key reads the Ed25519 signature as before"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_model_kpmr_sends_in_a_form_this_build_cannot_read_stays_listed() {
    let s = TestServices::start().await;
    let mut data = common::kpmr::built_in();
    let served = common::kpmr::Served::new(data.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(&s, &[("KAESO_KPMR_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let p = project(&app, &owner).await;
    let b = base(&owner, &p);
    let gpt = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "openai", "model_id": "gpt-4o" }),
    )
    .await;

    common::kpmr::model(&mut data, "openai", "gpt-4o")["pricing"]["input"] = json!(7.5);
    common::kpmr::model(&mut data, "openai", "gpt-4o")["limits"]["context"] = json!("128k");
    served.lock().unwrap().body = data.to_string();
    assert!(sync(&app).await.is_ok());

    let g = app
        .get(
            &format!("{b}/models/{}", gpt["id"].as_str().unwrap()),
            &owner.cookie,
        )
        .await;
    assert_eq!(g.body["listed"], true, "{:?}", g.body);
    assert_eq!(
        g.body["effective"]["input_price"], "2.5",
        "the values the gateway held, not the ones it can't read"
    );
    let delisted = app
        .get(
            "/instance/audit-log?action=kpmr.model_delisted",
            &owner.cookie,
        )
        .await;
    assert_eq!(delisted.body["data"], json!([]), "{:?}", delisted.body);
    assert!(
        app.state
            .kpmr
            .current()
            .snapshot
            .model("openai", "gpt-4o")
            .is_some(),
        "the model keeps the entry the gateway held"
    );
}

#[tokio::test]
async fn syncs_audit_price_changes_and_keep_delisted_models() {
    let s = TestServices::start().await;
    let mut data = common::kpmr::built_in();
    let served = common::kpmr::Served::new(data.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(&s, &[("KAESO_KPMR_URL", url.as_str())]).await;
    let other = app.second_instance(&s).await;
    let owner = app.setup().await;
    let p = project(&app, &owner).await;
    let b = base(&owner, &p);
    let haiku = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5" }),
    )
    .await;
    let gpt = add(
        &app,
        &owner,
        &p,
        json!({ "provider": "openai", "model_id": "gpt-4o" }),
    )
    .await;
    let fixed = add(&app, &owner, &p, json!({ "provider": "anthropic", "model_id": "claude-sonnet-4-5", "overrides": { "input_price": "3", "output_price": "15" } })).await;

    common::kpmr::model(&mut data, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("1.5");
    common::kpmr::model(&mut data, "anthropic", "claude-sonnet-4-5")["pricing"]["input"] =
        json!("4");
    let tiers = json!([{ "context_above": 200000, "input": "2", "output": null }]);
    common::kpmr::model(&mut data, "anthropic", "claude-haiku-4-5")["pricing"]["tiers"] =
        tiers.clone();
    common::kpmr::model(&mut data, "anthropic", "claude-sonnet-4-5")["pricing"]["tiers"] = tiers;
    data["providers"]["openai"]["models"]
        .as_object_mut()
        .unwrap()
        .remove("gpt-4o");
    data["providers"]["openai"]["models"]["gpt-new"] = json!({ "id": "gpt-new", "name": "GPT New", "origin": "kpmr",
        "pricing": { "unit": "usd_per_million_tokens", "input": "1", "output": "2" } });
    data["providers"]["future-provider"] = json!({ "id": "future-provider", "models": {} });
    served.lock().unwrap().body = data.to_string();

    assert!(sync(&app).await.is_ok());
    let system = app.get("/instance/system", &owner.cookie).await;
    let model_data = &system.body["model_data"];
    assert_eq!(model_data["url"], url);
    assert_eq!(model_data["built_in"], false);
    assert_eq!(model_data["sync_enabled"], false);
    assert_eq!(model_data["last_error"], Value::Null);
    assert_eq!(model_data["model_count"], embedded_model_count());
    assert_eq!(model_data["revision"], data["revision"]);

    let h = app
        .get(
            &format!("{b}/models/{}", haiku["id"].as_str().unwrap()),
            &owner.cookie,
        )
        .await;
    assert_eq!(h.body["effective"]["input_price"], "1.5");
    assert_eq!(h.body["effective"]["cache_write_1h_price"], "2");
    assert_eq!(
        h.body["effective"]["price_tiers"],
        json!([{ "context_above": 200000, "input_price": "2" }])
    );
    let g = app
        .get(
            &format!("{b}/models/{}", gpt["id"].as_str().unwrap()),
            &owner.cookie,
        )
        .await;
    assert_eq!(g.body["listed"], false, "{:?}", g.body);
    assert_eq!(
        g.body["effective"]["input_price"], "2.5",
        "last known values are kept"
    );

    let instance = app
        .get(
            "/instance/audit-log?action=kpmr.price_change",
            &owner.cookie,
        )
        .await;
    assert_eq!(
        instance.body["data"].as_array().unwrap().len(),
        2,
        "{:?}",
        instance.body
    );
    assert_eq!(instance.body["data"][0]["actor"]["kind"], "system");
    let org = app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=catalogue_model.price_change",
                owner.org_id
            ),
            &owner.cookie,
        )
        .await;
    let events = org.body["data"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{:?}", org.body);
    assert_eq!(events[0]["target_id"], haiku["id"]);
    assert_eq!(events[0]["before"]["input_price"], "1");
    assert_eq!(events[0]["after"]["input_price"], "1.5");
    assert_eq!(events[0]["before"]["price_tiers"], Value::Null);
    assert_eq!(
        events[0]["after"]["price_tiers"][0]["context_above"],
        200000
    );
    let f = app
        .get(
            &format!("{b}/models/{}", fixed["id"].as_str().unwrap()),
            &owner.cookie,
        )
        .await;
    assert_eq!(
        f.body["effective"]["input_price"], "3",
        "overrides win over KPMR"
    );
    assert_eq!(
        f.body["effective"]["price_tiers"],
        Value::Null,
        "prices set by hand drop KPMR's long-context prices"
    );

    let mut seen = false;
    for _ in 0..100 {
        if other.state.kpmr.current().source == url {
            seen = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(seen, "the other instance never reloaded");
    assert!(
        other
            .state
            .kpmr
            .current()
            .snapshot
            .model("openai", "gpt-new")
            .is_some()
    );

    assert_eq!(
        sync(&app).await,
        Ok(kaeso_server::services::kpmr::Synced::Unchanged)
    );
    assert_eq!(
        served.lock().unwrap().not_modified,
        1,
        "the gateway asks with the ETag it stored"
    );

    let refused = |app: &App| {
        let state = app.state.kpmr.current();
        assert!(state.snapshot.model("openai", "gpt-new").is_some());
    };
    served.lock().unwrap().status = 500;
    let err = sync(&app).await.unwrap_err();
    assert!(err.contains("500"), "{err}");
    let system = app.get("/instance/system", &owner.cookie).await;
    assert!(
        system.body["model_data"]["last_error"]
            .as_str()
            .unwrap()
            .contains("500"),
        "{:?}",
        system.body
    );
    refused(&app);

    let mut tampered = data.clone();
    common::kpmr::model(&mut tampered, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("0");
    {
        let mut s = served.lock().unwrap();
        s.status = 200;
        s.body = tampered.to_string();
        s.signed = false;
    }
    assert_eq!(
        sync(&app).await.unwrap_err(),
        "refused the KPMR catalogue: it is not signed"
    );
    refused(&app);
    {
        let mut s = served.lock().unwrap();
        s.signed = true;
        s.body = json!({ "format": 2, "providers": {} }).to_string();
    }
    assert_eq!(
        sync(&app).await.unwrap_err(),
        "the KPMR catalogue is in format 2; this gateway reads format 1"
    );
    refused(&app);

    let mut back = common::kpmr::built_in();
    back["providers"]["openai"]["models"]["extra"] = json!({ "id": "extra" });
    served.lock().unwrap().body = back.to_string();
    assert!(sync(&app).await.is_ok());
    let g = app
        .get(
            &format!("{b}/models/{}", gpt["id"].as_str().unwrap()),
            &owner.cookie,
        )
        .await;
    assert_eq!(g.body["listed"], true, "{:?}", g.body);
}

async fn run_sync_job(app: &App) -> kaeso_server::jobs::Ran {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "kpmr_sync")
        .unwrap();
    kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap()
}

fn embedded_generated_at() -> time::OffsetDateTime {
    kaeso_core::kpmr::embedded().unwrap().generated_at.unwrap()
}

fn after_the_built_in_snapshot(by: time::Duration) -> time::OffsetDateTime {
    (embedded_generated_at() + by).max(
        time::OffsetDateTime::now_utc()
            .replace_nanosecond(0)
            .unwrap(),
    )
}

#[tokio::test]
async fn the_sync_job_runs_once_per_interval_and_an_hour_after_a_failure() {
    let s = TestServices::start().await;
    let served = common::kpmr::Served::new(kaeso_core::kpmr::EMBEDDED.to_owned());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
            ("KAESO_KPMR_INTERVAL", "6h"),
        ],
    )
    .await;
    app.clock
        .set(after_the_built_in_snapshot(time::Duration::hours(6)));

    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged")
    );
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock
        .advance(time::Duration::hours(6) - time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock.advance(time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged")
    );
    assert_eq!(served.lock().unwrap().not_modified, 1);
    app.clock.advance(time::Duration::hours(6));

    let mut changed = common::kpmr::built_in();
    changed["providers"]["openai"]["models"]["gpt-new"] =
        json!({ "id": "gpt-new", "name": "GPT New" });
    served.lock().unwrap().body = changed.to_string();
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::worked("applied: 0 price changes, 0 delisted, 0 listed again")
    );
    assert!(
        app.state
            .kpmr
            .current()
            .snapshot
            .model("openai", "gpt-new")
            .is_some()
    );
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );

    app.clock.advance(time::Duration::hours(6));
    served.lock().unwrap().status = 500;
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "kpmr_sync")
        .unwrap();
    assert!(kaeso_server::jobs::run_once(&app.state, job).await.is_err());
    app.clock
        .advance(time::Duration::hours(1) - time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock.advance(time::Duration::SECOND);
    served.lock().unwrap().status = 200;
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged")
    );
}

#[tokio::test]
async fn a_sync_kpmr_asks_to_retry_runs_again_when_kpmr_said_and_logs_its_reason() {
    let s = TestServices::start().await;
    let served = common::kpmr::Served::new(kaeso_core::kpmr::EMBEDDED.to_owned());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
        ],
    )
    .await;
    app.clock
        .set(after_the_built_in_snapshot(time::Duration::hours(6)));
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "kpmr_sync")
        .unwrap();
    {
        let mut s = served.lock().unwrap();
        s.status = 503;
        s.retry_after = Some("30");
        s.body = r#"{"error":"KPMR is starting; try again after Retry-After."}"#.into();
    }
    let failed = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap_err();
    assert_eq!(failed.retry_in(), Some(Duration::from_secs(30)));
    assert!(
        failed.to_string().ends_with(
            "answered 503 Service Unavailable: KPMR is starting; try again after Retry-After."
        ),
        "{failed}"
    );
    assert_eq!(
        kaeso_server::jobs::tick(&app.state, job).await,
        None,
        "not due before KPMR said"
    );
    app.clock.advance(time::Duration::seconds(30));
    assert_eq!(
        kaeso_server::jobs::tick(&app.state, job).await,
        Some(Duration::from_secs(30)),
        "the job runs again when KPMR asked, before its own interval"
    );

    {
        let mut s = served.lock().unwrap();
        s.status = 200;
        s.retry_after = None;
        s.body = kaeso_core::kpmr::EMBEDDED.to_owned();
    }
    app.clock
        .advance(time::Duration::seconds(30) - time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock.advance(time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged")
    );

    app.clock.advance(time::Duration::hours(2));
    served.lock().unwrap().status = 500;
    let failed = kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap_err();
    assert_eq!(failed.retry_in(), None, "only a 503 or 429 says when");
    assert_eq!(
        app.state.kpmr.current().snapshot.refresh_seconds,
        Some(60),
        "KPMR asks for a sync every minute"
    );
    app.clock
        .advance(time::Duration::MINUTE - time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due"),
        "without Retry-After a failure waits the minute KPMR asks for"
    );
    app.clock.advance(time::Duration::SECOND);
    assert!(
        kaeso_server::jobs::run_once(&app.state, job).await.is_err(),
        "and then tries again"
    );
}

#[tokio::test]
async fn a_compressed_catalogue_is_checked_and_applied_as_kpmr_signed_it() {
    let s = TestServices::start().await;
    let mut doc = common::kpmr::built_in();
    common::kpmr::model(&mut doc, "openai", "gpt-zipped")["id"] = json!("gpt-zipped");
    let served = common::kpmr::Served::new(doc.to_string());
    served.lock().unwrap().gzip = true;
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(&s, &[("KAESO_KPMR_URL", url.as_str())]).await;
    assert!(matches!(
        sync(&app).await,
        Ok(kaeso_server::services::kpmr::Synced::Applied(_))
    ));
    assert!(
        app.state
            .kpmr
            .current()
            .snapshot
            .model("openai", "gpt-zipped")
            .is_some()
    );
    assert_eq!(served.lock().unwrap().encodings_asked, ["br, gzip"]);
}

#[tokio::test]
async fn by_default_the_sync_job_follows_the_interval_kpmr_suggests() {
    let s = TestServices::start().await;
    let mut doc = common::kpmr::built_in();
    doc["refresh_seconds"] = json!(600);
    doc["revision"] = json!("next");
    let served = common::kpmr::Served::new(doc.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
        ],
    )
    .await;
    app.clock
        .set(after_the_built_in_snapshot(time::Duration::HOUR));
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::worked("applied: 0 price changes, 0 delisted, 0 listed again")
    );
    assert_eq!(app.state.kpmr.current().snapshot.refresh_seconds, Some(600));
    app.clock
        .advance(time::Duration::minutes(10) - time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock.advance(time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged")
    );
}

#[tokio::test]
async fn with_kpmrs_one_minute_hint_each_change_applies_once_and_the_rest_cost_a_304() {
    let s = TestServices::start().await;
    let mut doc = common::kpmr::built_in();
    doc["refresh_seconds"] = json!(60);
    doc["revision"] = json!("r0");
    let served = common::kpmr::Served::new(doc.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
        ],
    )
    .await;
    app.clock
        .set(after_the_built_in_snapshot(time::Duration::HOUR));
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::worked("applied: 0 price changes, 0 delisted, 0 listed again")
    );
    let fetched = |served: &std::sync::Arc<std::sync::Mutex<common::kpmr::Served>>| {
        let s = served.lock().unwrap();
        (s.encodings_asked.len(), s.not_modified)
    };
    let stored = || async {
        kaeso_store::pg::catalogue::sync_state(&app.state.pg)
            .await
            .unwrap()
            .unwrap()
    };
    app.clock
        .advance(time::Duration::MINUTE - time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    let held = app.state.kpmr.current().snapshot.clone();
    let before = stored().await;
    app.clock.advance(time::Duration::SECOND);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged"),
        "due a minute after the last attempt, as KPMR asks"
    );
    assert_eq!(
        fetched(&served),
        (1, 1),
        "one conditional request, answered 304"
    );
    let after = stored().await;
    assert_eq!(
        (
            after.fetched_at,
            after.content_hash.clone(),
            after.etag.clone()
        ),
        (before.fetched_at, before.content_hash, before.etag),
        "the stored catalogue isn't written again"
    );
    assert!(std::sync::Arc::ptr_eq(
        &held,
        &app.state.kpmr.current().snapshot
    ));

    for (n, price) in ["1.25", "1.5", "1.75"].into_iter().enumerate() {
        common::kpmr::model(&mut doc, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
            json!(price);
        let new = format!("gpt-new-{n}");
        common::kpmr::model(&mut doc, "openai", &new)["id"] = json!(new);
        doc["revision"] = json!(format!("r{}", n + 1));
        served.lock().unwrap().body = doc.to_string();
        app.clock.advance(time::Duration::MINUTE);
        assert_eq!(
            run_sync_job(&app).await,
            kaeso_server::jobs::Ran::worked("applied: 1 price changes, 0 delisted, 0 listed again"),
            "change {n}"
        );
        assert!(
            app.state
                .kpmr
                .current()
                .snapshot
                .model("openai", &new)
                .is_some(),
            "a new model is there a minute after KPMR has it"
        );
        app.clock.advance(time::Duration::MINUTE);
        assert_eq!(
            run_sync_job(&app).await,
            kaeso_server::jobs::Ran::idle("unchanged")
        );
    }
    assert_eq!(
        fetched(&served),
        (4, 4),
        "one full fetch per change, a 304 for every minute without one"
    );
    let (audited,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM audit_events WHERE action = 'kpmr.price_change'")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert_eq!(audited, 3, "each price change is audited once");
}

async fn store_as_an_older_build(
    app: &App,
    body: &str,
    source: &str,
    fetched_at: time::OffsetDateTime,
) {
    let without_mistral: Vec<_> = kaeso_core::provider::known_ids()
        .into_iter()
        .filter(|id| id.as_str() != "mistral")
        .collect();
    let old = kaeso_core::kpmr::parse(body.as_bytes(), &without_mistral)
        .unwrap()
        .catalogue;
    sqlx::query(
        "UPDATE kpmr_snapshot SET fetched_at = $1, source_url = $2, \
         content_hash = sha256(convert_to($3, 'UTF8')), etag = NULL, format = NULL, data = $4, \
         model_count = $5, last_attempt_at = $1, last_error = NULL WHERE id = 1",
    )
    .bind(fetched_at)
    .bind(source)
    .bind(body)
    .bind(serde_json::to_value(&old).unwrap())
    .bind(i32::try_from(old.model_count()).unwrap())
    .execute(&app.state.pg)
    .await
    .unwrap();
}

fn mistral_models(app: &App) -> usize {
    app.state
        .kpmr
        .current()
        .snapshot
        .providers
        .get("mistral")
        .map_or(0, |p| p.models.len())
}

#[tokio::test]
async fn an_upgrade_that_adds_a_provider_completes_newer_stored_data_and_syncs_it_again() {
    let s = TestServices::start().await;
    let mut doc = common::kpmr::built_in();
    common::kpmr::model(&mut doc, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("1.5");
    let body = doc.to_string();
    let served = common::kpmr::Served::new(body.clone());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
            ("KAESO_KPMR_INTERVAL", "24h"),
        ],
    )
    .await;
    let now = after_the_built_in_snapshot(time::Duration::DAY);
    app.clock.set(now);
    let fetched_at = now - time::Duration::HOUR;
    store_as_an_older_build(&app, &body, &url, fetched_at).await;
    let built_in = kaeso_core::kpmr::embedded().unwrap().providers["mistral"]
        .models
        .len();
    assert!(built_in > 0);

    kaeso_server::services::kpmr::init(&app.state)
        .await
        .unwrap();
    let loaded = app.state.kpmr.current();
    assert_eq!(loaded.source, url);
    assert_eq!(loaded.fetched_at, fetched_at);
    assert_eq!(mistral_models(&app), built_in);
    let haiku = loaded
        .snapshot
        .model("anthropic", "claude-haiku-4-5")
        .unwrap();
    assert_eq!(
        haiku.pricing.as_ref().unwrap().input.unwrap().to_string(),
        "1.5",
        "the stored data stays in use for the providers it has"
    );

    served.lock().unwrap().status = 500;
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "kpmr_sync")
        .unwrap();
    assert!(kaeso_server::jobs::run_once(&app.state, job).await.is_err());
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock.advance(time::Duration::HOUR);
    served.lock().unwrap().status = 200;
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::worked("applied: 0 price changes, 0 delisted, 0 listed again"),
        "the same catalogue is applied again for the new provider"
    );
    assert_eq!(mistral_models(&app), built_in);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("not due")
    );
    app.clock.advance(time::Duration::DAY);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::idle("unchanged")
    );

    kaeso_server::services::kpmr::init(&app.state)
        .await
        .unwrap();
    assert_eq!(app.state.kpmr.current().source, url);
    assert_eq!(mistral_models(&app), built_in);
}

#[tokio::test]
async fn long_context_prices_an_older_build_did_not_store_are_no_price_change() {
    let s = TestServices::start().await;
    let stored = common::kpmr::built_in();
    let mut served_doc = stored.clone();
    common::kpmr::model(&mut served_doc, "anthropic", "claude-haiku-4-5")["pricing"]["tiers"] =
        json!([{ "context_above": 100000, "input": "2", "output": "10" }]);
    let served = common::kpmr::Served::new(served_doc.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
            ("KAESO_KPMR_INTERVAL", "24h"),
        ],
    )
    .await;
    let now = after_the_built_in_snapshot(time::Duration::DAY);
    app.clock.set(now);
    store_as_an_older_build(&app, &stored.to_string(), &url, now - time::Duration::HOUR).await;
    kaeso_server::services::kpmr::init(&app.state)
        .await
        .unwrap();

    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::worked("applied: 0 price changes, 0 delisted, 0 listed again")
    );
    let haiku = app
        .state
        .kpmr
        .current()
        .snapshot
        .model("anthropic", "claude-haiku-4-5")
        .unwrap()
        .clone();
    assert_eq!(haiku.pricing.unwrap().tiers[0].context_above, 100_000);

    common::kpmr::model(&mut served_doc, "anthropic", "claude-haiku-4-5")["pricing"]["tiers"][0]
        ["input"] = json!("2.5");
    served.lock().unwrap().body = served_doc.to_string();
    app.clock.advance(time::Duration::DAY);
    assert_eq!(
        run_sync_job(&app).await,
        kaeso_server::jobs::Ran::worked("applied: 1 price changes, 0 delisted, 0 listed again"),
        "a change to them afterwards is one"
    );
}

#[tokio::test]
async fn newer_stored_data_wins_over_the_built_in_snapshot_even_when_already_loaded() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let mut doc = common::kpmr::built_in();
    common::kpmr::model(&mut doc, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("1.5");
    let fetched_at = embedded_generated_at() + time::Duration::DAY;
    store_as_an_older_build(
        &app,
        &doc.to_string(),
        "https://kpmr.example.com/v1/catalogue",
        fetched_at,
    )
    .await;
    kaeso_server::services::kpmr::reload(&app.state)
        .await
        .unwrap();

    kaeso_server::services::kpmr::init(&app.state)
        .await
        .unwrap();
    let loaded = app.state.kpmr.current();
    assert_eq!(loaded.source, "https://kpmr.example.com/v1/catalogue");
    assert_eq!(loaded.fetched_at, fetched_at);
    let haiku = loaded
        .snapshot
        .model("anthropic", "claude-haiku-4-5")
        .unwrap();
    assert_eq!(
        haiku.pricing.as_ref().unwrap().input.unwrap().to_string(),
        "1.5"
    );
}

#[tokio::test]
async fn a_sync_compares_with_the_data_it_holds_and_a_reload_keeps_it() {
    let s = TestServices::start().await;
    let mut data = common::kpmr::built_in();
    common::kpmr::model(&mut data, "anthropic", "claude-haiku-4-5")["pricing"]["input"] =
        json!("1.5");
    let served = common::kpmr::Served::new(data.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(&s, &[("KAESO_KPMR_URL", url.as_str())]).await;
    app.clock
        .advance(time::Duration::nanoseconds(1_234_567_891));
    let spoil_stored_copy = || {
        sqlx::query("UPDATE kpmr_snapshot SET data = '[]'::jsonb WHERE id = 1")
            .execute(&app.state.pg)
    };
    spoil_stored_copy().await.unwrap();

    assert_eq!(
        sync(&app).await,
        Ok(kaeso_server::services::kpmr::Synced::Applied(
            kaeso_server::services::kpmr::Applied {
                price_changes: 1,
                ..Default::default()
            }
        )),
        "the price change is found against the data the gateway holds"
    );
    let held = app.state.kpmr.current();
    spoil_stored_copy().await.unwrap();
    kaeso_server::services::kpmr::reload(&app.state)
        .await
        .unwrap();
    let after = app.state.kpmr.current();
    assert!(
        std::sync::Arc::ptr_eq(&held.snapshot, &after.snapshot),
        "the instance that applied the data keeps it"
    );
    let haiku = after
        .snapshot
        .model("anthropic", "claude-haiku-4-5")
        .unwrap();
    assert_eq!(
        haiku.pricing.as_ref().unwrap().input.unwrap().to_string(),
        "1.5"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_restart_keeps_the_built_in_snapshot_it_stored() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let held = app.state.kpmr.current();
    sqlx::query("UPDATE kpmr_snapshot SET data = '[]'::jsonb WHERE id = 1")
        .execute(&app.state.pg)
        .await
        .unwrap();

    kaeso_server::services::kpmr::init(&app.state)
        .await
        .unwrap();
    let after = app.state.kpmr.current();
    assert!(std::sync::Arc::ptr_eq(&held.snapshot, &after.snapshot));
    assert_eq!(after.snapshot.model_count(), embedded_model_count());
    s.cleanup().await;
}

#[tokio::test]
async fn an_older_builds_copy_of_the_built_in_snapshot_is_replaced() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    store_as_an_older_build(
        &app,
        kaeso_core::kpmr::EMBEDDED,
        kaeso_server::services::kpmr::EMBEDDED_SOURCE,
        embedded_generated_at(),
    )
    .await;

    kaeso_server::services::kpmr::init(&app.state)
        .await
        .unwrap();
    assert!(mistral_models(&app) > 0);
    let (count, formatted): (i32, bool) =
        sqlx::query_as("SELECT model_count, format IS NOT NULL FROM kpmr_snapshot")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert_eq!(usize::try_from(count).unwrap(), embedded_model_count());
    assert!(formatted);
}

#[tokio::test]
async fn metrics_say_how_old_the_model_data_is_and_whether_the_last_sync_failed() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _local = metrics::set_default_local_recorder(&recorder);
    let s = TestServices::start().await;
    let mut data = common::kpmr::built_in();
    let served = common::kpmr::Served::new(data.to_string());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(&s, &[("KAESO_KPMR_URL", url.as_str())]).await;
    let owner = app.setup().await;
    let gauge = |name: &str| -> f64 {
        let text = handle.render();
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{name} ")))
            .unwrap_or_else(|| panic!("no {name} in {text}"))
            .parse()
            .unwrap()
    };
    let unix = |v: &Value| {
        time::OffsetDateTime::parse(
            v.as_str().unwrap(),
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap()
        .unix_timestamp() as f64
    };
    let card = app.get("/instance/system", &owner.cookie).await.body["model_data"].clone();
    assert_eq!(
        gauge("kaeso_kpmr_fetched_timestamp_seconds"),
        unix(&card["fetched_at"])
    );

    served.lock().unwrap().status = 503;
    assert!(sync(&app).await.is_err());
    let card = app.get("/instance/system", &owner.cookie).await.body["model_data"].clone();
    assert_eq!(gauge("kaeso_kpmr_last_attempt_failed"), 1.0);
    assert_eq!(
        gauge("kaeso_kpmr_last_attempt_timestamp_seconds"),
        unix(&card["last_attempt_at"])
    );

    served.lock().unwrap().status = 200;
    data["revision"] = json!("2099-01-01T00:00:00Z-metrics");
    data["generated_at"] = json!("2099-01-01T00:00:00Z");
    served.lock().unwrap().body = data.to_string();
    assert!(sync(&app).await.is_ok());
    let card = app.get("/instance/system", &owner.cookie).await.body["model_data"].clone();
    assert_eq!(gauge("kaeso_kpmr_last_attempt_failed"), 0.0);
    assert_eq!(
        gauge("kaeso_kpmr_fetched_timestamp_seconds"),
        unix(&card["fetched_at"]),
        "new data moves it"
    );
}

#[tokio::test]
async fn an_instance_admin_fetches_the_model_data_now() {
    let s = TestServices::start().await;
    let off = App::start(&s).await;
    let owner = off.setup().await;
    let r = off
        .post("/instance/kpmr/sync", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "Model data sync is off on this install; set `KAESO_KPMR_SYNC=true` to use it."
    );

    let served = common::kpmr::Served::new(kaeso_core::kpmr::EMBEDDED.to_owned());
    let url = common::kpmr::serve(served.clone()).await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_KPMR_URL", url.as_str()),
            ("KAESO_KPMR_SYNC", "true"),
        ],
    )
    .await;
    app.clock
        .set(after_the_built_in_snapshot(time::Duration::hours(6)));
    // Both gateways share the database, so the owner's session works on either.
    let sync = || app.post("/instance/kpmr/sync", json!({}), Some(&owner.cookie));
    let r = sync().await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["status"], "unchanged");

    let mut changed = common::kpmr::built_in();
    changed["providers"]["openai"]["models"]["gpt-new"] =
        json!({ "id": "gpt-new", "name": "GPT New" });
    served.lock().unwrap().body = changed.to_string();
    let r = sync().await;
    assert_eq!(
        r.body,
        json!({ "status": "applied", "price_changes": 0, "delisted": 0, "relisted": 0 })
    );
    assert!(
        app.state
            .kpmr
            .current()
            .snapshot
            .model("openai", "gpt-new")
            .is_some()
    );

    served.lock().unwrap().status = 500;
    let r = sync().await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{:?}", r.body);
    let system = app.get("/instance/system", &owner.cookie).await;
    assert!(
        system.body["model_data"]["last_error"].is_string(),
        "the System page says why: {:?}",
        system.body["model_data"]
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_media_model_names_the_format_of_its_providers_api_for_it() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let p = project(&app, &owner).await;
    let cases = [
        ("openai", "tts-1", json!({}), "openai_speech"),
        ("openai", "whisper-1", json!({}), "openai_transcriptions"),
        ("openai", "gpt-image-2", json!({}), "openai_images"),
        ("xai", "grok-imagine-video", json!({}), "xai_videos"),
        ("openai", "gpt-5-nano", json!({}), "openai_responses"),
        (
            "openai",
            "tts-1-hd",
            json!({ "egress_dialect": "openai_chat" }),
            "openai_chat",
        ),
    ];
    for (provider, model, overrides, dialect) in &cases {
        let added = add(
            &app,
            &owner,
            &p,
            json!({ "provider": provider, "model_id": model, "overrides": overrides }),
        )
        .await;
        assert_eq!(added["egress_dialect"], *dialect, "{provider}/{model}");
    }
    let listed = app
        .get(&format!("{}/models", base(&owner, &p)), &owner.cookie)
        .await;
    for (provider, model, _, dialect) in &cases {
        let entry = listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["provider"] == *provider && m["model_id"] == *model)
            .unwrap_or_else(|| panic!("{provider}/{model} is listed: {}", listed.body));
        assert_eq!(entry["egress_dialect"], *dialect, "{provider}/{model}");
    }
}

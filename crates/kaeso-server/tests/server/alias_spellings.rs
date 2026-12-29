#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::v1::{Answer, Capture, Env, call, chat, messages};
use common::{ORIGIN, Resp};
use serde_json::{Value, json};

const CLASH: &str =
    "The alias `opus-5.5` differs from this name only in case, `_` or `-`; choose another name.";

async fn env() -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    for (provider, model) in [("openai", "gpt-image-2"), ("openai", "gpt-4o-mini-tts")] {
        let r = env
            .app
            .post(
                &format!("{}/models", base(&env)),
                json!({ "provider": provider, "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
    }
    env
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn model_id(env: &Env, model: &str) -> String {
    env.app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await
        .body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap_or_else(|| panic!("{model} is in the catalogue"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn create(env: &Env, name: &str, model: &str) -> Resp {
    let route = json!({ "type": "model", "model": model_id(env, model).await });
    env.app
        .post(
            &format!("{}/aliases", base(env)),
            json!({ "name": name, "route": route }),
            Some(&env.owner.cookie),
        )
        .await
}

async fn alias(env: &Env, name: &str, model: &str) -> String {
    let r = create(env, name, model).await;
    assert_eq!(r.status, StatusCode::CREATED, "{name}: {:?}", r.body);
    r.body["id"].as_str().unwrap().to_owned()
}

async fn rename(env: &Env, id: &str, name: &str) -> Resp {
    env.app
        .call(
            Method::PATCH,
            &format!("{}/aliases/{id}", base(env)),
            Some(json!({ "name": name })),
            Some(&env.owner.cookie),
        )
        .await
}

// An alias saved before Kaeso refused names that spell alike: only the database can hold it now.
async fn saved_before(env: &Env, name: &str, model: &str) {
    let placeholder = alias(env, "saved-before", model).await;
    sqlx::query("UPDATE aliases SET name = $2 WHERE id = $1")
        .bind(common::uuid(&placeholder))
        .bind(name)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    kaeso_server::services::catalogue::forget(&env.app.state, common::uuid(&env.project)).await;
}

pub(crate) async fn key_for(env: &Env, model: &str) -> String {
    env.app
        .post(
            &format!("{}/keys", base(env)),
            json!({ "name": "one model", "models": [model] }),
            Some(&env.owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn chat_as(env: &Env, key: &str, model: &str) -> Answer {
    call(
        env,
        "/v1/chat/completions",
        Some(key),
        false,
        Some(chat(model, "Hi")),
    )
    .await
}

fn sent_model(env: &Env) -> String {
    env.mock.last().unwrap().json()["model"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

async fn gemini(env: &Env, path: &str, body: Value) -> Answer {
    let req = Request::builder()
        .uri(path)
        .method("POST")
        .header("x-goog-api-key", &env.key)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let (status, headers, body) = env.app.raw_bytes(req).await;
    Answer {
        status,
        headers,
        body,
    }
}

pub(crate) async fn upload_batch(env: &Env, key: &str, model: &str) -> Answer {
    let line = json!({ "custom_id": "a", "method": "POST", "url": "/v1/chat/completions", "body": chat(model, "Hi") })
        .to_string()
        + "\n";
    let form = kaeso_codecs::multipart::FormWriter::write(&[
        kaeso_codecs::multipart::FormField::Text("purpose", "batch"),
        kaeso_codecs::multipart::FormField::File(
            "file",
            "input.jsonl",
            "application/jsonl",
            line.as_bytes(),
        ),
    ]);
    let req = Request::builder()
        .uri("/v1/files")
        .method("POST")
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(header::CONTENT_TYPE, form.content_type())
        .body(Body::from(form.into_body()))
        .unwrap();
    let (status, headers, body) = env.app.raw_bytes(req).await;
    Answer {
        status,
        headers,
        body,
    }
}

pub(crate) async fn play(env: &Env, model: &str) -> Answer {
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/platform/v1{}/playground/responses", base(env)))
        .header(
            header::COOKIE,
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({ "model": model, "input": "Hi", "stream": true })).unwrap(),
        ))
        .unwrap();
    let (status, headers, body) = env.app.raw_bytes(req).await;
    Answer {
        status,
        headers,
        body,
    }
}

#[tokio::test]
async fn a_display_name_reaches_its_alias_on_every_endpoint() {
    let env = env().await;
    alias(&env, "opus-5.5", "claude-haiku-4-5").await;
    alias(&env, "small-embed", "text-embedding-3-small").await;
    alias(&env, "image-two", "gpt-image-2").await;
    alias(&env, "voice-mini", "gpt-4o-mini-tts").await;

    for (path, anthropic, body) in [
        ("/v1/chat/completions", false, chat("Opus 5.5", "Hi")),
        (
            "/v1/responses",
            false,
            json!({ "model": "Opus 5.5", "input": "Hi" }),
        ),
        ("/v1/messages", true, messages("Opus 5.5", "Hi")),
        (
            "/v1/messages/count_tokens",
            true,
            json!({ "model": "Opus 5.5", "messages": [{ "role": "user", "content": "Hi" }] }),
        ),
    ] {
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
        assert_eq!(sent_model(&env), "claude-haiku-4-5", "{path}");
    }

    let r = gemini(
        &env,
        "/v1beta/models/Opus%205.5:generateContent",
        json!({ "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "Gemini: {}", r.text());
    assert_eq!(sent_model(&env), "claude-haiku-4-5");

    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "Small Embed", "input": "Hi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "embeddings: {}", r.text());
    assert_eq!(sent_model(&env), "text-embedding-3-small");

    let r = call(
        &env,
        "/v1/images/generations",
        Some(&env.key),
        false,
        Some(json!({ "model": "IMAGE_TWO", "prompt": "A fox" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "images: {}", r.text());
    assert_eq!(sent_model(&env), "gpt-image-2");

    let r = call(
        &env,
        "/v1/audio/speech",
        Some(&env.key),
        false,
        Some(json!({ "model": "Voice Mini", "input": "Hi.", "voice": "alloy" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "speech: {}", r.text());
    assert_eq!(sent_model(&env), "gpt-4o-mini-tts");

    let r = play(&env, "Opus 5.5").await;
    assert_eq!(r.status, StatusCode::OK, "playground: {}", r.text());
    assert!(r.text().contains("response.completed"), "{}", r.text());
    assert_eq!(sent_model(&env), "claude-haiku-4-5");

    let r = upload_batch(&env, &env.key, "Opus 5.5").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "Line 1 of the file: `Opus 5.5` is an alias; a batch names one model.",
        "a batch line is read as the alias it spells, which batches refuse as they do by its name"
    );
}

#[tokio::test]
async fn the_log_keeps_the_apps_spelling_and_the_alias_and_listings_keep_the_alias_name() {
    let env = env().await;
    alias(&env, "opus-5.5", "claude-haiku-4-5").await;

    for name in [
        "Opus 5.5",
        " opus 5.5 ",
        "OPUS_5.5",
        "Opus  5.5",
        "opus--5.5",
    ] {
        let r = chat_as(&env, &env.key, name).await;
        assert_eq!(r.status, StatusCode::OK, "{name:?}: {}", r.text());
        assert_eq!(sent_model(&env), "claude-haiku-4-5", "{name:?}");
        let o = env
            .capture
            .recorded(r.header("kaeso-request-id").unwrap())
            .await;
        assert_eq!(o.requested_model.as_deref(), Some(name));
        assert_eq!(o.alias.as_deref(), Some("opus-5.5"));
        assert_eq!(o.model_id.as_deref(), Some("claude-haiku-4-5"));
    }

    let listed = call(&env, "/v1/models", Some(&env.key), false, None).await;
    let ids: Vec<String> = listed.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.iter().any(|i| i == "opus-5.5"), "{ids:?}");
    assert!(!ids.iter().any(|i| i.contains(' ')), "{ids:?}");

    let one = call(&env, "/v1/models/Opus%205.5", Some(&env.key), false, None).await;
    assert_eq!(one.status, StatusCode::OK, "{}", one.text());
    assert_eq!(one.json()["id"], "opus-5.5");
}

#[tokio::test]
async fn every_exact_name_comes_before_a_spelled_out_one() {
    let env = env().await;
    alias(&env, "GPT_4o", "claude-haiku-4-5").await;
    alias(&env, "Gpt-4o-Mini", "claude-haiku-4-5").await;

    for (name, sent) in [
        ("gpt-4o", "gpt-4o"),
        ("openai/gpt-4o", "gpt-4o"),
        ("gpt-4o-mini", "gpt-4o-mini"),
        ("GPT_4o", "claude-haiku-4-5"),
        ("GPT 4o", "claude-haiku-4-5"),
        ("gpt 4o mini", "claude-haiku-4-5"),
    ] {
        let r = chat_as(&env, &env.key, name).await;
        assert_eq!(r.status, StatusCode::OK, "{name:?}: {}", r.text());
        assert_eq!(sent_model(&env), sent, "{name:?}");
    }

    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "Text Embedding 3 Small", "input": "Hi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The model `Text Embedding 3 Small` does not exist or this key may not use it.",
        "a model id is never found by its spelling"
    );
}

#[tokio::test]
async fn a_spelling_two_saved_aliases_share_reaches_neither_and_names_the_ones_the_key_may_use() {
    let env = env().await;
    let first = alias(&env, "opus-5.5", "claude-haiku-4-5").await;
    saved_before(&env, "Opus_5.5", "gpt-4o").await;

    let r = chat_as(&env, &env.key, "Opus 5.5").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "model");
    assert_eq!(
        r.json()["error"]["message"],
        "The model `Opus 5.5` does not exist or this key may not use it; it could mean `Opus_5.5` or `opus-5.5`."
    );
    let one = call(&env, "/v1/models/Opus%205.5", Some(&env.key), false, None).await;
    assert_eq!(one.status, StatusCode::NOT_FOUND, "{}", one.text());
    assert_eq!(
        one.json()["error"]["message"],
        "The model `Opus 5.5` does not exist or this key may not use it; it could mean `Opus_5.5` or `opus-5.5`."
    );
    let r = create(&env, "opus-5.5", "gpt-4o").await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "an exact duplicate stays a conflict beside a pair saved before: {:?}",
        r.body
    );
    for (name, sent) in [("opus-5.5", "claude-haiku-4-5"), ("Opus_5.5", "gpt-4o")] {
        let r = chat_as(&env, &env.key, name).await;
        assert_eq!(r.status, StatusCode::OK, "{name}: {}", r.text());
        assert_eq!(sent_model(&env), sent, "an exact name still works");
    }

    let gpt_only = key_for(&env, &model_id(&env, "gpt-4o").await).await;
    let r = chat_as(&env, &gpt_only, "Opus 5.5").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The model `Opus 5.5` does not exist or this key may not use it; it could mean `Opus_5.5`."
    );
    let embed_only = key_for(&env, &model_id(&env, "text-embedding-3-small").await).await;
    let r = chat_as(&env, &embed_only, "Opus 5.5").await;
    assert_eq!(
        r.json()["error"]["message"],
        "The model `Opus 5.5` does not exist or this key may not use it.",
        "a key hears of no alias it may not use"
    );

    let listed = env
        .app
        .get(&format!("{}/aliases", base(&env)), &env.owner.cookie)
        .await;
    let clashes: Vec<(String, Value)> = listed.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["name"].as_str().unwrap().to_owned(),
                a["spelled_like"].clone(),
            )
        })
        .collect();
    assert_eq!(
        clashes.iter().find(|(n, _)| n == "opus-5.5").unwrap().1,
        json!(["Opus_5.5"])
    );
    assert_eq!(
        clashes.iter().find(|(n, _)| n == "Opus_5.5").unwrap().1,
        json!(["opus-5.5"])
    );
    let one = env
        .app
        .get(
            &format!("{}/aliases/{first}", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(one.body["spelled_like"], json!(["Opus_5.5"]));

    let route = json!({ "type": "model", "model": model_id(&env, "gpt-4o").await });
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/aliases/{first}", base(&env)),
            Some(json!({ "route": route })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "a pair saved before is never refused retroactively: {:?}",
        r.body
    );
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/aliases/{first}", base(&env)),
            Some(json!({ "name": "opus-5.5", "route": route })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "nor is an alias that sends its own name unchanged: {:?}",
        r.body
    );
    let r = rename(&env, &first, "opus-five").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["spelled_like"], json!([]));
    let r = chat_as(&env, &env.key, "Opus 5.5").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        sent_model(&env),
        "gpt-4o",
        "the one alias left with the spelling"
    );
}

#[tokio::test]
async fn a_name_another_alias_spells_the_same_is_refused_on_create_and_rename() {
    let env = env().await;
    let opus = alias(&env, "opus-5.5", "claude-haiku-4-5").await;
    let sonnet = alias(&env, "sonnet", "gpt-4o").await;

    for name in ["Opus_5.5", "OPUS-5.5", "opus--5.5", "opus_-5.5"] {
        let r = create(&env, name, "gpt-4o").await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{name}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "name");
        assert_eq!(r.body["error"]["message"], CLASH);
        let r = rename(&env, &sonnet, name).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{name}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "name");
        assert_eq!(r.body["error"]["message"], CLASH);
    }
    let r = create(&env, "opus-5.5", "gpt-4o").await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "The alias `opus-5.5` exists in this project."
    );
    let r = rename(&env, &opus, "Opus-5.5").await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "an alias may change its own spelling: {:?}",
        r.body
    );
    let r = rename(&env, &sonnet, "opus-5-5").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    let names: Vec<String> = env
        .app
        .get(&format!("{}/aliases", base(&env)), &env.owner.cookie)
        .await
        .body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");

    let path = format!("{}/aliases", base(&env));
    let route = json!({ "type": "model", "model": model_id(&env, "gpt-4o").await });
    let (a, b) = tokio::join!(
        env.app.post(
            &path,
            json!({ "name": "fast_chat", "route": route.clone() }),
            Some(&env.owner.cookie)
        ),
        env.app.post(
            &path,
            json!({ "name": "Fast-Chat", "route": route }),
            Some(&env.owner.cookie)
        ),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::CREATED, StatusCode::BAD_REQUEST],
        "two names that spell alike, sent at once: {:?} {:?}",
        a.body,
        b.body
    );
}

#[tokio::test]
async fn a_key_that_may_use_none_of_an_aliass_models_never_learns_its_name() {
    let env = env().await;
    alias(&env, "opus-5.5", "claude-haiku-4-5").await;
    let gpt_only = key_for(&env, &model_id(&env, "gpt-4o").await).await;

    let r = chat_as(&env, &gpt_only, "Opus 5.5").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The model `Opus 5.5` does not exist or this key may not use it.",
    );
    let r = call(&env, "/v1/models/Opus%205.5", Some(&gpt_only), false, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert!(!r.text().contains("opus-5.5"), "{}", r.text());
    for name in ["Opus 5.5", "opus-5.5"] {
        let r = upload_batch(&env, &gpt_only, name).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
        assert_eq!(
            r.json()["error"]["message"],
            format!("Line 1 of the file: no model `{name}` is available to this key."),
            "an alias the key may not use reads as no model at all"
        );
    }
}

#[tokio::test]
async fn a_change_writes_only_the_fields_it_names() {
    let env = env().await;
    let id = alias(&env, "fast-chat", "claude-haiku-4-5").await;
    let project = common::uuid(&env.project);
    let alias_id = common::uuid(&id);
    let gpt =
        kaeso_core::id::CatalogueModelId::from_uuid(common::uuid(&model_id(&env, "gpt-4o").await));
    let read = || async {
        kaeso_store::pg::catalogue::get_alias(&env.app.state.pg, project, alias_id)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    };
    let before = read().await;
    sqlx::query("UPDATE aliases SET name = 'slow-chat' WHERE id = $1")
        .bind(alias_id)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let step = kaeso_core::catalogue::route::Step::model(gpt);
    let written = kaeso_store::pg::catalogue::update_alias(
        &mut env.app.state.pg.acquire().await.unwrap(),
        project,
        alias_id,
        None,
        Some(&step),
    )
    .await
    .unwrap();
    assert_eq!(written, Some(true));
    let after = read().await;
    assert_eq!(
        after.name, "slow-chat",
        "a route change never puts back a name read before it"
    );
    assert_eq!(after.route, step);
    assert_ne!(after.route, before.route);
    kaeso_store::pg::catalogue::update_alias(
        &mut env.app.state.pg.acquire().await.unwrap(),
        project,
        alias_id,
        Some("fast-chat"),
        None,
    )
    .await
    .unwrap();
    let renamed = read().await;
    assert_eq!(renamed.name, "fast-chat");
    assert_eq!(renamed.route, step, "a rename keeps the route as it is now");
}

#[tokio::test]
async fn a_message_batch_reads_a_spelled_name_as_its_alias_and_hides_it_from_a_key_that_may_not_use_it()
 {
    let env = env().await;
    alias(&env, "opus-5.5", "claude-haiku-4-5").await;
    let gpt_only = key_for(&env, &model_id(&env, "gpt-4o").await).await;
    let body = json!({ "requests": [{ "custom_id": "a", "params": {
        "model": "Opus 5.5", "max_tokens": 50, "messages": [{ "role": "user", "content": "Hi" }]
    } }] });
    for (key, says) in [
        (&env.key, "`Opus 5.5` is an alias; a batch names one model."),
        (&gpt_only, "No model `Opus 5.5` is available to this key."),
    ] {
        let r = call(
            &env,
            "/v1/messages/batches",
            Some(key),
            true,
            Some(body.clone()),
        )
        .await;
        assert!(r.status.is_client_error(), "{}", r.text());
        assert!(r.text().contains(says), "{}", r.text());
        assert!(!r.text().contains("opus-5.5"), "{}", r.text());
    }
}

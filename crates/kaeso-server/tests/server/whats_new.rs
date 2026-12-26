#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::StatusCode;
use common::App;
use kaeso_store::pg::updates::{self, ReleaseRow};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const RUNNING: &str = env!("CARGO_PKG_VERSION");

fn release(version: &str) -> ReleaseRow {
    ReleaseRow {
        version: version.to_owned(),
        published_at: time::OffsetDateTime::UNIX_EPOCH,
        prerelease: false,
        notes: format!("## Added\n\n- Everything in {version}."),
        url: format!("https://github.com/logicplanes/kaeso/releases/tag/v{version}"),
        manifest: None,
        manifest_error: None,
        art: None,
    }
}

#[tokio::test]
async fn it_says_whether_the_install_was_updated_to_the_running_version() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let updated = async || app.get("/me/whats-new", &owner.cookie).await.body["updated"].clone();
    assert_eq!(updated().await, Value::Null, "the release isn't known");

    let set_up = kaeso_core::clock::Clock::now(&app.clock);
    for (published_at, expected) in [
        (set_up - time::Duration::hours(1), false),
        (set_up + time::Duration::hours(1), true),
    ] {
        let mut tx = app.state.pg.begin().await.unwrap();
        let running = ReleaseRow {
            published_at,
            ..release(RUNNING)
        };
        updates::replace_releases(&mut tx, &[running], None, RUNNING)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(updated().await, expected, "published {published_at}");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_new_user_sees_nothing_and_an_old_one_sees_every_release_since() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;

    let fresh = app.get("/me/whats-new", &owner.cookie).await;
    assert_eq!(fresh.status, StatusCode::OK);
    assert_eq!(fresh.body["current"], RUNNING);
    assert_eq!(fresh.body["seen"], Value::Null);
    assert_eq!(fresh.body["releases"], json!([]));
    assert_eq!(fresh.body["running"]["version"], RUNNING);
    assert_eq!(fresh.body["running"]["notes"], "");

    let seen = app
        .post("/me/whats-new/seen", json!({}), Some(&owner.cookie))
        .await;
    assert_eq!(seen.status, StatusCode::NO_CONTENT);
    let after = app.get("/me/whats-new", &owner.cookie).await;
    assert_eq!(after.body["seen"], RUNNING);
    assert_eq!(after.body["releases"], json!([]));

    let mut tx = app.state.pg.begin().await.unwrap();
    let art = json!({ "version": 1, "seed": 42, "style": "albers", "palette": 3 });
    let drawn = ReleaseRow {
        art: Some(art.clone()),
        ..release("0.0.2")
    };
    updates::replace_releases(&mut tx, &[release("0.0.1"), drawn], None, "0.0.2")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("UPDATE users SET seen_version = '0.0.1'")
        .execute(&app.state.pg)
        .await
        .unwrap();
    let behind = app.get("/me/whats-new", &owner.cookie).await;
    let versions: Vec<&str> = behind.body["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["version"].as_str().unwrap())
        .collect();
    assert_eq!(versions, [RUNNING, "0.0.2"]);
    assert_eq!(behind.body["releases"][0]["published_at"], Value::Null);
    assert_eq!(behind.body["releases"][0]["art"], Value::Null);
    assert_eq!(behind.body["releases"][1]["art"], art);
    assert_eq!(
        behind.body["releases"][1]["notes"],
        "## Added\n\n- Everything in 0.0.2."
    );

    app.post("/me/whats-new/seen", json!({}), Some(&owner.cookie))
        .await;
    let caught_up = app.get("/me/whats-new", &owner.cookie).await;
    assert_eq!(caught_up.body["releases"], json!([]));
    assert_eq!(caught_up.body["running"]["version"], RUNNING);
    s.cleanup().await;
}

#[tokio::test]
async fn a_pre_release_shows_only_on_an_install_that_takes_pre_releases() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let flagged = ReleaseRow {
        prerelease: true,
        ..release("0.0.2")
    };
    let mut tx = app.state.pg.begin().await.unwrap();
    updates::replace_releases(&mut tx, &[release("0.0.3"), flagged], None, "0.0.3")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("UPDATE users SET seen_version = '0.0.1'")
        .execute(&app.state.pg)
        .await
        .unwrap();
    for (channel, expected) in [
        ("stable", vec![RUNNING, "0.0.3"]),
        ("prerelease", vec![RUNNING, "0.0.3", "0.0.2"]),
    ] {
        let set = app
            .call(
                axum::http::Method::PATCH,
                "/instance/updates/settings",
                Some(json!({ "channel": channel })),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(set.status, StatusCode::OK, "{:?}", set.body);
        let news = app.get("/me/whats-new", &owner.cookie).await;
        let versions: Vec<&str> = news.body["releases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["version"].as_str().unwrap())
            .collect();
        assert_eq!(versions, expected, "{channel}");
    }
    s.cleanup().await;
}

#[test]
fn the_documented_artwork_fits_every_seed_and_palette() {
    let doc = serde_json::to_value(kaeso_server::platform::openapi()).unwrap();
    let art = &doc["components"]["schemas"]["ReleaseArtView"]["properties"];
    assert_eq!(art["seed"]["format"], "int64");
    assert_eq!(art["seed"]["minimum"], 0);
    assert_eq!(art["seed"]["maximum"], u64::from(u32::MAX));
    assert_eq!(art["palette"]["maximum"], 11);
    assert_eq!(art["version"]["minimum"], 1);
    assert_eq!(art["version"]["maximum"], 1);
}

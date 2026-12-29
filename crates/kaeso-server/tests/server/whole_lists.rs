#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::StatusCode;
use common::statements::{Statements, twice_alike};
use common::{App, Owner, uuid};
use kaeso_testkit::services::TestServices;
use tracing_subscriber::layer::SubscriberExt;

const WHOLE: usize = 1000;

/// A project and an organization with one row more in each of these lists than an answer holds.
async fn large(app: &App, owner: &Owner) -> String {
    let project = common::first_project(app, owner).await;
    let (org, at) = (uuid(&owner.org_id), uuid(&project));
    let pg = &app.state.pg;
    for sql in [
        "INSERT INTO users (id, email, name) \
         SELECT gen_random_uuid(), 'member' || n || '@example.com', 'Member ' || n \
         FROM generate_series(1, 1001) n WHERE $1::uuid IS NOT NULL AND $2::uuid IS NOT NULL",
        "INSERT INTO org_memberships (id, org_id, user_id, preset) \
         SELECT gen_random_uuid(), $1, id, 'member' FROM users \
         WHERE email LIKE 'member%' AND $2::uuid IS NOT NULL",
        "INSERT INTO project_memberships (id, project_id, user_id, preset) \
         SELECT gen_random_uuid(), $2, id, 'viewer' FROM users \
         WHERE email LIKE 'member%' AND $1::uuid IS NOT NULL",
        "INSERT INTO service_accounts (id, project_id, name, preset) \
         SELECT gen_random_uuid(), $2, 'account-' || n, 'viewer' \
         FROM generate_series(1, 1001) n WHERE $1::uuid IS NOT NULL",
        "INSERT INTO api_keys (id, org_id, project_id, user_id, name, secret_hash, secret_prefix, \
         secret_last4, inference, platform, created_by_kind) \
         SELECT gen_random_uuid(), $1, $2, id, name, sha256(id::text::bytea), 'abcdef', 'wxyz', \
         true, false, 'system' FROM users WHERE email LIKE 'member%'",
        "INSERT INTO projects (id, org_id, name) \
         SELECT gen_random_uuid(), $1, 'Project ' || n \
         FROM generate_series(1, 1001) n WHERE $2::uuid IS NOT NULL",
    ] {
        sqlx::query(sql)
            .bind(org)
            .bind(at)
            .execute(pg)
            .await
            .unwrap();
    }
    project
}

#[tokio::test]
async fn a_list_of_short_rows_answers_with_a_thousand_in_the_statements_of_one() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = large(&app, &owner).await;
    let org = format!("/orgs/{}", owner.org_id);
    let at = format!("{org}/projects/{project}");
    let get = async |path: String| app.get(&path, &owner.cookie).await;

    let statements = Statements::about(&["LIMIT", "FROM users", "FROM org_roles", "FROM groups"]);
    // With a single subscriber, a test on another thread could switch sqlx's events off for
    // every thread; a second one keeps them on.
    let _second = tracing::Dispatch::new(tracing_subscriber::registry());
    let _counted =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(statements.clone()));
    for list in [
        format!("{org}/members"),
        format!("{org}/projects"),
        format!("{at}/members"),
        format!("{at}/keys"),
        format!("{at}/service-accounts"),
    ] {
        let sent_for = async |limit: usize| {
            get(format!("{list}?limit={limit}")).await;
            statements.taken(&app.state.pg).await
        };
        sent_for(1).await;
        let for_one = twice_alike(async || sent_for(1).await).await;
        let for_all = twice_alike(async || sent_for(WHOLE).await).await;
        let whole = get(format!("{list}?limit={WHOLE}")).await;
        assert_eq!(whole.status, StatusCode::OK, "{list}: {:?}", whole.body);
        assert_eq!(
            whole.body["data"].as_array().unwrap().len(),
            WHOLE,
            "{list}"
        );
        assert_eq!(whole.body["has_more"], true, "{list}");
        assert!(!for_one.is_empty(), "{list}");
        assert_eq!(for_all, for_one, "{list}");

        let after = whole.body["next_cursor"].as_str().unwrap();
        let rest = get(format!("{list}?limit={WHOLE}&after={after}")).await;
        assert!(
            (1..=2).contains(&rest.body["data"].as_array().unwrap().len()),
            "{list}: {:?}",
            rest.body
        );
        assert_eq!(rest.body["has_more"], false, "{list}");

        let refused = get(format!("{list}?limit={}", WHOLE + 1)).await;
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{list}");
        assert_eq!(refused.body["error"]["param"], "limit", "{list}");
        assert_eq!(
            refused.body["error"]["message"], "`limit` must be between 1 and 1000.",
            "{list}"
        );
        let default = get(list.clone()).await;
        assert_eq!(default.body["data"].as_array().unwrap().len(), 20, "{list}");
    }
}

#[tokio::test]
async fn a_list_whose_rows_can_be_long_still_ends_at_a_hundred() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let org = format!("/orgs/{}", owner.org_id);
    let at = format!("{org}/projects/{project}");
    for list in [
        format!("{org}/audit-log"),
        format!("{org}/invites"),
        format!("{at}/logs"),
        format!("{at}/prompts"),
        format!("{at}/datasets"),
        format!("{org}/service-accounts?ids=svc_01k7a3f8m2xq4v9c5r6t8w0yz1"),
    ] {
        let and = if list.contains('?') { '&' } else { '?' };
        let r = app
            .get(&format!("{list}{and}limit=101"), &owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{list}: {:?}", r.body);
        assert_eq!(
            r.body["error"]["message"], "`limit` must be between 1 and 100.",
            "{list}"
        );
    }
}

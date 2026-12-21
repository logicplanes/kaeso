#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use kaeso_core::limits::{Kind, Limit, Measure, Period, Resets, Scope, ScopedModel, Subject};
use kaeso_store::pg::limits;
use kaeso_testkit::services::TestServices;
use rust_decimal::Decimal;
use uuid::Uuid;

// The statements of a 0.7.4 gateway, which still serves during a rolling update after this
// release migrated the database.
const EARLIER_GATEWAY_LISTS: &str = "SELECT id, org_id, project_id, level, user_id, service_account_id, api_key_id, kind, catalogue_model_id, \
     period, amount, currency, hard, alert_thresholds, created_at, updated_at, revision FROM limits WHERE project_id = $1 \
     ORDER BY level, id";
const EARLIER_GATEWAY_ADDS: &str = "INSERT INTO limits (id, org_id, project_id, level, user_id, service_account_id, api_key_id, kind, \
     catalogue_model_id, period, amount, currency, hard, alert_thresholds) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) ON CONFLICT DO NOTHING";

struct Env {
    s: TestServices,
    org: Uuid,
    project: Uuid,
    haiku: Uuid,
    sonnet: Uuid,
}

async fn env() -> Env {
    let s = TestServices::start().await;
    kaeso_store::pg::migrate(&s.pg).await.unwrap();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query(
        "INSERT INTO organizations (id, name, metadata_retention_days, content_retention_days) VALUES ($1, 'Acme', 90, 30)",
    )
    .bind(org)
    .execute(&s.pg)
    .await
    .unwrap();
    sqlx::query("INSERT INTO projects (id, org_id, name) VALUES ($1, $2, 'Checkout')")
        .bind(project)
        .bind(org)
        .execute(&s.pg)
        .await
        .unwrap();
    let mut ids = Vec::new();
    for model in ["claude-haiku-4-5", "claude-sonnet-4-5"] {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO catalogue_models (id, org_id, project_id, provider, model_id, custom, created_by_kind) \
             VALUES ($1, $2, $3, 'anthropic', $4, false, 'system')",
        )
        .bind(id)
        .bind(org)
        .bind(project)
        .bind(model)
        .execute(&s.pg)
        .await
        .unwrap();
        ids.push(id);
    }
    Env {
        s,
        org,
        project,
        haiku: ids[0],
        sonnet: ids[1],
    }
}

fn scoped(models: &[Uuid], providers: &[&str]) -> Scope {
    Scope::new(
        models
            .iter()
            .map(|id| ScopedModel {
                id: *id,
                provider: "anthropic".into(),
                called: String::new(),
            })
            .collect(),
        providers.iter().map(|p| (*p).to_owned()).collect(),
    )
}

fn budget(project: Uuid, scope: Scope) -> Limit {
    Limit {
        id: Uuid::now_v7(),
        subject: Subject::Project(project),
        kind: Kind::TokenBudget,
        scope,
        period: Period::Month,
        rolling: None,
        resets: Resets::default(),
        measure: Measure::default(),
        zone: None,
        zone_changed: None,
        amount: Decimal::from(1_000_000),
        currency: None,
        hard: true,
        thresholds: vec![50, 80, 100],
        projects: Vec::new(),
        session: None,
        each: false,
        bound: None,
        bound_org: None,
    }
}

async fn add(e: &Env, l: &Limit) {
    let mut db = e.s.pg.acquire().await.unwrap();
    assert!(
        limits::insert(&mut db, e.org, Some(e.project), l)
            .await
            .unwrap()
    );
}

async fn change(e: &Env, l: &Limit) {
    let mut tx = e.s.pg.begin().await.unwrap();
    assert!(
        limits::update(&mut tx, e.org, Some(e.project), l)
            .await
            .unwrap()
    );
    tx.commit().await.unwrap();
}

/// What a 0.7.4 gateway reads: each limit's model, by limit.
async fn as_earlier_gateways_read(e: &Env) -> Vec<(Uuid, Option<Uuid>)> {
    use sqlx::Row;
    sqlx::query(EARLIER_GATEWAY_LISTS)
        .bind(e.project)
        .fetch_all(&e.s.pg)
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get("id"), r.get("catalogue_model_id")))
        .collect()
}

fn model_of(read: &[(Uuid, Option<Uuid>)], id: Uuid) -> Option<Uuid> {
    read.iter().find(|(l, _)| *l == id).unwrap().1
}

#[tokio::test]
async fn an_earlier_gateway_reads_each_limit_with_the_model_it_counts() {
    let e = env().await;
    let every = budget(e.project, Scope::default());
    let haiku = budget(e.project, scoped(&[e.haiku], &[]));
    let both = budget(e.project, scoped(&[e.haiku, e.sonnet], &[]));
    let provider = budget(e.project, scoped(&[], &["anthropic"]));
    for l in [&every, &haiku, &both, &provider] {
        add(&e, l).await;
    }
    let read = as_earlier_gateways_read(&e).await;
    assert_eq!(read.len(), 4);
    assert_eq!(model_of(&read, every.id), None, "every model");
    assert_eq!(model_of(&read, haiku.id), Some(e.haiku));
    assert_eq!(
        model_of(&read, both.id),
        Some(both.id),
        "a scope it can't name matches no model, so it leaves the limit unchecked"
    );
    assert_eq!(model_of(&read, provider.id), Some(provider.id));
    e.s.cleanup().await;
}

#[tokio::test]
async fn the_model_an_earlier_gateway_reads_follows_a_changed_scope() {
    let e = env().await;
    let mut l = budget(e.project, scoped(&[e.haiku], &[]));
    add(&e, &l).await;
    l.scope = scoped(&[e.haiku, e.sonnet], &[]);
    change(&e, &l).await;
    assert_eq!(
        model_of(&as_earlier_gateways_read(&e).await, l.id),
        Some(l.id)
    );
    l.scope = scoped(&[e.sonnet], &[]);
    change(&e, &l).await;
    assert_eq!(
        model_of(&as_earlier_gateways_read(&e).await, l.id),
        Some(e.sonnet)
    );
    l.scope = Scope::default();
    change(&e, &l).await;
    assert_eq!(model_of(&as_earlier_gateways_read(&e).await, l.id), None);
    sqlx::query("DELETE FROM catalogue_models WHERE id = $1")
        .bind(e.sonnet)
        .execute(&e.s.pg)
        .await
        .unwrap();
    assert_eq!(model_of(&as_earlier_gateways_read(&e).await, l.id), None);
    e.s.cleanup().await;
}

#[tokio::test]
async fn a_limit_an_earlier_gateway_adds_for_one_model_counts_only_that_model_here() {
    let e = env().await;
    let id = Uuid::now_v7();
    let added = sqlx::query(EARLIER_GATEWAY_ADDS)
        .bind(id)
        .bind(e.org)
        .bind(e.project)
        .bind("project")
        .bind(None::<Uuid>)
        .bind(None::<Uuid>)
        .bind(None::<Uuid>)
        .bind("token_budget")
        .bind(e.haiku)
        .bind("month")
        .bind(Decimal::from(5000))
        .bind(None::<String>)
        .bind(true)
        .bind(vec![50_i16, 80, 100])
        .execute(&e.s.pg)
        .await
        .unwrap()
        .rows_affected();
    assert_eq!(added, 1);
    let rows = limits::list(&e.s.pg, e.project).await.unwrap();
    let row = rows.iter().find(|r| r.id == id).unwrap();
    assert!(row.scoped, "not a limit on every model");
    assert_eq!(row.models, vec![e.haiku]);
    assert_eq!(
        model_of(&as_earlier_gateways_read(&e).await, id),
        Some(e.haiku)
    );
    sqlx::query("DELETE FROM catalogue_models WHERE id = $1")
        .bind(e.haiku)
        .execute(&e.s.pg)
        .await
        .unwrap();
    assert!(
        limits::list(&e.s.pg, e.project)
            .await
            .unwrap()
            .iter()
            .all(|r| r.id != id),
        "the limit goes with its model, as it did on the earlier gateway"
    );
    e.s.cleanup().await;
}

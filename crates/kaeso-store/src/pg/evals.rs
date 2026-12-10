use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::{PgExecutor, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Run {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub dataset_id: Uuid,
    pub name: String,
    pub state: String,
    pub state_reason: String,
    pub scorers: Value,
    pub concurrency: i32,
    pub item_count: i32,
    pub estimate: Option<Decimal>,
    pub estimate_complete: bool,
    pub started_by_kind: String,
    pub started_by: Uuid,
    pub started_by_key: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
    pub cancel_requested_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Candidate {
    pub id: Uuid,
    pub run_id: Uuid,
    pub position: i32,
    pub model: String,
    pub prompt_id: Option<Uuid>,
    pub prompt_name: Option<String>,
    pub prompt_version: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct EvalResult {
    pub run_id: Uuid,
    pub candidate_id: Uuid,
    pub item_id: Uuid,
    pub state: String,
    pub attempts: i32,
    pub request_id: Option<Uuid>,
    pub reply: Option<Value>,
    pub scores: Value,
    pub cost: Option<Decimal>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub latency_ms: Option<i32>,
    pub error: Option<String>,
    pub finished_at: Option<OffsetDateTime>,
}

/// Per candidate: how far its results are, and what they cost.
#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Tally {
    pub candidate_id: Uuid,
    pub done: i64,
    pub failed: i64,
    /// Pending and running.
    pub open: i64,
    pub running: i64,
    pub cost: Option<Decimal>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub mean_latency_ms: Option<f64>,
}

pub struct NewRun<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub dataset_id: Uuid,
    pub name: &'a str,
    pub scorers: &'a Value,
    pub concurrency: i32,
    pub item_count: i32,
    pub estimate: Option<Decimal>,
    pub estimate_complete: bool,
    pub started_by_kind: &'a str,
    pub started_by: Uuid,
    pub started_by_key: Option<Uuid>,
    pub at: OffsetDateTime,
}

pub async fn insert(db: impl PgExecutor<'_>, r: &NewRun<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO eval_runs (id, org_id, project_id, dataset_id, name, state, scorers, concurrency, \
           item_count, estimate, estimate_complete, started_by_kind, started_by, started_by_key, created_at) \
         VALUES ($1, $2, $3, $4, $5, 'queued', $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        r.id,
        r.org_id,
        r.project_id,
        r.dataset_id,
        r.name,
        r.scorers,
        r.concurrency,
        r.item_count,
        r.estimate,
        r.estimate_complete,
        r.started_by_kind,
        r.started_by,
        r.started_by_key,
        r.at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert_candidate(db: impl PgExecutor<'_>, c: &Candidate) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO eval_candidates (id, run_id, position, model, prompt_id, prompt_name, prompt_version) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        c.id,
        c.run_id,
        c.position,
        c.model,
        c.prompt_id,
        c.prompt_name,
        c.prompt_version
    )
    .execute(db)
    .await?;
    Ok(())
}

/// One pending result for each candidate and each item the dataset holds now.
pub async fn insert_results(
    db: impl PgExecutor<'_>,
    run: Uuid,
    dataset: Uuid,
) -> Result<u64, StoreError> {
    Ok(sqlx::query!(
        "INSERT INTO eval_results (run_id, candidate_id, item_id, state) \
         SELECT $1, c.id, i.id, 'pending' FROM eval_candidates c CROSS JOIN dataset_items i \
         WHERE c.run_id = $1 AND i.dataset_id = $2",
        run,
        dataset
    )
    .execute(db)
    .await?
    .rows_affected())
}

pub async fn list(
    db: impl PgExecutor<'_>,
    project: Uuid,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Run>, StoreError> {
    Ok(sqlx::query_as!(
        Run,
        "SELECT id, org_id, project_id, dataset_id, name, state, state_reason, scorers, concurrency, item_count, \
           estimate, estimate_complete, started_by_kind, started_by, started_by_key, created_at, started_at, finished_at, \
           cancel_requested_at \
         FROM eval_runs WHERE project_id = $1 AND ($2::uuid IS NULL OR id < $2) ORDER BY id DESC LIMIT $3",
        project,
        after,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
) -> Result<Option<Run>, StoreError> {
    Ok(sqlx::query_as!(
        Run,
        "SELECT id, org_id, project_id, dataset_id, name, state, state_reason, scorers, concurrency, item_count, \
           estimate, estimate_complete, started_by_kind, started_by, started_by_key, created_at, started_at, finished_at, \
           cancel_requested_at \
         FROM eval_runs WHERE project_id = $1 AND id = $2",
        project,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn by_id(db: impl PgExecutor<'_>, id: Uuid) -> Result<Option<Run>, StoreError> {
    Ok(sqlx::query_as!(
        Run,
        "SELECT id, org_id, project_id, dataset_id, name, state, state_reason, scorers, concurrency, item_count, \
           estimate, estimate_complete, started_by_kind, started_by, started_by_key, created_at, started_at, finished_at, \
           cancel_requested_at \
         FROM eval_runs WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn candidates(
    db: impl PgExecutor<'_>,
    runs: &[Uuid],
) -> Result<Vec<Candidate>, StoreError> {
    Ok(sqlx::query_as!(
        Candidate,
        "SELECT id, run_id, position, model, prompt_id, prompt_name, prompt_version \
         FROM eval_candidates WHERE run_id = ANY($1) ORDER BY run_id, position",
        runs
    )
    .fetch_all(db)
    .await?)
}

/// Whether an eval that hasn't ended runs on the dataset, which keeps its items as they are.
pub async fn open_on(db: impl PgExecutor<'_>, dataset: Uuid) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM eval_runs WHERE dataset_id = $1 AND state IN ('queued', 'running')) AS "open!""#,
        dataset
    )
    .fetch_one(db)
    .await?)
}

pub async fn request_cancel(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE eval_runs SET cancel_requested_at = coalesce(cancel_requested_at, $2) WHERE id = $1",
        id,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Runs that haven't ended, oldest first.
pub async fn open(db: impl PgExecutor<'_>, limit: i64) -> Result<Vec<Run>, StoreError> {
    Ok(sqlx::query_as!(
        Run,
        "SELECT id, org_id, project_id, dataset_id, name, state, state_reason, scorers, concurrency, item_count, \
           estimate, estimate_complete, started_by_kind, started_by, started_by_key, created_at, started_at, finished_at, \
           cancel_requested_at \
         FROM eval_runs WHERE state IN ('queued', 'running') ORDER BY created_at, id LIMIT $1",
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn start(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE eval_runs SET state = 'running', started_at = $2 WHERE id = $1 AND state = 'queued'",
        id,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Ends a run that hasn't ended yet.
pub async fn end(
    db: impl PgExecutor<'_>,
    id: Uuid,
    state: &str,
    reason: &str,
    at: OffsetDateTime,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE eval_runs SET state = $2, state_reason = $3, finished_at = $4 \
         WHERE id = $1 AND state IN ('queued', 'running')",
        id,
        state,
        reason,
        at
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

/// Takes up to `n` results of a running run to work on, never more than its `concurrency` minus
/// the results in flight on any gateway: pending ones that may go, and ones whose lease ran out
/// because the gateway working on them stopped. A run someone cancelled gives none.
pub async fn claim(
    pool: &PgPool,
    run: Uuid,
    n: i64,
    now: OffsetDateTime,
    lease_until: OffsetDateTime,
) -> Result<Vec<EvalResult>, StoreError> {
    let mut tx = pool.begin().await?;
    // The run's row is locked so two gateways claiming at once can't both see room.
    let Some(concurrency) = sqlx::query_scalar!(
        "SELECT concurrency FROM eval_runs \
         WHERE id = $1 AND state = 'running' AND cancel_requested_at IS NULL FOR UPDATE",
        run
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(Vec::new());
    };
    let in_flight = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM eval_results WHERE run_id = $1 AND state = 'running' AND lease_until > $2"#,
        run,
        now
    )
    .fetch_one(&mut *tx)
    .await?;
    let n = n.min(i64::from(concurrency) - in_flight);
    if n <= 0 {
        return Ok(Vec::new());
    }
    let claimed = sqlx::query_as!(
        EvalResult,
        "UPDATE eval_results r SET state = 'running', lease_until = $4, attempts = r.attempts + 1 \
         FROM (SELECT run_id, item_id, candidate_id FROM eval_results \
               WHERE run_id = $1 AND ((state = 'pending' AND (not_before IS NULL OR not_before <= $3)) \
                 OR (state = 'running' AND lease_until <= $3)) \
               ORDER BY item_id, candidate_id LIMIT $2 FOR UPDATE SKIP LOCKED) picked \
         WHERE r.run_id = picked.run_id AND r.item_id = picked.item_id AND r.candidate_id = picked.candidate_id \
         RETURNING r.run_id, r.candidate_id, r.item_id, r.state, r.attempts, r.request_id, r.reply, r.scores, \
           r.cost, r.input_tokens, r.output_tokens, r.latency_ms, r.error, r.finished_at",
        run,
        n,
        now,
        lease_until
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(claimed)
}

/// Names the request a result's call is being sent as, so it can be found while it runs.
pub async fn sending(
    db: impl PgExecutor<'_>,
    r: &EvalResult,
    request_id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE eval_results SET request_id = $4, error = NULL \
         WHERE run_id = $1 AND item_id = $2 AND candidate_id = $3 AND state = 'running'",
        r.run_id,
        r.item_id,
        r.candidate_id,
        request_id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Moves the leases of results still being worked on to `until`.
pub async fn renew(
    db: impl PgExecutor<'_>,
    run: Uuid,
    keys: &[(Uuid, Uuid)],
    until: OffsetDateTime,
) -> Result<(), StoreError> {
    let (items, candidates): (Vec<Uuid>, Vec<Uuid>) = keys.iter().copied().unzip();
    sqlx::query!(
        "UPDATE eval_results SET lease_until = $4 \
         WHERE run_id = $1 AND state = 'running' \
           AND (item_id, candidate_id) IN (SELECT * FROM unnest($2::uuid[], $3::uuid[]))",
        run,
        &items,
        &candidates,
        until
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Whether the run's calls must stop: someone cancelled it, or it is gone.
pub async fn stopping(db: impl PgExecutor<'_>, run: Uuid) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT (cancel_requested_at IS NOT NULL OR state = 'cancelled') AS "stop!" FROM eval_runs WHERE id = $1"#,
        run
    )
    .fetch_optional(db)
    .await?
    .unwrap_or(true))
}

/// Puts a result back to wait, such as after a rate limit or when its run was cancelled during
/// its call; `attempts` keeps counting, and the last call's request and error stay to be seen.
pub async fn release(
    db: impl PgExecutor<'_>,
    r: &EvalResult,
    not_before: Option<OffsetDateTime>,
    request_id: Option<Uuid>,
    error: Option<&str>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE eval_results SET state = 'pending', not_before = $4, lease_until = NULL, \
           request_id = coalesce($5, request_id), error = $6 \
         WHERE run_id = $1 AND item_id = $2 AND candidate_id = $3 AND state = 'running'",
        r.run_id,
        r.item_id,
        r.candidate_id,
        not_before,
        request_id,
        error
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Hands a result back untried, as a gateway that stops does, for any gateway to take at once.
pub async fn give_back(db: impl PgExecutor<'_>, r: &EvalResult) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE eval_results SET state = 'pending', not_before = NULL, lease_until = NULL, \
           attempts = greatest(attempts - 1, 0) \
         WHERE run_id = $1 AND item_id = $2 AND candidate_id = $3 AND state = 'running'",
        r.run_id,
        r.item_id,
        r.candidate_id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Records a finished result: `state` is `done` or `failed`.
pub async fn finish(db: impl PgExecutor<'_>, r: &EvalResult) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE eval_results SET state = $4, request_id = $5, reply = $6, scores = $7, cost = $8, \
           input_tokens = $9, output_tokens = $10, latency_ms = $11, error = $12, finished_at = $13, \
           lease_until = NULL, not_before = NULL \
         WHERE run_id = $1 AND item_id = $2 AND candidate_id = $3",
        r.run_id,
        r.item_id,
        r.candidate_id,
        r.state,
        r.request_id,
        r.reply,
        r.scores,
        r.cost,
        r.input_tokens,
        r.output_tokens,
        r.latency_ms,
        r.error,
        r.finished_at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Whether the run has results left to do or being done.
pub async fn has_open_results(db: impl PgExecutor<'_>, run: Uuid) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM eval_results WHERE run_id = $1 AND state IN ('pending', 'running')) AS "open!""#,
        run
    )
    .fetch_one(db)
    .await?)
}

pub async fn tallies(
    db: impl PgExecutor<'_>,
    runs: &[Uuid],
) -> Result<Vec<(Uuid, Tally)>, StoreError> {
    let rows = sqlx::query!(
        r#"SELECT run_id AS "run_id!", candidate_id AS "candidate_id!",
             count(*) FILTER (WHERE state = 'done') AS "done!",
             count(*) FILTER (WHERE state = 'failed') AS "failed!",
             count(*) FILTER (WHERE state IN ('pending', 'running')) AS "open!",
             count(*) FILTER (WHERE state = 'running') AS "running!",
             sum(cost) AS cost, sum(input_tokens)::bigint AS input_tokens,
             sum(output_tokens)::bigint AS output_tokens, avg(latency_ms)::float8 AS mean_latency_ms
           FROM eval_results WHERE run_id = ANY($1) GROUP BY run_id, candidate_id"#,
        runs
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.run_id,
                Tally {
                    candidate_id: r.candidate_id,
                    done: r.done,
                    failed: r.failed,
                    open: r.open,
                    running: r.running,
                    cost: r.cost,
                    input_tokens: r.input_tokens,
                    output_tokens: r.output_tokens,
                    mean_latency_ms: r.mean_latency_ms,
                },
            )
        })
        .collect())
}

/// Every finished result's scores, for the means and pass rates per candidate.
pub async fn scores(db: impl PgExecutor<'_>, run: Uuid) -> Result<Vec<(Uuid, Value)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT candidate_id, scores FROM eval_results WHERE run_id = $1 AND state = 'done'",
        run
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.candidate_id, r.scores))
    .collect())
}

/// The run's items in order, each with its results; `after` is the last item id of the page
/// before.
pub async fn results(
    db: impl PgExecutor<'_>,
    run: Uuid,
    after: Option<Uuid>,
    items: i64,
) -> Result<Vec<EvalResult>, StoreError> {
    Ok(sqlx::query_as!(
        EvalResult,
        "SELECT run_id, candidate_id, item_id, state, attempts, request_id, reply, scores, cost, input_tokens, \
           output_tokens, latency_ms, error, finished_at \
         FROM eval_results WHERE run_id = $1 AND item_id IN \
           (SELECT DISTINCT item_id FROM eval_results WHERE run_id = $1 AND ($2::uuid IS NULL OR item_id > $2) \
            ORDER BY item_id LIMIT $3) \
         ORDER BY item_id, candidate_id",
        run,
        after,
        items
    )
    .fetch_all(db)
    .await?)
}

pub async fn count_running(db: impl PgExecutor<'_>, project: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM eval_runs WHERE project_id = $1 AND state = 'running'"#,
        project
    )
    .fetch_one(db)
    .await?)
}

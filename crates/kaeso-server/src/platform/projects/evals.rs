use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::body::{Body as HttpBody, Bytes};
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use kaeso_core::catalogue::resolve::{ResolveError, Resolved};
use kaeso_core::id::{
    DatasetId, DatasetItemId, EvalCandidateId, EvalRunId, OrgId, ProjectId, PromptId, RequestId,
    ServiceAccountId, UserId,
};
use kaeso_store::pg::datasets as dataset_store;
use kaeso_store::pg::evals::{self as store, Candidate, EvalResult, NewRun, Run, Tally};
use kaeso_store::pg::prompts as prompt_store;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{ARCHIVED, ensure_active};
use crate::platform::access::{Caller, Ctx};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::logs::{FeedbackView, feedback_of, log_store};
use crate::platform::pagination::{List, PageParams};
use crate::platform::params::{Path, Query, id_param};
use crate::platform::validate::validate_name;
use crate::services::evals::scorers::{self, SCORERS_MAX, Score, Scorer};
use crate::services::evals::{
    self as evals, CANDIDATES_MAX, CONCURRENCY_DEFAULT, CONCURRENCY_MAX, Priced,
};
use crate::services::exchange_rates::Money;
use crate::state::AppState;

pub const DATASET_IN_USE: &str = "An eval runs on this dataset; wait for it to end or cancel it.";

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A candidate of an eval: a model, and optionally a prompt of the library.")]
pub struct CandidateCreate {
    #[doc = "A model of the project's catalogue: its id, `provider/model`, or an alias."]
    #[schema(example = "claude-haiku-4-5")]
    pub model: String,
    #[doc = "A prompt of the library to fill in, by name or `prompt_…` id."]
    pub prompt: Option<String>,
    #[doc = "With `prompt`, the version to fill in; the one labelled `production` when left out.\n\
        The run keeps the number, so a label that moves later doesn't change it."]
    pub prompt_version: Option<i32>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new eval run.")]
pub struct EvalCreate {
    #[doc = "A name, 1 to 100 characters."]
    #[schema(example = "Haiku against Sonnet, December")]
    pub name: String,
    #[doc = "The dataset whose items it sends."]
    pub dataset_id: DatasetId,
    #[doc = "The candidates it compares, 1 to 8."]
    pub candidates: Vec<CandidateCreate>,
    #[doc = "How it scores each reply, up to 16: `exact_match`, `contains` (`text`), `regex`\n\
        (`pattern`), `valid_json`, `json_schema` (`schema`) and `judge` (`model`, `rubric`),\n\
        each with an optional `threshold` from 0 to 1 to pass (1, and 0.5 for `judge`)."]
    #[serde(default)]
    #[schema(value_type = Vec<std::collections::HashMap<String, serde_json::Value>>)]
    pub scorers: Vec<Value>,
    #[doc = "How many calls it makes at once, 1 to 16; 4 when left out."]
    pub concurrency: Option<i32>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "What an eval would run, to estimate it.")]
pub struct EvalEstimateRequest {
    #[doc = "The dataset."]
    pub dataset_id: DatasetId,
    #[doc = "The candidates."]
    pub candidates: Vec<CandidateCreate>,
    #[doc = "The scorers; a `judge` adds a call for each reply."]
    #[serde(default)]
    #[schema(value_type = Vec<std::collections::HashMap<String, serde_json::Value>>)]
    pub scorers: Vec<Value>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "What an eval may cost.")]
pub struct EvalEstimate {
    #[doc = "The model calls it makes, its judge's included."]
    pub calls: u64,
    #[doc = "The most it may cost in USD, as a decimal string: each item's input tokens, counted\n\
        roughly, and its most output tokens at each model's prices."]
    pub cost: String,
    #[doc = "The same in the organization's currency, at today's rate; `null` without one."]
    pub converted_cost: Option<String>,
    #[doc = "The organization's currency."]
    pub currency: String,
    #[doc = "False when a model has no known price or no output limit: the cost is then a lower\n\
        bound."]
    pub complete: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A prompt a candidate fills in.")]
pub struct CandidatePromptView {
    #[doc = "The prompt; `null` once it no longer exists."]
    pub id: Option<PromptId>,
    #[doc = "Its name when the run started."]
    pub name: String,
    #[doc = "The version."]
    pub version: i32,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "How one scorer judged a candidate's replies.")]
pub struct ScorerSummary {
    #[doc = "The scorer's place in the run's `scorers`."]
    pub scorer: usize,
    #[doc = "Its type, such as `exact_match`."]
    pub name: String,
    #[doc = "Replies it scored."]
    pub scored: u64,
    #[doc = "Of those, the ones that passed."]
    pub passed: u64,
    #[doc = "The mean score from 0 to 1; `null` before it scored one."]
    pub mean: Option<f64>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A candidate of an eval and how it did.")]
pub struct CandidateView {
    #[doc = "Id."]
    pub id: EvalCandidateId,
    #[doc = "Its place in the run."]
    pub position: i32,
    #[doc = "The model."]
    pub model: String,
    #[doc = "The prompt it fills in; `null` for none."]
    pub prompt: Option<CandidatePromptView>,
    #[doc = "Items it answered."]
    pub done: i64,
    #[doc = "Items whose call failed."]
    pub failed: i64,
    #[doc = "Items still to send, `running` included; 0 once the run ended."]
    pub open: i64,
    #[doc = "Items whose call is under way now; 0 once the run ended."]
    pub running: i64,
    #[doc = "Items the run ended before their call did, such as when it was cancelled."]
    pub skipped: i64,
    #[doc = "What its calls and their judging cost in USD, as a decimal string."]
    pub cost: String,
    #[doc = "The same in the organization's currency, at today's rate; `null` without one."]
    pub converted_cost: Option<String>,
    #[doc = "Input tokens."]
    pub input_tokens: i64,
    #[doc = "Output tokens."]
    pub output_tokens: i64,
    #[doc = "The mean time of its calls in milliseconds; `null` before one ended."]
    pub mean_latency_ms: Option<u64>,
    #[doc = "Per scorer, how its replies did; only on one eval, empty in a list of them."]
    pub scorers: Vec<ScorerSummary>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "An eval run: a dataset's items sent to each candidate, and the replies scored."
)]
pub struct EvalView {
    #[doc = "Id."]
    pub id: EvalRunId,
    #[doc = "The project."]
    pub project_id: ProjectId,
    #[doc = "The dataset."]
    pub dataset_id: DatasetId,
    #[doc = "Name."]
    pub name: String,
    #[doc = "`queued`, `running`, `completed`, `cancelled`, `budget_exhausted` or `failed`."]
    #[schema(example = "running")]
    pub state: String,
    #[doc = "Why it stopped, for `budget_exhausted` and `failed`; empty otherwise."]
    pub state_reason: String,
    #[doc = "The scorers, as given."]
    #[schema(value_type = Vec<std::collections::HashMap<String, serde_json::Value>>)]
    pub scorers: Value,
    #[doc = "Calls at once."]
    pub concurrency: i32,
    #[doc = "Items it sends to each candidate."]
    pub item_count: i32,
    #[doc = "Its estimate when it started, in USD; `null` without one."]
    pub estimate: Option<String>,
    #[doc = "Whether the estimate covers every call; false makes it a lower bound."]
    pub estimate_complete: bool,
    #[doc = "The member who started it, as whom it calls models."]
    pub started_by_user: Option<UserId>,
    #[doc = "The service account that started it."]
    pub started_by_service_account: Option<ServiceAccountId>,
    #[doc = "The organization's currency, for each candidate's `converted_cost`."]
    pub currency: String,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "When it began sending."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[doc = "When it ended."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub finished_at: Option<OffsetDateTime>,
    #[doc = "When someone asked to cancel it."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub cancel_requested_at: Option<OffsetDateTime>,
    #[doc = "Its candidates, in order, with how each did."]
    pub candidates: Vec<CandidateView>,
}

fn dec(d: Option<Decimal>) -> Decimal {
    d.unwrap_or_default()
}

fn ended(run: &Run) -> bool {
    !matches!(run.state.as_str(), "queued" | "running")
}

/// A result's state as people see it: one still open when its run ended was skipped, whichever
/// gateway had it.
fn result_state<'a>(run: &Run, state: &'a str) -> &'a str {
    match state {
        "pending" | "running" if ended(run) => "skipped",
        other => other,
    }
}

fn summaries(scorers: &[Scorer], scores: &[&Value]) -> Vec<ScorerSummary> {
    scorers
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut scored = 0u64;
            let mut passed = 0u64;
            let mut sum = 0.0;
            for result in scores {
                let parsed: Vec<Score> =
                    serde_json::from_value((*result).clone()).unwrap_or_default();
                if let Some(sc) = parsed.iter().find(|p| p.scorer == i)
                    && let Some(v) = sc.score
                {
                    scored += 1;
                    sum += v;
                    if sc.passed == Some(true) {
                        passed += 1;
                    }
                }
            }
            ScorerSummary {
                scorer: i,
                name: s.name().to_owned(),
                scored,
                passed,
                mean: (scored > 0).then_some(sum / scored as f64),
            }
        })
        .collect()
}

fn view(
    run: &Run,
    candidates: &[Candidate],
    tallies: &[(Uuid, Tally)],
    scores: Option<&[(Uuid, Value)]>,
    money: &Money,
) -> EvalView {
    let scorers = scorers::stored(&run.scorers);
    let user = run.started_by_kind == "user";
    EvalView {
        id: EvalRunId::from_uuid(run.id),
        project_id: ProjectId::from_uuid(run.project_id),
        dataset_id: DatasetId::from_uuid(run.dataset_id),
        name: run.name.clone(),
        state: run.state.clone(),
        state_reason: run.state_reason.clone(),
        scorers: run.scorers.clone(),
        concurrency: run.concurrency,
        item_count: run.item_count,
        estimate: run.estimate.map(|e| e.normalize().to_string()),
        estimate_complete: run.estimate_complete,
        started_by_user: user.then(|| UserId::from_uuid(run.started_by)),
        started_by_service_account: (!user).then(|| ServiceAccountId::from_uuid(run.started_by)),
        currency: money.code.clone(),
        created_at: run.created_at,
        started_at: run.started_at,
        finished_at: run.finished_at,
        cancel_requested_at: run.cancel_requested_at,
        candidates: candidates
            .iter()
            .filter(|c| c.run_id == run.id)
            .map(|c| {
                let t = tallies
                    .iter()
                    .find(|(r, t)| *r == run.id && t.candidate_id == c.id)
                    .map(|(_, t)| t.clone());
                let mine: Option<Vec<&Value>> = scores.map(|all| {
                    all.iter()
                        .filter(|(cand, _)| *cand == c.id)
                        .map(|(_, v)| v)
                        .collect()
                });
                let cost = dec(t.as_ref().and_then(|t| t.cost));
                let open = t.as_ref().map_or(0, |t| t.open);
                let running = t.as_ref().map_or(0, |t| t.running);
                let (open, running, skipped) = if ended(run) {
                    (0, 0, open)
                } else {
                    (open, running, 0)
                };
                CandidateView {
                    id: EvalCandidateId::from_uuid(c.id),
                    position: c.position,
                    model: c.model.clone(),
                    prompt: c.prompt_version.map(|version| CandidatePromptView {
                        id: c.prompt_id.map(PromptId::from_uuid),
                        name: c.prompt_name.clone().unwrap_or_default(),
                        version,
                    }),
                    done: t.as_ref().map_or(0, |t| t.done),
                    failed: t.as_ref().map_or(0, |t| t.failed),
                    open,
                    running,
                    skipped,
                    cost: cost.normalize().to_string(),
                    converted_cost: money.now(cost).map(|c| money.text(c)),
                    input_tokens: t.as_ref().and_then(|t| t.input_tokens).unwrap_or(0),
                    output_tokens: t.as_ref().and_then(|t| t.output_tokens).unwrap_or(0),
                    mean_latency_ms: t
                        .as_ref()
                        .and_then(|t| t.mean_latency_ms)
                        .map(|m| m.round().max(0.0) as u64),
                    scorers: mine.map_or_else(Vec::new, |m| summaries(&scorers, &m)),
                }
            })
            .collect(),
    }
}

async fn full_view(db: &mut PgConnection, run: &Run, money: &Money) -> ApiResult<EvalView> {
    let candidates = store::candidates(&mut *db, &[run.id]).await?;
    let tallies = store::tallies(&mut *db, &[run.id]).await?;
    let scores = store::scores(&mut *db, run.id).await?;
    Ok(view(run, &candidates, &tallies, Some(&scores), money))
}

/// Each candidate checked against the project's catalogue and library, with its prices.
struct Checked {
    candidates: Vec<Candidate>,
    priced: Vec<Priced>,
    scorers: Vec<Scorer>,
    judges: Vec<Priced>,
}

fn priced(
    state: &AppState,
    models: &kaeso_store::pg::catalogue::ProjectModels,
    name: &str,
) -> Option<Priced> {
    let entries: Vec<&kaeso_core::catalogue::Entry> = match models.catalogue.resolve(name).ok()? {
        Resolved::Model(e, _) => vec![e],
        Resolved::Alias(a) => a
            .route
            .models()
            .into_iter()
            .filter_map(|id| models.catalogue.model(id))
            .collect(),
    };
    let mut out = Priced {
        input: Some(Decimal::ZERO),
        output: Some(Decimal::ZERO),
        output_limit: Some(0),
    };
    for e in entries {
        let eff = crate::services::catalogue::effective(state, e, &models.providers)?;
        let f = &eff.fields;
        out.input = out.input.zip(f.input_price).map(|(a, b)| a.max(b));
        out.output = out.output.zip(f.output_price).map(|(a, b)| a.max(b));
        out.output_limit = out.output_limit.zip(f.output_limit).map(|(a, b)| a.max(b));
    }
    Some(out)
}

async fn check(
    state: &AppState,
    db: &mut PgConnection,
    models: &kaeso_store::pg::catalogue::ProjectModels,
    (project, run): (Uuid, Uuid),
    candidates: &[CandidateCreate],
    scorers: &[Value],
) -> ApiResult<Checked> {
    if candidates.is_empty() || candidates.len() > CANDIDATES_MAX {
        return Err(ApiError::invalid(
            "candidates",
            "An eval compares 1 to 8 candidates.",
        ));
    }
    if scorers.len() > SCORERS_MAX {
        return Err(ApiError::invalid(
            "scorers",
            "An eval has at most 16 scorers.",
        ));
    }
    let unknown = |name: &str, param: String| match models.catalogue.resolve(name) {
        Err(e @ ResolveError::Unreadable { .. }) => ApiError::invalid(&param, e.to_string()),
        _ => ApiError::invalid(
            &param,
            "The project's catalogue holds no model of this name.",
        ),
    };
    let mut out = Checked {
        candidates: Vec::new(),
        priced: Vec::new(),
        scorers: Vec::new(),
        judges: Vec::new(),
    };
    for (i, c) in candidates.iter().enumerate() {
        let model = c.model.trim();
        if model.is_empty() || model.len() > 200 {
            return Err(ApiError::invalid(
                &format!("candidates[{i}].model"),
                "Name the candidate's model, up to 200 characters.",
            ));
        }
        out.priced.push(
            priced(state, models, model)
                .ok_or_else(|| unknown(model, format!("candidates[{i}].model")))?,
        );
        let (prompt_id, prompt_name, prompt_version) = match &c.prompt {
            None if c.prompt_version.is_some() => {
                return Err(ApiError::invalid(
                    &format!("candidates[{i}].prompt_version"),
                    "`prompt_version` goes with `prompt`; name the prompt too.",
                ));
            }
            None => (None, None, None),
            Some(p) => {
                let id = match p.parse::<PromptId>() {
                    Ok(id) => Some(id.uuid()),
                    Err(_) => prompt_store::id_by_name(&mut *db, project, p).await?,
                };
                let head = match id {
                    Some(id) => prompt_store::get(&mut *db, project, id).await?,
                    None => None,
                }
                .filter(|h| h.archived_at.is_none())
                .ok_or_else(|| {
                    ApiError::invalid(
                        &format!("candidates[{i}].prompt"),
                        "The project's library holds no prompt of this name.",
                    )
                })?;
                let version = match c.prompt_version {
                    Some(v) => prompt_store::version(&mut *db, head.id, v)
                        .await?
                        .map(|v| v.version),
                    None => prompt_store::labelled(&mut *db, head.id, "production")
                        .await?
                        .map(|v| v.version),
                }
                .ok_or_else(|| {
                    ApiError::invalid(
                        &format!("candidates[{i}].prompt_version"),
                        "The prompt has no such version; name one, or label one production.",
                    )
                })?;
                (Some(head.id), Some(head.name), Some(version))
            }
        };
        out.candidates.push(Candidate {
            id: EvalCandidateId::new().uuid(),
            run_id: run,
            position: i32::try_from(i).unwrap_or(i32::MAX),
            model: model.to_owned(),
            prompt_id,
            prompt_name,
            prompt_version,
        });
    }
    for (i, raw) in scorers.iter().enumerate() {
        let s: Scorer = serde_json::from_value(raw.clone()).map_err(|_| {
            ApiError::invalid(
                &format!("scorers[{i}]"),
                "A scorer is an object with a `type` Kaeso knows and that type's fields.",
            )
        })?;
        s.check().map_err(|bad| {
            ApiError::invalid(&format!("scorers[{i}].{}", bad.field), bad.message)
        })?;
        if let Scorer::Judge { model, .. } = &s {
            out.judges.push(
                priced(state, models, model.trim())
                    .ok_or_else(|| unknown(model.trim(), format!("scorers[{i}].model")))?,
            );
        }
        out.scorers.push(s);
    }
    Ok(out)
}

async fn dataset_for_eval(
    db: &mut PgConnection,
    project: Uuid,
    id: DatasetId,
) -> ApiResult<dataset_store::Dataset> {
    let d = dataset_store::get(&mut *db, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::invalid("dataset_id", "The project holds no such dataset."))?;
    if d.archived_at.is_some() {
        return Err(ApiError::invalid(
            "dataset_id",
            "The dataset is archived; evals run on active datasets.",
        ));
    }
    if d.item_count == 0 {
        return Err(ApiError::invalid(
            "dataset_id",
            "The dataset holds no items; add some first.",
        ));
    }
    Ok(d)
}

async fn estimate_of(
    db: &mut PgConnection,
    dataset: Uuid,
    c: &Checked,
) -> ApiResult<evals::Estimate> {
    let sizes = dataset_store::sizes(&mut *db, dataset).await?;
    Ok(evals::estimate(&sizes, &c.priced, &c.judges))
}

fn money_view(state: &AppState, ctx: &Ctx, e: &evals::Estimate) -> ApiResult<EvalEstimate> {
    let money = Money::of(state, &ctx.org()?.org.currency);
    Ok(EvalEstimate {
        calls: e.calls,
        cost: e.cost.round_dp(6).normalize().to_string(),
        converted_cost: money.now(e.cost).map(|c| money.text(c)),
        currency: money.code.clone(),
        complete: e.complete,
    })
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/evals/estimate",
    summary = "Estimates what an eval would cost before it starts.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = EvalEstimateRequest,
    responses((status = 200, body = EvalEstimate))
)]
pub async fn estimate(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<EvalEstimateRequest>,
) -> ApiResult<Json<EvalEstimate>> {
    let project = ctx.project()?.project.id;
    let models = crate::services::catalogue::project_models(&state, project).await?;
    let mut db = state.pg.acquire().await?;
    let dataset = dataset_for_eval(&mut db, project, req.dataset_id).await?;
    let checked = check(
        &state,
        &mut db,
        &models,
        (project, Uuid::nil()),
        &req.candidates,
        &req.scorers,
    )
    .await?;
    let e = estimate_of(&mut db, dataset.id, &checked).await?;
    Ok(Json(money_view(&state, &ctx, &e)?))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/evals",
    summary = "Starts an eval: sends each item of the dataset to each candidate as the caller, and\n\
    scores the replies.",
    description = "The run waits in `queued` while the project has 2 running, then sends up to\n\
    `concurrency` calls at once. Each call counts against the caller's and the project's limits\n\
    and budgets and is logged with the source `eval`. A rate limit makes it wait; a used-up\n\
    budget ends it as `budget_exhausted`. The dataset's items can't change while it runs.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = EvalCreate,
    responses((status = 201, body = EvalView))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<EvalCreate>,
) -> ApiResult<(StatusCode, Json<EvalView>)> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let (kind, by) = match (ctx.acting_user(), ctx.acting_service_account()) {
        (_, Some(sa)) => ("service_account", sa),
        (Some(u), None) => ("user", u.uuid()),
        (None, None) => {
            return Err(ApiError::PermissionDenied(
                "Evals run as a member or a service account; use their session or key.".into(),
            ));
        }
    };
    let key = match &ctx.caller {
        Caller::ProjectKey(k) if !k.inference => {
            return Err(ApiError::PermissionDenied(
                "This key can't call models; use one that can to run evals.".into(),
            ));
        }
        Caller::ProjectKey(k) => Some(k.id),
        _ => None,
    };
    let name = validate_name("name", &req.name)?;
    let concurrency = req.concurrency.unwrap_or(CONCURRENCY_DEFAULT);
    if !(1..=CONCURRENCY_MAX).contains(&concurrency) {
        return Err(ApiError::invalid(
            "concurrency",
            "`concurrency` is from 1 to 16.",
        ));
    }
    let id = EvalRunId::new();
    let models = crate::services::catalogue::project_models(&state, project).await?;
    let mut tx = state.pg.begin().await?;
    // Item changes lock the dataset too, so its items stay as counted here.
    dataset_store::lock(&mut *tx, project, req.dataset_id.uuid()).await?;
    let dataset = dataset_for_eval(&mut tx, project, req.dataset_id).await?;
    let checked = check(
        &state,
        &mut tx,
        &models,
        (project, id.uuid()),
        &req.candidates,
        &req.scorers,
    )
    .await?;
    let e = estimate_of(&mut tx, dataset.id, &checked).await?;
    let scorers = serde_json::to_value(&checked.scorers).map_err(ApiError::internal)?;
    store::insert(
        &mut *tx,
        &NewRun {
            id: id.uuid(),
            org_id: ctx.org()?.org.id,
            project_id: project,
            dataset_id: dataset.id,
            name: &name,
            scorers: &scorers,
            concurrency,
            item_count: dataset.item_count,
            estimate: Some(e.cost.round_dp(9)),
            estimate_complete: e.complete,
            started_by_kind: kind,
            started_by: by,
            started_by_key: key,
            at: ctx.now,
        },
    )
    .await?;
    for c in &checked.candidates {
        store::insert_candidate(&mut *tx, c).await?;
    }
    store::insert_results(&mut *tx, id.uuid(), dataset.id).await?;
    let run = store::get(&mut *tx, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("eval"))?;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let v = full_view(&mut tx, &run, &money).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::EvalStart)
        .target("eval", id)
        .after(json!({
            "name": v.name,
            "dataset_id": v.dataset_id,
            "candidates": checked.candidates.iter().map(|c| json!({
                "model": c.model,
                "prompt": c.prompt_name,
                "prompt_version": c.prompt_version,
            })).collect::<Vec<_>>(),
            "scorers": checked.scorers.iter().map(Scorer::name).collect::<Vec<_>>(),
            "estimate": v.estimate,
        }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/evals",
    summary = "The project's evals, newest first.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), PageParams),
    responses((status = 200, body = List<EvalView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<PageParams>,
) -> ApiResult<Json<List<EvalView>>> {
    let page = page.page()?;
    let mut db = state.pg.acquire().await?;
    let rows = store::list(
        &mut *db,
        ctx.project()?.project.id,
        page.after,
        page.fetch(),
    )
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let candidates = store::candidates(&mut *db, &ids).await?;
    let tallies = store::tallies(&mut *db, &ids).await?;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    Ok(Json(List::from_rows(
        &page,
        rows,
        |r| r.id,
        |r| view(&r, &candidates, &tallies, None, &money),
    )))
}

async fn find(db: &mut PgConnection, ctx: &Ctx, id: &str) -> ApiResult<Run> {
    store::get(
        &mut *db,
        ctx.project()?.project.id,
        id_param::<EvalRunId>(id, "eval")?.uuid(),
    )
    .await?
    .ok_or_else(|| ApiError::not_found("eval"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/evals/{eval}",
    summary = "One eval, with how each candidate did per scorer.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("eval" = EvalRunId, Path)),
    responses((status = 200, body = EvalView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<EvalView>> {
    let mut db = state.pg.acquire().await?;
    let run = find(&mut db, &ctx, &id).await?;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    Ok(Json(full_view(&mut db, &run, &money).await?))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/evals/{eval}/cancel",
    summary = "Cancels an eval: calls in flight end, and no more start. Results so far stay.",
    description = "The eval is `cancelled` at once. Its calls in flight stop within seconds on\n\
    every gateway, and its results that hadn't ended are `skipped`; calls answered before keep\n\
    their replies and cost.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("eval" = EvalRunId, Path)),
    responses((status = 200, body = EvalView))
)]
pub async fn cancel(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<EvalView>> {
    let mut tx = state.pg.begin().await?;
    let run = find(&mut tx, &ctx, &id).await?;
    if !matches!(run.state.as_str(), "queued" | "running") {
        return Err(ApiError::Conflict("The eval has ended already.".into()));
    }
    store::request_cancel(&mut *tx, run.id, ctx.now).await?;
    store::end(&mut *tx, run.id, "cancelled", "", ctx.now).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::EvalCancel)
        .target("eval", EvalRunId::from_uuid(run.id))
        .before(json!({ "name": run.name, "state": run.state }))
        .write(&mut tx)
        .await?;
    let after = store::get(&mut *tx, run.project_id, run.id)
        .await?
        .ok_or_else(|| ApiError::not_found("eval"))?;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let v = full_view(&mut tx, &after, &money).await?;
    tx.commit().await?;
    // Other gateways stop the run's calls when they next look, within a second or two.
    state.evals.stop(run.id);
    Ok(Json(v))
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A candidate's result for one item.")]
pub struct ResultView {
    #[doc = "The candidate."]
    pub candidate_id: EvalCandidateId,
    #[doc = "`pending`, `running`, `done`, `failed`, or `skipped` when the run ended first."]
    pub state: String,
    #[doc = "The logged request of its last call, also while it runs; `null` before its first."]
    pub request_id: Option<RequestId>,
    #[doc = "The reply's text."]
    pub text: Option<String>,
    #[doc = "The reply's message as Chat Completions writes it, tool calls included."]
    #[schema(value_type = Option<std::collections::HashMap<String, serde_json::Value>>)]
    pub message: Option<Value>,
    #[doc = "Each scorer's score from 0 to 1, whether it passed and why; `score` is `null`\n\
        where it couldn't score."]
    #[schema(value_type = Vec<std::collections::HashMap<String, serde_json::Value>>)]
    pub scores: Value,
    #[doc = "Its cost in USD with its judging, as a decimal string."]
    pub cost: Option<String>,
    #[doc = "Input tokens."]
    pub input_tokens: Option<i64>,
    #[doc = "Output tokens."]
    pub output_tokens: Option<i64>,
    #[doc = "How long the call took in milliseconds."]
    pub latency_ms: Option<i32>,
    #[doc = "Why it failed; on a `pending` or `skipped` result, why its last call ended."]
    pub error: Option<String>,
    #[doc = "The feedback scores its request got, as the request log shows them."]
    pub feedback: Vec<FeedbackView>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "One item of an eval, with every candidate's result side by side.")]
pub struct EvalItemView {
    #[doc = "The item."]
    pub item_id: DatasetItemId,
    #[doc = "The item's request; `null` once it was removed from the dataset."]
    #[schema(value_type = Option<std::collections::HashMap<String, serde_json::Value>>)]
    pub input: Option<Value>,
    #[doc = "What the item expects; `null` for nothing."]
    #[schema(value_type = serde_json::Value)]
    pub expected: Option<Value>,
    #[doc = "The values the item gives a prompt's variables."]
    #[schema(value_type = Option<std::collections::HashMap<String, String>>)]
    pub variables: Option<Value>,
    #[doc = "Each candidate's result, in the candidates' order."]
    pub results: Vec<ResultView>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/evals/{eval}/results",
    summary = "An eval's items in order, each with every candidate's reply and scores.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("eval" = EvalRunId, Path),
        PageParams
    ),
    responses((status = 200, body = List<EvalItemView>))
)]
pub async fn results(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Query(page): Query<PageParams>,
) -> ApiResult<Json<List<EvalItemView>>> {
    let page = page.page()?;
    let mut db = state.pg.acquire().await?;
    let run = find(&mut db, &ctx, &id).await?;
    let rows = store::results(&mut *db, run.id, page.after, page.fetch()).await?;
    let candidates = store::candidates(&mut *db, &[run.id]).await?;
    let mut item_ids: Vec<Uuid> = rows.iter().map(|r| r.item_id).collect();
    item_ids.dedup();
    let items = dataset_store::items_by_id(&mut *db, run.dataset_id, &item_ids).await?;
    drop(db);
    let requests: Vec<Uuid> = rows.iter().filter_map(|r| r.request_id).collect();
    let scope = ctx.project()?;
    let feedback = match log_store(&state) {
        Ok(ch) if !requests.is_empty() => feedback_of(
            ch,
            run.org_id,
            run.project_id,
            &requests,
            scope
                .rights
                .contains(kaeso_core::rights::ProjectRight::LogsContentView),
        )
        .await
        .unwrap_or_default(),
        _ => Vec::new(),
    };
    let position = |c: Uuid| {
        candidates
            .iter()
            .find(|x| x.id == c)
            .map_or(i32::MAX, |x| x.position)
    };
    let mut grouped: Vec<(Uuid, Vec<&EvalResult>)> = Vec::new();
    for r in &rows {
        match grouped.last_mut() {
            Some((item, list)) if *item == r.item_id => list.push(r),
            _ => grouped.push((r.item_id, vec![r])),
        }
    }
    let views: Vec<EvalItemView> = grouped
        .into_iter()
        .map(|(item, mut list)| {
            list.sort_by_key(|r| position(r.candidate_id));
            let found = items.iter().find(|i| i.id == item);
            EvalItemView {
                item_id: DatasetItemId::from_uuid(item),
                input: found.map(|i| i.input.clone()),
                expected: found.and_then(|i| i.expected.clone()),
                variables: found.map(|i| i.variables.clone()),
                results: list
                    .into_iter()
                    .map(|r| ResultView {
                        candidate_id: EvalCandidateId::from_uuid(r.candidate_id),
                        state: result_state(&run, &r.state).to_owned(),
                        request_id: r.request_id.map(RequestId::from_uuid),
                        text: r
                            .reply
                            .as_ref()
                            .and_then(|v| v.get("text"))
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        message: r.reply.as_ref().and_then(|v| v.get("message")).cloned(),
                        scores: r.scores.clone(),
                        cost: r.cost.map(|c| c.normalize().to_string()),
                        input_tokens: r.input_tokens,
                        output_tokens: r.output_tokens,
                        latency_ms: r.latency_ms,
                        error: r.error.clone(),
                        feedback: r
                            .request_id
                            .map(|q| {
                                feedback
                                    .iter()
                                    .filter(|(id, _)| *id == q)
                                    .map(|(_, f)| f.clone())
                                    .collect()
                            })
                            .unwrap_or_default(),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Json(List::from_rows(
        &page,
        views,
        |v| v.item_id.uuid(),
        |v| v,
    )))
}

fn csv_text(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/evals/{eval}/export",
    summary = "An eval's results as CSV: one row per item and candidate, with each scorer's score.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("eval" = EvalRunId, Path)),
    responses((status = 200, content_type = "text/csv", body = String))
)]
pub async fn export(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Response> {
    let (run, candidates) = {
        let mut db = state.pg.acquire().await?;
        let run = find(&mut db, &ctx, &id).await?;
        let candidates = store::candidates(&mut *db, &[run.id]).await?;
        (run, candidates)
    };
    ctx.audit(Some(ctx.org()?.id()), Action::EvalExport)
        .target("eval", EvalRunId::from_uuid(run.id))
        .write(&mut *state.pg.acquire().await?)
        .await?;
    let scorers = scorers::stored(&run.scorers);
    let mut head = String::from(
        "item_id,candidate,model,prompt,prompt_version,state,request_id,reply,cost_usd,input_tokens,output_tokens,latency_ms,error",
    );
    for (i, s) in scorers.iter().enumerate() {
        head.push_str(&format!(",{}_{i}_score,{}_{i}_passed", s.name(), s.name()));
    }
    head.push('\n');
    let by_id: HashMap<Uuid, Candidate> = candidates.into_iter().map(|c| (c.id, c)).collect();
    let pg = state.pg.clone();
    let run_id = run.id;
    let count = scorers.len();
    let run = Arc::new(run);
    let stream = futures::stream::unfold(
        (Some(head), None::<Uuid>, false),
        move |(head, after, done)| {
            let pg = pg.clone();
            let by_id = by_id.clone();
            let run = run.clone();
            async move {
                if let Some(h) = head {
                    return Some((Ok::<_, std::io::Error>(Bytes::from(h)), (None, after, done)));
                }
                if done {
                    return None;
                }
                let rows = match store::results(&pg, run_id, after, 100).await {
                    Ok(rows) => rows,
                    Err(e) => {
                        tracing::warn!(error = %e, "an eval export stopped");
                        return Some((
                            Err(std::io::Error::other("export stopped")),
                            (None, after, true),
                        ));
                    }
                };
                let last = rows.last().map(|r| r.item_id)?;
                let items = rows
                    .iter()
                    .map(|r| r.item_id)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                let mut out = String::new();
                for r in &rows {
                    let c = by_id.get(&r.candidate_id);
                    let scores: Vec<Score> =
                        serde_json::from_value(r.scores.clone()).unwrap_or_default();
                    let text = r
                        .reply
                        .as_ref()
                        .and_then(|v| v.get("text"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    out.push_str(
                        &[
                            csv_text(&DatasetItemId::from_uuid(r.item_id).to_string()),
                            c.map_or(String::new(), |c| c.position.to_string()),
                            csv_text(c.map_or("", |c| c.model.as_str())),
                            csv_text(c.and_then(|c| c.prompt_name.as_deref()).unwrap_or("")),
                            c.and_then(|c| c.prompt_version)
                                .map(|v| v.to_string())
                                .unwrap_or_default(),
                            csv_text(result_state(&run, &r.state)),
                            csv_text(
                                &r.request_id
                                    .map(|q| RequestId::from_uuid(q).to_string())
                                    .unwrap_or_default(),
                            ),
                            csv_text(text),
                            r.cost
                                .map(|c| c.normalize().to_string())
                                .unwrap_or_default(),
                            r.input_tokens.map(|n| n.to_string()).unwrap_or_default(),
                            r.output_tokens.map(|n| n.to_string()).unwrap_or_default(),
                            r.latency_ms.map(|n| n.to_string()).unwrap_or_default(),
                            csv_text(r.error.as_deref().unwrap_or("")),
                        ]
                        .join(","),
                    );
                    for i in 0..count {
                        let s = scores.iter().find(|s| s.scorer == i);
                        out.push(',');
                        out.push_str(
                            &s.and_then(|s| s.score)
                                .map(|v| v.to_string())
                                .unwrap_or_default(),
                        );
                        out.push(',');
                        out.push_str(
                            &s.and_then(|s| s.passed)
                                .map(|v| v.to_string())
                                .unwrap_or_default(),
                        );
                    }
                    out.push('\n');
                }
                Some((Ok(Bytes::from(out)), (None, Some(last), items < 100)))
            }
        },
    );
    let mut resp = Response::new(HttpBody::from_stream(stream));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&format!(
        "attachment; filename=\"kaeso-eval-{}.csv\"",
        EvalRunId::from_uuid(run_id)
    )) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(resp)
}

/// Refuses a change to a dataset's items while an eval runs on it.
pub async fn ensure_not_in_use(db: &mut PgConnection, dataset: Uuid) -> ApiResult<()> {
    if store::open_on(&mut *db, dataset).await? {
        return Err(ApiError::Conflict(DATASET_IN_USE.into()));
    }
    Ok(())
}

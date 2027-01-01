pub mod flights;
pub mod scorers;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use kaeso_core::id::RequestId;
use kaeso_kpp::{DialectId, ErrorKind, Retry};
use kaeso_store::pg::datasets as items;
use kaeso_store::pg::evals::{self as store, Candidate, EvalResult, Run};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::jobs::{JobError, Ran};
use crate::model_api::hooks::{Caller as ModelCaller, Source};
use crate::model_api::pipeline::{self, Failure, Incoming, Stage};
use crate::state::AppState;
pub use flights::Flights;
use scorers::{Score, Scorer};

pub const CANDIDATES_MAX: usize = 8;
pub const CONCURRENCY_DEFAULT: i32 = 4;
pub const CONCURRENCY_MAX: i32 = 16;
pub const RUNNING_PER_PROJECT: i64 = 2;

// The gateway sending a result's call renews its lease every `flights::RENEW_EVERY`, so a lease
// runs out only when that gateway stopped, and another takes the result over within a minute.
pub(crate) const LEASE: Duration = Duration::seconds(60);
const TRIES: i32 = 3;
// A provider can answer 429 for good, such as a model whose quota is gone without saying so; the
// result fails after this many tries so its run still ends. Kaeso's own rate limits always lift
// with their window, so a result waits them out however often.
const PROVIDER_RATE_LIMITED_TRIES: i32 = 20;
const RATE_LIMIT_WAIT: Duration = Duration::seconds(30);
const REPLY_BYTES_MAX: usize = 4 * 1024 * 1024;

pub const ITEM_REMOVED: &str = "The item was removed from the dataset.";
const NOT_JSON: &str = "The reply wasn't a Chat Completions reply Kaeso can read.";
pub const CANCELLED_IN_FLIGHT: &str = "The eval was cancelled before this call ended.";
pub const KEY_REVOKED: &str = "The key this eval was started with can no longer call models.";

/// The calls a run makes and what they may cost, in US dollars.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estimate {
    pub calls: u64,
    pub cost: Decimal,
    /// False when a model has no price, or the requests set no output limit: the cost is then
    /// a lower bound.
    pub complete: bool,
}

/// A candidate's model, for the estimate: its prices per million tokens, when known.
pub struct Priced {
    pub input: Option<Decimal>,
    pub output: Option<Decimal>,
    pub output_limit: Option<u64>,
}

/// Adds up each item's input tokens, counted from its size, times each candidate's input price,
/// and its most output tokens times its output price; a judge adds a call per reply.
pub fn estimate(
    items: &[(i32, Option<i64>)],
    candidates: &[Priced],
    judges: &[Priced],
) -> Estimate {
    let mut e = Estimate {
        calls: 0,
        cost: Decimal::ZERO,
        complete: true,
    };
    let million = Decimal::from(1_000_000u32);
    for (bytes, asked_out) in items {
        let tokens = kaeso_core::estimate::tokens_of_bytes(u64::try_from(*bytes).unwrap_or(0));
        let asked_out = asked_out.and_then(|n| u64::try_from(n).ok());
        for c in candidates {
            e.calls += 1;
            let out = asked_out.or(c.output_limit);
            match (c.input, c.output, out) {
                (Some(i), Some(o), Some(out)) => {
                    e.cost +=
                        Decimal::from(tokens) * i / million + Decimal::from(out) * o / million;
                }
                (Some(i), _, _) => {
                    e.cost += Decimal::from(tokens) * i / million;
                    e.complete = false;
                }
                _ => e.complete = false,
            }
            for j in judges {
                e.calls += 1;
                let judged = tokens + out.unwrap_or(0) + 200;
                match (j.input, j.output) {
                    (Some(i), Some(o)) => {
                        e.cost += Decimal::from(judged) * i / million
                            + Decimal::from(300u32) * o / million;
                    }
                    _ => e.complete = false,
                }
            }
        }
    }
    e
}

/// JSON with every character outside ASCII written as `\u` escapes, as a header value must be.
pub fn ascii_json(v: &Value) -> String {
    let text = v.to_string();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for u in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

/// What a call of the pipeline came back with.
struct Called {
    request_id: Uuid,
    status: u16,
    body: Value,
    cost: Option<Decimal>,
    latency_ms: i32,
    refused: Option<Refused>,
}

#[derive(Clone, Debug)]
struct Refused {
    kind: ErrorKind,
    message: String,
    retry: Option<Retry>,
    retry_after: Option<std::time::Duration>,
    stage: Stage,
    dropped: bool,
}

fn caller_of(run: &Run) -> ModelCaller {
    let user = run.started_by_kind == "user";
    ModelCaller {
        org_id: run.org_id,
        project_id: run.project_id,
        key_id: run.started_by_key,
        user_id: user.then_some(run.started_by),
        service_account_id: (!user).then_some(run.started_by),
    }
}

async fn call(
    state: &AppState,
    run: &Run,
    request_id: RequestId,
    headers: HeaderMap,
    body: Vec<u8>,
) -> Called {
    let seen: Arc<Mutex<Option<Refused>>> = Arc::new(Mutex::new(None));
    let noted = seen.clone();
    let incoming = Incoming {
        http1: false,
        ingress: DialectId::OpenAiChat,
        kind: kaeso_kpp::RequestKind::Generate,
        headers,
        body: Body::from(body),
        request_id,
        client_ip: None,
        caller: Some(caller_of(run)),
        source: Source::Eval,
        stream_only: false,
        max_body: state.config.body_limits.model_api.as_usize(),
        alias: None,
        gemini: None,
        image: None,
        transcription: None,
        elevenlabs: None,
        video: None,
        generation: None,
        eval_run: Some(run.id),
        classifying: None,
    };
    let started = Instant::now();
    let resp = pipeline::serve_with(state.clone(), incoming, move |f: &Failure| {
        if let Ok(mut slot) = noted.lock() {
            *slot = Some(Refused {
                kind: f.err.kind.clone(),
                message: f.err.message.clone(),
                retry: f.err.retry,
                retry_after: f.err.retry_after,
                stage: f.stage.clone(),
                dropped: f.dropped,
            });
        }
        let status = f
            .err
            .status
            .and_then(|s| StatusCode::from_u16(s).ok())
            .unwrap_or(StatusCode::BAD_GATEWAY);
        (status, axum::Json(json!({ "error": f.err.message }))).into_response()
    })
    .await;
    let status = resp.status().as_u16();
    let cost = resp
        .headers()
        .get(pipeline::COST_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<Decimal>().ok());
    let bytes = crate::http::body::read(resp.into_body(), REPLY_BYTES_MAX)
        .await
        .unwrap_or_default();
    let latency_ms = i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX);
    let refused = seen.lock().ok().and_then(|mut s| s.take());
    Called {
        request_id: request_id.uuid(),
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        cost,
        latency_ms,
        refused,
    }
}

/// The text of a Chat Completions reply, its message and usage.
struct Reply {
    text: String,
    message: Value,
    finish_reason: Value,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
}

fn reply_of(body: &Value) -> Option<Reply> {
    let choice = body.get("choices")?.get(0)?;
    let message = choice.get("message")?.clone();
    let text = match message.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .concat(),
        _ => String::new(),
    };
    let usage = body.get("usage");
    let n = |k: &str| usage.and_then(|u| u.get(k)).and_then(Value::as_i64);
    Some(Reply {
        text,
        finish_reason: choice.get("finish_reason").cloned().unwrap_or(Value::Null),
        message,
        input_tokens: n("prompt_tokens"),
        output_tokens: n("completion_tokens"),
    })
}

/// What to do with a result after its call.
enum Next {
    Done(EvalResult),
    /// Try again from `at`; the call that failed stays to be seen.
    Wait(OffsetDateTime, Option<Failed>),
    /// The run can't go on, such as a used-up budget; the result waits as it was.
    EndRun(&'static str, String, Failed),
}

struct Failed {
    request_id: Uuid,
    error: String,
}

impl Failed {
    fn of(called: &Called, refused: &Refused) -> Failed {
        Failed {
            request_id: called.request_id,
            error: refused.message.clone(),
        }
    }
}

fn header(name: &'static str, value: &str) -> Option<(HeaderName, HeaderValue)> {
    Some((
        HeaderName::from_static(name),
        HeaderValue::from_str(value).ok()?,
    ))
}

fn last_user_text(input: &Value) -> String {
    input
        .get("messages")
        .and_then(Value::as_array)
        .and_then(|m| {
            m.iter()
                .rev()
                .find(|m| m.get("role").and_then(Value::as_str) == Some("user"))
        })
        .and_then(|m| match m.get("content") {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Array(parts)) => Some(
                parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

fn failed(mut r: EvalResult, error: &str, now: OffsetDateTime) -> EvalResult {
    r.state = "failed".into();
    r.error = Some(error.to_owned());
    r.finished_at = Some(now);
    r
}

// A refusal the run can wait out, one that ends the run, or one that fails only this result.
fn after_refusal(state: &AppState, r: EvalResult, called: &Called, refused: &Refused) -> Next {
    let now = state.clock.now();
    let wait = |d: std::time::Duration| now + Duration::try_from(d).unwrap_or(RATE_LIMIT_WAIT);
    let failed_call = || Failed::of(called, refused);
    match (&refused.stage, refused.retry, &refused.kind) {
        (Stage::Limits, Some(Retry::AfterReset), _) => {
            Next::EndRun("budget_exhausted", refused.message.clone(), failed_call())
        }
        (Stage::Caller | Stage::NoApiAccess(_), _, _) => {
            Next::EndRun("failed", refused.message.clone(), failed_call())
        }
        (Stage::Limits, _, ErrorKind::RateLimited) if refused.retry != Some(Retry::Futile) => {
            Next::Wait(
                refused.retry_after.map_or(now + RATE_LIMIT_WAIT, wait),
                Some(failed_call()),
            )
        }
        (_, _, ErrorKind::RateLimited)
            if refused.retry != Some(Retry::Futile) && r.attempts < PROVIDER_RATE_LIMITED_TRIES =>
        {
            Next::Wait(
                refused.retry_after.map_or(now + RATE_LIMIT_WAIT, wait),
                Some(failed_call()),
            )
        }
        (_, _, ErrorKind::Overloaded | ErrorKind::Timeout | ErrorKind::ProviderError)
            if r.attempts < TRIES
                && (refused.dropped
                    || refused.kind != ErrorKind::ProviderError
                    || called.status >= 500) =>
        {
            Next::Wait(now + RATE_LIMIT_WAIT * r.attempts, Some(failed_call()))
        }
        _ => {
            let mut r = failed(r, &refused.message, now);
            r.request_id = Some(called.request_id);
            r.latency_ms = Some(called.latency_ms);
            Next::Done(r)
        }
    }
}

async fn judge(
    state: &AppState,
    run: &Run,
    index: usize,
    scorer: &Scorer,
    item: &items::Item,
    reply: &str,
) -> (Score, Option<Decimal>) {
    let Scorer::Judge { model, rubric, .. } = scorer else {
        return (Score::none(index, scorer, "This scorer can't score."), None);
    };
    let mut body = scorers::judge_request(
        rubric,
        &last_user_text(&item.input),
        item.expected.as_ref(),
        reply,
    );
    if let Some(fields) = body.as_object_mut() {
        fields.insert("model".into(), Value::String(model.clone()));
    }
    let called = call(
        state,
        run,
        RequestId::new(),
        HeaderMap::new(),
        serde_json::to_vec(&body).unwrap_or_default(),
    )
    .await;
    if let Some(refused) = &called.refused {
        return (
            Score::none(
                index,
                scorer,
                &format!("The judge failed: {}", refused.message),
            ),
            called.cost,
        );
    }
    let score = reply_of(&called.body)
        .and_then(|r| scorers::judgement(&r.text))
        .map_or_else(
            || Score::none(index, scorer, "The judge's answer wasn't a score."),
            |(score, reason)| Score::of(index, scorer, score, reason),
        );
    (score, called.cost)
}

async fn execute(
    state: &AppState,
    run: &Run,
    candidate: &Candidate,
    scorers: &[Scorer],
    mut r: EvalResult,
    request_id: RequestId,
) -> Next {
    let now = state.clock.now();
    let item = match items::item(&state.pg, run.dataset_id, r.item_id).await {
        Ok(Some(item)) => item,
        Ok(None) => return Next::Done(failed(r, ITEM_REMOVED, now)),
        Err(e) => {
            tracing::warn!(error = %e, "an eval result couldn't read its item; trying again");
            return Next::Wait(now + RATE_LIMIT_WAIT, None);
        }
    };
    let input = match &item.input {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };
    let mut headers = HeaderMap::new();
    if let (Some(prompt), Some(version)) = (candidate.prompt_id, candidate.prompt_version) {
        let name = format!("{}@{version}", kaeso_core::id::PromptId::from_uuid(prompt));
        let vars = ascii_json(&item.variables);
        for (k, v) in [
            header("kaeso-prompt", &name),
            header("kaeso-prompt-variables", &vars),
        ]
        .into_iter()
        .flatten()
        {
            headers.insert(k, v);
        }
    }
    let body = crate::services::datasets::request_body(&input, &candidate.model);
    if let Err(e) = store::sending(&state.pg, &r, request_id.uuid()).await {
        tracing::warn!(error = %e, "an eval result couldn't note its request; sending anyway");
    }
    let called = call(state, run, request_id, headers, body).await;
    if let Some(refused) = &called.refused {
        return after_refusal(state, r, &called, refused);
    }
    let Some(reply) = reply_of(&called.body) else {
        let mut r = failed(r, NOT_JSON, state.clock.now());
        r.request_id = Some(called.request_id);
        return Next::Done(r);
    };
    let mut scores = Vec::with_capacity(scorers.len());
    let mut cost = called.cost;
    for (i, s) in scorers.iter().enumerate() {
        let score = match s {
            Scorer::Judge { .. } => {
                let (score, spent) = judge(state, run, i, s, &item, &reply.text).await;
                if let Some(spent) = spent {
                    cost = Some(cost.unwrap_or_default() + spent);
                }
                score
            }
            _ => scorers::score(i, s, &reply.text, item.expected.as_ref())
                .unwrap_or_else(|| Score::none(i, s, "This scorer can't score.")),
        };
        scores.push(score);
    }
    r.state = "done".into();
    r.request_id = Some(called.request_id);
    r.reply = Some(json!({
        "text": reply.text,
        "message": reply.message,
        "finish_reason": reply.finish_reason,
    }));
    r.scores = serde_json::to_value(&scores).unwrap_or_else(|_| json!([]));
    r.cost = cost;
    r.input_tokens = reply.input_tokens;
    r.output_tokens = reply.output_tokens;
    r.latency_ms = Some(called.latency_ms);
    r.error = None;
    r.finished_at = Some(state.clock.now());
    Next::Done(r)
}

/// What every call of a run needs.
struct Plan {
    run: Run,
    candidates: Vec<Candidate>,
    scorers: Vec<Scorer>,
}

/// How a result's call ended on this gateway.
enum Landed {
    Ran(Next),
    /// The run was cancelled during the call, which stopped it.
    Cancelled,
    /// The gateway is stopping and cut the call short; the result goes back for any gateway.
    Stopping,
}

/// Ends a run whose results have all ended; true when this call ended it.
async fn complete_if_done(state: &AppState, run: Uuid) -> Result<bool, kaeso_store::StoreError> {
    Ok(!store::has_open_results(&state.pg, run).await?
        && store::end(&state.pg, run, "completed", "", state.clock.now()).await?)
}

/// Sends one result's call, stopping it when its run is cancelled or the gateway stops, and
/// records how it ended. True when the worker may take the run's next result.
async fn send(
    state: &AppState,
    plan: &Plan,
    r: EvalResult,
) -> Result<bool, kaeso_store::StoreError> {
    let Some(candidate) = plan.candidates.iter().find(|c| c.id == r.candidate_id) else {
        store::give_back(&state.pg, &r).await?;
        return Ok(false);
    };
    let key = r.clone();
    // The pipeline ends its own calls at shutdown, as Kaeso restarting, and logs them so.
    let cut = state.in_flight.cut();
    let landed = {
        let flight = flights::board(state, plan.run.id, (r.item_id, r.candidate_id));
        tokio::select! {
            biased;
            () = flight.stop.cancelled() => Landed::Cancelled,
            next = execute(state, &plan.run, candidate, &plan.scorers, r, RequestId::new()) => {
                Landed::Ran(next)
            }
        }
    };
    // Only a reply counts from a call the shutdown cut short.
    let landed = match landed {
        Landed::Ran(Next::Done(r)) if cut.is_cancelled() && r.state != "done" => Landed::Stopping,
        Landed::Ran(Next::Wait(..) | Next::EndRun(..)) if cut.is_cancelled() => Landed::Stopping,
        other => other,
    };
    match landed {
        Landed::Ran(Next::Done(r)) => store::finish(&state.pg, &r).await?,
        Landed::Ran(Next::Wait(at, f)) => {
            store::release(
                &state.pg,
                &key,
                Some(at),
                f.as_ref().map(|f| f.request_id),
                f.as_ref().map(|f| f.error.as_str()),
            )
            .await?;
        }
        Landed::Ran(Next::EndRun(name, reason, f)) => {
            store::release(&state.pg, &key, None, Some(f.request_id), Some(&f.error)).await?;
            store::end(&state.pg, plan.run.id, name, &reason, state.clock.now()).await?;
            return Ok(false);
        }
        Landed::Cancelled => {
            store::release(&state.pg, &key, None, None, Some(CANCELLED_IN_FLIGHT)).await?;
            return Ok(false);
        }
        Landed::Stopping => {
            store::give_back(&state.pg, &key).await?;
            return Ok(false);
        }
    }
    Ok(!cut.is_cancelled())
}

/// Works through a run's results one after another, as long as the run has room for this slot,
/// so a slot never waits for the job's next step; ends the run when nothing is left.
async fn work(state: AppState, plan: Arc<Plan>, first: EvalResult, _working: flights::Working) {
    let mut next = Some(first);
    while let Some(r) = next.take() {
        let went_on = async {
            if !send(&state, &plan, r).await? || state.evals.closed() {
                return Ok(None);
            }
            let now = state.clock.now();
            let mut claimed = store::claim(&state.pg, plan.run.id, 1, now, now + LEASE).await?;
            if claimed.is_empty() {
                complete_if_done(&state, plan.run.id).await?;
            }
            Ok::<_, kaeso_store::StoreError>(claimed.pop())
        }
        .await;
        match went_on {
            Ok(r) => next = r,
            Err(e) => {
                tracing::warn!(error = %e, "an eval call couldn't be recorded; its lease hands it on");
            }
        }
    }
}

// A run started with a key calls models without the key signing in again, so each step reads
// the key: one disabled, archived, expired or no longer calling models ends its runs.
async fn key_may_call(
    state: &AppState,
    run: &Run,
    key: Uuid,
    now: OffsetDateTime,
) -> Result<bool, kaeso_store::StoreError> {
    let k = kaeso_store::pg::keys::get(&state.pg, run.project_id, key).await?;
    Ok(k.is_some_and(|k| {
        k.inference
            && k.archived_at.is_none()
            && k.disabled_at.is_none()
            && k.expires_at.is_none_or(|e| e > now)
    }))
}

/// One step of every open run: ends the cancelled ones, starts queued ones while their project
/// has room, starts a worker for each call a running run has room for, and ends the runs with
/// nothing left to do. The calls run on tasks of their own, so a slow provider never holds the
/// step, and a cancel reaches them in seconds.
pub async fn step(state: &AppState) -> Result<Ran, JobError> {
    let now = state.clock.now();
    if state.evals.closed() {
        return Ok(Ran::idle("shutting down"));
    }
    let runs = store::open(&state.pg, 200).await?;
    if runs.is_empty() {
        return Ok(Ran::idle("no open evals"));
    }
    let mut ended = 0;
    let mut running: HashMap<Uuid, i64> = HashMap::new();
    for r in runs.iter().filter(|r| r.state == "running") {
        *running.entry(r.project_id).or_default() += 1;
    }
    let mut live: Vec<Run> = Vec::new();
    for mut r in runs {
        if r.cancel_requested_at.is_some() {
            if store::end(&state.pg, r.id, "cancelled", "", now).await? {
                ended += 1;
            }
            state.evals.stop(r.id);
            continue;
        }
        if let Some(key) = r.started_by_key
            && !key_may_call(state, &r, key, now).await?
        {
            if store::end(&state.pg, r.id, "failed", KEY_REVOKED, now).await? {
                ended += 1;
            }
            state.evals.stop(r.id);
            continue;
        }
        if r.state == "queued" {
            let n = running.entry(r.project_id).or_default();
            if *n >= RUNNING_PER_PROJECT {
                continue;
            }
            store::start(&state.pg, r.id, now).await?;
            *n += 1;
            r.state = "running".into();
        }
        live.push(r);
    }
    let ids: Vec<Uuid> = live.iter().map(|r| r.id).collect();
    let candidates = store::candidates(&state.pg, &ids).await?;
    let mut started = 0;
    for run in live {
        let scorers: Vec<Scorer> = match serde_json::from_value(run.scorers.clone()) {
            Ok(scorers) => scorers,
            Err(e) => {
                tracing::warn!(error = %e, eval = %run.id, "a run has scorers this release doesn't know; a newer gateway goes on with it");
                continue;
            }
        };
        let claimed = store::claim(
            &state.pg,
            run.id,
            i64::from(run.concurrency),
            now,
            now + LEASE,
        )
        .await?;
        if claimed.is_empty() {
            if complete_if_done(state, run.id).await? {
                ended += 1;
            }
            continue;
        }
        let plan = Arc::new(Plan {
            candidates: candidates
                .iter()
                .filter(|c| c.run_id == run.id)
                .cloned()
                .collect(),
            scorers,
            run,
        });
        for r in claimed {
            started += 1;
            let working = flights::Working::new(state);
            state
                .in_flight
                .spawn(work(state.clone(), plan.clone(), r, working));
        }
    }
    Ok(Ran::of(
        format!("{started} calls started, {ended} runs ended"),
        started > 0 || ended > 0,
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn header_json_escapes_everything_outside_ascii() {
        assert_eq!(
            ascii_json(&json!({"name": "Zoë 😀"})),
            r#"{"name":"Zo\u00eb \ud83d\ude00"}"#
        );
        let back: Value = serde_json::from_str(&ascii_json(&json!({"name": "Zoë 😀"}))).unwrap();
        assert_eq!(back["name"], "Zoë 😀");
    }

    #[test]
    fn the_estimate_prices_input_output_and_judges_and_says_when_it_is_a_lower_bound() {
        let items = vec![(400, Some(100))];
        let priced = Priced {
            input: Some(Decimal::from(1)),
            output: Some(Decimal::from(2)),
            output_limit: Some(1000),
        };
        let e = estimate(&items, &[priced], &[]);
        assert_eq!(e.calls, 1);
        assert!(e.complete);
        assert!(
            e.cost > Decimal::ZERO && e.cost < Decimal::new(1, 3),
            "{}",
            e.cost
        );
        let unpriced = Priced {
            input: None,
            output: None,
            output_limit: None,
        };
        let judge = Priced {
            input: Some(Decimal::from(1)),
            output: Some(Decimal::from(1)),
            output_limit: None,
        };
        let e = estimate(&items, &[unpriced], &[judge]);
        assert_eq!(e.calls, 2);
        assert!(!e.complete);
        assert!(e.cost > Decimal::ZERO);
    }

    #[test]
    fn a_reply_reads_its_text_and_usage() {
        let r = reply_of(&json!({
            "choices": [{"message": {"role": "assistant", "content": "Tomorrow."}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 12, "completion_tokens": 3}
        }))
        .unwrap();
        assert_eq!(
            (r.text.as_str(), r.input_tokens, r.output_tokens),
            ("Tomorrow.", Some(12), Some(3))
        );
        assert!(reply_of(&json!({"error": "x"})).is_none());
        assert_eq!(
            last_user_text(
                &json!({"messages": [{"role": "user", "content": [{"type": "text", "text": "a"}, {"type": "text", "text": "b"}]}]})
            ),
            "a b"
        );
    }
}

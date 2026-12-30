use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use futures::future::join_all;
use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
use kaeso_core::catalogue::Entry;
use kaeso_core::catalogue::classify::{self, Answer};
use kaeso_core::catalogue::resolve::Alias;
use kaeso_core::catalogue::route::{self, ClassifyStep, Labels, Unclassified};
use kaeso_core::id::RequestId;
use kaeso_kpp::{DialectId, ErrorKind, Reply, Request, RequestKind};
use kaeso_store::pg::catalogue::ProjectModels;

use super::hooks::{Caller, Classified, Source};
use super::pipeline::{self, Classifying, Failure, Incoming, Stage};
use crate::services::catalogue as service;
use crate::services::cooldowns;
use crate::services::guardrails::rules::LogMasks;
use crate::state::AppState;
use crate::telemetry::Said;

// Bump when `Answer` changes shape: older entries are then never read and run out by themselves.
const CACHE_VERSION: &str = "v1";
const MAX_REPLY: usize = 1 << 20;

/// What a request's `classify` steps decided before its route chose a model.
#[derive(Default)]
pub(super) struct Pass {
    pub labels: Labels,
    pub classified: Vec<Classified>,
    /// The time the request waited for decision models: their providers' time, not Kaeso's.
    pub waited: Duration,
}

pub(super) struct Asking<'a> {
    pub state: &'a AppState,
    pub caller: &'a Caller,
    pub models: &'a ProjectModels,
    pub request_id: RequestId,
    /// The `kaeso-timeout` the app sent, in seconds, which a step's own timeout never exceeds.
    pub timeout: Option<u32>,
    /// The app sent `kaeso-log-content: off`, which holds for the decision requests too: they carry
    /// the app's text.
    pub content_off: bool,
    /// What the log masks in the request, whose text the decision requests carry.
    pub log_masks: LogMasks,
}

/// Asks the decision model of every `classify` step the request reaches, steps one after another
/// only where one is under another's label. A step that gives no label sends the request to
/// its `else`.
pub(super) async fn label(
    asking: &Asking<'_>,
    alias: &Alias,
    req: &Request,
    facts: route::Facts<'_>,
) -> Pass {
    let mut pass = Pass::default();
    for _ in 0..route::MAX_CLASSIFY_ON_PATH {
        let pending = alias.route.pending(&route::Facts {
            labels: &pass.labels,
            ..facts
        });
        if pending.is_empty() {
            break;
        }
        let began = Instant::now();
        let asked = join_all(
            pending
                .iter()
                .map(|(path, p)| one(asking, req, path, p.step)),
        )
        .await;
        pass.waited += began.elapsed();
        for ((path, _), (branch, classified)) in pending.into_iter().zip(asked) {
            pass.labels.insert(path, branch);
            pass.classified.push(classified);
        }
    }
    pass
}

async fn one(
    asking: &Asking<'_>,
    req: &Request,
    path: &str,
    step: &ClassifyStep,
) -> (Option<usize>, Classified) {
    let began = Instant::now();
    let entry = asking.models.catalogue.model(step.model);
    let mut classified = Classified {
        path: path.to_owned(),
        model: entry.map(|e| format!("{}/{}", e.provider, e.model_id)),
        label: route::ELSE_LABEL.to_owned(),
        unclassified: None,
        basis_points: None,
        cached: false,
        duration_ms: 0,
        request_id: None,
    };
    let decided = decide(asking, req, step, entry, &mut classified).await;
    classified.duration_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    let branch = match decided {
        Ok(answer) => {
            classified.basis_points = answer.basis_points.get(answer.option).copied().flatten();
            step.verdict(answer.option, answer.probability(answer.option))
        }
        Err(why) => Err(why),
    };
    let outcome = match branch {
        Ok(b) => {
            classified.label = step.label(Some(b)).to_owned();
            if classified.cached { "cached" } else { "label" }
        }
        Err(why) => {
            classified.unclassified = Some(why);
            why.as_str()
        }
    };
    metrics::counter!(crate::metrics::ROUTE_CLASSIFICATIONS, "outcome" => outcome).increment(1);
    if classified.request_id.is_some() {
        metrics::histogram!(crate::metrics::ROUTE_CLASSIFY_DURATION)
            .record(began.elapsed().as_secs_f64());
    }
    (branch.ok(), classified)
}

async fn decide(
    asking: &Asking<'_>,
    req: &Request,
    step: &ClassifyStep,
    entry: Option<&kaeso_core::catalogue::Entry>,
    classified: &mut Classified,
) -> Result<Answer, Unclassified> {
    let entry = entry.ok_or(Unclassified::Removed)?;
    let caller = asking.caller;
    if !asking
        .models
        .access(caller.key_id, caller.user_id, caller.service_account_id)
        .allows(entry.id)
    {
        return Err(Unclassified::Skipped);
    }
    let text = classify::excerpt(req, step).ok_or(Unclassified::NoText)?;
    let state = asking.state;
    let ttl = state.config.routes.classify_cache_ttl;
    let key = (!ttl.is_zero()).then(|| {
        state.valkey.key(&format!(
            "route-label:{CACHE_VERSION}:{}",
            classify::fingerprint(
                caller.project_id,
                [caller.key_id, caller.user_id, caller.service_account_id],
                step,
                &text
            )
        ))
    });
    if let Some(key) = &key
        && let Some(answer) = cached(state, key, step).await
    {
        classified.cached = true;
        return Ok(answer);
    }
    // Counting tokens answers in a moment and is never billed: it takes a label a request with
    // the same text was given, and never waits for a new one.
    if matches!(req, Request::CountTokens(_)) {
        return Err(Unclassified::TokenCount);
    }
    let provider = entry.provider.to_string();
    let at = cooldowns::Step {
        project: caller.project_id,
        provider: &provider,
        model: entry.id,
    };
    let free = || pipeline::is_free(state, &asking.models.providers, entry);
    if state
        .cooldowns
        .memory()
        .held(&at, state.clock.now(), free)
        .is_some()
    {
        return Err(Unclassified::Held);
    }
    let name = service::request_name(entry, &asking.models.catalogue);
    let id = RequestId::new();
    classified.request_id = Some(id.uuid());
    let answer = ask(asking, step, entry, &at, name, text, id).await?;
    if let Some(key) = &key {
        keep(state, key, &answer, ttl).await;
    }
    Ok(answer)
}

async fn ask(
    asking: &Asking<'_>,
    step: &ClassifyStep,
    entry: &Entry,
    at: &cooldowns::Step<'_>,
    name: String,
    text: String,
    id: RequestId,
) -> Result<Answer, Unclassified> {
    let state = asking.state;
    let request = Request::Decide(classify::question(step, &name, text));
    // The reply names each answer's question, which only the request it answers can tell.
    let mut ctx = EgressCtx::new(&request);
    let encoded = dispatch::encode_request(DialectId::OpenAiDecisions, &request, &mut ctx)
        .map_err(|e| {
            tracing::warn!(error = %Said(&e.message), "cannot write a classify step's decision request");
            Unclassified::Failed
        })?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    if asking.content_off {
        headers.insert(
            pipeline::LOG_CONTENT_HEADER,
            HeaderValue::from_static("off"),
        );
    }
    let incoming = Incoming {
        http1: false,
        ingress: DialectId::OpenAiDecisions,
        kind: RequestKind::Decide,
        headers,
        body: axum::body::Body::from(encoded.body),
        request_id: id,
        client_ip: None,
        caller: Some(asking.caller.clone()),
        source: Source::Route,
        stream_only: false,
        max_body: state.config.body_limits.decisions.as_usize(),
        alias: None,
        gemini: None,
        image: None,
        transcription: None,
        elevenlabs: None,
        video: None,
        generation: None,
        eval_run: None,
        classifying: Some(Classifying {
            model: entry.id,
            routed_for: asking.request_id,
            log_masks: asking.log_masks.clone(),
        }),
    };
    let refused: Arc<Mutex<Option<Failure>>> = Arc::new(Mutex::new(None));
    let noted = refused.clone();
    let call = pipeline::serve_with(state.clone(), incoming, move |f: &Failure| {
        if let Ok(mut slot) = noted.lock() {
            *slot = Some(f.clone());
        }
        f.err
            .status
            .and_then(|s| StatusCode::from_u16(s).ok())
            .unwrap_or(StatusCode::BAD_GATEWAY)
            .into_response()
    });
    let wait = Duration::from_millis(u64::from(step.timeout_ms)).min(
        asking
            .timeout
            .map_or(Duration::MAX, |s| Duration::from_secs(u64::from(s))),
    );
    let Ok(resp) = tokio::time::timeout(wait, call).await else {
        return Err(Unclassified::Timeout);
    };
    let failure = refused.lock().ok().and_then(|mut slot| slot.take());
    if let Some(f) = failure {
        let status = f.err.status.unwrap_or(500);
        let free = || pipeline::is_free(state, &asking.models.providers, entry);
        let _ = pipeline::hold(state, at, &f, status, free).await;
        return Err(unanswered(&f));
    }
    let status = resp.status().as_u16();
    let body = crate::http::body::read(resp.into_body(), MAX_REPLY)
        .await
        .map_err(|_| Unclassified::Failed)?;
    let reply = dispatch::decode_response(
        DialectId::OpenAiDecisions,
        status,
        &HeaderList::new(),
        &body,
        &ctx,
    )
    .map_err(|e| {
        tracing::warn!(error = %Said(&e.message), "cannot read a classify step's decision");
        Unclassified::Failed
    })?;
    match reply {
        Reply::Decide(r) => classify::answer(step, &r),
        _ => Err(Unclassified::Failed),
    }
}

fn unanswered(f: &Failure) -> Unclassified {
    match (&f.stage, &f.err.kind) {
        (Stage::Limits | Stage::PlanLimit, _) | (_, ErrorKind::RateLimited) => {
            Unclassified::Limited
        }
        _ => Unclassified::Failed,
    }
}

async fn cached(state: &AppState, key: &str, step: &ClassifyStep) -> Option<Answer> {
    let mut conn = state.valkey.conn();
    let read: Result<Option<String>, redis::RedisError> =
        redis::cmd("GET").arg(key).query_async(&mut conn).await;
    match read {
        Ok(value) => value
            .and_then(|v| serde_json::from_str::<Answer>(&v).ok())
            .filter(|a| a.option < step.branches.len()),
        Err(e) => {
            tracing::warn!(error = %e, "cannot read a route label from Valkey; asking the decision model");
            metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "route_label_get")
                .increment(1);
            None
        }
    }
}

async fn keep(state: &AppState, key: &str, answer: &Answer, ttl: Duration) {
    let Ok(value) = serde_json::to_string(answer) else {
        return;
    };
    let mut conn = state.valkey.conn();
    let written: Result<(), redis::RedisError> = redis::cmd("SET")
        .arg(key)
        .arg(value)
        .arg("PX")
        .arg(u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX))
        .query_async(&mut conn)
        .await;
    if let Err(e) = written {
        tracing::warn!(error = %e, "cannot keep a route label in Valkey");
        metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "route_label_set")
            .increment(1);
    }
}

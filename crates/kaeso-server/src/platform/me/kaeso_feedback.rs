use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_store::pg::{kaeso_feedback as store, users};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::auth::throttle::{self, FEEDBACK_PER_INSTANCE, FEEDBACK_PER_USER};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::services::kaeso_feedback::{self as service, Feedback, Reach, SendError};
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(
    description = "Whether feedback can be sent from this install now, and what the console needs to show exactly what goes out."
)]
pub struct FeedbackInfo {
    #[doc = "`ready`; `offline` when the last release check didn't reach the release server; `closed` while the release server takes no feedback (until `retry_at`); `off` when nothing is sent (`stopped_by` says why)."]
    #[schema(example = "ready")]
    pub state: &'static str,
    #[doc = "Why feedback is off: `config` (`feedback = false`), `admin` (the instance admins' switch), `update_checks` (release checks are off), `release_server` (the release list comes from GitHub) or `demo`; `null` when it is on."]
    #[schema(example = json!(null))]
    pub stopped_by: Option<&'static str>,
    #[doc = "The host the gateway forwards feedback to: the release server's."]
    #[schema(example = "update.kaeso.app")]
    pub destination: Option<String>,
    #[doc = "Until when the release server takes no feedback, while `state` is `closed`."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub retry_at: Option<OffsetDateTime>,
    #[doc = "`details.version` of a feedback: the Kaeso version this gateway runs."]
    #[schema(example = json!(env!("CARGO_PKG_VERSION")))]
    pub version: String,
    #[doc = "`details.deploy` of a feedback: how Kaeso runs."]
    #[schema(example = "compose")]
    pub deploy: &'static str,
    #[doc = "The account's email address, which the console offers as the reply address."]
    #[schema(example = "owner@example.com")]
    pub reply_to: Option<String>,
    #[doc = "The most characters a message may have."]
    #[schema(example = 2000)]
    pub max_message: usize,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A feedback the release server took.")]
pub struct FeedbackSent {
    #[doc = "The release server's reference for it, to quote in a later email."]
    #[schema(example = "fb_7k2m9q4x")]
    pub id: String,
    #[doc = "The host it went to."]
    #[schema(example = "update.kaeso.app")]
    pub destination: String,
}

#[utoipa::path(
    get,
    path = "/me/feedback",
    summary = "Whether feedback to Kaeso's maintainers can be sent from this install now.",
    tag = "me",
    responses((status = 200, body = FeedbackInfo))
)]
pub async fn get(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<FeedbackInfo>> {
    let session = ctx.session()?;
    let stopped = service::stopped_by(&state.config, store::enabled(&state.pg).await?);
    let reach = match stopped {
        Some(_) => None,
        None => Some(service::reach(
            &store::get(&state.pg).await?,
            &kaeso_store::pg::updates::settings(&state.pg).await?,
            ctx.now,
        )),
    };
    let email = users::get(&state.pg, session.user_id)
        .await?
        .and_then(|u| u.email);
    Ok(Json(FeedbackInfo {
        state: reach.map_or("off", Reach::as_str),
        stopped_by: stopped.map(service::StoppedBy::as_str),
        destination: service::endpoint(&state.config, service::FEEDBACK_PATH)
            .and_then(|u| u.host_str().map(str::to_owned)),
        retry_at: match reach {
            Some(Reach::Closed(until)) => Some(until),
            _ => None,
        },
        version: crate::services::updates::running().to_string(),
        deploy: service::deploy(&state),
        reply_to: email,
        max_message: service::MAX_MESSAGE,
    }))
}

async fn throttled(state: &AppState, ctx: &Ctx) -> ApiResult<()> {
    let user = ctx.session()?.user_id.to_string();
    throttle::hit(state, FEEDBACK_PER_USER, &user)
        .await
        .map_err(|r| {
            crate::platform::auth::refused(r, |wait| {
                format!(
                    "You sent a lot of feedback in the last hour; try again in {}.",
                    throttle::wait(wait)
                )
            })
        })?;
    if let Err(r) = throttle::hit(state, FEEDBACK_PER_INSTANCE, "instance").await {
        throttle::release(state, FEEDBACK_PER_USER, &user).await;
        return Err(crate::platform::auth::refused(r, |wait| {
            format!(
                "This install sent a lot of feedback today; try again in {}.",
                throttle::wait(wait)
            )
        }));
    }
    Ok(())
}

// Nothing the person did: a retry shouldn't cost them one of their sends.
async fn give_back(state: &AppState, ctx: &Ctx) {
    if let Ok(session) = ctx.session() {
        throttle::release(state, FEEDBACK_PER_USER, &session.user_id.to_string()).await;
    }
    throttle::release(state, FEEDBACK_PER_INSTANCE, "instance").await;
}

fn api_error(e: SendError) -> ApiError {
    match e {
        SendError::Off(_) => {
            ApiError::Conflict("Sending feedback is turned off on this install.".into())
        }
        SendError::Unreachable(host) => ApiError::Unavailable(format!(
            "{host} can't be reached right now; try again later."
        )),
        SendError::Closed(host, _) => ApiError::Unavailable(format!(
            "{host} isn't taking feedback right now; try again later."
        )),
        SendError::Limited(host, wait) => ApiError::RateLimited {
            message: format!(
                "{host} takes no more feedback from this install for now; try again in {}.",
                throttle::wait(wait)
            ),
            retry_after: Some(wait),
        },
        SendError::Blocked(host) => {
            ApiError::Unavailable(format!("{host} refuses feedback from this install."))
        }
        SendError::Refused(host, status, code) => {
            tracing::warn!(status, code = %code, "the release server refused a feedback");
            ApiError::Unavailable(format!("{host} refused the feedback; try again later."))
        }
        SendError::Proof(e) => {
            tracing::warn!(error = %e, "the feedback's proof of work failed");
            ApiError::Unavailable("The proof of work didn't finish in time; try again.".into())
        }
        SendError::Store(e) => e.into(),
        SendError::Crypto(e) => ApiError::internal(e),
    }
}

#[utoipa::path(
    post,
    path = "/me/feedback",
    summary = "Sends feedback to Kaeso's maintainers through the release server.",
    description = "The gateway checks every field, signs the feedback with this install's key and forwards exactly this body to the release server (update.kaeso.app by default); the browser never talks to it. Takes about a second for the release server's proof of work. At most 5 a person an hour and 30 an install a day. The instance audit log records that someone sent feedback and its kind, never the message.",
    tag = "me",
    request_body = Feedback,
    responses((status = 201, body = FeedbackSent))
)]
pub async fn send(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(feedback): Body<Feedback>,
) -> ApiResult<(StatusCode, Json<FeedbackSent>)> {
    ctx.session()?;
    feedback
        .check(
            &crate::services::updates::running().to_string(),
            service::deploy(&state),
        )
        .map_err(|e| ApiError::invalid(e.param, e.message))?;
    if service::stopped_by(&state.config, store::enabled(&state.pg).await?).is_some() {
        return Err(api_error(SendError::Off(service::StoppedBy::Admin)));
    }
    throttled(&state, &ctx).await?;
    let sent = match service::send(&state, &feedback).await {
        Ok(sent) => sent,
        Err(e) => {
            if !matches!(e, SendError::Limited(..)) {
                give_back(&state, &ctx).await;
            }
            return Err(api_error(e));
        }
    };
    ctx.audit(None, Action::InstanceFeedbackSent)
        .after(json!({
            "kind": feedback.kind,
            "reply_to": feedback.reply_to.is_some(),
            "details": feedback.details.is_some(),
        }))
        .write(&mut *state.pg.acquire().await?)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(FeedbackSent {
            id: sent.id,
            destination: sent.host,
        }),
    ))
}

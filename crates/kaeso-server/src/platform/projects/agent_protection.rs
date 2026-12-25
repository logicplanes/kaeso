use axum::Json;
use axum::extract::State;
use kaeso_core::agent_protection::{Action, InARow, Protection};
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_store::pg::agent_protection as store;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::platform::access::Ctx;
use crate::platform::audit::Action as Audit;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::params::Path;
use crate::platform::precondition::{IfMatch, etag};
use crate::services::agent_protection::forget;
use crate::state::AppState;

const ARCHIVED: &str = "The project is archived; its agent protection cannot change.";

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A rule that trips after a run of requests in a row.")]
pub struct InARowView {
    #[doc = "`off`, `alert` (tell those who manage the project's limits), `slow` (delay the\n\
        session's requests for 10 minutes) or `stop` (refuse them until someone resumes it)."]
    #[schema(example = "stop")]
    pub action: String,
    #[doc = "The requests in a row that trip it, 3 to 1000."]
    #[schema(example = 8)]
    pub after: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The rule for a burst of requests.")]
pub struct BurstView {
    #[doc = "`off`, `alert`, `slow` or `stop`."]
    #[schema(example = "slow")]
    pub action: String,
    #[doc = "The requests in one minute that trip it, 10 to 100000, when they are also\n\
        `factor` times the session's median busy minute of the half hour before."]
    #[schema(example = 60)]
    pub per_minute: u32,
    #[doc = "How many times the session's own median minute a burst is, 2 to 100."]
    #[schema(example = 5)]
    pub factor: u16,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A project's protection of its agent sessions. Every rule counts the \
    chat requests of each session a client names, such as Claude Code's \
    `x-claude-code-session-id`; all are off until someone turns them on."
)]
pub struct AgentProtectionView {
    #[doc = "The same tool calls with the same arguments got the same results, request after\n\
        request."]
    pub repeats: InARowView,
    #[doc = "The same error, request after request: one a retry can't fix, or the same\n\
        failed tool results."]
    pub errors: InARowView,
    #[doc = "Replies that add nothing, empty or the same as the one before, each within two\n\
        minutes of the request before."]
    pub stalls: InARowView,
    #[doc = "Far more requests in a minute than the session's own recent minutes."]
    pub bursts: BurstView,
    #[doc = "How many seconds a slowed session's requests wait, 1 to 60."]
    #[schema(example = 10)]
    pub slow_seconds: u16,
    #[doc = "Whether any rule is on."]
    pub on: bool,
    #[doc = "The settings Kaeso recommends, measured against long sessions of coding\n\
        agents."]
    pub recommended: AgentProtectionSettings,
    #[doc = "Last changed; `null` while it was never set."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
    #[doc = "Goes up with every change; send it as `If-Match: \"<revision>\"` to change\n\
        it only if nobody changed it since. 0 while it was never set."]
    pub revision: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A project's protection of its agent sessions, rule by rule.")]
pub struct AgentProtectionSettings {
    #[doc = "The same tool calls with the same results, request after request."]
    pub repeats: InARowView,
    #[doc = "The same error, request after request."]
    pub errors: InARowView,
    #[doc = "Replies that add nothing."]
    pub stalls: InARowView,
    #[doc = "A burst of requests."]
    pub bursts: BurstView,
    #[doc = "How many seconds a slowed session's requests wait, 1 to 60."]
    pub slow_seconds: u16,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A change to a rule that trips after a run of requests in a row.")]
pub struct InARowPatch {
    #[doc = "`off`, `alert`, `slow` or `stop`; unchanged if left out."]
    #[schema(example = "stop")]
    pub action: Option<String>,
    #[doc = "The requests in a row that trip it, 3 to 1000; unchanged if left out."]
    #[schema(example = 8)]
    pub after: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A change to the rule for a burst of requests.")]
pub struct BurstPatch {
    #[doc = "`off`, `alert`, `slow` or `stop`; unchanged if left out."]
    pub action: Option<String>,
    #[doc = "The requests in one minute that trip it, 10 to 100000; unchanged if left out."]
    pub per_minute: Option<u32>,
    #[doc = "How many times the session's own median minute a burst is, 2 to 100; unchanged if\n\
        left out."]
    pub factor: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "A change to a project's protection of its agent sessions: only what it \
    names changes."
)]
pub struct AgentProtectionPatch {
    #[doc = "The same tool calls with the same results, request after request."]
    pub repeats: Option<InARowPatch>,
    #[doc = "The same error, request after request."]
    pub errors: Option<InARowPatch>,
    #[doc = "Replies that add nothing."]
    pub stalls: Option<InARowPatch>,
    #[doc = "A burst of requests."]
    pub bursts: Option<BurstPatch>,
    #[doc = "How many seconds a slowed session's requests wait, 1 to 60."]
    pub slow_seconds: Option<u16>,
    #[doc = "`true` sets every rule to the recommended settings first; the other fields then\n\
        change those."]
    #[serde(default)]
    pub recommended: bool,
}

impl AgentProtectionPatch {
    fn applied(&self, old: &Protection) -> ApiResult<Protection> {
        let mut p = if self.recommended {
            Protection::RECOMMENDED
        } else {
            *old
        };
        let in_a_row = |rule: &mut InARow, patch: &Option<InARowPatch>, field: &'static str| {
            if let Some(patch) = patch {
                if let Some(a) = &patch.action {
                    rule.action = action_of(field, a)?;
                }
                if let Some(after) = patch.after {
                    rule.after = after;
                }
            }
            Ok::<_, ApiError>(())
        };
        in_a_row(&mut p.repeats, &self.repeats, "repeats.action")?;
        in_a_row(&mut p.errors, &self.errors, "errors.action")?;
        in_a_row(&mut p.stalls, &self.stalls, "stalls.action")?;
        if let Some(b) = &self.bursts {
            if let Some(a) = &b.action {
                p.bursts.action = action_of("bursts.action", a)?;
            }
            if let Some(n) = b.per_minute {
                p.bursts.per_minute = n;
            }
            if let Some(f) = b.factor {
                p.bursts.factor = f;
            }
        }
        if let Some(s) = self.slow_seconds {
            p.slow_seconds = s;
        }
        match p.problem() {
            Some((field, message)) => Err(ApiError::invalid(field, message)),
            None => Ok(p),
        }
    }
}

fn action_of(field: &'static str, s: &str) -> ApiResult<Action> {
    Action::parse(s)
        .ok_or_else(|| ApiError::invalid(field, "Use `off`, `alert`, `slow` or `stop`."))
}

impl AgentProtectionSettings {
    fn of(p: &Protection) -> AgentProtectionSettings {
        let rule = |r: InARow| InARowView {
            action: r.action.as_str().to_owned(),
            after: r.after,
        };
        AgentProtectionSettings {
            repeats: rule(p.repeats),
            errors: rule(p.errors),
            stalls: rule(p.stalls),
            bursts: BurstView {
                action: p.bursts.action.as_str().to_owned(),
                per_minute: p.bursts.per_minute,
                factor: p.bursts.factor,
            },
            slow_seconds: p.slow_seconds,
        }
    }
}

fn view(p: &Protection, row: Option<&store::Row>) -> AgentProtectionView {
    let u = AgentProtectionSettings::of(p);
    AgentProtectionView {
        repeats: u.repeats,
        errors: u.errors,
        stalls: u.stalls,
        bursts: u.bursts,
        slow_seconds: u.slow_seconds,
        on: p.is_on(),
        recommended: AgentProtectionSettings::of(&Protection::RECOMMENDED),
        updated_at: row.map(|r| r.updated_at),
        revision: row.map_or(0, |r| r.revision),
    }
}

fn read(row: Option<&store::Row>) -> Protection {
    row.and_then(|r| serde_json::from_value(r.settings.clone()).ok())
        .unwrap_or_default()
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/agent-protection",
    summary = "The project's protection of its agent sessions against loops, repeated errors,\n\
    stalls and bursts.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = AgentProtectionView, headers(("ETag" = String, description = "The settings' revision as an entity tag."))))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<(
    [(axum::http::HeaderName, axum::http::HeaderValue); 1],
    Json<AgentProtectionView>,
)> {
    let project = ctx.project()?.project.id;
    let row = store::get(&state.pg, ctx.org()?.org.id, project).await?;
    let v = view(&read(row.as_ref()), row.as_ref());
    Ok((etag(v.revision), Json(v)))
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/agent-protection",
    summary = "Changes the project's protection of its agent sessions.",
    description = "Each rule alerts those who manage the project's limits, slows the session down\n\
    or stops it, once per run of requests that trips it; a stopped session is refused until\n\
    someone resumes it.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    request_body = AgentProtectionPatch,
    responses((status = 200, body = AgentProtectionView, headers(("ETag" = String, description = "The settings' new revision as an entity tag."))))
)]
pub async fn patch(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    if_match: IfMatch,
    Body(req): Body<AgentProtectionPatch>,
) -> ApiResult<(
    [(axum::http::HeaderName, axum::http::HeaderValue); 1],
    Json<AgentProtectionView>,
)> {
    let project = crate::platform::projects::ensure_active(&ctx, ARCHIVED)?;
    let org = ctx.org()?.org.id;
    let mut tx = state.pg.begin().await?;
    let before = store::get(&mut *tx, org, project).await?;
    let old = read(before.as_ref());
    let p = req.applied(&old)?;
    if_match.check(
        before.as_ref().map_or(0, |r| r.revision),
        "agent protection",
    )?;
    let settings = match &before {
        Some(row) => kaeso_core::stored::keeping(&row.settings, &p),
        None => serde_json::to_value(p),
    }
    .map_err(|e| ApiError::internal(e.to_string()))?;
    let row = store::put(
        &mut *tx,
        (org, project),
        &settings,
        // 0 for none yet: another that creates it meanwhile makes this one stale.
        Some(before.as_ref().map_or(0, |r| r.revision)),
    )
    .await?
    .ok_or_else(|| {
        ApiError::Stale(
            "This agent protection was changed since you loaded it; reload it and try again."
                .to_owned(),
        )
    })?;
    if old != p {
        ctx.audit(Some(OrgId::from_uuid(org)), Audit::AgentProtectionUpdate)
            .target("project", ProjectId::from_uuid(project))
            .before(serde_json::to_value(AgentProtectionSettings::of(&old)).unwrap_or_default())
            .after(serde_json::to_value(AgentProtectionSettings::of(&p)).unwrap_or_default())
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    forget(&state, project).await;
    let v = view(&p, Some(&row));
    Ok((etag(v.revision), Json(v)))
}

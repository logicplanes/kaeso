use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::decimal_input::LimitAmount;
use kaeso_core::id::{GroupId, LimitId, OrgId, ProjectId};
use kaeso_core::limits::{self, Kind, Limit, NamedModel, Period, Scope, Subject};
use kaeso_core::rights::{ProjectRight, effective_project_rights};
use kaeso_store::pg::limits as store;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::pagination::List;
use crate::platform::params::{Path, Query};
use crate::platform::precondition::{IfMatch, etag};
use crate::platform::projects::limits::{
    LimitPreview, amount_text, figure, instance_zone, kind_of, known_providers, parse_id,
    period_of, preview_of, short, taken, twin, who, window_of,
};
use crate::services::exchange_rates::{self as rates, Money};
use crate::services::limits as engine;
use crate::state::AppState;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "An organization's limit, which counts across its projects, with its use\n\
    in the current period."
)]
pub struct OrgLimitView {
    #[doc = "Id."]
    pub id: LimitId,
    #[doc = "The group whose members it counts; `null` for one that counts the organization."]
    pub group: Option<GroupId>,
    #[doc = "For a group's limit: whether each member counts on their own (`true`) or the\n\
        group together."]
    pub each_member: bool,
    #[doc = "`request_rate`, `token_rate`, `tool_call_rate`, `token_budget`, `spend_budget` or\n\
        `request_budget`; for `period` `session` also `tool_call_budget` and `duration`."]
    pub kind: &'static str,
    #[doc = "The providers' models whose requests it counts, as `provider/model`: the model a\n\
        catalogue entry calls, whatever each project names it."]
    #[schema(example = json!(["anthropic/claude-opus-5-5"]))]
    pub models: Vec<String>,
    #[doc = "The providers whose requests it counts, by id: built-in providers and the\n\
        organization's custom providers. A request counts when its model is in `models` or the\n\
        provider that serves it is in `providers`; with both empty, every request counts."]
    #[schema(example = json!(["anthropic"]))]
    pub providers: Vec<String>,
    #[doc = "The projects it counts; `[]` counts every project, also those added later."]
    pub projects: Vec<ProjectId>,
    #[doc = "`minute` (rates), `hour`, `day`, `week`, `month`, `total` or `session` (budgets; each\n\
        agent session counts on its own)."]
    pub period: &'static str,
    #[doc = "Counts the last this many hours (`period` `hour`) or days (`day`) instead of the\n\
        calendar window; `null` for a calendar window."]
    pub rolling: Option<u16>,
    #[doc = "The hour (0–23) a daily, weekly or monthly window starts at, in the organization's\n\
        time zone."]
    pub reset_hour: u8,
    #[doc = "The day a weekly window starts on, `monday` to `sunday`."]
    #[schema(example = "monday")]
    pub week_starts_on: &'static str,
    #[doc = "The day of the month (1–28) a monthly window starts on."]
    pub reset_day: u8,
    #[doc = "Which tokens a token limit counts: `all`, `input`, `output` or `cached` (read from\n\
        and written to the provider's cache); `all` for other kinds."]
    pub measure: &'static str,
    #[doc = "When the current window began, a rolling window's first hour included; `null` for\n\
        rates and `total`."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub window_start: Option<OffsetDateTime>,
    #[doc = "Requests, tool calls, tokens, or for a spend budget an amount in `currency`\n\
        (a decimal string)."]
    #[schema(value_type = String, example = "200")]
    pub amount: String,
    #[doc = "The currency of a spend budget's `amount` and `used`, the organization's;\n\
        `null` for counts. Kaeso checks it in USD at the latest ECB rate."]
    #[schema(example = "EUR")]
    pub currency: Option<String>,
    #[doc = "Hard budgets refuse requests once used up; soft budgets only alert."]
    pub hard: bool,
    #[doc = "Alert thresholds in percent."]
    pub alert_thresholds: Vec<u8>,
    #[doc = "Used in the current period across the projects it counts (same unit as\n\
        `amount`), when known; `null` for `session`, which each session counts on its own."]
    #[schema(value_type = Option<String>)]
    pub used: Option<String>,
    #[doc = "The part of `used` that sources reported (same unit), as of the last daily\n\
        usage Kaeso wrote; Kaeso counts these requests but can't refuse them. `null` for rates."]
    #[schema(value_type = Option<String>)]
    pub observed: Option<String>,
    #[doc = "When the current window ends; `null` for rates, `total` and rolling windows."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub resets_at: Option<OffsetDateTime>,
    #[doc = "A description, e.g. \"monthly spend budget of 200 EUR\"."]
    pub description: String,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last changed."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[doc = "Goes up with every change. Send it as `If-Match: \"<revision>\"` to change\n\
        or remove the limit only if nobody changed it since."]
    #[schema(example = 1)]
    pub revision: i64,
}

pub(crate) async fn view(
    state: &AppState,
    row: &store::LimitRow,
    now: OffsetDateTime,
) -> ApiResult<OrgLimitView> {
    let l = row.limit()?;
    let group = match l.subject {
        Subject::Org(_) => None,
        Subject::Group(g) => Some(g),
        _ => return Err(ApiError::internal("not an organization's limit")),
    };
    let money = Money::of(state, l.currency());
    // Each member of a group counts on their own, so there is no one figure for the limit.
    let units = if l.each {
        None
    } else {
        engine::current(state, Uuid::nil(), &l, now).await
    };
    // Sources report no session Kaeso could count in, and each session's use is its own.
    let observed = if l.kind.is_rate() || l.period == Period::Session || l.each {
        None
    } else {
        let part = match group {
            Some(_) => store::used_of_group(&state.pg, &l, l.since(now), true).await,
            None => store::used_of_org(&state.pg, row.org_id, &l, l.since(now), true).await,
        };
        match part {
            Ok(part) => {
                let part = engine::units_used(&l, &part);
                Some(units.map_or(part, |u| part.min(u)))
            }
            Err(e) => {
                tracing::warn!(error = %e, limit = %l.id, "cannot read a limit's observed part");
                None
            }
        }
    };
    Ok(OrgLimitView {
        id: LimitId::from_uuid(l.id),
        group: group.map(GroupId::from_uuid),
        each_member: l.each,
        kind: l.kind.as_str(),
        models: l.scope.named.iter().map(ToString::to_string).collect(),
        providers: l.scope.providers.clone(),
        projects: l
            .projects
            .iter()
            .copied()
            .map(ProjectId::from_uuid)
            .collect(),
        period: l.period.as_str(),
        rolling: l.rolling,
        reset_hour: l.resets.hour,
        week_starts_on: l.resets.weekday.as_str(),
        reset_day: l.resets.day,
        measure: l.measure.as_str(),
        window_start: l.start(now),
        amount: amount_text(&l),
        currency: l.currency.clone(),
        hard: l.hard,
        alert_thresholds: l.thresholds.clone(),
        used: units.map(|u| figure(&money, &l, u)),
        observed: observed.map(|u| figure(&money, &l, u)),
        resets_at: if l.period == Period::Minute {
            None
        } else {
            l.resets_at(now)
        },
        description: l.describe(),
        created_at: row.created_at,
        updated_at: row.updated_at,
        revision: row.revision,
    })
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "An organization's limit to set.")]
pub struct OrgLimitCreate {
    #[doc = "One of the organization's groups: the limit counts its members' requests, in the\n\
        projects it counts. Leave out to count the organization."]
    pub group: Option<GroupId>,
    #[doc = "With `group`: each member counts on their own against `amount` (`true`), or the\n\
        group together (`false`, default)."]
    pub each_member: Option<bool>,
    #[doc = "What it counts: `request_rate`, `token_rate`, `tool_call_rate` (tool calls\n\
        through the projects' MCP portals, for every tool), `token_budget`, `spend_budget`,\n\
        `request_budget` (requests over a window), and for `period` `session` only\n\
        `tool_call_budget` (tool calls the models make in their replies) and `duration` (minutes\n\
        from a session's first request)."]
    #[schema(example = "spend_budget")]
    pub kind: String,
    #[doc = "Providers' models whose requests it counts, as `provider/model`, such as\n\
        `anthropic/claude-opus-5-5`."]
    pub models: Option<Vec<String>>,
    #[doc = "Providers whose requests it counts, by id. Without `models` and `providers` it\n\
        counts every request; at most 100 models and providers together."]
    #[schema(example = json!(["anthropic"]))]
    pub providers: Option<Vec<String>>,
    #[doc = "The projects it counts; leave out or `[]` for every project, also those added\n\
        later."]
    pub projects: Option<Vec<ProjectId>>,
    #[doc = "`minute` for rates; `hour`, `day`, `week`, `month`, `total` or `session` for budgets.\n\
        `session` counts each agent session on its own: the chat requests a client names a\n\
        session for, such as Claude Code's `x-claude-code-session-id`, by the key and member\n\
        that sent them."]
    #[schema(example = "month")]
    pub period: String,
    #[doc = "Count the last this many hours (`period` `hour`, up to 720) or days (`day`, up to\n\
        90) instead of the calendar window."]
    pub rolling: Option<u16>,
    #[doc = "The hour (0–23) a daily, weekly or monthly window starts at, in the organization's\n\
        time zone; default 0."]
    pub reset_hour: Option<u8>,
    #[doc = "The day a weekly window starts on, `monday` (default) to `sunday`."]
    #[schema(example = "monday")]
    pub week_starts_on: Option<String>,
    #[doc = "The day of the month (1–28) a monthly window starts on; default 1."]
    pub reset_day: Option<u8>,
    #[doc = "For token limits, which tokens count: `all` (default), `input`, `output` or `cached`."]
    pub measure: Option<String>,
    #[doc = "Requests, tool calls, tokens, or for a spend budget an amount in the\n\
        organization's `currency`; at most 10^12, and a spend budget worth at most\n\
        1,000,000,000 USD."]
    #[schema(value_type = LimitAmount, example = "200")]
    #[serde(deserialize_with = "kaeso_core::limits::amount")]
    pub amount: Option<Decimal>,
    #[doc = "Hard (default) or soft; rates are always hard."]
    pub hard: Option<bool>,
    #[doc = "Budget alert thresholds in percent; default 50, 80 and 100. Rate limits\n\
        have no alerts; leave `alert_thresholds` out."]
    pub alert_thresholds: Option<Vec<u8>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Changes to an organization's limit.")]
pub struct OrgLimitUpdate {
    #[doc = "A new amount, within the range the kind allows."]
    #[schema(value_type = Option<LimitAmount>)]
    #[serde(default, deserialize_with = "kaeso_core::limits::amount")]
    pub amount: Option<Decimal>,
    #[doc = "Hard or soft (budgets)."]
    pub hard: Option<bool>,
    #[doc = "New budget alert thresholds; rates have none."]
    pub alert_thresholds: Option<Vec<u8>>,
    #[doc = "New models of the scope, as `provider/model`; `[]` names none."]
    pub models: Option<Vec<String>>,
    #[doc = "New providers of the scope; `[]` names none. A budget whose scope changes counts\n\
        again what its new scope used in the current period."]
    pub providers: Option<Vec<String>>,
    #[doc = "New projects it counts; `[]` counts every project."]
    pub projects: Option<Vec<ProjectId>>,
}

fn named_models(models: &[String]) -> ApiResult<Vec<NamedModel>> {
    models
        .iter()
        .map(|m| {
            NamedModel::parse(m).ok_or_else(|| {
                ApiError::invalid(
                    "models",
                    format!(
                        "`{}` is not a model as `provider/model`, such as `openai/gpt-5.4`.",
                        short(m)
                    ),
                )
            })
        })
        .collect()
}

async fn scope_of(
    state: &AppState,
    org: Uuid,
    models: &[String],
    providers: &[String],
) -> ApiResult<Scope> {
    if models.len() + providers.len() > limits::MAX_SCOPE {
        return Err(ApiError::invalid(
            if models.is_empty() {
                "providers"
            } else {
                "models"
            },
            "A limit names at most 100 models and providers.",
        ));
    }
    let named = named_models(models)?;
    let of_models: Vec<String> = named.iter().map(|n| n.provider.clone()).collect();
    known_providers(state, org, &of_models)
        .await
        .map_err(|e| match e {
            ApiError::InvalidRequest { message, .. } => ApiError::invalid("models", message),
            other => other,
        })?;
    let providers = known_providers(state, org, providers).await?;
    Ok(Scope::new(Vec::new(), providers).with_named(named))
}

// The projects a limit counts: new ones must be active; ones it already counts may have been
// archived since, so an edit that keeps them still saves.
async fn projects_of(
    state: &AppState,
    org: Uuid,
    ids: &[ProjectId],
    kept: &[Uuid],
) -> ApiResult<Vec<Uuid>> {
    let mut ids: Vec<Uuid> = ids.iter().map(|p| p.uuid()).collect();
    ids.sort_unstable();
    ids.dedup();
    let added: Vec<Uuid> = ids
        .iter()
        .copied()
        .filter(|id| !kept.contains(id))
        .collect();
    if added.is_empty() {
        return Ok(ids);
    }
    let fetch = i64::try_from(added.len()).unwrap_or(i64::MAX);
    let found =
        kaeso_store::pg::projects::list(&state.pg, org, None, Some(&added), false, None, fetch)
            .await?;
    if let Some(missing) = added.iter().find(|id| !found.iter().any(|p| p.id == **id)) {
        return Err(ApiError::invalid(
            "projects",
            format!(
                "No active project `{}` in this organization.",
                ProjectId::from_uuid(*missing)
            ),
        ));
    }
    Ok(ids)
}

async fn limit_from(
    state: &AppState,
    org: &kaeso_store::pg::orgs::Org,
    req: &OrgLimitCreate,
) -> ApiResult<Limit> {
    let kind = kind_of(&req.kind)?;
    let period = period_of(&req.period)?;
    let (rolling, resets, measure) = window_of(
        req.rolling,
        req.reset_hour,
        req.week_starts_on.as_deref(),
        req.reset_day,
        req.measure.as_deref(),
    )?;
    let amount = req
        .amount
        .ok_or_else(|| ApiError::invalid("amount", "An amount is required."))?;
    let scope = scope_of(
        state,
        org.id,
        req.models.as_deref().unwrap_or_default(),
        req.providers.as_deref().unwrap_or_default(),
    )
    .await?;
    let subject = match &req.group {
        Some(group) => {
            kaeso_store::pg::groups::get(&state.pg, org.id, group.uuid())
                .await?
                .ok_or_else(|| {
                    ApiError::invalid("group", format!("No group `{group}` in this organization."))
                })?;
            Subject::Group(group.uuid())
        }
        None if req.each_member == Some(true) => {
            return Err(ApiError::invalid(
                "each_member",
                "`each_member` takes a `group`; a member's own limit goes on a project.",
            ));
        }
        None => Subject::Org(org.id),
    };
    let l = Limit {
        id: Uuid::now_v7(),
        subject,
        kind,
        scope,
        period,
        rolling,
        resets,
        measure,
        zone: None,
        zone_changed: None,
        amount,
        currency: (kind == Kind::SpendBudget).then(|| org.currency.clone()),
        hard: kind.is_rate() || req.hard.unwrap_or(true),
        thresholds: req
            .alert_thresholds
            .clone()
            .unwrap_or_else(|| kind.default_thresholds_in(period)),
        projects: projects_of(
            state,
            org.id,
            req.projects.as_deref().unwrap_or_default(),
            &[],
        )
        .await?,
        session: None,
        each: req.each_member.unwrap_or(false),
        bound: None,
        bound_org: None,
    };
    limits::validate(&l, &rates::book(state)).map_err(|e| ApiError::invalid(e.field, e.message))?;
    Ok(l)
}

async fn org_limits(db: &mut sqlx::PgConnection, org: Uuid) -> ApiResult<Vec<Limit>> {
    store::list_of_org(&mut *db, org)
        .await?
        .iter()
        .map(|r| r.limit().map_err(ApiError::from))
        .collect()
}

// Whether `outer`, an organization's limit, counts every project `inner` does.
fn spans(outer: &Limit, inner: &Limit) -> bool {
    outer.projects.is_empty()
        || (!inner.projects.is_empty() && inner.projects.iter().all(|p| outer.projects.contains(p)))
}

// A group's limit stays within the organization's limits that count its projects, as a project's
// stays within them: its members' use is part of the organization's.
fn check_within_org(state: &AppState, l: &Limit, all: &[Limit]) -> ApiResult<()> {
    if !matches!(l.subject, Subject::Group(_)) {
        return Ok(());
    }
    let book = rates::book(state);
    match all.iter().find(|o| {
        o.id != l.id
            && matches!(o.subject, Subject::Org(_))
            && spans(o, l)
            && limits::exceeds(l, o, &book)
    }) {
        Some(o) => Err(ApiError::Conflict(format!(
            "The organization's limit allows less ({}); keep this one within it.",
            amount_text(o)
        ))),
        None => Ok(()),
    }
}

// Every limit in a project the organization's limit counts stays within it, and every limit of a
// group it spans: one that allows more of what it counts must be lowered first.
async fn check_children(
    state: &AppState,
    db: &mut sqlx::PgConnection,
    org: Uuid,
    l: &Limit,
) -> ApiResult<()> {
    let book = rates::book(state);
    let mut over = Vec::new();
    let mut groups_over = Vec::new();
    for row in store::list_org(&mut *db, org).await? {
        let Some(project) = row.project_id else {
            if matches!(l.subject, Subject::Org(_)) && row.level == "group" {
                let child = row.limit()?;
                if spans(l, &child) && limits::exceeds(&child, l, &book) {
                    groups_over.push(format!("{} ({})", who(child.subject), amount_text(&child)));
                }
            }
            continue;
        };
        let child = row.limit()?;
        if l.counts(project, None, None) && limits::exceeds(&child, l, &book) {
            over.push((project, child));
        }
    }
    if over.is_empty() && groups_over.is_empty() {
        return Ok(());
    }
    let mut ids: Vec<Uuid> = over.iter().map(|(p, _)| *p).collect();
    ids.sort_unstable();
    ids.dedup();
    let fetch = i64::try_from(ids.len()).unwrap_or(i64::MAX);
    // An archived project's limits apply to no request and can't change until it is restored, so
    // they don't hold the organization's limit back.
    let names: HashMap<Uuid, String> =
        kaeso_store::pg::projects::list(&mut *db, org, None, Some(&ids), false, None, fetch)
            .await?
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect();
    over.retain(|(project, _)| names.contains_key(project));
    if over.is_empty() && groups_over.is_empty() {
        return Ok(());
    }
    let listed: Vec<String> = over
        .iter()
        .map(|(project, child)| {
            let place = names.get(project).map_or("a project", String::as_str);
            format!("{} in {place} ({})", who(child.subject), amount_text(child))
        })
        .chain(groups_over)
        .collect();
    Err(ApiError::Conflict(format!(
        "First lower the limits that allow more than this one: {}.",
        listed.join(", ")
    )))
}

fn scope_json(l: &Limit) -> serde_json::Value {
    serde_json::json!({
        "models": l.scope.named.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "providers": l.scope.providers,
        "projects": l.projects.iter().map(|p| ProjectId::from_uuid(*p).to_string()).collect::<Vec<_>>(),
    })
}

type Tagged = [(axum::http::HeaderName, axum::http::HeaderValue); 1];

#[utoipa::path(
    post,
    path = "/orgs/{org}/limits",
    summary = "Sets a limit on the organization, across all of its projects or chosen ones.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = OrgLimitCreate,
    responses((status = 201, body = OrgLimitView, headers(("ETag" = String, description = "The limit's revision as an entity tag."))))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<OrgLimitCreate>,
) -> ApiResult<(StatusCode, Tagged, Json<OrgLimitView>)> {
    let org = ctx.org()?.org.clone();
    let l = limit_from(&state, &org, &req).await?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, org.id).await?;
    let all = org_limits(&mut tx, org.id).await?;
    check_children(&state, &mut tx, org.id, &l).await?;
    check_within_org(&state, &l, &all)?;
    if twin(&l, &all) || !store::insert(&mut tx, org.id, None, &l).await? {
        return Err(taken());
    }
    let row = store::get_of_org(&mut *tx, org.id, l.id)
        .await?
        .ok_or_else(|| ApiError::internal("new limit vanished"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::LimitCreate)
        .target("limit", LimitId::from_uuid(l.id))
        .after(serde_json::json!({ "subject": OrgId::from_uuid(org.id).to_string(), "description": l.describe(), "hard": l.hard, "scope": scope_json(&l) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    engine::forget_org(&state, org.id).await;
    Ok((
        StatusCode::CREATED,
        etag(row.revision),
        Json(view(&state, &row, ctx.now).await?),
    ))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OrgLimitFilter {
    #[doc = "Only limits that name this provider or one of its models."]
    pub provider: Option<String>,
    #[doc = "Only limits that name this model, as `provider/model`."]
    pub model: Option<String>,
    #[doc = "Only limits that count this project."]
    pub project: Option<ProjectId>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/limits",
    summary = "The organization's limits with their current use.",
    tag = "orgs",
    params(("org" = OrgId, Path), OrgLimitFilter),
    responses((status = 200, body = List<OrgLimitView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Query(f): Query<OrgLimitFilter>,
) -> ApiResult<Json<List<OrgLimitView>>> {
    let org = ctx.org()?.org.id;
    let mut out = Vec::new();
    for row in store::list_of_org(&state.pg, org).await? {
        let l = row.limit()?;
        let keep = f.provider.as_deref().is_none_or(|p| {
            l.scope.names_provider(p) || l.scope.named.iter().any(|n| n.provider == p)
        }) && f
            .model
            .as_deref()
            .is_none_or(|m| l.scope.named.iter().any(|n| n.to_string() == m))
            && f.project
                .is_none_or(|p| l.projects.is_empty() || l.projects.contains(&p.uuid()));
        if keep {
            out.push(view(&state, &row, ctx.now).await?);
        }
    }
    Ok(Json(List::complete(out)))
}

async fn row(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<store::LimitRow> {
    store::get_of_org(&state.pg, ctx.org()?.org.id, parse_id(id)?)
        .await?
        .ok_or_else(|| ApiError::not_found("limit"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/limits/{limit}",
    summary = "One of the organization's limits with its current use.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("limit" = LimitId, Path)),
    responses((status = 200, body = OrgLimitView, headers(("ETag" = String, description = "The limit's revision as an entity tag."))))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<(Tagged, Json<OrgLimitView>)> {
    let r = row(&state, &ctx, &id).await?;
    Ok((etag(r.revision), Json(view(&state, &r, ctx.now).await?)))
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/limits/{limit}",
    summary = "Changes an organization's limit: its amount, hardness, alert thresholds, scope or\n\
    projects.",
    description = "With `If-Match`, only while the limit is still at that revision; a\n\
    newer one answers 412.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("limit" = LimitId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    request_body = OrgLimitUpdate,
    responses((status = 200, body = OrgLimitView, headers(("ETag" = String, description = "The limit's new revision as an entity tag."))))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
    if_match: IfMatch,
    Body(req): Body<OrgLimitUpdate>,
) -> ApiResult<(Tagged, Json<OrgLimitView>)> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, org).await?;
    let r = store::get_of_org(&mut *tx, org, id)
        .await?
        .ok_or_else(|| ApiError::not_found("limit"))?;
    if_match.check(r.revision, "limit")?;
    let before = r.limit()?;
    let mut l = before.clone();
    if let Some(a) = req.amount {
        l.amount = a;
    }
    if let Some(h) = req.hard {
        l.hard = l.kind.is_rate() || h;
    }
    if let Some(t) = req.alert_thresholds {
        l.thresholds = t;
    }
    if req.models.is_some() || req.providers.is_some() {
        let models = req
            .models
            .clone()
            .unwrap_or_else(|| before.scope.named.iter().map(ToString::to_string).collect());
        let providers = req
            .providers
            .clone()
            .unwrap_or_else(|| before.scope.providers.clone());
        l.scope = scope_of(&state, org, &models, &providers).await?;
    }
    if let Some(projects) = &req.projects {
        l.projects = projects_of(&state, org, projects, &before.projects).await?;
    }
    limits::validate(&l, &rates::book(&state))
        .map_err(|e| ApiError::invalid(e.field, e.message))?;
    let all = org_limits(&mut tx, org).await?;
    check_children(&state, &mut tx, org, &l).await?;
    check_within_org(&state, &l, &all)?;
    if (!l.scope.same(&before.scope) || l.projects != before.projects) && twin(&l, &all) {
        return Err(taken());
    }
    if !store::update(&mut tx, org, None, &l).await? {
        return Err(ApiError::not_found("limit"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::LimitUpdate)
        .target("limit", LimitId::from_uuid(l.id))
        .before(serde_json::json!({ "description": before.describe(), "hard": before.hard, "alert_thresholds": before.thresholds, "scope": scope_json(&before) }))
        .after(serde_json::json!({ "description": l.describe(), "hard": l.hard, "alert_thresholds": l.thresholds, "scope": scope_json(&l) }))
        .write(&mut tx)
        .await?;
    let r = store::get_of_org(&mut *tx, org, id)
        .await?
        .ok_or_else(|| ApiError::internal("changed limit vanished"))?;
    tx.commit().await?;
    engine::forget_org(&state, org).await;
    Ok((etag(r.revision), Json(view(&state, &r, ctx.now).await?)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/limits/{limit}",
    summary = "Removes an organization's limit.",
    description = "With `If-Match`, only while the limit is still at that revision; a\n\
    newer one answers 412.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("limit" = LimitId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    responses((status = 204))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
    if_match: IfMatch,
) -> ApiResult<StatusCode> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, org).await?;
    let r = store::get_of_org(&mut *tx, org, id)
        .await?
        .ok_or_else(|| ApiError::not_found("limit"))?;
    if_match.check(r.revision, "limit")?;
    let l = r.limit()?;
    if !store::delete_of_org(&mut *tx, org, id).await? {
        return Err(ApiError::not_found("limit"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::LimitDelete)
        .target("limit", LimitId::from_uuid(l.id))
        .before(serde_json::json!({ "description": l.describe(), "scope": scope_json(&l) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    engine::forget_org(&state, org).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A provider's model one of the organization's projects lists.")]
pub struct OrgLimitModel {
    #[doc = "The model as an organization's limit names it: `provider/model`."]
    #[schema(example = "anthropic/claude-opus-5-5")]
    pub model: String,
    #[doc = "The provider that serves it."]
    pub provider: String,
    #[doc = "The provider's id for it."]
    pub model_id: String,
    #[doc = "Its name, when it has one beside its id."]
    pub name: Option<String>,
    #[doc = "Whether its provider retires it."]
    pub deprecated: bool,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/limits/preview",
    summary = "What an organization's limit would have used so far in its window, without\n\
    setting it.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = OrgLimitCreate,
    responses((status = 200, body = LimitPreview))
)]
pub async fn preview(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<OrgLimitCreate>,
) -> ApiResult<Json<LimitPreview>> {
    let org = &ctx.org()?.org;
    let mut l = limit_from(&state, org, &req).await?;
    l.zone = org
        .limits_time_zone
        .clone()
        .or(Some(instance_zone(&state).await?));
    Ok(Json(preview_of(&state, None, &l, ctx.now).await?))
}

// The limit's model list mustn't show a model from a catalogue the caller couldn't open, so each
// project's own access decides, as it would for a request to that project.
async fn catalogues_readable(state: &AppState, ctx: &Ctx) -> ApiResult<Vec<Uuid>> {
    let scope = ctx.org()?;
    if scope.every_project.contains(ProjectRight::ModelsView) {
        return Ok(kaeso_store::pg::projects::ids_of_org(&state.pg, scope.org.id).await?);
    }
    // A member reads only where a membership adds the right; one query instead of one per project.
    if ctx.agent().is_none()
        && let (Some(me), Some(grant)) = (ctx.acting_user(), scope.grant.as_ref())
    {
        let mut readable = Vec::new();
        for p in
            kaeso_store::pg::members::projects_in_org(&state.pg, me.uuid(), scope.org.id).await?
        {
            let held = crate::platform::grants::project_from_store(&p.grant())?;
            if effective_project_rights(Some(grant), Some(&held)).contains(ProjectRight::ModelsView)
            {
                readable.push(p.project_id);
            }
        }
        return Ok(readable);
    }
    let mut readable = Vec::new();
    for project in kaeso_store::pg::projects::ids_of_org(&state.pg, scope.org.id).await? {
        let rights =
            crate::platform::access::rights_in(state, ctx, ProjectId::from_uuid(project)).await?;
        if rights.is_some_and(|r| r.contains(ProjectRight::ModelsView)) {
            readable.push(project);
        }
    }
    Ok(readable)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/limits/models",
    summary = "The models in the projects whose catalogue the caller may read, as the\n\
    organization's limits name them.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = List<OrgLimitModel>))
)]
pub async fn models(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<Json<List<OrgLimitModel>>> {
    let snapshot = state.kpmr.current();
    let mut found: BTreeMap<(String, String), OrgLimitModel> = BTreeMap::new();
    for project in catalogues_readable(&state, &ctx).await? {
        let listed = crate::services::catalogue::project_models(&state, project).await?;
        for entry in listed.catalogue.entries() {
            let Some(eff) = crate::services::catalogue::effective(&state, entry, &listed.providers)
            else {
                continue;
            };
            let provider = eff.provider.id().to_owned();
            found
                .entry((provider.clone(), eff.model_id.clone()))
                .or_insert_with(|| OrgLimitModel {
                    model: format!("{provider}/{}", eff.model_id),
                    provider,
                    model_id: eff.model_id.clone(),
                    name: eff
                        .fields
                        .display_name
                        .clone()
                        .filter(|n| *n != eff.model_id),
                    deprecated: entry.is_deprecated(&snapshot.snapshot),
                });
        }
    }
    Ok(Json(List::complete(found.into_values().collect())))
}

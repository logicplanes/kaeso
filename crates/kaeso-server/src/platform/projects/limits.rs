use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::decimal_input::LimitAmount;
use kaeso_core::id::{
    ApiKeyId, CatalogueModelId, LimitId, OrgId, ProjectId, ServiceAccountId, UserId,
};
use kaeso_core::limits::{
    self, Kind, Limit, Measure, Period, Resets, Scope, ScopedModel, Subject, Weekday,
};
use kaeso_store::pg::limits as store;
use kaeso_store::pg::{catalogue, custom_providers, keys, members, service_accounts};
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
use crate::platform::params::{Path, Query, id_param};
use crate::platform::precondition::{IfMatch, etag};
use crate::services::exchange_rates::{self as rates, Money};
use crate::services::limits as engine;
use crate::state::AppState;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Whom a limit applies to.")]
pub struct SubjectView {
    #[doc = "`project`, `user`, `service_account` or `key`."]
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[doc = "Its id."]
    pub id: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A limit with its use in the current period.")]
pub struct LimitView {
    #[doc = "Id."]
    pub id: LimitId,
    #[doc = "`project`, `member` or `key`."]
    pub level: &'static str,
    #[doc = "Whom it applies to."]
    pub subject: SubjectView,
    #[doc = "`request_rate`, `token_rate`, `tool_call_rate`, `token_budget`, `spend_budget` or\n\
        `request_budget`; for `period` `session` also `tool_call_budget` and `duration`."]
    pub kind: &'static str,
    #[doc = "The one catalogue model of a limit whose scope names exactly one model and no\n\
        provider; else `null`. `models` and `providers` hold the whole scope."]
    pub model: Option<CatalogueModelId>,
    #[doc = "The catalogue models whose requests it counts."]
    pub models: Vec<CatalogueModelId>,
    #[doc = "The providers whose requests it counts, by id: built-in providers and the\n\
        organization's custom providers. A request counts when its model is in `models` or the\n\
        provider that serves it is in `providers`; with both empty, every request counts."]
    #[schema(example = json!(["anthropic"]))]
    pub providers: Vec<String>,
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
    #[schema(value_type = String, example = "50")]
    pub amount: String,
    #[doc = "The currency of a spend budget's `amount` and `used`, the organization's;\n\
        `null` for counts. Kaeso checks it in USD at the latest ECB rate."]
    #[schema(example = "EUR")]
    pub currency: Option<String>,
    #[doc = "Hard budgets refuse requests once used up; soft budgets only alert."]
    pub hard: bool,
    #[doc = "Alert thresholds in percent."]
    pub alert_thresholds: Vec<u8>,
    #[doc = "Used in the current period (same unit as `amount`), when known; `null` for\n\
        `session`, which each session counts on its own."]
    #[schema(value_type = Option<String>)]
    pub used: Option<String>,
    #[doc = "The part of `used` that sources reported (same unit), as of the last daily\n\
        usage Kaeso wrote. Kaeso counts these requests and alerts on them, but can't refuse\n\
        them: a hard budget used up by them refuses only the gateway's own requests. `null`\n\
        for rates."]
    #[schema(value_type = Option<String>)]
    pub observed: Option<String>,
    #[doc = "When the current window ends; `null` for rates, `total` and rolling windows."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub resets_at: Option<OffsetDateTime>,
    #[doc = "A description, e.g. \"monthly spend budget of 50 EUR\"."]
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

/// A new limit's window fields, checked against its period by validation.
pub(crate) fn window_of(
    rolling: Option<u16>,
    reset_hour: Option<u8>,
    week_starts_on: Option<&str>,
    reset_day: Option<u8>,
    measure: Option<&str>,
) -> ApiResult<(Option<u16>, Resets, Measure)> {
    let weekday = match week_starts_on {
        None => Weekday::Monday,
        Some(day) => Weekday::parse(day).ok_or_else(|| {
            ApiError::invalid("week_starts_on", "Use a weekday from `monday` to `sunday`.")
        })?,
    };
    let measure = match measure {
        None => Measure::All,
        Some(m) => Measure::parse(m).ok_or_else(|| {
            ApiError::invalid("measure", "Use `all`, `input`, `output` or `cached`.")
        })?,
    };
    Ok((
        rolling,
        Resets {
            hour: reset_hour.unwrap_or(0),
            weekday,
            day: reset_day.unwrap_or(1),
        },
        measure,
    ))
}

pub(crate) fn kind_of(kind: &str) -> ApiResult<Kind> {
    Kind::parse(kind).ok_or_else(|| {
        ApiError::invalid(
            "kind",
            "Use a kind from the API reference, such as `spend_budget` or `request_rate`.",
        )
    })
}

pub(crate) fn period_of(period: &str) -> ApiResult<Period> {
    Period::parse(period).ok_or_else(|| {
        ApiError::invalid(
            "period",
            "Use `minute`, `hour`, `day`, `week`, `month`, `total` or `session`.",
        )
    })
}

pub(crate) fn subject_view(s: Subject) -> SubjectView {
    match s {
        Subject::Org(id) => SubjectView {
            kind: "org",
            id: OrgId::from_uuid(id).to_string(),
        },
        Subject::Project(id) => SubjectView {
            kind: "project",
            id: ProjectId::from_uuid(id).to_string(),
        },
        Subject::User(id) => SubjectView {
            kind: "user",
            id: UserId::from_uuid(id).to_string(),
        },
        Subject::ServiceAccount(id) => SubjectView {
            kind: "service_account",
            id: ServiceAccountId::from_uuid(id).to_string(),
        },
        Subject::Key(id) => SubjectView {
            kind: "key",
            id: ApiKeyId::from_uuid(id).to_string(),
        },
        Subject::Group(id) => SubjectView {
            kind: "group",
            id: kaeso_core::id::GroupId::from_uuid(id).to_string(),
        },
    }
}

fn single_model(scope: &Scope) -> Option<CatalogueModelId> {
    match (scope.models.as_slice(), scope.providers.is_empty()) {
        ([only], true) => Some(CatalogueModelId::from_uuid(only.id)),
        _ => None,
    }
}

/// What a limit's counter holds, in its own units: a spend budget's in its currency.
pub(crate) fn figure(money: &Money, l: &Limit, units: i64) -> String {
    match l.kind {
        Kind::SpendBudget => {
            let usd = kaeso_core::cost::from_nano(units);
            money
                .now(usd)
                .map_or_else(|| usd.to_string(), |v| money.text(v))
        }
        _ => units.to_string(),
    }
}

pub(crate) fn amount_text(l: &Limit) -> String {
    l.amount.normalize().to_string()
}

pub(crate) async fn view(
    state: &AppState,
    project: Uuid,
    row: &store::LimitRow,
    now: OffsetDateTime,
) -> ApiResult<LimitView> {
    let l = row.limit()?;
    let money = Money::of(state, l.currency());
    let units = engine::current(state, project, &l, now).await;
    // The part of `used` that sources reported, in the same units and never more than `used`
    // (their daily rows can be written a moment after the counter moved). A figure Kaeso can't
    // read is left out, as `used` is.
    // Sources report no session Kaeso could count in, and each session's use is its own.
    let observed = if l.kind.is_rate() || l.period == Period::Session {
        None
    } else {
        match kaeso_store::pg::limits::used_observed(
            &state.pg,
            project,
            l.subject,
            &l.scope,
            l.past(now),
        )
        .await
        {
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
    let used = units.map(|u| figure(&money, &l, u));
    let observed = observed.map(|u| figure(&money, &l, u));
    Ok(LimitView {
        id: LimitId::from_uuid(l.id),
        level: l.subject.level().as_str(),
        subject: subject_view(l.subject),
        kind: l.kind.as_str(),
        model: single_model(&l.scope),
        models: l
            .scope
            .models
            .iter()
            .map(|m| CatalogueModelId::from_uuid(m.id))
            .collect(),
        providers: l.scope.providers.clone(),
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
        used,
        observed,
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
#[schema(
    description = "A limit to set. Exactly one of `user`, `service_account` or `key` for\n\
    `member` and `key` levels; none for `project`."
)]
pub struct LimitCreate {
    #[doc = "`project`, `member` or `key`."]
    #[schema(example = "key")]
    pub level: String,
    #[doc = "The member, for `member`."]
    pub user: Option<UserId>,
    #[doc = "The member, for `member`."]
    pub service_account: Option<ServiceAccountId>,
    #[doc = "The key, for `key`."]
    pub key: Option<ApiKeyId>,
    #[doc = "What it counts: `request_rate`, `token_rate`, `tool_call_rate` (tool calls\n\
        through the project's MCP portal, for every tool), `token_budget`, `spend_budget`,\n\
        `request_budget` (requests over a window), and for `period` `session` only\n\
        `tool_call_budget` (tool calls the models make in their replies) and `duration` (minutes\n\
        from a session's first request)."]
    #[schema(example = "spend_budget")]
    pub kind: String,
    #[doc = "One catalogue model, as `models` with one; send `model` or `models`, not both."]
    pub model: Option<CatalogueModelId>,
    #[doc = "Catalogue models whose requests it counts."]
    pub models: Option<Vec<CatalogueModelId>>,
    #[doc = "Providers whose requests it counts, by id. Without `model`, `models` and\n\
        `providers` it counts every request; at most 100 models and providers together."]
    #[schema(example = json!(["anthropic"]))]
    pub providers: Option<Vec<String>>,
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
    #[schema(value_type = LimitAmount, example = "50")]
    #[serde(deserialize_with = "kaeso_core::limits::amount")]
    pub amount: Option<Decimal>,
    #[doc = "Hard (default) or soft; rates are always hard."]
    pub hard: Option<bool>,
    #[doc = "Budget alert thresholds in percent; default 50, 80 and 100. Rate limits\n\
        have no alerts; leave `alert_thresholds` out."]
    pub alert_thresholds: Option<Vec<u8>>,
}

async fn subject_of(
    state: &AppState,
    ctx: &Ctx,
    project: Uuid,
    req: &LimitCreate,
) -> ApiResult<Subject> {
    match (req.level.as_str(), req.user, req.service_account, req.key) {
        ("project", None, None, None) => Ok(Subject::Project(project)),
        ("member", Some(u), None, None) => {
            members::get_project(&state.pg, project, u.uuid())
                .await?
                .ok_or_else(|| {
                    ApiError::invalid("user", "This user is not a member of the project.")
                })?;
            Ok(Subject::User(u.uuid()))
        }
        ("member", None, Some(s), None) => {
            service_accounts::get(&state.pg, project, s.uuid())
                .await?
                .filter(|a| a.archived_at.is_none())
                .ok_or_else(|| {
                    ApiError::invalid(
                        "service_account",
                        "No active service account with this id in the project.",
                    )
                })?;
            Ok(Subject::ServiceAccount(s.uuid()))
        }
        ("key", None, None, Some(k)) => {
            let key = keys::get_subject(&state.pg, project, k.uuid(), true)
                .await?
                .filter(|k| k.archived_at.is_none())
                .ok_or_else(|| {
                    ApiError::invalid("key", "No active key with this id in the project.")
                })?;
            require_key_limit_access(ctx, &key)?;
            Ok(Subject::Key(k.uuid()))
        }
        ("project", ..) => Err(ApiError::bad_request(
            "A project limit names no `user`, `service_account` or `key`.",
        )),
        ("member", ..) => Err(ApiError::bad_request(
            "A member limit names either `user` or `service_account`.",
        )),
        ("key", ..) => Err(ApiError::bad_request("A key limit names only `key`.")),
        _ => Err(ApiError::invalid(
            "level",
            "Use `project`, `member` or `key`.",
        )),
    }
}

fn require_key_limit_access(ctx: &Ctx, key: &keys::KeyRow) -> ApiResult<()> {
    if key.user_id.is_none() && key.service_account_id.is_none() {
        super::model_tokens::may_change_policy(ctx)?;
    }
    Ok(())
}

async fn require_existing_key_limit_access(
    db: &mut sqlx::PgConnection,
    ctx: &Ctx,
    project: Uuid,
    key: Option<Uuid>,
) -> ApiResult<()> {
    if let Some(key) = key
        && let Some(key) = keys::get_subject(db, project, key, true).await?
    {
        require_key_limit_access(ctx, &key)?;
    }
    Ok(())
}

pub(crate) async fn limit_from(
    state: &AppState,
    db: &mut sqlx::PgConnection,
    (org, project): (Uuid, Uuid),
    subject: Subject,
    req: &LimitCreate,
    currency: &str,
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
    let models = one_or_many(req.model, req.models.as_deref())?.unwrap_or_default();
    let scope = scope_of(
        db,
        (org, project),
        &models,
        req.providers.as_deref().unwrap_or_default(),
    )
    .await?;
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
        currency: (kind == Kind::SpendBudget).then(|| currency.to_owned()),
        hard: kind.is_rate() || req.hard.unwrap_or(true),
        thresholds: req
            .alert_thresholds
            .clone()
            .unwrap_or_else(|| kind.default_thresholds_in(period)),
        projects: Vec::new(),
        session: None,
        each: false,
        bound: None,
        bound_org: None,
    };
    limits::validate(&l, &rates::book(state)).map_err(|e| ApiError::invalid(e.field, e.message))?;
    Ok(l)
}

fn one_or_many(
    model: Option<CatalogueModelId>,
    models: Option<&[CatalogueModelId]>,
) -> ApiResult<Option<Vec<CatalogueModelId>>> {
    match (model, models) {
        (Some(_), Some(_)) => Err(ApiError::invalid(
            "models",
            "Send `model` or `models`, not both.",
        )),
        (Some(m), None) => Ok(Some(vec![m])),
        (None, Some(list)) => Ok(Some(list.to_vec())),
        (None, None) => Ok(None),
    }
}

async fn scope_of(
    db: &mut sqlx::PgConnection,
    (org, project): (Uuid, Uuid),
    models: &[CatalogueModelId],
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
    let mut scoped = Vec::with_capacity(models.len());
    for m in models {
        let row = catalogue::get(&mut *db, project, m.uuid())
            .await?
            .ok_or_else(|| {
                ApiError::invalid("models", "No such model in this project's catalogue.")
            })?;
        scoped.push(ScopedModel {
            id: row.id,
            provider: row.provider,
            called: row.line_target.unwrap_or(row.model_id),
        });
    }
    Ok(Scope::new(
        scoped,
        known_providers(db, org, providers).await?,
    ))
}

/// `providers`, each a built-in provider or one of the organization's custom providers.
pub(crate) async fn known_providers(
    db: impl sqlx::PgExecutor<'_>,
    org: Uuid,
    providers: &[String],
) -> ApiResult<Vec<String>> {
    let mut known = Vec::with_capacity(providers.len());
    if !providers.is_empty() {
        let custom: Vec<String> = custom_providers::list(db, org)
            .await?
            .into_iter()
            .map(|c| c.provider)
            .collect();
        for p in providers {
            let found = kaeso_core::provider::ProviderId::parse(p).is_ok()
                && (kaeso_core::provider::provider(p).is_some() || custom.contains(p));
            if !found {
                return Err(ApiError::invalid(
                    "providers",
                    format!("No provider `{}` in this organization.", short(p)),
                ));
            }
            known.push(p.clone());
        }
    }
    Ok(known)
}

// An unknown id is echoed in the message, which must stay short.
pub(crate) fn short(id: &str) -> String {
    id.chars().take(40).collect()
}

async fn key_member(
    db: impl sqlx::PgExecutor<'_>,
    project: Uuid,
    key: Uuid,
) -> ApiResult<Option<Subject>> {
    Ok(keys::get(db, project, key).await?.and_then(|k| {
        k.user_id
            .map(Subject::User)
            .or(k.service_account_id.map(Subject::ServiceAccount))
    }))
}

pub(crate) fn who(s: Subject) -> String {
    match s {
        Subject::Org(_) => "the organization".into(),
        Subject::Project(_) => "the project".into(),
        Subject::User(u) => format!("member {}", UserId::from_uuid(u)),
        Subject::ServiceAccount(a) => format!("member {}", ServiceAccountId::from_uuid(a)),
        Subject::Key(k) => format!("key {}", ApiKeyId::from_uuid(k)),
        Subject::Group(g) => format!("group {}", kaeso_core::id::GroupId::from_uuid(g)),
    }
}

fn holds(l: &Limit, key: &keys::KeyAuth) -> bool {
    match l.subject {
        // Only the organization's own pages and keys change its limits and its groups'.
        Subject::Org(_) | Subject::Group(_) => false,
        Subject::Project(p) => p == key.project_id,
        Subject::User(u) => key.user_id == Some(u),
        Subject::ServiceAccount(a) => key.service_account_id == Some(a),
        Subject::Key(k) => k == key.id,
    }
}

// A key acts with its member's rights, so with `limits.manage` it could otherwise lift a limit that
// holds it, or leave another member or key with less than the limits of its own.
async fn may_loosen(
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    project: Uuid,
    l: &Limit,
    all: &[Limit],
    field: &str,
) -> ApiResult<()> {
    let Some(key) = super::bounds::calling_key(ctx) else {
        return Ok(());
    };
    let caller_member = key
        .user_id
        .map(Subject::User)
        .or(key.service_account_id.map(Subject::ServiceAccount));
    let mut own = all.iter().filter(|o| holds(o, key));
    let refused = holds(l, key)
        || match l.subject {
            Subject::Key(k) => {
                let same_member = key_member(&mut *tx, project, k).await? == caller_member;
                own.any(|o| {
                    matches!(o.subject, Subject::Key(_))
                        || (!same_member && !matches!(o.subject, Subject::Project(_)))
                })
            }
            _ => own.any(|o| !matches!(o.subject, Subject::Project(_))),
        };
    if refused {
        return Err(super::bounds::widens(field));
    }
    Ok(())
}

/// `all` holds the project's limits and `above` the organization's that count the project, which
/// every limit in it stays within.
pub(crate) async fn check_hierarchy(
    state: &AppState,
    tx: &mut sqlx::PgConnection,
    project: Uuid,
    l: &Limit,
    (all, above): (&[Limit], &[Limit]),
    member_hint: Option<Subject>,
) -> ApiResult<()> {
    let others: Vec<&Limit> = all.iter().filter(|o| o.id != l.id).collect();
    let book = rates::book(state);
    let member = match (l.subject, member_hint) {
        (Subject::Key(_), Some(m)) => Some(m),
        (Subject::Key(k), None) => key_member(&mut *tx, project, k).await?,
        _ => None,
    };
    for parent in others.iter().copied().chain(above) {
        let is_parent = match (l.subject, parent.subject) {
            (_, Subject::Org(_)) => true,
            (Subject::User(_) | Subject::ServiceAccount(_), Subject::Project(_)) => true,
            (Subject::Key(_), Subject::Project(_)) => true,
            (Subject::Key(_), s) => Some(s) == member,
            _ => false,
        };
        if is_parent && limits::exceeds(l, parent, &book) {
            return Err(ApiError::invalid(
                "amount",
                format!(
                    "This limit is higher than the {} of {} ({}).",
                    parent.describe(),
                    who(parent.subject),
                    amount_text(parent)
                ),
            ));
        }
    }
    let mut over = Vec::new();
    for child in &others {
        let is_child = match (l.subject, child.subject) {
            (Subject::Project(_), Subject::Project(_)) => false,
            (Subject::Project(_), _) => true,
            (Subject::User(_) | Subject::ServiceAccount(_), Subject::Key(k)) => {
                key_member(&mut *tx, project, k).await? == Some(l.subject)
            }
            _ => false,
        };
        if is_child && limits::exceeds(child, l, &book) {
            over.push(format!("{} ({})", who(child.subject), amount_text(child)));
        }
    }
    if !over.is_empty() {
        return Err(ApiError::Conflict(format!(
            "First lower the limits that allow more than this one: {}.",
            over.join(", ")
        )));
    }
    Ok(())
}

pub(crate) async fn all_limits(
    db: impl sqlx::PgExecutor<'_>,
    project: Uuid,
) -> ApiResult<Vec<Limit>> {
    store::list(db, project)
        .await?
        .iter()
        .map(|r| r.limit().map_err(ApiError::from))
        .collect()
}

/// The organization's limits that count the project.
pub(crate) async fn org_parents(
    db: impl sqlx::PgExecutor<'_>,
    org: Uuid,
    project: Uuid,
) -> ApiResult<Vec<Limit>> {
    let mut out = Vec::new();
    for r in store::list_of_org(db, org).await? {
        let l = r.limit()?;
        if l.counts(project, None, None) {
            out.push(l);
        }
    }
    Ok(out)
}

/// The project's limits and the organization's above them, read under both limits locks, which
/// every limit change takes in this order.
async fn locked(
    tx: &mut sqlx::PgConnection,
    org: Uuid,
    project: Uuid,
) -> ApiResult<(Vec<Limit>, Vec<Limit>)> {
    store::lock_org(&mut *tx, org).await?;
    store::lock_project(&mut *tx, project).await?;
    let all = all_limits(&mut *tx, project).await?;
    let above = org_parents(&mut *tx, org, project).await?;
    Ok((all, above))
}

// Each subject has one limit of a kind, period and scope, and an organization one per set of
// projects too; Kaeso checks it under its limits lock.
pub(crate) fn twin(l: &Limit, all: &[Limit]) -> bool {
    all.iter().any(|o| {
        o.id != l.id
            && o.subject == l.subject
            && o.each == l.each
            && o.kind == l.kind
            && o.period == l.period
            && o.rolling == l.rolling
            && o.measure == l.measure
            && o.scope.same(&l.scope)
            && o.projects.len() == l.projects.len()
            && o.projects.iter().all(|p| l.projects.contains(p))
    })
}

pub(crate) fn taken() -> ApiError {
    ApiError::Conflict("This subject already has a limit of this kind, scope and period.".into())
}

fn scope_json(scope: &Scope) -> serde_json::Value {
    serde_json::json!({
        "models": scope.models.iter().map(|m| CatalogueModelId::from_uuid(m.id).to_string()).collect::<Vec<_>>(),
        "providers": scope.providers,
    })
}

/// A deleted limit in the audit log, where nothing else says any more what it was.
pub(crate) fn deleted_json(l: &Limit) -> serde_json::Value {
    serde_json::json!({ "subject": subject_view(l.subject).id, "description": l.describe(), "hard": l.hard, "scope": scope_json(&l.scope) })
}

pub(crate) async fn create_limit(
    state: &AppState,
    ctx: &Ctx,
    l: &Limit,
) -> ApiResult<store::LimitRow> {
    let project = ctx.project()?.project.clone();
    let mut tx = state.pg.begin().await?;
    let (all, above) = locked(&mut tx, project.org_id, project.id).await?;
    check_hierarchy(state, &mut tx, project.id, l, (&all, &above), None).await?;
    if twin(l, &all) || !store::insert(&mut tx, project.org_id, Some(project.id), l).await? {
        return Err(taken());
    }
    let row = store::get(&mut *tx, project.id, l.id)
        .await?
        .ok_or_else(|| ApiError::internal("new limit vanished"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::LimitCreate)
        .target("limit", LimitId::from_uuid(l.id))
        .after(serde_json::json!({ "subject": subject_view(l.subject).id, "description": l.describe(), "hard": l.hard, "scope": scope_json(&l.scope) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    engine::forget(state, project.id).await;
    Ok(row)
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/limits",
    summary = "Sets a limit on the project, a member or a key.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = LimitCreate,
    responses((status = 201, body = LimitView, headers(("ETag" = String, description = "The limit's revision as an entity tag."))))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<LimitCreate>,
) -> ApiResult<(
    StatusCode,
    [(axum::http::HeaderName, axum::http::HeaderValue); 1],
    Json<LimitView>,
)> {
    super::ensure_active(&ctx, super::MODELS_ARCHIVED)?;
    let project = ctx.project()?.project.id;
    let subject = subject_of(&state, &ctx, project, &req).await?;
    let org = &ctx.org()?.org;
    let l = limit_from(
        &state,
        &mut *state.pg.acquire().await?,
        (org.id, project),
        subject,
        &req,
        &org.currency,
    )
    .await?;
    let row = create_limit(&state, &ctx, &l).await?;
    Ok((
        StatusCode::CREATED,
        etag(row.revision),
        Json(view(&state, project, &row, ctx.now).await?),
    ))
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "What a limit would show if it were set now.")]
pub struct LimitPreview {
    #[doc = "What its subject and scope used in the current window (same unit as `amount`);\n\
        `null` for rates, which count only the last minute, and for `session`, which each\n\
        session counts on its own."]
    #[schema(value_type = Option<String>, example = "45.2")]
    pub used: Option<String>,
    #[doc = "The amount it was sent with."]
    #[schema(value_type = String, example = "200")]
    pub amount: String,
    #[doc = "The currency of a spend budget's `amount` and `used`; `null` for counts."]
    pub currency: Option<String>,
    #[doc = "When the current window began; `null` for rates and `total`."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub window_start: Option<OffsetDateTime>,
    #[doc = "When the current window ends; `null` for rates, `total` and rolling windows."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub resets_at: Option<OffsetDateTime>,
    #[doc = "A description, e.g. \"monthly spend budget of 200 USD\"."]
    pub description: String,
}

/// What a limit not yet set would show: its use so far in the window, from the usage Kaeso wrote
/// and holds, as a rebuild would count it.
pub(crate) async fn preview_of(
    state: &AppState,
    project: Option<Uuid>,
    l: &Limit,
    now: OffsetDateTime,
) -> ApiResult<LimitPreview> {
    let used = if l.kind.is_rate() || l.period == Period::Session {
        None
    } else {
        // An organization's or a group's limit has no project of its own, and names none here.
        let project = project.unwrap_or_default();
        let used = engine::used_by(state, project, l, l.past(now))
            .await
            .map_err(|e| match e {
                engine::LimitsError::Store(e) => ApiError::from(e),
                e => ApiError::internal(e),
            })?;
        Some(figure(
            &Money::of(state, l.currency()),
            l,
            engine::units_used(l, &used),
        ))
    };
    Ok(LimitPreview {
        used,
        amount: amount_text(l),
        currency: l.currency.clone(),
        window_start: l.start(now),
        resets_at: if l.period == Period::Minute {
            None
        } else {
            l.resets_at(now)
        },
        description: l.describe(),
    })
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/limits/preview",
    summary = "What a limit would have used so far in its window, without setting it.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = LimitCreate,
    responses((status = 200, body = LimitPreview))
)]
pub async fn preview(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<LimitCreate>,
) -> ApiResult<Json<LimitPreview>> {
    let project = ctx.project()?.project.id;
    let subject = subject_of(&state, &ctx, project, &req).await?;
    let org = &ctx.org()?.org;
    let mut l = limit_from(
        &state,
        &mut *state.pg.acquire().await?,
        (org.id, project),
        subject,
        &req,
        &org.currency,
    )
    .await?;
    l.zone = org
        .limits_time_zone
        .clone()
        .or(Some(instance_zone(&state).await?));
    Ok(Json(preview_of(&state, Some(project), &l, ctx.now).await?))
}

/// The instance's time zone, which an organization without its own lends its limits.
pub(crate) async fn instance_zone(state: &AppState) -> ApiResult<String> {
    Ok(kaeso_store::pg::instance::time_zone(&state.pg).await?)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LimitFilter {
    #[doc = "Only this level."]
    pub level: Option<String>,
    #[doc = "Only this user's limits."]
    pub user: Option<UserId>,
    #[doc = "Only this service account's limits."]
    pub service_account: Option<ServiceAccountId>,
    #[doc = "Only this key's limits."]
    pub key: Option<ApiKeyId>,
    #[doc = "Only limits that name this provider or one of its models."]
    pub provider: Option<String>,
    #[doc = "Only limits that name this catalogue model."]
    pub model: Option<CatalogueModelId>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/limits",
    summary = "The project's limits with their current use.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), LimitFilter),
    responses((status = 200, body = List<LimitView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(f): Query<LimitFilter>,
) -> ApiResult<Json<List<LimitView>>> {
    let project = ctx.project()?.project.id;
    let mut out = Vec::new();
    for row in store::list(&state.pg, project).await? {
        let keep = f.level.as_deref().is_none_or(|l| l == row.level)
            && f.user.is_none_or(|u| row.user_id == Some(u.uuid()))
            && f.service_account
                .is_none_or(|s| row.service_account_id == Some(s.uuid()))
            && f.key.is_none_or(|k| row.api_key_id == Some(k.uuid()))
            && f.provider.as_deref().is_none_or(|p| {
                row.providers.iter().any(|x| x == p) || row.model_providers.iter().any(|x| x == p)
            })
            && f.model.is_none_or(|m| row.models.contains(&m.uuid()));
        if keep {
            out.push(view(&state, project, &row, ctx.now).await?);
        }
    }
    Ok(Json(List::complete(out)))
}

async fn row(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<store::LimitRow> {
    let id: LimitId = id.parse().map_err(|_| ApiError::not_found("limit"))?;
    store::get(&state.pg, ctx.project()?.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("limit"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/limits/{limit}",
    summary = "One limit with its current use.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("limit" = LimitId, Path)),
    responses((status = 200, body = LimitView, headers(("ETag" = String, description = "The limit's revision as an entity tag."))))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<(Tagged, Json<LimitView>)> {
    let r = row(&state, &ctx, &id).await?;
    Ok((
        etag(r.revision),
        Json(view(&state, ctx.project()?.project.id, &r, ctx.now).await?),
    ))
}

type Tagged = [(axum::http::HeaderName, axum::http::HeaderValue); 1];

pub(crate) fn parse_id(id: &str) -> ApiResult<Uuid> {
    Ok(id_param::<LimitId>(id, "limit")?.uuid())
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Limit changes.")]
pub struct LimitUpdate {
    #[doc = "A new amount, within the range the kind allows."]
    #[schema(value_type = Option<LimitAmount>)]
    #[serde(default, deserialize_with = "kaeso_core::limits::amount")]
    pub amount: Option<Decimal>,
    #[doc = "Hard or soft (budgets)."]
    pub hard: Option<bool>,
    #[doc = "New budget alert thresholds; rates have none."]
    pub alert_thresholds: Option<Vec<u8>>,
    #[doc = "One catalogue model in place of the scope's models, as `models` with one."]
    pub model: Option<CatalogueModelId>,
    #[doc = "New catalogue models of the scope; `[]` names none."]
    pub models: Option<Vec<CatalogueModelId>>,
    #[doc = "New providers of the scope; `[]` names none. A budget whose scope changes counts\n\
        again what its new scope used in the current period."]
    pub providers: Option<Vec<String>>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/limits/{limit}",
    summary = "Changes a limit's amount, hardness, alert thresholds or scope.",
    description = "With `If-Match`, only while the limit is still at that revision; a\n\
    newer one answers 412.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("limit" = LimitId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    request_body = LimitUpdate,
    responses((status = 200, body = LimitView, headers(("ETag" = String, description = "The limit's new revision as an entity tag."))))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    if_match: IfMatch,
    Body(req): Body<LimitUpdate>,
) -> ApiResult<(Tagged, Json<LimitView>)> {
    super::ensure_active(&ctx, super::MODELS_ARCHIVED)?;
    let project = ctx.project()?.project.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    let (all, above) = locked(&mut tx, ctx.org()?.org.id, project).await?;
    let r = store::get(&mut *tx, project, id)
        .await?
        .ok_or_else(|| ApiError::not_found("limit"))?;
    if_match.check(r.revision, "limit")?;
    require_existing_key_limit_access(&mut tx, &ctx, project, r.api_key_id).await?;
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
    let models = one_or_many(req.model, req.models.as_deref())?;
    if models.is_some() || req.providers.is_some() {
        let models = match models {
            Some(m) => m,
            None => before
                .scope
                .models
                .iter()
                .map(|m| CatalogueModelId::from_uuid(m.id))
                .collect(),
        };
        let providers = req
            .providers
            .clone()
            .unwrap_or_else(|| before.scope.providers.clone());
        l.scope = scope_of(&mut tx, (ctx.org()?.org.id, project), &models, &providers).await?;
    }
    limits::validate(&l, &rates::book(&state))
        .map_err(|e| ApiError::invalid(e.field, e.message))?;
    let rescoped = !l.scope.same(&before.scope);
    if l.amount > before.amount {
        may_loosen(&mut tx, &ctx, project, &before, &all, "amount").await?;
    } else if before.hard && !l.hard {
        may_loosen(&mut tx, &ctx, project, &before, &all, "hard").await?;
    } else if !l.scope.covers(&before.scope) {
        let field = if l.scope.models == before.scope.models {
            "providers"
        } else {
            "models"
        };
        may_loosen(&mut tx, &ctx, project, &before, &all, field).await?;
    }
    check_hierarchy(&state, &mut tx, project, &l, (&all, &above), None).await?;
    if rescoped && twin(&l, &all) {
        return Err(taken());
    }
    if !store::update(&mut tx, ctx.org()?.org.id, Some(project), &l).await? {
        return Err(ApiError::not_found("limit"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::LimitUpdate)
        .target("limit", LimitId::from_uuid(l.id))
        .before(serde_json::json!({ "description": before.describe(), "hard": before.hard, "alert_thresholds": before.thresholds, "scope": scope_json(&before.scope) }))
        .after(serde_json::json!({ "description": l.describe(), "hard": l.hard, "alert_thresholds": l.thresholds, "scope": scope_json(&l.scope) }))
        .write(&mut tx)
        .await?;
    let r = store::get(&mut *tx, project, id)
        .await?
        .ok_or_else(|| ApiError::internal("changed limit vanished"))?;
    tx.commit().await?;
    engine::forget(&state, project).await;
    Ok((
        etag(r.revision),
        Json(view(&state, project, &r, ctx.now).await?),
    ))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/limits/{limit}",
    summary = "Removes a limit.",
    description = "With `If-Match`, only while the limit is still at that revision; a\n\
    newer one answers 412.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("limit" = LimitId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    responses((status = 204))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    if_match: IfMatch,
) -> ApiResult<StatusCode> {
    super::ensure_active(&ctx, super::MODELS_ARCHIVED)?;
    let project = ctx.project()?.project.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    store::lock_project(&mut *tx, project).await?;
    let r = store::get(&mut *tx, project, id)
        .await?
        .ok_or_else(|| ApiError::not_found("limit"))?;
    if_match.check(r.revision, "limit")?;
    require_existing_key_limit_access(&mut tx, &ctx, project, r.api_key_id).await?;
    let l = r.limit()?;
    let all = all_limits(&mut *tx, project).await?;
    may_loosen(&mut tx, &ctx, project, &l, &all, "limits").await?;
    if !store::delete(&mut *tx, project, r.id).await? {
        return Err(ApiError::not_found("limit"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::LimitDelete)
        .target("limit", LimitId::from_uuid(l.id))
        .before(deleted_json(&l))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    engine::forget(&state, project).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A limit set when a key is created: only tighter than\n\
    the member's and the project's.")]
pub struct KeyLimit {
    #[doc = "What it counts: `request_rate`, `token_rate`, `tool_call_rate` (tool calls\n\
        through the project's MCP portal, for every tool), `token_budget`, `spend_budget`,\n\
        `request_budget` (requests over a window), and for `period` `session` only\n\
        `tool_call_budget` (tool calls the models make in their replies) and `duration` (minutes\n\
        from a session's first request)."]
    #[schema(example = "spend_budget")]
    pub kind: String,
    #[doc = "One catalogue model, as `models` with one; send `model` or `models`, not both."]
    pub model: Option<CatalogueModelId>,
    #[doc = "Catalogue models whose requests it counts."]
    pub models: Option<Vec<CatalogueModelId>>,
    #[doc = "Providers whose requests it counts, by id; without `model`, `models` and\n\
        `providers` it counts every request."]
    pub providers: Option<Vec<String>>,
    #[doc = "`minute` for rates; `hour`, `day`, `week`, `month`, `total` or `session` for budgets.\n\
        `session` counts each agent session on its own: the chat requests a client names a\n\
        session for, such as Claude Code's `x-claude-code-session-id`, by the key and member\n\
        that sent them."]
    #[schema(example = "day")]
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
    #[schema(value_type = LimitAmount, example = "5")]
    #[serde(deserialize_with = "kaeso_core::limits::amount")]
    pub amount: Option<Decimal>,
    #[doc = "Hard (default) or soft."]
    pub hard: Option<bool>,
    #[doc = "Budget alert thresholds in percent; default 50, 80 and 100. Rate limits\n\
        have no alerts; leave `alert_thresholds` out."]
    pub alert_thresholds: Option<Vec<u8>>,
}

pub(crate) async fn key_limits(
    state: &AppState,
    tx: &mut kaeso_store::pg::Tx<'_>,
    (org, project): (Uuid, Uuid),
    key: Uuid,
    member: Option<Subject>,
    (specs, copied): (&[KeyLimit], bool),
    currency: &str,
) -> ApiResult<Vec<Limit>> {
    let (existing, above) = locked(&mut *tx, org, project).await?;
    let mut out: Vec<Limit> = Vec::new();
    for spec in specs {
        let req = LimitCreate {
            level: "key".into(),
            user: None,
            service_account: None,
            key: None,
            kind: spec.kind.clone(),
            model: spec.model,
            models: spec.models.clone(),
            providers: spec.providers.clone(),
            period: spec.period.clone(),
            rolling: spec.rolling,
            reset_hour: spec.reset_hour,
            week_starts_on: spec.week_starts_on.clone(),
            reset_day: spec.reset_day,
            measure: spec.measure.clone(),
            amount: spec.amount,
            hard: spec.hard,
            alert_thresholds: spec.alert_thresholds.clone(),
        };
        let l = limit_from(
            state,
            &mut *tx,
            (org, project),
            Subject::Key(key),
            &req,
            currency,
        )
        .await?;
        // A rotated key keeps every limit of the key it replaces, also two whose scopes became
        // the same as models left them: each is still enforced, and dropping one could loosen it.
        if !copied
            && out.iter().any(|o| {
                o.kind == l.kind
                    && o.scope.same(&l.scope)
                    && o.period == l.period
                    && o.rolling == l.rolling
                    && o.measure == l.measure
            })
        {
            return Err(ApiError::invalid(
                "limits",
                "Each kind, scope and period may appear once.",
            ));
        }
        check_hierarchy(state, &mut *tx, project, &l, (&existing, &above), member).await?;
        out.push(l);
    }
    Ok(out)
}

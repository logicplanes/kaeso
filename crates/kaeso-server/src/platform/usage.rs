use std::str::FromStr;

use axum::Json;
use axum::extract::State;
use kaeso_core::calendar::Zone;
use kaeso_core::cost::cost_from_raw;
use kaeso_core::id::{ApiKeyId, OrgId, ProjectId, ServiceAccountId, SourceId, UserId};
use kaeso_core::rights::{OrgRight, ProjectRight};
use kaeso_kpp::DialectId;
use kaeso_store::clickhouse::logs::{self as ch_logs, TimelineGroup};
use kaeso_store::pg::usage::{self as store, GroupBy, UsageGroup};
use kaeso_store::pg::zone_days::{Counted, counted};
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::pagination::List;
use super::validate::asked_zone;
use crate::platform::params::{Path, Query};
use crate::services::exchange_rates::{Money, amount_text};
use crate::state::AppState;

pub(crate) const USAGE_UNAVAILABLE: &str = "Usage is unavailable right now; try again shortly.";

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UsageQuery {
    #[doc = "First day (`YYYY-MM-DD`, of `time_zone`); default 30 days ago."]
    pub from: Option<String>,
    #[doc = "Last day (inclusive); default today. By `day`, at most 400 days\n\
        after `from`; other groupings take any period."]
    pub to: Option<String>,
    #[doc = "Whose days: `UTC` (default) or the `instance`'s."]
    #[param(example = "instance")]
    pub time_zone: Option<String>,
    #[doc = "`day` (default), `week` (Monday to Sunday, named by its Monday),\n\
        `month` (named by its first day), `model`, `provider`, `key`, `member`,\n\
        `route`, `billed_to` (the provider key that paid, `none` for requests no\n\
        provider was sent), `source` (the source that reported observed requests,\n\
        `gateway` for the gateway's own), or for orgs `project`. By `key`, a source's\n\
        requests group as `source:<id>`. A week or month that starts\n\
        before `from` or ends after `to` counts only the days in the period."]
    pub group_by: Option<String>,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UsageFilter {
    #[doc = "Only this model, as `provider/model` like the `key` of a row grouped\n\
        by `model`, such as `openai/gpt-5`; a model id without `/` matches it at\n\
        every provider."]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub model: Option<String>,
    #[doc = "Only this provider, such as `openai`."]
    #[param(value_type = Option<kaeso_core::provider::ProviderId>)]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub provider: Option<String>,
    #[doc = "Only this key: a key id, `playground` for the requests members made\n\
        in the console's Playground, or `source:<id>` for a source's requests."]
    pub key: Option<String>,
    #[doc = "Only this member: `user:<id>` or `service_account:<id>`."]
    pub member: Option<String>,
    #[doc = "Only this route, `<app format>:<provider format>:<provider>`, such as\n\
        `openai_responses:anthropic_messages:anthropic`."]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub route: Option<String>,
    #[doc = "Only what this provider key paid for: its id, or `none`."]
    pub billed_to: Option<String>,
    #[doc = "Only what this source reported: its id, or `gateway` for the gateway's own\n\
        requests."]
    pub source: Option<String>,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProjectFilter {
    #[doc = "Only this project."]
    pub project: Option<ProjectId>,
}

fn not_a_key(field: &str) -> ApiError {
    ApiError::invalid(
        field,
        format!("`{field}` must be a `key` that grouping by `{field}` returns."),
    )
}

impl UsageFilter {
    pub(super) fn parse(&self) -> ApiResult<store::Filter> {
        let model = self.model.as_deref().map(|m| match m.split_once('/') {
            Some((provider, id)) => store::Model {
                provider: Some(provider.to_owned()),
                id: id.to_owned(),
            },
            None => store::Model {
                provider: None,
                id: m.to_owned(),
            },
        });
        let mut source = match self.source.as_deref() {
            None => None,
            Some("gateway") => Some(Uuid::nil()),
            Some(s) => Some(
                s.parse::<SourceId>()
                    .map_err(|_| not_a_key("source"))?
                    .uuid(),
            ),
        };
        let key = match self.key.as_deref() {
            None => None,
            Some("playground") => Some(Uuid::nil()),
            Some(k) => match k.strip_prefix("source:") {
                Some(s) => {
                    let id = s.parse::<SourceId>().map_err(|_| not_a_key("key"))?.uuid();
                    if source.is_some_and(|other| other != id) {
                        return Err(not_a_key("key"));
                    }
                    source = Some(id);
                    None
                }
                None => Some(k.parse::<ApiKeyId>().map_err(|_| not_a_key("key"))?.uuid()),
            },
        };
        let member = match self.member.as_deref().map(|m| m.split_once(':')) {
            None => None,
            Some(Some(("user", id))) => Some(store::Member::User(
                id.parse::<UserId>()
                    .map_err(|_| not_a_key("member"))?
                    .uuid(),
            )),
            Some(Some(("service_account", id))) => Some(store::Member::ServiceAccount(
                id.parse::<ServiceAccountId>()
                    .map_err(|_| not_a_key("member"))?
                    .uuid(),
            )),
            Some(_) => return Err(not_a_key("member")),
        };
        let route = match self.route.as_deref() {
            None => None,
            Some(r) => match r.split(':').collect::<Vec<_>>().as_slice() {
                [ingress, egress, provider] => Some(store::Route {
                    ingress_dialect: (*ingress).to_owned(),
                    egress_dialect: (*egress).to_owned(),
                    provider: (*provider).to_owned(),
                }),
                _ => return Err(not_a_key("route")),
            },
        };
        let billed_to = match self.billed_to.as_deref() {
            None => None,
            Some("none") => Some(Uuid::nil()),
            Some(k) => Some(
                k.parse::<kaeso_core::id::CredentialId>()
                    .map_err(|_| not_a_key("billed_to"))?
                    .uuid(),
            ),
        };
        Ok(store::Filter {
            billed_to,
            source,
            provider: self
                .provider
                .as_deref()
                .map(super::logs::provider_filter)
                .transpose()?,
            model,
            key,
            member,
            route,
        })
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Usage of one group.")]
pub struct UsageRow {
    #[doc = "The day, the Monday of the week, the first day of the month,\n\
        `provider/model`, provider, key id (`playground` for the requests members\n\
        made in the console's Playground, `source:<id>` for the requests a source\n\
        reported; neither has a key), member (`user:<id>` or\n\
        `service_account:<id>`), route (`<app format>:<provider format>:<provider>`,\n\
        such as `openai_responses:anthropic_messages:anthropic`; both formats are\n\
        empty for requests made before Kaeso recorded them, and the provider\n\
        format for requests refused before a provider was chosen), or project\n\
        id. The filter of the same name takes it as it is."]
    pub key: String,
    #[doc = "By `model`, the model's name in KPMR, such as `Gemini 4 Carbon`; a model id\n\
        logged with a setting at its end, such as `gemini-4-carbon-high`, has the\n\
        name of the model it stands for and the setting: `Gemini 4 Carbon (high)`.\n\
        `null` for models KPMR doesn't know and for every other grouping."]
    #[schema(example = "Gemini 4 Carbon")]
    pub name: Option<String>,
    #[doc = "Model requests of the group, made with a key, from the Playground or\n\
        reported by a source: every one, the gateway's own refusals (limits,\n\
        unknown models, capability checks) included."]
    pub requests: u64,
    #[doc = "Of those, the ones answered with a status of 400 or above, the\n\
        gateway's own refusals and streams that failed after their headers\n\
        included."]
    pub errors: u64,
    #[doc = "Uncached input tokens."]
    pub input_tokens: u64,
    #[doc = "Output tokens."]
    pub output_tokens: u64,
    #[doc = "Cache reads."]
    pub cache_read_tokens: u64,
    #[doc = "Cache writes."]
    pub cache_write_tokens: u64,
    #[doc = "Reasoning tokens."]
    pub reasoning_tokens: u64,
    #[doc = "The share of the input read from the cache, from 0 to 1: cache reads\n\
        over uncached input, cache reads and cache writes together; `null` for\n\
        a group without input and for routes to or from `openai_embeddings` or\n\
        `gemini_embeddings`, which never cache."]
    pub cache_hit_rate: Option<f64>,
    #[doc = "Cost in USD; `null` without the right to see costs."]
    #[schema(value_type = Option<String>)]
    pub cost: Option<String>,
    #[doc = "`cost` in `currency`: each day's spend at that day's ECB rate, days\n\
        before the install's first rates at the latest; the same as `cost`\n\
        in USD, and `null` when `cost` is."]
    #[schema(value_type = Option<String>, example = "11.32")]
    pub converted_cost: Option<String>,
    #[doc = "The organization's currency, which `converted_cost` is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "Whose days: `UTC` also while the instance's are being counted."]
    #[schema(example = "UTC")]
    pub time_zone: String,
    #[doc = "Tool calls through the project's MCP portals, refusals included. Counted by\n\
        day and project, so 0 when grouped or filtered by model, provider, key,\n\
        member or route."]
    pub tool_calls: u64,
    #[doc = "Of those, the ones refused or failed."]
    pub tool_call_errors: u64,
    #[doc = "Requests whose cost is unknown: their model has no price for what they\n\
        made or heard, such as a video model without a price per clip. `cost` leaves\n\
        them out."]
    pub unpriced: u64,
    #[doc = "What the group's media requests made or heard."]
    pub media: UsageMedia,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(description = "What a usage group's media requests made or heard.")]
pub struct UsageMedia {
    #[doc = "Images made."]
    pub images: u64,
    #[doc = "Characters of text spoken."]
    pub characters: u64,
    #[doc = "Milliseconds of audio made or transcribed."]
    pub audio_ms: u64,
    #[doc = "Videos made, counted when their jobs end."]
    pub videos: u64,
    #[doc = "Milliseconds of video made."]
    pub video_ms: u64,
}

impl UsageMedia {
    pub(super) fn of(sums: &kaeso_store::pg::limits::MediaSums) -> UsageMedia {
        UsageMedia {
            images: count(sums.images),
            characters: count(sums.characters),
            audio_ms: count(sums.audio_ms),
            videos: count(sums.videos),
            video_ms: count(sums.video_ms),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ids {
    Plain,
    Project,
    Key,
    Member,
    Credential,
    Source,
}

pub(super) fn ids_of(group: GroupBy) -> Ids {
    match group {
        GroupBy::Day
        | GroupBy::Week
        | GroupBy::Month
        | GroupBy::Model
        | GroupBy::Provider
        | GroupBy::Route => Ids::Plain,
        GroupBy::Project => Ids::Project,
        GroupBy::Key => Ids::Key,
        GroupBy::Member => Ids::Member,
        GroupBy::BilledTo => Ids::Credential,
        GroupBy::Source => Ids::Source,
    }
}

pub(super) fn public_key(ids: Ids, key: String) -> String {
    let id = |s: &str| Uuid::parse_str(s).ok();
    match ids {
        Ids::Plain => key,
        Ids::Project => id(&key).map_or(key, |u| ProjectId::from_uuid(u).to_string()),
        Ids::Key => match (id(&key), key.strip_prefix("source:").and_then(id)) {
            (_, Some(s)) => format!("source:{}", SourceId::from_uuid(s)),
            (Some(u), _) if u.is_nil() => "playground".to_owned(),
            (Some(u), _) => ApiKeyId::from_uuid(u).to_string(),
            (None, None) => key,
        },
        Ids::Source => match id(&key) {
            Some(u) if u.is_nil() => "gateway".to_owned(),
            Some(u) => SourceId::from_uuid(u).to_string(),
            None => key,
        },
        Ids::Credential => match id(&key) {
            Some(u) if u.is_nil() => "none".to_owned(),
            Some(u) => kaeso_core::id::CredentialId::from_uuid(u).to_string(),
            None => key,
        },
        Ids::Member => match key.split_once(':') {
            Some(("user", rest)) => {
                id(rest).map_or(key.clone(), |u| format!("user:{}", UserId::from_uuid(u)))
            }
            Some(("service_account", rest)) => id(rest).map_or(key.clone(), |u| {
                format!("service_account:{}", ServiceAccountId::from_uuid(u))
            }),
            _ => key,
        },
    }
}

/// What `public_key` was made from. A name that stands for no id stays as it is, which no group has.
pub(super) fn stored_key(ids: Ids, key: &str) -> String {
    fn id<T: FromStr>(s: &str, uuid: impl Fn(&T) -> Uuid) -> Option<String> {
        s.parse().ok().map(|id| uuid(&id).to_string())
    }
    let none = || Some(Uuid::nil().to_string());
    let source = |s: &str| id(s, SourceId::uuid);
    match (ids, key) {
        (Ids::Plain, _) => None,
        (Ids::Project, _) => id(key, ProjectId::uuid),
        (Ids::Key, "playground") | (Ids::Source, "gateway") | (Ids::Credential, "none") => none(),
        (Ids::Key, _) => match key.strip_prefix("source:") {
            Some(s) => source(s).map(|u| format!("source:{u}")),
            None => id(key, ApiKeyId::uuid),
        },
        (Ids::Source, _) => source(key),
        (Ids::Credential, _) => id(key, kaeso_core::id::CredentialId::uuid),
        (Ids::Member, _) => match key.split_once(':') {
            Some(("user", s)) => id(s, UserId::uuid).map(|u| format!("user:{u}")),
            Some(("service_account", s)) => {
                id(s, ServiceAccountId::uuid).map(|u| format!("service_account:{u}"))
            }
            _ => None,
        },
    }
    .unwrap_or_else(|| key.to_owned())
}

// Embeddings and rerank requests have no prompt cache, so their routes have no hit rate.
fn embedding_route(group: GroupBy, key: &str) -> bool {
    let embeddings = [DialectId::OpenAiEmbeddings, DialectId::GeminiEmbeddings]
        .into_iter()
        .chain(kaeso_core::catalogue::RERANK)
        .map(DialectId::as_str)
        .collect::<Vec<_>>();
    group == GroupBy::Route
        && key
            .split(':')
            .take(2)
            .any(|format| embeddings.contains(&format))
}

fn cache_hit_rate(group: GroupBy, r: &UsageGroup) -> Option<f64> {
    if embedding_route(group, &r.key) {
        return None;
    }
    let input = count(r.input_tokens)
        .saturating_add(count(r.cache_read_tokens))
        .saturating_add(count(r.cache_write_tokens));
    (input > 0).then(|| count(r.cache_read_tokens) as f64 / input as f64)
}

pub(super) fn count(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

pub(super) fn parse_day(field: &str, s: Option<&str>, default: Date) -> ApiResult<Date> {
    match s {
        None => Ok(default),
        Some(s) => {
            let format = time::macros::format_description!("[year]-[month]-[day]");
            Date::parse(s, &format).map_err(|_| {
                ApiError::invalid(field, format!("`{field}` must be a date, YYYY-MM-DD."))
            })
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Scope {
    pub org: Uuid,
    pub project: Option<Uuid>,
    pub org_wide: bool,
    pub costs: bool,
}

impl Scope {
    pub(super) fn narrowed(self, filter: &ProjectFilter) -> Scope {
        Scope {
            project: self.project.or(filter.project.map(|p| p.uuid())),
            ..self
        }
    }
}

pub(super) fn grouping(field: &str, name: &str, org_wide: bool) -> ApiResult<GroupBy> {
    Ok(match name {
        "day" => GroupBy::Day,
        "week" => GroupBy::Week,
        "month" => GroupBy::Month,
        "model" => GroupBy::Model,
        "provider" => GroupBy::Provider,
        "key" => GroupBy::Key,
        "member" => GroupBy::Member,
        "route" => GroupBy::Route,
        "billed_to" => GroupBy::BilledTo,
        "source" => GroupBy::Source,
        "project" if org_wide => GroupBy::Project,
        _ => {
            return Err(ApiError::invalid(
                field,
                if org_wide {
                    "Use `project`, `billed_to` or what a project's usage groups by, such as `day`."
                } else {
                    "Use a grouping the usage API lists, such as `day`, `model`, `key` or `source`."
                },
            ));
        }
    })
}

async fn usage(
    state: &AppState,
    ctx: &Ctx,
    scope: Scope,
    q: &UsageQuery,
    f: &UsageFilter,
) -> ApiResult<Json<List<UsageRow>>> {
    let zone = asked_days(state, q.time_zone.as_deref()).await?;
    let today = zone.zone.date(ctx.now);
    let to = parse_day("to", q.to.as_deref(), today)?;
    let from = parse_day("from", q.from.as_deref(), today - time::Duration::days(30))?;
    if from > to {
        return Err(ApiError::invalid(
            "from",
            "`from` must be on or before `to`.",
        ));
    }
    let group = grouping(
        "group_by",
        q.group_by.as_deref().unwrap_or("day"),
        scope.org_wide,
    )?;
    if group == GroupBy::Day && (to - from).whole_days() > 400 {
        return Err(ApiError::invalid(
            "from",
            "By day, `from` and `to` are at most 400 days apart; use `week` or `month`.",
        ));
    }
    let filter = f.parse()?;
    let money = Money::of(state, &ctx.org()?.org.currency);
    let rows = rows(
        state,
        UsageOf {
            org: scope.org,
            project: scope.project,
            costs: scope.costs,
        },
        &zone,
        (from, to),
        group,
        &filter,
        &money,
    )
    .await?;
    Ok(Json(List::complete(rows)))
}

/// Whose usage, and whether with costs.
pub(crate) struct UsageOf {
    pub org: Uuid,
    pub project: Option<Uuid>,
    pub costs: bool,
}

/// The usage rows of an org or one of its projects, as the usage endpoints return them;
/// `costs` false leaves every cost out; `money` converts each cost into the org's currency.
pub(crate) async fn rows(
    state: &AppState,
    UsageOf {
        org,
        project,
        costs,
    }: UsageOf,
    zone: &Counted,
    (from, to): (Date, Date),
    group: GroupBy,
    filter: &store::Filter,
    money: &Money,
) -> ApiResult<Vec<UsageRow>> {
    let days = (zone.days(), from, to);
    let rows = store::usage(&state.pg, org, project, days, group, filter)
        .await
        .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))?;
    let tools = store::tool_usage(&state.pg, org, project, days, group, filter)
        .await
        .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))?;
    let ids = ids_of(group);
    let loaded = (group == GroupBy::Model).then(|| state.kpmr.current());
    let name = |key: &str| {
        let (provider, model) = key.split_once('/')?;
        loaded.as_ref()?.snapshot.display_name(provider, model)
    };
    let mut merged: std::collections::BTreeMap<String, UsageRow> = rows
        .into_iter()
        .map(|r| {
            let row = UsageRow {
                cache_hit_rate: cache_hit_rate(group, &r),
                name: name(&r.key),
                key: public_key(ids, r.key.clone()),
                requests: count(r.requests),
                errors: count(r.errors),
                input_tokens: count(r.input_tokens),
                output_tokens: count(r.output_tokens),
                cache_read_tokens: count(r.cache_read_tokens),
                cache_write_tokens: count(r.cache_write_tokens),
                reasoning_tokens: count(r.reasoning_tokens),
                cost: costs.then(|| r.cost.normalize().to_string()),
                converted_cost: None,
                currency: money.code.clone(),
                time_zone: zone.zone.name().to_owned(),
                tool_calls: 0,
                tool_call_errors: 0,
                unpriced: count(r.media.unpriced),
                media: UsageMedia::of(&r.media),
            };
            (r.key, row)
        })
        .collect();
    for t in tools {
        let row = merged.entry(t.key.clone()).or_insert_with(|| UsageRow {
            name: name(&t.key),
            key: public_key(ids, t.key.clone()),
            requests: 0,
            errors: 0,
            input_tokens: 0,
            output_tokens: 0,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cache_hit_rate: None,
            cost: costs.then(|| "0".to_owned()),
            converted_cost: None,
            currency: money.code.clone(),
            time_zone: zone.zone.name().to_owned(),
            tool_calls: 0,
            tool_call_errors: 0,
            unpriced: 0,
            media: UsageMedia::default(),
        });
        row.tool_calls = count(t.calls);
        row.tool_call_errors = count(t.errors);
    }
    if costs && money.is_usd() {
        for row in merged.values_mut() {
            row.converted_cost.clone_from(&row.cost);
        }
    } else if costs {
        let by_day = store::costs_by_day(&state.pg, org, project, days, group, filter)
            .await
            .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))?;
        let mut sums: std::collections::BTreeMap<String, rust_decimal::Decimal> =
            std::collections::BTreeMap::new();
        for (key, day, cost) in by_day {
            let converted = money.on(cost, day).unwrap_or_default();
            *sums.entry(key).or_default() += converted;
        }
        for (key, row) in &mut merged {
            row.converted_cost = Some(amount_text(sums.get(key).copied().unwrap_or_default()));
        }
    }
    Ok(merged.into_values().collect())
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/usage",
    summary = "The org's usage by day, week, month, model, provider, key, member, route or project.",
    description = "Requests (refusals included), errors, tokens, cost and MCP tool calls\n\
    across the org's projects, from daily totals that reach back to the first\n\
    request (`usage/span`) and never expire; days are `time_zone`'s. One row per group of\n\
    `group_by`, sorted by `key`; groups without usage are left out. Every filter\n\
    takes a `key` as its grouping returns it, so filters and groupings combine:\n\
    `group_by=day&model=openai/gpt-5&key=key_…` is the daily usage of one model\n\
    through one key. `cost` is in USD, `converted_cost` in the org's `currency`;\n\
    both are `null` without `costs.org.view`. For\n\
    minutes, hours, latency or error kinds use `usage/timeline`; for single\n\
    requests, a project's `logs`.",
    tag = "orgs",
    params(("org" = OrgId, Path), UsageQuery, UsageFilter, ProjectFilter),
    responses((status = 200, body = List<UsageRow>))
)]
pub async fn org(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
    Query(q): Query<UsageQuery>,
    Query(f): Query<UsageFilter>,
    Query(p): Query<ProjectFilter>,
) -> ApiResult<Json<List<UsageRow>>> {
    let scope = org_scope(&ctx)?.narrowed(&p);
    usage(&state, &ctx, scope, &q, &f).await
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/usage",
    summary = "The project's usage by day, week, month, model, provider, key, member or route.",
    description = "Requests (refusals included), errors, tokens, cost and MCP tool calls\n\
    of the project, from daily totals that reach back to the first request\n\
    (`usage/span`) and never expire; days are `time_zone`'s. One row per group of\n\
    `group_by`, sorted by `key`; groups without usage are left out. Every filter\n\
    takes a `key` as its grouping returns it, so filters and groupings combine:\n\
    `group_by=day&model=openai/gpt-5&key=key_…` is the daily usage of one model\n\
    through one key. `cost` is in USD, `converted_cost` in the org's `currency`;\n\
    both are `null` without `costs.view`. For\n\
    minutes, hours, latency or error kinds use `usage/timeline`; for single\n\
    requests, `logs`.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), UsageQuery, UsageFilter),
    responses((status = 200, body = List<UsageRow>))
)]
pub async fn project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(q): Query<UsageQuery>,
    Query(f): Query<UsageFilter>,
) -> ApiResult<Json<List<UsageRow>>> {
    usage(&state, &ctx, project_scope(&ctx)?, &q, &f).await
}

pub(super) fn org_scope(ctx: &Ctx) -> ApiResult<Scope> {
    let scope = ctx.org()?;
    Ok(Scope {
        org: scope.org.id,
        project: None,
        org_wide: true,
        costs: scope.rights.contains(OrgRight::CostsOrgView),
    })
}

pub(super) fn project_scope(ctx: &Ctx) -> ApiResult<Scope> {
    let scope = ctx.project()?;
    Ok(Scope {
        org: scope.project.org_id,
        project: Some(scope.project.id),
        org_wide: false,
        costs: scope.rights.contains(ProjectRight::CostsView),
    })
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The days with usage.")]
pub struct UsageSpan {
    #[doc = "The first day with usage (`YYYY-MM-DD`); `null` before the first\n\
        request. \"All time\" starts here."]
    pub first_day: Option<String>,
    #[doc = "The last day with usage; `null` before the first request."]
    pub last_day: Option<String>,
    #[doc = "Whose days, as in `usage`."]
    #[schema(example = "UTC")]
    pub time_zone: String,
    #[doc = "The first day counted in `time_zone`; `null` when all are."]
    pub time_zone_since: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SpanQuery {
    #[doc = "Whose days: `UTC` (default) or the `instance`'s."]
    #[param(example = "instance")]
    pub time_zone: Option<String>,
}

/// The days usage is asked for by. While the instance's own aren't all counted, those of UTC.
pub(super) async fn asked_days(state: &AppState, time_zone: Option<&str>) -> ApiResult<Counted> {
    if asked_zone(state, time_zone).await? == Zone::default() {
        return Ok(Counted::default());
    }
    Ok(counted(&state.pg).await?)
}

async fn span(
    state: &AppState,
    org: Uuid,
    project: Option<Uuid>,
    q: &SpanQuery,
) -> ApiResult<Json<UsageSpan>> {
    let zone = asked_days(state, q.time_zone.as_deref()).await?;
    let span = store::span(&state.pg, org, project, zone.days())
        .await
        .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))?;
    Ok(Json(UsageSpan {
        first_day: span.map(|(first, _)| first.to_string()),
        last_day: span.map(|(_, last)| last.to_string()),
        time_zone: zone.zone.name().to_owned(),
        time_zone_since: zone.whole_since.map(|d| d.to_string()),
    }))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/usage/span",
    summary = "The first and last day with usage across the org's projects.",
    tag = "orgs",
    params(("org" = OrgId, Path), SpanQuery),
    responses((status = 200, body = UsageSpan))
)]
pub async fn org_span(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
    Query(q): Query<SpanQuery>,
) -> ApiResult<Json<UsageSpan>> {
    let scope = ctx.org()?;
    span(&state, scope.org.id, None, &q).await
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/usage/span",
    summary = "The first and last day with usage in the project.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), SpanQuery),
    responses((status = 200, body = UsageSpan))
)]
pub async fn project_span(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(q): Query<SpanQuery>,
) -> ApiResult<Json<UsageSpan>> {
    let scope = ctx.project()?;
    span(&state, scope.project.org_id, Some(scope.project.id), &q).await
}

const MINUTE_SPAN: time::Duration = time::Duration::days(2);
const HOUR_SPAN: time::Duration = time::Duration::days(62);
const MOST_TOP: u32 = 50;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TimelineQuery {
    #[doc = "Start (RFC 3339, inclusive); default 24 hours before `to`."]
    pub from: Option<String>,
    #[doc = "End (RFC 3339, exclusive); default now."]
    pub to: Option<String>,
    #[doc = "`minute` (at most 2 days) or `hour` (at most 62 days); default the finest\n\
        that fits."]
    pub step: Option<String>,
    #[doc = "Whose hours: `UTC` (default) or the `instance`'s."]
    pub time_zone: Option<String>,
    #[doc = "A bucket per step and `model`, `provider`, `key`, `member`, `route`,\n\
        `error_kind` (the request log's, empty for requests that succeeded),\n\
        `client` (the client app the user agent names, empty without one), `alias`\n\
        (empty for requests that named a model), `endpoint`, `status` (the HTTP status),\n\
        `response_cache` (`hit`, `miss` or `bypass`, empty where the cache was off),\n\
        `source` (`gateway` for the gateway's own requests), `client_session` (the\n\
        session a client app such as Claude Code named, empty without one),\n\
        `repository` (the repository a coding tool worked in, empty without one),\n\
        `branch` (as `repository:branch`, empty without a branch), `group` (the groups\n\
        the person who sent it was in, by id; a request counts toward each, and empty\n\
        for none), or for orgs `project`; default one bucket per step. The request log filters\n\
        `status` and `response_cache` narrow a bucket down to its requests."]
    pub group_by: Option<String>,
    #[doc = "With `group_by`, only the groups with the most requests in the whole\n\
        range, 1 to 50."]
    #[param(minimum = 1, maximum = 50)]
    pub top: Option<u32>,
    #[doc = "Only failed (`true`) or successful (`false`) requests."]
    pub failed: Option<bool>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "The requests of one minute or hour, and of one group with `group_by`, from the request log."
)]
pub struct TimelineBucket {
    #[doc = "The minute or hour it starts at (RFC 3339, UTC)."]
    pub start: String,
    #[doc = "The group, as usage grouped the same way names it; `null` without\n\
        `group_by`."]
    pub key: Option<String>,
    #[doc = "Model requests that started in it, refusals included."]
    pub requests: u64,
    #[doc = "Of those, the ones answered with a status of 400 or above."]
    pub errors: u64,
    #[doc = "Uncached input tokens."]
    pub input_tokens: u64,
    #[doc = "Output tokens."]
    pub output_tokens: u64,
    #[doc = "Cache reads."]
    pub cache_read_tokens: u64,
    #[doc = "Cache writes."]
    pub cache_write_tokens: u64,
    #[doc = "Reasoning tokens."]
    pub reasoning_tokens: u64,
    #[doc = "Cost in USD; `null` without the right to see costs."]
    #[schema(value_type = Option<String>)]
    pub cost: Option<String>,
    #[doc = "`cost` in `currency`, at the ECB rate of the bucket's day; the same as\n\
        `cost` in USD, and `null` when `cost` is."]
    #[schema(value_type = Option<String>, example = "0.42")]
    pub converted_cost: Option<String>,
    #[doc = "The organization's currency, which `converted_cost` is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "The median total time of its requests, in milliseconds; `null` when none has a\n\
        known time, such as observed requests whose source sends no timing."]
    pub duration_p50_ms: Option<u32>,
    #[doc = "The 95th percentile of the total time of its requests, in milliseconds; `null`\n\
        when none has a known time."]
    pub duration_p95_ms: Option<u32>,
    #[doc = "The longest total time of its requests, in milliseconds; `null` when none has a\n\
        known time."]
    pub duration_max_ms: Option<u32>,
    #[doc = "The median time to the provider's first byte, in milliseconds; `null`\n\
        when no request reached a provider, such as refusals and cache hits."]
    pub ttfb_p50_ms: Option<u32>,
    #[doc = "The 95th percentile of the time to the provider's first byte, in\n\
        milliseconds; `null` when no request reached a provider."]
    pub ttfb_p95_ms: Option<u32>,
}

fn parse_instant(
    field: &str,
    s: Option<&str>,
    default: time::OffsetDateTime,
) -> ApiResult<time::OffsetDateTime> {
    match s {
        None => Ok(default),
        Some(s) => time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
            .map_err(|_| {
                ApiError::invalid(
                    field,
                    format!("`{field}` must be a time such as 2026-10-01T00:00:00Z."),
                )
            }),
    }
}

fn millis(quantiles: &[f64], at: usize) -> Option<u32> {
    let q = *quantiles.get(at)?;
    q.is_finite().then(|| q.round() as u32)
}

fn timeline_ids(group: Option<TimelineGroup>) -> Ids {
    match group {
        Some(TimelineGroup::Project) => Ids::Project,
        Some(TimelineGroup::Key) => Ids::Key,
        Some(TimelineGroup::Member) => Ids::Member,
        Some(TimelineGroup::Source) => Ids::Source,
        _ => Ids::Plain,
    }
}

async fn timeline(
    state: &AppState,
    ctx: &Ctx,
    scope: Scope,
    q: &TimelineQuery,
    f: &UsageFilter,
) -> ApiResult<Json<List<TimelineBucket>>> {
    let to = parse_instant("to", q.to.as_deref(), ctx.now)?;
    let from = parse_instant("from", q.from.as_deref(), to - time::Duration::days(1))?;
    if from >= to {
        return Err(ApiError::invalid("from", "`from` must be before `to`."));
    }
    let span = to - from;
    let (step, most) = match q.step.as_deref() {
        Some("minute") => (60, MINUTE_SPAN),
        Some("hour") => (3600, HOUR_SPAN),
        None if span <= MINUTE_SPAN => (60, MINUTE_SPAN),
        None => (3600, HOUR_SPAN),
        Some(_) => return Err(ApiError::invalid("step", "Use `minute` or `hour`.")),
    };
    let zone = asked_zone(state, q.time_zone.as_deref()).await?;
    if span > most {
        return Err(ApiError::invalid(
            "from",
            if step == 60 {
                "By minute, `from` and `to` are at most 2 days apart; use `hour`."
            } else {
                "By hour, `from` and `to` are at most 62 days apart; use the daily usage."
            },
        ));
    }
    let group = match q.group_by.as_deref() {
        None => None,
        Some("model") => Some(TimelineGroup::Model),
        Some("provider") => Some(TimelineGroup::Provider),
        Some("key") => Some(TimelineGroup::Key),
        Some("member") => Some(TimelineGroup::Member),
        Some("route") => Some(TimelineGroup::Route),
        Some("error_kind") => Some(TimelineGroup::ErrorKind),
        Some("client") => Some(TimelineGroup::Client),
        Some("alias") => Some(TimelineGroup::Alias),
        Some("endpoint") => Some(TimelineGroup::Endpoint),
        Some("status") => Some(TimelineGroup::Status),
        Some("response_cache") => Some(TimelineGroup::ResponseCache),
        Some("source") => Some(TimelineGroup::Source),
        Some("client_session") => Some(TimelineGroup::ClientSession),
        Some("repository") => Some(TimelineGroup::Repository),
        Some("branch") => Some(TimelineGroup::Branch),
        Some("group") => Some(TimelineGroup::Group),
        Some("project") if scope.org_wide => Some(TimelineGroup::Project),
        Some(_) => {
            return Err(ApiError::invalid(
                "group_by",
                if scope.org_wide {
                    "Group by `project` or a field of the request log, such as `model` or `status`."
                } else {
                    "Group by a field of the request log, such as `model`, `status` or `response_cache`."
                },
            ));
        }
    };
    if q.top.is_some_and(|n| !(1..=MOST_TOP).contains(&n)) {
        return Err(ApiError::invalid("top", "`top` is out of range."));
    }
    let query = ch_logs::Timeline {
        project: scope.project,
        filter: f.parse()?,
        failed: q.failed,
        group,
        top: q.top,
        ahead: zone.local(from).offset().whole_seconds(),
    };
    let rows = ch_logs::timeline(
        super::logs::log_store(state)?,
        scope.org,
        from,
        to,
        step,
        &query,
    )
    .await
    .map_err(super::logs::unavailable)?;
    let format = time::format_description::well_known::Rfc3339;
    let ids = timeline_ids(group);
    let money = Money::of(state, &ctx.org()?.org.currency);
    let mut buckets: Vec<TimelineBucket> = rows
        .into_iter()
        .filter_map(|r| {
            let at = time::OffsetDateTime::from_unix_timestamp(r.start_unix).ok()?;
            let start = at.format(&format).ok()?;
            let reached = r.with_ttfb > 0;
            let timed = r.timed > 0;
            let cost = scope.costs.then(|| cost_from_raw(r.cost));
            Some(TimelineBucket {
                start,
                key: group.map(|_| public_key(ids, r.key)),
                requests: r.requests,
                errors: r.errors,
                input_tokens: r.input_tokens,
                output_tokens: r.output_tokens,
                cache_read_tokens: r.cache_read_tokens,
                cache_write_tokens: r.cache_write_tokens,
                reasoning_tokens: r.reasoning_tokens,
                cost: cost.map(|c| c.normalize().to_string()),
                converted_cost: cost.and_then(|c| money.text_on(c, at.date())),
                currency: money.code.clone(),
                duration_p50_ms: timed.then(|| millis(&r.duration, 0).unwrap_or(r.duration_max)),
                duration_p95_ms: timed.then(|| millis(&r.duration, 1).unwrap_or(r.duration_max)),
                duration_max_ms: timed.then_some(r.duration_max),
                ttfb_p50_ms: millis(&r.ttfb, 0).filter(|_| reached),
                ttfb_p95_ms: millis(&r.ttfb, 1).filter(|_| reached),
            })
        })
        .collect();
    buckets.sort_by(|a, b| (&a.start, &a.key).cmp(&(&b.start, &b.key)));
    Ok(Json(List::complete(buckets)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/usage/timeline",
    summary = "The org's requests and latency by minute or hour, from the request log.",
    description = "A bucket per `step` (a minute or an hour) with the requests that\n\
    started in it across the org's projects: requests, errors, tokens, cost, and\n\
    latency in milliseconds (`duration_*` for the whole request, `ttfb_*` to the\n\
    provider's first byte; percentiles are estimates in buckets of\n\
    more than 8,192 requests). Steps without requests are left out. It reads the\n\
    request log, so it reaches back only as far as the org keeps metadata; for\n\
    longer periods use `usage`. It takes the filters of `usage` plus `failed`;\n\
    with `group_by` there is a bucket per step and group, `key` naming the group\n\
    as `usage` does. `cost` is in USD,\n\
    `converted_cost` in the org's `currency`; both are `null` without\n\
    `costs.org.view`.",
    tag = "orgs",
    params(("org" = OrgId, Path), TimelineQuery, UsageFilter, ProjectFilter),
    responses((status = 200, body = List<TimelineBucket>))
)]
pub async fn org_timeline(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
    Query(q): Query<TimelineQuery>,
    Query(f): Query<UsageFilter>,
    Query(p): Query<ProjectFilter>,
) -> ApiResult<Json<List<TimelineBucket>>> {
    let scope = org_scope(&ctx)?.narrowed(&p);
    timeline(&state, &ctx, scope, &q, &f).await
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/usage/timeline",
    summary = "The project's requests and latency by minute or hour, from the request log.",
    description = "A bucket per `step` (a minute or an hour) with the project's\n\
    requests that started in it: requests, errors, tokens, cost, and latency in\n\
    milliseconds (`duration_*` for the whole request, `ttfb_*` to the provider's\n\
    first byte; percentiles are estimates in buckets of more than\n\
    8,192 requests). Steps without requests are left out. It reads the request\n\
    log, so it reaches back only as far as the org keeps metadata; for longer\n\
    periods use `usage`. It takes the filters of `usage` plus `failed`; with\n\
    `group_by` there is a bucket per step and group, `key` naming the group as\n\
    `usage` does. `cost` is in USD,\n\
    `converted_cost` in the org's `currency`; both are `null` without\n\
    `costs.view`.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), TimelineQuery, UsageFilter),
    responses((status = 200, body = List<TimelineBucket>))
)]
pub async fn project_timeline(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(q): Query<TimelineQuery>,
    Query(f): Query<UsageFilter>,
) -> ApiResult<Json<List<TimelineBucket>>> {
    timeline(&state, &ctx, project_scope(&ctx)?, &q, &f).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_groups_name_leads_back_to_the_key_it_is_stored_by() {
        let id = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
        let nil = Uuid::nil().to_string();
        for (ids, key) in [
            (Ids::Plain, "openai/gpt-5".to_owned()),
            (Ids::Project, id.to_owned()),
            (Ids::Key, id.to_owned()),
            (Ids::Key, nil.clone()),
            (Ids::Key, format!("source:{id}")),
            (Ids::Source, id.to_owned()),
            (Ids::Source, nil.clone()),
            (Ids::Credential, id.to_owned()),
            (Ids::Credential, nil),
            (Ids::Member, format!("user:{id}")),
            (Ids::Member, format!("service_account:{id}")),
            (Ids::Member, String::new()),
        ] {
            let name = public_key(ids, key.clone());
            assert!(ids == Ids::Plain || key.is_empty() || name != key);
            assert_eq!(stored_key(ids, &name), key);
        }
        assert_eq!(stored_key(Ids::Project, "checkout"), "checkout");
    }
}

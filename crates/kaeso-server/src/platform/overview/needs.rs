use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Display;
use std::sync::Arc;

use kaeso_core::id::{
    ApiKeyId, CatalogueModelId, CredentialId, GroupId, LimitId, McpServerId, ProjectId,
    ServiceAccountId, UserId, WebhookId,
};
use kaeso_core::kpmr;
use kaeso_core::limits::window::{Past as Window, Since};
use kaeso_core::limits::{Kind, Limit, Period, Subject};
use kaeso_core::rights::{OrgRight, OrgRights, ProjectRight, ProjectRights};
use kaeso_core::usual::median;
use kaeso_store::StoreError;
use kaeso_store::clickhouse::logs::{self as log, Stretch};
use kaeso_store::pg::limits::{self as limit_store, LimitRow};
use kaeso_store::pg::needs::{self as store, Hour};
use kaeso_store::pg::zone_days;
use rust_decimal::Decimal;
use serde::Serialize;
use time::{Date, Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{LOG_DEADLINE, PastDays, Place, Scope, past};
use crate::platform::access::{Ctx, rights_by_project};
use crate::platform::error::ApiResult;
use crate::platform::orgs::credentials::AuthErrorView;
use crate::platform::projects::limits::{amount_text, figure};
use crate::services::credentials::NO_API_ACCESS;
use crate::services::exchange_rates::{self, Money};
use crate::services::limits as engine;
use crate::state::AppState;

const MOST_ROWS: usize = 50;
const MOST_PROJECTS: usize = 10;

// A provider's shutdown is worth a row from when Kaeso's first email about it goes out.
const MODEL_DAYS: i64 = 30;
const CALLED_DAYS: i64 = 30;
const KEY_DAYS: i64 = 7;

const NEARLY_USED: i64 = 90;
const WORTH_A_LOOK: i64 = 75;
const TOTAL_DAYS: i64 = 30;
const PACE_DAYS: i64 = 7;

const FEWEST_FAILED: i64 = 20;
const ONE_IN: i64 = 10;
const TIMES_USUAL: i64 = 3;

// Budgets whose use is read from the database, as Valkey has lost their counters: more of them than
// this would keep the page waiting.
const READ_AGAIN: usize = 100;
const AT_ONCE: usize = 4;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "What waits for somebody, the most urgent first.")]
pub struct OverviewNeeds {
    #[doc = "At most 50, one per key, budget, model or other thing: what fails now, then what\n\
        will, the soonest first, then what waits for an answer, the oldest first, then what is\n\
        over."]
    pub data: Vec<OverviewNeed>,
    #[doc = "How many there are, the ones left out of `data` included."]
    pub total: u64,
    #[doc = "The kinds that couldn't be read just now, so `data` may lack some of them; empty when\n\
        everything was."]
    pub missing: Vec<OverviewNeedKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "How urgent it is.")]
pub enum OverviewUrgency {
    #[doc = "Requests fail because of it."]
    Failing,
    #[doc = "It stops working or runs out, at `due` when that is known."]
    Soon,
    #[doc = "Nothing fails, but it stays as it is until somebody comes."]
    Waiting,
    #[doc = "It is over."]
    Past,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "A kind of thing that waits for somebody.")]
pub enum OverviewNeedKind {
    #[doc = "Provider keys that are refused or signed out."]
    ProviderKey,
    #[doc = "Budgets that are nearly used up."]
    Budget,
    #[doc = "Models in use whose provider shuts them down."]
    ModelRetiring,
    #[doc = "Model lines with a new model to decide on."]
    ModelLine,
    #[doc = "Changed MCP tools to approve."]
    ToolChange,
    #[doc = "MCP servers whose shared connection is signed out."]
    McpSignIn,
    #[doc = "API keys in use that expire."]
    KeyExpiring,
    #[doc = "Webhooks Kaeso turned off."]
    WebhookOff,
    #[doc = "Hours in which far more requests failed than usual."]
    Failures,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "One thing that waits for somebody.")]
pub struct OverviewNeed {
    #[doc = "How urgent it is."]
    pub urgency: OverviewUrgency,
    #[doc = "Since when; `null` when Kaeso doesn't know."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub since: Option<OffsetDateTime>,
    #[doc = "When it stops working: a key expires, a model shuts down, or a budget is used up at\n\
        the pace of the last seven whole days. `null` when it already has or won't by itself."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub due: Option<OffsetDateTime>,
    #[doc = "The projects it hits, at most 10 and only ones the caller can see."]
    pub projects: Vec<ProjectId>,
    #[doc = "How many projects the caller can see it hits, the ones left out of `projects`\n\
        included."]
    pub projects_total: u64,
    #[doc = "The right it takes to act on it; `null` when there is nothing to do but look."]
    #[schema(example = "provider_credentials.replace")]
    pub right: Option<&'static str>,
    #[doc = "Whether the caller can act on it, in at least one of the projects."]
    pub can_act: bool,
    #[serde(flatten)]
    pub what: OverviewNeedWhat,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(description = "What it is, by its `kind`.")]
pub enum OverviewNeedWhat {
    #[doc = "A provider refuses a key, or its account is signed out."]
    ProviderKey {
        #[doc = "The key."]
        credential_id: CredentialId,
        #[doc = "Its name."]
        #[schema(example = "Production OpenAI key")]
        name: String,
        #[doc = "Its provider."]
        #[schema(example = "openai")]
        provider: String,
        #[doc = "Why an account can't make requests; `null` when the provider refuses the key\n\
            itself."]
        auth_error: Option<AuthErrorView>,
        #[doc = "Requests with it that failed today, for whatever reason, in the projects whose\n\
            usage the caller can see; `null` when there is none."]
        failed_today: Option<u64>,
    },
    #[doc = "A budget is at least 90% used, or 75% and used up before its window ends."]
    Budget {
        #[doc = "The limit."]
        limit_id: LimitId,
        #[doc = "`org`, `group`, `project`, `member` or `key`."]
        level: &'static str,
        #[doc = "The group, of a group's budget."]
        group_id: Option<GroupId>,
        #[doc = "The member, of a member's budget."]
        user_id: Option<UserId>,
        #[doc = "The service account, of a service account's budget."]
        service_account_id: Option<ServiceAccountId>,
        #[doc = "The API key, of a key's budget."]
        api_key_id: Option<ApiKeyId>,
        #[doc = "`spend_budget`, `token_budget` or `request_budget`."]
        measures: &'static str,
        #[doc = "`hour`, `day`, `week`, `month` or `total`; `hour` only for a rolling window of a day\n\
            or longer."]
        period: &'static str,
        #[doc = "Whether it counts the last so many hours or days instead of a calendar window."]
        rolling: bool,
        #[doc = "Whether it counts only some models or providers."]
        scoped: bool,
        #[doc = "The budget, in tokens, requests or `currency`."]
        #[schema(value_type = String, example = "200")]
        amount: String,
        #[doc = "Used in its current window, in the same unit."]
        #[schema(value_type = String, example = "183.2")]
        used: String,
        #[doc = "The currency of a spend budget; `null` for tokens and requests."]
        #[schema(example = "EUR")]
        currency: Option<String>,
        #[doc = "Used in percent, rounded down; above 100 when more was used."]
        percent: u32,
        #[doc = "Whether it refuses requests once it is used up; otherwise it only alerts."]
        hard: bool,
        #[doc = "When its window ends; `null` for a rolling one and for `total`."]
        #[serde(with = "time::serde::rfc3339::option")]
        resets_at: Option<OffsetDateTime>,
    },
    #[doc = "A model that was called in the last 30 days shuts down within 30 days or\n\
        already has, and the projects don't have its replacement answer instead."]
    ModelRetiring {
        #[doc = "The provider."]
        #[schema(example = "anthropic")]
        provider: String,
        #[doc = "The provider's model id."]
        #[schema(example = "claude-sonnet-4-5-20250929")]
        model_id: String,
        #[doc = "The model's name in KPMR."]
        name: Option<String>,
        #[doc = "The day the provider stops serving it; `null` when KPMR only says that it has."]
        #[schema(value_type = Option<String>, format = Date, example = "2027-02-04")]
        shutdown_on: Option<String>,
        #[doc = "The model id the provider recommends instead, if it names one it still serves."]
        #[schema(example = "claude-sonnet-5-5")]
        replacement: Option<String>,
    },
    #[doc = "A model line has a new model, and the project wants to be asked."]
    ModelLine {
        #[doc = "The project's catalogue model for the line."]
        catalogue_model_id: CatalogueModelId,
        #[doc = "The provider."]
        #[schema(example = "anthropic")]
        provider: String,
        #[doc = "The line."]
        #[schema(example = "claude-sonnet")]
        line: String,
        #[doc = "The model it calls now."]
        #[schema(example = "claude-sonnet-5")]
        from: String,
        #[doc = "The new model."]
        #[schema(example = "claude-sonnet-5-5")]
        to: String,
    },
    #[doc = "Tools of an MCP server changed; projects that switched them on can't call\n\
        them until somebody approves the change."]
    ToolChange {
        #[doc = "The server."]
        server_id: McpServerId,
        #[doc = "Its name."]
        #[schema(example = "Linear")]
        name: String,
        #[doc = "How many of its tools wait."]
        tools: u64,
    },
    #[doc = "An MCP server's connection for everyone is signed out."]
    McpSignIn {
        #[doc = "The server."]
        server_id: McpServerId,
        #[doc = "Its name."]
        #[schema(example = "Linear")]
        name: String,
    },
    #[doc = "An API key that was used in the last 7 days expires within 7 days."]
    KeyExpiring {
        #[doc = "The key."]
        api_key_id: ApiKeyId,
        #[doc = "Its name."]
        #[schema(example = "Checkout")]
        name: String,
        #[doc = "The member it belongs to, who alone can rotate it."]
        user_id: Option<UserId>,
        #[doc = "The service account it belongs to."]
        service_account_id: Option<ServiceAccountId>,
    },
    #[doc = "Kaeso turned a webhook off after 20 failed tries in a row."]
    WebhookOff {
        #[doc = "The webhook."]
        webhook_id: WebhookId,
        #[doc = "Its name."]
        #[schema(example = "On-call")]
        name: String,
        #[doc = "The receiver's status at the last try; `null` when it couldn't be reached."]
        last_status: Option<i32>,
    },
    #[doc = "Hours of today, one after the other, in each of which at least 20 requests\n\
        and one in ten failed, three times as many as in the same hour of a usual day."]
    Failures {
        #[doc = "When the last of the hours ended; `null` while it runs."]
        #[serde(with = "time::serde::rfc3339::option")]
        until: Option<OffsetDateTime>,
        #[doc = "Requests in these hours."]
        requests: u64,
        #[doc = "Of those, the failed ones."]
        errors: u64,
        #[doc = "What most of them failed with; `null` without the right to see the request log or\n\
            while the log can't say."]
        reason: Option<OverviewReason>,
    },
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Why requests failed, as the request log has it.")]
pub struct OverviewReason {
    #[doc = "The error kind."]
    #[schema(example = "rate_limited")]
    pub error_kind: String,
    #[doc = "The HTTP status the app got."]
    #[schema(example = 429)]
    pub status: u16,
    #[doc = "The provider; `null` when the requests reached none."]
    #[schema(example = "openai")]
    pub provider: Option<String>,
    #[doc = "How many failed this way."]
    pub count: u64,
}

impl OverviewNeedWhat {
    fn kind(&self) -> OverviewNeedKind {
        match self {
            Self::ProviderKey { .. } => OverviewNeedKind::ProviderKey,
            Self::Budget { .. } => OverviewNeedKind::Budget,
            Self::ModelRetiring { .. } => OverviewNeedKind::ModelRetiring,
            Self::ModelLine { .. } => OverviewNeedKind::ModelLine,
            Self::ToolChange { .. } => OverviewNeedKind::ToolChange,
            Self::McpSignIn { .. } => OverviewNeedKind::McpSignIn,
            Self::KeyExpiring { .. } => OverviewNeedKind::KeyExpiring,
            Self::WebhookOff { .. } => OverviewNeedKind::WebhookOff,
            Self::Failures { .. } => OverviewNeedKind::Failures,
        }
    }
}

impl OverviewNeed {
    fn order(&self) -> (OverviewUrgency, i64, OverviewNeedKind, Reverse<u64>) {
        let at = |t: Option<OffsetDateTime>| t.map(OffsetDateTime::unix_timestamp);
        let when = match self.urgency {
            OverviewUrgency::Failing => at(self.since).unwrap_or(i64::MIN),
            OverviewUrgency::Soon => at(self.due).unwrap_or(i64::MAX),
            OverviewUrgency::Waiting => at(self.since).unwrap_or(i64::MAX),
            OverviewUrgency::Past => at(self.since).map_or(i64::MAX, |t| -t),
        };
        (
            self.urgency,
            when,
            self.what.kind(),
            Reverse(self.projects_total),
        )
    }
}

// Whose rights decide what is listed: the caller's in the organization and in each project that
// something was found in.
struct Eyes {
    org: OrgRights,
    projects: BTreeMap<Uuid, ProjectRights>,
    me: Option<Uuid>,
}

impl Eyes {
    fn may(&self, project: Uuid, right: ProjectRight) -> bool {
        self.projects
            .get(&project)
            .is_some_and(|r| r.contains(right))
    }

    // Those of `projects` in which the caller holds `right`, each once.
    fn seen(&self, projects: impl IntoIterator<Item = Uuid>, right: ProjectRight) -> Vec<Uuid> {
        let seen: BTreeSet<Uuid> = projects
            .into_iter()
            .filter(|p| self.may(*p, right))
            .collect();
        seen.into_iter().collect()
    }

    // Who acts in the organization: somebody with `right` in it.
    fn org_act(&self, right: OrgRight) -> Act {
        Act {
            right: Some(right.as_str()),
            can: self.org.contains(right),
        }
    }

    fn project_act(&self, projects: &[Uuid], right: ProjectRight) -> Act {
        Act {
            right: Some(right.as_str()),
            can: projects.iter().any(|p| self.may(*p, right)),
        }
    }
}

struct Act {
    right: Option<&'static str>,
    can: bool,
}

struct When {
    urgency: OverviewUrgency,
    since: Option<OffsetDateTime>,
    due: Option<OffsetDateTime>,
}

fn need(when: When, projects: &[Uuid], act: Act, what: OverviewNeedWhat) -> OverviewNeed {
    OverviewNeed {
        urgency: when.urgency,
        since: when.since,
        due: when.due,
        projects: projects
            .iter()
            .take(MOST_PROJECTS)
            .map(|p| ProjectId::from_uuid(*p))
            .collect(),
        projects_total: count(projects.len()),
        right: act.right,
        can_act: act.can,
        what,
    }
}

fn count(n: impl TryInto<u64>) -> u64 {
    n.try_into().unwrap_or_default()
}

// What each kind's store answered, before anybody's rights are looked at.
struct Found {
    keys: Vec<store::RefusedKey>,
    limits: Vec<Limit>,
    models: Vec<store::CalledModel>,
    lines: Vec<store::WaitingLine>,
    tools: Vec<store::ChangedTools>,
    sign_ins: Vec<store::SignedOutServer>,
    expiring: Vec<store::ExpiringKey>,
    webhooks: Vec<store::StoppedWebhook>,
    hours: Vec<Hour>,
}

#[derive(Default)]
struct Missing(BTreeSet<OverviewNeedKind>);

impl Missing {
    // One store that doesn't answer keeps none of the others from showing what they have.
    fn or_empty<T>(
        &mut self,
        kind: OverviewNeedKind,
        read: Result<Vec<T>, impl Display>,
    ) -> Vec<T> {
        read.unwrap_or_else(|e| {
            tracing::warn!(error = %e, ?kind, "the overview can't tell what needs somebody");
            self.0.insert(kind);
            Vec::new()
        })
    }
}

fn limits_of(rows: &[LimitRow]) -> Result<Vec<Limit>, StoreError> {
    rows.iter().map(LimitRow::limit).collect()
}

async fn limits(state: &AppState, scope: Scope) -> Result<Vec<Limit>, StoreError> {
    let Some(project) = scope.project else {
        return limits_of(&limit_store::list_org(&state.pg, scope.org).await?);
    };
    let own = engine::project_limits(state, project).await?;
    let of_org = engine::org_limits(state, scope.org).await?;
    let whole_org = |l: &&Limit| {
        matches!(l.subject, Subject::Org(_))
            && (l.projects.is_empty() || l.projects.contains(&project))
    };
    Ok(own
        .iter()
        .chain(of_org.iter().filter(whole_org))
        .cloned()
        .collect())
}

fn retiring(snapshot: &kpmr::Catalogue, today: Date) -> (Vec<String>, Vec<String>) {
    let until = today.saturating_add(Duration::days(MODEL_DAYS));
    let soon = |m: &kpmr::Model| {
        m.is_retired(today)
            || m.lifecycle
                .as_ref()
                .and_then(|l| l.shutdown_on)
                .is_some_and(|d| d <= until)
    };
    snapshot
        .providers
        .iter()
        .flat_map(|(provider, p)| p.models.iter().map(move |(id, m)| (provider, id, m)))
        .filter(|(_, _, m)| soon(m))
        .map(|(provider, id, _)| (provider.clone(), id.clone()))
        .unzip()
}

async fn find(
    state: &AppState,
    org: OrgRights,
    scope: Scope,
    place: &Place,
    missing: &mut Missing,
) -> Found {
    use OverviewNeedKind as K;
    let now = place.now;
    let (pg, id, project) = (&state.pg, scope.org, scope.project);
    // One connection for the small ones: a page many people have open must not take the whole pool.
    let few = async {
        let keys = if org.contains(OrgRight::ProviderCredentialsView) {
            store::refused_keys(pg, id, project).await
        } else {
            Ok(Vec::new())
        };
        let (tools, sign_ins) = if org.contains(OrgRight::McpServersView) {
            (
                store::changed_tools(pg, id, project).await,
                store::signed_out_servers(pg, id, project).await,
            )
        } else {
            (Ok(Vec::new()), Ok(Vec::new()))
        };
        let webhooks = if org.contains(OrgRight::WebhooksView) {
            store::stopped_webhooks(pg, id, project).await
        } else {
            Ok(Vec::new())
        };
        let (providers, models) = retiring(&state.kpmr.current().snapshot, place.day.date);
        let since = place
            .day
            .date
            .saturating_sub(Duration::days(CALLED_DAYS - 1));
        let models = store::called_models(pg, id, project, (&providers, &models), since).await;
        let lines = store::waiting_lines(pg, id, project).await;
        let week = Duration::days(KEY_DAYS);
        let expiring = store::expiring_keys(pg, id, project, (now, now + week), now - week).await;
        (keys, tools, sign_ins, webhooks, models, lines, expiring)
    };
    let (few, limits, hours) = tokio::join!(
        few,
        limits(state, scope),
        store::failing_hours(
            pg,
            id,
            project,
            (place.day.start, place.day.end),
            (FEWEST_FAILED, ONE_IN)
        )
    );
    let (keys, tools, sign_ins, webhooks, models, lines, expiring) = few;
    Found {
        keys: missing.or_empty(K::ProviderKey, keys),
        limits: missing.or_empty(K::Budget, limits),
        models: missing.or_empty(K::ModelRetiring, models),
        lines: missing.or_empty(K::ModelLine, lines),
        tools: missing.or_empty(K::ToolChange, tools),
        sign_ins: missing.or_empty(K::McpSignIn, sign_ins),
        expiring: missing.or_empty(K::KeyExpiring, expiring),
        webhooks: missing.or_empty(K::WebhookOff, webhooks),
        hours: missing.or_empty(K::Failures, hours),
    }
}

impl Found {
    fn projects(&self) -> BTreeSet<Uuid> {
        self.keys
            .iter()
            .map(|r| r.project_id)
            .chain(self.models.iter().map(|r| r.project_id))
            .chain(self.lines.iter().map(|r| r.project_id))
            .chain(self.tools.iter().map(|r| r.project_id))
            .chain(self.sign_ins.iter().map(|r| r.project_id))
            .chain(self.expiring.iter().map(|r| r.project_id))
            .chain(self.webhooks.iter().filter_map(|r| r.project_id))
            .chain(self.hours.iter().map(|r| r.project_id))
            .collect()
    }
}

async fn eyes(state: &AppState, ctx: &Ctx, found: BTreeSet<Uuid>) -> ApiResult<Eyes> {
    let mut projects = match &ctx.project {
        Some(p) => BTreeMap::from([(p.project.id, p.rights)]),
        None => rights_by_project(state, ctx, found).await?,
    };
    let ids: Vec<Uuid> = projects.keys().copied().collect();
    let active: BTreeSet<Uuid> = store::active(&state.pg, ctx.org()?.org.id, &ids)
        .await?
        .into_iter()
        .collect();
    projects.retain(|p, _| active.contains(p));
    Ok(Eyes {
        org: ctx.org()?.rights,
        projects,
        // Keys and agents act with the rights they were given, which don't make a key their own.
        me: ctx.session().ok().map(|s| s.user_id),
    })
}

/// What needs somebody in the organization, or in one of its projects.
pub(super) async fn needs(
    state: &AppState,
    ctx: &Ctx,
    scope: Scope,
    place: &Arc<Place>,
) -> ApiResult<OverviewNeeds> {
    let now = place.now;
    let mut missing = Missing::default();
    let org = ctx.org()?.rights;
    let found = find(state, org, scope, place, &mut missing).await;
    // Whose rights count is asked only for projects with something to show, not for every project
    // that has a budget.
    let (close, whole) = match close_budgets(state, org, scope, &found.limits, now).await {
        Ok(close) => close,
        Err(e) => {
            missing.or_empty::<()>(OverviewNeedKind::Budget, Err(e));
            (Vec::new(), true)
        }
    };
    if !whole {
        missing.0.insert(OverviewNeedKind::Budget);
    }
    let mut projects = found.projects();
    for c in &close {
        projects.extend(c.limit.projects.iter().copied());
        projects.extend(match c.limit.subject {
            Subject::Project(p) => Some(p),
            _ => None,
        });
    }
    let eyes = eyes(state, ctx, projects).await?;
    let (keys, failures) = tokio::join!(
        provider_keys(state, &eyes, scope, &found.keys, now),
        failures(state, &eyes, scope, &found, place),
    );
    let mut data = keys;
    data.extend(
        close
            .iter()
            .filter(|c| is_seen(c.limit, scope, &eyes))
            .map(|c| budget(state, &eyes, scope, c, now)),
    );
    data.extend(missing.or_empty(OverviewNeedKind::Failures, failures));
    data.extend(models(state, &eyes, &found.models, place));
    data.extend(lines(&eyes, &found.lines));
    data.extend(tools(&eyes, &found.tools));
    data.extend(sign_ins(&eyes, &found.sign_ins));
    data.extend(expiring(&eyes, &found.expiring));
    data.extend(webhooks(&eyes, &found.webhooks));
    data.sort_by_key(OverviewNeed::order);
    let total = count(data.len());
    data.truncate(MOST_ROWS);
    Ok(OverviewNeeds {
        data,
        total,
        missing: missing.0.into_iter().collect(),
    })
}

async fn provider_keys(
    state: &AppState,
    eyes: &Eyes,
    scope: Scope,
    found: &[store::RefusedKey],
    now: OffsetDateTime,
) -> Vec<OverviewNeed> {
    if found.is_empty() {
        return Vec::new();
    }
    let ids: Vec<Uuid> = found.iter().map(|k| k.id).collect();
    let failed = async {
        let today = zone_days::counted(&state.pg).await?.zone.date(now);
        store::failed_with_keys(&state.pg, scope.org, today, &ids).await
    };
    let failed = failed
        .await
        .inspect_err(|e| tracing::warn!(error = %e, "can't count what failed with a key"))
        .ok();
    found
        .chunk_by(|a, b| a.id == b.id)
        .filter_map(|rows| {
            let key = rows.first()?;
            let projects = eyes.seen(rows.iter().map(|r| r.project_id), ProjectRight::ProjectView);
            let counted = eyes.seen(rows.iter().map(|r| r.project_id), ProjectRight::UsageView);
            let failed_today = failed.as_ref().filter(|_| !counted.is_empty()).map(|f| {
                f.iter()
                    .filter(|(id, project, _)| *id == key.id && counted.contains(project))
                    .map(|(_, _, errors)| count(*errors))
                    .sum()
            });
            Some(need(
                When {
                    urgency: OverviewUrgency::Failing,
                    since: key.refused_at,
                    due: None,
                },
                &projects,
                eyes.org_act(OrgRight::ProviderCredentialsReplace),
                OverviewNeedWhat::ProviderKey {
                    credential_id: CredentialId::from_uuid(key.id),
                    name: key.name.clone(),
                    provider: key.provider.clone(),
                    auth_error: key.auth_error.as_deref().map(|e| match e {
                        NO_API_ACCESS => AuthErrorView::NoApiAccess,
                        _ => AuthErrorView::SignedOut,
                    }),
                    failed_today,
                },
            ))
        })
        .collect()
}

// A budget that has one figure to show, and that outlives a look at the page.
fn is_shown(l: &Limit, scope: Scope, org: OrgRights) -> bool {
    let is_asked = match l.subject {
        Subject::Org(_) | Subject::Group(_) => org.contains(OrgRight::OrgLimitsView),
        Subject::Project(_) => true,
        // What one member or one key may use is the project's concern.
        _ => scope.project.is_some(),
    };
    let lasts = match l.period {
        Period::Day | Period::Week | Period::Month | Period::Total => true,
        Period::Hour => l.rolling_hours().is_some_and(|h| h >= 24),
        Period::Minute | Period::Session => false,
    };
    is_asked
        && lasts
        && matches!(
            l.kind,
            Kind::SpendBudget | Kind::TokenBudget | Kind::RequestBudget
        )
        && !l.each
        && !l.amount.is_zero()
}

fn is_seen(l: &Limit, scope: Scope, eyes: &Eyes) -> bool {
    match l.subject {
        Subject::Org(_) | Subject::Group(_) => eyes.org.contains(OrgRight::OrgLimitsView),
        _ => eyes.may(project_of(l, scope), ProjectRight::LimitsView),
    }
}

fn project_of(l: &Limit, scope: Scope) -> Uuid {
    match l.subject {
        Subject::Project(p) => p,
        _ => scope.project.unwrap_or_default(),
    }
}

// The last day each subject of a budget used anything.
#[derive(Default)]
struct LastDays {
    projects: HashMap<Uuid, Date>,
    // Keys, members and service accounts, whose ids never meet.
    others: HashMap<Uuid, Date>,
}

impl LastDays {
    async fn read(
        state: &AppState,
        scope: Scope,
        subjects: &[Subject],
    ) -> Result<LastDays, StoreError> {
        let is_wide = |s: &Subject| matches!(s, Subject::Org(_) | Subject::Group(_));
        let is_one = |s: &Subject| !is_wide(s) && !matches!(s, Subject::Project(_));
        // An organization's budget counts every project, also on the page of one.
        let project = scope.project.filter(|_| !subjects.iter().any(is_wide));
        let mut last = LastDays {
            projects: store::last_days(&state.pg, scope.org, project)
                .await?
                .into_iter()
                .collect(),
            others: HashMap::new(),
        };
        if let Some(project) = scope.project.filter(|_| subjects.iter().any(is_one)) {
            for u in store::last_uses(&state.pg, scope.org, project).await? {
                for id in [u.api_key_id, u.user_id, u.service_account_id]
                    .into_iter()
                    .flatten()
                {
                    let day = last.others.entry(id).or_insert(u.day);
                    *day = u.day.max(*day);
                }
            }
        }
        Ok(last)
    }

    fn of(&self, l: &Limit, scope: Scope) -> Option<Date> {
        match l.subject {
            Subject::Org(_) | Subject::Group(_) if l.projects.is_empty() => {
                self.projects.values().max().copied()
            }
            Subject::Org(_) | Subject::Group(_) => {
                let days = l.projects.iter().filter_map(|p| self.projects.get(p));
                days.max().copied()
            }
            Subject::Project(_) => self.projects.get(&project_of(l, scope)).copied(),
            Subject::User(id) | Subject::ServiceAccount(id) | Subject::Key(id) => {
                self.others.get(&id).copied()
            }
        }
    }
}

// What each budget used: from its counter, or from the database where it has none although its
// projects used something in its window. Whether every budget could be read comes with it.
async fn used(
    state: &AppState,
    scope: Scope,
    limits: &[&Limit],
    now: OffsetDateTime,
) -> Result<(Vec<Option<i64>>, bool), engine::LimitsError> {
    let mut used = engine::counted(state, limits, now).await?;
    if used.iter().all(Option::is_some) {
        return Ok((used, true));
    }
    let lost: Vec<Subject> = limits
        .iter()
        .zip(&used)
        .filter(|(_, used)| used.is_none())
        .map(|(l, _)| l.subject)
        .collect();
    let last = LastDays::read(state, scope, &lost).await?;
    // A counter also has nothing before the first request of its window.
    let is_quiet = |l: &Limit| {
        last.of(l, scope)
            .is_none_or(|d| l.start(now).is_some_and(|s| d < s.date()))
    };
    let mut again = Vec::new();
    for (i, (l, slot)) in limits.iter().zip(&mut used).enumerate() {
        if slot.is_none() {
            if is_quiet(l) {
                *slot = Some(0);
            } else {
                again.push((i, *l, l.past(now)));
            }
        }
    }
    let whole = again.len() <= READ_AGAIN;
    again.truncate(READ_AGAIN);
    for (i, units) in read(state, scope, &again).await? {
        if let Some(slot) = used.get_mut(i) {
            *slot = Some(units);
        }
    }
    Ok((used, whole))
}

async fn units_in(
    state: &AppState,
    scope: Scope,
    l: &Limit,
    window: Window,
) -> Result<i64, engine::LimitsError> {
    let used = engine::used_by(state, project_of(l, scope), l, window).await?;
    Ok(engine::units_used(l, &used))
}

async fn read(
    state: &AppState,
    scope: Scope,
    limits: &[(usize, &Limit, Window)],
) -> Result<Vec<(usize, i64)>, engine::LimitsError> {
    let mut out = Vec::with_capacity(limits.len());
    for some in limits.chunks(AT_ONCE) {
        let reads = some
            .iter()
            .map(|(_, l, window)| units_in(state, scope, l, *window));
        let units = futures::future::try_join_all(reads).await?;
        out.extend(some.iter().map(|(i, ..)| *i).zip(units));
    }
    Ok(out)
}

fn percent(used: i64, units: i64) -> i64 {
    if units <= 0 {
        return 100;
    }
    let share = i128::from(used) * 100 / i128::from(units);
    i64::try_from(share).unwrap_or(i64::MAX)
}

/// When `left` is used up if every week uses `week`; `None` when it never is.
fn runs_out(now: OffsetDateTime, left: i64, week: i64) -> Option<OffsetDateTime> {
    if week <= 0 {
        return None;
    }
    let seconds = i128::from(left.max(0)) * i128::from(PACE_DAYS * 86_400) / i128::from(week);
    now.checked_add(Duration::seconds(i64::try_from(seconds).ok()?))
}

// A budget that is nearly used up, or will be before its window ends.
struct Close<'a> {
    limit: &'a Limit,
    used: i64,
    share: i64,
    due: Option<OffsetDateTime>,
}

async fn close_budgets<'a>(
    state: &AppState,
    org: OrgRights,
    scope: Scope,
    limits: &'a [Limit],
    now: OffsetDateTime,
) -> Result<(Vec<Close<'a>>, bool), engine::LimitsError> {
    let shown: Vec<&Limit> = limits.iter().filter(|l| is_shown(l, scope, org)).collect();
    let (used, whole) = used(state, scope, &shown, now).await?;
    let book = exchange_rates::book(state);
    let mut close: Vec<(&Limit, i64, i64, i64)> = shown
        .into_iter()
        .zip(used)
        .filter_map(|(l, used)| {
            let (used, units) = (used?, l.units(&book));
            let share = percent(used, units);
            (share >= WORTH_A_LOOK).then_some((l, used, units, share))
        })
        .collect();
    close.sort_by_key(|(_, _, _, share)| Reverse(*share));

    // Whole UTC days, which are added up already; the pace is the same.
    let today = now.to_offset(time::UtcOffset::UTC).date();
    let week = Window {
        since: Since::Days(today.saturating_sub(Duration::days(PACE_DAYS))),
        until: Some(today.midnight().assume_utc()),
    };
    let going: Vec<(usize, &Limit, Window)> = close
        .iter()
        .enumerate()
        .filter(|(_, (l, _, _, share))| *share < 100 && l.rolling.is_none())
        .map(|(i, (l, ..))| (i, *l, week))
        .take(READ_AGAIN)
        .collect();
    let pace: HashMap<usize, i64> = read(state, scope, &going).await?.into_iter().collect();

    let rows = close
        .into_iter()
        .enumerate()
        .filter_map(|(i, (l, used, units, share))| {
            let ends = l.resets_at(now).unwrap_or(now + Duration::days(TOTAL_DAYS));
            let due = pace
                .get(&i)
                .and_then(|week| runs_out(now, units - used, *week))
                .filter(|due| *due < ends);
            (share >= NEARLY_USED || due.is_some()).then_some(Close {
                limit: l,
                used,
                share,
                due,
            })
        })
        .collect();
    Ok((rows, whole))
}

fn budget(
    state: &AppState,
    eyes: &Eyes,
    scope: Scope,
    close: &Close<'_>,
    now: OffsetDateTime,
) -> OverviewNeed {
    let Close {
        limit: l,
        used,
        share,
        due,
    } = *close;
    let (projects, act) = match l.subject {
        Subject::Org(_) | Subject::Group(_) => (
            eyes.seen(
                l.projects.iter().copied().chain(scope.project),
                ProjectRight::ProjectView,
            ),
            eyes.org_act(OrgRight::OrgLimitsManage),
        ),
        _ => {
            let project = [project_of(l, scope)];
            let act = eyes.project_act(&project, ProjectRight::LimitsManage);
            (project.to_vec(), act)
        }
    };
    let money = Money::of(state, l.currency());
    let of = |s: Subject| match s {
        Subject::Group(g) => (Some(g), None, None, None),
        Subject::User(u) => (None, Some(u), None, None),
        Subject::ServiceAccount(a) => (None, None, Some(a), None),
        Subject::Key(k) => (None, None, None, Some(k)),
        Subject::Org(_) | Subject::Project(_) => (None, None, None, None),
    };
    let (group, user, account, key) = of(l.subject);
    let is_spent = share >= 100 && l.hard;
    need(
        When {
            urgency: if is_spent {
                OverviewUrgency::Failing
            } else {
                OverviewUrgency::Soon
            },
            since: None,
            due,
        },
        &projects,
        act,
        OverviewNeedWhat::Budget {
            limit_id: LimitId::from_uuid(l.id),
            level: l.subject.level().as_str(),
            group_id: group.map(GroupId::from_uuid),
            user_id: user.map(UserId::from_uuid),
            service_account_id: account.map(ServiceAccountId::from_uuid),
            api_key_id: key.map(ApiKeyId::from_uuid),
            measures: l.kind.as_str(),
            period: l.period.as_str(),
            rolling: l.rolling.is_some(),
            scoped: !l.scope.is_every(),
            amount: amount_text(l),
            used: figure(&money, l, used),
            currency: (l.kind == Kind::SpendBudget).then(|| l.currency().to_owned()),
            percent: u32::try_from(share).unwrap_or(u32::MAX),
            hard: l.hard,
            resets_at: l.resets_at(now),
        },
    )
}

fn models(
    state: &AppState,
    eyes: &Eyes,
    found: &[store::CalledModel],
    place: &Place,
) -> Vec<OverviewNeed> {
    let today = place.day.date;
    let loaded = state.kpmr.current();
    let snapshot = &loaded.snapshot;
    found
        .chunk_by(|a, b| (&a.provider, &a.model_id) == (&b.provider, &b.model_id))
        .filter_map(|rows| {
            let first = rows.first()?;
            let (provider, id) = (&first.provider, &first.model_id);
            let model = snapshot.model(provider, id)?;
            let own = model.lifecycle.clone().unwrap_or_default();
            let lifecycle = snapshot.followed(provider, id, &own, today);
            let replacement = lifecycle
                .replacement
                .filter(|to| snapshot.model(provider, to).is_some());
            // Moving at the shutdown changes only aliases; calls that name the model itself fail, unless
            // the replacement answers them.
            let fails = |r: &&store::CalledModel| replacement.is_none() || !r.serve_replacement;
            let projects = eyes.seen(
                rows.iter()
                    .filter(fails)
                    .map(|r| r.project_id)
                    // That it is still called is usage.
                    .filter(|p| eyes.may(*p, ProjectRight::UsageView)),
                ProjectRight::ModelsView,
            );
            if projects.is_empty() {
                return None;
            }
            let gone = model.is_retired(today);
            Some(need(
                When {
                    urgency: if gone {
                        OverviewUrgency::Failing
                    } else {
                        OverviewUrgency::Soon
                    },
                    since: own
                        .shutdown_on
                        .filter(|_| gone)
                        .map(|d| place.zone.start(d)),
                    due: own
                        .shutdown_on
                        .filter(|_| !gone)
                        .map(|d| place.zone.start(d)),
                },
                &projects,
                eyes.project_act(&projects, ProjectRight::ModelsManage),
                OverviewNeedWhat::ModelRetiring {
                    provider: provider.clone(),
                    model_id: id.clone(),
                    name: snapshot.display_name(provider, id),
                    shutdown_on: own.shutdown_on.map(kpmr::day::format),
                    replacement,
                },
            ))
        })
        .collect()
}

fn waiting(since: Option<OffsetDateTime>) -> When {
    When {
        urgency: OverviewUrgency::Waiting,
        since,
        due: None,
    }
}

fn lines(eyes: &Eyes, found: &[store::WaitingLine]) -> Vec<OverviewNeed> {
    found
        .iter()
        .filter(|l| eyes.may(l.project_id, ProjectRight::ModelsView))
        .map(|l| {
            let project = [l.project_id];
            need(
                waiting(Some(l.pending_since)),
                &project,
                eyes.project_act(&project, ProjectRight::ModelsManage),
                OverviewNeedWhat::ModelLine {
                    catalogue_model_id: CatalogueModelId::from_uuid(l.catalogue_model_id),
                    provider: l.provider.clone(),
                    line: l.line.clone(),
                    from: l.target.clone(),
                    to: l.pending.clone(),
                },
            )
        })
        .collect()
}

fn tools(eyes: &Eyes, found: &[store::ChangedTools]) -> Vec<OverviewNeed> {
    found
        .chunk_by(|a, b| a.server_id == b.server_id)
        .filter_map(|rows| {
            let first = rows.first()?;
            let tools: BTreeSet<&Uuid> = rows.iter().flat_map(|r| &r.tools).collect();
            Some(need(
                waiting(rows.iter().filter_map(|r| r.since).min()),
                &eyes.seen(rows.iter().map(|r| r.project_id), ProjectRight::ProjectView),
                eyes.org_act(OrgRight::McpServersManage),
                OverviewNeedWhat::ToolChange {
                    server_id: McpServerId::from_uuid(first.server_id),
                    name: first.server.clone(),
                    tools: count(tools.len()),
                },
            ))
        })
        .collect()
}

fn sign_ins(eyes: &Eyes, found: &[store::SignedOutServer]) -> Vec<OverviewNeed> {
    found
        .chunk_by(|a, b| a.server_id == b.server_id)
        .filter_map(|rows| {
            let first = rows.first()?;
            Some(need(
                When {
                    urgency: OverviewUrgency::Failing,
                    since: Some(first.since),
                    due: None,
                },
                &eyes.seen(rows.iter().map(|r| r.project_id), ProjectRight::ProjectView),
                eyes.org_act(OrgRight::McpServersManage),
                OverviewNeedWhat::McpSignIn {
                    server_id: McpServerId::from_uuid(first.server_id),
                    name: first.server.clone(),
                },
            ))
        })
        .collect()
}

fn expiring(eyes: &Eyes, found: &[store::ExpiringKey]) -> Vec<OverviewNeed> {
    use ProjectRight as R;
    found
        .iter()
        .filter_map(|k| {
            let own = k.user_id.is_some() && k.user_id == eyes.me;
            let may = |right| eyes.may(k.project_id, right);
            if !may(R::KeysAllView) && !(own && may(R::ProjectView)) {
                return None;
            }
            // As rotating the key decides: a member's key only by its owner.
            let act = if k.service_account_id.is_some() {
                Act {
                    right: Some(R::ServiceAccountsKeysCreate.as_str()),
                    can: may(R::ServiceAccountsKeysCreate) && may(R::KeysAllManage),
                }
            } else {
                Act {
                    right: Some(R::KeysOwnCreate.as_str()),
                    can: own
                        && may(R::KeysOwnCreate)
                        && (may(R::KeysOwnManage) || may(R::KeysAllManage)),
                }
            };
            Some(need(
                When {
                    urgency: OverviewUrgency::Soon,
                    since: None,
                    due: Some(k.expires_at),
                },
                &[k.project_id],
                act,
                OverviewNeedWhat::KeyExpiring {
                    api_key_id: ApiKeyId::from_uuid(k.id),
                    name: k.name.clone(),
                    user_id: k.user_id.map(UserId::from_uuid),
                    service_account_id: k.service_account_id.map(ServiceAccountId::from_uuid),
                },
            ))
        })
        .collect()
}

fn webhooks(eyes: &Eyes, found: &[store::StoppedWebhook]) -> Vec<OverviewNeed> {
    found
        .iter()
        .map(|w| {
            need(
                waiting(Some(w.since)),
                &eyes.seen(w.project_id, ProjectRight::ProjectView),
                eyes.org_act(OrgRight::WebhooksManage),
                OverviewNeedWhat::WebhookOff {
                    webhook_id: WebhookId::from_uuid(w.id),
                    name: w.name.clone(),
                    last_status: w.last_status,
                },
            )
        })
        .collect()
}

// Hours of one project that follow each other.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Bad {
    project: Uuid,
    first: i32,
    last: i32,
    requests: i64,
    errors: i64,
}

fn stretches(hours: &[Hour], usually: impl Fn(&Hour) -> Decimal) -> Vec<Bad> {
    let mut out: Vec<Bad> = Vec::new();
    for h in hours {
        if Decimal::from(h.errors) < usually(h) * Decimal::from(TIMES_USUAL) {
            continue;
        }
        match out.last_mut() {
            Some(b) if b.project == h.project_id && b.last + 1 == h.hour => {
                b.last = h.hour;
                b.requests += h.requests;
                b.errors += h.errors;
            }
            _ => out.push(Bad {
                project: h.project_id,
                first: h.hour,
                last: h.hour,
                requests: h.requests,
                errors: h.errors,
            }),
        }
    }
    out
}

// What the clocks show in an hour counted from a day's first.
fn shown_in(hours: &[usize], hour: i32) -> Option<usize> {
    hours.get(usize::try_from(hour).ok()?).copied()
}

async fn bad_hours(
    state: &AppState,
    scope: Scope,
    hours: &[Hour],
    place: &Arc<Place>,
) -> ApiResult<Vec<Bad>> {
    let past = past(state, scope, place).await?;
    let usual = |p: Uuid| past.projects.get(&p);
    let ids: BTreeSet<Uuid> = hours.iter().map(|h| h.project_id).collect();
    let days: BTreeSet<Date> = ids
        .iter()
        .filter_map(|p| usual(*p))
        .flat_map(|p: &PastDays| p.days.iter().map(|d| d.day))
        .collect();
    let days: Vec<Date> = days.into_iter().collect();
    // By what the clocks show, as the hours of a day they change aren't those of the others.
    let mut failed: HashMap<(Uuid, usize, Date), i64> = HashMap::new();
    if !days.is_empty() {
        let ids: Vec<Uuid> = ids.into_iter().collect();
        let spans: Vec<(OffsetDateTime, OffsetDateTime)> = days
            .iter()
            .map(|d| place.zone.day(*d))
            .map(|d| (d.start, d.end))
            .collect();
        let shown: Vec<Vec<usize>> = days.iter().map(|d| place.hours(*d)).collect();
        for (day, h) in store::failed_by_hour(&state.pg, scope.org, &ids, &spans).await? {
            let hour = shown.get(day).and_then(|hours| shown_in(hours, h.hour));
            if let (Some(day), Some(hour)) = (days.get(day), hour) {
                *failed.entry((h.project_id, hour, *day)).or_default() += h.errors;
            }
        }
    }
    let today = place.hours(place.day.date);
    Ok(stretches(hours, |h| {
        let of = |d: Date| {
            let hour = shown_in(&today, h.hour);
            let errors = hour.and_then(|hour| failed.get(&(h.project_id, hour, d)));
            Decimal::from(errors.copied().unwrap_or_default())
        };
        let days = usual(h.project_id).map(|p| p.days.iter().map(|d| of(d.day)).collect());
        median(days.unwrap_or_default())
    }))
}

async fn failures(
    state: &AppState,
    eyes: &Eyes,
    scope: Scope,
    found: &Found,
    place: &Arc<Place>,
) -> ApiResult<Vec<OverviewNeed>> {
    let hours: Vec<Hour> = found
        .hours
        .iter()
        .filter(|h| eyes.may(h.project_id, ProjectRight::UsageView))
        .copied()
        .collect();
    if hours.is_empty() {
        return Ok(Vec::new());
    }
    let at = |hour: i32| place.day.start + Duration::hours(i64::from(hour));
    let mut bad = bad_hours(state, scope, &hours, place).await?;
    bad.sort_by_key(|b| Reverse(b.errors));
    let asked: Vec<Stretch> = bad
        .iter()
        .filter(|b| eyes.may(b.project, ProjectRight::LogsMetadataView))
        .take(MOST_ROWS)
        .map(|b| Stretch {
            project: b.project,
            from: at(b.first),
            until: at(b.last + 1),
        })
        .collect();
    let mut reasons = reasons(state, scope.org, &asked).await;
    let is_listed = |project: Uuid, reason: &OverviewReason| {
        reason.error_kind == "authentication"
            && found
                .keys
                .iter()
                .any(|k| k.project_id == project && Some(&k.provider) == reason.provider.as_ref())
    };
    Ok(bad
        .into_iter()
        .filter_map(|b| {
            let reason = reasons.remove(&(b.project, at(b.first)));
            // The refused key has a row of its own, which says it all.
            if reason.as_ref().is_some_and(|r| is_listed(b.project, r)) {
                return None;
            }
            let until = Some(at(b.last + 1)).filter(|end| *end <= place.now);
            Some(need(
                When {
                    urgency: if until.is_none() {
                        OverviewUrgency::Failing
                    } else {
                        OverviewUrgency::Past
                    },
                    since: Some(at(b.first)),
                    due: None,
                },
                &[b.project],
                Act {
                    right: None,
                    can: false,
                },
                OverviewNeedWhat::Failures {
                    until,
                    requests: count(b.requests),
                    errors: count(b.errors),
                    reason,
                },
            ))
        })
        .collect())
}

// Without an answer of the log the hours still show, only without their reason.
async fn reasons(
    state: &AppState,
    org: Uuid,
    asked: &[Stretch],
) -> HashMap<(Uuid, OffsetDateTime), OverviewReason> {
    let Some(ch) = state.clickhouse.as_ref().filter(|_| !asked.is_empty()) else {
        return HashMap::new();
    };
    let read = log::main_errors(ch, org, asked);
    let found = match tokio::time::timeout(LOG_DEADLINE, read).await {
        Ok(Ok(found)) => found,
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "the request log can't say why requests failed");
            return HashMap::new();
        }
        Err(_) => {
            tracing::warn!("the request log was too slow to say why requests failed");
            return HashMap::new();
        }
    };
    found
        .into_iter()
        .filter_map(|e| {
            let at = usize::try_from(e.stretch).ok()?.checked_sub(1)?;
            let stretch = asked.get(at)?;
            let reason = OverviewReason {
                error_kind: e.error_kind,
                status: e.status,
                provider: Some(e.provider).filter(|p| !p.is_empty()),
                count: e.count,
            };
            Some(((stretch.project, stretch.from), reason))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-12-28 14:20 UTC);

    fn hour(project: u128, hour: i32, errors: i64) -> Hour {
        Hour {
            project_id: Uuid::from_u128(project),
            hour,
            requests: 100,
            errors,
        }
    }

    #[test]
    fn bad_hours_in_a_row_are_one_and_what_always_fails_is_none() {
        let hours = [
            hour(1, 8, 40),
            hour(1, 9, 50),
            hour(1, 11, 30),
            hour(2, 12, 30),
        ];
        let calm = stretches(&hours, |_| Decimal::ZERO);
        let spans: Vec<_> = calm.iter().map(|b| (b.first, b.last, b.errors)).collect();
        assert_eq!(spans, [(8, 9, 90), (11, 11, 30), (12, 12, 30)]);
        // 40 and 30 aren't three times 15.
        let used_to_it = stretches(&hours, |_| Decimal::from(15));
        let spans: Vec<_> = used_to_it.iter().map(|b| (b.first, b.last)).collect();
        assert_eq!(spans, [(9, 9)]);
    }

    #[test]
    fn a_budget_runs_out_at_the_pace_of_the_week() {
        assert_eq!(runs_out(NOW, 20, 70), Some(NOW + Duration::days(2)));
        assert_eq!(runs_out(NOW, 20, 0), None);
        assert_eq!(runs_out(NOW, i64::MAX, 1), None, "in no year there is");
    }

    #[test]
    fn a_share_is_rounded_down_and_a_budget_without_a_rate_is_used_up() {
        assert_eq!(percent(899, 1000), 89);
        assert_eq!(percent(1500, 1000), 150);
        assert_eq!(percent(5, 0), 100);
        assert_eq!(percent(i64::MAX, 1), i64::MAX);
    }
}

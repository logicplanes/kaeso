use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::future::BoxFuture;
use kaeso_core::cost::{Lacks, Unpriced};
use kaeso_core::currency::RateBook;
use kaeso_core::limits::counters::{Admit, Admitting, Asked, Charged, Dropped, Gate, Window};
use kaeso_core::limits::{
    self, Kind, Level, Limit, Measure, Past, Period, SessionKey, Subject, Target,
};
use kaeso_store::StoreError;
use kaeso_store::pg::limits as store;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::model_api::hooks::{
    Admission, Caller, Counts, Left, Limits, Refusal, Reservation, Serving,
};
use crate::reads::PgReads;
use crate::services::exchange_rates as rates;
use crate::services::usage;
use crate::state::{AppState, CoreState};

mod counters;
mod flights;
pub mod others;
mod valkey;

pub use counters::{Counted, Counters, Finishing};
use others::Heard;
pub use valkey::{Charging, Parts, RAISED_AFTER, Rebuilds, ValkeyCounters};

const IN_FLIGHT_MARGIN: Duration = Duration::from_secs(300);

#[derive(Debug, thiserror::Error)]
pub enum LimitsError {
    #[error("valkey: {0}")]
    Valkey(#[from] redis::RedisError),
    #[error("valkey did not answer in time")]
    Timeout,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("unexpected limit script answer {0:?}")]
    Protocol(Vec<i64>),
    #[error("counters could not be rebuilt")]
    NotRebuilt,
}

fn in_flight_ttl(timeout: Duration) -> i64 {
    i64::try_from(timeout.saturating_add(IN_FLIGHT_MARGIN).as_secs()).unwrap_or(i64::MAX)
}

// How long a started job holds its reservations without news of it. The background job that
// asks providers about unbilled jobs renews the hold of every one still running, so only a job
// Kaeso can no longer reach lets its hold lapse.
pub const JOB_HOLD: Duration = Duration::from_secs(3600);

// The background job that bills ended jobs runs every minute, so asking sooner rarely helps.
const JOB_RETRY: Duration = Duration::from_secs(60);

fn job_retry() -> i64 {
    i64::try_from(JOB_RETRY.as_secs()).unwrap_or(60)
}

#[derive(Debug, Default)]
pub struct Distrusted {
    doubts: Mutex<Doubts>,
}

#[derive(Debug, Default)]
struct Doubts {
    counters: HashMap<String, Doubt>,
    owed: Vec<Owed>,
}

#[derive(Debug, Default)]
struct Doubt {
    until: i64,
    requests: Vec<String>,
    holds: String,
}

/// A charge whose limits couldn't be read when its request ended, so counters it belongs to may
/// lack it. Each is dropped once, before it is read again; PostgreSQL has the usage, or this
/// gateway until it is written.
#[derive(Clone, Debug)]
struct Owed {
    caller: Caller,
    model: Option<Uuid>,
    model_id: String,
    provider: String,
    requests: Vec<String>,
    // The quarter hour it falls in, as no window begins within one.
    at: OffsetDateTime,
    // The start of a job counts in request budgets alone; the others go on holding its worst case.
    starts_job: bool,
    // The counters that have it, or were dropped for it.
    dropped: HashSet<String>,
}

impl Owed {
    fn new(
        caller: &Caller,
        target: Target<'_>,
        request_id: &str,
        at: OffsetDateTime,
        starts_job: bool,
    ) -> Owed {
        Owed {
            caller: caller.clone(),
            model: target.model,
            model_id: target.model_id.to_owned(),
            provider: target.provider.to_owned(),
            requests: vec![request_id.to_owned()],
            at: usage::whole(at, 900),
            starts_job,
            dropped: HashSet::new(),
        }
    }

    fn is_like(&self, o: &Owed) -> bool {
        self.caller == o.caller
            && self.model == o.model
            && self.model_id == o.model_id
            && self.provider == o.provider
            && self.at == o.at
            && self.starts_job == o.starts_job
            && self.dropped == o.dropped
    }

    // Whether the charge may belong to a budget another request counts against. Who is in a
    // shared group isn't known here, so any member's may.
    fn may_count(&self, l: &Limit) -> bool {
        let c = &self.caller;
        let counts = match l.subject {
            Subject::Org(org) => org == c.org_id && self.in_projects(l),
            Subject::Group(_) => {
                l.bound_org == Some(c.org_id)
                    && self.in_projects(l)
                    && c.user_id.is_some()
                    && (!l.each || l.bound == c.user_id)
            }
            _ => l.counts(c.project_id, member_of(c), c.key_id),
        };
        counts
            && l.scope.matches(Target {
                model: self.model,
                model_id: &self.model_id,
                provider: &self.provider,
            })
            && self.is_charged_to(l)
    }

    fn in_projects(&self, l: &Limit) -> bool {
        l.projects.is_empty() || l.projects.contains(&self.caller.project_id)
    }

    fn is_charged_to(&self, l: &Limit) -> bool {
        !self.starts_job || l.kind == Kind::RequestBudget
    }
}

impl Distrusted {
    /// The counters to be dropped, those of charges whose limits aren't known not among them.
    pub fn len(&self) -> usize {
        self.lock().counters.len()
    }

    /// The charges whose limits couldn't be read.
    pub fn owed(&self) -> usize {
        self.lock().owed.len()
    }

    pub fn is_empty(&self) -> bool {
        let doubts = self.lock();
        doubts.counters.is_empty() && doubts.owed.is_empty()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Doubts> {
        self.doubts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, now: i64, doubts: Vec<(String, Doubt)>) {
        let counters = &mut self.lock().counters;
        counters.retain(|_, d| d.until > now);
        for (key, doubt) in doubts {
            let known = counters.entry(key).or_default();
            known.until = known.until.max(doubt.until);
            known.requests.extend(doubt.requests);
            known.holds = doubt.holds;
        }
    }

    fn owe(&self, owed: Owed) {
        let list = &mut self.lock().owed;
        match list.iter_mut().find(|o| o.is_like(&owed)) {
            Some(known) => known.requests.extend(owed.requests),
            None => list.push(owed),
        }
    }

    // Forgets a charge whose counters are dropped, or keeps those that joined it since.
    fn paid(&self, owed: &Owed) {
        let list = &mut self.lock().owed;
        let Some(at) = list.iter().position(|o| {
            o.requests.first() == owed.requests.first() && o.starts_job == owed.starts_job
        }) else {
            return;
        };
        let mut rest = list.remove(at);
        rest.requests
            .drain(..owed.requests.len().min(rest.requests.len()));
        if !rest.requests.is_empty() {
            rest.dropped.clone_from(&owed.dropped);
            list.push(rest);
        }
    }

    fn take(&self, keys: &[String]) -> Vec<(String, Doubt)> {
        let counters = &mut self.lock().counters;
        keys.iter()
            .filter_map(|k| counters.remove(k).map(|d| (k.clone(), d)))
            .collect()
    }

    // The budgets of `applicable` that may lack charges, with their requests and time, each the
    // first time it is asked about.
    fn lacking<'l>(
        &self,
        applicable: &[&'l Limit],
    ) -> Vec<(&'l Limit, Vec<String>, OffsetDateTime)> {
        let mut found = Vec::new();
        for owed in &mut self.lock().owed {
            for l in applicable {
                if owed.may_count(l) && owed.dropped.insert(l.counter(owed.at)) {
                    found.push((*l, owed.requests.clone(), owed.at));
                }
            }
        }
        found
    }
}

/// How long a session's counters outlive its last request: a session resumed within it counts
/// on, one resumed later counts afresh.
pub const SESSION_TTL: Duration = Duration::from_secs(7 * 86_400);

// How long a counter outlives its window: a rolling one by an hour, a calendar one by days to spare.
fn ttl(l: &Limit) -> i64 {
    if let Some(hours) = l.rolling_hours() {
        return (i64::from(hours) + 1) * 3600;
    }
    match l.period {
        Period::Minute => 120,
        Period::Hour => 3 * 3600,
        Period::Day => 3 * 86_400,
        Period::Week => 10 * 86_400,
        Period::Month | Period::Total => 40 * 86_400,
        Period::Session => i64::try_from(SESSION_TTL.as_secs()).unwrap_or(i64::MAX),
    }
}

fn window(l: &Limit, at: OffsetDateTime) -> Window {
    let ttl = ttl(l);
    match l.kind {
        Kind::Duration => Window::Clock { ttl },
        _ if l.period == Period::Session => Window::Session { ttl },
        Kind::RequestRate | Kind::ToolCallRate => Window::Requests,
        Kind::TokenRate => Window::Tokens,
        Kind::TokenBudget | Kind::SpendBudget | Kind::RequestBudget if l.rolling.is_some() => {
            let from = l.start(at).map_or(0, OffsetDateTime::unix_timestamp);
            Window::Rolling { from, ttl }
        }
        Kind::TokenBudget | Kind::SpendBudget | Kind::RequestBudget | Kind::ToolCallBudget => {
            Window::Calendar { ttl }
        }
    }
}

fn counters_of(limits: &[&Limit], at: OffsetDateTime) -> Vec<(String, Window)> {
    limits
        .iter()
        .map(|l| (l.counter(at), window(l, at)))
        .collect()
}

/// What usage amounts to in a limit's units: its spend, its requests, or the tokens it measures.
pub fn units_used(l: &Limit, u: &store::Used) -> i64 {
    match l.kind {
        Kind::SpendBudget => kaeso_core::cost::nano_usd(u.cost),
        Kind::RequestBudget | Kind::RequestRate => u.succeeded,
        Kind::ToolCallBudget | Kind::Duration => 0,
        _ => l.measure.of(u.input, u.output, u.cache_read, u.cache_write),
    }
}

/// What a request adds to a limit: its spend, one request, or the tokens the limit measures.
pub fn units_of(l: &Limit, c: &Charge) -> i64 {
    match l.kind {
        Kind::SpendBudget => c.nano_usd,
        Kind::RequestBudget => c.requests,
        Kind::ToolCallBudget => c.tool_calls,
        Kind::Duration => 0,
        _ if l.measure == kaeso_core::limits::Measure::All => c.tokens,
        _ => l.measure.of(c.input, c.output, c.cache_read, c.cache_write),
    }
}

pub fn member_of(c: &Caller) -> Option<Subject> {
    c.user_id
        .map(Subject::User)
        .or(c.service_account_id.map(Subject::ServiceAccount))
}

pub async fn project_limits(
    state: &CoreState,
    project: Uuid,
) -> Result<Arc<Vec<Limit>>, StoreError> {
    state.reads.project_limits(project).await
}

pub async fn org_limits(state: &CoreState, org: Uuid) -> Result<Arc<Vec<Limit>>, StoreError> {
    state.reads.org_limits(org).await
}

impl PgReads {
    pub(crate) async fn read_project_limits(
        &self,
        project: Uuid,
    ) -> Result<Arc<Vec<Limit>>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .project_limits
            .get_or_refresh(&project.to_string(), move || async move {
                let rows = store::list(&pg, project).await?;
                rows.iter()
                    .map(store::LimitRow::limit)
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }

    pub(crate) async fn read_org_limits(&self, org: Uuid) -> Result<Arc<Vec<Limit>>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .org_limits
            .get_or_refresh(&org.to_string(), move || async move {
                let rows = store::list_of_org(&pg, org).await?;
                rows.iter()
                    .map(store::LimitRow::limit)
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }

    pub(crate) fn recent_member_groups(&self, org: Uuid, user: Uuid) -> Option<Arc<Vec<Uuid>>> {
        self.caches
            .member_group_ids
            .recent(&format!("{org}:{user}"))
    }

    pub(crate) async fn read_member_groups(
        &self,
        org: Uuid,
        user: Uuid,
    ) -> Result<Arc<Vec<Uuid>>, StoreError> {
        let pg = self.pg.clone();
        let found = self
            .caches
            .member_group_ids
            .get_or_refresh(&format!("{org}:{user}"), move || async move {
                kaeso_store::pg::groups::ids_of_user(&pg, org, user)
                    .await
                    .map(Some)
            })
            .await?;
        Ok(found.unwrap_or_default())
    }
}

/// The limits a project's requests may count against: the project's own and its
/// organization's, which [`Limit::counts`] narrows to those that count the project.
#[derive(Clone, Debug)]
pub struct Applying {
    project: Arc<Vec<Limit>>,
    org: Arc<Vec<Limit>>,
    /// The organization's group limits of the groups the request's member is in, bound to them.
    groups: Vec<Limit>,
}

impl Applying {
    pub fn iter(&self) -> impl Iterator<Item = &Limit> {
        self.project
            .iter()
            .chain(self.org.iter())
            .chain(self.groups.iter())
    }

    pub fn admitting(&self, caller: &Caller, target: Target<'_>, timeout: Duration) -> Vec<&Limit> {
        limits::applicable(
            self.iter(),
            caller.project_id,
            member_of(caller),
            caller.key_id,
            target,
        )
        .into_iter()
        .filter(|l| l.kind != Kind::TokenRate || timeout <= Duration::from_secs(24 * 60 * 60))
        .collect()
    }

    // The limits that count a request to any of `targets`, each once, those of its session bound
    // to it.
    fn of_any(
        &self,
        caller: &Caller,
        targets: &[Target<'_>],
        session: Option<&SessionKey>,
        timeout: Duration,
    ) -> (Vec<&Limit>, Vec<Limit>) {
        let mut own: Vec<&Limit> = Vec::new();
        let mut of_session: Vec<Limit> = Vec::new();
        for target in targets {
            for l in self.admitting(caller, *target, timeout) {
                if !own.iter().any(|o| o.id == l.id) {
                    own.push(l);
                }
            }
            for l in self.of_session(caller, *target, session) {
                if !of_session.iter().any(|o| o.id == l.id) {
                    of_session.push(l);
                }
            }
        }
        (own, of_session)
    }

    /// The limits each session has that count this request of `session`, bound to it.
    pub fn of_session(
        &self,
        caller: &Caller,
        target: Target<'_>,
        session: Option<&SessionKey>,
    ) -> Vec<Limit> {
        session.map_or_else(Vec::new, |s| {
            limits::applicable_to_session(
                self.iter(),
                caller.project_id,
                member_of(caller),
                caller.key_id,
                target,
                s,
            )
        })
    }

    /// Whether a limit of each session counts this request: admission then has work to do.
    pub fn limits_session(&self, caller: &Caller, target: Target<'_>) -> bool {
        self.iter().any(|l| {
            l.period == Period::Session
                && l.counts(caller.project_id, member_of(caller), caller.key_id)
                && l.scope.matches(target)
        })
    }

    /// Whether a spend budget counts this request, its session's included.
    pub fn budgets_spend(
        &self,
        caller: &Caller,
        target: Target<'_>,
        timeout: Duration,
        session: Option<&SessionKey>,
    ) -> bool {
        self.admitting(caller, target, timeout)
            .iter()
            .any(|l| l.kind == Kind::SpendBudget)
            || self
                .of_session(caller, target, session)
                .iter()
                .any(|l| l.kind == Kind::SpendBudget)
    }

    /// Whether a session's tool call budget counts this request, so its reply's tool calls must
    /// be counted.
    pub fn counts_session_tool_calls(&self, caller: &Caller, target: Target<'_>) -> bool {
        self.iter().any(|l| {
            l.kind == Kind::ToolCallBudget
                && l.counts(caller.project_id, member_of(caller), caller.key_id)
                && l.scope.matches(target)
        })
    }
}

/// The session a request counts in for limits: the one its client names, as the key and member
/// that sent it. Only chat requests the gateway makes count; other requests, those the console
/// makes and those a source reports belong to no session here.
pub fn session_of(
    caller: &Caller,
    kind: kaeso_kpp::RequestKind,
    source: crate::model_api::hooks::Source,
    client: Option<&crate::model_api::client_session::ClientSession>,
) -> Option<SessionKey> {
    if kind != kaeso_kpp::RequestKind::Generate || source != crate::model_api::hooks::Source::Api {
        return None;
    }
    client.map(|c| SessionKey::of(&c.session, caller.key_id, member_of(caller)))
}

/// The limits a request of `user` in `project` may count against. A group's limits bind to the
/// member here; the groups are read only when the organization has a group's limit.
pub async fn limits_for(
    state: &CoreState,
    org: Uuid,
    project: Uuid,
    user: Option<Uuid>,
) -> Result<Applying, StoreError> {
    let (project, org_list) = tokio::join!(project_limits(state, project), org_limits(state, org));
    let org_list = org_list?;
    let groups = match user {
        Some(user)
            if org_list
                .iter()
                .any(|l| matches!(l.subject, Subject::Group(_))) =>
        {
            let of = member_groups(state, org, user).await?;
            org_list
                .iter()
                .filter(|l| matches!(l.subject, Subject::Group(g) if of.contains(&g)))
                .map(|l| l.bound_to(org, user))
                .collect()
        }
        _ => Vec::new(),
    };
    Ok(Applying {
        project: project?,
        org: org_list,
        groups,
    })
}

/// The limits a request starts under, kept with it for when they can't be read at its end.
pub async fn known_to(state: &CoreState, caller: &Caller) -> Option<Arc<Applying>> {
    limits_for(state, caller.org_id, caller.project_id, caller.user_id)
        .await
        .ok()
        .map(Arc::new)
}

/// The groups `user` is in, in `org`, as group limits read them.
pub async fn member_groups(
    state: &CoreState,
    org: Uuid,
    user: Uuid,
) -> Result<Arc<Vec<Uuid>>, StoreError> {
    state.reads.member_groups(org, user).await
}

/// Forgets the groups of people whose groups changed.
pub async fn forget_member_groups(state: &AppState, org: Uuid, users: &[Uuid]) {
    for user in users {
        state
            .caches
            .member_group_ids
            .invalidate(&format!("{org}:{user}"))
            .await;
    }
}

// A tool call counts when it is admitted, in the same per-second counter as a request rate, so
// the limits page reads it the same way. Like model requests, it passes unchecked when the
// counters can't be reached.
pub async fn admit_tool_call(
    state: &CoreState,
    (org, project): (Uuid, Uuid),
    member: Option<Subject>,
    key: Option<Uuid>,
    at: OffsetDateTime,
) -> Result<(), Refusal> {
    let user = match member {
        Some(Subject::User(u)) => Some(u),
        _ => None,
    };
    let all = match limits_for(state, org, project, user).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "limits unavailable; the tool call passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "limits").increment(1);
            return Ok(());
        }
    };
    let applicable = kaeso_core::limits::applicable_to_tools(all.iter(), project, member, key);
    count_one(state, &applicable, at, None).await
}

// A request that reaches a provider outside the model pipeline, such as asking how a video job
// stands or listing voices, spends the provider's quota with the organization's key, so it counts
// against the request rates of its project, member and key, and of its model's limits when it
// has one. It holds no reservation and passes unchecked when the counters can't be reached.
pub async fn admit_follow_up(
    state: &CoreState,
    caller: &Caller,
    target: Option<Target<'_>>,
    at: OffsetDateTime,
) -> Result<(), Refusal> {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "limits unavailable; the request passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "limits").increment(1);
            return Ok(());
        }
    };
    let applicable = kaeso_core::limits::applicable_to_follow_ups(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    count_one(state, &applicable, at, target.map(|t| t.provider)).await
}

// Asked before a request's guardrails run, so a caller over its request rate can't make Kaeso
// call them; counts nothing, as the request is counted when it is admitted or blocked.
pub async fn within_request_rates(
    state: &CoreState,
    caller: &Caller,
    at: OffsetDateTime,
) -> Result<(), Refusal> {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "limits unavailable; the request passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "limits").increment(1);
            return Ok(());
        }
    };
    let applicable: Vec<&Limit> = kaeso_core::limits::applicable_to_follow_ups(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        None,
    )
    .into_iter()
    .filter(|l| l.enforced())
    .collect();
    if applicable.is_empty() {
        return Ok(());
    }
    let now = at.unix_timestamp();
    let names: Vec<String> = applicable.iter().map(|l| l.counter(at)).collect();
    let Ok(windows) = state.counters.rates(now, &names).await else {
        tracing::warn!("rate counters unavailable; the request passes unchecked");
        metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
        return Ok(());
    };
    let book = rates::book(state);
    for (l, live) in applicable.iter().zip(&windows) {
        let used: i64 = live.iter().map(|(_, n)| n).sum();
        if used >= l.units(&book) {
            let oldest = live.iter().map(|(s, _)| *s).min().unwrap_or(now);
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            return Err(refusal(l, at, Why::Over(oldest + 60 - now), None));
        }
    }
    Ok(())
}

// `provider` names the provider a refusal by a limit on it blames: the request's own.
async fn count_one(
    state: &CoreState,
    applicable: &[&Limit],
    at: OffsetDateTime,
    provider: Option<&str>,
) -> Result<(), Refusal> {
    if applicable.is_empty() {
        return Ok(());
    }
    let now = at.unix_timestamp();
    let names: Vec<String> = applicable.iter().map(|l| l.counter(at)).collect();
    let windows = match state.counters.count(now, &names).await {
        Ok(windows) => windows,
        Err(e) => {
            tracing::warn!(error = %e, "rate counters unavailable; the call passes unchecked");
            metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
            return Ok(());
        }
    };
    let book = rates::book(state);
    let mut refused = None;
    for (l, live) in applicable.iter().zip(&windows) {
        let used: i64 = live.iter().map(|(_, n)| n).sum();
        if refused.is_none() && used > l.units(&book) {
            let oldest = live.iter().map(|(s, _)| *s).min().unwrap_or(now);
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            let by = provider.map(|id| Serving {
                id: id.to_owned(),
                name: provider_name(id),
            });
            refused = Some(refusal(l, at, Why::Over(oldest + 60 - now), by.as_ref()));
        }
    }
    if refused.is_some() {
        let _ = state.counters.uncount(now, &names).await;
    }
    refused.map_or(Ok(()), Err)
}

/// Whether a session that has run up `spent_nano_usd` so far still fits every hard spend budget
/// of its project, member, key and model, as their counters stand now.
pub async fn session_within_budgets(
    state: &CoreState,
    caller: &Caller,
    target: (Uuid, &str, &Serving),
    at: OffsetDateTime,
    spent_nano_usd: i64,
) -> Result<(), Refusal> {
    hard_spend(state, caller, target, at, |used, limit| {
        used.saturating_add(spent_nano_usd) >= limit
    })
    .await
}

/// Whether every hard spend budget of the target has room for `worst_nano_usd` more, as
/// admission counts it: a budget that is used up refuses, one that fits it exactly doesn't.
pub async fn spend_fits(
    state: &CoreState,
    caller: &Caller,
    target: (Uuid, &str, &Serving),
    at: OffsetDateTime,
    worst_nano_usd: i64,
) -> Result<(), Refusal> {
    hard_spend(state, caller, target, at, |used, limit| {
        used >= limit || used.saturating_add(worst_nano_usd) > limit
    })
    .await
}

async fn hard_spend(
    state: &CoreState,
    caller: &Caller,
    (model, model_id, provider): (Uuid, &str, &Serving),
    at: OffsetDateTime,
    over: impl Fn(i64, i64) -> bool,
) -> Result<(), Refusal> {
    let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await else {
        return Ok(());
    };
    let applicable = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        Target::new(model, model_id, &provider.id),
    );
    if let Err(e) = settle(state, &applicable, at).await {
        tracing::warn!(error = %e, "cannot drop the budget counters of a failed charge");
    }
    for l in applicable
        .into_iter()
        .filter(|l| l.kind == Kind::SpendBudget && l.enforced())
    {
        let used = current(state, caller.project_id, l, at).await.unwrap_or(0);
        if over(used, l.units(&rates::book(state))) {
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            return Err(refusal(l, at, Why::Over(0), Some(provider)));
        }
    }
    Ok(())
}

pub async fn forget(state: &AppState, project: Uuid) {
    state
        .caches
        .project_limits
        .invalidate(&project.to_string())
        .await;
}

pub async fn forget_org(state: &AppState, org: Uuid) {
    state.caches.org_limits.invalidate(&org.to_string()).await;
}

/// Forgets the cached limits of an organization and every project of it, which carry its time zone.
pub async fn forget_all_of_org(state: &AppState, org: Uuid) -> Result<(), StoreError> {
    forget_org(state, org).await;
    for project in kaeso_store::pg::projects::ids_of_org(&state.pg, org).await? {
        forget(state, project).await;
    }
    Ok(())
}

/// What `l` has used in `past`: across its organization's projects for an organization's or
/// a group's limit, else in `project`.
pub async fn used_by(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    past: Past,
) -> Result<store::Used, LimitsError> {
    state.valkey_counters.used_by(project, l, past).await
}

/// As [`ValkeyCounters::hear`].
pub async fn hear_others(
    state: &AppState,
    limits: impl IntoIterator<Item = &Limit>,
    at: OffsetDateTime,
) -> Heard {
    let limits: Vec<&Limit> = limits.into_iter().collect();
    state.valkey_counters.hear(&limits, at).await
}

/// As [`ValkeyCounters::raise`].
pub async fn raise(
    state: &AppState,
    project: Uuid,
    l: &Limit,
    at: OffsetDateTime,
) -> Result<bool, LimitsError> {
    state.valkey_counters.raise(project, l, at).await
}

fn noun(subject: Subject) -> &'static str {
    match subject.level() {
        Level::Org => "the organization's",
        Level::Project => "the project's",
        Level::Member => "the member's",
        Level::Key => "this key's",
        Level::Group => "your group's",
    }
}

#[derive(Clone, Copy)]
enum Why {
    Over(i64),
    Busy,
    HeldByJobs,
    // A transcription, a translation or a voice change is made smaller by shorter audio, and the
    // spend of a web search by leaving it out, not by fewer output tokens.
    TooLarge { audio: bool, searches: bool },
}

// What part of a limit's scope the refused request fell under: its provider when the limit names
// it, so a limit on a whole provider says which; else its model.
fn scope_words(l: &Limit, by: Option<&Serving>) -> String {
    if l.scope.is_every() {
        return String::new();
    }
    match by {
        Some(p) if l.scope.names_provider(&p.id) => format!(" for {}", p.name),
        _ => " for this model".to_owned(),
    }
}

// A follow-up knows only the provider's id; a custom provider is named by it.
fn provider_name(id: &str) -> String {
    kaeso_core::provider::provider(id).map_or_else(|| id.to_owned(), |p| p.name.to_owned())
}

fn refusal(l: &Limit, now: OffsetDateTime, why: Why, by: Option<&Serving>) -> Refusal {
    let scope = scope_words(l, by);
    match why {
        Why::Busy => Refusal {
            status: 429,
            message: format!(
                "{} {}{scope} is nearly used up by requests in progress; retry in a moment.",
                capitalise(noun(l.subject)),
                l.describe()
            ),
            retry_after: Some(Duration::from_secs(1)),
            retry: None,
            param: None,
            left: None,
        },
        Why::HeldByJobs => Refusal {
            status: 429,
            message: format!(
                "{} {}{scope} is held by videos still being made; retry once they have ended.",
                capitalise(noun(l.subject)),
                l.describe()
            ),
            retry_after: Some(JOB_RETRY),
            retry: None,
            param: None,
            left: None,
        },
        Why::TooLarge { audio: true, .. } => Refusal {
            status: 429,
            message: format!(
                "This request could exceed {} {}{scope}; send shorter audio.",
                noun(l.subject),
                l.describe()
            ),
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::Futile),
            param: None,
            left: None,
        },
        Why::TooLarge { searches: true, .. } if l.kind == Kind::SpendBudget => Refusal {
            status: 429,
            message: format!(
                "This request could exceed {} {}{scope}; send it without a web search.",
                noun(l.subject),
                l.describe()
            ),
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::Futile),
            param: None,
            left: None,
        },
        Why::TooLarge { .. } => Refusal {
            status: 429,
            message: format!(
                "This request could exceed {} {}{scope}; ask for fewer output tokens.",
                noun(l.subject),
                l.describe()
            ),
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::Futile),
            param: None,
            left: None,
        },
        Why::Over(retry) if l.kind.is_rate() => {
            let secs = u64::try_from(retry.max(1)).unwrap_or(1);
            Refusal {
                status: 429,
                message: format!(
                    "Rate limit reached: {} {}{scope}; retry in {}.",
                    noun(l.subject),
                    l.describe(),
                    crate::auth::throttle::wait(secs)
                ),
                retry_after: Some(Duration::from_secs(secs)),
                retry: None,
                param: None,
                left: None,
            }
        }
        Why::Over(_) if l.period == Period::Session => Refusal {
            status: 429,
            message: format!(
                "Session limit reached: {} {}{scope}; start a new session.",
                noun(l.subject),
                l.describe()
            ),
            // The session never frees it up; a new session, or a raised limit, can pass.
            retry_after: None,
            retry: Some(kaeso_kpp::Retry::AfterReset),
            param: None,
            left: None,
        },
        Why::Over(retry) => {
            // A rolling window frees up as its oldest hour leaves it, which admission works out in
            // whole seconds from the second `now` falls in, so that hour ends exactly.
            let reset_at = match l.rolling {
                Some(_) => (retry > 0)
                    .then(|| OffsetDateTime::from_unix_timestamp(now.unix_timestamp() + retry).ok())
                    .flatten(),
                None => l.resets_at(now),
            };
            let at = |t: OffsetDateTime| {
                t.format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default()
            };
            let resets = match (l.rolling, reset_at) {
                (Some(_), Some(t)) => format!("its oldest use leaves the window at {}.", at(t)),
                (Some(_), None) => "it frees up as its oldest use leaves the window.".to_owned(),
                (None, Some(t)) => format!("it resets at {}.", at(t)),
                (None, None) => "it does not reset, so raise the limit to continue.".to_owned(),
            };
            Refusal {
                status: 429,
                message: format!(
                    "Budget used up: {} {}{scope}; {resets}",
                    noun(l.subject),
                    l.describe()
                ),
                // A total budget has no reset and so no `Retry-After`; it is still a used-up
                // quota, which only a raised limit lifts.
                retry_after: reset_at.map(|t| until(now, t)),
                retry: Some(kaeso_kpp::Retry::AfterReset),
                param: None,
                left: None,
            }
        }
    }
}

// The wait until a budget's period resets, in whole seconds rounded up so a retry at that
// moment finds the new period.
fn until(now: OffsetDateTime, reset: OffsetDateTime) -> Duration {
    let left = reset - now;
    let secs = left.whole_seconds().max(0) + i64::from(left.subsec_nanoseconds() > 0);
    Duration::from_secs(u64::try_from(secs.max(1)).unwrap_or(1))
}

fn unpriced_refusal(subject: Subject, u: &Unpriced) -> Refusal {
    let feature = &u.feature;
    let message = match (subject.level(), u.lacks) {
        (Level::Org, Some(Lacks::Cap(cap))) => {
            format!("The organization has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Project, Some(Lacks::Cap(cap))) => {
            format!("The project has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Member, Some(Lacks::Cap(cap))) => {
            format!("The member has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Key, Some(Lacks::Cap(cap))) => {
            format!("This key has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Group, Some(Lacks::Cap(cap))) => {
            format!("Your group has a spend budget, so a web search needs `{cap}`.")
        }
        (Level::Org, Some(Lacks::Price)) => {
            "The organization has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Project, Some(Lacks::Price)) => {
            "The project has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Member, Some(Lacks::Price)) => {
            "The member has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Key, Some(Lacks::Price)) => {
            "This key has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (Level::Group, Some(Lacks::Price)) => {
            "Your group has a spend budget, so a web search needs a price in Models › Prices."
                .to_owned()
        }
        (level, None) => unpriced_message(level, feature),
    };
    Refusal {
        status: 403,
        message,
        retry_after: None,
        retry: None,
        param: Some(u.param),
        left: None,
    }
}

fn unpriced_message(level: Level, feature: &str) -> String {
    match level {
        Level::Org => format!(
            "The organization has a spend budget that can't price `{feature}`; ask an admin."
        ),
        Level::Project => {
            format!("The project has a spend budget that can't price `{feature}`; ask an admin.")
        }
        Level::Member => {
            format!("The member has a spend budget that can't price `{feature}`; ask an admin.")
        }
        Level::Key => {
            format!("This key has a spend budget that can't price `{feature}`; ask an admin.")
        }
        Level::Group => {
            format!("Your group has a spend budget that can't price `{feature}`; ask an admin.")
        }
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

// Admits a request with its session's limits bound to `session`; `None` when `gated` and the
// session is one more than its key and member may start today.
async fn admit_in(
    state: &CoreState,
    a: &Admission,
    all: &Applying,
    targets: &[Target<'_>],
    (session, gated): (Option<SessionKey>, bool),
) -> Option<Result<Reservation, Refusal>> {
    let (mut applicable, sessions) = all.of_any(&a.caller, targets, session.as_ref(), a.timeout);
    applicable.extend(sessions.iter());
    if applicable.is_empty() {
        return Some(Ok(Reservation::default()));
    }
    if let Some(u) = &a.unpriced
        && let Some(l) = applicable
            .iter()
            .filter(|l| l.kind == Kind::SpendBudget)
            .max_by_key(|l| l.subject.level())
    {
        metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
        return Some(Err(unpriced_refusal(l.subject, u)));
    }
    if let Err(e) = settle(state, &applicable, a.at).await {
        return Some(fail(&applicable, &e));
    }
    let gate = (gated && !sessions.is_empty())
        .then(|| session.as_ref().map(|s| (session_gate(a, a.at), s)))
        .flatten();
    let book = rates::book(state);
    for attempt in 0..2 {
        let refused = |i: usize, why: Why| {
            let l = applicable.get(i).copied().ok_or_else(unavailable)?;
            metrics::counter!(crate::metrics::LIMIT_REFUSALS, "kind" => l.kind.as_str(), "level" => l.subject.level().as_str()).increment(1);
            let mut r = refusal(l, a.at, why, Some(&a.provider));
            // Nothing is left of a limit that is used up or held by requests in flight.
            r.left = match why {
                Why::Over(retry) => left(l, a.at, l.units(&book), retry, &book),
                Why::Busy => left(l, a.at, l.units(&book), 1, &book),
                Why::HeldByJobs => left(l, a.at, l.units(&book), job_retry(), &book),
                Why::TooLarge { .. } => None,
            };
            Err(r)
        };
        let gate = gate.as_ref().map(|(sessions, session)| Gate {
            sessions: sessions.as_str(),
            session: session.as_str(),
            most: i64::from(limits::MAX_SESSIONS_PER_DAY),
        });
        match run_admit(state, a, &applicable, gate).await {
            Ok(Admit::Pass(used)) => {
                let mut held = reservation(a, targets, &applicable);
                held.left = applicable
                    .iter()
                    .zip(used)
                    .filter_map(|(l, (used, reset))| left(l, a.at, used, reset, &book))
                    .collect();
                if !sessions.is_empty() {
                    held.session.clone_from(&session);
                }
                return Some(Ok(held));
            }
            Ok(Admit::OverCap) => return None,
            Ok(Admit::Refused(i, retry)) => return Some(refused(i, Why::Over(retry))),
            Ok(Admit::Busy(i)) => return Some(refused(i, Why::Busy)),
            Ok(Admit::HeldByJobs(i)) => return Some(refused(i, Why::HeldByJobs)),
            Ok(Admit::TooLarge(i)) => {
                return Some(refused(
                    i,
                    Why::TooLarge {
                        audio: a.sends_audio,
                        searches: a.runs_searches,
                    },
                ));
            }
            Ok(Admit::Missing(list)) if attempt == 0 => {
                let missing: Vec<&Limit> = list
                    .into_iter()
                    .filter_map(|i| applicable.get(i).copied())
                    .collect();
                let project = a.caller.project_id;
                let failed = state.counters.build(project, &missing, a.at, false).await;
                if let Some(e) = failed.first() {
                    return Some(fail(&applicable, e));
                }
            }
            Ok(Admit::Missing(_)) => {
                return Some(fail(&applicable, &LimitsError::NotRebuilt));
            }
            Err(e) => return Some(fail(&applicable, &e)),
        }
    }
    Some(fail(&applicable, &LimitsError::NotRebuilt))
}

// The sessions a key and member started today, which `ADMIT` counts against
// `MAX_SESSIONS_PER_DAY`.
fn session_gate(a: &Admission, at: OffsetDateTime) -> String {
    let owner = SessionKey::overflow(a.caller.key_id, member_of(&a.caller));
    format!("sessgate:{}:{}", owner.as_str(), at.date())
}

#[derive(Debug, Default)]
pub struct ValkeyLimits;

impl Limits for ValkeyLimits {
    fn admits_unlimited(&self) -> bool {
        false
    }

    fn admit<'a>(
        &'a self,
        state: &'a AppState,
        a: &'a Admission,
    ) -> BoxFuture<'a, Result<Reservation, Refusal>> {
        Box::pin(async move {
            let all = match limits_for(
                state,
                a.caller.org_id,
                a.caller.project_id,
                a.caller.user_id,
            )
            .await
            {
                Ok(l) => l,
                Err(e) => {
                    tracing::error!(error = %e, "cannot load limits; refusing the request");
                    return Err(Refusal {
                        status: 503,
                        message:
                            "Kaeso cannot check this project's limits right now; try again shortly."
                                .into(),
                        retry_after: Some(RECHECK_AFTER),
                        retry: None,
                        param: None,
                        left: None,
                    });
                }
            };
            let targets: Vec<Target<'_>> = std::iter::once((&a.catalogue_model_id, &a.model_id))
                .chain(a.further.iter().map(|(id, model)| (id, model)))
                .map(|(id, model)| Target::new(*id, model, &a.provider.id))
                .collect();
            match admit_in(state, a, &all, &targets, (a.session.clone(), true)).await {
                Some(done) => done,
                // The key and member started too many sessions today: this one shares their
                // overflow session's counters.
                None => {
                    let overflow = SessionKey::overflow(a.caller.key_id, member_of(&a.caller));
                    admit_in(state, a, &all, &targets, (Some(overflow), false))
                        .await
                        .unwrap_or_else(|| fail(&[], &LimitsError::NotRebuilt))
                }
            }
        })
    }

    fn release<'a>(
        &'a self,
        state: &'a AppState,
        held: &'a Reservation,
        request_id: &'a str,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if let Err(e) = release(state, held, request_id).await {
                metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "reservation")
                    .increment(1);
                tracing::warn!(error = %e, "cannot release a failed step's reservation; it expires with its timeout");
            }
        })
    }
}

const RECHECK_AFTER: Duration = crate::model_api::errors::STORE_RETRY_AFTER;

fn unavailable() -> Refusal {
    Refusal {
        status: 503,
        message: "Kaeso cannot check this project's hard budgets right now; try again shortly."
            .into(),
        retry_after: Some(RECHECK_AFTER),
        retry: None,
        param: None,
        left: None,
    }
}

// What the reply header says of a limit: its name, amount, what is left and when it frees up.
// Only enforced limits (rates and hard budgets) are reported; `used` is -1 for the others.
fn left(l: &Limit, at: OffsetDateTime, used: i64, reset: i64, book: &RateBook) -> Option<Left> {
    if !l.enforced() || used < 0 {
        return None;
    }
    let kind = match (l.kind, l.measure) {
        (Kind::RequestRate | Kind::RequestBudget, _) => "requests",
        (Kind::TokenRate | Kind::TokenBudget, Measure::All) => "tokens",
        (Kind::TokenRate | Kind::TokenBudget, Measure::Input) => "input_tokens",
        (Kind::TokenRate | Kind::TokenBudget, Measure::Output) => "output_tokens",
        (Kind::TokenRate | Kind::TokenBudget, Measure::Cached) => "cached_tokens",
        (Kind::SpendBudget, _) => "spend",
        (Kind::ToolCallRate | Kind::ToolCallBudget, _) => "tool_calls",
        (Kind::Duration, _) => "seconds",
    };
    // A rolling window frees its oldest hour next, which admission works out.
    let reset = if l.period == Period::Session {
        None
    } else if l.kind.is_rate() || l.rolling.is_some() {
        Some(reset.max(0))
    } else {
        l.resets_at(at).map(|t| (t - at).whole_seconds().max(0))
    };
    let window = match (l.rolling, l.period) {
        (Some(days), Period::Day) => format!("{days}d"),
        (Some(hours), _) => format!("{hours}h"),
        (None, p) => p.as_str().to_owned(),
    };
    let counts = match l.kind {
        Kind::RequestRate | Kind::RequestBudget => Counts::Requests,
        Kind::TokenRate | Kind::TokenBudget => Counts::Tokens(l.measure),
        Kind::SpendBudget => Counts::Spend,
        Kind::ToolCallRate | Kind::ToolCallBudget => Counts::ToolCalls,
        Kind::Duration => Counts::Seconds,
    };
    let window_minutes = match (l.rolling, l.period) {
        (Some(days), Period::Day) => Some(i64::from(days) * 1440),
        (Some(hours), _) => Some(i64::from(hours) * 60),
        (None, p) => window_minutes(p),
    };
    Some(Left {
        name: format!(
            "{}.{kind}.{window}",
            if l.each {
                "group_each"
            } else {
                l.subject.level().as_str()
            }
        ),
        model: !l.scope.models.is_empty() || !l.scope.named.is_empty(),
        provider: !l.scope.providers.is_empty(),
        spend: l.kind == Kind::SpendBudget,
        limit: l.units(book),
        remaining: l.units(book).saturating_sub(used).max(0),
        reset,
        counts,
        budget: !l.kind.is_rate(),
        window_minutes,
    })
}

// A month counts as 30 days, as clients that name a window by its length take it.
fn window_minutes(p: Period) -> Option<i64> {
    match p {
        Period::Minute => Some(1),
        Period::Hour => Some(60),
        Period::Day => Some(1440),
        Period::Week => Some(10_080),
        Period::Month => Some(43_200),
        Period::Total | Period::Session => None,
    }
}

fn reserves(l: &Limit) -> bool {
    l.kind == Kind::TokenRate || (!l.kind.is_rate() && l.enforced())
}

fn reservation(a: &Admission, targets: &[Target<'_>], applicable: &[&Limit]) -> Reservation {
    let holds = |of: &dyn Fn(&Limit) -> bool| {
        applicable
            .iter()
            .filter(|l| reserves(l) && of(l))
            .map(|l| l.holds(a.at))
            .collect::<Vec<_>>()
    };
    let beside = match targets {
        [own, _, ..] => Some(holds(&|l| !l.scope.matches(*own))),
        _ => None,
    };
    Reservation {
        holds: holds(&|_| true),
        beside,
        ttl: in_flight_ttl(a.timeout),
        left: Vec::new(),
        session: None,
    }
}

pub async fn release(
    state: &CoreState,
    held: &Reservation,
    request_id: &str,
) -> Result<(), LimitsError> {
    if !held.is_held() {
        return Ok(());
    }
    state.counters.release(request_id, &held.holds).await
}

pub async fn extend(
    state: &CoreState,
    held: &Reservation,
    request_id: &str,
) -> Result<(), LimitsError> {
    if !held.is_held() {
        return Ok(());
    }
    let until = state.clock.now().unix_timestamp().saturating_add(held.ttl);
    state
        .counters
        .extend(request_id, &held.holds, until, held.ttl)
        .await
}

fn fail(applicable: &[&Limit], error: &LimitsError) -> Result<Reservation, Refusal> {
    metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "limits").increment(1);
    if applicable.iter().any(|l| !l.kind.is_rate() && l.hard) {
        tracing::warn!(
            error = %error,
            "limit counters unavailable; refusing a request under a hard budget"
        );
        Err(unavailable())
    } else {
        tracing::warn!(
            error = %error,
            "limit counters unavailable; the request passes unchecked"
        );
        metrics::counter!(crate::metrics::FAIL_OPEN, "reason" => "valkey").increment(1);
        Ok(Reservation::default())
    }
}

async fn run_admit(
    state: &CoreState,
    a: &Admission,
    applicable: &[&Limit],
    gate: Option<Gate<'_>>,
) -> Result<Admit, LimitsError> {
    let book = rates::book(state);
    let asked = applicable
        .iter()
        .map(|l| Asked {
            counter: l.counter(a.at),
            holds: l.holds(a.at),
            window: window(l, a.at),
            units: l.units(&book),
            enforced: l.enforced(),
            reserve: a.worst.units(l.kind, l.measure),
            bounded: match l.kind {
                Kind::SpendBudget => a.spend_bounded,
                // A request's tool calls are never known before its reply, so the session's own
                // average stands in for them, as for any request whose worst case is known.
                Kind::ToolCallBudget => true,
                _ => a.worst.bounded,
            },
        })
        .collect();
    let asks = Admitting {
        now: a.at.unix_timestamp(),
        request: &a.request_id.to_string(),
        limits: asked,
        gate,
        hold_for: in_flight_ttl(a.timeout),
    };
    state.counters.admit(asks).await
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Charge {
    /// Every token, as `cost::total_tokens` counts them; the rest split them for measures.
    pub tokens: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub nano_usd: i64,
    pub succeeded: bool,
    /// What it adds to request budgets: one for a request that succeeded, none for the end of a
    /// job, whose request counted when it was started.
    pub requests: i64,
    /// The tool calls its reply made, which a session's tool call budget counts.
    pub tool_calls: i64,
    /// The write its usage goes to PostgreSQL with.
    pub write: Uuid,
}

/// Builds the counters of the limits an observed request is charged to, as admission does for
/// the gateway's own requests, so its charge and the alerts it crosses land. Runs before the
/// request's usage is buffered: a rebuild counts buffered usage, and would count it twice.
pub async fn prepare_observed(
    state: &CoreState,
    caller: &Caller,
    target: Target<'_>,
    at: OffsetDateTime,
) {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(all) => all,
        Err(e) => {
            tracing::warn!(error = %e, "cannot read the project's limits for an observed request");
            return;
        }
    };
    let applicable = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    let budgets: Vec<&Limit> = applicable
        .into_iter()
        .filter(|l| !l.kind.is_rate())
        .collect();
    for e in build_each(state, caller, &budgets, at).await {
        tracing::warn!(error = %e, "cannot build a limit counter for an observed request");
    }
}

/// Adds what a request used to the counters of its limits. `known` are the limits it was admitted
/// under, for when PostgreSQL can't say which ones apply now.
pub async fn charge(
    state: &CoreState,
    caller: &Caller,
    target: Target<'_>,
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
    usage: Charge,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    charge_session(
        state,
        caller,
        (target, None),
        known,
        (request_id, at),
        usage,
    )
    .await
}

/// Charges a request as [`charge`] does, and the limits of its session too.
pub async fn charge_session(
    state: &CoreState,
    caller: &Caller,
    (target, session): (Target<'_>, Option<&SessionKey>),
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
    usage: Charge,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    let owed = || Owed::new(caller, target, request_id, at, false);
    let all = limits_to_charge(state, caller, known, owed).await?;
    let sessions = all.limits().of_session(caller, target, session);
    let applicable = limits::applicable(
        all.limits().iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    let charged: Vec<&Limit> = applicable
        .into_iter()
        .filter(|l| l.kind != Kind::RequestRate)
        .chain(sessions.iter())
        .collect();
    charge_all(state, &all, &charged, (request_id, at), usage, owed).await
}

// The limits a charge counts against.
enum ToCharge<'a> {
    Current(Applying),
    // They can't be read: those its request was admitted under.
    Known(&'a Applying),
}

impl ToCharge<'_> {
    fn limits(&self) -> &Applying {
        match self {
            ToCharge::Current(all) => all,
            ToCharge::Known(all) => all,
        }
    }
}

// The limits a charge counts against. When neither PostgreSQL nor its request says which they
// are, the charge is owed: every counter it may belong to is dropped before it is read again.
async fn limits_to_charge<'a>(
    state: &CoreState,
    caller: &Caller,
    known: Option<&'a Applying>,
    owed: impl Fn() -> Owed,
) -> Result<ToCharge<'a>, LimitsError> {
    let e = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(all) => return Ok(ToCharge::Current(all)),
        Err(e) => e,
    };
    if let Some(all) = known {
        tracing::warn!(error = %e, "cannot read the limits a request counts against; charging those it was admitted under");
        return Ok(ToCharge::Known(all));
    }
    tracing::warn!(error = %e, "cannot read the limits a request counts against; their counters are rebuilt before they are read again");
    state.distrusted.owe(owed());
    Err(e.into())
}

async fn charge_all(
    state: &CoreState,
    all: &ToCharge<'_>,
    charged: &[&Limit],
    (request_id, at): (&str, OffsetDateTime),
    usage: Charge,
    owed: impl Fn() -> Owed,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    // A limit set since the request was admitted isn't among those, so it is still owed.
    if matches!(all, ToCharge::Known(_)) {
        let mut owed = owed();
        owed.dropped = charged.iter().map(|l| l.counter(at)).collect();
        state.distrusted.owe(owed);
    }
    if charged.is_empty() {
        return Ok(Vec::new());
    }
    match run_charge(state, charged, request_id, at, usage).await {
        Ok(moved) => Ok(moved),
        Err(e) => {
            distrust(state, charged, &[request_id.to_owned()], at).await;
            Err(e)
        }
    }
}

async fn build_each(
    state: &CoreState,
    caller: &Caller,
    limits: &[&Limit],
    at: OffsetDateTime,
) -> Vec<Arc<LimitsError>> {
    state
        .counters
        .build(caller.project_id, limits, at, true)
        .await
}

/// Builds the missing counters of the budgets a charge to `target` at `at` will count in, as
/// admission does, such as a budget made while a realtime session runs or a new budget period it
/// runs into. Run it before buffering the usage to charge: the charge then moves the counter, and
/// the alerts it crosses are sent.
pub async fn build_missing(
    state: &CoreState,
    caller: &Caller,
    target: Target<'_>,
    at: OffsetDateTime,
) {
    let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await else {
        return;
    };
    let budgets: Vec<&Limit> = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    )
    .into_iter()
    .filter(|l| !l.kind.is_rate())
    .collect();
    if budgets.is_empty() {
        return;
    }
    let Ok(built) = state.counters.built(&counters_of(&budgets, at)).await else {
        return;
    };
    let missing: Vec<&Limit> = budgets
        .into_iter()
        .zip(built)
        .filter_map(|(l, built)| (!built).then_some(l))
        .collect();
    for e in build_each(state, caller, &missing, at).await {
        tracing::warn!(error = %e, "cannot build a limit counter before a charge");
    }
}

/// Builds the counters of budgets a charge found missing all the same, such as one that expired
/// between [`build_missing`] and the charge. The rebuild counts the usage the charge's caller
/// already buffered, so that usage counts once.
pub async fn build_skipped(
    state: &CoreState,
    caller: &Caller,
    target: Target<'_>,
    at: OffsetDateTime,
    charged: &[(Limit, i64, i64)],
) {
    let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await else {
        return;
    };
    let skipped = limits::applicable(
        all.iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    )
    .into_iter()
    .filter(|l| !l.kind.is_rate() && !charged.iter().any(|(c, _, _)| c.id == l.id))
    .collect::<Vec<_>>();
    for e in build_each(state, caller, &skipped, at).await {
        tracing::warn!(error = %e, "cannot build a limit counter a charge found missing");
    }
}

/// Counts the request that started a video or an image generation in its request budgets, which
/// releases what it held of them; its other reservations stay with the job until it ends.
pub async fn charge_started_job(
    state: &CoreState,
    caller: &Caller,
    target: Target<'_>,
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
    write: Uuid,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    let usage = Charge {
        tokens: 0,
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
        nano_usd: 0,
        succeeded: true,
        requests: 1,
        tool_calls: 0,
        write,
    };
    let owed = || Owed::new(caller, target, request_id, at, true);
    let all = limits_to_charge(state, caller, known, owed).await?;
    let applicable = limits::applicable(
        all.limits().iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    );
    let charged: Vec<&Limit> = applicable
        .into_iter()
        .filter(|l| l.kind == Kind::RequestBudget)
        .collect();
    charge_all(state, &all, &charged, (request_id, at), usage, owed).await
}

async fn run_charge(
    state: &CoreState,
    charged: &[&Limit],
    request_id: &str,
    at: OffsetDateTime,
    usage: Charge,
) -> Result<Vec<(Limit, i64, i64)>, LimitsError> {
    let charge = limits::counters::Charging {
        now: state.clock.now().unix_timestamp(),
        request: request_id,
        succeeded: usage.succeeded,
        write: usage.write.to_string(),
        hour: at.unix_timestamp().div_euclid(3600) * 3600,
        limits: charged
            .iter()
            .map(|l| Charged {
                counter: l.counter(at),
                holds: l.holds(at),
                window: window(l, at),
                add: units_of(l, &usage),
            })
            .collect(),
    };
    let moved = state.counters.charge(charge).await?;
    Ok(charged
        .iter()
        .zip(moved)
        .filter_map(|(l, moved)| moved.map(|(before, after)| ((*l).clone(), before, after)))
        .collect())
}

fn job_hold() -> i64 {
    i64::try_from(JOB_HOLD.as_secs()).unwrap_or(i64::MAX)
}

/// Keeps what the request that started a video or an image generation reserved of each budget
/// until [`release_job`], instead of releasing it when the request ends: the provider bills the
/// job later, and every other request must see that money as taken until then.
pub async fn hold_job(
    state: &CoreState,
    caller: &Caller,
    target: Target<'_>,
    known: Option<&Applying>,
    (request_id, at): (&str, OffsetDateTime),
) -> Result<(), LimitsError> {
    let all = match limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        Ok(all) => ToCharge::Current(all),
        Err(e) => ToCharge::Known(known.ok_or(e)?),
    };
    let held: Vec<&Limit> = limits::applicable(
        all.limits().iter(),
        caller.project_id,
        member_of(caller),
        caller.key_id,
        target,
    )
    .into_iter()
    .filter(|l| l.kind != Kind::RequestRate)
    .collect();
    if held.is_empty() {
        return Ok(());
    }
    let holds: Vec<(String, Window)> = held.iter().map(|l| (l.holds(at), window(l, at))).collect();
    let now = state.clock.now().unix_timestamp();
    state
        .counters
        .hold_job(now, request_id, &holds, job_hold())
        .await
}

/// Renews the hold of a job that is still running.
pub async fn extend_job(state: &CoreState, request_id: &str) -> Result<(), LimitsError> {
    let now = state.clock.now().unix_timestamp();
    state.counters.extend_job(now, request_id, job_hold()).await
}

/// Lets go of what a job held, once it is billed or has ended without a cost.
pub async fn release_job(state: &CoreState, request_id: &str) -> Result<(), LimitsError> {
    state.counters.release_job(request_id).await
}

// A session's counter has no past to be rebuilt from, so dropping it would forget the session.
fn is_rebuilt(l: &Limit) -> bool {
    !l.kind.is_rate() && l.period != Period::Session
}

fn doubt(
    state: &CoreState,
    l: &Limit,
    requests: Vec<String>,
    at: OffsetDateTime,
) -> (String, Doubt) {
    let now = state.clock.now().unix_timestamp();
    (
        l.counter(at),
        Doubt {
            until: now.saturating_add(ttl(l)),
            requests,
            holds: l.holds(at),
        },
    )
}

async fn distrust(state: &CoreState, charged: &[&Limit], requests: &[String], at: OffsetDateTime) {
    let doubts: Vec<(String, Doubt)> = charged
        .iter()
        .filter(|l| is_rebuilt(l))
        .map(|l| doubt(state, l, requests.to_vec(), at))
        .collect();
    if doubts.is_empty() {
        return;
    }
    if let Err(e) = invalidate(state, &doubts).await {
        tracing::warn!(error = %e, "cannot drop the budget counters of a failed charge; they are dropped before the next request they limit");
        state
            .distrusted
            .add(state.clock.now().unix_timestamp(), doubts);
    }
}

async fn settle(
    state: &CoreState,
    applicable: &[&Limit],
    at: OffsetDateTime,
) -> Result<(), LimitsError> {
    if state.distrusted.is_empty() {
        return Ok(());
    }
    let budgets: Vec<&Limit> = applicable
        .iter()
        .copied()
        .filter(|l| is_rebuilt(l))
        .collect();
    let keys: Vec<String> = budgets.iter().map(|l| l.counter(at)).collect();
    let mut doubts = state.distrusted.take(&keys);
    let lacking = state.distrusted.lacking(&budgets);
    doubts.extend(
        lacking
            .into_iter()
            .map(|(l, requests, at)| doubt(state, l, requests, at)),
    );
    if doubts.is_empty() {
        return Ok(());
    }
    if let Err(e) = invalidate(state, &doubts).await {
        state
            .distrusted
            .add(state.clock.now().unix_timestamp(), doubts);
        return Err(e);
    }
    Ok(())
}

/// Drops the counters that lack a charge whose limits couldn't be read, once they can be again:
/// for limits no request of this gateway asks about, which another gateway may.
pub async fn settle_owed(state: &CoreState) {
    for _ in 0..state.distrusted.owed() {
        let Some(owed) = state.distrusted.lock().owed.first().cloned() else {
            return;
        };
        let c = &owed.caller;
        let Ok(all) = limits_for(state, c.org_id, c.project_id, c.user_id).await else {
            return;
        };
        let target = Target {
            model: owed.model,
            model_id: &owed.model_id,
            provider: &owed.provider,
        };
        let applicable =
            limits::applicable(all.iter(), c.project_id, member_of(c), c.key_id, target);
        let lacking: Vec<&Limit> = applicable
            .into_iter()
            .filter(|l| owed.is_charged_to(l) && !owed.dropped.contains(&l.counter(owed.at)))
            .collect();
        distrust(state, &lacking, &owed.requests, owed.at).await;
        // Only now: a request admitted meanwhile must not read a counter that lacks it. Charges
        // that joined it since are dropped with the next one.
        state.distrusted.paid(&owed);
    }
}

async fn invalidate(state: &CoreState, doubts: &[(String, Doubt)]) -> Result<(), LimitsError> {
    let dropped: Vec<Dropped> = doubts
        .iter()
        .map(|(counter, doubt)| Dropped {
            counter: counter.clone(),
            holds: doubt.holds.clone(),
            requests: doubt.requests.clone(),
        })
        .collect();
    state.counters.forget(&dropped).await
}

/// What each of `budgets` has used in its window, in one read; `None` where nothing counts yet, as
/// before the window's first request.
pub async fn counted(
    state: &CoreState,
    budgets: &[&Limit],
    now: OffsetDateTime,
) -> Result<Vec<Option<i64>>, LimitsError> {
    if budgets.is_empty() {
        return Ok(Vec::new());
    }
    state.counters.used(&counters_of(budgets, now)).await
}

pub async fn current(
    state: &CoreState,
    project: Uuid,
    l: &Limit,
    now: OffsetDateTime,
) -> Option<i64> {
    // Each session has a use of its own, so the limit has none to show.
    if l.period == Period::Session {
        return None;
    }
    if l.kind.is_rate() {
        let rate = [l.counter(now)];
        let read = state.counters.rates(now.unix_timestamp(), &rate).await;
        let windows = read.map_err(|e| unreadable(&e)).ok()?;
        return Some(windows.iter().flatten().map(|(_, n)| n).sum());
    }
    let read = state.counters.used(&counters_of(&[l], now)).await;
    if let Some(used) = read.map_err(|e| unreadable(&e)).ok()?.into_iter().next()
        && used.is_some()
    {
        return used;
    }
    state
        .counters
        .spent(project, l, now)
        .await
        .map_err(|e| unreadable(&e))
        .ok()
}

fn unreadable(e: &LimitsError) {
    if matches!(e, LimitsError::Valkey(_)) {
        metrics::counter!(crate::metrics::VALKEY_FAILURES, "operation" => "limit_usage")
            .increment(1);
    }
    tracing::warn!(error = %e, "cannot read what a limit has used");
}

/// Notes the counters a batch reserved on when it was admitted, so its release finds them even
/// after its limits changed scope or stopped applying to it.
pub async fn note_batch_hold(state: &CoreState, request_id: &str, held: &Reservation) {
    if !held.is_held() {
        return;
    }
    state
        .counters
        .note_batch(request_id, &held.holds, held.ttl)
        .await;
}

pub async fn release_batch_hold(
    state: &AppState,
    caller: &Caller,
    target: Target<'_>,
    request_id: kaeso_core::id::RequestId,
    created_at: OffsetDateTime,
    now: OffsetDateTime,
) {
    let request_id = request_id.to_string();
    // A batch an earlier release admitted noted nothing; releasing a counter it never held
    // changes nothing.
    let mut holds = state.counters.batch_holds(&request_id).await;
    if let Ok(all) = limits_for(state, caller.org_id, caller.project_id, caller.user_id).await {
        let applicable = limits::applicable(
            all.iter(),
            caller.project_id,
            member_of(caller),
            caller.key_id,
            target,
        );
        for l in applicable
            .into_iter()
            .filter(|l| !l.kind.is_rate() && l.enforced())
        {
            for at in [created_at, now] {
                let name = l.holds(at);
                if !holds.contains(&name) {
                    holds.push(name);
                }
            }
        }
    }
    if holds.is_empty() {
        return;
    }
    let held = Reservation {
        holds,
        ttl: 0,
        left: Vec::new(),
        session: None,
        beside: None,
    };
    state.limits.release(state, &held, &request_id).await;
    state.counters.forget_batch(&request_id).await;
}

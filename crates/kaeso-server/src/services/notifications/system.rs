use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use kaeso_core::id::{ApiKeyId, CredentialId, LimitId, OrgId, ServiceAccountId};
use kaeso_core::limits::{Limit, Subject};
use kaeso_core::notifications::Kind;
use kaeso_core::rights::{OrgRight, ProjectRight};
use kaeso_mail::BudgetScope;
use kaeso_mail::notices::{
    Answer, Because, Credential, Export, Fact, Install, ProviderKey, Update,
};
use kaeso_store::pg::mcp_servers::ServerRow;
use kaeso_store::pg::{credentials, keys, service_accounts};
use time::OffsetDateTime;
use uuid::Uuid;

use super::dispatch::{
    Recipients, Send, about, deliver, deliver_with, org_holders, project_holders, project_path,
    settings_path,
};
use super::triggers::{org_name, person, project_name, provider_name};
use crate::platform::error::ApiResult;
use crate::state::AppState;
use crate::time_zone::{local, moved};

// Spec: a provider key needs attention after three refusals in a row.
const REFUSALS: u8 = 3;

// A provider's answer is quoted in the email; past this many characters it is cut.
const ANSWER_CHARS: usize = 200;

// Every successful model request clears its key's count, so it checks a flag before the lock.
static COUNTING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug)]
struct Streak {
    count: u8,
    since: OffsetDateTime,
}

fn refusals() -> &'static Mutex<HashMap<Uuid, Streak>> {
    static COUNTS: OnceLock<Mutex<HashMap<Uuid, Streak>>> = OnceLock::new();
    COUNTS.get_or_init(Mutex::default)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal<'a> {
    pub status: u16,
    pub message: &'a str,
    pub billing: bool,
}

enum Change<'a> {
    Refused {
        refusal: Refusal<'a>,
        since: OffsetDateTime,
    },
    SignedOut,
}

fn clip(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if out.len() < s.len() {
        out.push('…');
    }
    out
}

fn warn(result: ApiResult<usize>, what: &str) {
    if let Err(e) = result {
        tracing::warn!(error = %e, what, "a notification couldn't be sent");
    }
}

pub async fn server_signed_out(state: &AppState, server: &ServerRow, person: Option<Uuid>) {
    warn(
        signed_out(state, server, person).await,
        "mcp_server_signed_out",
    );
}

async fn signed_out(
    state: &AppState,
    server: &ServerRow,
    person: Option<Uuid>,
) -> ApiResult<usize> {
    let place = org_name(state, server.org_id).await?;
    match person {
        Some(user) => {
            let send = Send {
                kind: Kind::ConnectionExpired,
                org: Some(server.org_id),
                project: None,
                place: Some(&place),
                subject: format!("signed_out:{}", server.id),
                open: "settings/account/connections".to_owned(),
                actor: None,
            };
            deliver(
                state,
                &send,
                &Fact::ConnectionExpired {
                    server: &server.name,
                },
                about(user),
            )
            .await
        }
        None => {
            let send = Send {
                kind: Kind::McpServers,
                org: Some(server.org_id),
                project: None,
                place: Some(&place),
                subject: format!("signed_out:{}", server.id),
                open: format!("orgs/{}/mcp-servers", OrgId::from_uuid(server.org_id)),
                actor: None,
            };
            let to = org_holders(state, server.org_id, &[OrgRight::McpServersManage]).await?;
            deliver_with(
                state,
                &send,
                &Fact::ServerSignedOut {
                    server: &server.name,
                },
                to,
                Some(server_ids(server)),
            )
            .await
        }
    }
}

fn server_ids(server: &ServerRow) -> serde_json::Value {
    serde_json::json!({ "server_id": kaeso_core::id::McpServerId::from_uuid(server.id).to_string() })
}

pub async fn tools_held(state: &AppState, server: &ServerRow, tools: &[String]) {
    if tools.is_empty() {
        return;
    }
    let result = async {
        let place = org_name(state, server.org_id).await?;
        let to = org_holders(state, server.org_id, &[OrgRight::McpServersManage]).await?;
        let mut sent = 0;
        for tool in tools {
            let send = Send {
                kind: Kind::McpServers,
                org: Some(server.org_id),
                project: None,
                place: Some(&place),
                subject: format!("held:{}:{tool}", server.id),
                open: format!("orgs/{}/mcp-servers", OrgId::from_uuid(server.org_id)),
                actor: None,
            };
            sent += deliver_with(
                state,
                &send,
                &Fact::ToolHeld {
                    server: &server.name,
                    tool,
                },
                to.clone(),
                Some(server_ids(server)),
            )
            .await?;
        }
        Ok(sent)
    }
    .await;
    warn(result, "tool_held");
}

pub async fn account_signed_out(state: &AppState, org: Uuid, credential: Uuid) {
    warn(
        provider_key(state, org, credential, Change::SignedOut).await,
        "account_signed_out",
    );
}

pub fn key_answered(credential: Uuid) {
    if !COUNTING.load(Ordering::Relaxed) {
        return;
    }
    let mut counts = refusals().lock().unwrap_or_else(PoisonError::into_inner);
    counts.remove(&credential);
    COUNTING.store(!counts.is_empty(), Ordering::Relaxed);
}

pub async fn key_refused(state: &AppState, org: Uuid, credential: Uuid, refusal: Refusal<'_>) {
    let now = state.clock.now();
    let streak = {
        let mut counts = refusals().lock().unwrap_or_else(PoisonError::into_inner);
        let s = counts.entry(credential).or_insert(Streak {
            count: 0,
            since: now,
        });
        s.count = s.count.saturating_add(1);
        COUNTING.store(true, Ordering::Relaxed);
        *s
    };
    if streak.count == REFUSALS {
        let change = Change::Refused {
            refusal,
            since: streak.since,
        };
        warn(
            provider_key(state, org, credential, change).await,
            "key_refused",
        );
    }
}

async fn provider_key(
    state: &AppState,
    org: Uuid,
    credential: Uuid,
    change: Change<'_>,
) -> ApiResult<usize> {
    let Some(row) = credentials::get(&state.pg, org, credential).await? else {
        return Ok(0);
    };
    let place = org_name(state, org).await?;
    let provider = provider_name(state, org, &row.provider).await?;
    let projects: Vec<String> = credentials::assignments(&state.pg, org, Some(credential))
        .await?
        .into_iter()
        .map(|a| a.project_name)
        .collect();
    let zone_name = kaeso_store::pg::instance::time_zone(&state.pg).await?;
    let zone = crate::time_zone::or_utc(&zone_name);
    let now = state.clock.now();
    let signed_in = kaeso_core::provider::AuthMethod::parse(&row.auth_method)
        .is_some_and(kaeso_core::provider::AuthMethod::is_account);
    let key = Credential {
        organization: &place,
        provider: &provider,
        name: &row.name,
        last4: (!signed_in).then_some(row.last4.as_str()),
        account: row.account_label.as_deref().filter(|_| signed_in),
        default: row.is_default,
        projects: &projects,
        last_used: row.last_used_at.map(|at| local(at, &zone)),
        zone: &zone_name,
    };
    let message;
    let (subject, change) = match change {
        Change::Refused { refusal, since } => {
            message = clip(refusal.message, ANSWER_CHARS);
            (
                "refused",
                ProviderKey::Refused {
                    answer: Answer {
                        status: refusal.status,
                        message: &message,
                        billing: refusal.billing,
                    },
                    first: moved(since, &zone),
                    last: moved(now, &zone),
                },
            )
        }
        Change::SignedOut => (
            "signed_out",
            ProviderKey::SignedOut {
                at: moved(now, &zone),
            },
        ),
    };
    let send = Send {
        kind: Kind::ProviderKeys,
        org: Some(org),
        project: None,
        place: Some(&place),
        subject: format!("{subject}:{}", CredentialId::from_uuid(credential)),
        open: format!("{}/provider-keys", settings_path(org)),
        actor: None,
    };
    let to = org_holders(state, org, &[OrgRight::ProviderCredentialsReplace]).await?;
    let ids =
        serde_json::json!({ "provider_key_id": CredentialId::from_uuid(credential).to_string() });
    deliver_with(
        state,
        &send,
        &Fact::ProviderKey { key: &key, change },
        to,
        Some(ids),
    )
    .await
}

pub fn when_done<S: futures::Stream>(
    stream: S,
    after: impl Future<Output = ()>,
) -> impl futures::Stream<Item = S::Item> {
    use futures::StreamExt;
    stream.chain(futures::stream::once(after).filter_map(|()| std::future::ready(None)))
}

pub async fn export_finished(
    state: &AppState,
    org: Uuid,
    project: Option<Uuid>,
    user: Uuid,
    what: Export,
) {
    let result = async {
        let (place, open) = match project {
            Some(p) => (
                project_name(state, org, p).await?,
                match what {
                    Export::ToolCalls => format!("{}/logs?kind=tools", project_path(org, p)),
                    _ => format!("{}/logs", project_path(org, p)),
                },
            ),
            None => (
                org_name(state, org).await?,
                format!("{}/audit-log", settings_path(org)),
            ),
        };
        let send = Send {
            kind: Kind::ExportReady,
            org: Some(org),
            project,
            place: Some(&place),
            subject: format!("export:{}", Uuid::now_v7()),
            open,
            actor: None,
        };
        let right = match what {
            Export::Logs | Export::ToolCalls => ProjectRight::LogsExport.as_str(),
            Export::AuditLog => OrgRight::AuditLogExport.as_str(),
        };
        let to = Recipients::from([(user, Because::Right(right))]);
        deliver(state, &send, &Fact::ExportReady(what), to).await
    }
    .await;
    warn(result, "export_finished");
}

pub async fn scope_of(
    state: &AppState,
    project: Uuid,
    subject: Subject,
) -> ApiResult<(Option<String>, Option<Uuid>)> {
    Ok(match subject {
        Subject::Org(_) | Subject::Project(_) => (None, None),
        Subject::Group(_) => (group_name(state, subject).await?, None),
        // An identity provider token entry is named as a key is.
        Subject::Key(key) => match keys::get_subject(&state.pg, project, key, true).await? {
            Some(k) => (Some(k.name), k.user_id),
            None => (Some(ApiKeyId::from_uuid(key).to_string()), None),
        },
        Subject::User(user) => (Some(person(state, user).await?), None),
        Subject::ServiceAccount(id) => (
            Some(
                service_accounts::get(&state.pg, project, id)
                    .await?
                    .map_or_else(|| ServiceAccountId::from_uuid(id).to_string(), |s| s.name),
            ),
            None,
        ),
    })
}

pub fn scope<'a>(subject: Subject, name: Option<&'a str>) -> BudgetScope<'a> {
    match (subject, name) {
        (Subject::Key(_), Some(name)) => BudgetScope::Key(name),
        (Subject::User(_) | Subject::ServiceAccount(_), Some(name)) => BudgetScope::Member(name),
        (Subject::Group(_), Some(name)) => BudgetScope::Group(name),
        (Subject::Org(_) | Subject::Group(_), _) => BudgetScope::Organization,
        _ => BudgetScope::Project,
    }
}

/// The name of the group a group's limit counts; none for other limits or a group since deleted.
pub async fn group_name(state: &AppState, subject: Subject) -> ApiResult<Option<String>> {
    Ok(match subject {
        Subject::Group(g) => kaeso_store::pg::groups::name_of(&state.pg, g).await?,
        _ => None,
    })
}

/// When a budget starts anew, as the clocks of the zone show it that its days are of.
pub fn resets(limit: &Limit, at: OffsetDateTime) -> Option<(OffsetDateTime, &str)> {
    let zone = limit.zone.as_deref().unwrap_or("UTC");
    let resets = limit.resets_at(at)?;
    Some((moved(resets, &crate::time_zone::or_utc(zone)), zone))
}

pub async fn limit_reached(
    state: &AppState,
    (org, project): (Uuid, Uuid),
    limit: &Limit,
    budget: &kaeso_mail::Budget,
    at: OffsetDateTime,
    session: Option<&str>,
) {
    // A limit each member of a group has for themselves is used up by one member at a time; it
    // tells nobody rather than tell the organization's managers once per member.
    if limit.each {
        return;
    }
    let result = async {
        let organization = org_name(state, org).await?;
        // An organization's limit is the organization's: those who manage its limits hear of it,
        // and it reads as the organization's, whichever project's request used it up.
        let of_org = matches!(limit.subject, Subject::Org(_) | Subject::Group(_));
        let place = if of_org {
            organization.clone()
        } else {
            project_name(state, org, project).await?
        };
        let (mut to, name, owner) = if of_org {
            (
                org_holders(state, org, &[OrgRight::OrgLimitsManage]).await?,
                group_name(state, limit.subject).await?,
                None,
            )
        } else {
            let (name, owner) = scope_of(state, project, limit.subject).await?;
            (
                project_holders(state, org, project, &[ProjectRight::LimitsManage]).await?,
                name,
                owner,
            )
        };
        if let Some(owner) = owner {
            to.insert(owner, Because::Right(ProjectRight::KeysOwnCreate.as_str()));
        }
        // UTC days and months keep the key they had before other windows, so a rolling update
        // never notifies twice.
        let period = match limit.since(at) {
            kaeso_core::limits::Since::Days(day) if limit.has_classic_window() => day.to_string(),
            _ if limit.has_classic_window() => time::Date::MIN.to_string(),
            // A rolling window never starts over, so it notifies at most once a UTC day.
            // A limit of each session notifies at most once an hour, whichever session used it up.
            _ if limit.period == kaeso_core::limits::Period::Session => {
                format!("session:{}", at.unix_timestamp().div_euclid(3600))
            }
            _ if limit.rolling.is_some() => {
                format!(
                    "{}:{}",
                    limit.window(at),
                    at.to_offset(time::UtcOffset::UTC).date()
                )
            }
            _ => limit.window(at),
        };
        let send = Send {
            kind: Kind::LimitReached,
            org: Some(org),
            project: (!of_org).then_some(project),
            place: Some(&place),
            subject: format!("limit:{}:{period}", LimitId::from_uuid(limit.id)),
            open: if of_org {
                format!("{}/limits", settings_path(org))
            } else {
                format!("{}/limits", project_path(org, project))
            },
            actor: None,
        };
        let fact = Fact::LimitReached {
            organization: &organization,
            project: &place,
            budget,
            scope: scope(limit.subject, name.as_deref()),
            resets: resets(limit, at),
        };
        let ids = match session {
            Some(id) => serde_json::json!({
                "limit_id": LimitId::from_uuid(limit.id).to_string(),
                "session_id": id,
            }),
            None => serde_json::json!({ "limit_id": LimitId::from_uuid(limit.id).to_string() }),
        };
        deliver_with(state, &send, &fact, to, Some(ids)).await
    }
    .await;
    warn(result, "limit_reached");
}

/// A session tripped a rule of its project's agent protection: those who manage the project's
/// limits hear of it, once per rule and session.
pub async fn session_tripped(
    state: &AppState,
    (org, project): (Uuid, Uuid),
    session: &str,
    tripped: &crate::services::agent_protection::Tripped,
    at: OffsetDateTime,
) {
    use crate::services::agent_protection::Rule;
    use kaeso_core::agent_protection::Action;
    use kaeso_mail::notices::{AgentAction, AgentRule};
    let result = async {
        let place = project_name(state, org, project).await?;
        let to = project_holders(state, org, project, &[ProjectRight::LimitsManage]).await?;
        let rule = match tripped.rule {
            Rule::Repeats => AgentRule::Repeats,
            Rule::Errors => AgentRule::Errors,
            Rule::Stalls => AgentRule::Stalls,
            Rule::Bursts => AgentRule::Bursts,
        };
        let action = match tripped.action {
            Action::Stop => AgentAction::Stop,
            Action::Slow => AgentAction::Slow,
            Action::Alert | Action::Off => AgentAction::Alert,
        };
        let send = Send {
            kind: Kind::AgentSessions,
            org: Some(org),
            project: Some(project),
            place: Some(&place),
            subject: format!(
                "agent:{}:{session}:{}",
                tripped.rule.as_str(),
                at.unix_timestamp().div_euclid(3600)
            ),
            open: format!(
                "{}/logs?client_session={}",
                project_path(org, project),
                url::form_urlencoded::byte_serialize(session.as_bytes()).collect::<String>()
            ),
            actor: None,
        };
        let fact = Fact::AgentSession {
            session,
            rule,
            count: tripped.count,
            action,
        };
        deliver_with(
            state,
            &send,
            &fact,
            to,
            Some(serde_json::json!({ "session_id": session })),
        )
        .await
    }
    .await;
    warn(result, "agent_session");
}

/// A spike, as the job found it.
#[derive(Clone, Copy, Debug)]
pub struct Spike {
    pub org: Uuid,
    pub who: kaeso_store::pg::spikes::Who,
    pub metric: kaeso_core::spikes::Metric,
    /// The hour's amount, and the usual hour's.
    pub now: f64,
    pub usual: f64,
    /// The hour it spiked in.
    pub from: OffsetDateTime,
    pub to: OffsetDateTime,
}

fn plain(metric: kaeso_core::spikes::Metric, v: f64) -> String {
    match metric {
        kaeso_core::spikes::Metric::Spend => format!("{v:.2}"),
        _ => format!("{:.0}", v.round()),
    }
}

/// An hour of an organization, project, member or key far above its usual: those who manage the
/// limits where it happened hear of it, with the owner of a key, once per spike.
pub async fn spiked(state: &AppState, spike: &Spike) {
    use kaeso_core::spikes::Metric;
    use kaeso_mail::notices::SpikeMetric;
    use kaeso_store::pg::spikes::Who;
    let result = async {
        let org = spike.org;
        let (place, mut to, name, owner, open) = match spike.who.project() {
            None => (
                org_name(state, org).await?,
                org_holders(state, org, &[OrgRight::OrgLimitsManage]).await?,
                None,
                None,
                format!("{}/usage", settings_path(org)),
            ),
            Some(project) => {
                let subject = match spike.who {
                    Who::User(_, u) => Subject::User(u),
                    Who::ServiceAccount(_, a) => Subject::ServiceAccount(a),
                    Who::Key(_, k) => Subject::Key(k),
                    Who::Org | Who::Project(_) => Subject::Project(project),
                };
                let (name, owner) = scope_of(state, project, subject).await?;
                let only = match spike.who {
                    Who::User(_, u) => {
                        format!("&member=user:{}", kaeso_core::id::UserId::from_uuid(u))
                    }
                    Who::ServiceAccount(_, a) => {
                        format!("&member=sa:{}", ServiceAccountId::from_uuid(a))
                    }
                    Who::Key(_, k) => format!("&key={}", ApiKeyId::from_uuid(k)),
                    Who::Org | Who::Project(_) => String::new(),
                };
                let failed = if spike.metric == Metric::Errors {
                    "&failed=true"
                } else {
                    ""
                };
                (
                    project_name(state, org, project).await?,
                    project_holders(state, org, project, &[ProjectRight::LimitsManage]).await?,
                    name,
                    owner,
                    format!("{}/logs?range=1h{only}{failed}", project_path(org, project)),
                )
            }
        };
        if let Some(owner) = owner {
            to.insert(owner, Because::Right(ProjectRight::KeysOwnCreate.as_str()));
        }
        let subject = match spike.who {
            Who::Org => Subject::Org(org),
            Who::Project(p) => Subject::Project(p),
            Who::User(_, u) => Subject::User(u),
            Who::ServiceAccount(_, a) => Subject::ServiceAccount(a),
            Who::Key(_, k) => Subject::Key(k),
        };
        let scope = scope(subject, name.as_deref());
        let metric = match spike.metric {
            Metric::Spend => SpikeMetric::Spend,
            Metric::Tokens => SpikeMetric::Tokens,
            Metric::Requests => SpikeMetric::Requests,
            Metric::Errors => SpikeMetric::Errors,
        };
        let (now, usual) = (
            plain(spike.metric, spike.now),
            plain(spike.metric, spike.usual),
        );
        // Whole times its usual, rounded down; 0 for an hour that is usually quiet.
        let times = if spike.usual > 0.0 {
            u32::try_from((spike.now / spike.usual).floor() as i64).unwrap_or(u32::MAX)
        } else {
            0
        };
        let send = Send {
            kind: Kind::Spikes,
            org: Some(org),
            project: spike.who.project(),
            place: Some(&place),
            subject: format!(
                "spike:{}:{}:{}",
                spike.who.scope(),
                spike.metric.as_str(),
                spike.to.unix_timestamp()
            ),
            open,
            actor: None,
        };
        let fact = Fact::Spike {
            place: &place,
            scope,
            metric,
            now: &now,
            usual: &usual,
            times,
        };
        let rfc = |t: OffsetDateTime| {
            t.format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default()
        };
        let number = |v: f64| match spike.metric {
            Metric::Spend => (v * 100.0).round() / 100.0,
            _ => v.round(),
        };
        let project_id = spike
            .who
            .project()
            .map(|p| kaeso_core::id::ProjectId::from_uuid(p).to_string());
        let ids = serde_json::json!({
            "project_id": project_id,
            "metric": spike.metric.as_str(),
            "value": number(spike.now),
            "usual": number(spike.usual),
            "times": (spike.usual > 0.0).then(|| (spike.now / spike.usual * 10.0).round() / 10.0),
            "from": rfc(spike.from),
            "to": rfc(spike.to),
        });
        deliver_with(state, &send, &fact, to, Some(ids)).await
    }
    .await;
    warn(result, "spike");
}

pub async fn update_available(state: &AppState, version: &str) {
    warn(available(state, version).await, "update_available");
}

async fn available(state: &AppState, version: &str) -> ApiResult<usize> {
    use crate::services::updates;
    let settings = kaeso_store::pg::updates::settings(&state.pg).await?;
    let releases = updates::known(kaeso_store::pg::updates::releases(&state.pg).await?);
    let manual = updates::plan(&settings, &releases).and_then(|p| p.manual);
    let timezone = kaeso_store::pg::instance::time_zone(&state.pg).await?;
    let zone = crate::time_zone::or_utc(&timezone);
    let zone_name = zone.iana_name().unwrap_or("UTC");
    let updater_installs = manual.is_none() && updates::installs_by_itself(state);
    let install = match updates::next_auto_update(&settings, &timezone, state.clock.now()) {
        _ if !updater_installs => Install::ByHand,
        Some(at) => Install::Window {
            at: local(at, &zone),
            zone: zone_name,
        },
        None => Install::FromConsole,
    };
    let running = updates::running().to_string();
    super::triggers::update(
        state,
        version,
        Update::Available {
            running: &running,
            install,
        },
        format!("available:{version}"),
    )
    .await
}

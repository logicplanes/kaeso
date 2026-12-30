pub mod data;
mod image;
mod lettering;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use kaeso_core::id::{OrgId, ProjectId, SharedLinkId, UserId};
use kaeso_core::rights::{OrgRight, effective_project_rights};
use kaeso_store::pg::shared_links::{self as store, Policy, SharedLink};
use kaeso_store::pg::{avatars, members, orgs};
use secrecy::ExposeSecret;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use self::data::{
    KINDS, METRICS, Seen, SharedBreakdown, SharedData, SharedLimit, SharedRow, SharedSplit,
};
use crate::auth::agents::AgentCaller;
use crate::auth::throttle::Throttle;
use crate::platform::access::{Area, Caller, Ctx, agent_scope, require_policy};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{org_from_store, project_from_store};
use crate::platform::json::Body;
use crate::platform::pagination::List;
use crate::platform::params::Path;
use crate::platform::validate::validate_label;
use crate::state::AppState;

// Every open counts against the address, so the token can't be guessed by trying.
pub const OPENS_PER_IP: Throttle = Throttle {
    name: "share_ip",
    limit: 300,
    window: std::time::Duration::from_secs(15 * 60),
    on_outage: crate::auth::throttle::Outage::Allow,
};
// The page asks for its organization's picture beside its numbers, so that has a count of its own.
pub const PICTURES_PER_IP: Throttle = Throttle {
    name: "share_picture_ip",
    ..OPENS_PER_IP
};

const EXPIRIES: [i32; 4] = [1, 7, 30, 90];
const LONGEST_PERIOD: i32 = 400;
const GONE: &str = "This shared link doesn't exist, has expired or was revoked.";
// The page says what became of a link (apps/console/src/features/share/shared-page.tsx); only its token's holder learns it.
const EXPIRED: &str = "This shared link has expired; ask whoever sent it for a new one.";
const REVOKED: &str = "This shared link was turned off; ask whoever sent it for a new one.";
const MEMBERS_ONLY: &str = "This link is for the organization's members; sign in to see it.";
const OFF: &str = "This organization doesn't allow shared links; ask one of its admins.";
const UNSEEN: &str = "You can share only what you can see; ask an admin for the right to see it.";
const NOT_KEPT: &str = "Kaeso can't read this link's address any more; give it a new one.";
const COSTS_UNSEEN: &str = "Showing costs needs the right to see them.";
const CHANGED: &str = "Somebody else changed this link in the meantime; load it and try again.";
const SHOWN_ONLY: &str = "This link keeps only the numbers it showed; share a new one.";
const PERSON_ONLY: &str = "Shared links are made by a person; sign in, or use an agent.";

time::serde::format_description!(iso_date, Date, "[year]-[month]-[day]");

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A read-only link to an org's usage, a member's stats, a project's budgets or a project's summary."
)]
pub struct SharedLinkView {
    #[doc = "Id."]
    pub id: SharedLinkId,
    #[doc = "`analytics`, `member`, `budget` or `project_card`."]
    pub kind: String,
    #[doc = "The title the page shows."]
    pub title: String,
    #[doc = "The project it shows; `null` for the whole organization."]
    pub project: Option<ProjectId>,
    #[doc = "The member whose stats it shows, for `member`."]
    pub member: Option<UserId>,
    #[doc = "Whether it shows the last `days` days whenever it is opened (`true`), or\n\
        the numbers of `from` to `to` as they were when it was made."]
    pub live: bool,
    #[doc = "The days a live link shows, today included."]
    pub days: Option<i32>,
    #[doc = "The first day of a snapshot."]
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(with = "iso_date::option")]
    pub from: Option<Date>,
    #[doc = "The last day of a snapshot."]
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(with = "iso_date::option")]
    pub to: Option<Date>,
    #[doc = "The metric its chart shows: `requests`, `tokens`, `cost`, `errors`, `tools`\n\
        or `cache`."]
    pub metric: String,
    #[doc = "Whether it shows costs."]
    pub show_costs: bool,
    #[doc = "Whether members show as *Member 1*, *Member 2* and so on."]
    pub hide_members: bool,
    #[doc = "Whether keys show as *Key 1*, *Key 2* and so on."]
    pub hide_keys: bool,
    #[doc = "Whether projects show as *Project 1*, *Project 2* and so on, and the\n\
        project's own name is left out."]
    pub hide_projects: bool,
    #[doc = "Whether the organization's name and picture are left out."]
    pub hide_organization: bool,
    #[doc = "The parts of its page it leaves out: `project`, `model`, `key`, `member`, `provider`\n\
        or `client`."]
    pub leave_out: Vec<String>,
    #[doc = "Whether it shows more than sums where its parts allow: which project uses which model,\n\
        and the days of each member and key. `false` for a link from before Kaeso showed that,\n\
        until somebody who sees as much changes it or gives it a new address; one with fixed\n\
        numbers from then stays without until it takes new ones."]
    pub detailed: bool,
    #[doc = "Who can open it: `anyone` with the link, or `members` of the organization\n\
        signed in to Kaeso."]
    pub audience: String,
    #[doc = "Whether its address can be copied again; `false` for links made before Kaeso kept\n\
        addresses and for one whose master key is gone, which a new address brings back."]
    pub can_copy: bool,
    #[doc = "Who made it."]
    pub created_by: UserId,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "When it stops working; `null` for never."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub expires_at: Option<OffsetDateTime>,
    #[doc = "How often it was opened."]
    pub views: i64,
    #[doc = "When it was last opened."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_opened_at: Option<OffsetDateTime>,
}

impl SharedLinkView {
    fn of(state: &AppState, l: &SharedLink) -> SharedLinkView {
        SharedLinkView {
            id: SharedLinkId::from_uuid(l.id),
            kind: l.kind.clone(),
            title: l.title.clone(),
            project: l.project_id.map(ProjectId::from_uuid),
            member: l.member_id.map(UserId::from_uuid),
            live: l.live,
            days: l.period_days,
            from: if l.live { None } else { l.from_day },
            to: if l.live { None } else { l.to_day },
            metric: l.metric.clone(),
            show_costs: l.show_costs,
            hide_members: l.hide_members,
            hide_keys: l.hide_keys,
            hide_projects: l.hide_projects,
            hide_organization: l.hide_organization,
            leave_out: l.leave_out.clone(),
            detailed: l.detailed,
            audience: l.audience.clone(),
            can_copy: l
                .token_key_id
                .as_deref()
                .is_some_and(|k| state.keyring.get(k).is_some()),
            created_by: UserId::from_uuid(l.created_by),
            created_at: l.created_at,
            expires_at: l.expires_at,
            views: l.views,
            last_opened_at: l.last_opened_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A shared link to make.")]
pub struct SharedLinkCreate {
    #[doc = "`analytics` (the org's usage, or a project's with `project`), `member` (one\n\
        member's usage across the org), `budget` (a project's limits and budgets) or\n\
        `project_card` (a project's summary)."]
    #[schema(example = "analytics")]
    pub kind: String,
    #[doc = "The project; needed for `budget` and `project_card`."]
    pub project: Option<ProjectId>,
    #[doc = "The member, for `member`: oneself, or anyone with `usage.org.view`."]
    pub member: Option<UserId>,
    #[doc = "The title the page shows, 1 to 100 characters; one that names what it\n\
        shows when absent."]
    #[schema(example = "October spend")]
    pub title: Option<String>,
    #[doc = "Live (default): the last `days` days whenever it is opened. `false`: a\n\
        snapshot of `from` to `to` as the numbers are now."]
    pub live: Option<bool>,
    #[doc = "The days a live link shows, today included, 1 to 400; default 30."]
    #[schema(example = 30)]
    pub days: Option<i32>,
    #[doc = "The first day of a snapshot."]
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(default, with = "iso_date::option")]
    pub from: Option<Date>,
    #[doc = "The last day of a snapshot, at most 400 days after `from`."]
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(default, with = "iso_date::option")]
    pub to: Option<Date>,
    #[doc = "The metric its chart shows; default `requests`."]
    pub metric: Option<String>,
    #[doc = "Show costs; needs the right to see them. Off by default."]
    pub show_costs: Option<bool>,
    #[doc = "Show members as *Member 1*, *Member 2* and so on."]
    pub hide_members: Option<bool>,
    #[doc = "Show keys as *Key 1*, *Key 2* and so on."]
    pub hide_keys: Option<bool>,
    #[doc = "Show projects as *Project 1*, *Project 2* and so on."]
    pub hide_projects: Option<bool>,
    #[doc = "Leave out the organization's name and picture."]
    pub hide_organization: Option<bool>,
    #[doc = "Parts of its page it leaves out, none by default: `project`, `model`, `member`,\n\
        `provider` and `client` for `analytics`, with `key` instead of `project` for one of a\n\
        project; `project`, `model` and `client` for `member`. What is left out isn't in the\n\
        answer, though a model's id still begins with its provider's. A link that shows both projects and models shows which project uses\n\
        which model."]
    #[schema(example = json!(["member"]))]
    pub leave_out: Option<Vec<String>>,
    #[doc = "`members` (default): people signed in to an account in the organization.\n\
        `anyone` with the link, where the organization allows it."]
    pub audience: Option<String>,
    #[doc = "1, 7, 30 or 90 days; absent for a link that never expires, where the\n\
        organization allows it."]
    #[schema(example = 30)]
    pub expires_in_days: Option<i32>,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "Changes to a shared link, whose address stays; absent fields stay as they are."
)]
pub struct SharedLinkUpdate {
    #[doc = "The title the page shows, 1 to 100 characters."]
    pub title: Option<String>,
    #[doc = "`true`: the last days whenever it is opened. `false`: a snapshot of `from` to `to`\n\
        as the numbers are now."]
    pub live: Option<bool>,
    #[doc = "The days a live link shows, today included, 1 to 400."]
    pub days: Option<i32>,
    #[doc = "The first day of a snapshot."]
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(default, with = "iso_date::option")]
    pub from: Option<Date>,
    #[doc = "The last day of a snapshot, at most 400 days after `from`."]
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(default, with = "iso_date::option")]
    pub to: Option<Date>,
    #[doc = "The metric its chart shows."]
    pub metric: Option<String>,
    #[doc = "Show costs; its maker and whoever changes it need the right to see them."]
    pub show_costs: Option<bool>,
    #[doc = "Show members as *Member 1*, *Member 2* and so on."]
    pub hide_members: Option<bool>,
    #[doc = "Show keys as *Key 1*, *Key 2* and so on."]
    pub hide_keys: Option<bool>,
    #[doc = "Show projects as *Project 1*, *Project 2* and so on."]
    pub hide_projects: Option<bool>,
    #[doc = "Leave out the organization's name and picture."]
    pub hide_organization: Option<bool>,
    #[doc = "The parts of its page it leaves out, in place of those before; an empty list leaves\n\
        none out."]
    pub leave_out: Option<Vec<String>>,
    #[doc = "`members`, or `anyone` where the organization allows it."]
    pub audience: Option<String>,
    #[doc = "1, 7, 30 or 90 days from now; `null` for a link that never expires, where the\n\
        organization allows it."]
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<i32>, nullable)]
    pub expires_in_days: Option<Option<i32>>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The address of a shared link.")]
pub struct SharedLinkAddress {
    #[doc = "The address to share."]
    #[schema(
        example = "https://kaeso.example.com/share/9fQ2kX7mVb3pL8rT1wZ5yH4uJ6sD0gA2cE7nM1qR3tU"
    )]
    pub url: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A shared link with its address.")]
pub struct SharedLinkSecret {
    #[doc = "The link."]
    pub link: SharedLinkView,
    #[doc = "The address to share. It holds the link's token, which Kaeso keeps sealed; the\n\
        link's maker can copy it again in the console."]
    #[schema(
        example = "https://kaeso.example.com/share/9fQ2kX7mVb3pL8rT1wZ5yH4uJ6sD0gA2cE7nM1qR3tU"
    )]
    pub url: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "Who an organization's shared links may reach, and for how long.")]
pub struct SharedLinksPolicy {
    #[doc = "`off`: no links; `members`: links only for people signed in to the\n\
        organization; `anyone`: links anyone with the address can open."]
    #[schema(example = "members")]
    pub allow: String,
    #[doc = "The longest a link may last: 1, 7, 30 or 90 days; `null` lets links never\n\
        expire."]
    #[schema(example = 90)]
    pub max_days: Option<i32>,
}

impl SharedLinksPolicy {
    pub(crate) fn of(p: &Policy) -> SharedLinksPolicy {
        SharedLinksPolicy {
            allow: p.allow.clone(),
            max_days: p.max_days,
        }
    }
}

fn check_policy(p: &SharedLinksPolicy) -> ApiResult<Policy> {
    if !["off", "members", "anyone"].contains(&p.allow.as_str()) {
        return Err(ApiError::invalid(
            "allow",
            format!("`{}` is not one of off, members, anyone.", p.allow),
        ));
    }
    if p.max_days.is_some_and(|d| !EXPIRIES.contains(&d)) {
        return Err(ApiError::invalid(
            "max_days",
            format!(
                "`{}` is not one of 1, 7, 30, 90.",
                p.max_days.unwrap_or_default()
            ),
        ));
    }
    Ok(Policy {
        allow: p.allow.clone(),
        max_days: p.max_days,
    })
}

/// The rights `user` holds in `org`, and in `project` when given; `None` once they left or
/// their account is no longer active.
pub(crate) async fn seen_by(
    state: &AppState,
    user: Uuid,
    org: Uuid,
    project: Option<Uuid>,
) -> ApiResult<Option<Seen>> {
    let active = kaeso_store::pg::users::get(&state.pg, user)
        .await?
        .is_some_and(|u| u.state == "active");
    if !active {
        return Ok(None);
    }
    let Some(found) = members::access_context(&state.pg, org, Some(user), project).await? else {
        return Ok(None);
    };
    let Some(grant) = found.org_grant.as_ref().map(org_from_store).transpose()? else {
        return Ok(None);
    };
    let project_rights = match found.project {
        Some(p) if p.archived_at.is_none() => {
            let own = found
                .project_grant
                .as_ref()
                .map(project_from_store)
                .transpose()?;
            Some(effective_project_rights(Some(&grant), own.as_ref()))
        }
        _ => None,
    };
    Ok(Some(Seen {
        org: grant.effective(),
        project: project_rights,
    }))
}

fn default_title(kind: &str, scope: &str, hide: bool) -> String {
    match (kind, hide) {
        ("analytics", false) => format!("{scope} usage"),
        ("member", false) => format!("{scope}'s usage"),
        ("budget", false) => format!("{scope} budgets"),
        ("project_card", false) => format!("{scope} summary"),
        ("member", true) => "A member's usage".into(),
        ("budget", true) => "Budgets".into(),
        ("project_card", true) => "Project summary".into(),
        _ => "Usage".into(),
    }
}

async fn within_grant(
    state: &AppState,
    ctx: &Ctx,
    agent: &AgentCaller,
    seen: Seen,
    project: Option<Uuid>,
) -> ApiResult<Seen> {
    let org = ctx.org()?;
    let granted = match project {
        Some(p) => {
            match agent_scope(
                state,
                agent,
                ctx.ip,
                org.id(),
                Some(ProjectId::from_uuid(p)),
                true,
            )
            .await
            {
                Ok((_, scope)) => scope.map(|s| s.rights),
                Err(ApiError::NotFound(_)) => None,
                Err(e) => return Err(e),
            }
        }
        None => None,
    };
    Ok(Seen {
        org: seen.org.intersect(org.rights),
        project: seen.project.zip(granted).map(|(p, g)| p.intersect(g)),
    })
}

fn person(ctx: &Ctx) -> ApiResult<Uuid> {
    ctx.acting_user()
        .map(|u| u.uuid())
        .ok_or_else(|| ApiError::PermissionDenied(PERSON_ONLY.into()))
}

async fn open_policy(state: &AppState, org: Uuid) -> ApiResult<Option<Policy>> {
    if !store::instance(&state.pg).await?.shared_links {
        return Ok(None);
    }
    let policy = store::policy(&state.pg, org).await?;
    Ok((policy.allow != "off").then_some(policy))
}

fn checked_metric(metric: &str) -> ApiResult<String> {
    if METRICS.contains(&metric) {
        Ok(metric.to_owned())
    } else {
        Err(ApiError::invalid(
            "metric",
            format!("`{metric}` is not one of requests, tokens, cost, errors, tools, cache."),
        ))
    }
}

/// The parts somebody leaves out, each once and in the page's order.
fn checked_parts(link: &SharedLink, left_out: &[String]) -> ApiResult<Vec<String>> {
    let parts = data::parts(link);
    if let Some(unknown) = left_out.iter().find(|p| !parts.contains(&p.as_str())) {
        return Err(ApiError::invalid(
            "leave_out",
            if parts.is_empty() {
                "This kind of link has no parts to leave out.".to_owned()
            } else {
                format!("`{unknown}` is not one of {}.", parts.join(", "))
            },
        ));
    }
    Ok(parts
        .iter()
        .filter(|p| left_out.iter().any(|l| l == *p))
        .map(|p| (*p).to_owned())
        .collect())
}

/// The link with every part on: what a snapshot keeps and a preview shows, for its maker to choose from.
fn whole(link: &SharedLink) -> SharedLink {
    SharedLink {
        leave_out: Vec::new(),
        detailed: true,
        ..link.clone()
    }
}

fn checked_audience(audience: &str, policy: &Policy) -> ApiResult<String> {
    match (audience, policy.allow.as_str()) {
        ("members", _) | ("anyone", "anyone") => Ok(audience.to_owned()),
        ("anyone", _) => Err(ApiError::PermissionDenied(
            "This organization allows links only for its members.".into(),
        )),
        (other, _) => Err(ApiError::invalid(
            "audience",
            format!("`{other}` is not one of anyone, members."),
        )),
    }
}

fn expiry(
    days: Option<i32>,
    policy: &Policy,
    now: OffsetDateTime,
) -> ApiResult<Option<OffsetDateTime>> {
    match (days, policy.max_days) {
        (Some(d), _) if !EXPIRIES.contains(&d) => Err(ApiError::invalid(
            "expires_in_days",
            format!("`{d}` is not one of 1, 7, 30, 90."),
        )),
        (None, Some(max)) => Err(ApiError::invalid(
            "expires_in_days",
            format!("The organization allows at most {max} days."),
        )),
        (Some(d), Some(max)) if d > max => Err(ApiError::invalid(
            "expires_in_days",
            format!("The organization allows at most {max} days."),
        )),
        (Some(d), _) => Ok(Some(now + time::Duration::days(i64::from(d)))),
        (None, None) => Ok(None),
    }
}

/// The days a link shows: the last of them, or a first and a last one.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Span {
    live: bool,
    days: Option<i32>,
    from: Option<Date>,
    to: Option<Date>,
}

impl Span {
    fn checked(
        live: bool,
        days: Option<i32>,
        from: Option<Date>,
        to: Option<Date>,
        today: Date,
    ) -> ApiResult<Span> {
        if live {
            let days = days.unwrap_or(30);
            if !(1..=LONGEST_PERIOD).contains(&days) {
                return Err(ApiError::invalid("days", "`days` must be 1 to 400."));
            }
            return Ok(Span {
                live,
                days: Some(days),
                from: None,
                to: None,
            });
        }
        match (from, to) {
            (Some(first), Some(last))
                if first <= last && last <= today && (last - first).whole_days() < 400 =>
            {
                Ok(Span {
                    live,
                    days: None,
                    from,
                    to,
                })
            }
            _ => Err(ApiError::invalid(
                "from",
                "A snapshot needs `from` and `to`, at most 400 days apart and not after today.",
            )),
        }
    }

    fn of(l: &SharedLink) -> Span {
        Span {
            live: l.live,
            days: l.period_days,
            from: l.from_day,
            to: l.to_day,
        }
    }

    fn set(self, l: &mut SharedLink) {
        l.live = self.live;
        l.period_days = self.days;
        l.from_day = self.from;
        l.to_day = self.to;
    }
}

/// What a person sees of what a link is about, within an agent's grant when one acts for them.
struct Sight {
    seen: Seen,
    costs: bool,
}

async fn sight(
    state: &AppState,
    ctx: &Ctx,
    link: &SharedLink,
    person: Uuid,
) -> ApiResult<Option<Sight>> {
    let seen = match (
        seen_by(state, person, link.org_id, link.project_id).await?,
        ctx.agent(),
    ) {
        (Some(seen), Some(agent)) => {
            Some(within_grant(state, ctx, agent, seen, link.project_id).await?)
        }
        (seen, _) => seen,
    };
    Ok(seen.and_then(|seen| seen.allows(link, person).map(|costs| Sight { seen, costs })))
}

/// A link's numbers as they are kept: all its maker sees, and what the link shows of it.
async fn snapshot(state: &AppState, link: &mut SharedLink, maker: &Sight) -> ApiResult<()> {
    if link.from_day.is_none() || link.to_day.is_none() {
        return Err(ApiError::internal("a snapshot without its days"));
    }
    let window = data::window(state, link).await?;
    let all = data::compute(
        state,
        &whole(link),
        maker.seen.can_name(link),
        maker.costs,
        &window,
    )
    .await?;
    link.kept = Some(serde_json::to_value(&all).map_err(ApiError::internal)?);
    link.snapshot = Some(shown_of(&all, link, &maker.seen)?);
    Ok(())
}

fn shown_of(all: &SharedData, link: &SharedLink, seen: &Seen) -> ApiResult<Value> {
    let shown = all.clone().shown(seen.names(link), link.show_costs);
    serde_json::to_value(shown.only(link)).map_err(ApiError::internal)
}

struct Draft {
    link: SharedLink,
    sight: Sight,
}

/// The link a request describes, once everything about it is allowed; its numbers aren't read yet.
async fn draft(state: &AppState, ctx: &Ctx, req: &SharedLinkCreate) -> ApiResult<Draft> {
    let maker = person(ctx)?;
    let org = ctx.org()?.org.id;
    let policy = open_policy(state, org)
        .await?
        .ok_or_else(|| ApiError::PermissionDenied(OFF.into()))?;
    if !KINDS.contains(&req.kind.as_str()) {
        return Err(ApiError::invalid(
            "kind",
            format!(
                "`{}` is not one of analytics, member, budget, project_card.",
                req.kind
            ),
        ));
    }
    let needs_project = matches!(req.kind.as_str(), "budget" | "project_card");
    if needs_project && req.project.is_none() {
        return Err(ApiError::invalid(
            "project",
            "This kind of link needs a `project`.",
        ));
    }
    let member = match (req.kind.as_str(), req.member) {
        ("member", Some(m)) => Some(m.uuid()),
        ("member", None) => {
            return Err(ApiError::invalid(
                "member",
                "A member's stats need a `member`.",
            ));
        }
        _ => None,
    };
    let project = if req.kind == "member" {
        None
    } else {
        req.project.map(|p| p.uuid())
    };
    let mut link = SharedLink {
        id: Uuid::now_v7(),
        org_id: org,
        project_id: project,
        kind: req.kind.clone(),
        member_id: member,
        title: String::new(),
        created_by: maker,
        created_at: ctx.now,
        expires_at: expiry(req.expires_in_days, &policy, ctx.now)?,
        revoked_at: None,
        live: true,
        period_days: None,
        from_day: None,
        to_day: None,
        snapshot: None,
        metric: checked_metric(req.metric.as_deref().unwrap_or("requests"))?,
        show_costs: req.show_costs.unwrap_or(false),
        hide_members: req.hide_members.unwrap_or(false),
        hide_keys: req.hide_keys.unwrap_or(false),
        hide_projects: req.hide_projects.unwrap_or(false),
        hide_organization: req.hide_organization.unwrap_or(false),
        audience: checked_audience(req.audience.as_deref().unwrap_or("members"), &policy)?,
        views: 0,
        last_opened_at: None,
        kept: None,
        token_key_id: None,
        leave_out: Vec::new(),
        detailed: true,
    };
    link.leave_out = checked_parts(&link, req.leave_out.as_deref().unwrap_or_default())?;
    Span::checked(
        req.live.unwrap_or(true),
        req.days,
        req.from,
        req.to,
        today(state, ctx.now).await?,
    )?
    .set(&mut link);
    let title = req
        .title
        .as_deref()
        .map(|t| validate_label("title", t, 100))
        .transpose()?;
    let sight = sight(state, ctx, &link, maker)
        .await?
        .ok_or_else(|| ApiError::PermissionDenied(UNSEEN.into()))?;
    if link.show_costs && !sight.costs {
        return Err(ApiError::invalid("show_costs", COSTS_UNSEEN));
    }
    if link.kind == "member" && member != Some(maker) {
        let known = members::access_context(&state.pg, org, member, None)
            .await?
            .and_then(|f| f.org_grant)
            .is_some();
        if !known {
            return Err(ApiError::not_found("member"));
        }
    }
    let names = sight.seen.names(&link);
    // A link opens with its maker's rights, so what an agent's grant hides is hidden here for good.
    if ctx.agent().is_some() {
        link.hide_members |= !names.members;
        link.hide_keys |= !names.keys;
    }
    link.title = match title {
        Some(t) => t,
        None => own_title(state, &link, names).await?,
    };
    Ok(Draft { link, sight })
}

struct Address {
    token: String,
    hash: Vec<u8>,
    sealed: kaeso_crypto::Sealed,
}

fn aad(link: Uuid) -> Vec<u8> {
    format!("kaeso:shared_link:{link}").into_bytes()
}

impl Address {
    fn new(state: &AppState, link: Uuid) -> ApiResult<Address> {
        let token = kaeso_crypto::random_token();
        let sealed = kaeso_crypto::seal(&state.keyring, token.as_bytes(), &aad(link))
            .map_err(|e| ApiError::internal(format!("cannot seal a shared link's token: {e}")))?;
        Ok(Address {
            hash: kaeso_core::secret::hash(&token).to_vec(),
            token,
            sealed,
        })
    }

    fn stored(&self) -> store::Token<'_> {
        store::Token {
            hash: &self.hash,
            ciphertext: &self.sealed.ciphertext,
            nonce: &self.sealed.nonce,
            wrapped_key: &self.sealed.wrapped_key,
            key_id: &self.sealed.key_id,
        }
    }
}

fn url_of(state: &AppState, token: &str) -> String {
    format!(
        "{}/share/{token}",
        state.config.public_url.as_str().trim_end_matches('/')
    )
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/shared-links",
    summary = "Makes a read-only link to usage, a member's stats, a project's budgets or a project's summary.",
    description = "Anyone with the address, or the organization's members signed in to Kaeso,\n\
    can open the link without other rights. It shows only what its maker can see, and stops\n\
    working when they no longer can, leave the organization, it expires or is revoked.\n\
    Request logs are never shared.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = SharedLinkCreate,
    responses((status = 201, body = SharedLinkSecret))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<SharedLinkCreate>,
) -> ApiResult<(StatusCode, Json<SharedLinkSecret>)> {
    let Draft { mut link, sight } = draft(&state, &ctx, &req).await?;
    if !link.live {
        snapshot(&state, &mut link, &sight).await?;
    }
    let address = Address::new(&state, link.id)?;
    link.token_key_id = Some(address.sealed.key_id.clone());
    let view = SharedLinkView::of(&state, &link);
    let mut tx = state.pg.begin().await?;
    store::insert(
        &mut *tx,
        &store::NewLink {
            link: &link,
            token: address.stored(),
        },
    )
    .await?;
    audited(&ctx, &link, Action::SharedLinkCreate)
        .after(&view)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(SharedLinkSecret {
            link: view,
            url: url_of(&state, &address.token),
        }),
    ))
}

fn audited<'a>(
    ctx: &'a Ctx,
    link: &SharedLink,
    action: Action,
) -> crate::platform::audit::Event<'a> {
    let entry = ctx
        .audit(Some(OrgId::from_uuid(link.org_id)), action)
        .target("shared_link", SharedLinkId::from_uuid(link.id));
    match link.project_id {
        Some(p) => entry.project(ProjectId::from_uuid(p)),
        None => entry,
    }
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/shared-links/preview",
    summary = "What a shared link would show, without making it.",
    description = "Takes what making a link takes and is refused for the same reasons. The numbers\n\
    hold everything the caller could show: costs where they see them, and for every project, key\n\
    and member both its name and its place, so one answer shows every choice of what to hide.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = SharedLinkCreate,
    responses((status = 200, body = SharedView))
)]
pub async fn preview_new(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<SharedLinkCreate>,
) -> ApiResult<Json<SharedView>> {
    let Draft { link, sight } = draft(&state, &ctx, &req).await?;
    Ok(Json(everything(&state, &ctx, &link, &sight).await?))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/shared-links/{link}/preview",
    summary = "What a shared link shows, without opening it.",
    description = "One's own link, or any with `usage.share.manage` whose numbers one sees. Not\n\
    counted as an open. The numbers hold everything its maker could show, as a new link's preview\n\
    does; a snapshot made before Kaeso kept that has only what it shows.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("link" = SharedLinkId, Path)),
    responses((status = 200, body = SharedView))
)]
pub async fn preview_made(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<Json<SharedView>> {
    let Managed { link, actor, .. } = managed(&state, &ctx, &id).await?;
    let sight = seeing(&state, &ctx, &link, actor).await?;
    Ok(Json(everything(&state, &ctx, &link, &sight).await?))
}

async fn everything(
    state: &AppState,
    ctx: &Ctx,
    link: &SharedLink,
    sight: &Sight,
) -> ApiResult<SharedView> {
    let window = data::window(state, link).await?;
    let names = sight.seen.can_name(link);
    let data = match link.kept.as_ref().or(link.snapshot.as_ref()) {
        Some(kept) if !link.live => serde_json::from_value::<SharedData>(kept.clone())
            .map_err(ApiError::internal)?
            .kept(),
        _ => data::compute(state, &whole(link), names, sight.costs, &window).await?,
    };
    let data = data.within(names, sight.costs);
    let as_of = if link.live {
        ctx.now
    } else {
        data.taken_at(link)
    };
    let named = SharedLink {
        hide_organization: false,
        ..link.clone()
    };
    view(state, &named, data, names, (window.from, window.to), as_of).await
}

// Today, by which a link's days end.
async fn today(state: &AppState, now: OffsetDateTime) -> ApiResult<Date> {
    let zone = kaeso_store::pg::zone_days::counted(&state.pg).await?.zone;
    Ok(zone.date(now))
}

struct Managed {
    link: SharedLink,
    actor: Uuid,
    own: bool,
}

/// A link that still works, for its maker or a holder of `usage.share.manage`.
async fn managed(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<Managed> {
    let scope = ctx.org()?;
    let id: SharedLinkId = id.parse().map_err(|_| ApiError::not_found("shared link"))?;
    let link = store::get(&state.pg, scope.org.id, id.uuid())
        .await?
        .filter(|l| l.revoked_at.is_none() && l.expires_at.is_none_or(|at| at > ctx.now))
        .ok_or_else(|| ApiError::not_found("shared link"))?;
    let actor = person(ctx)?;
    let own = actor == link.created_by;
    if !own && !scope.rights.contains(OrgRight::UsageShareManage) {
        return Err(crate::platform::access::denied(
            kaeso_core::rights::Right::Org(OrgRight::UsageShareManage),
            "organization",
        ));
    }
    Ok(Managed { link, actor, own })
}

/// What `actor` sees of the link, who must see everything it shows: the names and costs its maker
/// may show, and those a snapshot was made with.
async fn seeing(state: &AppState, ctx: &Ctx, link: &SharedLink, actor: Uuid) -> ApiResult<Sight> {
    let sight = sight(state, ctx, link, actor)
        .await?
        .ok_or_else(|| ApiError::PermissionDenied(UNSEEN.into()))?;
    let can = sight.seen.can_name(link);
    let maker = seen_by(state, link.created_by, link.org_id, link.project_id).await?;
    // Without its maker a link opens for nobody; then its own choices count.
    let (mut members, mut keys, costs) = match &maker {
        Some(seen) => {
            let names = seen.names(link);
            let costs = seen.allows(link, link.created_by).unwrap_or(true);
            (names.members, names.keys, costs)
        }
        None => (!link.hide_members, !link.hide_keys, true),
    };
    if let (false, Some(kept)) = (link.live, &link.snapshot) {
        let shown: SharedData = serde_json::from_value(kept.clone()).map_err(ApiError::internal)?;
        let held = shown.holds_names();
        members |= held.0;
        keys |= held.1;
    }
    if (members && names_members(link) && !can.members)
        || (keys && names_keys(link) && !can.keys)
        || (link.show_costs && costs && !sight.costs)
    {
        return Err(ApiError::PermissionDenied(UNSEEN.into()));
    }
    Ok(sight)
}

fn names_members(link: &SharedLink) -> bool {
    link.kind != "project_card"
}

fn names_keys(link: &SharedLink) -> bool {
    link.project_id.is_some() && link.kind != "project_card"
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/shared-links/{link}",
    summary = "Changes a shared link; its address stays.",
    description = "One's own link, or any with `usage.share.manage`. What it shows can grow only to\n\
    what both its maker and the caller see. Changing what a snapshot shows keeps its numbers.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("link" = SharedLinkId, Path)),
    request_body = SharedLinkUpdate,
    responses((status = 200, body = SharedLinkView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
    Body(req): Body<SharedLinkUpdate>,
) -> ApiResult<Json<SharedLinkView>> {
    let Managed {
        link: before,
        actor,
        ..
    } = managed(&state, &ctx, &id).await?;
    let policy = open_policy(&state, before.org_id)
        .await?
        .ok_or_else(|| ApiError::PermissionDenied(OFF.into()))?;
    let mut link = before.clone();
    if let Some(t) = &req.title {
        link.title = validate_label("title", t, 100)?;
    }
    if let Some(m) = &req.metric {
        link.metric = checked_metric(m)?;
    }
    if let Some(a) = &req.audience {
        link.audience = checked_audience(a, &policy)?;
    }
    if let Some(days) = req.expires_in_days {
        link.expires_at = expiry(days, &policy, ctx.now)?;
    }
    link.show_costs = req.show_costs.unwrap_or(link.show_costs);
    link.hide_members = req.hide_members.unwrap_or(link.hide_members);
    link.hide_keys = req.hide_keys.unwrap_or(link.hide_keys);
    link.hide_projects = req.hide_projects.unwrap_or(link.hide_projects);
    link.hide_organization = req.hide_organization.unwrap_or(link.hide_organization);
    if let Some(parts) = &req.leave_out {
        link.leave_out = checked_parts(&link, parts)?;
    }
    if req.live.is_some() || req.days.is_some() || req.from.is_some() || req.to.is_some() {
        let live = req.live.unwrap_or(link.live);
        Span::checked(
            live,
            req.days.or(link.period_days),
            req.from.or(link.from_day),
            req.to.or(link.to_day),
            today(&state, ctx.now).await?,
        )?
        .set(&mut link);
    }
    let costs_added = link.show_costs && !before.show_costs;
    let names_added = (before.hide_members && !link.hide_members)
        || (before.hide_keys && !link.hide_keys)
        || (before.hide_projects && !link.hide_projects);
    let parts_added = before.leave_out.iter().any(|p| !link.leave_out.contains(p));
    let moved = Span::of(&link) != Span::of(&before);
    let opened_up = link.audience == "anyone" && before.audience != "anyone";
    let prolonged = match (link.expires_at, before.expires_at) {
        (None, before) => before.is_some(),
        (Some(at), Some(before)) => at > before,
        (Some(_), None) => false,
    };
    if costs_added || names_added || parts_added || moved || opened_up || prolonged {
        if costs_added
            && !sight(&state, &ctx, &link, actor)
                .await?
                .is_some_and(|s| s.costs)
        {
            return Err(ApiError::invalid("show_costs", COSTS_UNSEEN));
        }
        seeing(&state, &ctx, &link, actor).await?;
    }
    let maker = seen_by(&state, link.created_by, link.org_id, link.project_id)
        .await?
        .and_then(|seen| {
            seen.allows(&link, link.created_by)
                .map(|costs| Sight { seen, costs })
        })
        .ok_or_else(|| ApiError::PermissionDenied(UNSEEN.into()))?;
    if costs_added && !maker.costs {
        return Err(ApiError::invalid("show_costs", COSTS_UNSEEN));
    }
    // The console says before a change what the page shows from then on.
    if !link.detailed {
        link.detailed = shown_more(&state, &ctx, &link, moved, actor).await?;
    }
    // A title nobody gave follows the names the link shows.
    if req.title.is_none()
        && before.title == own_title(&state, &before, maker.seen.names(&before)).await?
    {
        link.title = own_title(&state, &link, maker.seen.names(&link)).await?;
    }
    if link.live {
        link.snapshot = None;
        link.kept = None;
    } else if moved {
        snapshot(&state, &mut link, &maker).await?;
    } else {
        if link.kept.is_none() && (costs_added || names_added || parts_added) {
            return Err(ApiError::Conflict(SHOWN_ONLY.into()));
        }
        if let Some(all) = link.kept.as_ref().or(link.snapshot.as_ref()) {
            let all: SharedData =
                serde_json::from_value(all.clone()).map_err(ApiError::internal)?;
            if costs_added && !all.costs {
                return Err(ApiError::Conflict(SHOWN_ONLY.into()));
            }
            link.snapshot = Some(shown_of(&all, &link, &maker.seen)?);
        }
    }
    let view = SharedLinkView::of(&state, &link);
    let mut tx = state.pg.begin().await?;
    // The checks above are about the link as it was read: a change since then has them made anew.
    let now = store::locked(&mut *tx, link.org_id, link.id)
        .await?
        .ok_or_else(|| ApiError::not_found("shared link"))?;
    if !before.same_choices(&now) {
        return Err(ApiError::Conflict(CHANGED.into()));
    }
    if !store::update(&mut *tx, &link).await? {
        return Err(ApiError::not_found("shared link"));
    }
    audited(&ctx, &link, Action::SharedLinkUpdate)
        .before(SharedLinkView::of(&state, &before))
        .after(&view)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view))
}

/// Whether a link from before shows more than sums once `actor` changes it: they see that much
/// themselves, and a snapshot that keeps its numbers holds it.
async fn shown_more(
    state: &AppState,
    ctx: &Ctx,
    link: &SharedLink,
    counted_anew: bool,
    actor: Uuid,
) -> ApiResult<bool> {
    let has = if link.live || counted_anew {
        true
    } else {
        let kept = link.kept.clone().map(serde_json::from_value::<SharedData>);
        kept.transpose()
            .map_err(ApiError::internal)?
            .is_some_and(|all| all.holds_steps())
    };
    if !has {
        return Ok(false);
    }
    match seeing(state, ctx, link, actor).await {
        Ok(_) => Ok(true),
        Err(ApiError::PermissionDenied(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

/// A link whose address the caller may have: their own, or with a recent sign-in one they manage
/// and whose numbers they see, for an address opens them.
async fn addressed(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<SharedLink> {
    let Managed { link, actor, own } = managed(state, ctx, id).await?;
    if open_policy(state, link.org_id).await?.is_none() {
        return Err(ApiError::PermissionDenied(OFF.into()));
    }
    if !own {
        ctx.require_recent_sign_in()?;
        seeing(state, ctx, &link, actor).await?;
    }
    Ok(link)
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/shared-links/{link}/copy",
    summary = "The address of a shared link, to copy it again.",
    description = "One's own link, or with a recent sign-in any with `usage.share.manage` whose\n\
    numbers one sees. Written to the audit log. Links made before Kaeso kept addresses have none\n\
    to copy (`can_copy`); a new address gives them one.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("link" = SharedLinkId, Path)),
    responses((status = 200, body = SharedLinkAddress))
)]
pub async fn copy(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<Json<SharedLinkAddress>> {
    let link = addressed(&state, &ctx, &id).await?;
    let kept = store::sealed(&state.pg, link.org_id, link.id)
        .await?
        .filter(|k| state.keyring.get(&k.key_id).is_some())
        .ok_or_else(|| ApiError::Conflict(NOT_KEPT.into()))?;
    let sealed = kaeso_crypto::Sealed {
        ciphertext: kept.ciphertext,
        nonce: kept.nonce,
        wrapped_key: kept.wrapped_key,
        key_id: kept.key_id,
    };
    // Another master key under the same id opens it no more than none.
    let token = kaeso_crypto::open(&state.keyring, &sealed, &aad(link.id))
        .map_err(|_| ApiError::Conflict(NOT_KEPT.into()))?;
    let token = std::str::from_utf8(token.expose_secret())
        .map_err(|_| ApiError::internal("a shared link's token isn't text"))?;
    let mut tx = state.pg.begin().await?;
    audited(&ctx, &link, Action::SharedLinkCopy)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(SharedLinkAddress {
        url: url_of(&state, token),
    }))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/shared-links/{link}/renew",
    summary = "Gives a shared link a new address; the old one stops working at once.",
    description = "For a link that reached the wrong person, or one made before Kaeso kept\n\
    addresses. One's own link, or with a recent sign-in any with `usage.share.manage` whose\n\
    numbers one sees. Everything else about the link stays, but one from before Kaeso showed more\n\
    than sums does so from then on (`detailed`).",
    tag = "orgs",
    params(("org" = OrgId, Path), ("link" = SharedLinkId, Path)),
    responses((status = 200, body = SharedLinkSecret))
)]
pub async fn renew(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<Json<SharedLinkSecret>> {
    let mut link = addressed(&state, &ctx, &id).await?;
    let before = SharedLinkView::of(&state, &link);
    let address = Address::new(&state, link.id)?;
    if !link.detailed {
        link.detailed = shown_more(&state, &ctx, &link, false, person(&ctx)?).await?;
    }
    let mut tx = state.pg.begin().await?;
    if !store::set_token(
        &mut *tx,
        link.org_id,
        link.id,
        &address.stored(),
        link.detailed,
    )
    .await?
    {
        return Err(ApiError::not_found("shared link"));
    }
    audited(&ctx, &link, Action::SharedLinkRenew)
        .before(before)
        .after(SharedLinkView::of(&state, &link))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    link.token_key_id = Some(address.sealed.key_id.clone());
    Ok(Json(SharedLinkSecret {
        link: SharedLinkView::of(&state, &link),
        url: url_of(&state, &address.token),
    }))
}

/// The title a link has when nobody gave it one: it names only what the link shows.
async fn own_title(state: &AppState, link: &SharedLink, names: data::Names) -> ApiResult<String> {
    let scope = scope_name(state, link, names).await?;
    Ok(default_title(
        &link.kind,
        scope.as_deref().unwrap_or_default(),
        scope.is_none(),
    ))
}

// The project, member or organization a link is about, as its page names it; `None` when the link hides it.
async fn scope_name(
    state: &AppState,
    link: &SharedLink,
    names: data::Names,
) -> ApiResult<Option<String>> {
    match (link.kind.as_str(), link.project_id, link.member_id) {
        ("member", _, Some(m)) if names.members => Ok(store::user_names(&state.pg, &[m])
            .await?
            .into_iter()
            .next()
            .map(|(_, n)| n)),
        ("member", ..) => Ok(None),
        (_, Some(p), _) if names.projects => Ok(store::project_names(&state.pg, link.org_id)
            .await?
            .into_iter()
            .find(|(id, _)| *id == p)
            .map(|(_, n)| n)),
        (_, Some(_), _) => Ok(None),
        _ if link.hide_organization => Ok(None),
        _ => Ok(kaeso_store::pg::orgs::get(&state.pg, link.org_id)
            .await?
            .map(|o| o.name)),
    }
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/shared-links",
    summary = "The organization's shared links that still work, newest first.",
    description = "Every link with `usage.share.manage`, else one's own. The addresses\n\
    aren't listed; copying one asks for it.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = List<SharedLinkView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<Json<List<SharedLinkView>>> {
    let scope = ctx.org()?;
    let mine = if scope.rights.contains(OrgRight::UsageShareManage) {
        None
    } else {
        Some(person(&ctx)?)
    };
    let links = store::list(&state.pg, scope.org.id, mine, ctx.now).await?;
    Ok(Json(List::complete(
        links
            .iter()
            .map(|l| SharedLinkView::of(&state, l))
            .collect(),
    )))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/shared-links/{link}",
    summary = "Revokes a shared link; it stops working at once.",
    description = "One's own link, or any with `usage.share.manage`.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("link" = SharedLinkId, Path)),
    responses((status = 204))
)]
pub async fn revoke(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let scope = ctx.org()?;
    let id: SharedLinkId = id.parse().map_err(|_| ApiError::not_found("shared link"))?;
    let link = store::get(&state.pg, scope.org.id, id.uuid())
        .await?
        .filter(|l| l.revoked_at.is_none())
        .ok_or_else(|| ApiError::not_found("shared link"))?;
    let actor = ctx.acting_user().map(|u| u.uuid());
    if !scope.rights.contains(OrgRight::UsageShareManage) && actor != Some(link.created_by) {
        return Err(crate::platform::access::denied(
            kaeso_core::rights::Right::Org(OrgRight::UsageShareManage),
            "organization",
        ));
    }
    let mut tx = state.pg.begin().await?;
    store::revoke(&mut *tx, link.id, actor, ctx.now).await?;
    let mut audit = ctx
        .audit(Some(scope.id()), Action::SharedLinkRevoke)
        .target("shared_link", id)
        .before(SharedLinkView::of(&state, &link));
    if let Some(p) = link.project_id {
        audit = audit.project(ProjectId::from_uuid(p));
    }
    audit.write(&mut tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/security/shared-links",
    summary = "Sets who the organization's shared links may reach and how long they may last.",
    description = "Links made before keep their audience and expiry, but none reaches\n\
    further than the policy now allows: with `off` they stop working, with `members` they\n\
    need a member's sign-in.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = SharedLinksPolicy,
    responses((status = 200, body = SharedLinksPolicy))
)]
pub async fn set_policy(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<SharedLinksPolicy>,
) -> ApiResult<Json<SharedLinksPolicy>> {
    let next = check_policy(&req)?;
    let scope = ctx.org()?;
    let mut tx = state.pg.begin().await?;
    let before = store::policy(&mut *tx, scope.org.id).await?;
    store::set_policy(&mut *tx, scope.org.id, &next).await?;
    ctx.audit(Some(scope.id()), Action::SecuritySharedLinks)
        .target("org", scope.id())
        .before(SharedLinksPolicy::of(&before))
        .after(SharedLinksPolicy::of(&next))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(SharedLinksPolicy::of(&next)))
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "What a shared link shows.")]
pub struct SharedView {
    #[doc = "`analytics`, `member`, `budget` or `project_card`."]
    pub kind: String,
    #[doc = "The title its maker gave it."]
    pub title: String,
    #[doc = "The organization's name; empty when the link leaves it out."]
    pub organization: String,
    #[doc = "Whether the organization has a picture to show, at `/share/{token}/picture`."]
    pub organization_picture: bool,
    #[doc = "The project's name; `null` for the whole organization or when the link\n\
        hides project names."]
    pub project: Option<String>,
    #[doc = "The member's name, for `member`; `null` when the link hides member names."]
    pub member: Option<String>,
    #[doc = "Whether the numbers are of the last days up to today, worked out as the\n\
        page is opened; `false` for numbers kept from when the link was made."]
    pub live: bool,
    #[doc = "The first day shown."]
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub from: Date,
    #[doc = "The last day shown."]
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub to: Date,
    #[doc = "The metric its chart shows."]
    pub metric: String,
    #[doc = "Whether costs show; without them every `cost` is `null` and spend budgets\n\
        are left out."]
    pub costs: bool,
    #[doc = "The organization's currency, which every `converted_cost` is in; a snapshot\n\
        keeps the one it was made with."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "Requests of the period whose cost is unknown, as their model has no price: every\n\
        `cost` leaves them out. `null` without costs and in a snapshot from before it was kept."]
    pub unpriced: Option<u64>,
    #[doc = "When the link was made."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "When the numbers were read: as the page was opened, or when a snapshot was taken."]
    #[serde(with = "time::serde::rfc3339")]
    pub as_of: OffsetDateTime,
    #[doc = "The instance's time zone, for times on a printed page."]
    #[schema(example = "Europe/Berlin")]
    pub time_zone: String,
    #[doc = "When the link stops working; `null` for never."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub expires_at: Option<OffsetDateTime>,
    #[doc = "Whether the page shows a small *Made with Kaeso* mark."]
    pub made_with_kaeso: bool,
    #[doc = "Usage by day in the period, days without usage left out."]
    pub days: Vec<SharedRow>,
    #[doc = "Usage by day in the period of the same length before it, for comparison."]
    pub previous_days: Vec<SharedRow>,
    #[doc = "The period's usage split by model, key, member, route, project or client,\n\
        as the kind of link shows it."]
    pub breakdowns: Vec<SharedBreakdown>,
    #[doc = "The same splits step by step, each beside the period before; empty for a snapshot\n\
        from before Kaeso kept them. A link that shows both projects and models has in each\n\
        project its models, and in each model its projects."]
    pub splits: Vec<SharedSplit>,
    #[doc = "The project's limits and budgets, for `budget`."]
    pub limits: Vec<SharedLimit>,
}

struct Opened {
    link: SharedLink,
    names: data::Names,
    costs: bool,
    members_only: bool,
}

// Every check a link passes each time it is opened: it exists and works, the install and the
// organization still allow it, the viewer may see it, and its maker still sees what it shows.
async fn opened(state: &AppState, ctx: &Ctx, token: &str, count: Throttle) -> ApiResult<Opened> {
    crate::platform::auth::throttle_ip(state, ctx, count).await?;
    let gone = || ApiError::NotFound(GONE.into());
    let link = store::by_token(&state.pg, &kaeso_core::secret::hash(token))
        .await?
        .ok_or_else(gone)?;
    if link.revoked_at.is_some() {
        return Err(ApiError::NotFound(REVOKED.into()));
    }
    if link.expires_at.is_some_and(|at| at <= ctx.now) {
        return Err(ApiError::NotFound(EXPIRED.into()));
    }
    let policy = open_policy(state, link.org_id).await?.ok_or_else(gone)?;
    let seen = seen_by(state, link.created_by, link.org_id, link.project_id)
        .await?
        .ok_or_else(gone)?;
    let costs = seen.allows(&link, link.created_by).ok_or_else(gone)?;
    let members_only = link.audience == "members" || policy.allow != "anyone";
    Ok(Opened {
        names: seen.names(&link),
        costs: costs && link.show_costs,
        members_only,
        link,
    })
}

// A link for members opens in a member's console session that meets the organization's sign-in
// rules, as opening the organization would; keys and agents act for other scopes and never count.
async fn viewer_is_member(state: &AppState, ctx: &Ctx, org: Uuid) -> ApiResult<bool> {
    let Caller::Session(session) = &ctx.caller else {
        return Ok(false);
    };
    if seen_by(state, session.user_id, org, None).await?.is_none() {
        return Ok(false);
    }
    let Some(found) = kaeso_store::pg::orgs::get(&state.pg, org).await? else {
        return Ok(false);
    };
    require_policy(state, session, Area::of_org(&found)).await?;
    Ok(true)
}

#[utoipa::path(
    get,
    path = "/share/{token}",
    summary = "What a shared link shows.",
    description = "Opens a shared link by the token in its address: no sign-in for a link\n\
    for anyone, a session of one of the organization's members otherwise. Each open is\n\
    counted and written to the organization's audit log. Answers carry\n\
    `X-Robots-Tag: noindex`.",
    tag = "share",
    params(("token" = String, Path, description = "The token after `/share/` in the link's address.")),
    responses((status = 200, body = SharedView))
)]
pub async fn open(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(token): Path<String>,
) -> ApiResult<Response> {
    let o = opened(&state, &ctx, &token, OPENS_PER_IP).await?;
    if o.members_only && !viewer_is_member(&state, &ctx, o.link.org_id).await? {
        return Err(ApiError::Authentication(MEMBERS_ONLY.into()));
    }
    let link = &o.link;
    let window = data::window(&state, link).await?;
    let data = numbers(&state, &o, &window, Part::Whole).await?;
    let as_of = if link.live {
        ctx.now
    } else {
        data.taken_at(link)
    };
    let shown = view(&state, link, data, o.names, (window.from, window.to), as_of).await?;
    let mut tx = state.pg.begin().await?;
    store::opened(&mut *tx, link.id, ctx.now).await?;
    audited(&ctx, link, Action::SharedLinkOpen)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(shown).into_response())
}

/// How much of a link's numbers somebody needs: its page, or the picture that leads to it.
#[derive(Clone, Copy)]
enum Part {
    Whole,
    Lead,
}

/// What an opened link shows, a snapshot as it was made.
async fn numbers(
    state: &AppState,
    o: &Opened,
    window: &data::Window,
    part: Part,
) -> ApiResult<SharedData> {
    Ok(match (&o.link.snapshot, o.link.live) {
        (Some(kept), false) => {
            let data = serde_json::from_value::<SharedData>(kept.clone())
                .map_err(ApiError::internal)?
                .kept();
            if o.costs { data } else { data.without_costs() }.only(&o.link)
        }
        _ => match part {
            Part::Whole => data::compute(state, &o.link, o.names, o.costs, window).await?,
            Part::Lead => data::headline(state, &o.link, o.names, o.costs, window).await?,
        }
        .shown(o.names, o.costs)
        .only(&o.link),
    })
}

async fn view(
    state: &AppState,
    link: &SharedLink,
    data: SharedData,
    names: data::Names,
    window: (Date, Date),
    as_of: OffsetDateTime,
) -> ApiResult<SharedView> {
    let org = orgs::get(&state.pg, link.org_id)
        .await?
        .filter(|_| !link.hide_organization);
    let project = match link.project_id {
        Some(p) if names.projects && link.kind != "member" => {
            store::project_names(&state.pg, link.org_id)
                .await?
                .into_iter()
                .find(|(id, _)| *id == p)
                .map(|(_, n)| n)
        }
        _ => None,
    };
    let member = match link.member_id {
        Some(m) if names.members => store::user_names(&state.pg, &[m])
            .await?
            .into_iter()
            .next()
            .map(|(_, n)| n),
        _ => None,
    };
    Ok(SharedView {
        kind: link.kind.clone(),
        title: link.title.clone(),
        organization_picture: org.as_ref().is_some_and(|o| o.avatar.is_some()),
        organization: org.map(|o| o.name).unwrap_or_default(),
        project,
        member,
        live: link.live,
        from: window.0,
        to: window.1,
        metric: link.metric.clone(),
        costs: data.costs,
        currency: data.currency,
        unpriced: data.unpriced,
        created_at: link.created_at,
        as_of,
        time_zone: crate::platform::projects::limits::instance_zone(state).await?,
        expires_at: link.expires_at,
        made_with_kaeso: store::instance(&state.pg).await?.share_mark,
        days: data.days,
        previous_days: data.previous_days,
        breakdowns: data.breakdowns,
        splits: data.splits,
        limits: data.limits,
    })
}

#[utoipa::path(
    get,
    path = "/share/{token}/picture",
    summary = "The picture of the organization that shares a link.",
    description = "For the page of the link; whoever can open the link gets it, unless the link\n\
    leaves the organization out. Not counted as an open.",
    tag = "share",
    params(("token" = String, Path, description = "The token after `/share/` in the link's address.")),
    responses((status = 200, description = "The image", content_type = "image/png"))
)]
pub async fn picture(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(token): Path<String>,
) -> ApiResult<Response> {
    let o = opened(&state, &ctx, &token, PICTURES_PER_IP).await?;
    if o.members_only && !viewer_is_member(&state, &ctx, o.link.org_id).await? {
        return Err(ApiError::Authentication(MEMBERS_ONLY.into()));
    }
    let hash = match orgs::get(&state.pg, o.link.org_id).await? {
        Some(org) if !o.link.hide_organization => org.avatar,
        _ => None,
    };
    let picture = match hash {
        Some(hash) => avatars::get(&state.pg, &hash).await?,
        None => None,
    }
    .ok_or_else(|| ApiError::not_found("picture"))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_str(&picture.content_type).map_err(ApiError::internal)?,
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=600"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        picture.data,
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/share/{token}/image.png",
    summary = "The preview image of a shared link, for chats and social posts.",
    description = "A 1200×630 PNG with the link's title, its period, its main figure and\n\
    where most of it went, or its course by day; one for members only says just that. Not counted as an open.",
    tag = "share",
    params(("token" = String, Path, description = "The token after `/share/` in the link's address.")),
    responses((status = 200, description = "The image", content_type = "image/png"))
)]
pub async fn preview(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(token): Path<String>,
) -> ApiResult<Response> {
    let o = opened(&state, &ctx, &token, OPENS_PER_IP).await?;
    let link = &o.link;
    let locale = kaeso_store::pg::users::get_locale(&state.pg, link.created_by).await?;
    // Whoever has only the address of a link for members learns neither its title nor a number.
    let card = if o.members_only {
        None
    } else {
        let window = data::window(&state, link).await?;
        let data = numbers(&state, &o, &window, Part::Lead).await?;
        Some(image::Card::of(
            link,
            &data,
            (window.from, window.to),
            locale.as_deref(),
        ))
    };
    let png = crate::off_thread::compute(move || image::render(card.as_ref(), locale.as_deref()))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=600"),
            ),
        ],
        png,
    )
        .into_response())
}

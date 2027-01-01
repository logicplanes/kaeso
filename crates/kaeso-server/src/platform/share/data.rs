use std::collections::HashMap;

use kaeso_core::calendar::Zone;
use kaeso_core::rights::{OrgRight, OrgRights, ProjectRight, ProjectRights};
use kaeso_store::clickhouse::logs::{self as ch_logs, TimelineGroup};
use kaeso_store::pg::limits as limits_store;
use kaeso_store::pg::shared_links::{self as store, SharedLink};
use kaeso_store::pg::usage::{self as usage_store, GroupBy, TopBy};
use kaeso_store::pg::zone_days::{Counted, counted};
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::platform::error::ApiResult;
use crate::platform::usage::{UsageOf, UsageRow, rows};
use crate::platform::usage_split::{
    SplitAsk, SplitBy, SplitInto, UsageBeforeCounted, UsageSplit, UsageSplitGroup, UsageSplitPart,
    UsageSplitSteps, UsageSplitSum, UsageStep, split,
};
use crate::services::exchange_rates::Money;
use crate::state::AppState;

pub const KINDS: [&str; 4] = ["analytics", "member", "budget", "project_card"];
pub const METRICS: [&str; 6] = ["requests", "tokens", "cost", "errors", "tools", "cache"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
#[schema(description = "One row of a shared view: a day, or one group of a breakdown.")]
pub struct SharedRow {
    #[doc = "The day (`YYYY-MM-DD`), model (`provider/model`), route or client; `playground`\n\
        for requests from the Playground. `null` for projects, keys and members, which\n\
        go by `name` or `number`."]
    pub key: Option<String>,
    #[doc = "The project's, key's or member's name, the model's in KPMR, or a route's provider's;\n\
        `null` when the link hides it, for a member without a name, a model KPMR doesn't\n\
        know, an organization's own provider, and a row that is a day or a client."]
    pub name: Option<String>,
    #[doc = "The place of a hidden project, key or member, 1 for the one with the most\n\
        requests, shown as *Member 1* and the like; `null` when its name shows. A preview\n\
        has both, so it can show either."]
    pub number: Option<u32>,
    #[doc = "Requests, refusals included."]
    pub requests: u64,
    #[doc = "Requests answered with a status of 400 or above."]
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
    #[doc = "Cost in USD; `null` when the link hides costs."]
    pub cost: Option<String>,
    #[doc = "`cost` in the view's `currency`, each day at that day's ECB rate; `null`\n\
        when the link hides costs."]
    #[serde(default)]
    pub converted_cost: Option<String>,
    #[doc = "MCP tool calls."]
    pub tool_calls: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "Usage split one way.")]
pub struct SharedBreakdown {
    #[doc = "`model`, `key`, `member`, `route`, `project` or `client`."]
    pub by: String,
    #[doc = "Its groups, the most requests first."]
    pub rows: Vec<SharedRow>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "A limit or budget of a shared project, with what it used.")]
pub struct SharedLimit {
    #[doc = "`project`, `member` or `key`."]
    pub level: String,
    #[doc = "The member's or key's name; `null` for the project or when the link hides it."]
    pub name: Option<String>,
    #[doc = "The place of a hidden member or key, as in a breakdown; a preview has it beside\n\
        the name."]
    pub number: Option<u32>,
    #[doc = "`request_rate`, `token_rate`, `tool_call_rate`, `token_budget`, `spend_budget` or\n\
        `request_budget`; for `period` `session` also `tool_call_budget` and `duration`."]
    pub kind: String,
    #[doc = "The one model of a limit that names exactly one model and no provider, as\n\
        `provider/model`; else `null`."]
    pub model: Option<String>,
    #[doc = "The models it counts, as `provider/model`."]
    #[serde(default)]
    pub models: Vec<String>,
    #[doc = "The providers whose requests it counts, by id. With `models` empty too, it counts\n\
        every request."]
    #[serde(default)]
    pub providers: Vec<String>,
    #[doc = "`minute` for rates; `hour`, `day`, `week`, `month`, `total` or `session` for budgets.\n\
        `session` counts each agent session on its own: the chat requests a client names a\n\
        session for, such as Claude Code's `x-claude-code-session-id`, by the key and member\n\
        that sent them."]
    pub period: String,
    #[doc = "Counts the last this many hours (`period` `hour`) or days (`day`) instead of the\n\
        calendar window; `null` for a calendar window."]
    #[serde(default)]
    pub rolling: Option<u16>,
    #[doc = "Which tokens a token limit counts: `all`, `input`, `output` or `cached`; `all` for\n\
        other kinds."]
    #[serde(default = "all_tokens")]
    pub measure: String,
    #[doc = "Requests, tool calls, tokens, or for a spend budget an amount in `currency`."]
    pub amount: String,
    #[doc = "The currency of a spend budget's `amount` and `used`; `null` for counts."]
    #[serde(default)]
    pub currency: Option<String>,
    #[doc = "Used in the current period, in the unit of `amount`, when known."]
    pub used: Option<String>,
    #[doc = "Whether it refuses requests once used up."]
    pub hard: bool,
    #[doc = "When the current period ends; `null` for `total` and rates."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub resets_at: Option<time::OffsetDateTime>,
    #[doc = "When the current window began; `null` for rates, `total`, and a snapshot kept before\n\
        windows had starts."]
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub window_start: Option<time::OffsetDateTime>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "A project, model, key, member or provider in a shared view, step by step.")]
pub struct SharedPart {
    // Its `name` is filled for projects, keys, members and providers too.
    #[serde(flatten)]
    pub used: UsageSplitPart,
    #[doc = "The place of a hidden project, key or member, the same as in the breakdown; `null`\n\
        when its name shows. A preview has both, so it can show either."]
    pub number: Option<u32>,
    #[doc = "Which of the console's colours a project's letter has by its age, counted from 0. In\n\
        an organization with project pictures the console may give it another. `null` for other\n\
        groups and where the link hides the project's name, which its colour would tell."]
    #[serde(default)]
    pub swatch: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "One of the largest groups of a shared view, and what it is made of.")]
pub struct SharedGroup {
    #[serde(flatten)]
    pub whole: SharedPart,
    #[doc = "Its largest parts, a project's models or a model's projects; `null` for other groups\n\
        and in a link that doesn't show which project uses which model."]
    pub groups: Option<Vec<SharedPart>>,
    #[doc = "All its parts that aren't listed, together; `null` when every part is."]
    pub other: Option<UsageSplitPart>,
    #[doc = "How many parts it has; `null` with `groups`."]
    pub groups_total: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(
    description = "The period's usage split one way, step by step and beside the period before. A\n\
    project, key, member or provider goes by `name`, or by `number` where the link hides it; an\n\
    organization's own provider by `key`."
)]
pub struct SharedSplit {
    #[doc = "`project`, `model`, `key`, `member` or `provider`."]
    pub by: String,
    #[doc = "What a step covers: a day, a week for more than 92 days, and for a single day an hour\n\
        while Kaeso still has its hours."]
    pub step: UsageStep,
    #[doc = "The time zone it is counted in: the instance's, or `UTC` in a snapshot from before days\n\
        followed it."]
    #[schema(required = true, example = "Europe/Berlin")]
    #[serde(default = "utc")]
    pub time_zone: String,
    #[doc = "The first day counted in `time_zone`, when there is usage from before, whose days are those\n\
        of UTC or of the zone the instance had; otherwise `null`."]
    #[serde(default)]
    pub time_zone_since: Option<String>,
    #[doc = "The zone of the days before `time_zone_since`; `null` with it."]
    #[serde(default)]
    pub time_zone_before: Option<String>,
    #[doc = "The period's first day."]
    pub from: String,
    #[doc = "The period's last day."]
    pub to: String,
    #[doc = "The first day of the period before: the period moved back by whole weeks, so a Monday\n\
        stands beside a Monday."]
    pub before_from: String,
    #[doc = "The last day of the period before."]
    pub before_to: String,
    #[doc = "How much of the period before was counted."]
    pub before_counted: UsageBeforeCounted,
    #[doc = "Since when usage was counted, no earlier than `before_from`; `null` without any usage."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub counted_since: Option<time::OffsetDateTime>,
    #[doc = "Where the stretch ends that `change` compares; `null` when nothing of the period is\n\
        over."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub compared_until: Option<time::OffsetDateTime>,
    #[doc = "The currency every cost is in."]
    pub currency: String,
    #[doc = "When each step of the period begins."]
    pub steps: Vec<String>,
    #[doc = "When each step of the period before begins."]
    pub steps_before: Vec<String>,
    #[doc = "Whether the first step began before `from`."]
    pub first_partial: bool,
    #[doc = "Whether the last step ends after `to`."]
    pub last_partial: bool,
    #[doc = "All groups together."]
    pub total: UsageSplitPart,
    #[doc = "The groups with the most requests, the most first; whatever a link shows, their order\n\
        says nothing about costs."]
    pub groups: Vec<SharedGroup>,
    #[doc = "All groups that aren't listed, together; `null` when every group is."]
    pub other: Option<UsageSplitPart>,
    #[doc = "How many groups there are, the ones in `other` included."]
    pub groups_total: u64,
}

fn utc() -> String {
    "UTC".to_owned()
}

fn uncosted(part: &mut UsageSplitPart) {
    let sum = |s: &mut UsageSplitSum| s.cost = None;
    let steps = |s: &mut UsageSplitSteps| s.cost = None;
    sum(&mut part.sum);
    for s in [&mut part.compared, &mut part.before, &mut part.change] {
        s.iter_mut().for_each(sum);
    }
    steps(&mut part.steps);
    part.steps_before.iter_mut().for_each(steps);
}

/// What a page shows of a group: not its cost in another currency, nor its media, which nobody chose to share.
fn bare(part: UsageSplitPart) -> UsageSplitPart {
    UsageSplitPart {
        cost_usd: None,
        unpriced: None,
        media: None,
        ..part
    }
}

impl SharedSplit {
    fn of(by: &str, s: UsageSplit, naming: &Naming<'_>, then: Option<&str>) -> SharedSplit {
        let start = s.before_from.clone();
        let zone = Zone::new(&s.time_zone);
        let since = s.counted_since.map(|at| {
            let format = time::macros::format_description!("[year]-[month]-[day]");
            Date::parse(&start, &format).map_or(at, |d| at.max(zone.start(d)))
        });
        let groups = s
            .groups
            .into_iter()
            .map(
                |UsageSplitGroup {
                     whole,
                     groups,
                     other,
                     groups_total,
                 }| SharedGroup {
                    whole: naming.part(by, bare(whole)),
                    groups: groups.zip(then).map(|(parts, then)| {
                        parts
                            .into_iter()
                            .map(|p| naming.part(then, bare(p)))
                            .collect()
                    }),
                    other: other.map(bare),
                    groups_total,
                },
            )
            .collect();
        SharedSplit {
            by: by.to_owned(),
            step: s.step,
            time_zone: s.time_zone,
            time_zone_since: s.time_zone_since,
            time_zone_before: s.time_zone_before,
            from: s.from,
            to: s.to,
            before_from: s.before_from,
            before_to: s.before_to,
            before_counted: s.before_counted,
            counted_since: since,
            compared_until: s.compared_until,
            currency: s.currency,
            steps: s.steps,
            steps_before: s.steps_before,
            first_partial: s.first_partial,
            last_partial: s.last_partial,
            total: bare(s.total),
            groups,
            other: s.other.map(bare),
            groups_total: s.groups_total,
        }
    }

    /// Every group and part with what it is one of.
    fn parts_mut(&mut self) -> impl Iterator<Item = (&str, &mut SharedPart)> {
        let by = self.by.as_str();
        let then = parted(by).unwrap_or(by);
        self.groups.iter_mut().flat_map(move |g| {
            std::iter::once((by, &mut g.whole))
                .chain(g.groups.iter_mut().flatten().map(move |p| (then, p)))
        })
    }

    fn without_costs(&mut self) {
        uncosted(&mut self.total);
        self.other.iter_mut().for_each(uncosted);
        for g in &mut self.groups {
            uncosted(&mut g.whole.used);
            g.groups
                .iter_mut()
                .flatten()
                .for_each(|p| uncosted(&mut p.used));
            g.other.iter_mut().for_each(uncosted);
        }
    }

    /// Without what was used only in the period before, which a link used not to name.
    fn without_gone(&mut self) {
        let all = self.groups.len();
        self.groups.retain(|g| g.whole.used.sum.requests > 0);
        self.groups_total -= (all - self.groups.len()) as u64;
    }

    fn without_pairs(&mut self) {
        for g in &mut self.groups {
            g.groups = None;
            g.other = None;
            g.groups_total = None;
        }
    }
}

/// What a project or a model is split into: each other.
fn parted(by: &str) -> Option<&'static str> {
    match by {
        "project" => Some("model"),
        "model" => Some("project"),
        _ => None,
    }
}

/// Whether its days tell when somebody worked: a member's, and a key's, which is one person's.
fn is_somebodys(by: &str) -> bool {
    matches!(by, "member" | "key")
}

/// The parts of a link's page its maker can leave out, in the page's order.
pub fn parts(link: &SharedLink) -> &'static [&'static str] {
    match (link.kind.as_str(), link.project_id) {
        ("analytics", None) => &["project", "model", "member", "provider", "client"],
        ("analytics", _) => &["model", "key", "member", "provider", "client"],
        ("member", _) => &["project", "model", "client"],
        _ => &[],
    }
}

fn leaves_out(link: &SharedLink, by: &str) -> bool {
    // A route names its provider.
    let by = if by == "route" { "provider" } else { by };
    link.leave_out.iter().any(|p| p == by)
}

/// Whether the link shows which project uses which model: somebody was shown that, and left both on.
pub fn shows_pairs(link: &SharedLink) -> bool {
    let shown = |by: &str| parts(link).contains(&by) && !leaves_out(link, by);
    link.detailed && shown("project") && shown("model")
}

/// What a link shows: kept as it was made for a snapshot, worked out anew for a live link.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SharedData {
    pub days: Vec<SharedRow>,
    pub previous_days: Vec<SharedRow>,
    pub breakdowns: Vec<SharedBreakdown>,
    // Absent in a snapshot from before its groups were kept step by step.
    #[serde(default)]
    pub splits: Vec<SharedSplit>,
    pub limits: Vec<SharedLimit>,
    pub costs: bool,
    // Of the period's requests; absent without costs and in a snapshot from before it was kept.
    #[serde(default)]
    pub unpriced: Option<u64>,
    // Kept with a snapshot, so it reads as it was made even after the org changes currency.
    #[serde(default = "usd")]
    pub currency: String,
    // When a snapshot was taken; absent in one from before it was kept, taken as its link was made.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub as_of: Option<time::OffsetDateTime>,
}

fn all_tokens() -> String {
    "all".to_owned()
}

fn usd() -> String {
    kaeso_core::currency::USD.to_owned()
}

impl SharedData {
    // A snapshot kept before organizations had a currency holds dollars only.
    pub fn kept(mut self) -> SharedData {
        if self.currency == kaeso_core::currency::USD {
            let fill = |rows: &mut Vec<SharedRow>| {
                for r in rows.iter_mut().filter(|r| r.converted_cost.is_none()) {
                    r.converted_cost.clone_from(&r.cost);
                }
            };
            fill(&mut self.days);
            fill(&mut self.previous_days);
            for b in &mut self.breakdowns {
                fill(&mut b.rows);
            }
        }
        self.without_addresses()
    }

    // One from before names that are addresses were left out may hold some: they show by place.
    fn without_addresses(mut self) -> SharedData {
        let places: HashMap<String, u32> = self
            .breakdowns
            .iter()
            .filter(|b| b.by == "member")
            .flat_map(|b| b.rows.iter().zip(1..))
            .filter_map(|(r, place)| Some((r.name.clone()?, place)))
            .collect();
        for g in self
            .splits
            .iter_mut()
            .filter(|s| s.by == "member")
            .flat_map(|s| &mut s.groups)
        {
            if let Some(name) = g.whole.used.name.take_if(|n| n.contains('@')) {
                g.whole.number = g.whole.number.or_else(|| places.get(&name).copied());
            }
        }
        for b in self.breakdowns.iter_mut().filter(|b| b.by == "member") {
            for (i, r) in b.rows.iter_mut().enumerate() {
                if r.name.as_deref().is_some_and(|n| n.contains('@')) {
                    r.name = None;
                    r.number = u32::try_from(i + 1).ok();
                }
            }
        }
        let mut hidden: Vec<String> = Vec::new();
        for l in self.limits.iter_mut().filter(|l| l.level == "member") {
            let Some(name) = l.name.take_if(|n| n.contains('@')) else {
                continue;
            };
            let place = hidden.iter().position(|n| *n == name).unwrap_or_else(|| {
                hidden.push(name);
                hidden.len() - 1
            });
            l.number = l.number.or_else(|| u32::try_from(place + 1).ok());
        }
        self
    }

    /// Whether it holds the name of a member, and of a key.
    pub fn holds_names(&self) -> (bool, bool) {
        let holds = |by: &str| {
            self.breakdowns
                .iter()
                .any(|b| b.by == by && b.rows.iter().any(|r| r.name.is_some()))
                || self
                    .limits
                    .iter()
                    .any(|l| l.level == by && l.name.is_some())
                || self
                    .splits
                    .iter()
                    .any(|s| s.by == by && s.groups.iter().any(|g| g.whole.used.name.is_some()))
        };
        (holds("member"), holds("key"))
    }

    pub fn taken_at(&self, link: &SharedLink) -> time::OffsetDateTime {
        self.as_of.unwrap_or(link.created_at)
    }

    /// The rows of a breakdown and whether `names` allows theirs.
    fn named(&mut self, names: Names) -> impl Iterator<Item = (&mut SharedBreakdown, bool)> {
        self.breakdowns.iter_mut().filter_map(move |b| {
            let show = match b.by.as_str() {
                "project" => names.projects,
                "key" => names.keys,
                "member" => names.members,
                _ => return None,
            };
            Some((b, show))
        })
    }

    /// Whether it holds more than sums.
    pub fn holds_steps(&self) -> bool {
        !self.splits.is_empty()
    }

    /// Without what the link leaves out.
    pub fn only(mut self, link: &SharedLink) -> SharedData {
        self.breakdowns.retain(|b| !leaves_out(link, &b.by));
        self.splits.retain(|s| !leaves_out(link, &s.by));
        if !shows_pairs(link) {
            self.splits.iter_mut().for_each(SharedSplit::without_pairs);
        }
        if !link.detailed {
            self.splits.retain(|s| !is_somebodys(&s.by));
            self.splits.iter_mut().for_each(SharedSplit::without_gone);
        }
        self
    }

    /// What someone who sees only these names and costs may see of it; every place stays.
    pub fn within(mut self, names: Names, costs: bool) -> SharedData {
        for (by, p) in self.splits.iter_mut().flat_map(SharedSplit::parts_mut) {
            if !names.of(by) {
                p.used.name = None;
                p.swatch = None;
            }
        }
        for (b, show) in self.named(names) {
            for (i, r) in b.rows.iter_mut().enumerate() {
                if r.key.as_deref() == Some("playground") {
                    continue;
                }
                // A snapshot kept with names only has its rows in the order they are numbered by.
                r.number = r.number.or_else(|| u32::try_from(i + 1).ok());
                if !show {
                    r.name = None;
                }
            }
        }
        for l in &mut self.limits {
            let show = if l.level == "key" {
                names.keys
            } else {
                names.members
            };
            if !show {
                l.name = None;
            }
        }
        if costs { self } else { self.without_costs() }
    }

    /// What the link shows of everything its maker sees: a name or its place, never both.
    pub fn shown(self, names: Names, costs: bool) -> SharedData {
        let mut data = self.within(names, costs);
        for (b, _) in data.named(names) {
            for r in b.rows.iter_mut().filter(|r| r.name.is_some()) {
                r.number = None;
                r.key = None;
            }
        }
        for (_, p) in data.splits.iter_mut().flat_map(SharedSplit::parts_mut) {
            if p.used.name.is_some() {
                p.number = None;
            }
        }
        for l in data.limits.iter_mut().filter(|l| l.name.is_some()) {
            l.number = None;
        }
        data
    }

    pub fn without_costs(mut self) -> SharedData {
        let strip = |rows: &mut Vec<SharedRow>| {
            rows.iter_mut().for_each(|r| {
                r.cost = None;
                r.converted_cost = None;
            });
        };
        strip(&mut self.days);
        strip(&mut self.previous_days);
        for b in &mut self.breakdowns {
            strip(&mut b.rows);
        }
        self.splits.iter_mut().for_each(SharedSplit::without_costs);
        self.limits.retain(|l| l.kind != "spend_budget");
        self.unpriced = None;
        self.costs = false;
        self
    }
}

/// What a person may share of an org, or of one of its projects.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub org: OrgRights,
    pub project: Option<ProjectRights>,
}

impl Seen {
    fn project(&self, right: ProjectRight) -> bool {
        self.project.is_some_and(|p| p.contains(right))
    }

    /// Whether the link's numbers are within what `person`, whose rights these are, sees, and whether its costs are.
    pub fn allows(&self, link: &SharedLink, person: Uuid) -> Option<bool> {
        if !self.org.contains(OrgRight::UsageShare) {
            return None;
        }
        match link.kind.as_str() {
            "analytics" if link.project_id.is_none() => self
                .org
                .contains(OrgRight::UsageOrgView)
                .then(|| self.org.contains(OrgRight::CostsOrgView)),
            "analytics" | "project_card" => self
                .project(ProjectRight::UsageView)
                .then(|| self.project(ProjectRight::CostsView)),
            "budget" => self
                .project(ProjectRight::LimitsView)
                .then(|| self.project(ProjectRight::CostsView)),
            "member" => {
                let own = link.member_id == Some(person);
                (own || self.org.contains(OrgRight::UsageOrgView))
                    .then(|| self.org.contains(OrgRight::CostsOrgView))
            }
            _ => None,
        }
    }

    /// Which names the person sees.
    pub fn can_name(&self, link: &SharedLink) -> Names {
        Names {
            members: if link.project_id.is_some() {
                self.project(ProjectRight::ProjectMembersView)
            } else {
                self.org.contains(OrgRight::MembersView)
            },
            keys: self.project(ProjectRight::KeysAllView),
            projects: true,
        }
    }

    /// Of those, the ones the link shows, so it has no name its maker couldn't see.
    pub fn names(&self, link: &SharedLink) -> Names {
        let can = self.can_name(link);
        Names {
            members: can.members && !link.hide_members,
            keys: can.keys && !link.hide_keys,
            projects: can.projects && !link.hide_projects,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Names {
    pub members: bool,
    pub keys: bool,
    pub projects: bool,
}

impl Names {
    /// Whether these names show; what isn't somebody's own always does.
    fn of(self, by: &str) -> bool {
        match by {
            "project" => self.projects,
            "key" => self.keys,
            "member" => self.members,
            _ => true,
        }
    }
}

/// The days a link shows, and whose they are.
#[derive(Clone, Debug)]
pub(crate) struct Window {
    pub zone: Counted,
    pub from: Date,
    pub to: Date,
}

/// The days of a link: of a live one the last ones, with today in the instance's zone.
pub(crate) async fn window(state: &AppState, link: &SharedLink) -> ApiResult<Window> {
    let zone = counted(&state.pg).await?;
    let today = zone.zone.date(state.clock.now());
    let (from, to) = match (link.live, link.period_days, link.from_day, link.to_day) {
        (true, Some(days), _, _) => (today - time::Duration::days(i64::from(days - 1)), today),
        (_, _, Some(from), Some(to)) => (from, to),
        _ => (today, today),
    };
    Ok(Window { zone, from, to })
}

fn shared(r: &UsageRow, costs: bool) -> SharedRow {
    SharedRow {
        key: Some(r.key.clone()),
        name: r.name.clone(),
        number: None,
        requests: r.requests,
        errors: r.errors,
        input_tokens: r.input_tokens,
        output_tokens: r.output_tokens,
        cache_read_tokens: r.cache_read_tokens,
        cache_write_tokens: r.cache_write_tokens,
        reasoning_tokens: r.reasoning_tokens,
        cost: if costs { r.cost.clone() } else { None },
        converted_cost: if costs {
            r.converted_cost.clone()
        } else {
            None
        },
        tool_calls: r.tool_calls,
    }
}

fn by_requests(rows: &mut [SharedRow]) {
    rows.sort_by(|a, b| b.requests.cmp(&a.requests).then_with(|| a.key.cmp(&b.key)));
}

// Projects, keys and members have their name where the maker sees it, and their place either way:
// what a link hides is taken out of a copy, so hiding a name never changes who is *Member 1*.
fn name_rows(rows: &mut [SharedRow], names: &HashMap<String, String>, seen: bool) {
    by_requests(rows);
    for (i, row) in rows.iter_mut().enumerate() {
        let key = row.key.take().unwrap_or_default();
        if key == "playground" {
            row.key = Some(key);
            continue;
        }
        row.name = seen.then(|| names.get(&key).cloned()).flatten();
        row.number = u32::try_from(i + 1).ok();
        // A source's requests stay apart from a key's, without saying which source.
        if key.starts_with("source:") {
            row.key = Some("source".to_owned());
        }
    }
}

struct Book {
    projects: HashMap<String, String>,
    swatches: HashMap<String, u32>,
    keys: HashMap<String, String>,
    members: HashMap<String, String>,
}

impl Book {
    fn of(&self, by: &str) -> Option<&HashMap<String, String>> {
        match by {
            "project" => Some(&self.projects),
            "key" => Some(&self.keys),
            "member" => Some(&self.members),
            _ => None,
        }
    }
}

/// How the groups of a split are named: as the rows of its breakdown, with the same places.
struct Naming<'a> {
    book: &'a Book,
    names: Names,
    places: &'a HashMap<&'static str, HashMap<String, u32>>,
}

impl Naming<'_> {
    fn part(&self, by: &str, mut used: UsageSplitPart) -> SharedPart {
        let Some(known) = self.book.of(by) else {
            if by == "provider" {
                used.name = used.key.as_deref().and_then(provider_name);
            }
            return SharedPart {
                used,
                number: None,
                swatch: None,
            };
        };
        let key = used.key.take().unwrap_or_default();
        if key == "playground" {
            used.key = Some(key);
            return SharedPart {
                used,
                number: None,
                swatch: None,
            };
        }
        used.name = known.get(&key).filter(|_| self.names.of(by)).cloned();
        let swatch = (by == "project" && self.names.projects)
            .then(|| self.book.swatches.get(&key).copied())
            .flatten();
        let number = self.places.get(by).and_then(|p| p.get(&key)).copied();
        if key.starts_with("source:") {
            used.key = Some("source".to_owned());
        }
        SharedPart {
            used,
            number,
            swatch,
        }
    }
}

fn provider_name(id: &str) -> Option<String> {
    kaeso_core::provider::lookup(id)
        .ok()
        .map(|p| p.name.to_owned())
}

// As many as `swatches` in packages/tokens/src/tokens.ts: a project has the one of its place by age
// (apps/console/src/kaeso/project-picture.tsx), so a link tells no more than which of these it is.
const SWATCHES: u32 = 10;

async fn book(state: &AppState, org: Uuid) -> ApiResult<Book> {
    let projects = store::project_names(&state.pg, org).await?;
    let id = |id| kaeso_core::id::ProjectId::from_uuid(id).to_string();
    Ok(Book {
        swatches: projects
            .iter()
            .map(|(p, _)| id(*p))
            .zip((0..SWATCHES).cycle())
            .collect(),
        projects: projects.into_iter().map(|(p, n)| (id(p), n)).collect(),
        keys: HashMap::new(),
        members: HashMap::new(),
    })
}

async fn fill_names(
    state: &AppState,
    book: &mut Book,
    found: &[String],
    by: &str,
) -> ApiResult<()> {
    use kaeso_core::id::{ApiKeyId, ServiceAccountId, SourceId, UserId};
    match by {
        "key" => {
            let ids: Vec<Uuid> = found
                .iter()
                .filter_map(|key| key.parse::<ApiKeyId>().ok().map(|k| k.uuid()))
                .collect();
            for (id, name) in store::key_names(&state.pg, &ids).await? {
                book.keys.insert(ApiKeyId::from_uuid(id).to_string(), name);
            }
            let sources: Vec<Uuid> = found
                .iter()
                .filter_map(|key| key.strip_prefix("source:")?.parse::<SourceId>().ok())
                .map(|s| s.uuid())
                .collect();
            for (id, name) in store::source_names(&state.pg, &sources).await? {
                book.keys
                    .insert(format!("source:{}", SourceId::from_uuid(id)), name);
            }
        }
        "member" => {
            let mut users = Vec::new();
            let mut accounts = Vec::new();
            for key in found {
                match key.split_once(':') {
                    Some(("user", id)) => users.extend(id.parse::<UserId>().ok().map(|u| u.uuid())),
                    Some(("service_account", id)) => {
                        accounts.extend(id.parse::<ServiceAccountId>().ok().map(|s| s.uuid()));
                    }
                    _ => {}
                }
            }
            for (id, name) in store::user_names(&state.pg, &users).await? {
                book.members
                    .insert(format!("user:{}", UserId::from_uuid(id)), name);
            }
            for (id, name) in store::service_account_names(&state.pg, &accounts).await? {
                book.members.insert(
                    format!("service_account:{}", ServiceAccountId::from_uuid(id)),
                    name,
                );
            }
        }
        _ => {}
    }
    Ok(())
}

const LONGEST_CLIENT_SPAN: i64 = 62;

// Clients come from the request log, which keeps up to its retention; the breakdown is left out
// when the log can't be read or the period is longer than Analytics reads it for.
async fn clients(
    state: &AppState,
    org: Uuid,
    project: Option<Uuid>,
    filter: &usage_store::Filter,
    Window { zone, from, to }: &Window,
    costs: bool,
    money: &Money,
) -> Option<Vec<SharedRow>> {
    if (*to - *from).whole_days() >= LONGEST_CLIENT_SPAN {
        return None;
    }
    let ch = crate::platform::logs::log_store(state).ok()?;
    let start = zone.zone.start(*from);
    let end = zone.zone.start(to.next_day()?);
    // A bucket per day, so each day's cost is converted at its own rate.
    let step = 86_400;
    let query = ch_logs::Timeline {
        project,
        filter: filter.clone(),
        failed: None,
        group: Some(TimelineGroup::Client),
        top: None,
        ahead: 0,
    };
    let found = ch_logs::timeline(ch, org, start, end, step, &query)
        .await
        .inspect_err(|e| tracing::warn!(error = %e, "a shared link's clients couldn't be read"))
        .ok()?;
    let mut by: HashMap<String, SharedRow> = HashMap::new();
    for r in found {
        let row = by.entry(r.key.clone()).or_insert_with(|| SharedRow {
            key: Some(r.key.clone()),
            ..SharedRow::default()
        });
        row.requests += r.requests;
        row.errors += r.errors;
        row.input_tokens += r.input_tokens;
        row.output_tokens += r.output_tokens;
        row.cache_read_tokens += r.cache_read_tokens;
        row.cache_write_tokens += r.cache_write_tokens;
        row.reasoning_tokens += r.reasoning_tokens;
        if costs {
            let add = |sum: &Option<String>, more: rust_decimal::Decimal| {
                sum.as_deref()
                    .and_then(|c| c.parse::<rust_decimal::Decimal>().ok())
                    .unwrap_or_default()
                    + more
            };
            let cost = kaeso_core::cost::cost_from_raw(r.cost);
            let day = time::OffsetDateTime::from_unix_timestamp(r.start_unix)
                .map_or(*from, |at| at.date());
            let converted = money.on(cost, day).unwrap_or_default();
            row.cost = Some(add(&row.cost, cost).normalize().to_string());
            row.converted_cost = Some(money.text(add(&row.converted_cost, converted)));
        }
    }
    let mut rows: Vec<SharedRow> = by.into_values().collect();
    by_requests(&mut rows);
    Some(rows)
}

/// The numbers of a link's picture: its days and its first part, or its limits. Which project uses
/// which model isn't among them, whatever its page shows: more people see a picture than open a link.
pub(crate) async fn headline(
    state: &AppState,
    link: &SharedLink,
    names: Names,
    costs: bool,
    window: &Window,
) -> ApiResult<SharedData> {
    let first = parts(link)
        .iter()
        .find(|p| **p != "client" && !leaves_out(link, p));
    let lead = SharedLink {
        leave_out: parts(link)
            .iter()
            .filter(|p| Some(*p) != first)
            .map(|p| (*p).to_owned())
            .collect(),
        detailed: false,
        ..link.clone()
    };
    compute(state, &lead, names, costs, window).await
}

fn filter_of(link: &SharedLink) -> usage_store::Filter {
    usage_store::Filter {
        member: link.member_id.map(usage_store::Member::User),
        ..usage_store::Filter::default()
    }
}

async fn lead(
    state: &AppState,
    link: &SharedLink,
    names: Names,
    costs: bool,
    window: &Window,
    money: &Money,
) -> ApiResult<SharedData> {
    let filter = filter_of(link);
    let mut data = SharedData {
        costs,
        currency: money.code.clone(),
        as_of: Some(state.clock.now()),
        ..SharedData::default()
    };
    if link.kind == "budget" {
        data.limits = limits(state, link, names).await?;
        return Ok(data);
    }
    let (from, to) = (window.from, window.to);
    let days = (to - from).whole_days() + 1;
    let before = (
        from - time::Duration::days(days),
        from - time::Duration::days(1),
    );
    let of = || UsageOf {
        org: link.org_id,
        project: link.project_id,
        costs,
    };
    let day_rows = |days| {
        rows(
            state,
            of(),
            &window.zone,
            days,
            GroupBy::Day,
            &filter,
            money,
        )
    };
    let days = day_rows((from, to)).await?;
    data.unpriced = costs.then(|| days.iter().map(|r| r.unpriced).sum());
    data.days = days.iter().map(|r| shared(r, costs)).collect();
    data.previous_days = day_rows(before)
        .await?
        .iter()
        .map(|r| shared(r, costs))
        .collect();
    Ok(data)
}

/// The numbers of a link for its period, with costs only when `costs`; what `names` allows has both its
/// name and its place, for `SharedData::shown` to choose from.
pub(crate) async fn compute(
    state: &AppState,
    link: &SharedLink,
    names: Names,
    costs: bool,
    window: &Window,
) -> ApiResult<SharedData> {
    let org = link.org_id;
    let project = link.project_id;
    let filter = filter_of(link);
    let money = Money::of_org(state, org).await?;
    let mut data = lead(state, link, names, costs, window, &money).await?;
    if link.kind == "budget" {
        return Ok(data);
    }
    let of = || UsageOf {
        org,
        project,
        costs,
    };
    let dims: &[(&'static str, GroupBy)] = match (link.kind.as_str(), project) {
        ("project_card", _) => &[("model", GroupBy::Model)],
        ("member", _) => &[("project", GroupBy::Project), ("model", GroupBy::Model)],
        ("analytics", None) => &[
            ("project", GroupBy::Project),
            ("model", GroupBy::Model),
            ("member", GroupBy::Member),
            ("route", GroupBy::Route),
        ],
        _ => &[
            ("model", GroupBy::Model),
            ("key", GroupBy::Key),
            ("member", GroupBy::Member),
            ("route", GroupBy::Route),
        ],
    };
    let dims: Vec<(&'static str, GroupBy)> = dims
        .iter()
        .filter(|(by, _)| !leaves_out(link, by))
        .copied()
        .collect();
    let mut found = Vec::with_capacity(dims.len());
    let mut splits = Vec::with_capacity(dims.len());
    for (by, group) in dims {
        found.push((by, {
            let days = (window.from, window.to);
            rows(state, of(), &window.zone, days, group, &filter, &money).await?
        }));
        let (by, group) = match group {
            GroupBy::Route => ("provider", GroupBy::Provider),
            other => (by, other),
        };
        if !link.detailed && is_somebodys(by) {
            continue;
        }
        let then = parted(by).filter(|_| shows_pairs(link));
        let ask = SplitInto {
            by: SplitBy::Total(group),
            top: GROUPS,
            also: None,
            then: then.map(|then| {
                SplitBy::Total(match then {
                    "project" => GroupBy::Project,
                    _ => GroupBy::Model,
                })
            }),
            then_top: PARTS_OF_A_GROUP,
            // By cost, what is listed would tell what costs the most in a link that hides it.
            top_by: TopBy::Requests,
        };
        let split = steps(state, of, window, ask, &filter, &money).await?;
        splits.push((by, then, split));
    }

    let mut book = book(state, org).await?;
    let mut places: HashMap<&'static str, HashMap<String, u32>> = HashMap::new();
    for (by, rows) in &found {
        if *by == "route" || *by == "model" {
            continue;
        }
        let mut keys = placed(rows);
        // Used only in the period before: they come after all others.
        for key in splits.iter().flat_map(|(b, then, s)| {
            let whole = s.groups.iter().filter(move |_| b == by).map(|g| &g.whole);
            let inner = s.groups.iter().filter(move |_| *then == Some(*by));
            whole
                .chain(inner.flat_map(|g| g.groups.iter().flatten()))
                .filter_map(|p| p.key.as_ref())
        }) {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        fill_names(state, &mut book, &keys, by).await?;
        places.insert(by, keys.into_iter().zip(1..).collect());
    }
    let naming = Naming {
        book: &book,
        names,
        places: &places,
    };
    data.splits = splits
        .into_iter()
        .map(|(by, then, s)| SharedSplit::of(by, s, &naming, then))
        .collect();
    for (by, found) in found {
        let mut out: Vec<SharedRow> = found.iter().map(|r| shared(r, costs)).collect();
        match book.of(by) {
            Some(known) => name_rows(&mut out, known, names.of(by)),
            None => by_requests(&mut out),
        }
        if by == "route" {
            for r in &mut out {
                r.name = r
                    .key
                    .as_deref()
                    .and_then(|k| k.rsplit(':').next())
                    .and_then(provider_name);
            }
        }
        data.breakdowns.push(SharedBreakdown {
            by: by.to_owned(),
            rows: out,
        });
    }
    if link.kind != "project_card"
        && !leaves_out(link, "client")
        && let Some(rows) = clients(state, org, project, &filter, window, costs, &money).await
    {
        data.breakdowns.push(SharedBreakdown {
            by: "client".into(),
            rows,
        });
    }
    Ok(data)
}

const GROUPS: u32 = 20;
const PARTS_OF_A_GROUP: u32 = 12;
const MOST_BY_DAY: i64 = 92;

/// The keys of a breakdown in the order its rows are numbered in.
fn placed(rows: &[UsageRow]) -> Vec<String> {
    let mut rows: Vec<&UsageRow> = rows.iter().collect();
    rows.sort_by(|a, b| b.requests.cmp(&a.requests).then_with(|| a.key.cmp(&b.key)));
    rows.into_iter().map(|r| r.key.clone()).collect()
}

/// A split in steps that suit the period: hours for a day, weeks for more than a quarter.
async fn steps(
    state: &AppState,
    of: impl Fn() -> UsageOf,
    Window { zone, from, to }: &Window,
    ask: SplitInto,
    filter: &usage_store::Filter,
    money: &Money,
) -> ApiResult<UsageSplit> {
    let now = state.clock.now();
    let asked = |step| SplitAsk {
        days: (*from, *to),
        step,
        zone: zone.clone(),
        split: ask.clone(),
        times: false,
        filter,
    };
    let start = zone.zone.start(*from);
    let kept = now - start < limits_store::QUARTERS_KEPT;
    if from == to && kept {
        let by_hour = split(state, of(), asked(UsageStep::Hour), money, now).await?;
        // Kaeso didn't keep hours yet when that day began: only the day has all of it.
        if by_hour.counted_since.is_some_and(|at| at <= start) {
            return Ok(by_hour);
        }
    }
    let step = if (*to - *from).whole_days() < MOST_BY_DAY {
        UsageStep::Day
    } else {
        UsageStep::Week
    };
    split(state, of(), asked(step), money, now).await
}

async fn limits(state: &AppState, link: &SharedLink, names: Names) -> ApiResult<Vec<SharedLimit>> {
    use kaeso_core::limits::Subject;
    let Some(project) = link.project_id else {
        return Ok(Vec::new());
    };
    let now = state.clock.now();
    let rows = limits_store::list(&state.pg, project).await?;
    let mut users = Vec::new();
    let mut accounts = Vec::new();
    let mut keys = Vec::new();
    let mut models = Vec::new();
    let mut found = Vec::new();
    for row in &rows {
        let view = crate::platform::projects::limits::view(state, project, row, now).await?;
        let l = row.limit()?;
        match l.subject {
            Subject::User(u) => users.push(u),
            Subject::ServiceAccount(s) => accounts.push(s),
            Subject::Key(k) => keys.push(k),
            Subject::Org(_) | Subject::Project(_) | Subject::Group(_) => {}
        }
        models.extend(l.scope.model_ids());
        found.push((l, view));
    }
    let mut member_names: HashMap<Uuid, String> = store::user_names(&state.pg, &users)
        .await?
        .into_iter()
        .collect();
    member_names.extend(store::service_account_names(&state.pg, &accounts).await?);
    let key_names: HashMap<Uuid, String> = store::key_names(&state.pg, &keys)
        .await?
        .into_iter()
        .collect();
    let model_names: HashMap<Uuid, String> = store::model_names(&state.pg, &models)
        .await?
        .into_iter()
        .collect();
    let mut places: HashMap<(&str, Uuid), u32> = HashMap::new();
    let mut out = Vec::new();
    for (l, view) in found {
        let (name, number) = match l.subject {
            Subject::Org(_) | Subject::Project(_) | Subject::Group(_) => (None, None),
            Subject::User(id) | Subject::ServiceAccount(id) => {
                let next =
                    u32::try_from(places.iter().filter(|((k, _), _)| *k == "member").count() + 1)
                        .unwrap_or(0);
                let place = *places.entry(("member", id)).or_insert(next);
                let name = names
                    .members
                    .then(|| member_names.get(&id).cloned())
                    .flatten();
                (name, Some(place))
            }
            Subject::Key(id) => {
                let next =
                    u32::try_from(places.iter().filter(|((k, _), _)| *k == "key").count() + 1)
                        .unwrap_or(0);
                let place = *places.entry(("key", id)).or_insert(next);
                let name = names.keys.then(|| key_names.get(&id).cloned()).flatten();
                (name, Some(place))
            }
        };
        out.push(SharedLimit {
            level: view.level.to_owned(),
            name,
            number,
            kind: view.kind.to_owned(),
            model: view.model.and_then(|m| model_names.get(&m.uuid()).cloned()),
            models: l
                .scope
                .models
                .iter()
                .filter_map(|m| model_names.get(&m.id).cloned())
                .collect(),
            providers: l.scope.providers.clone(),
            period: view.period.to_owned(),
            rolling: view.rolling,
            measure: view.measure.to_owned(),
            amount: view.amount,
            currency: view.currency,
            used: view.used,
            hard: view.hard,
            resets_at: view.resets_at,
            window_start: view.window_start,
        });
    }
    Ok(out)
}

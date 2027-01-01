use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::Json;
use axum::extract::State;
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_store::StoreError;
use kaeso_store::clickhouse::logs::{self as log, LogSpans, LogSplit, TimelineGroup, TimesOf};
use kaeso_store::pg::limits::{MediaSums, QUARTERS_KEPT};
use kaeso_store::pg::overview::{first_day, quarters_since};
use kaeso_store::pg::usage::{
    self as store, GroupBy, Split, SplitDays, SplitMedia, SplitPart, SplitSpan, Step, TopBy,
};
use kaeso_store::pg::zone_days::Counted;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::logs::{log_store, unavailable as logs_unavailable};
use super::usage::{
    ProjectFilter, Scope, USAGE_UNAVAILABLE, UsageFilter, UsageMedia, UsageOf, asked_days, count,
    grouping, ids_of, org_scope, parse_day, project_scope, public_key, stored_key,
};
use crate::platform::params::{Path, Query};
use crate::services::exchange_rates::Money;
use crate::state::AppState;

const TOP: u32 = 7;
const MOST: u32 = 500;
const MOST_DAYS: i64 = 400;
const MOST_HOURLY_DAYS: i64 = 7;
const MOST_STEPS: i64 = 2000;
// What only the request log knows is read from every single request.
const MOST_LOG_DAYS: i64 = 90;
const TIMES_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);
// Listed groups and parts times steps: what one answer holds, however long the period is. One list
// may be longer than a board of groups with their parts.
const MOST_CELLS: i64 = 12_000;
const MOST_CELLS_OF_A_LIST: i64 = 50_000;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UsageSplitQuery {
    #[doc = "Required. What usage is split by: `model`, `provider`, `key`, `member`, `route`,\n\
        `billed_to`, `source` or, for orgs, `project`, each as in `usage`; or what only the request\n\
        log knows, over at most 90 days: `client` (the app), `repository`, `branch` (as `repository:branch`), `alias` or\n\
        `error_kind`, each empty for requests without one."]
    #[param(example = "model", required = true)]
    pub by: Option<String>,
    #[doc = "First day (`YYYY-MM-DD`, of `time_zone`); default 29 days before `to`."]
    pub from: Option<String>,
    #[doc = "Last day (inclusive), today at the latest; default today."]
    pub to: Option<String>,
    #[doc = "Whose days, weeks, months and hours: `UTC` (default), or `instance` for the instance's\n\
        time zone, which its name stands for too."]
    #[param(example = "instance")]
    pub time_zone: Option<String>,
    #[doc = "What a step covers: `day` (default, `from` and `to` at most 400 days apart), `week`\n\
        (Monday to Sunday) or `month`, both as far back as you like, or `hour` (at most 7 days, of\n\
        the last 95)."]
    #[param(example = "month")]
    pub step: Option<String>,
    #[doc = "A second grouping: splits each listed group further, such as `then=model` with\n\
        `by=project`."]
    #[param(example = "model")]
    pub then: Option<String>,
    #[doc = "How many parts of each group are listed, 1 to 500; default 7. All others are its\n\
        `other`."]
    #[param(minimum = 1, maximum = 500)]
    pub then_top: Option<u32>,
    #[doc = "How many groups are listed, 1 to 500; default 7. All others are `other`. An answer holds\n\
        at most 50,000 steps of groups, or of one group's parts, and 12,000 where several groups\n\
        have parts, so a long period in short steps lists fewer."]
    #[param(minimum = 1, maximum = 500)]
    pub top: Option<u32>,
    #[doc = "A group, by its `key`, that is listed however small it is, as one of the `top`. A key no\n\
        group has changes nothing."]
    #[param(example = "openai/gpt-5")]
    pub also: Option<String>,
    #[doc = "`true` adds `answer_time` to every group and part, from the request log; it takes a\n\
        moment longer."]
    pub times: Option<bool>,
    #[doc = "What makes a group large, in the period or in the one before: `requests` (default),\n\
        `tokens`, `errors` or, with the right to see costs, `cost`."]
    pub top_by: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[schema(description = "What a group used, or by how much that changed.")]
pub struct UsageSplitSum {
    #[doc = "Model requests, refusals included."]
    pub requests: i64,
    #[doc = "Of those, the ones answered with a status of 400 or above."]
    pub errors: i64,
    #[doc = "Uncached input tokens."]
    pub input_tokens: i64,
    #[doc = "Output tokens."]
    pub output_tokens: i64,
    #[doc = "Cache reads."]
    pub cache_read_tokens: i64,
    #[doc = "Cache writes."]
    pub cache_write_tokens: i64,
    #[doc = "Cost in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<String>, example = "94.35")]
    pub cost: Option<String>,
    #[doc = "Tool calls through the projects' MCP portals; `null` unless split by `project`\n\
        without a filter, and in `groups` of a group, as they are counted by day and project\n\
        only."]
    pub tool_calls: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[schema(
    description = "What a group used in each step, every list as long as the period's steps, with 0\n\
    for a step without usage; before `counted_since` nothing was counted."
)]
pub struct UsageSplitSteps {
    #[doc = "Model requests of each step."]
    pub requests: Vec<i64>,
    #[doc = "Failed requests of each step."]
    pub errors: Vec<i64>,
    #[doc = "Uncached input tokens of each step."]
    pub input_tokens: Vec<i64>,
    #[doc = "Output tokens of each step."]
    pub output_tokens: Vec<i64>,
    #[doc = "Cache reads of each step."]
    pub cache_read_tokens: Vec<i64>,
    #[doc = "Cache writes of each step."]
    pub cache_write_tokens: Vec<i64>,
    #[doc = "Cost of each step in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<Vec<String>>)]
    pub cost: Option<Vec<String>>,
    #[doc = "Tool calls of each step, or `null` as in the sums."]
    pub tool_calls: Option<Vec<i64>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(description = "How long answered requests took, from start to end.")]
pub struct UsageSplitTimes {
    #[doc = "How many there were in the request log."]
    pub requests: u64,
    #[doc = "The median, in milliseconds."]
    #[schema(example = 1840)]
    pub median_ms: u64,
    #[doc = "The 95th percentile, in milliseconds."]
    #[schema(example = 6200)]
    pub p95_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "A group's usage beside its usage in the period before.")]
pub struct UsageSplitPart {
    #[doc = "The group, as `usage` grouped the same way names it; `null` for `total` and `other`."]
    pub key: Option<String>,
    #[doc = "A model's name in KPMR; `null` for other groups."]
    #[schema(example = "Gemini 4 Carbon")]
    pub name: Option<String>,
    #[doc = "The whole period."]
    pub sum: UsageSplitSum,
    #[doc = "The period up to `compared_until`, which `change` compares; `null` when that is."]
    pub compared: Option<UsageSplitSum>,
    #[doc = "The same stretch of the period before; `null` with `compared_until`, and when\n\
        `before_counted` is `none`."]
    pub before: Option<UsageSplitSum>,
    #[doc = "`compared` minus `before`, or `null` with it. The changes of all groups and `other`\n\
        add up to the change of `total`."]
    pub change: Option<UsageSplitSum>,
    #[doc = "`sum`'s cost in US dollars; `null` without the right to see costs."]
    #[serde(default)]
    #[schema(value_type = Option<String>, example = "101.9")]
    pub cost_usd: Option<String>,
    #[doc = "Requests of `sum` whose cost is unknown, as in `usage`: `cost` leaves them out. `null` by\n\
        hour."]
    #[serde(default)]
    pub unpriced: Option<u64>,
    #[doc = "What the media requests of `sum` made or heard; `null` by hour and for what only the\n\
        request log knows."]
    #[serde(default)]
    pub media: Option<UsageMedia>,
    #[doc = "With `times`, how long its answers took in the period; `null` without an answered\n\
        request, and when the period is over 90 days or reaches back further than the request log."]
    #[serde(default)]
    pub answer_time: Option<UsageSplitTimes>,
    #[doc = "Each step of the period, as `steps` names them."]
    pub steps: UsageSplitSteps,
    #[doc = "Each step of the period before, as `steps_before` names them; `null` when\n\
        `before_counted` is `none`."]
    pub steps_before: Option<UsageSplitSteps>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "A listed group, and with `then` what it is made of.")]
pub struct UsageSplitGroup {
    #[serde(flatten)]
    pub whole: UsageSplitPart,
    #[doc = "Its largest parts by `then`, the largest of the period first; `null` without `then`.\n\
        They and `other` add up to the group."]
    pub groups: Option<Vec<UsageSplitPart>>,
    #[doc = "All its parts that aren't listed, together; `null` when every part is."]
    pub other: Option<UsageSplitPart>,
    #[doc = "How many parts it has, the ones in `other` included; `null` without `then`."]
    pub groups_total: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "What a step covers.")]
pub enum UsageStep {
    #[doc = "An hour."]
    Hour,
    #[doc = "A day."]
    Day,
    #[doc = "Monday to Sunday."]
    Week,
    #[doc = "A calendar month."]
    Month,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "How much of the period before was counted.")]
pub enum UsageBeforeCounted {
    #[doc = "All of it."]
    Whole,
    #[doc = "It began before `counted_since`, so it holds less than its days and a change says\n\
        little."]
    Part,
    #[doc = "None of it: there is nothing to compare with."]
    None,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "The usage of a period and of the one before it, split into groups.")]
pub struct UsageSplit {
    #[doc = "What a step covers."]
    pub step: UsageStep,
    #[doc = "The time zone it is counted in: the one asked for, or `UTC` while the instance's own\n\
        days are being counted, for some minutes after an update or a change of its zone."]
    #[schema(required = true, example = "Europe/Berlin")]
    #[serde(default = "utc")]
    pub time_zone: String,
    #[doc = "The first day counted in `time_zone`, when there is usage from before: days until then\n\
        are those of UTC, or of the zone the instance had. `null` when every day is one of\n\
        `time_zone`."]
    #[serde(default)]
    pub time_zone_since: Option<String>,
    #[doc = "The zone of the days before `time_zone_since`; `null` with it."]
    #[schema(example = "UTC")]
    #[serde(default)]
    pub time_zone_before: Option<String>,
    #[doc = "The period's first day."]
    #[schema(example = "2026-01-01")]
    pub from: String,
    #[doc = "The period's last day."]
    #[schema(example = "2026-12-28")]
    pub to: String,
    #[doc = "The first day of the period before: the period moved back by the fewest whole steps\n\
        that make it end before `from`, by hour and by day by whole weeks. So a Monday stands\n\
        beside a Monday, and a year up to today by month beside the same days of the year before."]
    #[schema(example = "2025-01-01")]
    pub before_from: String,
    #[doc = "The last day of the period before."]
    #[schema(example = "2025-12-28")]
    pub before_to: String,
    #[doc = "How much of the period before was counted."]
    pub before_counted: UsageBeforeCounted,
    #[doc = "Since when usage was counted: the day of the first request or, by hour, when Kaeso\n\
        began to keep hours, or for what only the request log knows its first whole day, if that\n\
        was later. Steps before it are 0 because nothing was counted;\n\
        `null` without any usage."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub counted_since: Option<OffsetDateTime>,
    #[doc = "Where the stretch ends that `change` compares: the end of `to`, or while that isn't\n\
        over the start of today, by hour of this hour. `null` when nothing of the period is over."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub compared_until: Option<OffsetDateTime>,
    #[doc = "The organization's currency, which every cost is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "When each step of the period begins: a day, or by hour an instant, up to the hour that\n\
        runs."]
    #[schema(example = json!(["2026-01-01", "2026-02-01"]))]
    pub steps: Vec<String>,
    #[doc = "When each step of the period before begins, each beside the one it is compared with."]
    #[schema(example = json!(["2025-01-01", "2025-02-01"]))]
    pub steps_before: Vec<String>,
    #[doc = "Whether the first step began before `from`, so that it counts only its days from then\n\
        on. The same holds for the period before."]
    pub first_partial: bool,
    #[doc = "Whether the last step ends after `to`, so that it counts only its days up to then."]
    pub last_partial: bool,
    #[doc = "All groups together."]
    pub total: UsageSplitPart,
    #[doc = "The largest groups, the largest of the period first."]
    pub groups: Vec<UsageSplitGroup>,
    #[doc = "All groups that aren't listed, together; `null` when every group is."]
    pub other: Option<UsageSplitPart>,
    #[doc = "How many groups there are in both periods, the ones in `other` included."]
    pub groups_total: u64,
}

fn utc() -> String {
    "UTC".to_owned()
}

#[derive(Clone, Copy, Default)]
struct Used {
    // Requests, errors, and input, output, cache read and cache write tokens.
    counts: [i64; 6],
    cost: Decimal,
    tool_calls: i64,
}

impl Used {
    fn add(&mut self, o: &Used) {
        for (a, b) in self.counts.iter_mut().zip(o.counts) {
            *a = a.saturating_add(b);
        }
        self.cost += o.cost;
        self.tool_calls = self.tool_calls.saturating_add(o.tool_calls);
    }

    fn minus(&self, o: &Used) -> Used {
        let mut out = *self;
        for (a, b) in out.counts.iter_mut().zip(o.counts) {
            *a = a.saturating_sub(b);
        }
        out.cost -= o.cost;
        out.tool_calls = out.tool_calls.saturating_sub(o.tool_calls);
        out
    }
}

fn midnight(day: Date) -> PrimitiveDateTime {
    day.midnight()
}

fn days(n: i64) -> Duration {
    Duration::days(n)
}

// The same day `n` months earlier, or that month's last where it is shorter.
fn months_before(day: Date, n: i64) -> Date {
    let month = i64::from(day.year()) * 12 + i64::from(u8::from(day.month())) - 1 - n;
    let year = i32::try_from(month.div_euclid(12)).unwrap_or_default();
    let month = u8::try_from(month.rem_euclid(12) + 1)
        .ok()
        .and_then(|m| Month::try_from(m).ok())
        .unwrap_or(Month::January);
    let last = month.length(year);
    Date::from_calendar_date(year, month, day.day().min(last)).unwrap_or(Date::MIN)
}

impl UsageStep {
    // Where the step of a day begins; an hour begins where it is asked for.
    fn start(self, at: PrimitiveDateTime) -> PrimitiveDateTime {
        let day = at.date();
        match self {
            UsageStep::Hour => at,
            UsageStep::Day => midnight(day),
            UsageStep::Week => {
                let since_monday = i64::from(day.weekday().number_days_from_monday());
                midnight(day.saturating_sub(days(since_monday)))
            }
            UsageStep::Month => midnight(day.replace_day(1).unwrap_or(day)),
        }
    }

    fn next(self, start: PrimitiveDateTime) -> PrimitiveDateTime {
        match self {
            UsageStep::Hour => start.saturating_add(Duration::HOUR),
            UsageStep::Day => start.saturating_add(days(1)),
            UsageStep::Week => start.saturating_add(days(7)),
            // The 1st plus 31 days is in the next month, whichever month it is.
            UsageStep::Month => self.start(start.saturating_add(days(31))),
        }
    }
}

#[derive(Clone, Copy)]
enum Shift {
    Days(i64),
    // Whether the period begins on a 1st, so that a month's last day stands beside a month's last.
    Months(i64, bool),
}

impl Shift {
    fn of(step: UsageStep, from: Date, to: Date) -> Shift {
        let length = (to - from).whole_days() + 1;
        match step {
            // A Saturday beside a Friday would say more about the week than about the usage.
            UsageStep::Hour | UsageStep::Day | UsageStep::Week => Shift::Days((length + 6) / 7 * 7),
            UsageStep::Month => {
                let month = |d: Date| i64::from(d.year()) * 12 + i64::from(u8::from(d.month()));
                let apart = (month(to) - month(from)).max(1);
                let whole = from.day() == 1;
                let shift = Shift::Months(apart, whole);
                if shift.end_back(to) < from {
                    shift
                } else {
                    Shift::Months(apart + 1, whole)
                }
            }
        }
    }

    fn back(self, day: Date) -> Date {
        match self {
            Shift::Days(n) => day.saturating_sub(days(n)),
            Shift::Months(n, _) => months_before(day, n),
        }
    }

    // The same of a stretch's last day.
    fn end_back(self, day: Date) -> Date {
        let back = self.back(day);
        let last = |d: Date| d.month().length(d.year());
        match self {
            Shift::Months(_, true) if day.day() == last(day) => {
                back.replace_day(last(back)).unwrap_or(back)
            }
            _ => back,
        }
    }
}

// Days, weeks and months stand on the calendar, as the midnights of their days whatever the zone;
// hours are instants in UTC, as an hour of the clocks can come twice.
struct Period {
    zone: Counted,
    step: UsageStep,
    from: Date,
    to: Date,
    before_from: Date,
    before_to: Date,
    now: Span,
    before: Span,
    // Where the compared stretch ends, in the period and in the one before.
    until: Option<(PrimitiveDateTime, PrimitiveDateTime)>,
    steps: Vec<PrimitiveDateTime>,
    // By hour as long as `steps`, so an hour that comes twice has the same one beside it twice.
    steps_before: Vec<PrimitiveDateTime>,
}

#[derive(Clone, Copy)]
struct Span {
    from: PrimitiveDateTime,
    end: PrimitiveDateTime,
}

fn in_utc(at: OffsetDateTime) -> PrimitiveDateTime {
    let at = at.to_offset(time::UtcOffset::UTC);
    PrimitiveDateTime::new(at.date(), at.time())
}

impl Period {
    fn new(
        (from, to): (Date, Date),
        step: UsageStep,
        zone: Counted,
        now: OffsetDateTime,
    ) -> ApiResult<Period> {
        let today = zone.zone.date(now);
        let to = to.min(today);
        if from > to {
            return Err(ApiError::invalid(
                "from",
                "`from` must be on or before `to`.",
            ));
        }
        let apart = (to - from).whole_days();
        let refused = match step {
            UsageStep::Hour if apart >= MOST_HOURLY_DAYS => {
                Some("By hour, a split covers at most 7 days; use `day`.")
            }
            UsageStep::Hour if now - zone.zone.start(from) >= QUARTERS_KEPT => {
                Some("Hours are kept for 95 days; use `day`.")
            }
            UsageStep::Day if apart > MOST_DAYS => {
                Some("By day, `from` and `to` are at most 400 days apart; use `week` or `month`.")
            }
            UsageStep::Week if apart / 7 >= MOST_STEPS => {
                Some("By week, a split covers at most 2000 weeks; use `month`.")
            }
            UsageStep::Month if apart / 28 >= MOST_STEPS => {
                Some("`from` is too long ago for a split.")
            }
            _ => None,
        };
        if let Some(why) = refused {
            return Err(ApiError::invalid("from", why));
        }
        let shift = Shift::of(step, from, to);
        let mut period = Period {
            step,
            from,
            to,
            before_from: shift.back(from),
            before_to: shift.end_back(to),
            now: Span {
                from: midnight(from),
                end: midnight(to),
            },
            before: Span {
                from: midnight(from),
                end: midnight(from),
            },
            until: None,
            steps: Vec::new(),
            steps_before: Vec::new(),
            zone,
        };
        period.now = period.span(from, to);
        period.before = period.span(period.before_from, period.before_to);
        if step == UsageStep::Hour {
            period.hours(shift, now);
        } else {
            period.days(shift, today);
        }
        Ok(period)
    }

    fn span(&self, from: Date, to: Date) -> Span {
        let next = to.saturating_add(days(1));
        Span {
            from: self.begin(from),
            end: self.begin(next),
        }
    }

    // Where a day begins, as steps are written.
    fn begin(&self, day: Date) -> PrimitiveDateTime {
        match self.step {
            UsageStep::Hour => in_utc(self.zone.zone.start(day)),
            _ => midnight(day),
        }
    }

    fn instant(&self, at: PrimitiveDateTime) -> OffsetDateTime {
        match self.step {
            UsageStep::Hour => at.assume_utc(),
            _ => self.zone.zone.start(at.date()),
        }
    }

    fn all_steps(&self, from: PrimitiveDateTime, end: PrimitiveDateTime) -> Vec<PrimitiveDateTime> {
        std::iter::successors(Some(self.step.start(from)), |s| Some(self.step.next(*s)))
            .take_while(|s| *s < end)
            .collect()
    }

    fn days(&mut self, shift: Shift, today: Date) {
        self.steps = self.all_steps(self.now.from, self.now.end);
        self.steps_before = self.all_steps(self.before.from, self.before.end);
        self.steps_before.truncate(self.steps.len());
        let until = self.now.end.min(midnight(today));
        self.until = (until > self.now.from).then(|| {
            let last = until.date().saturating_sub(days(1));
            (
                until,
                midnight(shift.end_back(last)).saturating_add(days(1)),
            )
        });
    }

    fn hours(&mut self, shift: Shift, now: OffsetDateTime) {
        let clock = in_utc(now).saturating_add(Duration::NANOSECOND);
        // Hours to come hold nothing yet, so they are no steps.
        self.steps = self.all_steps(self.now.from, self.now.end.min(clock));
        // The same time of day a week or more before, whatever the clocks did in between.
        let zone = &self.zone.zone;
        let back = |at: PrimitiveDateTime| {
            let local = zone.local(at.assume_utc());
            in_utc(zone.at(shift.back(local.date()), local.time()))
        };
        self.steps_before = self.steps.iter().map(|s| back(*s)).collect();
        let running = self.steps.last().copied().unwrap_or(self.now.from);
        let is_over = self.now.end < clock;
        self.until = if is_over {
            Some((self.now.end, self.before.end))
        } else {
            (running > self.now.from).then(|| (running, back(running)))
        };
    }

    fn label(&self, step: &PrimitiveDateTime) -> String {
        match self.step {
            UsageStep::Hour => step.assume_utc().format(&Rfc3339).unwrap_or_default(),
            _ => step.date().to_string(),
        }
    }

    // How many groups and parts of each can be listed: more steps leave room for fewer.
    fn fit(&self, split: &mut SplitInto) {
        let steps = i64::try_from(self.steps.len()).unwrap_or(i64::MAX).max(1);
        let is_a_list = split.then.is_none() || split.top == 1;
        let most = if is_a_list {
            MOST_CELLS_OF_A_LIST
        } else {
            MOST_CELLS
        } / steps;
        let rows = |s: &SplitInto| {
            // Beside its parts each group has a row of its own and one for all others.
            let each = s.then.map_or(1, |_| i64::from(s.then_top) + 2);
            i64::from(s.top) * each
        };
        while rows(split) > most {
            if split.then.is_some() && split.then_top > 3 {
                split.then_top -= 1;
            } else if split.top > 1 {
                split.top -= 1;
            } else {
                break;
            }
        }
    }

    fn read(&self, before: bool) -> SplitDays {
        // What is still running has no part in a change, and neither has what stands beside it.
        let nothing = (self.now.from, self.before.from);
        let (until, before_until) = self.until.unwrap_or(nothing);
        let span = |span: Span, until| SplitSpan {
            from: span.from,
            end: span.end,
            until,
        };
        SplitDays {
            step: match self.step {
                UsageStep::Hour => Step::Hour,
                UsageStep::Day => Step::Day,
                UsageStep::Week => Step::Week,
                UsageStep::Month => Step::Month,
            },
            days: self.zone.days(),
            now: span(self.now, until),
            before: before.then(|| span(self.before, before_until)),
        }
    }

    // The same as instants, cut into days or hours.
    fn logged(&self, before: bool) -> LogSpans {
        let instants = |span: Span| (self.instant(span.from), self.instant(span.end));
        let cuts = |span: Span| {
            let step = match self.step {
                UsageStep::Hour => UsageStep::Hour,
                _ => UsageStep::Day,
            };
            std::iter::successors(Some(span.from), move |s| Some(step.next(*s)))
                .take_while(move |s| *s < span.end)
                .map(|s| self.instant(s))
        };
        let (from, end) = instants(self.now);
        let was = before.then(|| cuts(self.before)).into_iter().flatten();
        LogSpans {
            from,
            end,
            before: before.then(|| instants(self.before)),
            starts: was.chain(cuts(self.now)).collect(),
        }
    }

    // Which of the two periods a moment is of, and whether it isn't over yet there.
    fn place(&self, at: PrimitiveDateTime) -> (bool, bool) {
        let is_now = at >= self.now.from;
        let is_open = self
            .until
            .is_none_or(|(until, before_until)| at >= if is_now { until } else { before_until });
        (is_now, is_open)
    }

    fn before_counted(&self, since: Option<PrimitiveDateTime>) -> UsageBeforeCounted {
        // Between the two stretches there can be days that belong to neither.
        let end = self.until.map_or(self.before.end, |(_, until)| until);
        match since {
            Some(since) if since <= self.before.from => UsageBeforeCounted::Whole,
            Some(since) if since < end => UsageBeforeCounted::Part,
            _ => UsageBeforeCounted::None,
        }
    }
}

struct Group {
    sum: Used,
    // Of the period, beside `sum`.
    cost_usd: Decimal,
    media: MediaSums,
    compared: Used,
    before: Used,
    steps: Vec<Used>,
    steps_before: Vec<Used>,
}

#[derive(Clone, Copy)]
struct Sums<'a> {
    period: &'a Period,
    before: bool,
    costs: bool,
    tool_calls: bool,
    // Whether requests without a price, and media, are known.
    priced: bool,
    media: bool,
    money: &'a Money,
}

impl Sums<'_> {
    fn empty(&self) -> Group {
        Group {
            sum: Used::default(),
            cost_usd: Decimal::ZERO,
            media: MediaSums::default(),
            compared: Used::default(),
            before: Used::default(),
            steps: vec![Used::default(); self.period.steps.len()],
            steps_before: vec![Used::default(); self.period.steps_before.len()],
        }
    }

    fn count(
        &self,
        group: &mut Group,
        at: PrimitiveDateTime,
        (now, open): (bool, bool),
        used: &Used,
    ) {
        let start = self.period.step.start(at);
        let (steps, slots) = if now {
            group.sum.add(used);
            if !open {
                group.compared.add(used);
            }
            (&self.period.steps, &mut group.steps)
        } else {
            if !open {
                group.before.add(used);
            }
            (&self.period.steps_before, &mut group.steps_before)
        };
        // The hour before one that comes twice stands beside both.
        let first = steps.partition_point(|s| *s < start);
        let same = steps
            .iter()
            .skip(first)
            .take_while(|s| **s == start)
            .count();
        for slot in slots.iter_mut().skip(first).take(same) {
            slot.add(used);
        }
    }

    fn sum(&self, used: &Used) -> UsageSplitSum {
        let [
            requests,
            errors,
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_write_tokens,
        ] = used.counts;
        UsageSplitSum {
            requests,
            errors,
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_write_tokens,
            cost: self.costs.then(|| self.money.text(used.cost)),
            tool_calls: self.tool_calls.then_some(used.tool_calls),
        }
    }

    fn series(&self, steps: &[Used]) -> UsageSplitSteps {
        let mut out = UsageSplitSteps {
            cost: self.costs.then(Vec::new),
            tool_calls: self.tool_calls.then(Vec::new),
            ..UsageSplitSteps::default()
        };
        for s in steps.iter().map(|used| self.sum(used)) {
            out.requests.push(s.requests);
            out.errors.push(s.errors);
            out.input_tokens.push(s.input_tokens);
            out.output_tokens.push(s.output_tokens);
            out.cache_read_tokens.push(s.cache_read_tokens);
            out.cache_write_tokens.push(s.cache_write_tokens);
            if let (Some(all), Some(cost)) = (&mut out.cost, s.cost) {
                all.push(cost);
            }
            if let (Some(all), Some(calls)) = (&mut out.tool_calls, s.tool_calls) {
                all.push(calls);
            }
        }
        out
    }

    fn view(&self, key: Option<String>, name: Option<String>, g: &Group) -> UsageSplitPart {
        let compared = self.period.until.is_some();
        let before = compared && self.before;
        UsageSplitPart {
            key,
            name,
            sum: self.sum(&g.sum),
            compared: compared.then(|| self.sum(&g.compared)),
            before: before.then(|| self.sum(&g.before)),
            change: before.then(|| self.sum(&g.compared.minus(&g.before))),
            cost_usd: self.costs.then(|| g.cost_usd.normalize().to_string()),
            unpriced: self.priced.then(|| count(g.media.unpriced)),
            media: self.media.then(|| UsageMedia::of(&g.media)),
            answer_time: None,
            steps: self.series(&g.steps),
            steps_before: self.before.then(|| self.series(&g.steps_before)),
        }
    }
}

/// What a split can be by: what the daily totals hold, or what only the request log does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplitBy {
    Total(GroupBy),
    Log(TimelineGroup),
}

impl SplitBy {
    fn parse(field: &str, name: &str, org_wide: bool) -> ApiResult<SplitBy> {
        Ok(match name {
            "client" => SplitBy::Log(TimelineGroup::Client),
            "repository" => SplitBy::Log(TimelineGroup::Repository),
            "branch" => SplitBy::Log(TimelineGroup::Branch),
            "alias" => SplitBy::Log(TimelineGroup::Alias),
            "error_kind" => SplitBy::Log(TimelineGroup::ErrorKind),
            name => SplitBy::Total(grouping(field, name, org_wide)?),
        })
    }

    fn is_time(self) -> bool {
        matches!(
            self,
            SplitBy::Total(GroupBy::Day | GroupBy::Week | GroupBy::Month)
        )
    }

    fn total(self) -> Option<GroupBy> {
        match self {
            SplitBy::Total(by) => Some(by),
            SplitBy::Log(_) => None,
        }
    }

    // `None` for a time, which nothing is split by.
    fn log(self) -> Option<TimelineGroup> {
        Some(match self {
            SplitBy::Log(by) => by,
            SplitBy::Total(by) => match by {
                GroupBy::Project => TimelineGroup::Project,
                GroupBy::Model => TimelineGroup::Model,
                GroupBy::Provider => TimelineGroup::Provider,
                GroupBy::Key => TimelineGroup::Key,
                GroupBy::Member => TimelineGroup::Member,
                GroupBy::Route => TimelineGroup::Route,
                GroupBy::BilledTo => TimelineGroup::BilledTo,
                GroupBy::Source => TimelineGroup::Source,
                GroupBy::Day | GroupBy::Week | GroupBy::Month => return None,
            },
        })
    }
}

/// Which groups are listed, and which parts of each.
#[derive(Clone, Debug)]
pub(crate) struct SplitInto {
    pub by: SplitBy,
    pub top: u32,
    /// The stored key of a group that is listed however small it is.
    pub also: Option<String>,
    pub then: Option<SplitBy>,
    pub then_top: u32,
    pub top_by: TopBy,
}

impl SplitInto {
    // `None` when only the request log can tell.
    fn totals(&self) -> Option<Split> {
        let then = match self.then {
            Some(then) => Some(then.total()?),
            None => None,
        };
        Some(Split {
            by: self.by.total()?,
            top: self.top,
            also: self.also.clone(),
            then,
            then_top: self.then_top,
            top_by: self.top_by,
        })
    }

    fn logged(&self) -> Option<LogSplit> {
        let then = match self.then {
            Some(then) => Some(then.log()?),
            None => None,
        };
        Some(LogSplit {
            by: self.by.log()?,
            top: self.top,
            also: self.also.clone(),
            then,
            then_top: self.then_top,
            top_by: self.top_by,
        })
    }
}

fn split_of(q: &UsageSplitQuery, scope: Scope) -> ApiResult<SplitInto> {
    let by = SplitBy::parse("by", q.by.as_deref().unwrap_or_default(), scope.org_wide)?;
    if by.is_time() {
        return Err(ApiError::invalid(
            "by",
            "`by` splits by something other than time, such as `model`; `step` sets the time.",
        ));
    }
    let then = q
        .then
        .as_deref()
        .map(|then| SplitBy::parse("then", then, scope.org_wide))
        .transpose()?;
    if then.is_some_and(|t| t == by || t.is_time()) {
        return Err(ApiError::invalid(
            "then",
            "`then` splits by something other than `by` and time.",
        ));
    }
    let then_top = q.then_top.unwrap_or(TOP);
    if !(1..=MOST).contains(&then_top) {
        return Err(ApiError::invalid("then_top", "`then_top` is out of range."));
    }
    let top = q.top.unwrap_or(TOP);
    if !(1..=MOST).contains(&top) {
        return Err(ApiError::invalid("top", "`top` is out of range."));
    }
    let top_by = match q.top_by.as_deref().unwrap_or("requests") {
        "requests" => TopBy::Requests,
        "tokens" => TopBy::Tokens,
        "errors" => TopBy::Errors,
        "cost" => TopBy::Cost,
        _ => {
            return Err(ApiError::invalid(
                "top_by",
                "Use `requests`, `tokens`, `errors` or `cost`.",
            ));
        }
    };
    let also = q.also.as_deref().map(|key| match by.total() {
        Some(by) => stored_key(ids_of(by), key),
        None => key.to_owned(),
    });
    Ok(SplitInto {
        by,
        top,
        also,
        then,
        then_top,
        top_by,
    })
}

fn size(used: &Used, by: TopBy) -> Decimal {
    let [requests, errors, tokens @ ..] = used.counts;
    match by {
        TopBy::Requests => requests.into(),
        TopBy::Errors => errors.into(),
        TopBy::Tokens => tokens.iter().copied().map(Decimal::from).sum(),
        TopBy::Cost => used.cost,
    }
}

// Since when there is anything counted that a step can hold.
async fn counted_since(
    state: &AppState,
    of: &UsageOf,
    period: &Period,
    of_hours: bool,
    now: OffsetDateTime,
) -> Result<Option<PrimitiveDateTime>, StoreError> {
    let days = period.zone.days();
    let Some(first) = first_day(&state.pg, of.org, of.project, days).await? else {
        return Ok(None);
    };
    if !of_hours {
        return Ok(Some(period.begin(first)));
    }
    let kept = quarters_since(&state.pg).await?.max(now - QUARTERS_KEPT);
    Ok(Some(period.begin(first).max(in_utc(kept))))
}

// The first day the request log holds whole; `None` while it is off.
async fn logged_since(
    state: &AppState,
    org: Uuid,
    period: &Period,
    now: OffsetDateTime,
) -> Result<Option<PrimitiveDateTime>, StoreError> {
    if state.clickhouse.is_none() {
        return Ok(None);
    }
    let kept = kaeso_store::pg::orgs::get(&state.pg, org)
        .await?
        .map(|o| i64::from(o.metadata_retention_days));
    let today = period.zone.zone.date(now);
    Ok(kept.map(|kept| period.begin(today.saturating_sub(days(kept - 1)))))
}

type OfTotals = (
    Vec<SplitPart>,
    Vec<(Date, store::ToolUsageGroup)>,
    Vec<SplitMedia>,
);

async fn of_totals(
    state: &AppState,
    of: &UsageOf,
    read: SplitDays,
    split: &Split,
    tool_calls: bool,
    filter: &store::Filter,
    money: &Money,
) -> Result<OfTotals, StoreError> {
    // An hour of the first day can be one of the day before in UTC.
    let first = read.first().date();
    // The last day that is read. By hour the end is an instant in it; otherwise it is the midnight
    // after it.
    let end = read.now.end.date();
    let last = if read.step == Step::Hour {
        end
    } else {
        end.saturating_sub(days(1))
    };
    let rates: Option<Vec<(Date, Decimal)>> = (!money.is_usd()).then(|| {
        std::iter::successors(Some(first), |d| d.next_day())
            .take_while(|d| *d <= last)
            .map(|d| (d, money.on(Decimal::ONE, d).unwrap_or_default()))
            .collect()
    });
    let (pg, org, project) = (&state.pg, of.org, of.project);
    tokio::try_join!(
        store::usage_split(pg, org, project, read, split, rates.as_deref(), filter),
        async {
            if tool_calls {
                store::tool_calls_by_project(pg, org, project, (read.days, first, last)).await
            } else {
                Ok(Vec::new())
            }
        },
        async {
            if read.step == Step::Hour {
                return Ok(Vec::new());
            }
            let days = (read.days, read.now.from.date(), last);
            store::split_media(pg, org, project, days, (split.by, split.then), filter).await
        }
    )
}

async fn of_log(
    state: &AppState,
    of: &UsageOf,
    period: &Period,
    before: bool,
    split: &SplitInto,
    filter: &store::Filter,
    money: &Money,
) -> ApiResult<Vec<SplitPart>> {
    let ch = log_store(state)?;
    let split = split
        .logged()
        .ok_or_else(|| ApiError::internal("a split by time"))?;
    let spans = period.logged(before);
    let steps = log::split(ch, of.org, of.project, &spans, split, filter)
        .await
        .map_err(logs_unavailable)?;
    let zone = &period.zone.zone;
    let parts = steps
        .into_iter()
        .map(|step| {
            let day = zone.date(step.start);
            let at = match period.step {
                UsageStep::Hour => in_utc(step.start),
                _ => midnight(day),
            };
            let (now, open) = period.place(at);
            SplitPart {
                at,
                now,
                open,
                cost: money.on(step.part.cost, day).unwrap_or_default(),
                ..step.part
            }
        })
        .collect();
    Ok(parts)
}

// Without an answer of the log the figures still show, only without their times.
async fn answer_times(
    state: &AppState,
    of: &UsageOf,
    period: &Period,
    split: &SplitInto,
    listed: &[(String, Vec<String>)],
    filter: &store::Filter,
) -> HashMap<TimesOf, UsageSplitTimes> {
    let (Some(ch), Some(split)) = (state.clickhouse.as_ref(), split.logged()) else {
        return HashMap::new();
    };
    let whole = (
        period.instant(period.now.from),
        period.instant(period.now.end),
    );
    let read = log::split_times(ch, of.org, of.project, whole, split, listed, filter);
    let found = match tokio::time::timeout(TIMES_DEADLINE, read).await {
        Ok(Ok(found)) => found,
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "the request log can't say how long answers took");
            return HashMap::new();
        }
        Err(_) => {
            tracing::warn!("the request log was too slow to say how long answers took");
            return HashMap::new();
        }
    };
    let whole = |ms: f64| ms.round().max(0.0) as u64;
    found
        .into_iter()
        .filter(|(_, t)| t.requests > 0)
        .map(|(of, t)| {
            let times = UsageSplitTimes {
                requests: t.requests,
                median_ms: whole(t.median_ms),
                p95_ms: whole(t.p95_ms),
            };
            (of, times)
        })
        .collect()
}

/// What to split: the days from `from` to `to` in steps of `step`, and into which groups.
pub(crate) struct SplitAsk<'a> {
    pub days: (Date, Date),
    pub step: UsageStep,
    /// Whose days, weeks, months and hours.
    pub zone: Counted,
    pub split: SplitInto,
    /// Whether each group and part says how long its answers took.
    pub times: bool,
    pub filter: &'a store::Filter,
}

/// The usage of an org or one of its projects split into its largest groups, beside the period
/// before. Without the right to costs every cost is left out, and no order gives them away.
pub(crate) async fn split(
    state: &AppState,
    of: UsageOf,
    ask: SplitAsk<'_>,
    money: &Money,
    now: OffsetDateTime,
) -> ApiResult<UsageSplit> {
    let SplitAsk {
        days,
        step,
        zone,
        mut split,
        times,
        filter,
    } = ask;
    // Which groups are listed would tell what costs the most.
    if split.top_by == TopBy::Cost && !of.costs {
        return Err(ApiError::invalid(
            "top_by",
            "`top_by=cost` needs the right to see costs.",
        ));
    }
    let period = Period::new(days, step, zone, now)?;
    period.fit(&mut split);
    let totals = split.totals();
    if totals.is_none() && (period.to - period.from).whole_days() >= MOST_LOG_DAYS {
        return Err(ApiError::invalid(
            "from",
            "From the request log, a split covers at most 90 days.",
        ));
    }
    let hourly = period.step == UsageStep::Hour;
    let is_daily_only = |by| matches!(by, GroupBy::Route | GroupBy::BilledTo);
    if hourly
        && totals.as_ref().is_some_and(|s| {
            is_daily_only(s.by)
                || s.then.is_some_and(is_daily_only)
                || filter.route.is_some()
                || filter.billed_to.is_some()
        })
    {
        return Err(ApiError::invalid(
            "step",
            "Hours don't tell `route` and `billed_to` apart; use `day`.",
        ));
    }
    let unavailable = |e| ApiError::unavailable(USAGE_UNAVAILABLE, e);
    let logged_since = if totals.is_none() || times {
        logged_since(state, of.org, &period, now)
            .await
            .map_err(unavailable)?
    } else {
        None
    };
    let mut since = counted_since(state, &of, &period, hourly && totals.is_some(), now)
        .await
        .map_err(unavailable)?;
    if totals.is_none() {
        since = since.zip(logged_since).map(|(a, b)| a.max(b));
    }
    let before_counted = period.before_counted(since);
    let before = before_counted != UsageBeforeCounted::None;
    let tool_calls =
        split.by == SplitBy::Total(GroupBy::Project) && !filter.narrows_requests() && !hourly;
    let tool_calls = tool_calls && totals.is_some();
    let (read, calls, media) = match &totals {
        Some(totals) => {
            let read = period.read(before);
            of_totals(state, &of, read, totals, tool_calls, filter, money)
                .await
                .map_err(unavailable)?
        }
        None => {
            let parts = of_log(state, &of, &period, before, &split, filter, money).await?;
            (parts, Vec::new(), Vec::new())
        }
    };

    let sums = Sums {
        period: &period,
        before,
        costs: of.costs,
        tool_calls,
        priced: !hourly || totals.is_none(),
        media: !hourly && totals.is_some(),
        money,
    };
    let mut total = sums.empty();
    let mut other = sums.empty();
    let mut others = false;
    let mut groups: BTreeMap<String, Node> = BTreeMap::new();
    let mut groups_total = 0;
    for d in read {
        groups_total = u64::try_from(d.groups).unwrap_or_default();
        let used = used_of(&d);
        let when = (d.now, d.open);
        let beside = |group: &mut Group| {
            if d.now {
                group.cost_usd += d.cost_usd;
                group.media.unpriced = group.media.unpriced.saturating_add(d.unpriced);
            }
        };
        beside(&mut total);
        sums.count(&mut total, d.at, when, &used);
        let Some(key) = d.split else {
            others = true;
            sums.count(&mut other, d.at, when, &used);
            beside(&mut other);
            continue;
        };
        let node = groups.entry(key).or_insert_with(|| Node::new(&sums));
        sums.count(&mut node.whole, d.at, when, &used);
        beside(&mut node.whole);
        node.total = d
            .parts
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or_default();
        let part = match d.part {
            Some(part) => node.parts.entry(part).or_insert_with(|| sums.empty()),
            None => node.other.get_or_insert_with(|| sums.empty()),
        };
        sums.count(part, d.at, when, &used);
        beside(part);
    }
    for m in media {
        total.media.add(&m.media);
        let Some(node) = groups.get_mut(&m.split) else {
            other.media.add(&m.media);
            continue;
        };
        node.whole.media.add(&m.media);
        if let Some(part) = node.parts.get_mut(&m.part).or(node.other.as_mut()) {
            part.media.add(&m.media);
        }
    }
    // A project that only called tools has no usage to be ranked by, but a row where there is room.
    let every_one_is_listed = !others;
    let mut only_tools = BTreeSet::new();
    for (day, calls) in calls {
        if day > period.before_to && day < period.from {
            continue;
        }
        let at = midnight(day);
        let when = period.place(at);
        let used = Used {
            tool_calls: calls.calls,
            ..Used::default()
        };
        sums.count(&mut total, at, when, &used);
        let has_room = groups.len() < usize::try_from(split.top).unwrap_or_default();
        if every_one_is_listed && !groups.contains_key(&calls.key) {
            only_tools.insert(calls.key.clone());
            if has_room {
                groups.insert(calls.key.clone(), Node::new(&sums));
            }
        }
        if let Some(node) = groups.get_mut(&calls.key) {
            sums.count(&mut node.whole, at, when, &used);
        } else {
            others = true;
            sums.count(&mut other, at, when, &used);
        }
    }

    groups_total += u64::try_from(only_tools.len()).unwrap_or_default();

    let listed: Vec<(String, Vec<String>)> = groups
        .iter()
        .map(|(key, node)| (key.clone(), node.parts.keys().cloned().collect()))
        .collect();
    let is_logged = (period.to - period.from).whole_days() < MOST_LOG_DAYS
        && logged_since.is_some_and(|s| s <= period.now.from);
    let times = if times && is_logged {
        answer_times(state, &of, &period, &split, &listed, filter).await
    } else {
        HashMap::new()
    };
    let timed = |mut part: UsageSplitPart, of: TimesOf| {
        part.answer_time = times.get(&of).copied();
        part
    };

    let loaded = state.kpmr.current();
    let part = |sums: &Sums<'_>, by: SplitBy, key: &str, group: &Group| {
        let name = (by == SplitBy::Total(GroupBy::Model))
            .then(|| key.split_once('/'))
            .flatten()
            .and_then(|(provider, model)| loaded.snapshot.display_name(provider, model));
        let key = by.total().map_or_else(
            || key.to_owned(),
            |by| public_key(ids_of(by), key.to_owned()),
        );
        sums.view(Some(key), name, group)
    };
    let inner = Sums {
        tool_calls: false,
        ..sums
    };
    let listed = by_size(groups, |n| &n.whole, split.top_by)
        .into_iter()
        .map(|(key, node)| UsageSplitGroup {
            whole: timed(
                part(&sums, split.by, &key, &node.whole),
                TimesOf::Group(Some(key.clone())),
            ),
            groups: split.then.map(|then| {
                by_size(node.parts, |g| g, split.top_by)
                    .iter()
                    .map(|(name, g)| {
                        let of = TimesOf::Part(key.clone(), Some(name.clone()));
                        timed(part(&inner, then, name, g), of)
                    })
                    .collect()
            }),
            other: node
                .other
                .filter(|_| split.then.is_some())
                .map(|g| timed(inner.view(None, None, &g), TimesOf::Part(key.clone(), None))),
            groups_total: split.then.map(|_| node.total),
        })
        .collect();
    let text = |steps: &[PrimitiveDateTime]| steps.iter().map(|s| period.label(s)).collect();
    Ok(UsageSplit {
        step: period.step,
        time_zone: period.zone.zone.name().to_owned(),
        time_zone_since: period.zone.whole_since.map(|d| d.to_string()),
        time_zone_before: period.zone.before.clone(),
        from: period.from.to_string(),
        to: period.to.to_string(),
        before_from: period.before_from.to_string(),
        before_to: period.before_to.to_string(),
        before_counted,
        counted_since: since.map(|s| period.instant(s)),
        compared_until: period.until.map(|(until, _)| period.instant(until)),
        currency: money.code.clone(),
        steps: text(&period.steps),
        steps_before: text(&period.steps_before),
        first_partial: period.step.start(period.now.from) < period.now.from,
        last_partial: period.step != UsageStep::Hour
            && period
                .steps
                .last()
                .is_some_and(|s| period.step.next(*s) > period.now.end),
        total: timed(sums.view(None, None, &total), TimesOf::All),
        groups: listed,
        other: others.then(|| timed(sums.view(None, None, &other), TimesOf::Group(None))),
        groups_total,
    })
}

async fn usage_split(
    state: &AppState,
    ctx: &Ctx,
    scope: Scope,
    q: &UsageSplitQuery,
    f: &UsageFilter,
) -> ApiResult<Json<UsageSplit>> {
    let zone = asked_days(state, q.time_zone.as_deref()).await?;
    let today = zone.zone.date(ctx.now);
    let to = parse_day("to", q.to.as_deref(), today)?.min(today);
    let from = parse_day("from", q.from.as_deref(), to.saturating_sub(days(29)))?;
    let step = match q.step.as_deref().unwrap_or("day") {
        "hour" => UsageStep::Hour,
        "day" => UsageStep::Day,
        "week" => UsageStep::Week,
        "month" => UsageStep::Month,
        _ => {
            return Err(ApiError::invalid(
                "step",
                "Use `hour`, `day`, `week` or `month`.",
            ));
        }
    };
    let filter = f.parse()?;
    let ask = SplitAsk {
        days: (from, to),
        step,
        zone,
        split: split_of(q, scope)?,
        times: q.times.unwrap_or_default(),
        filter: &filter,
    };
    let of = UsageOf {
        org: scope.org,
        project: scope.project,
        costs: scope.costs,
    };
    let money = Money::of(state, &ctx.org()?.org.currency);
    split(state, of, ask, &money, ctx.now).await.map(Json)
}

// A group with its parts by the second grouping.
struct Node {
    whole: Group,
    parts: BTreeMap<String, Group>,
    other: Option<Group>,
    total: u64,
}

impl Node {
    fn new(sums: &Sums<'_>) -> Node {
        Node {
            whole: sums.empty(),
            parts: BTreeMap::new(),
            other: None,
            total: 0,
        }
    }
}

fn by_size<T>(
    groups: BTreeMap<String, T>,
    of: impl Fn(&T) -> &Group,
    top_by: TopBy,
) -> Vec<(String, T)> {
    let mut groups: Vec<(String, T)> = groups.into_iter().collect();
    groups.sort_by_key(|(_, g)| std::cmp::Reverse(size(&of(g).sum, top_by)));
    groups
}

fn used_of(d: &SplitPart) -> Used {
    Used {
        counts: [
            d.requests,
            d.errors,
            d.input_tokens,
            d.output_tokens,
            d.cache_read_tokens,
            d.cache_write_tokens,
        ],
        cost: d.cost,
        tool_calls: 0,
    }
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/usage/split",
    summary = "The org's usage split into its largest groups, beside the period before.",
    description = "What each project, model, key or other group used in every step of a\n\
    period and of the one before it, and by how much that changed: the changes of the listed\n\
    groups and of `other` add up to the change of `total`. What isn't over\n\
    yet, today or by hour this hour, is left out of the changes. Takes the filters of `usage`. Costs are `null` without `costs.org.view`.",
    tag = "orgs",
    params(("org" = OrgId, Path), UsageSplitQuery, UsageFilter, ProjectFilter),
    responses((status = 200, body = UsageSplit))
)]
pub async fn org(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
    Query(q): Query<UsageSplitQuery>,
    Query(f): Query<UsageFilter>,
    Query(p): Query<ProjectFilter>,
) -> ApiResult<Json<UsageSplit>> {
    let scope = org_scope(&ctx)?.narrowed(&p);
    usage_split(&state, &ctx, scope, &q, &f).await
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/usage/split",
    summary = "The project's usage split into its largest groups, beside the period before.",
    description = "What each model, key, member or other group used in every step of a\n\
    period and of the one before it, and by how much that changed: the changes of the listed\n\
    groups and of `other` add up to the change of `total`. What isn't over\n\
    yet, today or by hour this hour, is left out of the changes. Takes the filters of `usage`. Costs are `null` without `costs.view`.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), UsageSplitQuery, UsageFilter),
    responses((status = 200, body = UsageSplit))
)]
pub async fn project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(q): Query<UsageSplitQuery>,
    Query(f): Query<UsageFilter>,
) -> ApiResult<Json<UsageSplit>> {
    usage_split(&state, &ctx, project_scope(&ctx)?, &q, &f).await
}

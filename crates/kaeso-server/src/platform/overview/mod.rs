pub mod glance;
mod needs;

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use kaeso_core::calendar::{Day, QUARTERS, Zone};
use kaeso_core::id::{LimitId, OrgId, ProjectId};
use kaeso_core::limits::{Kind, Limit, Period, Subject};
use kaeso_core::rights::{OrgRight, ProjectRight};
use kaeso_core::usual::{self, Basis, median};
use kaeso_store::StoreError;
use kaeso_store::clickhouse::logs as log;
use kaeso_store::pg::overview::{self as store, DayUsed, Part, PastSpan, TodayUsed, Used};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use time::{Date, Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use self::needs::OverviewNeeds;
use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::projects::limits::{amount_text, figure, instance_zone};
use super::usage::USAGE_UNAVAILABLE;
use crate::platform::params::Path;
use crate::services::exchange_rates::{self, Money};
use crate::services::limits as engine;
use crate::state::AppState;

const QUARTER: i64 = 15 * 60;
const MOST_ROWS: usize = 30;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "How an organization or a project is doing right now. A part the caller has no\n\
    right to see is `null`."
)]
pub struct Overview {
    #[doc = "When it was read."]
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    #[doc = "The instance's time zone, which `today` is a day of."]
    #[schema(example = "Europe/Berlin")]
    pub time_zone: String,
    #[doc = "The organization's currency, which every cost is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "Today against a usual day; `null` without the right to see usage."]
    pub today: Option<OverviewToday>,
    #[doc = "This month; `null` without the right to see usage."]
    pub month: Option<OverviewMonth>,
    #[doc = "What waits for somebody, as far as the caller may see it."]
    pub needs: OverviewNeeds,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
#[schema(description = "What a stretch of time used.")]
pub struct OverviewUsed {
    #[doc = "Model requests, refusals included."]
    pub requests: u64,
    #[doc = "Of those, the ones answered with a status of 400 or above."]
    pub errors: u64,
    #[doc = "Tokens of every kind, the cache's included."]
    pub tokens: u64,
    #[doc = "Cost in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<String>, example = "2.74")]
    pub cost: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
#[schema(description = "What each hour of today used, from its first to the one that runs now.")]
pub struct OverviewHours {
    #[doc = "Model requests of each hour."]
    pub requests: Vec<u64>,
    #[doc = "Failed requests of each hour."]
    pub errors: Vec<u64>,
    #[doc = "Tokens of each hour."]
    pub tokens: Vec<u64>,
    #[doc = "Cost of each hour in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<Vec<String>>)]
    pub cost: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Today, a day of `time_zone`, up to now.")]
pub struct OverviewToday {
    #[doc = "The day (`YYYY-MM-DD`)."]
    #[schema(example = "2026-12-28")]
    pub day: String,
    #[doc = "When the day begins."]
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    #[doc = "When it ends: 24 hours later, or 23 or 25 on a day the clocks change."]
    #[serde(with = "time::serde::rfc3339")]
    pub ends_at: OffsetDateTime,
    #[doc = "The day up to now."]
    pub so_far: OverviewUsed,
    #[doc = "Each quarter of an hour from `starts_at` to the one that runs now, also the ones\n\
        without requests."]
    pub quarters: Vec<OverviewUsed>,
    #[doc = "What the day usually looks like; `null` while there are too few whole days."]
    pub usual: Option<OverviewUsual>,
    #[doc = "For an organization, up to 30 of its projects used today or on a usual day, the one\n\
        with the most requests today first; empty for a project."]
    pub projects: Vec<OverviewProject>,
    #[doc = "How many such projects there are, the ones left out of `projects` included."]
    pub projects_total: u64,
    #[doc = "For a project, up to 30 of the models it used today, the one with the most requests\n\
        first; empty for an organization."]
    pub models: Vec<OverviewModel>,
    #[doc = "How many models it used today, the ones left out of `models` included."]
    pub models_total: u64,
    #[doc = "How long answers took in the last hour; `null` without an answered request in it, and\n\
        while the request log is off or can't say."]
    pub answer_time: Option<OverviewAnswerTime>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[schema(description = "How long the requests answered in the last hour took, from start to end.")]
pub struct OverviewAnswerTime {
    #[doc = "How many there were."]
    pub requests: u64,
    #[doc = "The median, in milliseconds."]
    #[schema(example = 1840)]
    pub median_ms: u64,
    #[doc = "The 95th percentile, in milliseconds."]
    #[schema(example = 6200)]
    pub p95_ms: u64,
    #[doc = "The median of the 24 hours before; `null` when nothing was answered in them."]
    #[schema(example = 1650)]
    pub usual_median_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "The days a usual day is made of.")]
pub enum OverviewBasis {
    #[doc = "The same weekday of the last four weeks, or of as many as there are, at least two."]
    Weekday,
    #[doc = "The last seven days."]
    Week,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A usual day: the median of the days in `days`. Medians don't add up, so a sum of\n\
    `quarters` is not `whole_day`."
)]
pub struct OverviewUsual {
    #[doc = "What the days are."]
    pub basis: OverviewBasis,
    #[doc = "The days, the latest first."]
    pub days: Vec<String>,
    #[doc = "What a usual day has used by this time of day, the running quarter of an hour in\n\
        proportion."]
    pub by_now: OverviewUsed,
    #[doc = "What a usual day uses from midnight to midnight."]
    pub whole_day: OverviewUsed,
    #[doc = "What a usual day has at the time of each quarter of an hour of today, from `starts_at`\n\
        to `ends_at`: 96 of them, or 92 or 100 on a day the clocks change; `null` with the basis\n\
        `week`, whose days are too different to draw as one."]
    pub quarters: Option<Vec<OverviewUsed>>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A project's day.")]
pub struct OverviewProject {
    #[doc = "The project."]
    pub project_id: ProjectId,
    #[doc = "The day up to now."]
    pub so_far: OverviewUsed,
    #[doc = "What its usual day has used by this time; `null` while it has too few whole days."]
    pub usual_by_now: Option<OverviewUsed>,
    #[doc = "The day by the hour."]
    pub hours: OverviewHours,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A model's day in a project.")]
pub struct OverviewModel {
    #[doc = "The model, as `usage` grouped by `model` names it."]
    #[schema(example = "anthropic/claude-haiku-5-5")]
    pub key: String,
    #[doc = "Its name in KPMR."]
    #[schema(example = "Claude Haiku 5.5")]
    pub name: Option<String>,
    #[doc = "The day up to now."]
    pub so_far: OverviewUsed,
    #[doc = "The day by the hour."]
    pub hours: OverviewHours,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The requests and the cost of one day.")]
pub struct OverviewDay {
    #[doc = "The day (`YYYY-MM-DD`), of the instance's time zone."]
    #[schema(example = "2026-12-01")]
    pub day: String,
    #[doc = "Its model requests, refusals included."]
    pub requests: u64,
    #[doc = "Its cost in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<String>, example = "5.12")]
    pub cost: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "This calendar month in the instance's time zone, and where it leads.")]
pub struct OverviewMonth {
    #[doc = "Model requests of the month up to now."]
    pub requests: u64,
    #[doc = "The month's requests if every day to come has as many as the last seven whole days had on\n\
        average, or as many of them as there are; `null` before the first whole day."]
    pub projected_requests: Option<u64>,
    #[doc = "The cost of the month up to now, in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<String>, example = "161.86")]
    pub cost: Option<String>,
    #[doc = "The month's cost, projected the same way; `null` also without the right to see costs."]
    #[schema(value_type = Option<String>, example = "181.80")]
    pub projected_cost: Option<String>,
    #[doc = "Each day from the 1st to today, also the ones without requests."]
    pub days: Vec<OverviewDay>,
    #[doc = "The smallest monthly spend budget that counts every request; `null` without one, and\n\
        without the rights to see limits and costs."]
    pub budget: Option<OverviewBudget>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A monthly spend budget.")]
pub struct OverviewBudget {
    #[doc = "The limit."]
    pub limit_id: LimitId,
    #[doc = "The currency of `amount` and `used`: the organization's, or the budget's former one when\n\
        it couldn't be converted as the organization's changed."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "Its amount, in its own `currency`."]
    #[schema(value_type = String, example = "200")]
    pub amount: String,
    #[doc = "Used in its current window, in its own `currency`; `null` when that isn't known."]
    #[schema(value_type = Option<String>, example = "161.86")]
    pub used: Option<String>,
    #[doc = "Whether it refuses requests once it is used up; otherwise it only alerts."]
    pub hard: bool,
    #[doc = "When its window ends."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub resets_at: Option<OffsetDateTime>,
}

/// The past days a usual one is made of, as one gateway read them in one quarter of an hour.
#[derive(Debug, Default)]
pub struct Past {
    all: Option<PastDays>,
    projects: HashMap<Uuid, PastDays>,
}

impl Past {
    /// About how many bytes it takes in memory.
    pub fn weight(&self) -> u32 {
        let days = self
            .all
            .iter()
            .chain(self.projects.values())
            .flat_map(|p| &p.days);
        let bytes: usize = days
            .map(|d| size_of::<PastDay>() + d.quarters.len() * size_of::<Used>())
            .sum();
        u32::try_from(bytes).unwrap_or(u32::MAX)
    }
}

#[derive(Debug)]
struct PastDays {
    basis: Basis,
    days: Vec<PastDay>,
}

#[derive(Debug)]
struct PastDay {
    day: Date,
    before: Used,
    running: Used,
    after: Used,
    // By what the clocks show, 0 to 95, of the organization or project the page is about; a project
    // in a list has none.
    quarters: Vec<Used>,
}

impl PastDay {
    fn new(day: Date) -> PastDay {
        PastDay {
            day,
            before: Used::default(),
            running: Used::default(),
            after: Used::default(),
            quarters: Vec::new(),
        }
    }

    fn part(&mut self, part: Part) -> &mut Used {
        match part {
            Part::Before => &mut self.before,
            Part::Running => &mut self.running,
            Part::After => &mut self.after,
        }
    }
}

// Whose day it is, and what of it the caller may see.
#[derive(Clone, Copy)]
struct Scope {
    org: Uuid,
    project: Option<Uuid>,
    costs: bool,
    limits: bool,
}

/// Where `now` stands in its day of the instance's zone.
struct Place {
    zone: Zone,
    now: OffsetDateTime,
    day: Day,
    // The quarter hour that runs, counted from the day's first.
    running: usize,
    // The same by what the clocks show, 0 to 95, for a usual day, and how much of it is over. An
    // hour that comes twice counts there once: it is over while it runs again.
    clock: usize,
    over: Decimal,
}

impl Place {
    fn new(zone: Zone, now: OffsetDateTime) -> Place {
        let day = zone.day_of(now);
        let seconds = (now - day.start).whole_seconds();
        let running = usize::try_from(seconds / QUARTER)
            .unwrap_or_default()
            .min(day.quarters().saturating_sub(1));
        let clocks = zone.clock(&day);
        let shown = clocks.get(running).copied().unwrap_or_default();
        let clock = clocks.iter().take(running + 1).max().copied();
        let clock = clock.unwrap_or_default();
        let over = if clock > shown {
            Decimal::ONE
        } else {
            Decimal::from(seconds % QUARTER) / Decimal::from(QUARTER)
        };
        Place {
            zone,
            now,
            day,
            running,
            clock,
            over,
        }
    }

    // A past day up to the time it is now.
    fn past(&self, date: Date) -> PastSpan {
        let day = self.zone.day(date);
        let clocks = self.zone.clock(&day);
        let now = clocks.iter().position(|c| *c >= self.clock);
        PastSpan {
            start: day.start,
            end: day.end,
            now: now.map_or(day.end, |i| day.quarter(i)),
        }
    }

    // What the clocks show in each hour of `date`, 0 to 23.
    fn hours(&self, date: Date) -> Vec<usize> {
        let clocks = self.zone.clock(&self.zone.day(date));
        clocks.iter().step_by(4).map(|c| c / 4).collect()
    }
}

async fn read_past(
    pg: &sqlx::PgPool,
    org: Uuid,
    project: Option<Uuid>,
    place: &Place,
) -> Result<Past, StoreError> {
    let today = place.day.date;
    let since = place.zone.date(store::quarters_since(pg).await?);
    // Quarter hours begin within a day too, so that day isn't whole either.
    let firsts: HashMap<Uuid, Date> = store::first_days(pg, org, project)
        .await?
        .into_iter()
        .map(|(id, first)| {
            // A day of UTC reaches into two of the zone; the first request may be in either.
            let last = first.midnight().assume_utc() + Duration::days(1) - Duration::SECOND;
            (id, place.zone.date(last).max(since))
        })
        .collect();
    let mut past = Past::default();
    // Most projects share their days, so each set of days is read once, for all it is for.
    let mut same: HashMap<(Basis, Vec<Date>), Vec<Uuid>> = HashMap::new();
    for (id, first) in &firsts {
        if let Some(days) = usual::days(today, Some(*first)) {
            same.entry(days).or_default().push(*id);
        }
    }
    let whole = usual::days(today, firsts.values().min().copied());
    if let Some(days) = whole.clone()
        && project.is_none()
    {
        same.entry(days).or_default();
    }
    for ((basis, days), ids) in same {
        let of_page = whole.as_ref().is_some_and(|w| *w == (basis, days.clone()));
        let spans: Vec<PastSpan> = days.iter().map(|d| place.past(*d)).collect();
        let clocks: Vec<Vec<usize>> = days
            .iter()
            .map(|d| place.zone.clock(&place.zone.day(*d)))
            .collect();
        let only = (project.is_some() || !of_page).then_some(ids.as_slice());
        let read = store::days_used(pg, org, only, &spans).await?;
        let empty = || PastDays {
            basis,
            days: days.iter().copied().map(PastDay::new).collect(),
        };
        let mut all = empty();
        for day in &mut all.days {
            day.quarters = vec![Used::default(); QUARTERS];
        }
        for id in &ids {
            past.projects.insert(*id, empty());
        }
        for used in read {
            match used {
                DayUsed::Quarter(day, quarter, used) => {
                    let clock = clocks.get(day).and_then(|c| c.get(quarter));
                    if let Some(slot) = all
                        .days
                        .get_mut(day)
                        .and_then(|d| d.quarters.get_mut(*clock?))
                    {
                        slot.add(&used);
                    }
                }
                DayUsed::Project(day, id, part, used) => {
                    if let Some(day) = all.days.get_mut(day) {
                        let sum = day.part(part);
                        sum.add(&used);
                    }
                    if ids.contains(&id)
                        && let Some(day) =
                            past.projects.get_mut(&id).and_then(|p| p.days.get_mut(day))
                    {
                        *day.part(part) = used;
                    }
                }
            }
        }
        if of_page {
            past.all = Some(all);
        }
    }
    Ok(past)
}

async fn past(state: &AppState, scope: Scope, place: &Arc<Place>) -> ApiResult<Arc<Past>> {
    // Whole days that are over don't change, so a quarter of an hour reads them once.
    let key = (
        scope.org,
        scope.project,
        place.day.quarter(place.running),
        place.zone.name().to_owned(),
    );
    let (pg, place) = (state.pg.clone(), place.clone());
    state
        .caches
        .usual_days
        .try_get_with(key, async move {
            read_past(&pg, scope.org, scope.project, &place)
                .await
                .map(Arc::new)
        })
        .await
        .map_err(|e: Arc<StoreError>| ApiError::unavailable(USAGE_UNAVAILABLE, e))
}

// Turns what the store counted into what the caller may see, each cost at the rate of its day.
struct Shown<'a> {
    money: &'a Money,
    costs: bool,
}

impl Shown<'_> {
    fn cost(&self, usd: Decimal, day: Date) -> Decimal {
        self.money.on(usd, day).unwrap_or_default()
    }

    fn used(&self, used: &Used, day: Date) -> OverviewUsed {
        OverviewUsed {
            requests: u64::try_from(used.requests).unwrap_or_default(),
            errors: u64::try_from(used.errors).unwrap_or_default(),
            tokens: u64::try_from(used.tokens).unwrap_or_default(),
            cost: self
                .costs
                .then(|| self.money.text(self.cost(used.cost, day))),
        }
    }

    fn hours(&self, hours: &[Used], day: Date) -> OverviewHours {
        let mut out = OverviewHours {
            cost: self.costs.then(Vec::new),
            ..OverviewHours::default()
        };
        for used in hours.iter().map(|used| self.used(used, day)) {
            out.requests.push(used.requests);
            out.errors.push(used.errors);
            out.tokens.push(used.tokens);
            if let (Some(all), Some(cost)) = (&mut out.cost, used.cost) {
                all.push(cost);
            }
        }
        out
    }

    fn usual(&self, days: &[PastDay], of: impl Fn(&PastDay) -> Figures) -> OverviewUsed {
        let mut each: [Vec<Decimal>; 4] = Default::default();
        for d in days {
            let [requests, errors, tokens, cost] = of(d);
            let figures = [requests, errors, tokens, self.cost(cost, d.day)];
            for (all, figure) in each.iter_mut().zip(figures) {
                all.push(figure);
            }
        }
        let [requests, errors, tokens, costs] = each.map(median);
        let whole = |v: Decimal| v.round().to_u64().unwrap_or_default();
        OverviewUsed {
            requests: whole(requests),
            errors: whole(errors),
            tokens: whole(tokens),
            cost: self.costs.then(|| self.money.text(costs.round_dp(6))),
        }
    }
}

// Requests, errors, tokens and cost; part of a running quarter of an hour isn't a whole number.
type Figures = [Decimal; 4];

fn figures(used: &Used) -> Figures {
    [
        used.requests.into(),
        used.errors.into(),
        used.tokens.into(),
        used.cost,
    ]
}

fn plus(mut a: Figures, b: Figures, share: Decimal) -> Figures {
    for (a, b) in a.iter_mut().zip(b) {
        *a += b * share;
    }
    a
}

fn by_now(day: &PastDay, over: Decimal) -> Figures {
    plus(figures(&day.before), figures(&day.running), over)
}

fn whole_day(day: &PastDay) -> Figures {
    let until_after = by_now(day, Decimal::ONE);
    plus(until_after, figures(&day.after), Decimal::ONE)
}

// The log can be slow or away; nobody waits long for a page's smallest part.
const LOG_DEADLINE: std::time::Duration = std::time::Duration::from_secs(2);

async fn answer_time(
    state: &AppState,
    scope: Scope,
    now: OffsetDateTime,
) -> Option<OverviewAnswerTime> {
    let ch = state.clickhouse.as_ref()?;
    let read = log::answer_times(ch, scope.org, scope.project, now);
    let times = match tokio::time::timeout(LOG_DEADLINE, read).await {
        Ok(Ok(times)) => times,
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "the request log can't say how long answers took");
            return None;
        }
        Err(_) => {
            tracing::warn!("the request log was too slow to say how long answers took");
            return None;
        }
    };
    let whole = |ms: f64| ms.round().to_u64().unwrap_or_default();
    (times.requests > 0).then(|| OverviewAnswerTime {
        requests: times.requests,
        median_ms: whole(times.median_ms),
        p95_ms: whole(times.p95_ms),
        usual_median_ms: (times.before > 0).then(|| whole(times.before_median_ms)),
    })
}

#[derive(Clone, Default)]
struct TodayRow {
    sum: Used,
    hours: Vec<Used>,
}

impl TodayRow {
    fn add(&mut self, hour: usize, running: usize, used: &Used) {
        self.sum.add(used);
        self.hours.resize(running + 1, Used::default());
        // A gateway whose clock is a little ahead writes into the next hour.
        if let Some(slot) = self.hours.get_mut(hour.min(running)) {
            slot.add(used);
        }
    }
}

// What the store has of today and of the days it is compared with.
struct DayRead {
    so_far: Used,
    quarters: Vec<Used>,
    projects: HashMap<Uuid, TodayRow>,
    models: HashMap<String, TodayRow>,
    past: Arc<Past>,
}

async fn read_day(state: &AppState, scope: Scope, place: &Arc<Place>) -> ApiResult<DayRead> {
    let running = place.running;
    let whole = (place.day.start, place.day.end);
    let (read, past) = tokio::try_join!(
        async {
            store::today_used(&state.pg, scope.org, scope.project, whole)
                .await
                .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))
        },
        past(state, scope, place),
    )?;
    let mut day = DayRead {
        so_far: Used::default(),
        quarters: vec![Used::default(); running + 1],
        projects: HashMap::new(),
        models: HashMap::new(),
        past,
    };
    let hour_now = running / 4;
    for used in read {
        match used {
            TodayUsed::Quarter(quarter, used) => {
                day.so_far.add(&used);
                if let Some(slot) = day.quarters.get_mut(quarter.min(running)) {
                    slot.add(&used);
                }
            }
            TodayUsed::Project(id, hour, used) => {
                let row = day.projects.entry(id).or_default();
                row.add(hour, hour_now, &used);
            }
            TodayUsed::Model(key, hour, used) => {
                let row = day.models.entry(key).or_default();
                row.add(hour, hour_now, &used);
            }
        }
    }
    Ok(day)
}

async fn today(
    state: &AppState,
    scope: Scope,
    money: &Money,
    place: &Arc<Place>,
) -> ApiResult<OverviewToday> {
    let (day, over) = (place.day.date, place.over);
    let (read, answer_time) = tokio::try_join!(read_day(state, scope, place), async {
        Ok(answer_time(state, scope, place.now).await)
    })?;
    let DayRead {
        so_far,
        quarters,
        mut projects,
        models,
        past,
    } = read;
    let shown = Shown {
        money,
        costs: scope.costs,
    };
    let hour_now = place.running / 4;
    let usual = past.all.as_ref().map(|p| OverviewUsual {
        basis: match p.basis {
            Basis::Weekday => OverviewBasis::Weekday,
            Basis::Week => OverviewBasis::Week,
        },
        days: p.days.iter().map(|d| d.day.to_string()).collect(),
        by_now: shown.usual(&p.days, |d| by_now(d, over)),
        whole_day: shown.usual(&p.days, whole_day),
        quarters: (p.basis == Basis::Weekday).then(|| {
            let clocks = place.zone.clock(&place.day);
            clocks
                .into_iter()
                .map(|c| {
                    shown.usual(&p.days, |d| {
                        d.quarters.get(c).map(figures).unwrap_or_default()
                    })
                })
                .collect()
        }),
    });
    let quarters = quarters.iter().map(|u| shown.used(u, day)).collect();
    let (projects, projects_total) = if scope.project.is_some() {
        (Vec::new(), 0)
    } else {
        for id in past.projects.keys() {
            projects
                .entry(*id)
                .or_default()
                .add(0, hour_now, &Used::default());
        }
        of_projects(&shown, day, over, projects, &past)
    };
    let (models, models_total) = of_models(state, &shown, day, models);
    Ok(OverviewToday {
        day: day.to_string(),
        starts_at: place.day.start,
        ends_at: place.day.end,
        so_far: shown.used(&so_far, day),
        quarters,
        usual,
        projects,
        projects_total,
        models,
        models_total,
        answer_time,
    })
}

fn of_projects(
    shown: &Shown<'_>,
    day: Date,
    over: Decimal,
    today: HashMap<Uuid, TodayRow>,
    past: &Past,
) -> (Vec<OverviewProject>, u64) {
    let mut rows: Vec<OverviewProject> = today
        .into_iter()
        .map(|(id, row)| OverviewProject {
            project_id: ProjectId::from_uuid(id),
            so_far: shown.used(&row.sum, day),
            usual_by_now: past
                .projects
                .get(&id)
                .map(|p| shown.usual(&p.days, |d| by_now(d, over))),
            hours: shown.hours(&row.hours, day),
        })
        .collect();
    let usually = |r: &OverviewProject| r.usual_by_now.as_ref().map_or(0, |u| u.requests);
    rows.retain(|r| r.so_far.requests > 0 || usually(r) > 0);
    rows.sort_by(|a, b| {
        (b.so_far.requests, usually(b))
            .cmp(&(a.so_far.requests, usually(a)))
            .then_with(|| a.project_id.uuid().cmp(&b.project_id.uuid()))
    });
    let total = u64::try_from(rows.len()).unwrap_or_default();
    rows.truncate(MOST_ROWS);
    (rows, total)
}

fn of_models(
    state: &AppState,
    shown: &Shown<'_>,
    day: Date,
    today: HashMap<String, TodayRow>,
) -> (Vec<OverviewModel>, u64) {
    let mut rows: Vec<(String, TodayRow)> = today.into_iter().collect();
    rows.sort_by(|(a, x), (b, y)| y.sum.requests.cmp(&x.sum.requests).then_with(|| a.cmp(b)));
    let total = u64::try_from(rows.len()).unwrap_or_default();
    rows.truncate(MOST_ROWS);
    let loaded = state.kpmr.current();
    let rows = rows
        .into_iter()
        .map(|(key, row)| OverviewModel {
            name: key
                .split_once('/')
                .and_then(|(provider, model)| loaded.snapshot.display_name(provider, model)),
            so_far: shown.used(&row.sum, day),
            hours: shown.hours(&row.hours, day),
            key,
        })
        .collect();
    (rows, total)
}

async fn month(
    state: &AppState,
    scope: Scope,
    money: &Money,
    now: OffsetDateTime,
) -> ApiResult<OverviewMonth> {
    // Its days are counted ones, which follow a change of the zone some minutes later.
    let counted = kaeso_store::pg::zone_days::counted(&state.pg)
        .await
        .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))?;
    let day = counted.zone.date(now);
    let first = day.replace_day(1).unwrap_or(day);
    let week = day.saturating_sub(Duration::days(7));
    let (read, first_used) = tokio::try_join!(
        store::days_from(&state.pg, scope.org, scope.project, first.min(week)),
        store::first_day(&state.pg, scope.org, scope.project, counted.days())
    )
    .map_err(|e| ApiError::unavailable(USAGE_UNAVAILABLE, e))?;
    let sums: HashMap<Date, [Decimal; 2]> = read
        .into_iter()
        .map(|d| {
            let cost = money.on(d.cost, d.day).unwrap_or_default();
            (d.day, [d.requests.into(), cost])
        })
        .collect();
    let of = |d: Date| sums.get(&d).copied().unwrap_or_default();
    let from_to = |from: Date, end: Date| {
        std::iter::successors(Some(from), |d| d.next_day()).take_while(move |d| *d < end)
    };
    let add = |[a, b]: [Decimal; 2], [c, d]: [Decimal; 2]| [a + c, b + d];
    let over = from_to(first, day).map(of).fold(Default::default(), add);
    let today = of(day);
    // The first day began somewhere in its middle.
    let whole_days = first_used
        .map_or(0, |f| (day - f).whole_days() - 1)
        .clamp(0, 7);
    let lately = from_to(day.saturating_sub(Duration::days(whole_days)), day)
        .map(of)
        .fold(Default::default(), add);
    let to_come = day.month().length(day.year()).saturating_sub(day.day());
    let projected = |of: fn([Decimal; 2]) -> Decimal| {
        let each = of(lately).checked_div(Decimal::from(whole_days))?;
        // Today isn't over, but what it has used already it won't lose again.
        Some(of(over) + of(today).max(each) + each * Decimal::from(to_come))
    };
    let [requests, cost] = add(over, today);
    let whole = |v: Decimal| v.round().to_u64().unwrap_or_default();
    let shown = |v: Decimal| scope.costs.then(|| money.text(v));
    let budget = if scope.limits && scope.costs {
        budget(state, scope, now).await?
    } else {
        None
    };
    Ok(OverviewMonth {
        requests: whole(requests),
        projected_requests: projected(|[requests, _]| requests).map(whole),
        cost: shown(cost),
        projected_cost: projected(|[_, cost]| cost).and_then(|v| shown(v.round_dp(6))),
        days: from_to(first, day)
            .chain([day])
            .map(|d| {
                let [requests, cost] = of(d);
                OverviewDay {
                    day: d.to_string(),
                    requests: whole(requests),
                    cost: shown(cost),
                }
            })
            .collect(),
        budget,
    })
}

async fn budget(
    state: &AppState,
    scope: Scope,
    now: OffsetDateTime,
) -> ApiResult<Option<OverviewBudget>> {
    let limits = match scope.project {
        Some(project) => engine::project_limits(state, project).await?,
        None => engine::org_limits(state, scope.org).await?,
    };
    let whole = |l: &&Limit| {
        matches!(l.subject, Subject::Org(_) | Subject::Project(_))
            && l.kind == Kind::SpendBudget
            && l.period == Period::Month
            && l.rolling.is_none()
            && l.scope.is_every()
            && l.projects.is_empty()
    };
    let book = exchange_rates::book(state);
    let smallest = limits.iter().filter(whole).min_by_key(|l| l.units(&book));
    let Some(l) = smallest else {
        return Ok(None);
    };
    let money = Money::of(state, l.currency());
    let used = engine::current(state, scope.project.unwrap_or_default(), l, now).await;
    Ok(Some(OverviewBudget {
        limit_id: LimitId::from_uuid(l.id),
        currency: l.currency().to_owned(),
        amount: amount_text(l),
        used: used.map(|u| figure(&money, l, u)),
        hard: l.hard,
        resets_at: l.resets_at(now),
    }))
}

async fn place(state: &AppState, now: OffsetDateTime) -> ApiResult<Arc<Place>> {
    let zone = Zone::new(&instance_zone(state).await?);
    Ok(Arc::new(Place::new(zone, now)))
}

async fn overview(
    state: &AppState,
    ctx: &Ctx,
    scope: Scope,
    usage: bool,
) -> ApiResult<Json<Overview>> {
    let money = Money::of(state, &ctx.org()?.org.currency);
    let now = ctx.now;
    let place = place(state, now).await?;
    let (today, month, needs) = tokio::try_join!(
        async {
            if usage {
                today(state, scope, &money, &place).await.map(Some)
            } else {
                Ok(None)
            }
        },
        async {
            if usage {
                month(state, scope, &money, now).await.map(Some)
            } else {
                Ok(None)
            }
        },
        needs::needs(state, ctx, scope, &place)
    )?;
    Ok(Json(Overview {
        at: now,
        time_zone: place.zone.name().to_owned(),
        currency: money.code.clone(),
        today,
        month,
        needs,
    }))
}

// What the caller may see of the organization as a whole, and whether its usage is part of it.
fn of_org(ctx: &Ctx) -> ApiResult<(Scope, bool)> {
    let of = ctx.org()?;
    let scope = Scope {
        org: of.org.id,
        project: None,
        costs: of.rights.contains(OrgRight::CostsOrgView),
        limits: of.rights.contains(OrgRight::OrgLimitsView),
    };
    Ok((scope, of.rights.contains(OrgRight::UsageOrgView)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/overview",
    summary = "How the organization is doing right now: today against a usual day, the month's cost and what needs somebody.",
    description = "Everything the console's Overview needs in one answer. `today` and\n\
    `month` need `usage.org.view`, every cost needs `costs.org.view`, and the month's `budget`\n\
    also `org.limits.view`; a part the caller has no right to see is `null`. `needs`\n\
    lists what waits for somebody, as far as the caller may see it. `today` and the days\n\
    of `month` are those of the instance's time zone. For other periods and groupings use\n\
    `usage`.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = Overview))
)]
pub async fn org(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
) -> ApiResult<Json<Overview>> {
    let (scope, usage) = of_org(&ctx)?;
    overview(&state, &ctx, scope, usage).await
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/overview",
    summary = "How the project is doing right now: today against a usual day, the month's cost and what needs somebody.",
    description = "Everything the console's Overview needs in one answer. `today` and\n\
    `month` need `usage.view`, every cost needs `costs.view`, and the month's `budget` also\n\
    `limits.view`; a part the caller has no right to see is `null`. `needs`\n\
    lists what waits for somebody, as far as the caller may see it. `today` and the days\n\
    of `month` are those of the instance's time zone. For other periods and groupings use\n\
    `usage`.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = Overview))
)]
pub async fn project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<Overview>> {
    let of = ctx.project()?;
    let scope = Scope {
        org: of.project.org_id,
        project: Some(of.project.id),
        costs: of.rights.contains(ProjectRight::CostsView),
        limits: of.rights.contains(ProjectRight::LimitsView),
    };
    let usage = of.rights.contains(ProjectRight::UsageView);
    overview(&state, &ctx, scope, usage).await
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn at(zone: &str, now: OffsetDateTime) -> Place {
        Place::new(Zone::new(zone), now)
    }

    #[test]
    fn twenty_past_two_is_a_third_into_the_quarter_from_a_quarter_past() {
        let place = at("UTC", datetime!(2026-12-28 14:20 UTC));
        assert_eq!(place.day.start, datetime!(2026-12-28 00:00 UTC));
        assert_eq!((place.running, place.clock), (57, 57));
        assert_eq!(place.over.round_dp(3), Decimal::new(333, 3));
    }

    #[test]
    fn half_past_midnight_is_a_new_day_in_winter_and_in_summer() {
        for now in [
            datetime!(2026-01-14 23:35 UTC),
            datetime!(2026-07-14 22:35 UTC),
        ] {
            let place = at("Europe/Berlin", now);
            assert_eq!((place.day.date.day(), place.running), (15, 2), "{now}");
        }
    }

    #[test]
    fn an_hour_that_comes_twice_is_over_the_second_time() {
        let day = |now| at("Europe/Berlin", now);
        // 2:20 in summer time, and an hour later in winter time.
        let first = day(datetime!(2026-10-25 00:20 UTC));
        assert_eq!((first.running, first.clock), (9, 9));
        let again = day(datetime!(2026-10-25 01:20 UTC));
        assert_eq!((again.running, again.clock), (13, 11));
        assert_eq!(again.over, Decimal::ONE);
        let after = day(datetime!(2026-10-25 02:20 UTC));
        assert_eq!((after.running, after.clock), (17, 13));
        // On the day an hour is missing, a day before stands at what the clocks show now.
        let spring = day(datetime!(2026-03-29 01:20 UTC));
        assert_eq!((spring.running, spring.clock), (9, 13));
        let past = spring.past(time::macros::date!(2026 - 03 - 22));
        assert_eq!(past.now, datetime!(2026-03-22 02:15 UTC));
        // A day before without that hour stands where it was skipped.
        let later = day(datetime!(2026-04-05 00:20 UTC));
        let past = later.past(time::macros::date!(2026 - 03 - 29));
        assert_eq!(past.now, datetime!(2026-03-29 01:00 UTC));
    }
}

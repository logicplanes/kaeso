use futures::{StreamExt, TryStreamExt, stream};
use kaeso_store::pg::members;

use super::*;
use crate::platform::access;

const MOST_NEEDS: usize = 10;
// Each organization reads with several connections of its own.
const AT_ONCE: usize = 2;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "Today in every organization the caller can open, small enough for a widget."
)]
pub struct MyToday {
    #[doc = "When it was read."]
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    #[doc = "The instance's time zone, which today is a day of."]
    #[schema(example = "Europe/Berlin")]
    pub time_zone: String,
    #[doc = "The day (`YYYY-MM-DD`)."]
    #[schema(example = "2026-12-28")]
    pub day: String,
    #[doc = "When the day begins."]
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    #[doc = "When it ends: 24 hours later, or 23 or 25 on a day the clocks change."]
    #[serde(with = "time::serde::rfc3339")]
    pub ends_at: OffsetDateTime,
    #[doc = "The organizations. One that refuses the session for now, as it requires single sign-on\n\
        or two-factor authentication, is left out."]
    pub organizations: Vec<OrgToday>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "An organization's day at a glance. A part the caller has no right to see is\n\
    `null`, as in `orgs/{org}/overview`."
)]
pub struct OrgToday {
    #[doc = "The organization."]
    pub org_id: OrgId,
    #[doc = "Its name."]
    #[schema(example = "Northwind Labs")]
    pub name: String,
    #[doc = "The organization's currency, which every cost is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "Today against a usual day; `null` without the right to see usage."]
    pub today: Option<OrgTodayUsed>,
    #[doc = "This month; `null` without the right to see usage."]
    pub month: Option<OrgTodayMonth>,
    #[doc = "What waits for somebody, as far as the caller may see it; at most 10 in `data`."]
    pub needs: OverviewNeeds,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "What today used up to now, against a usual day.")]
pub struct OrgTodayUsed {
    #[doc = "The day up to now."]
    pub so_far: OverviewUsed,
    #[doc = "The day by the hour."]
    pub hours: OverviewHours,
    #[doc = "What a usual day has used by this time; `null` while there are too few whole days."]
    pub usual_by_now: Option<OverviewUsed>,
    #[doc = "What a usual day uses from midnight to midnight; `null` like `usual_by_now`."]
    pub usual_day: Option<OverviewUsed>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The month up to now, and where it leads.")]
pub struct OrgTodayMonth {
    #[doc = "Model requests of the month up to now."]
    pub requests: u64,
    #[doc = "The cost of the month up to now, in `currency`; `null` without the right to see costs."]
    #[schema(value_type = Option<String>, example = "161.86")]
    pub cost: Option<String>,
    #[doc = "The whole month's cost at the pace of the last seven whole days; `null` before the first\n\
        whole day, and without the right to see costs."]
    #[schema(value_type = Option<String>, example = "181.80")]
    pub projected_cost: Option<String>,
    #[doc = "The smallest monthly spend budget that counts every request; `null` without one, and\n\
        without the rights to see limits and costs."]
    pub budget: Option<OverviewBudget>,
}

impl From<OverviewMonth> for OrgTodayMonth {
    fn from(m: OverviewMonth) -> OrgTodayMonth {
        OrgTodayMonth {
            requests: m.requests,
            cost: m.cost,
            projected_cost: m.projected_cost,
            budget: m.budget,
        }
    }
}

async fn used(
    state: &AppState,
    scope: Scope,
    money: &Money,
    place: &Arc<Place>,
) -> ApiResult<OrgTodayUsed> {
    let read = read_day(state, scope, place).await?;
    let day = place.day.date;
    let shown = Shown {
        money,
        costs: scope.costs,
    };
    let hours: Vec<Used> = read
        .quarters
        .chunks(4)
        .map(|quarters| {
            let mut hour = Used::default();
            for quarter in quarters {
                hour.add(quarter);
            }
            hour
        })
        .collect();
    let usual = |of: &dyn Fn(&PastDay) -> Figures| {
        let past = read.past.all.as_ref()?;
        Some(shown.usual(&past.days, of))
    };
    Ok(OrgTodayUsed {
        so_far: shown.used(&read.so_far, day),
        hours: shown.hours(&hours, day),
        usual_by_now: usual(&|d| by_now(d, place.over)),
        usual_day: usual(&whole_day),
    })
}

async fn org_today(state: &AppState, ctx: &Ctx, place: &Arc<Place>) -> ApiResult<OrgToday> {
    let org = &ctx.org()?.org;
    let (scope, usage) = of_org(ctx)?;
    let money = Money::of(state, &org.currency);
    let (used, mut needs) = tokio::try_join!(
        async {
            if !usage {
                return Ok(None);
            }
            tokio::try_join!(
                used(state, scope, &money, place),
                month(state, scope, &money, place.now)
            )
            .map(Some)
        },
        needs::needs(state, ctx, scope, place)
    )?;
    needs.data.truncate(MOST_NEEDS);
    let (today, month) = used.unzip();
    Ok(OrgToday {
        org_id: OrgId::from_uuid(org.id),
        name: org.name.clone(),
        currency: money.code.clone(),
        today,
        month: month.map(OrgTodayMonth::from),
        needs,
    })
}

#[utoipa::path(
    get,
    path = "/me/today",
    summary = "How every organization of the user is doing right now, in one small answer.",
    description = "What a widget or a notification shows: today's requests, failures and cost\n\
    against a usual day, the month against its budget, and what needs somebody. Every figure is\n\
    the one of `orgs/{org}/overview`, with the same rights; that one also has the projects, the\n\
    models and each quarter of an hour.",
    tag = "me",
    responses((status = 200, body = MyToday))
)]
pub async fn today(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<MyToday>> {
    let me = ctx.session()?.user_id;
    let place = place(&state, ctx.now).await?;
    let orgs = members::orgs_of_user(&state.pg, me).await?;
    let organizations: Vec<Option<OrgToday>> = stream::iter(orgs)
        .map(|org| {
            let (state, ctx, place) = (&state, &ctx, &place);
            async move {
                let org = OrgId::from_uuid(org.org_id);
                match access::in_org(state, ctx, org).await? {
                    Some(ctx) => org_today(state, &ctx, place).await.map(Some),
                    None => Ok(None),
                }
            }
        })
        .buffered(AT_ONCE)
        .try_collect()
        .await?;
    Ok(Json(MyToday {
        at: place.now,
        time_zone: place.zone.name().to_owned(),
        day: place.day.date.to_string(),
        starts_at: place.day.start,
        ends_at: place.day.end,
        organizations: organizations.into_iter().flatten().collect(),
    }))
}

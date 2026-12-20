use rust_decimal::Decimal;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

/// Who used it: an organization as a whole, a project, a member of a project or a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Who {
    Org,
    Project(Uuid),
    User(Uuid, Uuid),
    ServiceAccount(Uuid, Uuid),
    Key(Uuid, Uuid),
}

impl Who {
    /// The project it belongs to; `None` for the organization.
    pub fn project(&self) -> Option<Uuid> {
        match *self {
            Who::Org => None,
            Who::Project(p) | Who::User(p, _) | Who::ServiceAccount(p, _) | Who::Key(p, _) => {
                Some(p)
            }
        }
    }

    /// Its name in `spike_incidents`.
    pub fn scope(&self) -> String {
        match self {
            Who::Org => "org".to_owned(),
            Who::Project(p) => format!("project:{p}"),
            Who::User(p, u) => format!("user:{p}:{u}"),
            Who::ServiceAccount(p, a) => format!("service_account:{p}:{a}"),
            Who::Key(p, k) => format!("key:{p}:{k}"),
        }
    }
}

/// What one organization, project, member or key used in a stretch of time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Used {
    pub requests: i64,
    pub errors: i64,
    pub tokens: i64,
    pub cost: Decimal,
}

/// What every organization, and each of its projects, members and keys, used from `from` until
/// `to`, by quarter hour.
pub async fn used_by_all(
    db: impl PgExecutor<'_>,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> Result<Vec<(Uuid, Who, Used)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT org_id AS \"org_id!\", project_id AS \"project_id?\", user_id AS \"user_id?\", \
           service_account_id AS \"service_account_id?\", api_key_id AS \"api_key_id?\", \
           GROUPING(project_id, user_id, service_account_id, api_key_id)::int AS \"grouping!\", \
           sum(requests)::bigint AS \"requests!\", sum(errors)::bigint AS \"errors!\", \
           sum(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens)::bigint AS \"tokens!\", \
           sum(cost) AS \"cost!\" \
         FROM usage_quarter_hours WHERE quarter >= $1 AND quarter < $2 \
         GROUP BY GROUPING SETS ((org_id), (org_id, project_id), \
           (org_id, project_id, user_id, service_account_id), (org_id, project_id, api_key_id))",
        from,
        to
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let who = who_of(
                r.grouping,
                (r.project_id, r.user_id, r.service_account_id, r.api_key_id),
            )?;
            Some((
                r.org_id,
                who,
                Used {
                    requests: r.requests,
                    errors: r.errors,
                    tokens: r.tokens,
                    cost: r.cost,
                },
            ))
        })
        .collect())
}

fn who_of(
    grouping: i32,
    (project, user, account, key): (Option<Uuid>, Option<Uuid>, Option<Uuid>, Option<Uuid>),
) -> Option<Who> {
    Some(match (grouping, project) {
        (15, _) => Who::Org,
        (7, Some(p)) => Who::Project(p),
        (1, Some(p)) => match (user, account) {
            (Some(u), _) => Who::User(p, u),
            (None, Some(a)) => Who::ServiceAccount(p, a),
            (None, None) => return None,
        },
        (6, Some(p)) => Who::Key(p, key?),
        _ => return None,
    })
}

/// What every organization in `orgs`, and each of its projects, members and keys, used in each
/// of the `hours` hours before `to`, the hour just before as 0: one scan for every subject.
pub async fn used_by_hour(
    db: impl PgExecutor<'_>,
    orgs: &[Uuid],
    to: OffsetDateTime,
    hours: usize,
) -> Result<Vec<(Uuid, Who, usize, Used)>, StoreError> {
    let from = to - time::Duration::hours(i64::try_from(hours).unwrap_or(0));
    let rows = sqlx::query!(
        "SELECT org_id AS \"org_id!\", project_id AS \"project_id?\", user_id AS \"user_id?\", \
           service_account_id AS \"service_account_id?\", api_key_id AS \"api_key_id?\", \
           GROUPING(project_id, user_id, service_account_id, api_key_id)::int AS \"grouping!\", \
           k AS \"k!\", sum(requests)::bigint AS \"requests!\", sum(errors)::bigint AS \"errors!\", \
           sum(tokens)::bigint AS \"tokens!\", sum(cost) AS \"cost!\" \
         FROM (SELECT org_id, project_id, user_id, service_account_id, api_key_id, requests, errors, cost, \
             input_tokens + output_tokens + cache_read_tokens + cache_write_tokens AS tokens, \
             ((extract(epoch FROM $3::timestamptz - quarter) - 1)::bigint / 3600)::int AS k \
           FROM usage_quarter_hours WHERE org_id = ANY($1) AND quarter >= $2 AND quarter < $3) u \
         GROUP BY GROUPING SETS ((org_id, k), (org_id, project_id, k), \
           (org_id, project_id, user_id, service_account_id, k), (org_id, project_id, api_key_id, k))",
        orgs,
        from,
        to
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let who = who_of(
                r.grouping & 15,
                (r.project_id, r.user_id, r.service_account_id, r.api_key_id),
            )?;
            Some((
                r.org_id,
                who,
                usize::try_from(r.k).ok()?,
                Used {
                    requests: r.requests,
                    errors: r.errors,
                    tokens: r.tokens,
                    cost: r.cost,
                },
            ))
        })
        .collect())
}

/// When each key, member, project and organization of `orgs` was made, to tell an old subject
/// that was quiet for a week from a new one, with the member a key belongs to.
pub async fn made(
    db: impl PgExecutor<'_>,
    orgs: &[Uuid],
) -> Result<Vec<(Uuid, Who, OffsetDateTime, Option<Uuid>)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT 'org' AS \"kind!\", id AS \"org!\", id AS \"project!\", id AS \"id!\", created_at AS \"at!\", \
           NULL::uuid AS \"owner?\" FROM organizations WHERE id = ANY($1) \
         UNION ALL SELECT 'project', org_id, id, id, created_at, NULL FROM projects WHERE org_id = ANY($1) \
         UNION ALL SELECT 'key', p.org_id, k.project_id, k.id, k.created_at, coalesce(k.user_id, k.service_account_id) \
           FROM api_keys k JOIN projects p ON p.id = k.project_id WHERE p.org_id = ANY($1) \
         UNION ALL SELECT 'service_account', p.org_id, a.project_id, a.id, a.created_at, NULL FROM service_accounts a \
           JOIN projects p ON p.id = a.project_id WHERE p.org_id = ANY($1)",
        orgs
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let who = match r.kind.as_str() {
                "org" => Who::Org,
                "project" => Who::Project(r.project),
                "key" => Who::Key(r.project, r.id),
                "service_account" => Who::ServiceAccount(r.project, r.id),
                _ => return None,
            };
            Some((r.org, who, r.at, r.owner))
        })
        .collect())
}

/// Notes that `who`'s `metric` spikes in the hour that ends at `at`; the start of a new spike, or
/// `None` while it goes on from one that spiked within `quiet_minutes`, or when this hour was
/// already noted.
pub async fn spiking(
    db: impl PgExecutor<'_>,
    (org, who): (Uuid, Who),
    metric: &str,
    at: OffsetDateTime,
    quiet_minutes: i64,
) -> Result<Option<OffsetDateTime>, StoreError> {
    let started = sqlx::query_scalar!(
        "INSERT INTO spike_incidents AS s (org_id, scope, metric, started_at, last_at) \
         VALUES ($1, $2, $3, $4, $4) \
         ON CONFLICT (org_id, scope, metric) DO UPDATE SET \
           started_at = CASE WHEN s.last_at < $4 - make_interval(mins => $5::int) THEN $4 ELSE s.started_at END, \
           last_at = $4 \
         WHERE s.last_at < $4 \
         RETURNING started_at",
        org,
        who.scope(),
        metric,
        at,
        i32::try_from(quiet_minutes).unwrap_or(i32::MAX)
    )
    .fetch_optional(db)
    .await?;
    Ok(started.filter(|s| *s == at))
}

/// Forgets spikes that ended long ago.
pub async fn forget_before(
    db: impl PgExecutor<'_>,
    before: OffsetDateTime,
) -> Result<u64, StoreError> {
    Ok(
        sqlx::query!("DELETE FROM spike_incidents WHERE last_at < $1", before)
            .execute(db)
            .await?
            .rows_affected(),
    )
}

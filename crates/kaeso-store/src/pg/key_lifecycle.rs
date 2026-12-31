use sqlx::{PgConnection, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

use super::limits::{self, LimitRow};
use crate::StoreError;

/// Whose keys are archived.
#[derive(Clone, Copy, Debug)]
pub enum Whose {
    Key { project: Uuid, id: Uuid },
    ServiceAccount(Uuid),
    Project(Uuid),
    MemberOfProject { project: Uuid, user: Uuid },
    MemberOfOrg { org: Uuid, user: Uuid },
    User(Uuid),
}

/// The keys that were archived, and their own limits, which went with them.
#[derive(Debug)]
#[must_use = "each limit that went is an entry of the audit log"]
pub struct Archived {
    pub keys: Vec<Uuid>,
    pub limits: Vec<LimitRow>,
}

/// The one place that archives project keys: an archived key never works again, so its own limits
/// go in the same transaction.
pub async fn archive(
    db: &mut PgConnection,
    whose: Whose,
    at: OffsetDateTime,
) -> Result<Archived, StoreError> {
    // Before the keys' rows, as a rotation does; removing a model holds it while it empties scopes.
    for project in projects_with_limits(&mut *db, whose).await? {
        limits::lock_project(&mut *db, project).await?;
    }
    let keys = archive_keys(&mut *db, whose, at).await?;
    let ids = limits::ids_of_keys(&mut *db, &keys).await?;
    let limits = limits::take(db, &ids).await?;
    Ok(Archived { keys, limits })
}

// In one order, so two that archive keys of the same projects never wait for each other.
async fn projects_with_limits(
    db: &mut PgConnection,
    whose: Whose,
) -> Result<Vec<Uuid>, StoreError> {
    let (org, project, user, service_account, key) = match whose {
        Whose::Key { project, id } => (None, Some(project), None, None, Some(id)),
        Whose::ServiceAccount(id) => (None, None, None, Some(id), None),
        Whose::Project(id) => (None, Some(id), None, None, None),
        Whose::MemberOfProject { project, user } => (None, Some(project), Some(user), None, None),
        Whose::MemberOfOrg { org, user } => (Some(org), None, Some(user), None, None),
        Whose::User(id) => (None, None, Some(id), None, None),
    };
    Ok(sqlx::query_scalar!(
        "SELECT DISTINCT k.project_id FROM api_keys k JOIN limits l ON l.api_key_id = k.id \
         WHERE k.archived_at IS NULL AND ($1::uuid IS NULL OR k.org_id = $1) \
         AND ($2::uuid IS NULL OR k.project_id = $2) AND ($3::uuid IS NULL OR k.user_id = $3) \
         AND ($4::uuid IS NULL OR k.service_account_id = $4) AND ($5::uuid IS NULL OR k.id = $5) \
         ORDER BY k.project_id",
        org,
        project,
        user,
        service_account,
        key
    )
    .fetch_all(db)
    .await?)
}

async fn archive_keys(
    db: &mut PgConnection,
    whose: Whose,
    at: OffsetDateTime,
) -> Result<Vec<Uuid>, StoreError> {
    let archived = match whose {
        Whose::Key { project, id } => {
            sqlx::query_scalar!(
                "UPDATE api_keys SET archived_at = $3, updated_at = now() \
                 WHERE project_id = $1 AND id = $2 AND archived_at IS NULL RETURNING id",
                project,
                id,
                at
            )
            .fetch_all(db)
            .await?
        }
        Whose::ServiceAccount(id) => {
            sqlx::query_scalar!(
                "UPDATE api_keys SET archived_at = $2, updated_at = now() WHERE service_account_id = $1 AND archived_at IS NULL RETURNING id",
                id,
                at
            )
            .fetch_all(db)
            .await?
        }
        Whose::Project(id) => {
            sqlx::query_scalar!(
                "UPDATE api_keys SET archived_at = $2, updated_at = now() WHERE project_id = $1 AND archived_at IS NULL RETURNING id",
                id,
                at
            )
            .fetch_all(db)
            .await?
        }
        Whose::MemberOfProject { project, user } => {
            sqlx::query_scalar!(
                "UPDATE api_keys SET archived_at = $3, updated_at = now() \
                 WHERE project_id = $1 AND user_id = $2 AND archived_at IS NULL RETURNING id",
                project,
                user,
                at
            )
            .fetch_all(db)
            .await?
        }
        Whose::MemberOfOrg { org, user } => {
            sqlx::query_scalar!(
                "UPDATE api_keys SET archived_at = $3, updated_at = now() \
                 WHERE org_id = $1 AND user_id = $2 AND archived_at IS NULL RETURNING id",
                org,
                user,
                at
            )
            .fetch_all(db)
            .await?
        }
        Whose::User(id) => {
            sqlx::query_scalar!(
                "UPDATE api_keys SET archived_at = $2, updated_at = now() WHERE user_id = $1 AND archived_at IS NULL RETURNING id",
                id,
                at
            )
            .fetch_all(db)
            .await?
        }
    };
    Ok(archived)
}

pub async fn disable_for_deactivation(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    at: OffsetDateTime,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "UPDATE api_keys SET disabled_at = $2, disabled_reason = 'user_deactivated', updated_at = now() \
         WHERE user_id = $1 AND disabled_at IS NULL AND archived_at IS NULL RETURNING id",
        user_id,
        at
    )
    .fetch_all(db)
    .await?)
}

pub async fn enable_after_reactivation(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "UPDATE api_keys SET disabled_at = NULL, disabled_reason = NULL, updated_at = now() \
         WHERE user_id = $1 AND disabled_reason = 'user_deactivated' AND archived_at IS NULL RETURNING id",
        user_id
    )
    .fetch_all(db)
    .await?)
}

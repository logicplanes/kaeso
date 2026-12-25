use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grant {
    pub preset: String,
    pub role_id: Option<Uuid>,
    pub rights_added: Vec<String>,
    pub rights_removed: Vec<String>,
    pub role_name: Option<String>,
    pub role_rights: Option<Vec<String>>,
    pub role_project_rights: Option<Vec<String>>,
    pub group_presets: Vec<String>,
    pub group_rights: Vec<String>,
    pub group_project_rights: Vec<String>,
}

macro_rules! impl_grant {
    ($t:ty) => {
        impl $t {
            pub fn grant(&self) -> Grant {
                Grant {
                    preset: self.preset.clone(),
                    role_id: self.role_id,
                    rights_added: self.rights_added.clone(),
                    rights_removed: self.rights_removed.clone(),
                    role_name: self.role_name.clone(),
                    role_rights: self.role_rights.clone(),
                    role_project_rights: self.role_project_rights.clone(),
                    ..Grant::default()
                }
            }
        }
    };
    ($t:ty, groups) => {
        impl $t {
            pub fn grant(&self) -> Grant {
                Grant {
                    preset: self.preset.clone(),
                    role_id: self.role_id,
                    rights_added: self.rights_added.clone(),
                    rights_removed: self.rights_removed.clone(),
                    role_name: self.role_name.clone(),
                    role_rights: self.role_rights.clone(),
                    role_project_rights: self.role_project_rights.clone(),
                    group_presets: self.group_presets.clone(),
                    group_rights: self.group_rights.clone(),
                    group_project_rights: self.group_project_rights.clone(),
                }
            }
        }
    };
}
pub(crate) use impl_grant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgMember {
    pub id: Uuid,
    pub org_id: Uuid,
    pub user_id: Uuid,
    pub email: Option<String>,
    pub name: Option<String>,
    pub user_state: String,
    pub preset: String,
    pub role_id: Option<Uuid>,
    pub rights_added: Vec<String>,
    pub rights_removed: Vec<String>,
    pub role_name: Option<String>,
    pub role_rights: Option<Vec<String>>,
    pub role_project_rights: Option<Vec<String>>,
    pub group_presets: Vec<String>,
    pub group_rights: Vec<String>,
    pub group_project_rights: Vec<String>,
    pub created_at: OffsetDateTime,
    pub avatar: Option<String>,
}

impl_grant!(OrgMember, groups);

pub async fn insert_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    g: &Grant,
) -> Result<bool, StoreError> {
    let done = sqlx::query!(
        "INSERT INTO org_memberships (id, org_id, user_id, preset, role_id, rights_added, rights_removed) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (org_id, user_id) DO NOTHING",
        Uuid::now_v7(),
        org_id,
        user_id,
        g.preset,
        g.role_id,
        &g.rights_added,
        &g.rights_removed
    )
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Option<OrgMember>, StoreError> {
    Ok(sqlx::query_as!(
        OrgMember,
        "SELECT m.id, m.org_id, m.user_id, u.email, u.name, u.state AS user_state, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", \
         m.created_at, u.avatar FROM org_memberships m JOIN users u ON u.id = m.user_id \
         LEFT JOIN org_roles r ON r.id = m.role_id WHERE m.org_id = $1 AND m.user_id = $2",
        org_id,
        user_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn lock_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Option<OrgMember>, StoreError> {
    Ok(sqlx::query_as!(
        OrgMember,
        "SELECT m.id, m.org_id, m.user_id, u.email, u.name, u.state AS user_state, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", \
         m.created_at, u.avatar FROM org_memberships m JOIN users u ON u.id = m.user_id \
         LEFT JOIN org_roles r ON r.id = m.role_id WHERE m.org_id = $1 AND m.user_id = $2 \
         FOR NO KEY UPDATE OF m",
        org_id,
        user_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn list_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    after: Option<Uuid>,
    limit: i64,
    preset: Option<&str>,
    role: Option<Uuid>,
    user_ids: Option<&[Uuid]>,
) -> Result<Vec<OrgMember>, StoreError> {
    Ok(sqlx::query_as!(
        OrgMember,
        "SELECT m.id, m.org_id, m.user_id, u.email, u.name, u.state AS user_state, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", \
         m.created_at, u.avatar FROM org_memberships m JOIN users u ON u.id = m.user_id \
         LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.org_id = $1 AND ($2::uuid IS NULL OR m.id > $2) AND ($4::text IS NULL OR m.preset = $4) \
         AND ($5::uuid IS NULL OR m.role_id = $5) AND ($6::uuid[] IS NULL OR m.user_id = ANY($6)) ORDER BY m.id LIMIT $3",
        org_id,
        after,
        limit,
        preset,
        role,
        user_ids
    )
    .fetch_all(db)
    .await?)
}

pub async fn all_org(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Vec<OrgMember>, StoreError> {
    Ok(sqlx::query_as!(
        OrgMember,
        "SELECT m.id, m.org_id, m.user_id, u.email, u.name, u.state AS user_state, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", \
         m.created_at, u.avatar FROM org_memberships m JOIN users u ON u.id = m.user_id \
         LEFT JOIN org_roles r ON r.id = m.role_id WHERE m.org_id = $1 ORDER BY m.id",
        org_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn update_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    g: &Grant,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE org_memberships SET preset = $3, role_id = $4, rights_added = $5, rights_removed = $6, \
         from_sso_group = false, updated_at = now() WHERE org_id = $1 AND user_id = $2",
        org_id,
        user_id,
        g.preset,
        g.role_id,
        &g.rights_added,
        &g.rights_removed
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn delete_org(
    db: &mut sqlx::PgConnection,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<(), StoreError> {
    // Org membership before project memberships, the order a new key's transaction holds them in.
    sqlx::query!(
        "DELETE FROM org_memberships WHERE org_id = $1 AND user_id = $2",
        org_id,
        user_id
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "DELETE FROM project_memberships WHERE user_id = $2 AND project_id IN (SELECT id FROM projects WHERE org_id = $1)",
        org_id,
        user_id
    )
    .execute(&mut *db)
    .await?;
    super::groups::leave(&mut *db, Some(org_id), user_id).await?;
    Ok(())
}

pub async fn hold_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Option<OrgMember>, StoreError> {
    Ok(sqlx::query_as!(
        OrgMember,
        "SELECT m.id, m.org_id, m.user_id, u.email, u.name, u.state AS user_state, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", \
         m.created_at, u.avatar FROM org_memberships m JOIN users u ON u.id = m.user_id \
         LEFT JOIN org_roles r ON r.id = m.role_id WHERE m.org_id = $1 AND m.user_id = $2 FOR SHARE OF m",
        org_id,
        user_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn hold_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
) -> Result<Option<ProjectMember>, StoreError> {
    Ok(sqlx::query_as!(
        ProjectMember,
        "SELECT m.id, m.project_id, m.user_id, u.email, u.name, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", m.created_at, u.avatar \
         FROM project_memberships m JOIN users u ON u.id = m.user_id LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.project_id = $1 AND m.user_id = $2 FOR SHARE OF m",
        project_id,
        user_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn lock_owners(db: &mut sqlx::PgConnection, org_id: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('org_owners:' || $1::uuid::text, 0))",
        org_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn lock_owners_of_user(
    db: &mut sqlx::PgConnection,
    user_id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('org_owners:' || org_id::text, 0)) \
         FROM (SELECT org_id FROM org_memberships WHERE user_id = $1 AND preset = 'owner' ORDER BY org_id) owned",
        user_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn count_owners(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM org_memberships m JOIN users u ON u.id = m.user_id \
         WHERE m.org_id = $1 AND m.preset = 'owner' AND u.state <> 'deleted'",
        org_id
    )
    .fetch_one(db)
    .await?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub user_id: Uuid,
    pub email: String,
}

pub async fn members_and_instance_admins(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> Result<Vec<Recipient>, StoreError> {
    Ok(sqlx::query_as!(
        Recipient,
        "SELECT u.id AS \"user_id!\", u.email AS \"email!\" FROM org_memberships m JOIN users u ON u.id = m.user_id \
         WHERE m.org_id = $1 AND u.state = 'active' AND u.email IS NOT NULL \
         UNION SELECT id, email FROM users WHERE is_instance_admin AND state = 'active' AND email IS NOT NULL",
        org_id
    )
    .fetch_all(db)
    .await?)
}

#[derive(Clone, Debug)]
pub struct UserOrg {
    pub org_id: Uuid,
    pub org_name: String,
    pub org_state: String,
    pub org_deletion_due_at: Option<OffsetDateTime>,
    pub require_2fa: bool,
    pub require_sso: bool,
    pub preset: String,
    pub role_id: Option<Uuid>,
    pub rights_added: Vec<String>,
    pub rights_removed: Vec<String>,
    pub role_name: Option<String>,
    pub role_rights: Option<Vec<String>>,
    pub role_project_rights: Option<Vec<String>>,
    pub group_presets: Vec<String>,
    pub group_rights: Vec<String>,
    pub group_project_rights: Vec<String>,
    pub org_avatar: Option<String>,
    pub org_currency: String,
}

impl_grant!(UserOrg, groups);

pub async fn orgs_of_user(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<UserOrg>, StoreError> {
    Ok(sqlx::query_as!(
        UserOrg,
        "SELECT o.id AS org_id, o.name AS org_name, o.state AS org_state, o.deletion_due_at AS org_deletion_due_at, \
         o.require_2fa, o.require_sso, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", o.avatar AS org_avatar, \
         o.currency AS org_currency \
         FROM org_memberships m JOIN organizations o ON o.id = m.org_id LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.user_id = $1 ORDER BY o.id",
        user_id
    )
    .fetch_all(db)
    .await?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectMember {
    pub id: Uuid,
    pub project_id: Uuid,
    pub user_id: Uuid,
    pub email: Option<String>,
    pub name: Option<String>,
    pub preset: String,
    pub role_id: Option<Uuid>,
    pub rights_added: Vec<String>,
    pub rights_removed: Vec<String>,
    pub role_name: Option<String>,
    pub role_rights: Option<Vec<String>>,
    pub role_project_rights: Option<Vec<String>>,
    pub group_presets: Vec<String>,
    pub group_rights: Vec<String>,
    pub group_project_rights: Vec<String>,
    pub created_at: OffsetDateTime,
    pub avatar: Option<String>,
}

impl_grant!(ProjectMember, groups);

/// Adds a project membership; one only groups give takes the role, and an existing one with a role
/// of its own stays as it is (`false`).
pub async fn insert_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
    g: &Grant,
) -> Result<bool, StoreError> {
    let done = sqlx::query!(
        "INSERT INTO project_memberships (id, project_id, user_id, preset, role_id, rights_added, rights_removed) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (project_id, user_id) DO UPDATE SET \
         preset = EXCLUDED.preset, role_id = EXCLUDED.role_id, rights_added = EXCLUDED.rights_added, \
         rights_removed = EXCLUDED.rights_removed, updated_at = now() \
         WHERE project_memberships.preset = 'custom' AND project_memberships.role_id IS NULL",
        Uuid::now_v7(),
        project_id,
        user_id,
        g.preset,
        g.role_id,
        &g.rights_added,
        &g.rights_removed
    )
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn get_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
) -> Result<Option<ProjectMember>, StoreError> {
    Ok(sqlx::query_as!(
        ProjectMember,
        "SELECT m.id, m.project_id, m.user_id, u.email, u.name, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", m.created_at, u.avatar \
         FROM project_memberships m JOIN users u ON u.id = m.user_id LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.project_id = $1 AND m.user_id = $2",
        project_id,
        user_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn list_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_ids: Option<&[Uuid]>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<ProjectMember>, StoreError> {
    Ok(sqlx::query_as!(
        ProjectMember,
        "SELECT m.id, m.project_id, m.user_id, u.email, u.name, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", m.created_at, u.avatar \
         FROM project_memberships m JOIN users u ON u.id = m.user_id LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.project_id = $1 AND ($2::uuid IS NULL OR m.id > $2) AND ($4::uuid[] IS NULL OR m.user_id = ANY($4)) ORDER BY m.id LIMIT $3",
        project_id,
        after,
        limit,
        user_ids
    )
    .fetch_all(db)
    .await?)
}

pub async fn all_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<Vec<ProjectMember>, StoreError> {
    Ok(sqlx::query_as!(
        ProjectMember,
        "SELECT m.id, m.project_id, m.user_id, u.email, u.name, m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", m.created_at, u.avatar \
         FROM project_memberships m JOIN users u ON u.id = m.user_id LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.project_id = $1 ORDER BY m.id",
        project_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn update_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
    g: &Grant,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE project_memberships SET preset = $3, role_id = $4, rights_added = $5, rights_removed = $6, \
         from_sso_group = false, updated_at = now() WHERE project_id = $1 AND user_id = $2",
        project_id,
        user_id,
        g.preset,
        g.role_id,
        &g.rights_added,
        &g.rights_removed
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn delete_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM project_memberships WHERE project_id = $1 AND user_id = $2",
        project_id,
        user_id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

#[derive(Clone, Debug)]
pub struct AccessContext {
    pub org: super::orgs::Org,
    pub org_grant: Option<Grant>,
    pub project: Option<super::projects::Project>,
    pub project_grant: Option<Grant>,
}

// Every request in an organization reads this first, and it only reads, so it goes again on
// another connection when a failover broke the first.
pub async fn access_context(
    pool: &sqlx::PgPool,
    org_id: Uuid,
    user_id: Option<Uuid>,
    project_id: Option<Uuid>,
) -> Result<Option<AccessContext>, StoreError> {
    let first = access_context_on(&mut *pool.acquire().await?, org_id, user_id, project_id).await;
    match first {
        Err(e) if e.lost_connection() => {
            tracing::warn!(error = %e, "a read lost its PostgreSQL connection; reading again on another");
            access_context_on(&mut *pool.acquire().await?, org_id, user_id, project_id).await
        }
        found => found,
    }
}

async fn access_context_on(
    db: &mut sqlx::PgConnection,
    org_id: Uuid,
    user_id: Option<Uuid>,
    project_id: Option<Uuid>,
) -> Result<Option<AccessContext>, StoreError> {
    let Some(org) = super::orgs::get(&mut *db, org_id).await? else {
        return Ok(None);
    };
    let org_grant = match user_id {
        Some(user) => sqlx::query_as!(
            Grant,
            "SELECT m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, m.group_project_rights, r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\" FROM org_memberships m LEFT JOIN org_roles r ON r.id = m.role_id \
             WHERE m.org_id = $1 AND m.user_id = $2",
            org_id,
            user
        )
        .fetch_optional(&mut *db)
        .await?,
        None => None,
    };
    let project = match project_id {
        Some(p) => super::projects::get(&mut *db, org_id, p).await?,
        None => None,
    };
    let project_grant = match (&project, user_id) {
        (Some(p), Some(user)) => sqlx::query_as!(
            Grant,
            "SELECT m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\" FROM project_memberships m LEFT JOIN org_roles r ON r.id = m.role_id \
             WHERE m.project_id = $1 AND m.user_id = $2",
            p.id,
            user
        )
        .fetch_optional(&mut *db)
        .await?,
        _ => None,
    };
    Ok(Some(AccessContext {
        org,
        org_grant,
        project,
        project_grant,
    }))
}

pub async fn org_count_of_user(db: impl PgExecutor<'_>, user_id: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM org_memberships WHERE user_id = $1",
        user_id
    )
    .fetch_one(db)
    .await?)
}

pub async fn orgs_where_last_owner(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<(Uuid, String)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT o.id, o.name FROM org_memberships m JOIN organizations o ON o.id = m.org_id \
         WHERE m.user_id = $1 AND m.preset = 'owner' AND NOT EXISTS ( \
           SELECT 1 FROM org_memberships m2 JOIN users u ON u.id = m2.user_id \
           WHERE m2.org_id = m.org_id AND m2.preset = 'owner' AND m2.user_id <> $1 AND u.state <> 'deleted')",
        user_id
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
}

pub async fn delete_all_of_user(
    db: &mut sqlx::PgConnection,
    user_id: Uuid,
) -> Result<(), StoreError> {
    // Org memberships first, as in `delete_org`.
    sqlx::query!("DELETE FROM org_memberships WHERE user_id = $1", user_id)
        .execute(&mut *db)
        .await?;
    sqlx::query!(
        "DELETE FROM project_memberships WHERE user_id = $1",
        user_id
    )
    .execute(&mut *db)
    .await?;
    super::groups::leave(&mut *db, None, user_id).await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrgSize {
    pub members: i64,
    pub projects: i64,
    pub owners: i64,
}

pub async fn org_sizes(
    db: impl PgExecutor<'_>,
    org_ids: &[Uuid],
) -> Result<Vec<(Uuid, OrgSize)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT o.id AS \"id!\", \
         (SELECT count(*) FROM org_memberships m WHERE m.org_id = o.id) AS \"members!\", \
         (SELECT count(*) FROM projects p WHERE p.org_id = o.id AND p.archived_at IS NULL) AS \"projects!\", \
         (SELECT count(*) FROM org_memberships m JOIN users u ON u.id = m.user_id \
          WHERE m.org_id = o.id AND m.preset = 'owner' AND u.state <> 'deleted') AS \"owners!\" \
         FROM unnest($1::uuid[]) AS o(id)",
        org_ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| {
        (
            r.id,
            OrgSize {
                members: r.members,
                projects: r.projects,
                owners: r.owners,
            },
        )
    })
    .collect())
}

#[derive(Clone, Debug)]
pub struct ProjectGrants {
    pub user_id: Uuid,
    pub org_grant: Grant,
    pub project_grant: Option<Grant>,
}

pub async fn project_grants(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
) -> Result<Vec<ProjectGrants>, StoreError> {
    let rows = sqlx::query!(
        "SELECT m.user_id, m.preset, m.role_id, m.rights_added, m.rights_removed, \
         m.group_presets, m.group_rights, m.group_project_rights, \
         r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\", \
         pm.preset AS \"p_preset?\", pm.role_id AS \"p_role_id?\", pm.rights_added AS \"p_rights_added?\", \
         pm.rights_removed AS \"p_rights_removed?\", pr.name AS \"p_role_name?\", pr.rights AS \"p_role_rights?\", \
         pr.project_rights AS \"p_role_project_rights?\", pm.group_presets AS \"p_group_presets?\", \
         pm.group_rights AS \"p_group_rights?\" \
         FROM org_memberships m LEFT JOIN org_roles r ON r.id = m.role_id \
         LEFT JOIN project_memberships pm ON pm.user_id = m.user_id AND pm.project_id = $2 \
         LEFT JOIN org_roles pr ON pr.id = pm.role_id \
         WHERE m.org_id = $1 ORDER BY m.id",
        org_id,
        project_id
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ProjectGrants {
            user_id: r.user_id,
            org_grant: Grant {
                preset: r.preset,
                role_id: r.role_id,
                rights_added: r.rights_added,
                rights_removed: r.rights_removed,
                role_name: r.role_name,
                role_rights: r.role_rights,
                role_project_rights: r.role_project_rights,
                group_presets: r.group_presets,
                group_rights: r.group_rights,
                group_project_rights: r.group_project_rights,
            },
            project_grant: r.p_preset.map(|preset| Grant {
                preset,
                role_id: r.p_role_id,
                rights_added: r.p_rights_added.unwrap_or_default(),
                rights_removed: r.p_rights_removed.unwrap_or_default(),
                role_name: r.p_role_name,
                role_rights: r.p_role_rights,
                role_project_rights: r.p_role_project_rights,
                group_presets: r.p_group_presets.unwrap_or_default(),
                group_rights: r.p_group_rights.unwrap_or_default(),
                group_project_rights: Vec::new(),
            }),
        })
        .collect())
}

#[derive(Clone, Debug)]
pub struct UserProject {
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub project_name: String,
    pub project_avatar: Option<String>,
    pub preset: String,
    pub role_id: Option<Uuid>,
    pub rights_added: Vec<String>,
    pub rights_removed: Vec<String>,
    pub role_name: Option<String>,
    pub role_rights: Option<Vec<String>>,
    pub role_project_rights: Option<Vec<String>>,
    pub group_presets: Vec<String>,
    pub group_rights: Vec<String>,
    pub group_project_rights: Vec<String>,
}

impl_grant!(UserProject, groups);

/// A member's projects in one organization, archived ones too, whose catalogues stay readable.
pub async fn projects_in_org(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    org_id: Uuid,
) -> Result<Vec<UserProject>, StoreError> {
    Ok(sqlx::query_as!(
        UserProject,
        "SELECT p.org_id, p.id AS project_id, p.name AS project_name, p.avatar AS project_avatar, \
         m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\" FROM project_memberships m JOIN projects p ON p.id = m.project_id \
         LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.user_id = $1 AND p.org_id = $2 ORDER BY p.id",
        user_id,
        org_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn projects_of_user(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<UserProject>, StoreError> {
    Ok(sqlx::query_as!(
        UserProject,
        "SELECT p.org_id, p.id AS project_id, p.name AS project_name, p.avatar AS project_avatar, \
         m.preset, m.role_id, m.rights_added, m.rights_removed, m.group_presets, m.group_rights, '{}'::text[] AS \"group_project_rights!\", r.name AS \"role_name?\", r.rights AS \"role_rights?\", r.project_rights AS \"role_project_rights?\" FROM project_memberships m JOIN projects p ON p.id = m.project_id \
         LEFT JOIN org_roles r ON r.id = m.role_id \
         WHERE m.user_id = $1 AND p.archived_at IS NULL ORDER BY p.org_id, p.id",
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// What a member's groups give them in the organization.
pub async fn set_org_from_groups(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    presets: &[String],
    rights: &[String],
    project_rights: &[String],
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE org_memberships SET group_presets = $3, group_rights = $4, group_project_rights = $5, \
         updated_at = now() WHERE org_id = $1 AND user_id = $2 \
         AND (group_presets, group_rights, group_project_rights) IS DISTINCT FROM ($3, $4, $5)",
        org_id,
        user_id,
        presets,
        rights,
        project_rights
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// A person's memberships in the organization's projects, with what their groups give there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromGroups {
    pub project_id: Uuid,
    /// Whether the membership has a role of its own, beside what groups give.
    pub own: bool,
    pub group_presets: Vec<String>,
    pub group_rights: Vec<String>,
    /// The models the groups let it use there; `None` for every one.
    pub group_models: Option<Vec<Uuid>>,
}

pub async fn projects_from_groups(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<FromGroups>, StoreError> {
    Ok(sqlx::query_as!(
        FromGroups,
        r#"SELECT m.project_id, NOT (m.preset = 'custom' AND m.role_id IS NULL) AS "own!",
           m.group_presets, m.group_rights, m.group_models
           FROM project_memberships m JOIN projects p ON p.id = m.project_id
           WHERE p.org_id = $1 AND m.user_id = $2 AND p.archived_at IS NULL ORDER BY m.project_id"#,
        org_id,
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// Sets what a person's groups give them in a project, making a membership with no role of its
/// own when they have none there.
pub async fn set_project_from_groups(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
    presets: &[String],
    rights: &[String],
    models: Option<&[Uuid]>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO project_memberships (id, project_id, user_id, preset, role_id, group_presets, group_rights, group_models) \
         VALUES ($1, $2, $3, 'custom', NULL, $4, $5, $6) ON CONFLICT (project_id, user_id) DO UPDATE SET \
         group_presets = EXCLUDED.group_presets, group_rights = EXCLUDED.group_rights, \
         group_models = EXCLUDED.group_models, updated_at = now()",
        Uuid::now_v7(),
        project_id,
        user_id,
        presets,
        rights,
        models
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Takes away the membership's own role, keeping what groups give: what removing a member from a
/// project does while a group still gives them a role there.
pub async fn keep_project_from_groups(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE project_memberships SET preset = 'custom', role_id = NULL, rights_added = '{}', \
         rights_removed = '{}', from_sso_group = false, updated_at = now() \
         WHERE project_id = $1 AND user_id = $2",
        project_id,
        user_id
    )
    .execute(db)
    .await?;
    Ok(())
}

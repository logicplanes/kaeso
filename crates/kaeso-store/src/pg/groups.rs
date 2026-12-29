use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

pub const MANUAL: &str = "manual";
pub const SSO: &str = "sso";
pub const SCIM: &str = "scim";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: Uuid,
    pub org_id: Uuid,
    pub display_name: String,
    pub external_id: Option<String>,
    pub source: String,
    pub synced_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

/// Why a group couldn't be written: another group of the organization already has its identity
/// provider id, or, among the groups SCIM manages, its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    ExternalId,
    Name,
}

fn taken(e: &sqlx::Error) -> Option<Taken> {
    match e {
        sqlx::Error::Database(d) => match d.constraint() {
            Some("org_groups_external") => Some(Taken::ExternalId),
            Some("org_groups_scim_name") => Some(Taken::Name),
            _ => None,
        },
        _ => None,
    }
}

/// A group as the organization's list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: Uuid,
    pub display_name: String,
    pub external_id: Option<String>,
    pub source: String,
    pub synced_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub members: i64,
}

/// Holds the organization's groups for the rest of the transaction. Sign-ins, SCIM and admins
/// change groups one at a time this way, so a group SCIM takes over isn't changed by a sign-in that
/// still read it as one of its own, and concurrent first sign-ins can't deadlock making groups.
pub async fn lock_org(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('kaeso:org_groups:' || $1::uuid::text, 0))",
        org_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Vec<Listed>, StoreError> {
    Ok(sqlx::query_as!(
        Listed,
        r#"SELECT g.id, g.display_name, g.external_id, g.source, g.synced_at, g.created_at, g.updated_at,
           (SELECT count(*) FROM org_group_members m WHERE m.group_id = g.id) AS "members!"
           FROM org_groups g WHERE g.org_id = $1 ORDER BY lower(g.display_name), g.id"#,
        org_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn count(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM org_groups WHERE org_id = $1"#,
        org_id
    )
    .fetch_one(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> Result<Option<Group>, StoreError> {
    Ok(sqlx::query_as!(
        Group,
        "SELECT id, org_id, display_name, external_id, source, synced_at, created_at, updated_at \
         FROM org_groups WHERE org_id = $1 AND id = $2",
        org_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The group, locked until the transaction ends, so members and grants change one at a time.
pub async fn lock(
    db: &mut sqlx::PgConnection,
    org_id: Uuid,
    id: Uuid,
) -> Result<Option<Group>, StoreError> {
    Ok(sqlx::query_as!(
        Group,
        "SELECT id, org_id, display_name, external_id, source, synced_at, created_at, updated_at \
         FROM org_groups WHERE org_id = $1 AND id = $2 FOR UPDATE",
        org_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The groups SCIM manages, for its `/Groups` list.
pub async fn of_scim(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Vec<Group>, StoreError> {
    Ok(sqlx::query_as!(
        Group,
        "SELECT id, org_id, display_name, external_id, source, synced_at, created_at, updated_at \
         FROM org_groups WHERE org_id = $1 AND source = 'scim' ORDER BY created_at, id",
        org_id
    )
    .fetch_all(db)
    .await?)
}

/// A group sign-ins created, or an admin made for an identity provider id, that a group SCIM
/// pushes is the same as: by its `externalId` first, then by its name, which is what a claim
/// carries for providers that name groups there.
pub async fn sso_match(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    external_id: Option<&str>,
    display_name: &str,
) -> Result<Option<Group>, StoreError> {
    Ok(sqlx::query_as!(
        Group,
        "SELECT id, org_id, display_name, external_id, source, synced_at, created_at, updated_at \
         FROM org_groups WHERE org_id = $1 AND source = 'sso' AND external_id IN ($2, $3) \
         ORDER BY external_id = $2 DESC NULLS LAST LIMIT 1 FOR UPDATE",
        org_id,
        external_id,
        display_name
    )
    .fetch_optional(db)
    .await?)
}

pub async fn insert(db: impl PgExecutor<'_>, g: &Group) -> Result<Result<(), Taken>, StoreError> {
    let done = sqlx::query!(
        "INSERT INTO org_groups (id, org_id, display_name, external_id, source, synced_at, \
         created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        g.id,
        g.org_id,
        g.display_name,
        g.external_id,
        g.source,
        g.synced_at,
        g.created_at,
        g.updated_at
    )
    .execute(db)
    .await;
    match done {
        Ok(_) => Ok(Ok(())),
        Err(e) => match taken(&e) {
            Some(t) => Ok(Err(t)),
            None => Err(e.into()),
        },
    }
}

pub async fn update(db: impl PgExecutor<'_>, g: &Group) -> Result<Result<(), Taken>, StoreError> {
    let done = sqlx::query!(
        "UPDATE org_groups SET display_name = $3, external_id = $4, source = $5, synced_at = $6, \
         updated_at = $7 WHERE org_id = $1 AND id = $2",
        g.org_id,
        g.id,
        g.display_name,
        g.external_id,
        g.source,
        g.synced_at,
        g.updated_at
    )
    .execute(db)
    .await;
    match done {
        Ok(_) => Ok(Ok(())),
        Err(e) => match taken(&e) {
            Some(t) => Ok(Err(t)),
            None => Err(e.into()),
        },
    }
}

pub async fn delete(db: impl PgExecutor<'_>, org_id: Uuid, id: Uuid) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM org_groups WHERE org_id = $1 AND id = $2",
        org_id,
        id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// A person in a group, as its page lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub user_id: Uuid,
    pub email: Option<String>,
    pub name: String,
    pub avatar: Option<String>,
    pub added_at: OffsetDateTime,
    /// Whether they are a member of the organization: SCIM keeps the people its provider pushes
    /// into a group even while they have no membership.
    pub member: bool,
}

pub async fn members(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    group_id: Uuid,
) -> Result<Vec<Member>, StoreError> {
    Ok(sqlx::query_as!(
        Member,
        r#"SELECT u.id AS user_id, u.email, COALESCE(u.name, '') AS "name!", u.avatar, gm.added_at,
           EXISTS (SELECT 1 FROM org_memberships m WHERE m.org_id = $1 AND m.user_id = u.id) AS "member!"
           FROM org_group_members gm JOIN users u ON u.id = gm.user_id
           WHERE gm.org_id = $1 AND gm.group_id = $2 ORDER BY lower(u.name), u.id"#,
        org_id,
        group_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn member_ids(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    group_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT user_id FROM org_group_members WHERE org_id = $1 AND group_id = $2 \
         ORDER BY added_at, user_id",
        org_id,
        group_id
    )
    .fetch_all(db)
    .await?)
}

/// Of `users`, the people a group of the organization may hold: its members, and the people its
/// SCIM provisioned, who keep their groups while deprovisioned. Anyone else is left out.
pub async fn known(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    users: &[Uuid],
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT u AS "u!" FROM unnest($2::uuid[]) AS u
           WHERE EXISTS (SELECT 1 FROM org_memberships m WHERE m.org_id = $1 AND m.user_id = u)
              OR EXISTS (SELECT 1 FROM scim_users s WHERE s.org_id = $1 AND s.user_id = u)"#,
        org_id,
        users
    )
    .fetch_all(db)
    .await?)
}

/// Adds `users` to the group; returns the ones it didn't hold yet.
pub async fn add_members(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    group_id: Uuid,
    users: &[Uuid],
    now: OffsetDateTime,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO org_group_members (org_id, group_id, user_id, added_at) \
         SELECT $1, $2, u, $4 FROM unnest($3::uuid[]) AS u ON CONFLICT DO NOTHING RETURNING user_id",
        org_id,
        group_id,
        users,
        now
    )
    .fetch_all(db)
    .await?)
}

/// Takes `users` out of the group; returns the ones it held.
pub async fn remove_members(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    group_id: Uuid,
    users: &[Uuid],
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "DELETE FROM org_group_members WHERE org_id = $1 AND group_id = $2 AND user_id = ANY($3) \
         RETURNING user_id",
        org_id,
        group_id,
        users
    )
    .fetch_all(db)
    .await?)
}

/// The groups of the organization a person is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfUser {
    pub id: Uuid,
    pub display_name: String,
    pub source: String,
}

pub async fn of_user(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<OfUser>, StoreError> {
    Ok(sqlx::query_as!(
        OfUser,
        "SELECT g.id, g.display_name, g.source FROM org_group_members gm \
         JOIN org_groups g ON g.id = gm.group_id \
         WHERE gm.org_id = $1 AND gm.user_id = $2 ORDER BY lower(g.display_name), g.id",
        org_id,
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// A group's name, by its id alone.
pub async fn name_of(db: impl PgExecutor<'_>, id: Uuid) -> Result<Option<String>, StoreError> {
    Ok(
        sqlx::query_scalar!("SELECT display_name FROM org_groups WHERE id = $1", id)
            .fetch_optional(db)
            .await?,
    )
}

/// The ids of the groups a person is in, sorted.
pub async fn ids_of_user(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT group_id FROM org_group_members WHERE org_id = $1 AND user_id = $2 ORDER BY group_id",
        org_id,
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// The groups a sign-in's claim may name: those with one of the values as their identity provider
/// id, and SCIM's groups with one of them as their name.
pub async fn claimed(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    values: &[String],
) -> Result<Vec<Group>, StoreError> {
    Ok(sqlx::query_as!(
        Group,
        "SELECT id, org_id, display_name, external_id, source, synced_at, created_at, updated_at \
         FROM org_groups WHERE org_id = $1 AND (external_id = ANY($2) \
         OR (source = 'scim' AND display_name = ANY($2)))",
        org_id,
        values
    )
    .fetch_all(db)
    .await?)
}

/// Creates a group for each value, named as the claim names it; returns the ids of the ones made.
pub async fn create_claimed(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    values: &[String],
    now: OffsetDateTime,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO org_groups (id, org_id, display_name, external_id, source, synced_at, \
         created_at, updated_at) SELECT gen_random_uuid(), $1, v, v, 'sso', $3, $3, $3 \
         FROM unnest($2::text[]) AS v ON CONFLICT DO NOTHING RETURNING id",
        org_id,
        values,
        now
    )
    .fetch_all(db)
    .await?)
}

/// Marks the groups a sign-in's claim named as synced at `now`, unless one did in the last ten
/// minutes: a busy organization's sign-ins then rarely write the same rows.
pub async fn synced(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    ids: &[Uuid],
    now: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE org_groups SET synced_at = $3 WHERE org_id = $1 AND id = ANY($2) AND source = 'sso' \
         AND (synced_at IS NULL OR synced_at < $3::timestamptz - interval '10 minutes')",
        org_id,
        ids,
        now
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Sets the person's groups that sign-ins manage to exactly `ids`; returns the groups they
/// joined and the ones they left.
pub async fn set_sso_groups(
    db: &mut sqlx::PgConnection,
    org_id: Uuid,
    user_id: Uuid,
    ids: &[Uuid],
    now: OffsetDateTime,
) -> Result<(Vec<Uuid>, Vec<Uuid>), StoreError> {
    let left = sqlx::query_scalar!(
        "DELETE FROM org_group_members gm USING org_groups g \
         WHERE g.id = gm.group_id AND gm.org_id = $1 AND gm.user_id = $2 AND g.source = 'sso' \
         AND NOT (gm.group_id = ANY($3)) RETURNING gm.group_id",
        org_id,
        user_id,
        ids
    )
    .fetch_all(&mut *db)
    .await?;
    let joined = sqlx::query_scalar!(
        "INSERT INTO org_group_members (org_id, group_id, user_id, added_at) \
         SELECT $1, g.id, $2, $4 FROM org_groups g WHERE g.org_id = $1 AND g.id = ANY($3) \
         AND g.source = 'sso' ON CONFLICT DO NOTHING RETURNING group_id",
        org_id,
        user_id,
        ids,
        now
    )
    .fetch_all(&mut *db)
    .await?;
    Ok((joined, left))
}

/// Takes a person who leaves the organization out of its groups, except those SCIM manages, whose
/// members its identity provider sets. Without an organization the account is being deleted, and
/// they leave every group there is.
pub async fn leave(
    db: impl PgExecutor<'_>,
    org_id: Option<Uuid>,
    user_id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "DELETE FROM org_group_members gm USING org_groups g WHERE g.id = gm.group_id \
         AND gm.user_id = $2 AND ($1::uuid IS NULL OR (gm.org_id = $1 AND g.source <> 'scim'))",
        org_id,
        user_id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Takes a person SCIM deletes out of every group of the organization.
pub async fn forget_user(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "DELETE FROM org_group_members WHERE org_id = $1 AND user_id = $2 RETURNING group_id",
        org_id,
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// The members of several groups, as (group, user) pairs.
pub async fn members_of_groups(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    group_ids: &[Uuid],
) -> Result<Vec<(Uuid, Uuid)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT group_id, user_id FROM org_group_members WHERE org_id = $1 AND group_id = ANY($2) \
         ORDER BY added_at, user_id",
        org_id,
        group_ids
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.group_id, r.user_id)).collect())
}

/// Sets the group's members to exactly `users`; returns who joined and who left.
pub async fn set_members(
    db: &mut sqlx::PgConnection,
    org_id: Uuid,
    group_id: Uuid,
    users: &[Uuid],
    now: OffsetDateTime,
) -> Result<(Vec<Uuid>, Vec<Uuid>), StoreError> {
    let left = sqlx::query_scalar!(
        "DELETE FROM org_group_members WHERE org_id = $1 AND group_id = $2 \
         AND NOT (user_id = ANY($3)) RETURNING user_id",
        org_id,
        group_id,
        users
    )
    .fetch_all(&mut *db)
    .await?;
    let joined = add_members(&mut *db, org_id, group_id, users, now).await?;
    Ok((joined, left))
}

/// A role a group gives: in the organization (`project_id` none) or in a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Role {
    pub project_id: Option<Uuid>,
    pub preset: String,
    pub role_id: Option<Uuid>,
    /// The catalogue models the group lets its members use in the project; `None` for every one.
    pub models: Option<Vec<Uuid>>,
}

pub async fn roles(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    group_id: Uuid,
) -> Result<Vec<Role>, StoreError> {
    Ok(sqlx::query_as!(
        Role,
        "SELECT gr.project_id, gr.preset, gr.role_id, gr.models FROM org_group_roles gr \
         LEFT JOIN projects p ON p.id = gr.project_id \
         WHERE gr.org_id = $1 AND gr.group_id = $2 AND (gr.project_id IS NULL OR p.archived_at IS NULL) \
         ORDER BY gr.project_id NULLS FIRST",
        org_id,
        group_id
    )
    .fetch_all(db)
    .await?)
}

/// What the groups an identity provider fills give, group by group: those sign-ins name and those
/// SCIM pushes.
pub async fn roles_from_provider(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> Result<Vec<Role>, StoreError> {
    Ok(sqlx::query_as!(
        Role,
        "SELECT gr.project_id, gr.preset, gr.role_id, gr.models FROM org_group_roles gr \
         JOIN org_groups g ON g.id = gr.group_id AND g.org_id = gr.org_id \
         WHERE gr.org_id = $1 AND g.source <> 'manual' \
         ORDER BY g.display_name, g.id, gr.project_id NULLS FIRST",
        org_id
    )
    .fetch_all(db)
    .await?)
}

/// Replaces what the group gives in the organization and its open projects; what it gives in
/// archived projects stays with them.
pub async fn set_roles(
    db: &mut sqlx::PgConnection,
    org_id: Uuid,
    group_id: Uuid,
    roles: &[Role],
    now: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "DELETE FROM org_group_roles WHERE org_id = $1 AND group_id = $2 AND (project_id IS NULL \
         OR project_id NOT IN (SELECT id FROM projects WHERE org_id = $1 AND archived_at IS NOT NULL))",
        org_id,
        group_id
    )
    .execute(&mut *db)
    .await?;
    for r in roles {
        sqlx::query!(
            "INSERT INTO org_group_roles (org_id, group_id, project_id, preset, role_id, models, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            org_id,
            group_id,
            r.project_id,
            r.preset,
            r.role_id,
            r.models.as_deref(),
            now
        )
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// A role one of a person's groups gives them, with the custom role's rights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    pub group_id: Uuid,
    pub group_name: String,
    pub project_id: Option<Uuid>,
    pub preset: String,
    pub role_id: Option<Uuid>,
    pub role_name: Option<String>,
    pub role_rights: Option<Vec<String>>,
    pub role_project_rights: Option<Vec<String>>,
    pub models: Option<Vec<Uuid>>,
}

/// What a person's groups give them in the organization and its open projects.
pub async fn given_to(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Given>, StoreError> {
    Ok(sqlx::query_as!(
        Given,
        r#"SELECT g.id AS group_id, g.display_name AS group_name, gr.project_id, gr.preset, gr.role_id,
           r.name AS "role_name?", r.rights AS "role_rights?", r.project_rights AS "role_project_rights?",
           gr.models
           FROM org_group_members gm
           JOIN org_groups g ON g.id = gm.group_id
           JOIN org_group_roles gr ON gr.group_id = g.id
           LEFT JOIN org_roles r ON r.id = gr.role_id
           LEFT JOIN projects p ON p.id = gr.project_id
           WHERE gm.org_id = $1 AND gm.user_id = $2 AND (gr.project_id IS NULL OR p.archived_at IS NULL)
           ORDER BY lower(g.display_name), g.id, gr.project_id NULLS FIRST"#,
        org_id,
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// The people in the groups that give `role_id`, whose rights follow the role's.
pub async fn members_given_role(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    role_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT gm.user_id AS "user_id!" FROM org_group_roles gr
           JOIN org_group_members gm ON gm.group_id = gr.group_id
           WHERE gr.org_id = $1 AND gr.role_id = $2"#,
        org_id,
        role_id
    )
    .fetch_all(db)
    .await?)
}

use kaeso_core::id::{LimitId, OrgId, ProjectId};
use kaeso_store::pg::key_lifecycle::{self, Whose};
use kaeso_store::pg::keys;
use kaeso_store::pg::limits::{self, LimitRow};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::cache::hex;
use crate::platform::access::Ctx;
use crate::platform::audit::{Action, system_project_event};
use crate::platform::error::ApiResult;
use crate::platform::projects::limits::deleted_json;
use crate::state::AppState;

/// Who archives keys, in the audit log's entries of the limits that go with them.
#[derive(Clone, Copy)]
pub enum By<'a> {
    Caller(&'a Ctx),
    System(OffsetDateTime),
}

impl By<'_> {
    pub fn at(&self) -> OffsetDateTime {
        match self {
            By::Caller(ctx) => ctx.now,
            By::System(at) => *at,
        }
    }
}

/// What archiving keys changed that caches hold, to drop once the transaction committed.
#[derive(Debug, Default)]
#[must_use = "forget it after the commit: caches still hold the keys and their limits"]
pub struct Archived {
    pub keys: Vec<Uuid>,
    limited: Vec<Uuid>,
}

impl Archived {
    pub async fn forget(&self, state: &AppState) {
        forget(state, &self.keys).await;
        for project in &self.limited {
            crate::services::limits::forget(state, *project).await;
        }
    }

    pub fn extend(&mut self, other: Archived) {
        self.keys.extend(other.keys);
        self.limited.extend(other.limited);
    }
}

/// Archives keys for good, with their own limits. It takes the limits locks of their projects, so
/// a transaction that also deletes other limits archives first.
pub async fn archive(tx: &mut sqlx::PgConnection, whose: Whose, by: By<'_>) -> ApiResult<Archived> {
    let archived = key_lifecycle::archive(&mut *tx, whose, by.at()).await?;
    Ok(Archived {
        limited: note_deleted(tx, &archived.limits, by).await?,
        keys: archived.keys,
    })
}

// The projects of the deleted limits, once each is in the audit log.
async fn note_deleted(
    tx: &mut sqlx::PgConnection,
    deleted: &[LimitRow],
    by: By<'_>,
) -> ApiResult<Vec<Uuid>> {
    let mut projects = Vec::new();
    for row in deleted {
        let Some(project) = row.project_id else {
            continue;
        };
        let (org, id) = (OrgId::from_uuid(row.org_id), LimitId::from_uuid(row.id));
        // A value this release doesn't know must not keep a key from being archived.
        let before = row
            .limit()
            .inspect_err(|e| tracing::warn!(error = %e, "cannot say what a deleted limit was"))
            .ok()
            .map(|l| deleted_json(&l));
        match by {
            By::Caller(ctx) => {
                ctx.audit(Some(org), Action::LimitDelete)
                    .project(ProjectId::from_uuid(project))
                    .target("limit", id)
                    .before(before)
                    .write(&mut *tx)
                    .await?;
            }
            By::System(at) => {
                system_project_event(
                    &mut *tx,
                    (org, ProjectId::from_uuid(project)),
                    Action::LimitDelete,
                    Some(("limit", id.to_string())),
                    before,
                    None,
                    at,
                )
                .await?;
            }
        }
        projects.push(project);
    }
    projects.sort_unstable();
    projects.dedup();
    Ok(projects)
}

// Each is an entry of the audit log too, so one run stays a short transaction.
const LEFT_BEHIND_AT_ONCE: i64 = 1000;

/// Deletes limits of keys that are archived already, which a gateway of an earlier release leaves
/// behind; answers with how many.
pub async fn sweep_limits(state: &AppState) -> ApiResult<u64> {
    let mut tx = state.pg.begin().await?;
    let deleted = limits::take_of_archived_keys(&mut tx, LEFT_BEHIND_AT_ONCE).await?;
    let projects = note_deleted(&mut tx, &deleted, By::System(state.clock.now())).await?;
    tx.commit().await?;
    for project in projects {
        crate::services::limits::forget(state, project).await;
    }
    Ok(deleted.len() as u64)
}

pub async fn forget(state: &AppState, ids: &[Uuid]) {
    if ids.is_empty() {
        return;
    }
    match keys::hashes_of(&state.pg, ids).await {
        Ok(hashes) => {
            for h in hashes {
                state.caches.api_keys.invalidate(&hex(&h)).await;
            }
        }
        Err(e) => tracing::error!(error = %e, "cannot drop changed keys from the cache"),
    }
}

pub async fn forget_org(state: &AppState, org: Uuid) {
    match keys::hashes_of_org(&state.pg, org).await {
        Ok(hashes) => forget_hashes(state, &hashes).await,
        Err(e) => tracing::error!(error = %e, "cannot drop the org's keys from the cache"),
    }
}

pub async fn forget_hashes(state: &AppState, hashes: &[Vec<u8>]) {
    for h in hashes {
        state.caches.api_keys.invalidate(&hex(h)).await;
        state.caches.org_keys.invalidate(&hex(h)).await;
    }
}

pub async fn forget_org_key(state: &AppState, id: Uuid) {
    match keys::org_hash_of(&state.pg, id).await {
        Ok(Some(h)) => state.caches.org_keys.invalidate(&hex(&h)).await,
        Ok(None) => {}
        Err(e) => tracing::error!(error = %e, "cannot drop the platform key from the cache"),
    }
}

pub async fn forget_user_in_org(state: &AppState, org: Uuid, user: Uuid) {
    match keys::ids_of_user_in_org(&state.pg, org, user).await {
        Ok(ids) => forget(state, &ids).await,
        Err(e) => tracing::error!(error = %e, "cannot drop the user's keys from the cache"),
    }
}

pub async fn forget_project(state: &AppState, project: Uuid) {
    match keys::ids_of_project(&state.pg, project).await {
        Ok(ids) => forget(state, &ids).await,
        Err(e) => tracing::error!(error = %e, "cannot drop the project's keys from the cache"),
    }
}

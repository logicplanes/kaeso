//! An organization's groups: the same group whether its identity provider pushes it through SCIM,
//! a sign-in's group claim names it, or an admin makes it in Kaeso.
//!
//! A claim value names a group by its identity provider id (`external_id`), or, for a group SCIM
//! pushed without an `externalId`, by its name. A value no group has yet becomes a group of its
//! own, which SCIM takes over once it pushes a group with that id or name. A sign-in sets the
//! person's membership of the groups sign-ins manage to what its claim says; SCIM alone sets the
//! members of the groups it manages.

use std::collections::{BTreeMap, BTreeSet};

use kaeso_core::id::{GroupId, OrgId, ProjectId, UserId};
use kaeso_store::pg::groups as store;
use kaeso_store::pg::key_lifecycle::Whose;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::platform::audit::{Action, system_event};
use crate::platform::error::ApiResult;
use crate::services::keys::{self, Archived, By};

/// The most groups an organization keeps; sign-ins create no more beyond it.
pub const MAX_GROUPS: i64 = 5_000;
/// The most claim values one sign-in is read for, in the order the claim lists them.
pub const MAX_CLAIMED: usize = 1_000;
/// The longest group name or identity provider id Kaeso keeps.
pub const MAX_NAME: usize = 256;
/// The most groups or people one audit event lists; it counts the rest.
pub const LISTED_IN_AUDIT: usize = 100;

/// The values of a group claim Kaeso reads: trimmed, without empty or overlong ones, each once.
pub fn claim_values(groups: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    groups
        .iter()
        .map(|g| g.trim())
        .filter(|g| !g.is_empty() && g.chars().count() <= MAX_NAME)
        .filter(|g| seen.insert(*g))
        .take(MAX_CLAIMED)
        .map(str::to_owned)
        .collect()
}

/// Brings a member's groups in line with a sign-in whose claim listed `groups`: creates the
/// groups no group has yet, and sets the member's membership of the groups sign-ins manage.
pub async fn sign_in(
    tx: &mut sqlx::PgConnection,
    org: Uuid,
    user: Uuid,
    groups: &[String],
    now: OffsetDateTime,
) -> ApiResult<()> {
    store::lock_org(&mut *tx, org).await?;
    let values = claim_values(groups);
    let mut found = if values.is_empty() {
        Vec::new()
    } else {
        store::claimed(&mut *tx, org, &values).await?
    };
    let mut missing: Vec<String> = values
        .iter()
        .filter(|v| named(&found, v).is_none())
        .cloned()
        .collect();
    if !missing.is_empty() {
        let room = usize::try_from(MAX_GROUPS - store::count(&mut *tx, org).await?).unwrap_or(0);
        if room < missing.len() {
            tracing::warn!(
                org = %OrgId::from_uuid(org),
                "a sign-in named more new groups than the organization has room for"
            );
        }
        missing.truncate(room);
        if !missing.is_empty() {
            let made = store::create_claimed(&mut *tx, org, &missing, now).await?;
            found = store::claimed(&mut *tx, org, &values).await?;
            let listed: Vec<serde_json::Value> = found
                .iter()
                .filter(|g| made.contains(&g.id))
                .take(LISTED_IN_AUDIT)
                .map(|g| json!({ "group": GroupId::from_uuid(g.id).to_string(), "name": g.display_name }))
                .collect();
            system_event(
                tx,
                Some(OrgId::from_uuid(org)),
                Action::GroupCreate,
                None,
                None,
                Some(json!({ "groups": listed, "count": made.len(), "via": "sso" })),
                now,
            )
            .await?;
        }
    }
    let mut sso: Vec<Uuid> = values
        .iter()
        .filter_map(|v| named(&found, v))
        .filter(|g| g.source == store::SSO)
        .map(|g| g.id)
        .collect();
    sso.sort_unstable();
    sso.dedup();
    store::synced(&mut *tx, org, &sso, now).await?;
    let (joined, left) = store::set_sso_groups(&mut *tx, org, user, &sso, now).await?;
    let target = ("user", UserId::from_uuid(user).to_string());
    for (action, ids) in [
        (Action::GroupMemberAdd, &joined),
        (Action::GroupMemberRemove, &left),
    ] {
        if ids.is_empty() {
            continue;
        }
        let groups: Vec<String> = ids
            .iter()
            .map(|id| GroupId::from_uuid(*id).to_string())
            .collect();
        system_event(
            tx,
            Some(OrgId::from_uuid(org)),
            action,
            Some(target.clone()),
            None,
            Some(json!({ "groups": groups, "via": "sso" })),
            now,
        )
        .await?;
    }
    Ok(())
}

/// The group a claim value names: the one with that identity provider id, else SCIM's group of
/// that name, for providers that push no `externalId` or another one than their tokens carry.
fn named<'a>(found: &'a [store::Group], value: &str) -> Option<&'a store::Group> {
    found
        .iter()
        .find(|g| g.external_id.as_deref() == Some(value))
        .or_else(|| {
            found
                .iter()
                .find(|g| g.source == store::SCIM && g.display_name == value)
        })
}

/// The limits a group's deletion takes with it, by their descriptions, for its audit event.
pub async fn limits_of(
    tx: &mut sqlx::PgConnection,
    org: Uuid,
    group: Uuid,
) -> ApiResult<Vec<String>> {
    let mut out = Vec::new();
    for row in kaeso_store::pg::limits::list_of_org(&mut *tx, org).await? {
        let l = row.limit()?;
        if l.subject == kaeso_core::limits::Subject::Group(group) {
            out.push(l.describe());
        }
    }
    Ok(out)
}

/// What applying groups' grants changed that caches hold, to drop once the transaction committed.
#[derive(Debug, Default)]
pub struct Regranted {
    org: Option<Uuid>,
    users: Vec<Uuid>,
    /// Everyone whose groups may have changed, whose groups group limits read again.
    members: Vec<Uuid>,
    projects: Vec<Uuid>,
    archived: Archived,
}

impl Regranted {
    pub async fn forget(&self, state: &crate::state::AppState) {
        self.archived.forget(state).await;
        for project in &self.projects {
            crate::services::catalogue::forget(state, *project).await;
            crate::services::limits::forget(state, *project).await;
        }
        if let Some(org) = self.org {
            for user in &self.users {
                crate::services::keys::forget_user_in_org(state, org, *user).await;
            }
            crate::services::limits::forget_member_groups(state, org, &self.members).await;
        }
    }
}

#[derive(Default)]
struct Gives {
    presets: BTreeSet<String>,
    rights: BTreeSet<String>,
    project_rights: BTreeSet<String>,
    groups: Vec<serde_json::Value>,
    /// The models the groups let their members use in a project: the union of their lists, or
    /// every model (`every_model`) once one group lists none.
    models: BTreeSet<Uuid>,
    every_model: bool,
}

impl Gives {
    fn add(&mut self, g: &store::Given, role: serde_json::Value) {
        match &g.models {
            Some(list) => self.models.extend(list.iter().copied()),
            None => self.every_model = true,
        }
        match &g.role_id {
            Some(_) => {
                self.rights.extend(g.role_rights.iter().flatten().cloned());
                self.project_rights
                    .extend(g.role_project_rights.iter().flatten().cloned());
            }
            None => {
                self.presets.insert(g.preset.clone());
            }
        }
        self.groups.push(json!({
            "group": GroupId::from_uuid(g.group_id).to_string(),
            "name": g.group_name,
            "role": role,
        }));
    }

    fn list(set: &BTreeSet<String>) -> Vec<String> {
        set.iter().cloned().collect()
    }

    fn models(&self) -> Option<Vec<Uuid>> {
        (!self.every_model).then(|| self.models.iter().copied().collect())
    }
}

fn role_ref(g: &store::Given, project: bool) -> serde_json::Value {
    let grant = kaeso_store::pg::members::Grant {
        preset: g.preset.clone(),
        role_id: g.role_id,
        role_name: g.role_name.clone(),
        ..Default::default()
    };
    if project {
        json!(crate::platform::grants::RoleRef::of_project(&grant))
    } else {
        json!(crate::platform::grants::RoleRef::of_org(&grant))
    }
}

/// Brings what `users`' groups give them in line with their groups: their organization role from
/// groups, and their memberships in the projects groups give. A membership only groups gave ends
/// once no group gives it, with the person's keys in that project archived, as removing a member
/// does; a membership with a role of its own keeps it. People who aren't members get nothing.
pub async fn regrant(
    tx: &mut sqlx::PgConnection,
    org: Uuid,
    users: &[Uuid],
    now: OffsetDateTime,
) -> ApiResult<Regranted> {
    use kaeso_store::pg::{limits, members};
    store::lock_org(&mut *tx, org).await?;
    let mut out = Regranted {
        org: Some(org),
        ..Default::default()
    };
    let users: BTreeSet<Uuid> = users.iter().copied().collect();
    out.members = users.iter().copied().collect();
    let org_id = OrgId::from_uuid(org);
    for user in users {
        // Held until commit: a removal that committed while this waited is seen, and none can
        // follow before this commits.
        if members::hold_org(&mut *tx, org, user).await?.is_none() {
            continue;
        }
        let target = ("user", UserId::from_uuid(user).to_string());
        let given = store::given_to(&mut *tx, org, user).await?;
        let mut in_org = Gives::default();
        let mut in_projects: BTreeMap<Uuid, Gives> = BTreeMap::new();
        for g in &given {
            match g.project_id {
                None => in_org.add(g, role_ref(g, false)),
                Some(p) => in_projects.entry(p).or_default().add(g, role_ref(g, true)),
            }
        }
        if members::set_org_from_groups(
            &mut *tx,
            org,
            user,
            &Gives::list(&in_org.presets),
            &Gives::list(&in_org.rights),
            &Gives::list(&in_org.project_rights),
        )
        .await?
        {
            system_event(
                tx,
                Some(org_id),
                Action::MemberRightsUpdate,
                Some(target.clone()),
                None,
                Some(json!({ "via": "groups", "from_groups": in_org.groups })),
                now,
            )
            .await?;
            out.users.push(user);
        }
        let current = members::projects_from_groups(&mut *tx, org, user).await?;
        for (project, gives) in &in_projects {
            let presets = Gives::list(&gives.presets);
            let rights = Gives::list(&gives.rights);
            let models = gives.models();
            let had = current.iter().find(|m| m.project_id == *project);
            if had.is_some_and(|m| {
                m.group_presets == presets && m.group_rights == rights && m.group_models == models
            }) {
                continue;
            }
            members::set_project_from_groups(
                &mut *tx,
                *project,
                user,
                &presets,
                &rights,
                models.as_deref(),
            )
            .await?;
            system_event(
                tx,
                Some(org_id),
                if had.is_none() {
                    Action::ProjectMemberAdd
                } else {
                    Action::ProjectMemberRightsUpdate
                },
                Some(target.clone()),
                None,
                Some(json!({
                    "project": ProjectId::from_uuid(*project).to_string(),
                    "via": "groups",
                    "from_groups": gives.groups,
                })),
                now,
            )
            .await?;
            out.projects.push(*project);
            out.users.push(user);
        }
        for m in current
            .iter()
            .filter(|m| !in_projects.contains_key(&m.project_id))
        {
            if m.own {
                if !m.group_presets.is_empty()
                    || !m.group_rights.is_empty()
                    || m.group_models.is_some()
                {
                    members::set_project_from_groups(&mut *tx, m.project_id, user, &[], &[], None)
                        .await?;
                    out.projects.push(m.project_id);
                    out.users.push(user);
                }
                continue;
            }
            members::delete_project(&mut *tx, m.project_id, user).await?;
            let theirs = Whose::MemberOfProject {
                project: m.project_id,
                user,
            };
            let archived = keys::archive(tx, theirs, By::System(now)).await?;
            limits::delete_of_user(&mut *tx, org, Some(m.project_id), user).await?;
            system_event(
                tx,
                Some(org_id),
                Action::ProjectMemberRemove,
                Some(target.clone()),
                None,
                Some(json!({
                    "project": ProjectId::from_uuid(m.project_id).to_string(),
                    "archived_keys": archived.keys.len(),
                    "via": "groups",
                })),
                now,
            )
            .await?;
            out.archived.extend(archived);
            out.projects.push(m.project_id);
            out.users.push(user);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_values_are_trimmed_kept_once_and_bounded() {
        let long = "x".repeat(MAX_NAME + 1);
        let read = claim_values(&[
            " Platform-Team ".into(),
            "Platform-Team".into(),
            String::new(),
            "   ".into(),
            long,
            "平台团队".into(),
        ]);
        assert_eq!(read, ["Platform-Team", "平台团队"]);
        let many: Vec<String> = (0..MAX_CLAIMED + 5).map(|i| format!("g{i}")).collect();
        assert_eq!(claim_values(&many).len(), MAX_CLAIMED);
    }
}

//! An organization's groups: the same group whether its identity provider pushes it through SCIM,
//! a sign-in's group claim names it, or an admin makes it in Kaeso.
//!
//! A claim value names a group by its identity provider id (`external_id`), or, for a group SCIM
//! pushed without an `externalId`, by its name. A value no group has yet becomes a group of its
//! own, which SCIM takes over once it pushes a group with that id or name. A sign-in sets the
//! person's membership of the groups sign-ins manage to what its claim says; SCIM alone sets the
//! members of the groups it manages.

use std::collections::BTreeSet;

use kaeso_core::id::{GroupId, OrgId, UserId};
use kaeso_store::pg::groups as store;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::platform::audit::{Action, system_event};
use crate::platform::error::ApiResult;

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

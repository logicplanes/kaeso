use kaeso_core::id::{InviteId, OrgId, ProjectId, RoleId, UserId};
use kaeso_core::rights::OrgPreset;
use kaeso_store::StoreError;
use kaeso_store::pg::invites::{self, Invite};
use kaeso_store::pg::members::Grant;
use kaeso_store::pg::{members, projects, roles, users};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::orgs::org_grant;
use crate::platform::audit::Action;
use crate::platform::error::ApiError;
use crate::platform::orgs::invites::INVITE_LIFETIME;
use crate::state::AppState;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRole {
    pub project_id: ProjectId,
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<RoleId>,
}

impl ProjectRole {
    pub fn grant(&self) -> Grant {
        Grant {
            preset: self.preset.clone(),
            role_id: self.role_id.map(|r| r.uuid()),
            ..Grant::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepted {
    Joined { org: OrgId, revoked_others: u64 },
    Instance,
    Gone,
    AlreadyMember,
}

/// The organization role an invitation gives now, and its name: Member once the custom role it was
/// made with is gone.
async fn org_role(
    tx: &mut sqlx::PgConnection,
    org: OrgId,
    invite: &Invite,
) -> Result<(Grant, String), StoreError> {
    if let Some(id) = invite.org_role_id
        && let Some(role) = roles::get(&mut *tx, org.uuid(), id).await?
    {
        let grant = Grant {
            preset: "custom".into(),
            role_id: Some(id),
            ..Grant::default()
        };
        return Ok((grant, role.name));
    }
    let preset = invite
        .org_preset
        .as_deref()
        .and_then(|p| p.parse::<OrgPreset>().ok())
        .unwrap_or(OrgPreset::Member);
    Ok((org_grant(preset), preset.name().to_owned()))
}

pub async fn accept(
    tx: &mut sqlx::PgConnection,
    invite: &Invite,
    user: UserId,
    now: OffsetDateTime,
) -> Result<Accepted, StoreError> {
    if !invites::accept(&mut *tx, invite.id, user.uuid(), now).await? {
        return Ok(Accepted::Gone);
    }
    let Some(org) = invite.org_id.map(OrgId::from_uuid) else {
        return Ok(Accepted::Instance);
    };
    let (grant, _) = org_role(&mut *tx, org, invite).await?;
    // Never touch an existing member's roles: a stale invitation would restore what was taken away.
    if !members::insert_org(&mut *tx, org.uuid(), user.uuid(), &grant).await? {
        return Ok(Accepted::AlreadyMember);
    }
    let revoked_others =
        invites::revoke_others_for(&mut *tx, org.uuid(), &invite.email, invite.id, now).await?;
    let project_roles: Vec<ProjectRole> =
        serde_json::from_value(invite.project_roles.clone()).unwrap_or_default();
    for role in project_roles {
        if let Some(id) = role.role_id
            && roles::get(&mut *tx, org.uuid(), id.uuid()).await?.is_none()
        {
            continue;
        }
        let Some(project) = projects::get(&mut *tx, org.uuid(), role.project_id.uuid()).await?
        else {
            continue;
        };
        if project.archived_at.is_some() {
            continue;
        }
        members::insert_project(&mut *tx, project.id, user.uuid(), &role.grant()).await?;
    }
    Ok(Accepted::Joined {
        org,
        revoked_others,
    })
}

/// What `--org` means on the command line for the invitations that join no organization.
pub const TO_THE_INSTALL: &str = "none";

pub enum OperatorInvite {
    NotAnOrg,
    NoInvite,
    AlreadyMember(String),
    /// The organizations to choose from; `None` is the install itself.
    Several(Vec<Option<(OrgId, String)>>),
    Link {
        url: SecretString,
        email: String,
        /// The organization it joins and the role there; `None` for an invitation to the install.
        joins: Option<(String, String)>,
        expires_at: OffsetDateTime,
    },
}

/// A new link to an unanswered invitation, for `kaeso-instance user invite-link`: the one before
/// stops working, and the new one lasts as long as a new invitation and works once.
pub async fn operator_link(
    state: &AppState,
    email: &str,
    org: Option<&str>,
) -> Result<OperatorInvite, ApiError> {
    let wanted = match org {
        None => None,
        Some(TO_THE_INSTALL) => Some(None),
        Some(id) => match id.parse::<OrgId>() {
            Ok(id) => Some(Some(id.uuid())),
            Err(_) => return Ok(OperatorInvite::NotAnOrg),
        },
    };
    let Ok(email) = kaeso_core::email::normalize(email) else {
        return Ok(OperatorInvite::NoInvite);
    };
    let now = state.clock.now();
    let mut found = invites::unanswered_of(&state.pg, &email).await?;
    if let Some(wanted) = wanted {
        found.retain(|i| i.org_id == wanted);
    } else if found.iter().any(|i| i.expires_at > now) {
        found.retain(|i| i.expires_at > now);
    }
    if found.len() > 1 {
        return Ok(OperatorInvite::Several(
            found
                .into_iter()
                .map(|i| Some((OrgId::from_uuid(i.org_id?), i.org_name.unwrap_or_default())))
                .collect(),
        ));
    }
    let Some(invite) = found.pop() else {
        return Ok(OperatorInvite::NoInvite);
    };
    if let Some(org) = invite.org_id {
        super::orgs::ensure_changeable(&state.pg, org).await?;
        if let Some(user) = users::get_by_email(&state.pg, &invite.email).await?
            && members::get_org(&state.pg, org, user.id).await?.is_some()
        {
            return Ok(OperatorInvite::AlreadyMember(
                invite.org_name.unwrap_or_default(),
            ));
        }
    }
    let token = kaeso_crypto::random_token();
    let expires_at = now + INVITE_LIFETIME;
    let mut tx = state.pg.begin().await?;
    let hash = kaeso_core::secret::hash(&token);
    if !invites::renew(&mut *tx, invite.org_id, invite.id, &hash, expires_at).await? {
        return Ok(OperatorInvite::NoInvite);
    }
    let joins = match invite.org_id.map(OrgId::from_uuid) {
        Some(org) => {
            let Some(renewed) = invites::get(&mut *tx, invite.org_id, invite.id).await? else {
                return Ok(OperatorInvite::NoInvite);
            };
            let (_, role) = org_role(&mut tx, org, &renewed).await?;
            Some((invite.org_name.unwrap_or_default(), role))
        }
        None => None,
    };
    crate::platform::audit::system(
        &mut tx,
        invite.org_id.map(OrgId::from_uuid),
        if invite.org_id.is_some() {
            Action::InviteLink
        } else {
            Action::InstanceInviteLink
        },
        Some(("invite", InviteId::from_uuid(invite.id).to_string())),
        Some(serde_json::json!({ "email": invite.email })),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(OperatorInvite::Link {
        url: SecretString::from(format!("{}invite#token={token}", state.config.public_url)),
        email: invite.email,
        joins,
        expires_at,
    })
}

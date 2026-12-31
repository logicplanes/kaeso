use kaeso_core::id::UserId;
use kaeso_store::StoreError;
use kaeso_store::pg::key_lifecycle::Whose;
use kaeso_store::pg::tokens::{self, NewToken, TokenKind};
use kaeso_store::pg::{totp, users};

use kaeso_mail::Actor;

use crate::auth::sessions;
use crate::platform::audit::Action;
use crate::platform::error::ApiResult;
use crate::services::keys::{self, Archived, By};
use crate::services::mail_lang;
use crate::state::AppState;

/// What a change to an account leaves to do once its transaction committed. The changes below take
/// the transaction and never the state, so none of them can reach for a second connection or tell
/// anyone about a change that isn't stored yet.
#[derive(Debug, Default)]
#[must_use = "run it after the commit: caches still hold what ended, and an email may be waiting"]
pub struct AfterCommit {
    pub keys: Vec<uuid::Uuid>,
    archived: Archived,
    limited: Vec<uuid::Uuid>,
    ended: sessions::Ended,
    email: Option<kaeso_mail::Email>,
}

impl AfterCommit {
    pub async fn run(self, state: &AppState) {
        self.ended.forget(state).await;
        keys::forget(state, &self.keys).await;
        self.archived.forget(state).await;
        for project in &self.limited {
            crate::services::limits::forget(state, *project).await;
        }
        if let Some(email) = self.email {
            state.mailer.send(email);
        }
    }
}

/// Removes the second factor and ends every session; answers whether there was one to remove.
pub async fn reset_2fa<'a>(
    tx: &mut sqlx::PgConnection,
    user: UserId,
    by: impl Into<Actor<'a>>,
    at: time::OffsetDateTime,
    accept_language: Option<&str>,
) -> Result<(bool, AfterCommit), StoreError> {
    let ended = sessions::revoke_all_in(&mut *tx, user, None, at).await?;
    let had = totp::remove(&mut *tx, user.uuid()).await?;
    let email = match users::get(&mut *tx, user.uuid())
        .await?
        .and_then(|u| u.email)
    {
        Some(email) => {
            let lang = mail_lang::of_user(&mut *tx, user.uuid(), accept_language).await;
            Some(kaeso_mail::templates::two_factor_reset(lang, &email, by))
        }
        None => None,
    };
    Ok((
        had,
        AfterCommit {
            ended,
            email,
            ..AfterCommit::default()
        },
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorReset {
    UnknownEmail,
    Removed,
    NothingToRemove,
}

pub async fn operator_reset_2fa(
    state: &AppState,
    email: &str,
) -> Result<OperatorReset, crate::platform::error::ApiError> {
    let Some(user) = users::get_by_email(&state.pg, email).await? else {
        return Ok(OperatorReset::UnknownEmail);
    };
    let id = UserId::from_uuid(user.id);
    let mut tx = state.pg.begin().await?;
    let now = state.clock.now();
    let (had, after) = reset_2fa(&mut tx, id, Actor::Operator, now, None).await?;
    crate::platform::audit::system(
        &mut tx,
        None,
        Action::User2faReset,
        Some(("user", id.to_string())),
        None,
        now,
    )
    .await?;
    tx.commit().await?;
    after.run(state).await;
    Ok(if had {
        OperatorReset::Removed
    } else {
        OperatorReset::NothingToRemove
    })
}

pub const OPERATOR_LINK: &str = "operator";

pub enum OperatorSignIn {
    UnknownEmail,
    Deactivated,
    Link(secrecy::SecretString),
}

impl std::fmt::Debug for OperatorSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OperatorSignIn::UnknownEmail => f.write_str("UnknownEmail"),
            OperatorSignIn::Deactivated => f.write_str("Deactivated"),
            OperatorSignIn::Link(_) => f.write_str("Link(…)"),
        }
    }
}

/// An account as `kaeso-instance user list` prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub email: String,
    pub name: String,
    pub state: String,
    pub instance_admin: bool,
    pub two_factor: bool,
    pub created_at: time::OffsetDateTime,
}

/// The accounts an operator can sign in as, for `kaeso-instance user list`: deleted ones have no
/// address and are left out. `search` matches the address or name, as on the Users page.
pub async fn operator_list(
    state: &AppState,
    instance_admins: bool,
    search: Option<&str>,
) -> Result<Vec<Listed>, kaeso_store::StoreError> {
    const PAGE: i64 = 500;
    let mut found = Vec::new();
    let mut after = None;
    loop {
        let page = users::list(&state.pg, after, PAGE, search, None).await?;
        after = page.last().map(|u| u.id);
        let full = page.len() == usize::try_from(PAGE).unwrap_or(usize::MAX);
        found.extend(page.into_iter().filter(|u| {
            u.state != "deleted" && u.email.is_some() && (!instance_admins || u.is_instance_admin)
        }));
        if !full {
            break;
        }
    }
    let ids: Vec<_> = found.iter().map(|u| u.id).collect();
    let with_totp = kaeso_store::pg::totp::enabled_among(&state.pg, &ids).await?;
    Ok(found
        .into_iter()
        .map(|u| Listed {
            two_factor: with_totp.contains(&u.id),
            email: u.email.unwrap_or_default(),
            name: u.name.unwrap_or_default(),
            state: u.state,
            instance_admin: u.is_instance_admin,
            created_at: u.created_at,
        })
        .collect())
}

pub async fn operator_sign_in_link(
    state: &AppState,
    email: &str,
) -> Result<OperatorSignIn, crate::platform::error::ApiError> {
    let Ok(email) = kaeso_core::email::normalize(email) else {
        return Ok(OperatorSignIn::UnknownEmail);
    };
    let Some(user) = users::get_by_email(&state.pg, &email).await? else {
        return Ok(OperatorSignIn::UnknownEmail);
    };
    if user.state != "active" {
        return Ok(OperatorSignIn::Deactivated);
    }
    let id = UserId::from_uuid(user.id);
    let now = state.clock.now();
    let token = kaeso_crypto::random_token();
    let mut tx = state.pg.begin().await?;
    tokens::insert(
        &mut *tx,
        NewToken {
            kind: TokenKind::MagicLink,
            hash: &kaeso_core::secret::hash(&token),
            user_id: Some(user.id),
            email: user.email.as_deref(),
            data: serde_json::json!({ "issued_by": OPERATOR_LINK }),
            expires_at: now + crate::platform::auth::magic::LIFETIME,
        },
    )
    .await?;
    crate::platform::audit::system(
        &mut tx,
        None,
        Action::UserSignInLink,
        Some(("user", id.to_string())),
        None,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(OperatorSignIn::Link(secrecy::SecretString::from(format!(
        "{}auth/magic-link#token={token}",
        state.config.public_url
    ))))
}

pub enum OperatorPassword {
    UnknownEmail,
    Deactivated,
    PasswordsOff,
    /// The organization that manages the account requires its single sign-on.
    SsoOnly(String),
    Link(secrecy::SecretString),
}

/// A link to set a new password, for `kaeso-instance user password-link`: the same one the console
/// emails, and every earlier one stops working.
pub async fn operator_password_link(
    state: &AppState,
    email: &str,
) -> Result<OperatorPassword, crate::platform::error::ApiError> {
    if !state.config.auth.password {
        return Ok(OperatorPassword::PasswordsOff);
    }
    let Ok(email) = kaeso_core::email::normalize(email) else {
        return Ok(OperatorPassword::UnknownEmail);
    };
    let Some(user) = users::get_by_email(&state.pg, &email).await? else {
        return Ok(OperatorPassword::UnknownEmail);
    };
    if user.state != "active" {
        return Ok(OperatorPassword::Deactivated);
    }
    if let Some(manager) = crate::services::managed::of_address(&state.pg, &email).await?
        && manager.require_sso
    {
        return Ok(OperatorPassword::SsoOnly(manager.org_name));
    }
    let now = state.clock.now();
    let token = kaeso_crypto::random_token();
    let mut tx = state.pg.begin().await?;
    tokens::retire_all(&mut *tx, TokenKind::PasswordReset, Some(user.id), now).await?;
    tokens::insert(
        &mut *tx,
        NewToken {
            kind: TokenKind::PasswordReset,
            hash: &kaeso_core::secret::hash(&token),
            user_id: Some(user.id),
            email: user.email.as_deref(),
            data: serde_json::json!({ "issued_by": OPERATOR_LINK }),
            expires_at: now + crate::platform::auth::magic::LIFETIME,
        },
    )
    .await?;
    crate::platform::audit::system(
        &mut tx,
        None,
        Action::UserPasswordLink,
        Some(("user", UserId::from_uuid(user.id).to_string())),
        None,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(OperatorPassword::Link(secrecy::SecretString::from(
        format!(
            "{}auth/password-reset#token={token}",
            state.config.public_url
        ),
    )))
}

#[derive(Debug, thiserror::Error)]
pub enum LifecycleError {
    #[error("{0}")]
    LastHolder(String),
    #[error("{0}")]
    Store(#[from] StoreError),
}

impl From<LifecycleError> for crate::platform::error::ApiError {
    fn from(e: LifecycleError) -> Self {
        match e {
            LifecycleError::LastHolder(m) => crate::platform::error::ApiError::Conflict(m),
            LifecycleError::Store(e) => e.into(),
        }
    }
}

pub const LAST_INSTANCE_ADMIN: &str =
    "This is the last instance admin; make someone else an instance admin first.";

pub async fn ensure_not_last_instance_admin(
    tx: &mut sqlx::PgConnection,
    user: UserId,
) -> Result<(), LifecycleError> {
    users::lock_instance_admins(&mut *tx).await?;
    let admin = users::get(&mut *tx, user.uuid())
        .await?
        .is_some_and(|u| u.is_instance_admin && u.state == "active");
    if admin && users::count_instance_admins(&mut *tx).await? <= 1 {
        return Err(LifecycleError::LastHolder(LAST_INSTANCE_ADMIN.to_owned()));
    }
    Ok(())
}

async fn ensure_not_last_owner(
    tx: &mut sqlx::PgConnection,
    user: UserId,
    doing: &str,
) -> Result<(), LifecycleError> {
    kaeso_store::pg::members::lock_owners_of_user(&mut *tx, user.uuid()).await?;
    let orgs = kaeso_store::pg::members::orgs_where_last_owner(&mut *tx, user.uuid()).await?;
    if orgs.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = orgs.into_iter().map(|(_, n)| n).collect();
    Err(LifecycleError::LastHolder(format!(
        "Transfer ownership of {} before you {doing}.",
        names.join(", ")
    )))
}

pub async fn deactivate(
    tx: &mut sqlx::PgConnection,
    user: UserId,
    at: time::OffsetDateTime,
    accept_language: Option<&str>,
) -> Result<AfterCommit, LifecycleError> {
    ensure_not_last_instance_admin(&mut *tx, user).await?;
    users::set_state(&mut *tx, user.uuid(), "deactivated").await?;
    let keys =
        kaeso_store::pg::key_lifecycle::disable_for_deactivation(&mut *tx, user.uuid(), at).await?;
    let ended = sessions::revoke_all_in(&mut *tx, user, None, at).await?;
    let email = match users::get(&mut *tx, user.uuid())
        .await?
        .and_then(|u| u.email)
    {
        Some(email) => {
            let lang = mail_lang::of_user(&mut *tx, user.uuid(), accept_language).await;
            Some(kaeso_mail::templates::account_deactivated(lang, &email))
        }
        None => None,
    };
    Ok(AfterCommit {
        keys,
        ended,
        email,
        ..AfterCommit::default()
    })
}

pub async fn reactivate(
    tx: &mut sqlx::PgConnection,
    user: UserId,
) -> Result<Vec<uuid::Uuid>, LifecycleError> {
    users::set_state(&mut *tx, user.uuid(), "active").await?;
    Ok(kaeso_store::pg::key_lifecycle::enable_after_reactivation(&mut *tx, user.uuid()).await?)
}

pub async fn delete(
    tx: &mut sqlx::PgConnection,
    user: UserId,
    by: By<'_>,
) -> ApiResult<AfterCommit> {
    let at = by.at();
    ensure_not_last_owner(&mut *tx, user, "delete the account").await?;
    ensure_not_last_instance_admin(&mut *tx, user).await?;
    // In this transaction, which deletes rows that ending the sessions changes: another connection
    // would wait for them, and this one for it.
    let ended = sessions::revoke_all_in(&mut *tx, user, None, at).await?;
    // Deleting the memberships waits for a key being created meanwhile, so archiving after it
    // catches that key too.
    kaeso_store::pg::members::delete_all_of_user(&mut *tx, user.uuid()).await?;
    let archived = keys::archive(tx, Whose::User(user.uuid()), by).await?;
    let limited = kaeso_store::pg::limits::delete_all_of_user(&mut *tx, user.uuid()).await?;
    kaeso_store::pg::key_provisions::withdraw_of_user(&mut *tx, user.uuid(), at).await?;
    kaeso_store::pg::notifications::forget_user(&mut *tx, user.uuid()).await?;
    kaeso_store::pg::announcements::forget_user(&mut *tx, user.uuid()).await?;
    totp::remove(&mut *tx, user.uuid()).await?;
    kaeso_store::pg::tokens::delete_of_user(&mut *tx, user.uuid()).await?;
    if let Some(avatar) = users::delete_personal_data(&mut *tx, user.uuid(), at).await? {
        kaeso_store::pg::avatars::delete_if_unused(&mut *tx, &avatar).await?;
    }
    Ok(AfterCommit {
        archived,
        limited,
        ended,
        ..AfterCommit::default()
    })
}

pub async fn ensure_can_leave(
    tx: &mut sqlx::PgConnection,
    org: uuid::Uuid,
    user: UserId,
) -> Result<(), LifecycleError> {
    let orgs = kaeso_store::pg::members::orgs_where_last_owner(&mut *tx, user.uuid()).await?;
    if orgs.iter().any(|(id, _)| *id == org) {
        return Err(LifecycleError::LastHolder(
            "You are this organization's last owner; transfer ownership before leaving.".into(),
        ));
    }
    Ok(())
}

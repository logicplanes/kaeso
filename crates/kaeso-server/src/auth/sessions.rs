use std::net::IpAddr;
use std::sync::Arc;

use kaeso_core::id::{SessionId, UserId};
use kaeso_core::secret;
use kaeso_crypto::random_token;
use kaeso_store::StoreError;
use kaeso_store::pg::sessions::{self, NewSession, SessionRow, Touch};
use kaeso_store::pg::tokens::{self, TokenKind};
use time::{Duration, OffsetDateTime};

use crate::cache::hex;
use crate::state::AppState;

pub const IDLE_LIFETIME: Duration = Duration::days(7);
pub const ABSOLUTE_LIFETIME: Duration = Duration::days(30);
pub const RECENT_SIGN_IN: Duration = Duration::minutes(15);
const TOUCH_EVERY: Duration = Duration::seconds(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Password,
    MagicLink,
    Oidc,
    Setup,
    Signup,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Password => "password",
            Method::MagicLink => "magic_link",
            Method::Oidc => "oidc",
            Method::Setup => "setup",
            Method::Signup => "signup",
        }
    }

    pub fn parse(stored: &str) -> Option<Method> {
        [
            Method::Password,
            Method::MagicLink,
            Method::Oidc,
            Method::Setup,
            Method::Signup,
        ]
        .into_iter()
        .find(|m| m.as_str() == stored)
    }
}

#[derive(Clone, Debug)]
pub struct SignIn {
    pub user_id: UserId,
    pub method: Method,
    pub second_factor: bool,
    pub oidc_org: Option<uuid::Uuid>,
    pub signed_in_at: OffsetDateTime,
    pub ip: Option<IpAddr>,
    pub user_agent: Option<String>,
}

#[derive(Debug)]
pub struct Created {
    pub token: secrecy::SecretString,
    pub id: SessionId,
    pub expires_at: OffsetDateTime,
}

pub async fn create(
    db: &mut sqlx::PgConnection,
    now: OffsetDateTime,
    s: &SignIn,
) -> Result<Created, StoreError> {
    create_until(db, now, s, now + ABSOLUTE_LIFETIME).await
}

pub async fn create_until(
    db: &mut sqlx::PgConnection,
    now: OffsetDateTime,
    s: &SignIn,
    expires_at: OffsetDateTime,
) -> Result<Created, StoreError> {
    let expires_at = expires_at.min(now + ABSOLUTE_LIFETIME);
    let token = random_token();
    let hash = secret::hash(&token);
    let id = SessionId::new();
    let signed_in_at = s.signed_in_at.min(now);
    sessions::insert(
        &mut *db,
        &NewSession {
            id: id.uuid(),
            token_hash: &hash,
            user_id: s.user_id.uuid(),
            method: s.method.as_str(),
            second_factor: s.second_factor,
            oidc_org_id: s.oidc_org,
            signed_in_at,
            now,
            expires_at,
            ip: s.ip,
            user_agent: s.user_agent.as_deref(),
        },
    )
    .await?;
    kaeso_store::pg::users::signed_in(&mut *db, s.user_id.uuid(), signed_in_at).await?;
    Ok(Created {
        token: secrecy::SecretString::from(token),
        id,
        expires_at,
    })
}

pub async fn authenticate(
    state: &AppState,
    token: &str,
) -> Result<Option<Arc<SessionRow>>, StoreError> {
    let hash = secret::hash(token);
    let key = hex(&hash);
    let pg = state.pg.clone();
    let Some(row) = state
        .caches
        .sessions
        .get_or_refresh(&key, move || async move {
            // Every signed-in request starts here; a plain read, so it goes again on another
            // connection when a failover broke the first.
            match sessions::get_by_hash(&pg, &hash).await {
                Err(e) if e.lost_connection() => sessions::get_by_hash(&pg, &hash).await,
                found => found,
            }
        })
        .await?
    else {
        return Ok(None);
    };
    let now = state.clock.now();
    if row.user_state != "active"
        || now >= row.expires_at
        || now - row.last_used_at >= IDLE_LIFETIME
    {
        return Ok(None);
    }
    if now - row.last_used_at >= TOUCH_EVERY {
        // Writing the touched row back could land after a revocation's invalidation and cache
        // the revoked session again, so the next request reads the touched row from PostgreSQL.
        match sessions::touch(&state.pg, row.id, now).await? {
            Touch::Touched => state.caches.sessions.invalidate(&key).await,
            Touch::Ended => {
                state.caches.sessions.invalidate(&key).await;
                return Ok(None);
            }
            Touch::Recent => {}
        }
    }
    Ok(Some(row))
}

pub async fn forget(state: &AppState, hashes: &[Vec<u8>]) {
    for h in hashes {
        state.caches.sessions.invalidate(&hex(h)).await;
    }
}

pub async fn revoke(state: &AppState, user: UserId, id: SessionId) -> Result<bool, StoreError> {
    let hash = sessions::revoke(&state.pg, user.uuid(), id.uuid(), state.clock.now()).await?;
    if let Some(h) = &hash {
        forget(state, std::slice::from_ref(h)).await;
    }
    Ok(hash.is_some())
}

pub async fn replace(state: &AppState, user: UserId, id: SessionId) -> Result<bool, StoreError> {
    let hash = sessions::replace(&state.pg, user.uuid(), id.uuid(), state.clock.now()).await?;
    if let Some(h) = &hash {
        forget(state, std::slice::from_ref(h)).await;
    }
    Ok(hash.is_some())
}

pub async fn was_replaced(state: &AppState, token: &str) -> Result<bool, StoreError> {
    sessions::is_replaced(&state.pg, &secret::hash(token)).await
}

pub async fn revoke_all(
    state: &AppState,
    user: UserId,
    keep: Option<SessionId>,
) -> Result<usize, StoreError> {
    let mut tx = state.pg.begin().await?;
    let ended = revoke_all_in(&mut tx, user, keep, state.clock.now()).await?;
    tx.commit().await?;
    ended.forget(state).await;
    Ok(ended.sessions.len())
}

/// What ending a user's sessions ended, to drop from the caches once the transaction committed.
#[derive(Debug, Default)]
pub struct Ended {
    pub sessions: Vec<Vec<u8>>,
    pub agents: i64,
    pub portal_grants: Vec<uuid::Uuid>,
}

impl Ended {
    pub async fn forget(&self, state: &AppState) {
        forget(state, &self.sessions).await;
        for grant in &self.portal_grants {
            crate::portal::auth::forget_grant(state, *grant).await;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty() && self.agents == 0 && self.portal_grants.is_empty()
    }

    pub fn counts(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut counts = serde_json::Map::new();
        counts.insert("sessions_ended".into(), self.sessions.len().into());
        counts.insert("agents_ended".into(), self.agents.into());
        counts.insert(
            "portal_grants_ended".into(),
            self.portal_grants.len().into(),
        );
        counts
    }
}

// An agent or portal grant carries the sign-in it was approved from, so whatever stops trusting
// that sign-in ends them with its sessions.
pub async fn revoke_sso_in(
    tx: &mut sqlx::PgConnection,
    org: uuid::Uuid,
    user: Option<uuid::Uuid>,
    now: OffsetDateTime,
) -> Result<Ended, StoreError> {
    Ok(Ended {
        sessions: sessions::revoke_sso(&mut *tx, org, user, now).await?,
        agents: kaeso_store::pg::agents::revoke_sso(&mut *tx, org, user, now).await?,
        portal_grants: kaeso_store::pg::portal_grants::revoke_sso(&mut *tx, org, user, now).await?,
    })
}

pub async fn revoke_other_sign_ins_in(
    tx: &mut sqlx::PgConnection,
    domains: &[String],
    keep: Option<SessionId>,
    now: OffsetDateTime,
) -> Result<Ended, StoreError> {
    Ok(Ended {
        sessions: sessions::revoke_other_sign_ins_at(
            &mut *tx,
            domains,
            keep.map(|k| k.uuid()),
            now,
        )
        .await?,
        agents: kaeso_store::pg::agents::revoke_other_sign_ins_at(&mut *tx, domains, now).await?,
        portal_grants: kaeso_store::pg::portal_grants::revoke_other_sign_ins_at(
            &mut *tx, domains, now,
        )
        .await?,
    })
}

pub async fn revoke_all_in(
    tx: &mut sqlx::PgConnection,
    user: UserId,
    keep: Option<SessionId>,
    now: OffsetDateTime,
) -> Result<Ended, StoreError> {
    let sessions = sessions::revoke_all(&mut *tx, user.uuid(), keep.map(|k| k.uuid()), now).await?;
    for kind in [TokenKind::EmailChange, TokenKind::EmailChangeCancel] {
        tokens::retire_all(&mut *tx, kind, Some(user.uuid()), now).await?;
    }
    let mut agents = 0;
    let mut portal_grants = Vec::new();
    if keep.is_none() {
        agents = kaeso_store::pg::agents::revoke_of_user(&mut *tx, user.uuid(), now).await?;
        portal_grants =
            kaeso_store::pg::portal_grants::revoke_of_user(&mut *tx, user.uuid(), now).await?;
    }
    Ok(Ended {
        sessions,
        agents,
        portal_grants,
    })
}

pub async fn refresh_user(state: &AppState, user: UserId) -> Result<(), StoreError> {
    let hashes = sessions::hashes_for_user(&state.pg, user.uuid()).await?;
    forget(state, &hashes).await;
    Ok(())
}

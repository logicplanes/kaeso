use kaeso_core::id::OrgId;
use kaeso_store::pg::{oidc, saml as store};
use time::{Duration, OffsetDateTime};

use crate::auth::saml::{self, IdpMetadata};
use crate::jobs::{JobError, Ran};
use crate::platform::audit::Action;
use crate::platform::error::ApiResult;
use crate::state::AppState;

/// How often the job reads a connection's metadata address again.
pub const EVERY: Duration = Duration::hours(6);
/// How soon after the last read an answer whose signature doesn't verify reads it again.
pub const AFTER_FAILURE: Duration = Duration::minutes(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refreshed {
    /// Read; the sign-in address and the certificates are as stored.
    Same,
    /// Read, and the sign-in address or the certificates changed.
    Changed,
    /// Not read: the connection has no metadata address, or it was read since `not_since`.
    Skipped,
    /// The address couldn't be read or names another provider; the stored metadata stays.
    Failed,
}

/// Where the browser may be sent: https, or plain http where the metadata itself came over http
/// (a private network alone, see `oidc::fetch`), on an install that allows private networks, or
/// on a local development install.
pub fn sign_in_page_allowed(state: &AppState, metadata_url: Option<&str>, sso_url: &str) -> bool {
    let plain_metadata = metadata_url.is_some_and(|u| u.starts_with("http://"));
    url::Url::parse(sso_url).is_ok_and(|u| {
        u.scheme() == "https"
            || (u.scheme() == "http"
                && (plain_metadata
                    || state.config.auth.oidc_allow_private_networks
                    || state.config.is_local_development()))
    })
}

fn fingerprints(certificates: &[String]) -> Vec<String> {
    certificates
        .iter()
        .filter_map(|c| saml::Certificate::parse(c).ok())
        .map(|c| c.sha256)
        .collect()
}

/// Reads the connection's metadata address again unless it was read at or after `not_since`,
/// and takes the provider's new sign-in address and certificates. A metadata document that
/// names another entity id is a different provider, which only an admin may switch to.
pub async fn refresh(
    state: &AppState,
    org: OrgId,
    not_since: OffsetDateTime,
) -> ApiResult<Refreshed> {
    let due = |s: &store::Settings| {
        s.metadata_url.is_some() && s.metadata_checked_at.is_some_and(|at| at < not_since)
    };
    let Some(settings) = store::get(&state.pg, org.uuid()).await?.filter(due) else {
        return Ok(Refreshed::Skipped);
    };
    let Some(address) = settings.metadata_url.clone() else {
        return Ok(Refreshed::Skipped);
    };
    let read = saml::fetch_idp_metadata(state.config.auth.oidc_allow_private_networks, &address)
        .await
        .map_err(|e| e.to_string())
        .and_then(|m| {
            if sign_in_page_allowed(state, Some(&address), &m.sso_url) {
                Ok(m)
            } else {
                Err("the sign-in address isn't https".to_owned())
            }
        });
    let now = state.clock.now();
    let mut tx = state.pg.begin().await?;
    let connection = oidc::lock_pointer(&mut *tx, org.uuid()).await?;
    let Some(locked) = store::lock(&mut *tx, org.uuid())
        .await?
        .filter(|s| due(s) && s.metadata_url.as_deref() == Some(address.as_str()))
    else {
        return Ok(Refreshed::Skipped);
    };
    let Some(connection) = connection.filter(|c| c.protocol == oidc::SAML) else {
        return Ok(Refreshed::Skipped);
    };
    let metadata: IdpMetadata = match read {
        Ok(m) if m.entity_id == connection.issuer => m,
        outcome => {
            let reason = match outcome {
                Ok(m) => format!("the metadata names the entity id {}", m.entity_id),
                Err(e) => e,
            };
            tracing::warn!(%org, error = %reason, "SAML metadata not refreshed");
            store::record_check(&mut *tx, org.uuid(), now).await?;
            tx.commit().await?;
            return Ok(Refreshed::Failed);
        }
    };
    let certificates: Vec<String> = metadata
        .certificates
        .into_iter()
        .map(|c| c.der_base64)
        .collect();
    let changed = metadata.sso_url != locked.sso_url || certificates != locked.certificates;
    store::record_read(&mut *tx, org.uuid(), &metadata.sso_url, &certificates, now).await?;
    if changed {
        crate::platform::audit::system_change(
            &mut tx,
            Some(org),
            Action::SecuritySsoUpdate,
            Some(("org", org.to_string())),
            Some(serde_json::json!({ "saml": {
                "sso_url": locked.sso_url,
                "certificates": fingerprints(&locked.certificates),
            } })),
            Some(serde_json::json!({ "by": "metadata", "saml": {
                "sso_url": metadata.sso_url,
                "certificates": fingerprints(&certificates),
                "metadata_url": address,
            } })),
            now,
        )
        .await?;
    }
    tx.commit().await?;
    if changed {
        tracing::info!(%org, "SAML metadata refreshed with a new sign-in address or certificates");
    }
    Ok(if changed {
        Refreshed::Changed
    } else {
        Refreshed::Same
    })
}

pub async fn run(state: AppState) -> Result<Ran, JobError> {
    let now = state.clock.now();
    let due = store::checked_before(&state.pg, now - EVERY).await?;
    let (mut changed, mut failed) = (0, 0);
    for org in &due {
        match refresh(&state, OrgId::from_uuid(*org), now - EVERY).await {
            Ok(Refreshed::Changed) => changed += 1,
            Ok(Refreshed::Failed) => failed += 1,
            Ok(Refreshed::Same | Refreshed::Skipped) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(Ran::of(
        format!("{} read, {changed} changed, {failed} failed", due.len()),
        !due.is_empty(),
    ))
}

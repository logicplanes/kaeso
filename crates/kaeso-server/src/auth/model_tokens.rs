use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kaeso_core::id::ProjectId;
use kaeso_core::rights::ProjectRight;
use kaeso_store::pg::{keys::KeyAuth, model_tokens};
use openidconnect::core::{
    CoreJsonWebKey, CoreJsonWebKeySet, CoreJsonWebKeyType, CoreJwsSigningAlgorithm,
};
use openidconnect::{JsonWebKey, JsonWebKeyAlgorithm, JsonWebKeyUse, JwsSigningAlgorithm};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

use super::{keys, oidc};
use crate::state::AppState;

const CLOCK_SKEW: i64 = 30;
const REFRESH_INTERVAL: time::Duration = time::Duration::minutes(1);
const MAX_KEY_AGE: time::Duration = time::Duration::minutes(10);
// While the identity provider can't be reached, keys it served this recently still verify, so a
// short outage of the IdP doesn't stop chats; a key it stopped serving is refused once it answers.
const MAX_STALE_AGE: time::Duration = time::Duration::hours(1);

#[derive(Debug)]
pub enum Refused {
    Invalid,
    /// Several projects take the token and the request named none.
    Ambiguous,
    Expired,
    Member,
    Client,
    Address(keys::Blocked),
    Unavailable,
}

impl From<kaeso_store::StoreError> for Refused {
    fn from(error: kaeso_store::StoreError) -> Self {
        tracing::error!(%error, "identity provider token lookup failed");
        Self::Unavailable
    }
}

#[derive(Deserialize)]
struct Header {
    alg: CoreJwsSigningAlgorithm,
    kid: String,
    typ: Option<String>,
    crit: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

impl Audience {
    fn as_slice(&self) -> &[String] {
        match self {
            Self::One(audience) => std::slice::from_ref(audience),
            Self::Many(audiences) => audiences,
        }
    }
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    aud: Audience,
    exp: i64,
    nbf: Option<i64>,
    token_use: Option<String>,
    typ: Option<String>,
    nonce: Option<String>,
    at_hash: Option<String>,
    scope: Option<String>,
    scp: Option<Audience>,
    azp: Option<serde_json::Value>,
    appid: Option<serde_json::Value>,
    client_id: Option<serde_json::Value>,
    cid: Option<serde_json::Value>,
}

impl Claims {
    fn within_lifetime(&self, now: OffsetDateTime) -> bool {
        let now = now.unix_timestamp();
        self.exp > now - CLOCK_SKEW
            && self
                .nbf
                .is_none_or(|nbf| nbf <= now + CLOCK_SKEW && nbf < self.exp)
    }

    // The app a token was issued to: `azp` in OpenID Connect and Entra ID's v2 tokens, `appid`
    // in Entra ID's v1 tokens, `client_id` in RFC 9068 and `cid` in Okta's. A token that names
    // none, or one the entry doesn't list, is no listed app's.
    fn issued_to_one_of(&self, clients: &[String]) -> bool {
        let mut named = [&self.azp, &self.appid, &self.client_id, &self.cid]
            .into_iter()
            .flatten()
            .peekable();
        named.peek().is_some()
            && named.all(|claim| {
                claim
                    .as_str()
                    .is_some_and(|id| clients.iter().any(|client| client == id))
            })
    }

    fn is_access_token(&self, typ: Option<&str>) -> bool {
        // RFC 9068 uses at+jwt. Some providers mark access tokens in the claims instead.
        typ.is_some_and(|typ| {
            ["at+jwt", "application/at+jwt"]
                .iter()
                .any(|t| typ.eq_ignore_ascii_case(t))
        }) || self.token_use.as_deref() == Some("access")
            || self
                .typ
                .as_deref()
                .is_some_and(|typ| typ.eq_ignore_ascii_case("bearer"))
            || self
                .scope
                .as_deref()
                .is_some_and(|scope| !scope.trim().is_empty())
            || self.scp.as_ref().is_some_and(|scopes| {
                scopes
                    .as_slice()
                    .iter()
                    .any(|scope| !scope.trim().is_empty())
            })
    }
}

fn asymmetric(alg: &CoreJwsSigningAlgorithm) -> bool {
    matches!(
        alg.key_type(),
        Some(
            CoreJsonWebKeyType::RSA
                | CoreJsonWebKeyType::EllipticCurve
                | CoreJsonWebKeyType::OctetKeyPair
        )
    )
}

pub fn continuity_id(entry: Uuid, member: Uuid) -> Option<Uuid> {
    let hash = Sha256::new()
        .chain_update(b"kaeso identity provider token continuity")
        .chain_update(entry.as_bytes())
        .chain_update(member.as_bytes())
        .finalize();
    hash.as_slice()
        .first_chunk::<16>()
        .map(|bytes| uuid::Builder::from_custom_bytes(*bytes).into_uuid())
}

struct Token<'a> {
    message: &'a [u8],
    signature: Vec<u8>,
    header: Header,
    claims: Claims,
}

impl<'a> Token<'a> {
    fn parse(value: &'a str, now: OffsetDateTime) -> Result<Self, Refused> {
        if value.len() > 16_384 {
            return Err(Refused::Invalid);
        }
        let (message, signature) = value.rsplit_once('.').ok_or(Refused::Invalid)?;
        let (header, claims) = message.split_once('.').ok_or(Refused::Invalid)?;
        let header: Header = from_segment(header)?;
        let claims: Claims = from_segment(claims)?;
        if !asymmetric(&header.alg)
            || header.crit.is_some()
            || header.kid.is_empty()
            || header.typ.as_ref().is_some_and(|typ| {
                !["JWT", "at+jwt", "application/at+jwt"]
                    .iter()
                    .any(|supported| typ.eq_ignore_ascii_case(supported))
            })
            || !claims.is_access_token(header.typ.as_deref())
            || claims.sub.is_empty()
            || claims.aud.as_slice().is_empty()
            || claims
                .token_use
                .as_deref()
                .is_some_and(|usage| usage != "access")
            || claims
                .typ
                .as_ref()
                .is_some_and(|typ| typ.eq_ignore_ascii_case("id"))
            || claims.nonce.is_some()
            || claims.at_hash.is_some()
        {
            return Err(Refused::Invalid);
        }
        if !claims.within_lifetime(now) {
            return Err(Refused::Expired);
        }
        Ok(Self {
            message: message.as_bytes(),
            signature: URL_SAFE_NO_PAD
                .decode(signature)
                .map_err(|_| Refused::Invalid)?,
            header,
            claims,
        })
    }
}

fn from_segment<T: serde::de::DeserializeOwned>(segment: &str) -> Result<T, Refused> {
    let bytes = URL_SAFE_NO_PAD
        .decode(segment)
        .map_err(|_| Refused::Invalid)?;
    serde_json::from_slice(&bytes).map_err(|_| Refused::Invalid)
}

#[derive(Debug, Default)]
struct CachedKeys {
    // The key set and when it was fetched.
    keys: Option<(OffsetDateTime, Arc<CoreJsonWebKeySet>)>,
    next_refresh: Option<OffsetDateTime>,
    failed: bool,
}

impl CachedKeys {
    fn within(
        &self,
        age: time::Duration,
        now: OffsetDateTime,
        kid: &str,
    ) -> Option<Arc<CoreJsonWebKeySet>> {
        self.keys
            .as_ref()
            .filter(|(fetched, keys)| {
                *fetched + age > now && keys.keys().iter().any(|key| has_id(key, kid))
            })
            .map(|(_, keys)| keys.clone())
    }

    fn current(&self, now: OffsetDateTime, kid: &str) -> Option<Arc<CoreJsonWebKeySet>> {
        self.within(MAX_KEY_AGE, now, kid)
    }

    fn stale(&self, now: OffsetDateTime, kid: &str) -> Option<Arc<CoreJsonWebKeySet>> {
        self.within(MAX_STALE_AGE, now, kid)
    }
}

#[derive(Debug, Default)]
struct IssuerCache {
    cached: RwLock<CachedKeys>,
    refresh: Mutex<()>,
}

#[derive(Debug)]
pub struct Jwks {
    issuers: moka::future::Cache<String, Arc<IssuerCache>>,
}

impl Default for Jwks {
    fn default() -> Self {
        Self {
            issuers: moka::future::Cache::builder()
                .max_capacity(256)
                .time_to_idle(Duration::from_secs(900))
                .build(),
        }
    }
}

impl Jwks {
    async fn get(
        &self,
        state: &AppState,
        issuer: &str,
        kid: &str,
    ) -> Result<Arc<CoreJsonWebKeySet>, Refused> {
        let cache = self
            .issuers
            .get_with(issuer.to_owned(), async {
                Arc::new(IssuerCache::default())
            })
            .await;
        if let Some(keys) = cache.cached.read().await.current(state.clock.now(), kid) {
            return Ok(keys);
        }
        let _refresh = match cache.refresh.try_lock() {
            Ok(refresh) => refresh,
            Err(_) => {
                // Another request is asking the provider; keys from the past hour that know this
                // kid answer now instead of waiting on a provider that may be slow.
                if let Some(keys) = cache.cached.read().await.stale(state.clock.now(), kid) {
                    return Ok(keys);
                }
                cache.refresh.lock().await
            }
        };
        let now = state.clock.now();
        {
            let cached = cache.cached.read().await;
            if let Some(keys) = cached.current(now, kid) {
                return Ok(keys);
            }
            if cached.next_refresh.is_some_and(|after| after > now) {
                return match cached.stale(now, kid) {
                    Some(keys) if cached.failed => Ok(keys),
                    _ if cached.failed => Err(Refused::Unavailable),
                    _ => Err(Refused::Invalid),
                };
            }
        }
        {
            let mut cached = cache.cached.write().await;
            cached.next_refresh = Some(now + REFRESH_INTERVAL);
            cached.failed = true;
        }
        // An unknown kid must never keep requests with known signing keys behind an IdP call.
        let fetch = oidc::discover(issuer, state.config.auth.oidc_allow_private_networks).await;
        let mut cached = cache.cached.write().await;
        match fetch {
            Ok(metadata) => {
                let keys = Arc::new(metadata.jwks().clone());
                cached.keys = Some((state.clock.now(), keys.clone()));
                cached.failed = false;
                Ok(keys)
            }
            Err(error) => {
                let stale = cached.stale(state.clock.now(), kid);
                tracing::warn!(
                    %error,
                    stale = stale.is_some(),
                    "could not refresh the identity provider's signing keys"
                );
                stale.ok_or(Refused::Unavailable)
            }
        }
    }
}

fn has_id(key: &CoreJsonWebKey, kid: &str) -> bool {
    key.key_id().is_some_and(|id| id.as_str() == kid)
}

fn verify(keys: &CoreJsonWebKeySet, token: &Token<'_>) -> Result<(), Refused> {
    let mut keys = keys.keys().iter().filter(|key| {
        has_id(key, &token.header.kid)
            && key.key_use().is_none_or(JsonWebKeyUse::allows_signature)
            && match key.signing_alg() {
                JsonWebKeyAlgorithm::Algorithm(alg) => alg == &token.header.alg,
                // Entra publishes RSA keys without an alg, and `alg` is optional in a JWK. The
                // token's asymmetric alg must then fit the key's type; the signature check holds
                // an EC key to its curve.
                JsonWebKeyAlgorithm::Unspecified => {
                    token.header.alg.key_type().as_ref() == Some(key.key_type())
                }
                JsonWebKeyAlgorithm::Unsupported => false,
            }
    });
    let key = keys.next().ok_or(Refused::Invalid)?;
    if keys.next().is_some() {
        return Err(Refused::Invalid);
    }
    key.verify_signature(&token.header.alg, token.message, &token.signature)
        .map_err(|_| Refused::Invalid)
}

/// Checks a member's token for `project`, or, without one, for the one project whose entry takes
/// tokens from its issuer for its audience.
pub async fn authenticate(
    state: &AppState,
    project: Option<&str>,
    bearer: &str,
    client: Option<IpAddr>,
) -> Result<KeyAuth, Refused> {
    let project = project
        .map(|p| {
            p.parse::<ProjectId>()
                .map(|id| id.uuid())
                .or_else(|_| uuid::Uuid::parse_str(p))
                .map_err(|_| Refused::Invalid)
        })
        .transpose()?;
    let token = Token::parse(bearer, state.clock.now())?;
    let claims = &token.claims;
    let found = match project {
        Some(project) => {
            model_tokens::candidate(&state.pg, project, &claims.iss, claims.aud.as_slice()).await?
        }
        None => {
            model_tokens::inferred(&state.pg, &claims.iss, &claims.sub, claims.aud.as_slice())
                .await?
        }
    };
    let entry = match found {
        model_tokens::Found::One(entry) => entry,
        model_tokens::Found::None => return Err(Refused::Invalid),
        model_tokens::Found::Several => return Err(Refused::Ambiguous),
    };
    let jwks = state
        .model_token_jwks
        .get(state, &claims.iss, &token.header.kid)
        .await?;
    verify(&jwks, &token)?;
    if !claims.within_lifetime(state.clock.now()) {
        return Err(Refused::Expired);
    }
    if !entry.clients.is_empty() && !claims.issued_to_one_of(&entry.clients) {
        return Err(Refused::Client);
    }
    let key = model_tokens::member(
        &state.pg,
        entry.id,
        &claims.iss,
        &claims.sub,
        claims.aud.as_slice(),
    )
    .await?
    .ok_or(Refused::Member)?;
    if !keys::project_rights(&key).contains(ProjectRight::ApiRequest) {
        return Err(Refused::Member);
    }
    keys::check_project_address(&key, client).map_err(|refused| match refused {
        keys::Refusal::Address(blocked) => Refused::Address(blocked),
        _ => Refused::Invalid,
    })?;
    keys::touch(state, key.id, key.last_used_at, state.clock.now(), false).await;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use CoreJwsSigningAlgorithm::*;

    #[test]
    fn only_asymmetric_algorithms_can_verify_model_tokens() {
        for alg in [
            HmacSha256,
            HmacSha384,
            HmacSha512,
            CoreJwsSigningAlgorithm::None,
        ] {
            assert!(!asymmetric(&alg));
        }
        for alg in [
            RsaSsaPkcs1V15Sha256,
            RsaSsaPssSha256,
            EcdsaP256Sha256,
            EdDsa,
        ] {
            assert!(asymmetric(&alg));
        }
    }

    #[test]
    fn a_token_is_a_listed_apps_only_when_every_client_claim_names_one() {
        let claims = |extra: serde_json::Value| -> Claims {
            let mut claims = serde_json::json!({ "iss": "i", "sub": "s", "aud": "a", "exp": 1 });
            for (name, value) in extra.as_object().unwrap() {
                claims[name] = value.clone();
            }
            serde_json::from_value(claims).unwrap()
        };
        let listed = ["open-webui".to_owned(), "notebooks".to_owned()];
        for name in ["azp", "appid", "client_id", "cid"] {
            assert!(
                claims(serde_json::json!({ name: "open-webui" })).issued_to_one_of(&listed),
                "{name}"
            );
            assert!(
                !claims(serde_json::json!({ name: "other-app" })).issued_to_one_of(&listed),
                "{name}"
            );
        }
        for refused in [
            serde_json::json!({}),
            serde_json::json!({ "azp": "open-webui", "client_id": "other-app" }),
            serde_json::json!({ "azp": ["open-webui"] }),
            serde_json::json!({ "azp": "Open-WebUI" }),
        ] {
            assert!(
                !claims(refused.clone()).issued_to_one_of(&listed),
                "{refused}"
            );
        }
        assert!(
            claims(serde_json::json!({ "azp": "notebooks", "client_id": "notebooks" }))
                .issued_to_one_of(&listed)
        );
    }

    #[test]
    fn a_shared_entry_has_distinct_continuity_for_each_member() {
        let entry = Uuid::now_v7();
        let first = Uuid::now_v7();
        let second = Uuid::now_v7();
        let scope = continuity_id(entry, first).unwrap();
        assert_eq!(continuity_id(entry, first), Some(scope));
        assert_ne!(continuity_id(entry, second), Some(scope));
        assert_ne!(continuity_id(Uuid::now_v7(), first), Some(scope));
        assert_ne!(scope, entry);
    }
}

use std::borrow::Cow;
use std::net::IpAddr;
use std::sync::Arc;

use ipnet::IpNet;
use kaeso_core::keys::{KeyKind, kind_of};
use kaeso_core::rights::{OrgGrant, ProjectGrant, ProjectRights, effective_project_rights};
use kaeso_core::secret;
use kaeso_store::StoreError;
use kaeso_store::pg::keys::{self, KeyAuth, OrgKeyAuth};
use sqlx::Postgres;
use sqlx::pool::PoolConnection;
use time::OffsetDateTime;

use super::key_failures::{Gate, Throttled};
use crate::cache::{TieredCache, hex};
use crate::reads::PgReads;
use crate::state::AppState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Invalid,
    Disabled,
    Archived,
    Expired,
    OrgDeleting,
    ProjectArchived,
    PrincipalInactive,
    Address(Blocked),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllowlistLevel {
    Org,
    Project,
    Key,
}

impl AllowlistLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            AllowlistLevel::Org => "org",
            AllowlistLevel::Project => "project",
            AllowlistLevel::Key => "key",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub address: Option<IpAddr>,
    pub level: AllowlistLevel,
    pub org_id: uuid::Uuid,
    pub project_id: Option<uuid::Uuid>,
    pub key_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub service_account_id: Option<uuid::Uuid>,
}

pub const NOT_ALLOWED_FROM_UNKNOWN: &str =
    "This API key is not allowed from an address Kaeso cannot read.";

pub fn not_allowed_from(address: Option<IpAddr>) -> String {
    match address {
        Some(ip) => format!("This API key is not allowed from `{ip}`; ask an admin to add it."),
        None => NOT_ALLOWED_FROM_UNKNOWN.to_owned(),
    }
}

pub const AGENT_NOT_ALLOWED_FROM_UNKNOWN: &str =
    "This agent is not allowed from an address Kaeso cannot read.";

pub fn agent_not_allowed_from(address: Option<IpAddr>) -> String {
    match address {
        Some(ip) => format!("This agent is not allowed from `{ip}` here; ask an admin to add it."),
        None => AGENT_NOT_ALLOWED_FROM_UNKNOWN.to_owned(),
    }
}

pub const SIGN_IN_NOT_ALLOWED_FROM_UNKNOWN: &str =
    "This sign-in is not allowed from an address Kaeso cannot read.";

pub fn sign_in_not_allowed_from(address: Option<IpAddr>) -> String {
    match address {
        Some(ip) => format!("This sign-in is not allowed from `{ip}`; ask an admin to add it."),
        None => SIGN_IN_NOT_ALLOWED_FROM_UNKNOWN.to_owned(),
    }
}

// Agents and MCP portal sign-ins carry bearer tokens that work from wherever their client runs,
// as an API key does, so they meet the organization's and project's lists; console sessions don't,
// so a list never locks out the people who can change it.
pub fn person_token_excluded_by(
    address: Option<IpAddr>,
    org: &[IpNet],
    project: &[IpNet],
) -> Option<AllowlistLevel> {
    let level = excluded_by(
        address,
        [
            (AllowlistLevel::Org, org),
            (AllowlistLevel::Project, project),
            (AllowlistLevel::Key, &[]),
        ],
    )?;
    metrics::counter!(crate::metrics::IP_ALLOWLIST_REFUSALS, "list" => level.as_str()).increment(1);
    Some(level)
}

// The first list that leaves the address out names the refusal: organization, project, key.
pub fn excluded_by(
    address: Option<IpAddr>,
    lists: [(AllowlistLevel, &[IpNet]); 3],
) -> Option<AllowlistLevel> {
    let address = address.map(|a| a.to_canonical());
    lists
        .into_iter()
        .filter(|(_, nets)| !nets.is_empty())
        .find(|(_, nets)| !address.is_some_and(|a| nets.iter().any(|n| n.contains(&a))))
        .map(|(level, _)| level)
}

fn refuse(blocked: Blocked) -> Refusal {
    metrics::counter!(crate::metrics::IP_ALLOWLIST_REFUSALS, "list" => blocked.level.as_str())
        .increment(1);
    Refusal::Address(blocked)
}

pub fn check_project_address(k: &KeyAuth, address: Option<IpAddr>) -> Result<(), Refusal> {
    match excluded_by(
        address,
        [
            (AllowlistLevel::Org, &k.org_allowed_networks),
            (AllowlistLevel::Project, &k.project_allowed_networks),
            (AllowlistLevel::Key, &k.allowed_networks),
        ],
    ) {
        Some(level) => Err(refuse(Blocked {
            address,
            level,
            org_id: k.org_id,
            project_id: Some(k.project_id),
            key_id: k.id,
            user_id: k.user_id,
            service_account_id: k.service_account_id,
        })),
        None => Ok(()),
    }
}

pub fn check_org_address(k: &OrgKeyAuth, address: Option<IpAddr>) -> Result<(), Refusal> {
    match excluded_by(
        address,
        [
            (AllowlistLevel::Org, &k.org_allowed_networks),
            (AllowlistLevel::Project, &[]),
            (AllowlistLevel::Key, &k.allowed_networks),
        ],
    ) {
        Some(level) => Err(refuse(Blocked {
            address,
            level,
            org_id: k.org_id,
            project_id: None,
            key_id: k.id,
            user_id: None,
            service_account_id: None,
        })),
        None => Ok(()),
    }
}

impl Refusal {
    pub fn message(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Refusal::Address(b) => return Cow::Owned(not_allowed_from(b.address)),
            Refusal::Invalid => "This API key is not valid; check that it is complete and current.",
            Refusal::Disabled => "This API key is disabled; a project admin can enable it again.",
            Refusal::Archived => "This API key was archived and no longer works.",
            Refusal::Expired => "This API key has expired.",
            Refusal::OrgDeleting => {
                "This organization is scheduled for deletion; its keys no longer work."
            }
            Refusal::ProjectArchived => "This key's project is archived; its keys no longer work.",
            Refusal::PrincipalInactive => {
                "The account or service account this key belongs to is no longer active."
            }
        })
    }
}

#[derive(Clone, Debug)]
pub enum KeyCaller {
    Project(Arc<KeyAuth>),
    Org(Arc<OrgKeyAuth>),
}

#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("too many failed API key lookups from this address")]
    Throttled(Throttled),
}

impl From<Throttled> for LookupError {
    fn from(t: Throttled) -> Self {
        LookupError::Throttled(t)
    }
}

pub fn bearer(authorization: &str) -> Option<&str> {
    let (scheme, credentials) = authorization.trim_start().split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| credentials.trim())
}

pub async fn authenticate(
    state: &AppState,
    presented: &str,
    client: Option<IpAddr>,
) -> Result<Result<KeyCaller, Refusal>, LookupError> {
    let Some(kind) = kind_of(presented) else {
        return Ok(Err(Refusal::Invalid));
    };
    let hash = secret::hash(presented);
    let now = state.clock.now();
    match kind {
        KeyKind::Project => {
            let found = state.reads.project_key(&hash, client).await?;
            let Some(key) = found else {
                return Ok(Err(Refusal::Invalid));
            };
            if let Err(r) = check_project_key(&key, now) {
                return Ok(Err(r));
            }
            if let Err(r) = check_project_address(&key, client) {
                return Ok(Err(r));
            }
            touch(state, key.id, key.last_used_at, now, false).await;
            Ok(Ok(KeyCaller::Project(key)))
        }
        KeyKind::OrgPlatform => {
            let found = state.reads.org_key(&hash, client).await?;
            let Some(key) = found else {
                return Ok(Err(Refusal::Invalid));
            };
            if let Err(r) = check_org_key(&key, now) {
                return Ok(Err(r));
            }
            if let Err(r) = check_org_address(&key, client) {
                return Ok(Err(r));
            }
            touch(state, key.id, key.last_used_at, now, true).await;
            Ok(Ok(KeyCaller::Org(key)))
        }
    }
}

impl PgReads {
    pub(crate) fn recent_project_key(&self, hash: &[u8]) -> Option<Arc<KeyAuth>> {
        self.caches
            .api_keys
            .recent(&hex(hash))
            .filter(|k| secret::hashes_equal(&k.secret_hash, hash))
    }

    pub(crate) async fn read_project_key(
        &self,
        hash: &[u8],
        client: Option<IpAddr>,
    ) -> Result<Option<Arc<KeyAuth>>, LookupError> {
        find(
            self,
            &self.caches.api_keys,
            "key",
            hash,
            client,
            |k| &k.secret_hash,
            |mut conn, hash| async move { keys::auth_by_hash(&mut *conn, &hash).await },
        )
        .await
    }

    pub(crate) async fn read_org_key(
        &self,
        hash: &[u8],
        client: Option<IpAddr>,
    ) -> Result<Option<Arc<OrgKeyAuth>>, LookupError> {
        find(
            self,
            &self.caches.org_keys,
            "opk",
            hash,
            client,
            |k| &k.secret_hash,
            |mut conn, hash| async move { keys::org_auth_by_hash(&mut *conn, &hash).await },
        )
        .await
    }
}

async fn find<V, F, Fut>(
    reads: &PgReads,
    cache: &TieredCache<V>,
    name: &str,
    hash: &[u8],
    client: Option<IpAddr>,
    hash_of: fn(&V) -> &[u8],
    load: F,
) -> Result<Option<Arc<V>>, LookupError>
where
    V: Clone + serde::Serialize + serde::de::DeserializeOwned + Send + Sync + 'static,
    F: FnOnce(PoolConnection<Postgres>, Vec<u8>) -> Fut + Copy + Send + Sync + 'static,
    Fut: Future<Output = Result<Option<V>, StoreError>> + Send + 'static,
{
    let id = hex(hash);
    let matches = |v: &Arc<V>| secret::hashes_equal(hash_of(v), hash);
    let (pg, owned) = (reads.pg.clone(), hash.to_vec());
    let refresh = move || async move {
        let conn = pg.acquire().await.map_err(StoreError::from)?;
        load(conn, owned).await
    };
    if let Some(v) = cache
        .cached_or_refresh(&id, refresh.clone())
        .await
        .filter(matches)
    {
        return Ok(Some(v));
    }
    let unknown = format!("{name}:{id}");
    if reads.caches.unknown_keys.contains_key(&unknown) {
        return Ok(None);
    }
    let gate = Gate::before(reads, client);
    if let Some(g) = &gate {
        g.check().await?;
    }
    let pg = reads.pg.clone();
    let owned = hash.to_vec();
    let waiting = gate.clone();
    let found = cache
        .get_or_load(&id, || async move {
            let conn = pg.acquire().await.map_err(StoreError::from)?;
            if let Some(g) = &waiting {
                g.check().await?;
            }
            Ok::<_, LookupError>(load(conn, owned).await?)
        })
        .await?
        .filter(matches);
    if found.is_some() {
        cache.keep_warm_with(&id, &refresh).await;
    }
    if found.is_none() {
        reads.caches.unknown_keys.insert(unknown, ()).await;
        if let Some(g) = &gate {
            g.failed().await?;
        }
    }
    Ok(found)
}

pub fn check_project_key(k: &KeyAuth, now: OffsetDateTime) -> Result<(), Refusal> {
    if k.archived_at.is_some() {
        return Err(Refusal::Archived);
    }
    if k.disabled_at.is_some() {
        return Err(Refusal::Disabled);
    }
    if k.expires_at.is_some_and(|e| e <= now) {
        return Err(Refusal::Expired);
    }
    if k.org_state != "active" {
        return Err(Refusal::OrgDeleting);
    }
    if k.project_archived_at.is_some() {
        return Err(Refusal::ProjectArchived);
    }
    let principal_active = match (k.user_id, k.service_account_id) {
        (Some(_), None) => k.user_state.as_deref() == Some("active"),
        (None, Some(_)) => k.service_account_archived_at.is_none(),
        _ => false,
    };
    if !principal_active {
        return Err(Refusal::PrincipalInactive);
    }
    Ok(())
}

pub fn check_org_key(k: &OrgKeyAuth, now: OffsetDateTime) -> Result<(), Refusal> {
    if k.archived_at.is_some() {
        return Err(Refusal::Archived);
    }
    if k.disabled_at.is_some() {
        return Err(Refusal::Disabled);
    }
    if k.expires_at.is_some_and(|e| e <= now) {
        return Err(Refusal::Expired);
    }
    if k.org_state != "active" {
        return Err(Refusal::OrgDeleting);
    }
    Ok(())
}

pub fn project_rights(k: &KeyAuth) -> ProjectRights {
    use crate::platform::grants::{org_from_store, project_from_store};
    use kaeso_store::pg::members::Grant;
    let org = || -> Option<OrgGrant> {
        org_from_store(&Grant {
            preset: k.org_preset.clone()?,
            role_id: k.org_role_id,
            rights_added: k.org_rights_added.clone(),
            rights_removed: k.org_rights_removed.clone(),
            role_name: None,
            role_rights: k.org_role_rights.clone(),
            role_project_rights: k.org_role_project_rights.clone(),
            group_presets: k.org_group_presets.clone(),
            group_rights: k.org_group_rights.clone(),
            group_project_rights: k.org_group_project_rights.clone(),
        })
        .ok()
    };
    let project = || -> Option<ProjectGrant> {
        project_from_store(&Grant {
            preset: k.project_preset.clone()?,
            role_id: k.project_role_id,
            rights_added: k.project_rights_added.clone(),
            rights_removed: k.project_rights_removed.clone(),
            role_name: None,
            role_rights: k.project_role_rights.clone(),
            role_project_rights: None,
            group_presets: k.project_group_presets.clone(),
            group_rights: k.project_group_rights.clone(),
            group_project_rights: Vec::new(),
        })
        .ok()
    };
    match (k.user_id, k.service_account_id) {
        (Some(_), _) => match org() {
            Some(org) => effective_project_rights(Some(&org), project().as_ref()),
            None => ProjectRights::EMPTY,
        },
        (None, Some(_)) => project().map_or(ProjectRights::EMPTY, |g| g.effective()),
        (None, None) => ProjectRights::EMPTY,
    }
}

pub(super) async fn touch(
    state: &AppState,
    id: uuid::Uuid,
    last: Option<OffsetDateTime>,
    now: OffsetDateTime,
    org_key: bool,
) {
    if last.is_some_and(|l| now - l < time::Duration::minutes(1)) {
        return;
    }
    if !state
        .caches
        .touched
        .entry(id)
        .or_insert(())
        .await
        .is_fresh()
    {
        return;
    }
    let pg = state.pg.clone();
    state.in_flight.spawn(async move {
        let result = if org_key {
            keys::touch_org(&pg, id, now).await
        } else {
            keys::touch(&pg, id, now).await
        };
        if let Err(e) = result {
            tracing::warn!(error = %e, "cannot record the key's last use");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;
    use uuid::Uuid;

    fn key() -> KeyAuth {
        KeyAuth {
            id: Uuid::nil(),
            secret_hash: vec![1],
            org_id: Uuid::nil(),
            org_state: "active".into(),
            project_id: Uuid::nil(),
            project_archived_at: None,
            user_id: Some(Uuid::nil()),
            user_state: Some("active".into()),
            service_account_id: None,
            service_account_archived_at: None,
            inference: true,
            tools: false,
            platform: false,
            expires_at: Some(datetime!(2026-11-01 0:00 UTC)),
            disabled_at: None,
            archived_at: None,
            last_used_at: None,
            org_preset: Some("member".into()),
            org_role_id: None,
            org_role_rights: None,
            org_role_project_rights: None,
            org_rights_added: vec![],
            org_rights_removed: vec![],
            project_preset: Some("developer".into()),
            project_role_id: None,
            project_role_rights: None,
            project_rights_added: vec![],
            project_rights_removed: vec!["api.request".into()],
            org_group_presets: vec![],
            org_group_rights: vec![],
            org_group_project_rights: vec![],
            project_group_presets: vec![],
            project_group_rights: vec![],
            org_allowed_networks: vec![],
            project_allowed_networks: vec![],
            allowed_networks: vec![],
        }
    }

    #[test]
    fn the_bearer_scheme_is_matched_without_regard_to_case() {
        for (header, key) in [
            ("Bearer sk-kso-abc", Some("sk-kso-abc")),
            ("bearer sk-kso-abc", Some("sk-kso-abc")),
            ("BEARER   sk-kso-abc ", Some("sk-kso-abc")),
            ("Basic c2stS3NvOg==", None),
            ("Bearer", None),
            ("sk-kso-abc", None),
        ] {
            assert_eq!(bearer(header), key, "{header}");
        }
    }

    #[test]
    fn every_state_is_checked() {
        let now = datetime!(2026-10-11 12:00 UTC);
        assert_eq!(check_project_key(&key(), now), Ok(()));
        assert_eq!(
            check_project_key(&key(), datetime!(2026-11-01 0:00 UTC)),
            Err(Refusal::Expired)
        );
        let mut k = key();
        k.disabled_at = Some(now);
        assert_eq!(check_project_key(&k, now), Err(Refusal::Disabled));
        let mut k = key();
        k.org_state = "scheduled_for_deletion".into();
        assert_eq!(check_project_key(&k, now), Err(Refusal::OrgDeleting));
        let mut k = key();
        k.user_state = Some("deactivated".into());
        assert_eq!(check_project_key(&k, now), Err(Refusal::PrincipalInactive));
        let mut k = key();
        k.project_archived_at = Some(now);
        assert_eq!(check_project_key(&k, now), Err(Refusal::ProjectArchived));
    }

    #[test]
    fn keys_act_with_their_principals_rights() {
        let k = key();
        let rights = project_rights(&k);
        assert!(!rights.contains(kaeso_core::rights::ProjectRight::ApiRequest));
        assert!(rights.contains(kaeso_core::rights::ProjectRight::KeysOwnCreate));
        let mut gone = key();
        gone.org_preset = None;
        assert!(project_rights(&gone).is_empty());
        let mut admin = key();
        admin.org_preset = Some("admin".into());
        admin.project_preset = None;
        assert_eq!(project_rights(&admin), ProjectRights::all());
        let mut custom = key();
        custom.project_preset = Some("custom".into());
        custom.project_role_id = Some(Uuid::nil());
        custom.project_role_rights = Some(vec!["project.view".into(), "api.request".into()]);
        custom.project_rights_removed = vec![];
        assert_eq!(
            project_rights(&custom).names(),
            ["project.view", "api.request"]
        );
        let mut org_role = key();
        org_role.org_preset = Some("custom".into());
        org_role.org_role_id = Some(Uuid::nil());
        org_role.org_role_rights = Some(vec!["org.view".into()]);
        org_role.org_role_project_rights = Some(vec!["project.view".into(), "usage.view".into()]);
        org_role.project_preset = None;
        assert_eq!(
            project_rights(&org_role).names(),
            ["project.view", "usage.view"]
        );
    }

    fn nets(list: &[&str]) -> Vec<IpNet> {
        list.iter().map(|n| n.parse().unwrap()).collect()
    }

    fn from(address: &str) -> Option<IpAddr> {
        Some(address.parse().unwrap())
    }

    #[test]
    fn an_address_must_be_inside_every_list_that_is_set() {
        let mut k = key();
        assert_eq!(check_project_address(&k, None), Ok(()));
        k.org_allowed_networks = nets(&["203.0.113.0/24", "2001:db8::/32"]);
        k.allowed_networks = nets(&["203.0.113.7/32", "2001:db8:1::/48"]);
        let level = |address| match check_project_address(&k, address) {
            Ok(()) => None,
            Err(Refusal::Address(b)) => Some(b.level),
            Err(other) => panic!("{other:?}"),
        };
        assert_eq!(level(from("203.0.113.7")), None);
        assert_eq!(level(from("2001:db8:1::5")), None);
        assert_eq!(level(from("::ffff:203.0.113.7")), None);
        assert_eq!(level(from("203.0.113.8")), Some(AllowlistLevel::Key));
        assert_eq!(level(from("2001:db8:2::5")), Some(AllowlistLevel::Key));
        assert_eq!(level(from("198.51.100.1")), Some(AllowlistLevel::Org));
        assert_eq!(level(from("2001:db9::1")), Some(AllowlistLevel::Org));
        assert_eq!(level(None), Some(AllowlistLevel::Org));
        k.project_allowed_networks = nets(&["203.0.113.128/25"]);
        assert!(matches!(
            check_project_address(&k, from("203.0.113.7")),
            Err(Refusal::Address(Blocked {
                level: AllowlistLevel::Project,
                ..
            }))
        ));
    }

    fn without(value: serde_json::Value, fields: &[&str]) -> serde_json::Value {
        let mut value = value;
        let object = value.as_object_mut().unwrap();
        for field in fields {
            assert!(object.remove(*field).is_some(), "{field}");
        }
        value
    }

    #[test]
    fn a_cached_key_written_without_lists_is_never_read_as_unrestricted() {
        let mut k = key();
        k.org_allowed_networks = nets(&["203.0.113.0/24"]);
        let cached = serde_json::to_value(&k).unwrap();
        assert_eq!(
            serde_json::from_value::<KeyAuth>(cached.clone()).unwrap(),
            k
        );
        let older = without(
            cached,
            &[
                "org_allowed_networks",
                "project_allowed_networks",
                "allowed_networks",
            ],
        );
        assert!(serde_json::from_value::<KeyAuth>(older).is_err());

        let org_key = OrgKeyAuth {
            id: Uuid::nil(),
            secret_hash: vec![1],
            org_id: Uuid::nil(),
            org_state: "active".into(),
            expires_at: None,
            disabled_at: None,
            archived_at: None,
            last_used_at: None,
            org_allowed_networks: nets(&["2001:db8::/32"]),
            allowed_networks: vec![],
        };
        let cached = serde_json::to_value(&org_key).unwrap();
        let older = without(cached, &["org_allowed_networks", "allowed_networks"]);
        assert!(serde_json::from_value::<OrgKeyAuth>(older).is_err());
    }

    #[test]
    fn the_refusal_names_the_callers_address() {
        assert_eq!(
            not_allowed_from(from("2001:db8::1")),
            "This API key is not allowed from `2001:db8::1`; ask an admin to add it."
        );
        assert_eq!(not_allowed_from(None), NOT_ALLOWED_FROM_UNKNOWN);
    }
}

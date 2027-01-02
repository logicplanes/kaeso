//! What a request reads of an install's keys, models and settings.

use std::fmt::Debug;
use std::net::IpAddr;
use std::ops::Deref;
use std::sync::Arc;

use futures::future::{BoxFuture, Either, Ready, ready};
use kaeso_core::agent_protection::Protection;
use kaeso_core::clock::SharedClock;
use kaeso_core::currency::RateBook;
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_core::limits::Limit;
use kaeso_core::prompts::Template;
use kaeso_crypto::KeyRing;
use kaeso_store::StoreError;
use kaeso_store::pg::catalogue::ProjectModels;
use kaeso_store::pg::keys::{KeyAuth, OrgKeyAuth};
use kaeso_store::pg::log_jobs::LogSettings;
use kaeso_store::valkey::Valkey;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::keys::LookupError;
use crate::cache::{Caches, TieredCache};
use crate::config::KeyFailuresConfig;
use crate::services::credentials::{ResolveError, Resolved};
use crate::services::guardrails::{Armed, LoadError};
use crate::services::prompts::Head;
use crate::services::response_cache;

/// An answer that is there at once, or one to wait for.
pub type Answer<'a, T> = Either<Ready<T>, BoxFuture<'a, T>>;

pub type Read<'a, T, E = StoreError> = Answer<'a, Result<T, E>>;

/// Where the request path gets what an install is set up with. An answer may come from memory: who
/// changes something sees to it that the old one is forgotten.
pub trait Reads: Debug + Send + Sync {
    /// The project's API key with this hash, whether or not it may still be used. An address that
    /// asked for too many unknown ones is refused before the key is looked for.
    fn project_key<'a>(
        &'a self,
        hash: &'a [u8],
        client: Option<IpAddr>,
    ) -> Read<'a, Option<Arc<KeyAuth>>, LookupError>;

    /// As [`Reads::project_key`], for the organization's keys, which call the Platform API only.
    fn org_key<'a>(
        &'a self,
        hash: &'a [u8],
        client: Option<IpAddr>,
    ) -> Read<'a, Option<Arc<OrgKeyAuth>>, LookupError>;

    /// The project's models, aliases, prices and who may use which; none when it has none.
    fn models(&self, project: Uuid) -> Read<'_, Arc<ProjectModels>>;

    /// The same, read anew: for a key that the answer doesn't know yet.
    fn models_now(&self, project: Uuid) -> Read<'_, Arc<ProjectModels>>;

    /// The provider key the project's requests use, as it is noted: a due account isn't renewed.
    fn credential<'a>(
        &'a self,
        org: OrgId,
        project: ProjectId,
        provider: &'a str,
        member: Option<Uuid>,
    ) -> Read<'a, Arc<Resolved>, ResolveError>;

    fn project_limits(&self, project: Uuid) -> Read<'_, Arc<Vec<Limit>>>;

    fn org_limits(&self, org: Uuid) -> Read<'_, Arc<Vec<Limit>>>;

    /// The groups a person is in, which an organization's limits may count.
    fn member_groups(&self, org: Uuid, user: Uuid) -> Read<'_, Arc<Vec<Uuid>>>;

    /// What of the project's requests the log keeps; `None` for a project that is gone.
    fn log_settings(&self, project: Uuid) -> Read<'_, Option<LogSettings>>;

    /// The project's response cache and what its replies say.
    fn response_settings(&self, project: Uuid) -> Read<'_, Option<Arc<response_cache::Cached>>>;

    fn agent_protection(&self, project: Uuid) -> Read<'_, Arc<Protection>>;

    fn guardrails(&self, project: Uuid) -> Read<'_, Arc<Armed>, LoadError>;

    /// A prompt that isn't archived, by its name or its id as the API writes it.
    fn prompt_head<'a>(&'a self, project: Uuid, name_or_id: &'a str)
    -> Read<'a, Option<Arc<Head>>>;

    fn prompt_version(&self, prompt: Uuid, version: i32) -> Read<'_, Option<Arc<Template>>>;

    /// Whether the organization has an active source; `false` when that can't be read.
    fn has_sources(&self, org: Uuid) -> Answer<'_, bool>;

    /// The exchange rates known now, for prices written in another currency than USD.
    fn exchange_rates(&self) -> Read<'_, RateBook>;
}

/// An install's keys, models and settings from PostgreSQL, kept in memory and shared through
/// Valkey as [`Caches`] does. Each answer is read where the service it belongs to is.
#[derive(Clone, Debug)]
pub struct PgReads(Arc<PgParts>);

#[derive(Debug)]
pub struct PgParts {
    pub pg: PgPool,
    pub valkey: Valkey,
    pub caches: Caches,
    pub keyring: Arc<KeyRing>,
    pub clock: SharedClock,
    pub key_failures: KeyFailuresConfig,
}

impl PgReads {
    pub fn new(parts: PgParts) -> PgReads {
        PgReads(Arc::new(parts))
    }
}

impl Deref for PgReads {
    type Target = PgParts;
    fn deref(&self) -> &PgParts {
        &self.0
    }
}

// What was asked for within the last second is answered from memory at once. Everything else, such
// as loading an entry again before it runs out, happens where the answer is waited for.
fn known<'a, T, E>(
    recent: Option<T>,
    wait: impl FnOnce() -> BoxFuture<'a, Result<T, E>>,
) -> Read<'a, T, E> {
    match recent {
        Some(found) => Either::Left(ready(Ok(found))),
        None => Either::Right(wait()),
    }
}

fn of<V>(cache: &TieredCache<V>, id: Uuid) -> Option<Arc<V>>
where
    V: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    cache.recent(id.hyphenated().encode_lower(&mut Uuid::encode_buffer()))
}

impl Reads for PgReads {
    fn project_key<'a>(
        &'a self,
        hash: &'a [u8],
        client: Option<IpAddr>,
    ) -> Read<'a, Option<Arc<KeyAuth>>, LookupError> {
        known(self.recent_project_key(hash).map(Some), || {
            Box::pin(self.read_project_key(hash, client))
        })
    }

    fn org_key<'a>(
        &'a self,
        hash: &'a [u8],
        client: Option<IpAddr>,
    ) -> Read<'a, Option<Arc<OrgKeyAuth>>, LookupError> {
        Either::Right(Box::pin(self.read_org_key(hash, client)))
    }

    fn models(&self, project: Uuid) -> Read<'_, Arc<ProjectModels>> {
        known(of(&self.caches.project_models, project), || {
            Box::pin(self.read_models(project))
        })
    }

    fn models_now(&self, project: Uuid) -> Read<'_, Arc<ProjectModels>> {
        Either::Right(Box::pin(async move {
            self.caches
                .project_models
                .invalidate(&project.to_string())
                .await;
            self.read_models(project).await
        }))
    }

    fn credential<'a>(
        &'a self,
        org: OrgId,
        project: ProjectId,
        provider: &'a str,
        member: Option<Uuid>,
    ) -> Read<'a, Arc<Resolved>, ResolveError> {
        known(
            self.recent_credential(org, project, provider, member),
            || Box::pin(self.read_credential(org, project, provider, member)),
        )
    }

    fn project_limits(&self, project: Uuid) -> Read<'_, Arc<Vec<Limit>>> {
        known(of(&self.caches.project_limits, project), || {
            Box::pin(self.read_project_limits(project))
        })
    }

    fn org_limits(&self, org: Uuid) -> Read<'_, Arc<Vec<Limit>>> {
        known(of(&self.caches.org_limits, org), || {
            Box::pin(self.read_org_limits(org))
        })
    }

    fn member_groups(&self, org: Uuid, user: Uuid) -> Read<'_, Arc<Vec<Uuid>>> {
        known(self.recent_member_groups(org, user), || {
            Box::pin(self.read_member_groups(org, user))
        })
    }

    fn log_settings(&self, project: Uuid) -> Read<'_, Option<LogSettings>> {
        let recent = of(&self.caches.log_settings, project).map(|c| Some((*c).into()));
        known(recent, || Box::pin(self.read_log_settings(project)))
    }

    fn response_settings(&self, project: Uuid) -> Read<'_, Option<Arc<response_cache::Cached>>> {
        known(of(&self.caches.response_cache, project).map(Some), || {
            Box::pin(self.read_response_settings(project))
        })
    }

    fn agent_protection(&self, project: Uuid) -> Read<'_, Arc<Protection>> {
        known(of(&self.caches.agent_protection, project), || {
            Box::pin(self.read_agent_protection(project))
        })
    }

    fn guardrails(&self, project: Uuid) -> Read<'_, Arc<Armed>, LoadError> {
        known(self.recent_guardrails(project), || {
            Box::pin(self.read_guardrails(project))
        })
    }

    fn prompt_head<'a>(
        &'a self,
        project: Uuid,
        name_or_id: &'a str,
    ) -> Read<'a, Option<Arc<Head>>> {
        Either::Right(Box::pin(self.read_prompt_head(project, name_or_id)))
    }

    fn prompt_version(&self, prompt: Uuid, version: i32) -> Read<'_, Option<Arc<Template>>> {
        Either::Right(Box::pin(self.read_prompt_version(prompt, version)))
    }

    fn has_sources(&self, org: Uuid) -> Answer<'_, bool> {
        match self.recent_has_sources(org) {
            Some(known) => Either::Left(ready(known)),
            None => Either::Right(Box::pin(self.read_has_sources(org))),
        }
    }

    fn exchange_rates(&self) -> Read<'_, RateBook> {
        Either::Right(Box::pin(self.read_exchange_rates()))
    }
}

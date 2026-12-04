use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, PgConnection, PgPool, Postgres, Transaction};

use crate::StoreError;

pub mod agents;
pub mod audit;
pub mod avatars;
pub mod batches;
pub mod catalogue;
pub mod credentials;
pub mod custom_providers;
pub mod datasets;
pub mod evals;
pub mod exchange_rates;
pub mod guardrails;
pub mod image_generations;
pub mod instance;
pub mod invites;
pub mod kaeso_feedback;
pub mod key_lifecycle;
pub mod keys;
pub mod limits;
pub mod lines;
pub mod log_jobs;
pub mod mcp_connections;
pub mod mcp_servers;
pub mod mcp_tools;
pub mod members;
pub mod model_lifecycle;
pub mod notifications;
pub mod oidc;
pub mod orgs;
pub mod portal_grants;
pub mod projects;
pub mod prompts;
pub mod response_cache;
pub mod roles;
pub mod saml;
pub mod scim;
pub mod service_accounts;
pub mod sessions;
pub mod shared_links;
pub mod sources;
pub mod sso_groups;
pub mod sso_identities;
pub mod stored_responses;
pub mod tokens;
pub mod tool_access;
pub mod totp;
pub mod updates;
pub mod usage;
pub mod usage_cost;
pub mod usage_report;
pub mod users;
pub mod videos;
pub mod webhooks;

pub static MIGRATOR: Migrator = sqlx::migrate!("migrations/postgres");

pub mod locks {
    pub const CLICKHOUSE_MIGRATIONS: i64 = 0x6b61_6573_6f00_0001;
    pub const SETUP: i64 = 0x6b61_6573_6f00_0002;
    pub const KPMR: i64 = 0x6b61_6573_6f00_0003;
    pub const UPDATE_CHECK: i64 = 0x6b61_6573_6f00_0004;
    pub const JOBS_BASE: i64 = 0x6b61_6573_6f00_1000;
}

pub type Tx<'a> = Transaction<'a, Postgres>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub fn connect(url: &SecretString, pool_size: u32) -> Result<PgPool, StoreError> {
    let options: PgConnectOptions = url.expose_secret().parse().map_err(|_| {
        StoreError::Config("KAESO_POSTGRES_URL is not a valid PostgreSQL URL".into())
    })?;
    let options = options.application_name("kaeso");
    Ok(PgPoolOptions::new()
        .max_connections(pool_size)
        .acquire_timeout(Duration::from_secs(5))
        .idle_timeout(Duration::from_secs(300))
        .connect_lazy_with(options))
}

pub async fn migrate(pool: &PgPool) -> Result<(), StoreError> {
    MIGRATOR.run(pool).await.map_err(|e| match e {
        MigrateError::VersionMissing(version) => StoreError::Migrate(format!(
            "the database was migrated by a newer version of Kaeso (migration {version} is unknown to this version); run that version or newer"
        )),
        MigrateError::VersionMismatch(version) => StoreError::Migrate(format!(
            "migration {version} was changed after it was applied; migrations are forward-only"
        )),
        MigrateError::Execute(e) => StoreError::Postgres(e),
        other => StoreError::Migrate(other.to_string()),
    })
}

async fn lock_connection(pool: &PgPool) -> Result<PgConnection, StoreError> {
    let options = pool.connect_options();
    match tokio::time::timeout(CONNECT_TIMEOUT, options.connect()).await {
        Ok(connection) => Ok(connection?),
        Err(_) => Err(StoreError::Postgres(sqlx::Error::Io(
            std::io::ErrorKind::TimedOut.into(),
        ))),
    }
}

async fn unlock<T>(
    mut held: PgConnection,
    id: i64,
    value: Result<T, StoreError>,
) -> Result<T, StoreError> {
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(id)
        .execute(&mut held)
        .await;
    let closed = held.close().await;
    let value = value?;
    unlocked?;
    closed?;
    Ok(value)
}

pub async fn with_advisory_lock<T, F, Fut>(pool: &PgPool, id: i64, f: F) -> Result<T, StoreError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, StoreError>>,
{
    let mut held = lock_connection(pool).await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(id)
        .execute(&mut held)
        .await?;
    let value = f().await;
    unlock(held, id, value).await
}

pub async fn try_with_advisory_lock<T, F, Fut>(
    pool: &PgPool,
    id: i64,
    f: F,
) -> Result<Option<T>, StoreError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, StoreError>>,
{
    let mut held = lock_connection(pool).await?;
    let (locked,): (bool,) = sqlx::query_as("SELECT pg_try_advisory_lock($1)")
        .bind(id)
        .fetch_one(&mut held)
        .await?;
    if !locked {
        held.close().await?;
        return Ok(None);
    }
    let value = f().await.map(Some);
    unlock(held, id, value).await
}

pub async fn database_size(pool: &PgPool) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar!("SELECT pg_database_size(current_database()) AS \"b!\"")
            .fetch_one(pool)
            .await?,
    )
}

pub async fn lock_setup(db: &mut sqlx::PgConnection) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(locks::SETUP)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn ping(pool: &PgPool) -> Result<(), StoreError> {
    sqlx::query("SELECT 1").execute(pool).await?;
    Ok(())
}

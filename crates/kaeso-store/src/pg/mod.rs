use sqlx::migrate::{Migrate as _, MigrateError, Migrator};
use sqlx::{Connection, PgConnection, PgPool, Postgres, Transaction};

use crate::StoreError;

mod advisory;
pub mod agent_protection;
pub mod agents;
pub mod announcements;
pub mod audit;
pub mod avatars;
pub mod batches;
pub mod catalogue;
#[cfg(target_os = "linux")]
mod connector;
pub mod credentials;
pub mod custom_providers;
pub mod datasets;
pub mod evals;
pub mod exchange_rates;
pub mod groups;
pub mod guardrails;
pub mod image_generations;
pub mod instance;
pub mod invites;
pub mod kaeso_feedback;
pub mod key_lifecycle;
pub mod key_provisions;
pub mod keys;
pub mod limits;
pub mod lines;
pub mod log_jobs;
pub mod mcp_connections;
pub mod mcp_servers;
pub mod mcp_tools;
pub mod members;
pub mod model_lifecycle;
pub mod model_tokens;
pub mod needs;
pub mod notifications;
pub mod oidc;
pub mod orgs;
pub mod overview;
pub(crate) mod pool;
pub mod portal_grants;
pub mod prices;
pub mod projects;
pub mod prompts;
mod reason;
pub mod response_cache;
pub mod roles;
pub mod saml;
pub mod scim;
pub mod search_cap;
pub mod service_accounts;
pub mod sessions;
pub mod shared_links;
pub mod sources;
pub mod spikes;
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
pub mod zone_days;

pub use advisory::{close_lock_connections, try_with_advisory_lock, with_advisory_lock};
pub use pool::{LOOK_EVERY, PING_WAIT, Tcp, close_unused, connect, disk_full_ago};
pub(crate) use reason::PASSWORD_REFUSED;

pub static MIGRATOR: Migrator = sqlx::migrate!("migrations/postgres");

pub mod locks {
    pub const CLICKHOUSE_MIGRATIONS: i64 = 0x6b61_6573_6f00_0001;
    pub const SETUP: i64 = 0x6b61_6573_6f00_0002;
    pub const KPMR: i64 = 0x6b61_6573_6f00_0003;
    pub const UPDATE_CHECK: i64 = 0x6b61_6573_6f00_0004;
    /// Held by every write of usage, shared, and alone while a day of `usage_zone_days` is counted.
    pub const USAGE_ZONE: i64 = 0x6b61_6573_6f00_0005;
    pub const JOBS_BASE: i64 = 0x6b61_6573_6f00_1000;
}

pub type Tx<'a> = Transaction<'a, Postgres>;

pub async fn migrate(pool: &PgPool) -> Result<(), StoreError> {
    migrate_in_turn(migration_turn(pool).await?).await
}

/// Waits until no other gateway migrates, and gives the connection that holds the lock. The wait
/// may be dropped at any time: the connection isn't the pool's any more and closes with it.
pub async fn migration_turn(pool: &PgPool) -> Result<PgConnection, StoreError> {
    let mut connection = pool.acquire().await?.detach();
    connection.lock().await.map_err(migrate_error)?;
    Ok(connection)
}

pub async fn migrate_in_turn(mut connection: PgConnection) -> Result<(), StoreError> {
    // What `run` calls; a future that calls `run` with a borrowed connection isn't `Send`.
    let migrated = MIGRATOR.run_direct(None, &mut connection, false).await;
    let migrated = migrated.map_err(migrate_error);
    // The lock of `migration_turn` ends with the session.
    if let Err(e) = connection.close().await {
        tracing::debug!(error = %e, "the connection of the migrations did not close cleanly");
    }
    migrated
}

// A pattern for `ILIKE` that finds `text` anywhere, its `%` and `_` as themselves.
pub(crate) fn contains(text: &str) -> String {
    format!(
        "%{}%",
        text.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

fn migrate_error(e: MigrateError) -> StoreError {
    match e {
        MigrateError::VersionMissing(version) => StoreError::Migrate(format!(
            "the database was migrated by a newer version of Kaeso (migration {version} is unknown to this version); run that version or newer"
        )),
        MigrateError::VersionMismatch(version) => StoreError::Migrate(format!(
            "migration {version} was changed after it was applied; migrations are forward-only"
        )),
        MigrateError::Execute(e) => StoreError::from(e),
        other => StoreError::Migrate(other.to_string()),
    }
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

/// The time on PostgreSQL's server.
pub async fn now(pool: &PgPool) -> Result<time::OffsetDateTime, StoreError> {
    Ok(sqlx::query_scalar!("SELECT clock_timestamp() AS \"now!\"")
        .fetch_one(pool)
        .await?)
}

pub async fn ping(pool: &PgPool) -> Result<(), StoreError> {
    sqlx::query("SELECT 1").execute(pool).await?;
    Ok(())
}

/// How many connections the server takes from everyone together.
pub async fn max_connections(pool: &PgPool) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT current_setting('max_connections')::bigint")
            .fetch_one(pool)
            .await?,
    )
}

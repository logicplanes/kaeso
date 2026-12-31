use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sqlx::migrate::{Migrate as _, MigrateError, Migrator};
use sqlx::{ConnectOptions, Connection, PgConnection, PgPool, Postgres, Transaction};

use crate::StoreError;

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

pub use pool::{PING_WAIT, Tcp, connect, disk_full_ago};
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

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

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

// A new connection signs in with SCRAM (4,096 rounds of HMAC-SHA-256 here, a new backend
// there), which costs more than the jobs that take a lock every few seconds. A connection that let
// go of its lock cleanly waits this long for the next lock, and never holds one while it waits; it
// is retired at the pool's own age limit, so a moved address reaches the locks as it does the pool.
const SPARE_FOR: Duration = Duration::from_secs(30);
const SPARES: usize = 2;

struct Spare {
    server: String,
    connection: PgConnection,
    opened: Instant,
    since: Instant,
}

impl Spare {
    fn usable(&self) -> bool {
        self.since.elapsed() < SPARE_FOR && self.opened.elapsed() < pool::MAX_LIFETIME
    }
}

pub(crate) struct LockConnection {
    connection: PgConnection,
    opened: Instant,
}

static SPARES_KEPT: LazyLock<Mutex<Vec<Spare>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn server_of(pool: &PgPool) -> String {
    let o = pool.connect_options();
    format!(
        "{}:{}/{}@{}?{:?}&{:?}",
        o.get_host(),
        o.get_port(),
        o.get_database().unwrap_or_default(),
        o.get_username(),
        o.get_socket(),
        o.get_ssl_mode(),
    )
}

fn expired(kept: &mut Vec<Spare>) -> Vec<PgConnection> {
    let (usable, old): (Vec<Spare>, Vec<Spare>) =
        std::mem::take(kept).into_iter().partition(Spare::usable);
    *kept = usable;
    old.into_iter().map(|s| s.connection).collect()
}

async fn close_all(connections: Vec<PgConnection>) {
    for c in connections {
        c.close().await.ok();
    }
}

async fn take_spare(server: &str) -> Option<LockConnection> {
    let (old, found) = {
        let mut kept = SPARES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let old = expired(&mut kept);
        let found = kept
            .iter()
            .position(|s| s.server == server)
            .map(|at| kept.swap_remove(at));
        (old, found)
    };
    close_all(old).await;
    found.map(|s| LockConnection {
        connection: s.connection,
        opened: s.opened,
    })
}

// A spare that failed its check says the server went away or changed; the others it left behind
// would only make the next lock wait for their checks too.
async fn drop_spares(server: &str) {
    let gone: Vec<PgConnection> = {
        let mut kept = SPARES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let (theirs, others): (Vec<Spare>, Vec<Spare>) = std::mem::take(&mut *kept)
            .into_iter()
            .partition(|s| s.server == server);
        *kept = others;
        theirs.into_iter().map(|s| s.connection).collect()
    };
    for c in gone {
        c.close_hard().await.ok();
    }
}

async fn keep_spare(server: String, held: LockConnection) -> Result<(), StoreError> {
    let (old, refused) = {
        let mut kept = SPARES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let old = expired(&mut kept);
        let spare = Spare {
            server,
            connection: held.connection,
            opened: held.opened,
            since: Instant::now(),
        };
        let room = kept.iter().filter(|s| s.server == spare.server).count() < SPARES;
        if room && spare.usable() {
            kept.push(spare);
            (old, None)
        } else {
            (old, Some(spare.connection))
        }
    };
    close_all(old).await;
    match refused {
        Some(connection) => Ok(connection.close().await?),
        None => Ok(()),
    }
}

// The lock connections waiting for a next lock end with a proper goodbye when a gateway stops.
pub async fn close_lock_connections() {
    let all: Vec<PgConnection> = {
        let mut kept = SPARES_KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *kept)
            .into_iter()
            .map(|s| s.connection)
            .collect()
    };
    close_all(all).await;
}

// A lock held on a standby keeps no other gateway out: they take theirs on the new primary.
async fn lock_connection(pool: &PgPool) -> Result<LockConnection, StoreError> {
    let server = server_of(pool);
    if let Some(mut spare) = take_spare(&server).await {
        match pool::refuse_read_only(&mut spare.connection).await {
            Ok(()) => return Ok(spare),
            Err(_) => {
                spare.connection.close_hard().await.ok();
                drop_spares(&server).await;
            }
        }
    }
    let opened = Instant::now();
    let options = pool.connect_options();
    let mut connection = match tokio::time::timeout(CONNECT_TIMEOUT, options.connect()).await {
        Ok(connection) => connection?,
        Err(_) => {
            return Err(StoreError::Postgres(sqlx::Error::Io(
                std::io::ErrorKind::TimedOut.into(),
            )));
        }
    };
    if let Err(e) = pool::refuse_read_only(&mut connection).await {
        connection.close_hard().await.ok();
        return Err(e.into());
    }
    Ok(LockConnection { connection, opened })
}

async fn unlock<T>(
    pool: &PgPool,
    mut held: LockConnection,
    id: i64,
    value: Result<T, StoreError>,
) -> Result<T, StoreError> {
    let unlocked: Result<(bool,), _> = sqlx::query_as("SELECT pg_advisory_unlock($1)")
        .bind(id)
        .fetch_one(&mut held.connection)
        .await;
    let closed = match &unlocked {
        Ok((true,)) => keep_spare(server_of(pool), held).await,
        _ => held.connection.close().await.map_err(StoreError::from),
    };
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
        .execute(&mut held.connection)
        .await?;
    let value = f().await;
    unlock(pool, held, id, value).await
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
        .fetch_one(&mut held.connection)
        .await?;
    if !locked {
        keep_spare(server_of(pool), held).await?;
        return Ok(None);
    }
    let value = f().await.map(Some);
    unlock(pool, held, id, value).await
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

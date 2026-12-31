use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgConnection, PgPool, Row};

use crate::StoreError;

const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

// The connections a pool keeps however little it is used: two for the refreshes of the caches and
// one more, so a request after a quiet minute finds one open.
const AT_REST: u32 = 3;
/// How often [`close_unused`] looks at a pool in a gateway.
pub const LOOK_EVERY: Duration = Duration::from_secs(1);
// How many looks a pool that grew has before connections are closed.
const LOOKS: u32 = 30;

// Bounds how long a pool keeps talking to one server: after a failover that left the old primary
// up as a standby, or a DNS change, healthy connections to the old address end within this.
pub(crate) const MAX_LIFETIME: Duration = Duration::from_secs(30 * 60);
// A server answers a ping within milliseconds, even a busy one; one silent this long vanished
// without closing its connections, as after a failover, and the acquire must not wait for it.
pub const PING_WAIT: Duration = Duration::from_secs(2);

// SQLSTATE read_only_sql_transaction: the server takes no writes, as a standby or a server with
// `default_transaction_read_only` on.
const READ_ONLY: &str = "25006";
// SQLSTATE disk_full: a file could not grow.
const DISK_FULL: &str = "53100";

/// TCP options for the gateway's PostgreSQL connections; `None` leaves one off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tcp {
    pub keepalive: Option<Duration>,
    pub user_timeout: Option<Duration>,
}

pub fn connect(url: &SecretString, pool_size: u32, tcp: Tcp) -> Result<PgPool, StoreError> {
    let options: PgConnectOptions = url.expose_secret().parse().map_err(|_| {
        StoreError::Config("KAESO_POSTGRES_URL is not a valid PostgreSQL URL".into())
    })?;
    let options = options.application_name("kaeso");
    let direct = options.clone();
    let (options, connector) = dialled(options, tcp);
    let health = Arc::new(Health::new());
    let released = health.clone();
    let pool = PgPoolOptions::new()
        .max_connections(pool_size)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .idle_timeout(IDLE_TIMEOUT)
        .max_lifetime(MAX_LIFETIME)
        // The pool tries again until the acquire times out, so a request waits for a server that
        // takes writes instead of keeping a connection to a standby for its whole lifetime.
        .after_connect(|conn, _| Box::pin(refuse_read_only(conn)))
        // sqlx's own check pings without a deadline: a connection to a server that vanished
        // would hold the acquire until it times out, and fail the request that waited.
        .test_before_acquire(false)
        .before_acquire(move |conn, meta| {
            let health = health.clone();
            Box::pin(async move { health.check(conn, meta.age).await })
        })
        .after_release(move |_, meta| {
            let outlived = released.outlived(meta.age);
            Box::pin(async move { if outlived { Err(gone()) } else { Ok(true) } })
        })
        .connect_lazy_with(options);
    connector.serve(&pool);
    super::reason::watch(&pool, direct);
    Ok(pool)
}

/// Closes, until the pool is closed, the connections beyond those that were in use at once lately:
/// each is a process at the server that keeps the memory it once needed. `IDLE_TIMEOUT` hardly ever
/// ends one, since the pool hands out the one idle for longest, so a few statements a second go
/// round all of them.
pub async fn close_unused(pool: PgPool, look_every: Duration) {
    let closed = pool.close_event();
    tokio::pin!(closed);
    let mut lately = Lately::default();
    loop {
        tokio::select! {
            () = &mut closed => return,
            () = tokio::time::sleep(look_every) => {}
        }
        let idle = u32::try_from(pool.num_idle()).unwrap_or(u32::MAX);
        for _ in 0..lately.unused(pool.size(), idle) {
            let Some(connection) = pool.try_acquire() else {
                break;
            };
            tokio::time::timeout(PING_WAIT, connection.close())
                .await
                .ok();
        }
    }
}

// What `close_unused` saw of a pool since it last closed connections.
#[derive(Debug, Default)]
struct Lately {
    size: u32,
    in_use: u32,
    looks: u32,
}

impl Lately {
    // Takes one look, and says after the last of `LOOKS` how many connections weren't needed.
    fn unused(&mut self, size: u32, idle: u32) -> u32 {
        // A pool opens a connection only while none is idle, so one that grew used all of them.
        let in_use = if size > self.size {
            size
        } else {
            size.saturating_sub(idle)
        };
        self.size = size;
        self.in_use = self.in_use.max(in_use);
        self.looks += 1;
        if self.looks < LOOKS {
            return 0;
        }
        let unused = size.saturating_sub(self.in_use.max(AT_REST));
        *self = Lately {
            size: size - unused,
            ..Lately::default()
        };
        unused
    }
}

#[cfg(target_os = "linux")]
fn dialled(options: PgConnectOptions, tcp: Tcp) -> (PgConnectOptions, super::connector::Serving) {
    super::connector::Serving::bind(options, tcp)
}

#[cfg(not(target_os = "linux"))]
fn dialled(options: PgConnectOptions, _: Tcp) -> (PgConnectOptions, Direct) {
    (options, Direct)
}

#[cfg(not(target_os = "linux"))]
struct Direct;

#[cfg(not(target_os = "linux"))]
impl Direct {
    fn serve(self, _: &PgPool) {}
}

fn gone() -> sqlx::Error {
    sqlx::Error::Io(std::io::ErrorKind::TimedOut.into())
}

fn read_only_server() -> sqlx::Error {
    sqlx::Error::Io(std::io::Error::other(
        "the PostgreSQL server takes no writes (transaction_read_only is on), as a standby does",
    ))
}

pub(crate) async fn refuse_read_only(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    match tokio::time::timeout(PING_WAIT, read_only(conn)).await {
        Ok(Ok(false)) => Ok(()),
        Ok(Ok(true)) => {
            // A write waiting for this connection may time out without a statement ever being
            // refused, and the pooled connections opened before it most likely reach this server.
            saw_read_only();
            Err(read_only_server())
        }
        Ok(Err(e)) => Err(e),
        Err(_) => Err(gone()),
    }
}

async fn read_only(conn: &mut PgConnection) -> Result<bool, sqlx::Error> {
    let row = sqlx::raw_sql("SHOW transaction_read_only")
        .fetch_one(&mut *conn)
        .await?;
    Ok(row.try_get::<String, _>(0)? == "on")
}

// One clock for every pool, so a server seen taking no writes through any of them dates the
// connections of each.
static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

// When a server last turned out to take no writes, in nanoseconds after EPOCH; 0 while none has:
// a statement it refused, whose error reaches the store's callers and not the pool, or a new
// connection that found it read-only.
static READ_ONLY_SEEN_AT: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    nanos(EPOCH.elapsed())
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

// When PostgreSQL last had no room on its disk, in nanoseconds after EPOCH; 0 while it never had.
static DISK_FULL_SEEN_AT: AtomicU64 = AtomicU64::new(0);

/// How long ago PostgreSQL last refused a statement of this gateway for want of disk space.
pub fn disk_full_ago() -> Option<Duration> {
    match DISK_FULL_SEEN_AT.load(Ordering::Relaxed) {
        0 => None,
        at => Some(Duration::from_nanos(now().saturating_sub(at))),
    }
}

pub(crate) fn noticed(e: &sqlx::Error) {
    if refused_write(e) {
        saw_read_only();
    }
    if disk_full(e) {
        DISK_FULL_SEEN_AT.fetch_max(now().max(1), Ordering::Relaxed);
    }
    if matches!(e, sqlx::Error::PoolTimedOut) || lost_connection(e) {
        super::reason::wanted();
    }
}

pub(crate) fn disk_full(e: &sqlx::Error) -> bool {
    matches!(e, sqlx::Error::Database(db) if db.code().as_deref() == Some(DISK_FULL))
}

fn saw_read_only() {
    READ_ONLY_SEEN_AT.fetch_max(now().max(1), Ordering::Relaxed);
}

fn refused_write(e: &sqlx::Error) -> bool {
    matches!(e, sqlx::Error::Database(db) if db.code().as_deref() == Some(READ_ONLY))
}

// What the pool learnt about its server: since when its older connections are to be replaced.
#[derive(Debug)]
struct Health {
    // Connections opened at or before this, in nanoseconds after EPOCH, are closed unused; 0
    // while none are.
    stale_at: AtomicU64,
}

impl Health {
    fn new() -> Health {
        Health {
            stale_at: AtomicU64::new(0),
        }
    }

    fn note_lost(&self) {
        self.stale_at.fetch_max(now().max(1), Ordering::Relaxed);
        tracing::warn!(
            "a pooled PostgreSQL connection stopped answering; the connections opened before it are replaced"
        );
    }

    fn note_read_only(&self, seen_at: u64) {
        self.stale_at.fetch_max(seen_at, Ordering::Relaxed);
        tracing::warn!(
            "a pooled PostgreSQL connection reaches a server that takes no writes, as an old primary that came back as a standby; the connections opened before it are replaced"
        );
    }

    fn outlived(&self, age: Duration) -> bool {
        self.outlived_at(now(), age)
    }

    // Opened before a connection was found silent or read-only: it most likely reached the same
    // server, so it is closed unused instead of costing another request a wait or a refused write.
    fn outlived_at(&self, now: u64, age: Duration) -> bool {
        let stale = self.stale_at.load(Ordering::Relaxed);
        stale != 0 && now.saturating_sub(nanos(age)) <= stale
    }

    // A connection opened before a server was seen taking no writes may reach that server, so
    // each one is asked whether its server takes writes, in place of the ping. Older connections
    // can reach different servers (an address that moved before the old primary came back), so
    // one that does take writes clears only itself, never the others.
    fn suspect(seen: u64, now: u64, age: Duration) -> bool {
        seen != 0 && now.saturating_sub(nanos(age)) <= seen
    }

    async fn check(&self, conn: &mut PgConnection, age: Duration) -> Result<bool, sqlx::Error> {
        let now = now();
        if self.outlived_at(now, age) {
            return Err(gone());
        }
        let seen = READ_ONLY_SEEN_AT.load(Ordering::Relaxed);
        if !Health::suspect(seen, now, age) {
            return match tokio::time::timeout(PING_WAIT, conn.ping()).await {
                // An error means this connection closed; the pool opens another in its place.
                Ok(answered) => answered.map(|()| true),
                Err(_) => {
                    self.note_lost();
                    Err(gone())
                }
            };
        }
        match tokio::time::timeout(PING_WAIT, read_only(conn)).await {
            Ok(Ok(false)) => Ok(true),
            Ok(Ok(true)) => {
                self.note_read_only(seen);
                Err(gone())
            }
            Ok(Err(e)) => Err(e),
            Err(_) => {
                self.note_lost();
                Err(gone())
            }
        }
    }
}

// The connection broke, or the server ended it (class 08, admin or crash shutdown), so the
// statement may or may not have run.
pub(crate) fn lost_connection(e: &sqlx::Error) -> bool {
    match e {
        sqlx::Error::Io(_) | sqlx::Error::Tls(_) | sqlx::Error::Protocol(_) => true,
        sqlx::Error::Database(db) => db
            .code()
            .is_some_and(|code| code.starts_with("08") || code == "57P01" || code == "57P02"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_connection_goes_again_and_an_error_of_the_statement_does_not() {
        assert!(lost_connection(&sqlx::Error::Io(
            std::io::ErrorKind::ConnectionReset.into()
        )));
        assert!(lost_connection(&sqlx::Error::Protocol(
            "unexpected end of stream".into()
        )));
        assert!(!lost_connection(&sqlx::Error::RowNotFound));
        assert!(!lost_connection(&sqlx::Error::PoolTimedOut));
        assert!(!lost_connection(&sqlx::Error::ColumnNotFound("id".into())));
    }

    #[test]
    fn connections_no_longer_in_use_at_once_are_closed_down_to_a_few() {
        let mut lately = Lately::default();
        let mut looks = |size, idle| (0..LOOKS).map(|_| lately.unused(size, idle)).sum::<u32>();
        assert_eq!(looks(20, 20), 0, "it grew to 20, so 20 were in use");
        assert_eq!(looks(20, 12), 12, "8 at once since");
        assert_eq!(looks(8, 8), 5, "a quiet one keeps three");
        assert_eq!(looks(3, 3), 0);
        assert_eq!(looks(5, 5), 0, "two more were needed");
        assert_eq!(looks(5, 5), 2);
        assert_eq!(looks(2, 2), 0, "never more than there are");
        assert_eq!(lately.unused(9, 0), 0, "only after the last look");
    }

    #[test]
    fn connections_opened_before_one_stopped_answering_are_outlived() {
        const SECOND: u64 = 1_000_000_000;
        let health = Health::new();
        assert!(
            !health.outlived_at(10 * SECOND, Duration::from_secs(10)),
            "nothing lost yet"
        );
        health.stale_at.fetch_max(4 * SECOND, Ordering::Relaxed);
        assert!(
            health.outlived_at(10 * SECOND, Duration::from_secs(7)),
            "opened at 3 s"
        );
        assert!(
            health.outlived_at(10 * SECOND, Duration::from_secs(6)),
            "opened at 4 s"
        );
        assert!(
            !health.outlived_at(10 * SECOND, Duration::from_secs(5)),
            "opened at 5 s"
        );
        health.stale_at.fetch_max(2 * SECOND, Ordering::Relaxed);
        assert!(
            !health.outlived_at(10 * SECOND, Duration::from_secs(5)),
            "the latest loss counts"
        );
    }

    #[test]
    fn every_connection_older_than_a_refused_write_is_asked_at_its_next_use() {
        const SECOND: u64 = 1_000_000_000;
        assert!(
            !Health::suspect(0, 10 * SECOND, Duration::from_secs(10)),
            "nothing refused yet"
        );
        assert!(
            Health::suspect(8 * SECOND, 10 * SECOND, Duration::from_secs(3)),
            "opened before the refusal"
        );
        assert!(
            Health::suspect(8 * SECOND, 10 * SECOND, Duration::from_secs(5)),
            "another one opened before it, even after one answered that it takes writes"
        );
        assert!(
            !Health::suspect(8 * SECOND, 10 * SECOND, Duration::from_secs(1)),
            "opened after it, so checked when it connected"
        );
    }
}

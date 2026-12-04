use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgConnection, PgPool};

use crate::StoreError;

const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);
// Bounds how long a pool keeps talking to one server: after a failover that left the old primary
// up as a standby, or a DNS change, healthy connections to the old address end within this.
const MAX_LIFETIME: Duration = Duration::from_secs(30 * 60);
// A server answers a ping within milliseconds, even a busy one; one silent this long vanished
// without closing its connections, as after a failover, and the acquire must not wait for it.
pub const PING_WAIT: Duration = Duration::from_secs(2);

pub fn connect(url: &SecretString, pool_size: u32) -> Result<PgPool, StoreError> {
    let options: PgConnectOptions = url.expose_secret().parse().map_err(|_| {
        StoreError::Config("KAESO_POSTGRES_URL is not a valid PostgreSQL URL".into())
    })?;
    let options = options.application_name("kaeso");
    let health = Arc::new(Health::new());
    let released = health.clone();
    Ok(PgPoolOptions::new()
        .max_connections(pool_size)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .idle_timeout(IDLE_TIMEOUT)
        .max_lifetime(MAX_LIFETIME)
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
        .connect_lazy_with(options))
}

fn gone() -> sqlx::Error {
    sqlx::Error::Io(std::io::ErrorKind::TimedOut.into())
}

// What the pool learnt about its server: when a pooled connection last stopped answering.
#[derive(Debug)]
struct Health {
    born: Instant,
    // Nanoseconds after `born`; 0 while no connection has stopped answering.
    lost_at: AtomicU64,
}

impl Health {
    fn new() -> Health {
        Health {
            born: Instant::now(),
            lost_at: AtomicU64::new(0),
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.born.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }

    fn note_lost(&self) {
        self.note_lost_at(self.now());
        tracing::warn!(
            "a pooled PostgreSQL connection stopped answering; the connections opened before it are replaced"
        );
    }

    fn note_lost_at(&self, at: u64) {
        self.lost_at.fetch_max(at.max(1), Ordering::Relaxed);
    }

    fn outlived(&self, age: Duration) -> bool {
        self.outlived_at(self.now(), age)
    }

    // Opened before a connection was found silent: it most likely reached the same server, so it
    // is closed unused instead of costing another request a ping's wait.
    fn outlived_at(&self, now: u64, age: Duration) -> bool {
        let lost = self.lost_at.load(Ordering::Relaxed);
        let age = u64::try_from(age.as_nanos()).unwrap_or(u64::MAX);
        lost != 0 && now.saturating_sub(age) <= lost
    }

    async fn check(&self, conn: &mut PgConnection, age: Duration) -> Result<bool, sqlx::Error> {
        if self.outlived(age) {
            return Err(gone());
        }
        match tokio::time::timeout(PING_WAIT, conn.ping()).await {
            // An error means this connection closed; the pool opens another in its place.
            Ok(answered) => answered.map(|()| true),
            Err(_) => {
                self.note_lost();
                Err(gone())
            }
        }
    }
}

// Runs `read`, which must only read, on a connection of `pool`, and once more on another when the
// first try lost its connection.
pub async fn reading<T>(
    pool: &PgPool,
    read: impl AsyncFn(&mut PgConnection) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let first = {
        let mut conn = pool.acquire().await?;
        read(&mut *conn).await
    };
    match first {
        Err(e) if e.lost_connection() => {
            tracing::warn!(error = %e, "a read lost its PostgreSQL connection; reading again on another");
            let mut conn = pool.acquire().await?;
            read(&mut *conn).await
        }
        done => done,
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
    fn connections_opened_before_one_stopped_answering_are_outlived() {
        const SECOND: u64 = 1_000_000_000;
        let health = Health::new();
        assert!(
            !health.outlived_at(10 * SECOND, Duration::from_secs(10)),
            "nothing lost yet"
        );
        health.note_lost_at(4 * SECOND);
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
        health.note_lost_at(2 * SECOND);
        assert!(
            !health.outlived_at(10 * SECOND, Duration::from_secs(5)),
            "the latest loss counts"
        );
    }
}

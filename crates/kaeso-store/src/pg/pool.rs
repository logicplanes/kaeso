use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use futures::stream::BoxStream;
use futures::{FutureExt as _, StreamExt as _};
use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::{PgArguments, PgConnectOptions, PgPoolOptions, PgQueryResult, PgRow};
use sqlx::{Connection, Either, Execute, Executor, PgConnection, PgPool, Postgres, SqlStr};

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

// An executor over `pool` that runs a plain read once more, on another connection, when the first
// try lost its connection, as when PostgreSQL fails over. A statement that may change anything,
// lock rows or call a function with side effects is never sent twice: its first try may have been
// carried out before its answer was lost.
pub fn reads(pool: &PgPool) -> Reads<'_> {
    Reads(pool)
}

#[derive(Clone, Copy, Debug)]
pub struct Reads<'p>(&'p PgPool);

// A statement as the first try sent it, to send again.
struct Again {
    sql: SqlStr,
    arguments: Option<PgArguments>,
    persistent: bool,
}

impl Again {
    fn of<'q>(mut query: impl Execute<'q, Postgres>) -> Result<Again, sqlx::Error> {
        let arguments = query.take_arguments().map_err(sqlx::Error::Encode)?;
        let persistent = query.persistent();
        Ok(Again {
            sql: query.sql(),
            arguments,
            persistent,
        })
    }

    fn copy(&self) -> Again {
        Again {
            sql: self.sql.clone(),
            arguments: self.arguments.clone(),
            persistent: self.persistent,
        }
    }

    fn may_repeat(&self, e: &sqlx::Error) -> bool {
        let again = lost_connection(e) && plain_read(self.sql.as_str());
        if again {
            tracing::warn!(error = %e, "a read lost its PostgreSQL connection; reading again on another");
        }
        again
    }
}

impl<'q> Execute<'q, Postgres> for Again {
    fn sql(self) -> SqlStr {
        self.sql
    }

    fn statement(&self) -> Option<&<Postgres as sqlx::Database>::Statement> {
        None
    }

    fn take_arguments(&mut self) -> Result<Option<PgArguments>, sqlx::error::BoxDynError> {
        Ok(self.arguments.take())
    }

    fn persistent(&self) -> bool {
        self.persistent
    }
}

impl<'p> Executor<'p> for Reads<'p> {
    type Database = Postgres;

    fn fetch_many<'e, 'q: 'e, E>(
        self,
        query: E,
    ) -> BoxStream<'e, Result<Either<PgQueryResult, PgRow>, sqlx::Error>>
    where
        'p: 'e,
        E: 'q + Execute<'q, Postgres>,
    {
        let pool = self.0;
        let again = match Again::of(query) {
            Ok(again) => again,
            Err(e) => return futures::stream::once(async move { Err(e) }).boxed(),
        };
        // Only a statement that failed before its first result goes again: what an app already
        // read of it can't be taken back.
        futures::stream::once(async move {
            let mut first = pool.fetch_many(again.copy());
            match first.next().await {
                Some(Err(e)) if again.may_repeat(&e) => pool.fetch_many(again),
                Some(head) => futures::stream::once(async move { head })
                    .chain(first)
                    .boxed(),
                None => futures::stream::empty().boxed(),
            }
        })
        .flatten()
        .boxed()
    }

    fn fetch_optional<'e, 'q: 'e, E>(
        self,
        query: E,
    ) -> BoxFuture<'e, Result<Option<PgRow>, sqlx::Error>>
    where
        'p: 'e,
        E: 'q + Execute<'q, Postgres>,
    {
        let pool = self.0;
        let again = Again::of(query);
        async move {
            let again = again?;
            match pool.fetch_optional(again.copy()).await {
                Err(e) if again.may_repeat(&e) => pool.fetch_optional(again).await,
                answered => answered,
            }
        }
        .boxed()
    }

    fn prepare_with<'e>(
        self,
        sql: SqlStr,
        parameters: &'e [sqlx::postgres::PgTypeInfo],
    ) -> BoxFuture<'e, Result<sqlx::postgres::PgStatement, sqlx::Error>>
    where
        'p: 'e,
    {
        self.0.prepare_with(sql, parameters)
    }

    fn describe<'e>(
        self,
        sql: SqlStr,
    ) -> BoxFuture<'e, Result<sqlx::Describe<Postgres>, sqlx::Error>>
    where
        'p: 'e,
    {
        self.0.describe(sql)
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

// Words that make a statement more than a read: it writes, locks, takes a sequence value, sends
// a notification or changes a setting. A word inside a string literal only means one read fewer
// is sent again.
const NOT_READS: &[&str] = &[
    "INSERT",
    "UPDATE",
    "DELETE",
    "MERGE",
    "TRUNCATE",
    "COPY",
    "CALL",
    "DO",
    "LOCK",
    "INTO",
    "SHARE",
    "NEXTVAL",
    "SETVAL",
    "PG_NOTIFY",
    "SET_CONFIG",
    "PG_CANCEL_BACKEND",
    "PG_TERMINATE_BACKEND",
];

fn plain_read(sql: &str) -> bool {
    let words: Vec<String> = sql
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_uppercase)
        .collect();
    matches!(words.first().map(String::as_str), Some("SELECT" | "WITH"))
        && !words
            .iter()
            .any(|w| NOT_READS.contains(&w.as_str()) || w.starts_with("PG_ADVISORY"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_reads_are_sent_again() {
        for read in [
            "SELECT id, updated_at FROM projects WHERE org_id = $1",
            "  select count(*) from sessions s join users u on u.id = s.user_id",
            "WITH last AS (SELECT max(day) AS d FROM usage_daily) SELECT * FROM last",
            "SELECT inserted_rows, deleted_at FROM log_jobs",
        ] {
            assert!(plain_read(read), "{read}");
        }
        for write in [
            "INSERT INTO projects (id) VALUES ($1)",
            "UPDATE sessions SET last_used_at = $2 WHERE id = $1",
            "WITH t AS (UPDATE sessions SET last_used_at = $2 RETURNING id) SELECT count(*) FROM t",
            "WITH d AS (DELETE FROM tokens WHERE id = $1 RETURNING id) SELECT id FROM d",
            "SELECT id FROM batches WHERE id = $1 FOR UPDATE",
            "SELECT id FROM batches WHERE id = $1 FOR NO KEY UPDATE SKIP LOCKED",
            "SELECT id FROM batches FOR KEY SHARE",
            "SELECT pg_try_advisory_lock($1)",
            "SELECT pg_advisory_xact_lock($1)",
            "SELECT nextval('seq')",
            "SELECT pg_notify('kaeso', $1)",
            "SELECT set_config('app.org', $1, true)",
            "SELECT * INTO copied FROM projects",
            "DELETE FROM sessions",
            "CALL cleanup()",
        ] {
            assert!(!plain_read(write), "{write}");
        }
    }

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

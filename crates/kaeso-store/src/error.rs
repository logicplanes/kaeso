#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("PostgreSQL: {0}")]
    Postgres(#[source] sqlx::Error),
    #[error("PostgreSQL migrations: {0}")]
    Migrate(String),
    #[error("ClickHouse: {0}")]
    ClickHouse(#[from] ::clickhouse::error::Error),
    #[error("ClickHouse: {0}")]
    ClickHouseIntercepted(crate::clickhouse::OtherAnswer),
    #[error("ClickHouse: {0}")]
    ClickHouseRight(crate::clickhouse::MissingRight),
    #[error("ClickHouse migrations: {0}")]
    ClickHouseMigrate(String),
    #[error("Valkey: {0}")]
    Valkey(#[from] redis::RedisError),
    #[error("{0}")]
    Config(String),
    #[error("stored data is inconsistent: {0}")]
    Corrupt(String),
}

// 25006: the server takes no writes, as a standby, until a writable one is reached. 53100: its
// disk is full, until someone makes room.
const UNAVAILABLE_CODES: &[&str] = &["57P01", "57P02", "57P03", "53300", "25006", "53100"];

const CONFLICT_CODES: &[&str] = &["40001", "40P01"];

impl From<sqlx::Error> for StoreError {
    fn from(e: sqlx::Error) -> StoreError {
        crate::pg::pool::noticed(&e);
        StoreError::Postgres(e)
    }
}

impl StoreError {
    // PostgreSQL's connection broke or the server ended it, so a statement sent on it may or may
    // not have run.
    pub fn lost_connection(&self) -> bool {
        matches!(self, StoreError::Postgres(e) if crate::pg::pool::lost_connection(e))
    }

    pub fn is_conflict(&self) -> bool {
        let StoreError::Postgres(sqlx::Error::Database(db)) = self else {
            return false;
        };
        db.code()
            .is_some_and(|code| CONFLICT_CODES.contains(&code.as_ref()))
    }

    /// PostgreSQL's disk is full; reading and what needs no more room still work.
    pub fn is_postgres_disk_full(&self) -> bool {
        matches!(self, StoreError::Postgres(e) if crate::pg::pool::disk_full(e))
    }

    /// PostgreSQL refuses the user or the password of `KAESO_POSTGRES_URL`.
    pub fn is_postgres_password_refused(&self) -> bool {
        matches!(self, StoreError::Postgres(sqlx::Error::Database(db))
            if db.code().is_some_and(|code| crate::pg::PASSWORD_REFUSED.contains(&code.as_ref())))
    }

    pub fn is_clickhouse_disk_full(&self) -> bool {
        self.clickhouse_says(crate::clickhouse::says_disk_full)
    }

    /// ClickHouse refuses the user or the password of `KAESO_CLICKHOUSE_URL`.
    pub fn is_clickhouse_password_refused(&self) -> bool {
        self.clickhouse_says(crate::clickhouse::says_password_refused)
    }

    fn clickhouse_says(&self, says: fn(&str) -> bool) -> bool {
        matches!(self, StoreError::ClickHouse(::clickhouse::error::Error::BadResponse(message))
            if says(message))
    }

    pub fn is_unavailable(&self) -> bool {
        match self {
            StoreError::Postgres(e) => postgres_unavailable(e),
            StoreError::ClickHouse(e) => matches!(
                e,
                ::clickhouse::error::Error::Network(_) | ::clickhouse::error::Error::TimedOut
            ),
            StoreError::ClickHouseIntercepted(answer) => answer.may_pass(),
            StoreError::Valkey(e) => valkey_unavailable(e),
            _ => false,
        }
    }
}

fn postgres_unavailable(e: &sqlx::Error) -> bool {
    match e {
        sqlx::Error::PoolTimedOut
        | sqlx::Error::PoolClosed
        | sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::WorkerCrashed => true,
        sqlx::Error::Database(db) => db.code().is_some_and(|code| {
            code.starts_with("08") || UNAVAILABLE_CODES.contains(&code.as_ref())
        }),
        _ => false,
    }
}

fn valkey_unavailable(e: &redis::RedisError) -> bool {
    use redis::{ErrorKind, ServerErrorKind};
    e.is_io_error()
        || e.is_connection_dropped()
        || e.is_connection_refusal()
        || e.is_timeout()
        || matches!(
            e.kind(),
            ErrorKind::ClusterConnectionNotFound
                | ErrorKind::Server(
                    ServerErrorKind::BusyLoading
                        | ServerErrorKind::MasterDown
                        | ServerErrorKind::ClusterDown
                        | ServerErrorKind::TryAgain
                )
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lost_connections_are_unavailable_and_bad_queries_are_not() {
        assert!(StoreError::Postgres(sqlx::Error::PoolTimedOut).is_unavailable());
        assert!(StoreError::Postgres(sqlx::Error::PoolClosed).is_unavailable());
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert!(StoreError::Postgres(sqlx::Error::Io(refused)).is_unavailable());
        assert!(!StoreError::Postgres(sqlx::Error::RowNotFound).is_unavailable());
        assert!(!StoreError::Corrupt("x".into()).is_unavailable());
        assert!(!StoreError::Config("x".into()).is_unavailable());
    }

    #[test]
    fn clickhouse_outages_are_unavailable_and_bad_queries_are_not() {
        use ::clickhouse::error::Error;
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert!(StoreError::ClickHouse(Error::Network(Box::new(refused))).is_unavailable());
        assert!(StoreError::ClickHouse(Error::TimedOut).is_unavailable());
        assert!(!StoreError::ClickHouse(Error::BadResponse("Code: 62".into())).is_unavailable());
        assert!(!StoreError::ClickHouse(Error::NotEnoughData).is_unavailable());
        assert!(!StoreError::ClickHouseMigrate("x".into()).is_unavailable());
    }

    #[test]
    fn clickhouse_says_that_its_disk_is_full_or_the_password_wrong() {
        use ::clickhouse::error::Error;
        let said = |message: &str| StoreError::ClickHouse(Error::BadResponse(message.into()));
        for full in [
            "Code: 243. DB::Exception: Cannot reserve 1.00 MiB, not enough space. (NOT_ENOUGH_SPACE) (version 26.3.1.1)",
            "Code: 75. DB::ErrnoException: Cannot write to file: /var/lib/clickhouse/x, errno: 28, strerror: No space left on device. (CANNOT_WRITE_TO_FILE_DESCRIPTOR)",
        ] {
            assert!(said(full).is_clickhouse_disk_full(), "{full}");
            assert!(!said(full).is_clickhouse_password_refused(), "{full}");
        }
        let wrong = "Code: 516. DB::Exception: kaeso: Authentication failed: password is incorrect, or there is no user with such name. (AUTHENTICATION_FAILED)";
        assert!(said(wrong).is_clickhouse_password_refused());
        assert!(!said(wrong).is_clickhouse_disk_full());
        for other in [
            "Code: 62. DB::Exception: Syntax error: 'No space left on device'. (SYNTAX_ERROR)",
            "Code: 5160. DB::Exception: x",
            "403 Forbidden",
        ] {
            assert!(!said(other).is_clickhouse_disk_full(), "{other}");
            assert!(!said(other).is_clickhouse_password_refused(), "{other}");
        }
        assert!(!StoreError::ClickHouse(Error::TimedOut).is_clickhouse_disk_full());
    }

    #[test]
    fn valkey_outages_are_unavailable_and_bad_commands_are_not() {
        use redis::{ErrorKind, RedisError, ServerErrorKind};
        for kind in [
            std::io::ErrorKind::ConnectionRefused,
            std::io::ErrorKind::ConnectionReset,
            std::io::ErrorKind::TimedOut,
        ] {
            let e = RedisError::from(std::io::Error::from(kind));
            assert!(StoreError::Valkey(e).is_unavailable(), "{kind:?}");
        }
        let loading =
            RedisError::from((ErrorKind::Server(ServerErrorKind::BusyLoading), "loading"));
        assert!(StoreError::Valkey(loading).is_unavailable());
        let wrong_type = RedisError::from((ErrorKind::UnexpectedReturnType, "not a string"));
        assert!(!StoreError::Valkey(wrong_type).is_unavailable());
        let script = RedisError::from((ErrorKind::Server(ServerErrorKind::NoScript), "no script"));
        assert!(!StoreError::Valkey(script).is_unavailable());
        let refused = RedisError::from((ErrorKind::AuthenticationFailed, "wrong password"));
        assert!(!StoreError::Valkey(refused).is_unavailable());
    }
}

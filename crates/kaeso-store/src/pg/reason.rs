use std::time::Duration;

use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection, PgPool};
use tokio::sync::Notify;

// The pool tries again for as long as an acquire may take and then only says that it timed out,
// so one connection of its own asks for the reason.
const ASK_WAIT: Duration = Duration::from_secs(5);
const ASK_AGAIN: Duration = Duration::from_secs(60);

static WANTED: Notify = Notify::const_new();

/// Has the reason looked up, unless one was within the last minute.
pub(super) fn wanted() {
    WANTED.notify_waiters();
}

/// Names in the log why PostgreSQL gives the pool no connection. `options` lead to the server
/// itself, past the pool's own socket, which hides a refused connection.
pub(super) fn watch(pool: &PgPool, options: PgConnectOptions) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let closed = pool.close_event();
    runtime.spawn(async move {
        tokio::pin!(closed);
        loop {
            tokio::select! {
                () = &mut closed => return,
                () = WANTED.notified() => {}
            }
            // The pool may only have been busy, or PostgreSQL be back already.
            if let Err(e) = ask(&options).await {
                tracing::warn!(error = %e, "PostgreSQL gives the gateway no connection; {}", advice(&e));
            }
            tokio::select! {
                () = &mut closed => return,
                () = tokio::time::sleep(ASK_AGAIN) => {}
            }
        }
    });
}

async fn ask(options: &PgConnectOptions) -> Result<(), sqlx::Error> {
    let asked = async {
        let connection = options.connect().await?;
        connection.close().await
    };
    tokio::time::timeout(ASK_WAIT, asked)
        .await
        .unwrap_or_else(|_| Err(sqlx::Error::Io(std::io::ErrorKind::TimedOut.into())))
}

fn advice(e: &sqlx::Error) -> &'static str {
    let sqlx::Error::Database(db) = e else {
        return "check that it runs, and read its own log for why it stopped, such as a full disk";
    };
    match db.code().as_deref() {
        Some(code) if PASSWORD_REFUSED.contains(&code) => {
            "it keeps the password it was set up with, so KAESO_POSTGRES_URL needs that one"
        }
        Some("53300") => "every connection it takes is in use; raise its max_connections",
        _ => "its own log says more",
    }
}

// `invalid_password`, and `invalid_authorization_specification` for a user it doesn't know or a
// line missing in pg_hba.conf.
pub(crate) const PASSWORD_REFUSED: &[&str] = &["28P01", "28000"];

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn a_server_that_does_not_run_is_named_with_what_to_look_at() {
        let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let options: PgConnectOptions = format!("postgres://u:p@127.0.0.1:{port}/kaeso")
            .parse()
            .unwrap();
        let e = ask(&options).await.unwrap_err();
        assert!(e.to_string().contains("refused"), "{e}");
        assert!(advice(&e).contains("read its own log"));
    }
}

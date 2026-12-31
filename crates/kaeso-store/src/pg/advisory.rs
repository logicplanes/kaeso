use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sqlx::{ConnectOptions, Connection, PgConnection, PgPool};

use super::pool::{self, PING_WAIT};
use crate::StoreError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

// How soon a lock someone else holds is asked for again. The connection never waits for one, since
// it holds the others too.
const AGAIN: Duration = Duration::from_millis(100);

const UNUSED_FOR: Duration = Duration::from_secs(30);

// A connection beside the pool that holds every lock of this process: each one is a process with
// memory of its own at the server, and signs in with SCRAM (4,096 rounds of HMAC-SHA-256 here),
// which costs more than most of the jobs that take a lock.
struct Session {
    number: u64,
    connection: PgConnection,
    opened: Instant,
    // PostgreSQL gives a session the locks it holds once more, so they are kept here as well.
    held: HashSet<i64>,
    // Takes no more locks, and closes once it holds none.
    retired: bool,
}

impl Session {
    // Retired at the pool's own age limit, so a moved address reaches the locks as it does the pool.
    fn takes_more(&self) -> bool {
        !self.retired && self.opened.elapsed() < pool::MAX_LIFETIME
    }

    // A lock held on a standby keeps no other gateway out: they take theirs on the new primary.
    async fn lock(&mut self, id: i64) -> Result<bool, sqlx::Error> {
        pool::refuse_read_only(&mut self.connection).await?;
        self.ask("SELECT pg_try_advisory_lock($1)", id).await
    }

    async fn let_go(&mut self, id: i64) -> Result<bool, sqlx::Error> {
        let unlocked = self.ask("SELECT pg_advisory_unlock($1)", id).await;
        self.held.remove(&id);
        self.retired |= !matches!(unlocked, Ok(true));
        unlocked
    }

    async fn ask(&mut self, statement: &'static str, id: i64) -> Result<bool, sqlx::Error> {
        let answer = sqlx::query_scalar::<_, bool>(statement)
            .bind(id)
            .fetch_one(&mut self.connection);
        tokio::time::timeout(PING_WAIT, answer)
            .await
            .unwrap_or_else(|_| Err(timed_out()))
    }
}

// One PostgreSQL server, as one user, and the sessions that hold locks there: the last one takes
// new locks, and those before it only wait for theirs to end.
struct Server {
    name: String,
    used: Mutex<Instant>,
    sessions: tokio::sync::Mutex<Vec<Session>>,
}

static SERVERS: LazyLock<Mutex<Vec<Arc<Server>>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static NEXT_SESSION: AtomicU64 = AtomicU64::new(0);

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    // The pool's server, and the others nobody has used for a while.
    fn of(pool: &PgPool) -> (Arc<Server>, Vec<Arc<Server>>) {
        let name = name_of(pool);
        let mut servers = locked(&SERVERS);
        let unused = servers
            .extract_if(.., |s| {
                s.name != name
                    && Arc::strong_count(s) == 1
                    && locked(&s.used).elapsed() > UNUSED_FOR
            })
            .collect();
        let known = servers.iter().find(|s| s.name == name).cloned();
        let server = match known {
            Some(server) => server,
            None => {
                let server = Arc::new(Server {
                    name,
                    used: Mutex::new(Instant::now()),
                    sessions: tokio::sync::Mutex::new(Vec::new()),
                });
                servers.push(server.clone());
                server
            }
        };
        *locked(&server.used) = Instant::now();
        (server, unused)
    }

    // Closes what nobody else has a hand on.
    async fn close(self: Arc<Server>) {
        let sessions = Arc::into_inner(self).map(|s| s.sessions.into_inner());
        for session in sessions.into_iter().flatten() {
            close(session).await;
        }
    }
}

fn name_of(pool: &PgPool) -> String {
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

fn timed_out() -> sqlx::Error {
    sqlx::Error::Io(std::io::ErrorKind::TimedOut.into())
}

async fn open(pool: &PgPool) -> Result<Session, StoreError> {
    let opened = Instant::now();
    let options = pool.connect_options();
    let connection = tokio::time::timeout(CONNECT_TIMEOUT, options.connect())
        .await
        .unwrap_or_else(|_| Err(timed_out()))?;
    Ok(Session {
        number: NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
        connection,
        opened,
        held: HashSet::new(),
        retired: false,
    })
}

async fn close(session: Session) {
    tokio::time::timeout(PING_WAIT, session.connection.close())
        .await
        .ok();
}

async fn close_finished(sessions: &mut Vec<Session>) {
    let current = sessions.last().filter(|s| s.takes_more()).map(|s| s.number);
    let (kept, finished): (Vec<Session>, Vec<Session>) = std::mem::take(sessions)
        .into_iter()
        .partition(|s| !s.held.is_empty() || current == Some(s.number));
    *sessions = kept;
    for session in finished {
        close(session).await;
    }
}

// A lock this process has, or may have while it still asks for it.
struct Held {
    server: Arc<Server>,
    session: u64,
    id: i64,
    over: bool,
}

impl Held {
    async fn let_go(mut self) -> Result<(), StoreError> {
        let server = self.server.clone();
        let mut sessions = server.sessions.lock().await;
        let mut unlocked = Ok(true);
        if let Some(session) = sessions.iter_mut().find(|s| s.number == self.session) {
            unlocked = session.let_go(self.id).await;
        }
        self.over = true;
        close_finished(&mut sessions).await;
        *locked(&server.used) = Instant::now();
        match unlocked {
            // The work is done, and a lock whose end PostgreSQL didn't confirm goes with its session.
            Err(sqlx::Error::Io(e)) if e.kind() == std::io::ErrorKind::TimedOut => Ok(()),
            Err(e) => Err(e.into()),
            Ok(_) => Ok(()),
        }
    }
}

// The work was given up, or the question for the lock, which PostgreSQL may have granted by then.
impl Drop for Held {
    fn drop(&mut self) {
        if self.over {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (server, number, id) = (self.server.clone(), self.session, self.id);
        runtime.spawn(async move {
            let mut sessions = server.sessions.lock().await;
            if let Some(session) = sessions.iter_mut().find(|s| s.number == number) {
                session.let_go(id).await.ok();
            }
            close_finished(&mut sessions).await;
        });
    }
}

async fn lock_on(
    server: &Arc<Server>,
    session: &mut Session,
    id: i64,
) -> Result<Option<Held>, sqlx::Error> {
    session.held.insert(id);
    let mut held = Held {
        server: server.clone(),
        session: session.number,
        id,
        over: false,
    };
    let got = session.lock(id).await?;
    if !got {
        held.over = true;
        session.held.remove(&id);
    }
    Ok(got.then_some(held))
}

// `None` while anyone has the lock, this process included.
async fn take(pool: &PgPool, id: i64) -> Result<Option<Held>, StoreError> {
    let (server, unused) = Server::of(pool);
    for other in unused {
        other.close().await;
    }
    let mut sessions = tokio::time::timeout(CONNECT_TIMEOUT, server.sessions.lock())
        .await
        .map_err(|_| timed_out())?;
    if let Some(current) = sessions.last_mut().filter(|s| s.takes_more()) {
        let asked = if current.held.contains(&id) {
            // Unless its connection broke meanwhile, and the lock went with it.
            pool::refuse_read_only(&mut current.connection)
                .await
                .map(|()| None)
        } else {
            lock_on(&server, current, id).await
        };
        match asked {
            Ok(held) => return Ok(held),
            Err(e) => {
                tracing::debug!(error = %e, "the connection that holds the locks failed; another one takes its place");
                current.retired = true;
            }
        }
    }
    close_finished(&mut sessions).await;
    let mut opened = open(pool).await?;
    match lock_on(&server, &mut opened, id).await {
        Ok(held) => {
            sessions.push(opened);
            Ok(held)
        }
        Err(e) => {
            close(opened).await;
            Err(e.into())
        }
    }
}

async fn under<T, F, Fut>(held: Held, f: F) -> Result<T, StoreError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, StoreError>>,
{
    let value = f().await;
    let let_go = held.let_go().await;
    let value = value?;
    let_go?;
    Ok(value)
}

pub async fn with_advisory_lock<T, F, Fut>(pool: &PgPool, id: i64, f: F) -> Result<T, StoreError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, StoreError>>,
{
    let held = loop {
        match take(pool, id).await? {
            Some(held) => break held,
            None => tokio::time::sleep(AGAIN).await,
        }
    };
    under(held, f).await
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
    match take(pool, id).await? {
        Some(held) => under(held, f).await.map(Some),
        None => Ok(None),
    }
}

// The connection that holds the locks ends with a proper goodbye when a gateway stops.
pub async fn close_lock_connections() {
    let unused: Vec<Arc<Server>> = locked(&SERVERS)
        .extract_if(.., |s| Arc::strong_count(s) == 1)
        .collect();
    for server in unused {
        server.close().await;
    }
}

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clickhouse::sql::Identifier;
use kaeso_store::clickhouse::ClickHouse;
use kaeso_store::valkey::Valkey;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use uuid::Uuid;

pub const POSTGRES_VAR: &str = "KAESO_TEST_POSTGRES_URL";
pub const CLICKHOUSE_VAR: &str = "KAESO_TEST_CLICKHOUSE_URL";
pub const VALKEY_VAR: &str = "KAESO_TEST_VALKEY_URL";
pub const KEEP_VAR: &str = "KAESO_TEST_KEEP_DATABASES";

pub const DEFAULT_POSTGRES_URL: &str = "postgres://kaeso:kaeso@127.0.0.1:55432/kaeso";
pub const DEFAULT_CLICKHOUSE_URL: &str = "http://kaeso:kaeso@127.0.0.1:58123";
pub const DEFAULT_VALKEY_URL: &str = "redis://127.0.0.1:56379";

pub const TEST_PREFIX: &str = "t_";
pub const TEMPLATE_PREFIX: &str = "tpl_";
pub const DEV_PREFIX: &str = "dev_";
pub const TEST_MARK: &str = "kaeso-testkit: test database";
pub const SWEEP_AGE: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Test,
    Development,
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Kind::Test => TEST_PREFIX,
            Kind::Development => DEV_PREFIX,
        }
    }
}

#[derive(Debug)]
pub struct ServicesError(String);

impl std::fmt::Display for ServicesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ServicesError {}

fn fail<E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> ServicesError + '_ {
    move |e| ServicesError(format!("{what}: {e}"))
}

#[derive(Debug)]
pub struct TestServices {
    pub pg: PgPool,
    pub pg_url: SecretString,
    pub clickhouse: ClickHouse,
    pub clickhouse_url: SecretString,
    pub clickhouse_database: String,
    pub valkey: Valkey,
    pub valkey_url: SecretString,
    pub valkey_prefix: String,
    databases: Databases,
}

impl TestServices {
    pub async fn start() -> TestServices {
        create(Kind::Test, urls(), Ownership::Test).await
    }

    pub async fn start_always_dropped() -> TestServices {
        create(Kind::Test, urls(), Ownership::AlwaysDropped).await
    }

    /// Without the migrations of this checkout: a gateway of another version runs its own.
    pub async fn start_unmigrated() -> TestServices {
        create(Kind::Test, urls(), Ownership::Unmigrated).await
    }

    pub async fn start_detached(kind: Kind) -> TestServices {
        create(kind, urls(), Ownership::Detached).await
    }

    pub fn name(&self) -> &str {
        &self.databases.name
    }

    pub async fn cleanup(self) {
        let TestServices { pg, databases, .. } = self;
        pg.close().await;
        databases.drop_now().await;
    }
}

pub fn postgres_url() -> String {
    std::env::var(POSTGRES_VAR).unwrap_or_else(|_| DEFAULT_POSTGRES_URL.to_owned())
}

pub fn clickhouse_url() -> String {
    std::env::var(CLICKHOUSE_VAR).unwrap_or_else(|_| DEFAULT_CLICKHOUSE_URL.to_owned())
}

pub fn valkey_url() -> String {
    std::env::var(VALKEY_VAR).unwrap_or_else(|_| DEFAULT_VALKEY_URL.to_owned())
}

fn urls() -> (String, String, String) {
    (postgres_url(), clickhouse_url(), valkey_url())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ownership {
    Test,
    AlwaysDropped,
    Unmigrated,
    Detached,
}

static SWEPT: AtomicBool = AtomicBool::new(false);

// Every test runs in a process of its own, and running the migrations took most of its setup;
// copying a database migrated once per set of migrations takes a fraction of that.
fn template_name() -> String {
    let mut hash = Sha256::new();
    for migration in kaeso_store::pg::MIGRATOR.iter() {
        hash.update(migration.version.to_le_bytes());
        hash.update(&migration.checksum);
    }
    let digest = hash.finalize();
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{TEMPLATE_PREFIX}{hex}")
}

const TEMPLATE_LOCK: i64 = 0x6b61_6573_6f74_0001;

async fn migrated_template(admin: &mut PgConnection, admin_url: &SecretString) -> String {
    let template = template_name();
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(TEMPLATE_LOCK)
        .execute(&mut *admin)
        .await
        .expect("lock the template database");
    let exists: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM pg_database WHERE datname = $1")
        .bind(&template)
        .fetch_optional(&mut *admin)
        .await
        .expect("look for the template database");
    if exists.is_none() {
        let building = format!("{template}_{}", Uuid::now_v7().simple());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {building}")))
            .execute(&mut *admin)
            .await
            .expect("create the template database");
        let mut url =
            url::Url::parse(admin_url.expose_secret()).expect("KAESO_TEST_POSTGRES_URL is a URL");
        url.set_path(&building);
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(url.as_str())
            .await
            .expect("connect to the template database");
        kaeso_store::pg::migrate(&pool)
            .await
            .expect("migrate the template database");
        pool.close().await;
        // The server may still count the closed session for a moment, and a database with a
        // session can be neither renamed nor copied.
        let mut renamed = false;
        for _ in 0..50 {
            if sqlx::query(sqlx::AssertSqlSafe(format!(
                "ALTER DATABASE {building} RENAME TO {template}"
            )))
            .execute(&mut *admin)
            .await
            .is_ok()
            {
                renamed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(renamed, "rename the template database {building}");
    }
    sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(TEMPLATE_LOCK)
        .execute(&mut *admin)
        .await
        .expect("unlock the template database");
    template
}

async fn create(
    kind: Kind,
    (pg, ch, vk): (String, String, String),
    ownership: Ownership,
) -> TestServices {
    let admin_url = SecretString::from(pg);
    let clickhouse_url = SecretString::from(ch);
    let mut admin = PgConnection::connect(admin_url.expose_secret())
        .await
        .expect("connect to KAESO_TEST_POSTGRES_URL");
    if !SWEPT.swap(true, Ordering::SeqCst) {
        match sweep_on(&mut admin, &clickhouse_url, SystemTime::now(), SWEEP_AGE).await {
            Ok(dropped) if !dropped.is_empty() => eprintln!(
                "kaeso-testkit: dropped {} unused test databases older than {} hours",
                dropped.len(),
                SWEEP_AGE.as_secs() / 3600
            ),
            Ok(_) => {}
            Err(e) => eprintln!("kaeso-testkit: could not sweep stale test databases: {e}"),
        }
    }

    let databases = Databases {
        name: format!("{}{}", kind.prefix(), Uuid::now_v7().simple()),
        admin_url,
        clickhouse_url,
        ownership,
        dropped: false,
    };
    let name = databases.name.clone();

    let template = match ownership {
        Ownership::Unmigrated => "template1".to_owned(),
        _ => migrated_template(&mut admin, &databases.admin_url).await,
    };
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE DATABASE {name} TEMPLATE {template}"
    )))
    .execute(&mut admin)
    .await
    .expect("create a test database");
    if kind == Kind::Test {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "COMMENT ON DATABASE {name} IS '{TEST_MARK}'"
        )))
        .execute(&mut admin)
        .await
        .expect("mark the test database");
    }
    let _ = admin.close().await;
    let mut url = url::Url::parse(databases.admin_url.expose_secret())
        .expect("KAESO_TEST_POSTGRES_URL is a URL");
    url.set_path(&name);
    let pg_url = SecretString::from(url.to_string());
    // The copy of the template is already migrated, and many tests reach PostgreSQL only through
    // the gateway's own pool; a connection costs a password handshake, so this pool opens its
    // first one when a test asks for it.
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect_lazy(url.as_str())
        .expect("KAESO_TEST_POSTGRES_URL is a PostgreSQL URL");

    let server = ClickHouse::new(&databases.clickhouse_url, "default").expect("ClickHouse client");
    let comment = match kind {
        Kind::Test => format!(" COMMENT '{TEST_MARK}'"),
        Kind::Development => String::new(),
    };
    server
        .client()
        .query(&format!("CREATE DATABASE ?{comment}"))
        .bind(Identifier(&name))
        .execute()
        .await
        .expect("create a test ClickHouse database");
    let clickhouse = ClickHouse::new(&databases.clickhouse_url, &name).expect("ClickHouse client");
    let valkey_url = SecretString::from(vk);
    let valkey_prefix = format!("kaeso:{name}:");
    let valkey = Valkey::new(&valkey_url, &valkey_prefix, None).expect("Valkey client");
    TestServices {
        pg: pool,
        pg_url,
        clickhouse,
        clickhouse_url: databases.clickhouse_url.clone(),
        clickhouse_database: name,
        valkey,
        valkey_url,
        valkey_prefix,
        databases,
    }
}

#[derive(Debug)]
struct Databases {
    name: String,
    admin_url: SecretString,
    clickhouse_url: SecretString,
    ownership: Ownership,
    dropped: bool,
}

impl Databases {
    fn keep(&self) -> bool {
        match self.ownership {
            Ownership::Detached => true,
            _ if self.dropped => true,
            Ownership::AlwaysDropped | Ownership::Unmigrated => false,
            Ownership::Test => keep_requested(&self.name),
        }
    }
    async fn drop_now(mut self) {
        if !self.keep()
            && let Err(e) = drop_databases(&self.admin_url, &self.clickhouse_url, &self.name).await
        {
            eprintln!("kaeso-testkit: {e}");
        }
        self.dropped = true;
    }
}

impl Drop for Databases {
    fn drop(&mut self) {
        if self.keep() {
            return;
        }
        self.dropped = true;
        let job = DropJob {
            name: self.name.clone(),
            admin_url: self.admin_url.clone(),
            clickhouse_url: self.clickhouse_url.clone(),
        };
        if !runtime_outlives_the_drop() {
            match job.start() {
                Ok(worker) => DropJob::finish(worker),
                Err(e) => eprintln!("kaeso-testkit: {e}"),
            }
            return;
        }
        let (start, signal) = std::sync::mpsc::channel::<()>();
        let worker = match job.start_after(signal) {
            Ok(worker) => worker,
            Err(e) => {
                eprintln!("kaeso-testkit: {e}");
                return;
            }
        };
        let mut deferred = Some((start, worker));
        let stored = AFTER_THE_TEST.try_with(|pending| {
            if let Some((start, worker)) = deferred.take() {
                let mut pending = pending.borrow_mut();
                pending.starts.push(start);
                pending.workers.push(worker);
            }
        });
        if stored.is_err()
            && let Some((start, worker)) = deferred.take()
        {
            drop(start);
            DropJob::finish(worker);
        }
    }
}

fn runtime_outlives_the_drop() -> bool {
    let on_a_test_thread = std::thread::current().name() != Some("main");
    let current_thread = tokio::runtime::Handle::try_current().is_ok_and(|runtime| {
        runtime.runtime_flavor() == tokio::runtime::RuntimeFlavor::CurrentThread
    });
    on_a_test_thread && current_thread
}

type Worker = std::thread::JoinHandle<()>;

struct DropJob {
    name: String,
    admin_url: SecretString,
    clickhouse_url: SecretString,
}

impl DropJob {
    fn run(self) {
        let outcome = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(fail("start a runtime to drop the test databases"))
            .and_then(|runtime| {
                runtime.block_on(drop_databases(
                    &self.admin_url,
                    &self.clickhouse_url,
                    &self.name,
                ))
            });
        if let Err(e) = outcome {
            eprintln!("kaeso-testkit: {e}");
        }
    }

    fn start(self) -> Result<Worker, ServicesError> {
        std::thread::Builder::new()
            .name("kaeso-testkit-drop".into())
            .spawn(move || self.run())
            .map_err(fail("start a thread to drop the test databases"))
    }

    fn start_after(self, signal: std::sync::mpsc::Receiver<()>) -> Result<Worker, ServicesError> {
        std::thread::Builder::new()
            .name("kaeso-testkit-drop".into())
            .spawn(move || {
                let _ = signal.recv();
                self.run();
            })
            .map_err(fail("start a thread to drop the test databases"))
    }

    fn finish(worker: Worker) {
        if worker.join().is_err() {
            eprintln!("kaeso-testkit: dropping the test databases panicked");
        }
    }
}

#[derive(Default)]
struct AfterTheTest {
    starts: Vec<std::sync::mpsc::Sender<()>>,
    workers: Vec<Worker>,
}

impl Drop for AfterTheTest {
    fn drop(&mut self) {
        self.starts.clear();
        for worker in self.workers.drain(..) {
            DropJob::finish(worker);
        }
    }
}

thread_local! {
    static AFTER_THE_TEST: std::cell::RefCell<AfterTheTest> =
        std::cell::RefCell::new(AfterTheTest::default());
}
fn keep_requested(name: &str) -> bool {
    let keep = std::env::var(KEEP_VAR).is_ok_and(|v| !v.is_empty() && v != "0");
    if keep {
        eprintln!("kaeso-testkit: kept the test databases {name} ({KEEP_VAR} is set)");
    }
    keep
}

pub fn is_services_name(name: &str) -> bool {
    let hex = name
        .strip_prefix(TEST_PREFIX)
        .or_else(|| name.strip_prefix(DEV_PREFIX));
    hex.is_some_and(|hex| {
        hex.len() == 32
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

pub fn created_at(name: &str) -> Option<SystemTime> {
    if !is_services_name(name) {
        return None;
    }
    let id = Uuid::try_parse(name.strip_prefix(TEST_PREFIX)?).ok()?;
    if id.get_version_num() != 7 {
        return None;
    }
    let (secs, nanos) = id.get_timestamp()?.to_unix();
    UNIX_EPOCH.checked_add(Duration::new(secs, nanos))
}

pub fn is_stale(name: &str, now: SystemTime, max_age: Duration) -> bool {
    created_at(name)
        .and_then(|at| now.duration_since(at).ok())
        .is_some_and(|age| age >= max_age)
}

pub async fn drop_databases(
    admin_url: &SecretString,
    clickhouse_url: &SecretString,
    name: &str,
) -> Result<(), ServicesError> {
    if !is_services_name(name) {
        return Err(ServicesError(format!(
            "refusing to drop {name:?}: not a test kit database name ({TEST_PREFIX}… or {DEV_PREFIX}…)"
        )));
    }
    let pg = async {
        let mut admin = PgConnection::connect(admin_url.expose_secret())
            .await
            .map_err(fail("connect to KAESO_TEST_POSTGRES_URL"))?;
        // DROP DATABASE … WITH (FORCE) looks only every 100 ms whether the sessions it ended are
        // gone; ending them first and looking every millisecond leaves it nothing to wait for.
        let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
            "DO $$ BEGIN \
               PERFORM pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{name}'; \
               FOR i IN 1..500 LOOP \
                 PERFORM pg_stat_clear_snapshot(); \
                 EXIT WHEN NOT EXISTS (SELECT FROM pg_stat_activity WHERE datname = '{name}'); \
                 PERFORM pg_sleep(0.001); \
               END LOOP; \
             END $$"
        )))
        .execute(&mut admin)
        .await;
        let dropped = sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
        )))
        .execute(&mut admin)
        .await
        .map_err(|e| ServicesError(format!("drop the PostgreSQL database {name}: {e}")));
        let _ = admin.close().await;
        dropped.map(|_| ())
    };
    let pg = pg.await;
    let ch = drop_clickhouse(clickhouse_url, name).await;
    pg.and(ch)
}

async fn drop_clickhouse(clickhouse_url: &SecretString, name: &str) -> Result<(), ServicesError> {
    let server =
        ClickHouse::new(clickhouse_url, "default").map_err(fail("KAESO_TEST_CLICKHOUSE_URL"))?;
    server
        .client()
        .query("DROP DATABASE IF EXISTS ? SYNC")
        .bind(Identifier(name))
        .execute()
        .await
        .map_err(|e| ServicesError(format!("drop the ClickHouse database {name}: {e}")))
}

pub async fn sweep(
    admin_url: &SecretString,
    clickhouse_url: &SecretString,
    now: SystemTime,
    max_age: Duration,
) -> Result<Vec<String>, ServicesError> {
    let mut admin = PgConnection::connect(admin_url.expose_secret())
        .await
        .map_err(fail("connect to KAESO_TEST_POSTGRES_URL"))?;
    let dropped = sweep_on(&mut admin, clickhouse_url, now, max_age).await;
    let _ = admin.close().await;
    dropped
}

async fn sweep_on(
    admin: &mut PgConnection,
    clickhouse_url: &SecretString,
    now: SystemTime,
    max_age: Duration,
) -> Result<Vec<String>, ServicesError> {
    let mut dropped = Vec::new();
    let idle: Vec<(String,)> = sqlx::query_as(
        "SELECT d.datname::text FROM pg_database d \
         WHERE d.datname ~ '^t_[0-9a-f]{32}$' \
           AND shobj_description(d.oid, 'pg_database') = $1 \
           AND NOT EXISTS (SELECT 1 FROM pg_stat_activity a WHERE a.datid = d.oid)",
    )
    .bind(TEST_MARK)
    .fetch_all(&mut *admin)
    .await
    .map_err(fail("list the test databases in PostgreSQL"))?;
    for (name,) in idle {
        if !is_stale(&name, now, max_age) {
            continue;
        }
        let drop = sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {name}"
        )))
        .execute(&mut *admin)
        .await;
        if drop.is_ok() {
            dropped.push(name);
        }
    }
    let remaining: HashSet<String> = sqlx::query_as::<_, (String,)>(
        "SELECT datname::text FROM pg_database WHERE datname ~ '^t_'",
    )
    .fetch_all(&mut *admin)
    .await
    .map_err(fail("list the test databases in PostgreSQL"))?
    .into_iter()
    .map(|(name,)| name)
    .collect();

    #[derive(clickhouse::Row, Deserialize)]
    struct Name {
        name: String,
    }
    let server =
        ClickHouse::new(clickhouse_url, "default").map_err(fail("KAESO_TEST_CLICKHOUSE_URL"))?;
    let marked = server
        .client()
        .query("SELECT name FROM system.databases WHERE match(name, '^t_[0-9a-f]{32}$') AND comment = ?")
        .bind(TEST_MARK)
        .fetch_all::<Name>()
        .await
        .map_err(fail("list the test databases in ClickHouse"))?;
    for Name { name } in marked {
        if remaining.contains(&name) || !is_stale(&name, now, max_age) {
            continue;
        }
        if drop_clickhouse(clickhouse_url, &name).await.is_ok() && !dropped.contains(&name) {
            dropped.push(name);
        }
    }
    Ok(dropped)
}

#[cfg(test)]
mod tests {

    use super::*;

    fn test_name(at: SystemTime) -> String {
        let since = at.duration_since(UNIX_EPOCH).unwrap();
        let ts = uuid::Timestamp::from_unix(uuid::NoContext, since.as_secs(), since.subsec_nanos());
        format!("{TEST_PREFIX}{}", Uuid::new_v7(ts).simple())
    }

    #[test]
    fn the_creation_time_comes_from_the_v7_uuid() {
        let now = SystemTime::now();
        let name = test_name(now - Duration::from_secs(7 * 3600));
        assert!(is_stale(&name, now, SWEEP_AGE));
        assert!(!is_stale(
            &name,
            now - Duration::from_secs(2 * 3600),
            SWEEP_AGE
        ));
        let fresh = format!("{TEST_PREFIX}{}", Uuid::now_v7().simple());
        assert!(!is_stale(&fresh, SystemTime::now(), SWEEP_AGE));
    }

    #[test]
    fn only_test_kit_names_can_be_stale() {
        let long_after = SystemTime::now() + Duration::from_secs(365 * 24 * 3600);
        let old = test_name(UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        assert!(is_stale(&old, long_after, SWEEP_AGE));
        let hex = old.strip_prefix(TEST_PREFIX).unwrap();
        for name in [
            format!("{DEV_PREFIX}{hex}"),
            format!("x_{hex}"),
            hex.to_uppercase(),
            format!("{TEST_PREFIX}550e8400e29b41d4a716446655440000"),
            format!("{TEST_PREFIX}{hex}; DROP DATABASE kaeso"),
            "kaeso".into(),
            "t_".into(),
        ] {
            assert!(!is_stale(&name, long_after, SWEEP_AGE), "{name}");
        }
        assert!(is_services_name(&format!("{DEV_PREFIX}{hex}")));
        assert!(!is_services_name("kaeso"));
        assert!(!is_services_name(&format!(
            "{TEST_PREFIX}{hex} WITH (FORCE)"
        )));
    }
}

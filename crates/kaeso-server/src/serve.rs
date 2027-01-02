use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use futures::FutureExt as _;
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto::Builder;
use kaeso_core::clock::{SharedClock, SystemClock};
use kaeso_crypto::{KeyRing, KeyRingError};
use kaeso_mail::{Instance, MailError, Mailer, SmtpSecurity, SmtpSettings, Transport};
use kaeso_store::StoreError;
use kaeso_store::clickhouse::ClickHouse;
use kaeso_store::pg::{self, instance};
use kaeso_store::valkey::Valkey;
use metrics_exporter_prometheus::PrometheusHandle;
use tokio::net::{TcpListener, TcpSocket};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tower::ServiceExt;

use crate::config::{Config, MailTransport, SmtpTls};
use crate::http::connection_timer::{ConnectionTimer, IdleConnections};
use crate::http::own_turn::OwnTurn;
use crate::state::{AppState, Parts};

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    KeyRing(#[from] KeyRingError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("cannot listen on {addr}: {error}")]
    Bind {
        addr: SocketAddr,
        error: std::io::Error,
    },
    #[error("serving failed: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Mail(#[from] MailError),
    #[error(transparent)]
    MasterKey(#[from] crate::services::master_key::MasterKeyError),
    #[error("told to stop before the start was complete")]
    Stopped,
}

const STORE_STARTUP_WAIT: Duration = Duration::from_secs(60);
const MAIL_FLUSH_WAIT: Duration = Duration::from_secs(10);
const HTTP2_PING_INTERVAL: Duration = Duration::from_secs(30);
const HTTP2_PING_TIMEOUT: Duration = Duration::from_secs(20);
const ACCEPT_RETRY_WAIT: Duration = Duration::from_secs(1);
const STORE_RETRY_WAIT: Duration = Duration::from_secs(2);
// ClickHouse often starts beside the gateway and answers a moment later, and every request's log
// waits in memory until its migrations have run.
const CLICKHOUSE_FIRST_RETRY_WAIT: Duration = Duration::from_millis(250);
const CLICKHOUSE_RETRY_WAIT: Duration = Duration::from_secs(5);
const CLICKHOUSE_WARNED_EVERY: Duration = Duration::from_secs(60);
const USAGE_FLUSH_INTERVAL: Duration = Duration::from_secs(10);
// Docker stops a container 10 s after its signal unless told otherwise, so while the gateway
// drains, what it has counted and logged is written every second, not at the very end alone.
pub(crate) const SHUTDOWN_FLUSH_INTERVAL: Duration = Duration::from_secs(1);
const METRICS_SHUTDOWN_GRACE: Duration = Duration::from_secs(1);
const IN_FLIGHT_SHUTDOWN_WAIT: Duration = Duration::from_secs(10);
const LOG_FLUSH_SHUTDOWN_WAIT: Duration = Duration::from_secs(10);
const USAGE_FLUSH_SHUTDOWN_WAIT: Duration = Duration::from_secs(10);
const REPLICA_LEAVE_WAIT: Duration = Duration::from_secs(10);
const TRACE_FLUSH_SHUTDOWN_WAIT: Duration = Duration::from_secs(5);
const OVERDUE_ANSWER_WAIT: Duration = Duration::from_secs(1);
const METRICS_MAX_CONNECTIONS: usize = 64;
// How long a stopping gateway leaves an unused connection open for a request that is on its way.
const LAST_REQUEST_WAIT: Duration = Duration::from_millis(100);
/// How many connections of apps may wait to be taken. The kernel drops the handshake of one that
/// doesn't fit, and its client tries again after 1, 3 and 7 seconds. Linux lets no more wait than
/// `net.core.somaxconn`, 4,096 unless somebody changed it, and macOS no more than 128.
pub const WAITING_CONNECTIONS: u32 = if cfg!(target_os = "linux") { 4096 } else { 128 };
const METRICS_WAITING_CONNECTIONS: u32 = 128;
// How long a stopping gateway goes on taking connections beyond those that can have waited.
const LAST_CONNECTIONS_WITHIN: Duration = Duration::from_millis(100);

/// How long the requests of a gateway that hands over may still run: longer than a provider's
/// stream may be silent. Its image says so in the label `app.kaeso.hands-over`, in seconds.
pub const HAND_OVER_GRACE: Duration = Duration::from_secs(600);

// Until when open requests may run once the gateway takes no new ones.
struct TimeLeft {
    usual: Duration,
    told_to_stop: CancellationToken,
    hands_over: CancellationToken,
}

impl TimeLeft {
    async fn over(self) {
        if !self.told_to_stop.is_cancelled() && self.hands_over.is_cancelled() {
            tokio::select! {
                () = tokio::time::sleep(HAND_OVER_GRACE.max(self.usual)) => return,
                () = self.told_to_stop.cancelled() => {}
            }
        }
        tokio::time::sleep(self.usual).await;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Connections {
    pub header_read_timeout: Duration,
    pub idle_timeout: Duration,
    pub max: usize,
    /// Whether `kaeso_connections_open` and `kaeso_connections_max` count this listener's
    /// connections: the public listener's, not the metrics listener's.
    pub metered: bool,
}

#[derive(Debug, Default)]
pub struct Overrides {
    pub clock: Option<SharedClock>,
    pub mail: Option<Transport>,
    pub limits: Option<Arc<dyn crate::model_api::hooks::Limits>>,
    pub sink: Option<Arc<dyn crate::model_api::hooks::Sink>>,
    pub dns: Option<Arc<dyn crate::services::dns::TxtLookup>>,
    pub accounts: Option<crate::services::provider_accounts::Endpoints>,
    pub kpmr: Option<Arc<kaeso_core::kpmr::Catalogue>>,
}

pub async fn prepare(config: Config) -> Result<AppState, ServeError> {
    prepare_with(config, Overrides::default()).await
}

pub async fn prepare_with(config: Config, overrides: Overrides) -> Result<AppState, ServeError> {
    Box::pin(prepare_until(config, overrides, &CancellationToken::new())).await
}

/// Ends with [`ServeError::Stopped`] once `stop` is cancelled, but never in the middle of the
/// PostgreSQL migrations.
pub async fn prepare_until(
    config: Config,
    overrides: Overrides,
    stop: &CancellationToken,
) -> Result<AppState, ServeError> {
    let keyring = KeyRing::parse(&config.master_keys)?;
    let pool = pg::connect(
        &config.postgres.url,
        config.postgres.pool_size,
        config.postgres.tcp(),
    )?;
    migrate_postgres(&pool, stop).await?;
    if stop.is_cancelled() {
        pool.close().await;
        return Err(ServeError::Stopped);
    }
    crate::services::master_key::check(&pool, &keyring).await?;
    let clickhouse = config
        .clickhouse
        .url
        .as_ref()
        .map(|url| {
            ClickHouse::new(url, &config.clickhouse.database)
                .map(|ch| ch.with_read_wait(config.clickhouse.read_timeout))
        })
        .transpose()?;
    let valkey = Valkey::new(
        &config.valkey.url,
        &config.valkey.key_prefix,
        config.valkey.ca(),
    )?;
    instance::seed(&pool, &instance_defaults(&config)).await?;
    pg::updates::seed(&pool, &crate::services::updates::defaults(&config)).await?;
    let transport = overrides.mail.unwrap_or_else(|| mail_transport(&config));
    let mailer = mailer_with(&config, transport)?;
    let state = AppState::new(Parts {
        config,
        pg: pool,
        clickhouse,
        valkey,
        keyring,
        clock: overrides.clock.unwrap_or_else(|| Arc::new(SystemClock)),
        mailer,
        limits: overrides.limits,
        sink: overrides.sink,
        dns: overrides.dns,
        accounts: overrides.accounts,
        kpmr: overrides.kpmr,
    });
    pg::usage_report::seed(&state.pg).await?;
    crate::services::usage::spool::spawn_journal(&state);
    crate::services::kpmr::init(&state).await?;
    crate::services::exchange_rates::load(&state).await?;
    // Serving starts ClickHouse's migrations.
    if stop.is_cancelled() {
        state.pg.close().await;
        return Err(ServeError::Stopped);
    }
    Ok(state)
}

/// `kaeso-instance mail test`: sends a test email with the mailer the settings describe, without a
/// database, and gives what the mail server answered when it refused.
pub async fn send_test_email(config: &Config, to: &str) -> Result<(), MailError> {
    send_test_email_with(config, mail_transport(config), to).await
}

pub async fn send_test_email_with(
    config: &Config,
    transport: Transport,
    to: &str,
) -> Result<(), MailError> {
    let email = kaeso_mail::templates::test_from(
        kaeso_mail::Locale::En,
        to,
        kaeso_mail::templates::TestFrom::Command,
    );
    mailer_with(config, transport)?.send_now(email).await
}

fn mailer_with(config: &Config, transport: Transport) -> Result<Mailer, MailError> {
    Mailer::start(
        transport,
        &config.smtp.from,
        Instance::new(config.public_url.as_str()),
    )
}

fn mail_transport(config: &Config) -> Transport {
    match (config.mail.transport, &config.smtp.host) {
        (MailTransport::Smtp, Some(host)) => Transport::Smtp(SmtpSettings {
            host: host.clone(),
            port: config.smtp.port,
            security: match config.smtp.tls {
                SmtpTls::Starttls => SmtpSecurity::Starttls,
                SmtpTls::Tls => SmtpSecurity::Tls,
                SmtpTls::None => SmtpSecurity::None,
            },
            credentials: config.smtp.user.clone().zip(config.smtp.password.clone()),
        }),
        _ => Transport::Log,
    }
}

const PASSWORD_HELP: &str =
    "https://docs.kaeso.app/self-hosting/troubleshooting#postgresql-refuses-the-gateways-password";

async fn migrate_postgres(pool: &sqlx::PgPool, stop: &CancellationToken) -> Result<(), ServeError> {
    let deadline = tokio::time::Instant::now() + STORE_STARTUP_WAIT;
    loop {
        // The wait for PostgreSQL and for other gateways' migrations may be cut short, this
        // gateway's own migrations may not.
        let turn = tokio::select! {
            biased;
            () = stop.cancelled() => return Err(ServeError::Stopped),
            turn = pg::migration_turn(pool) => turn,
        };
        let migrated = match turn {
            Ok(connection) => pg::migrate_in_turn(connection).await,
            Err(e) => Err(e),
        };
        match migrated {
            Ok(()) => return Ok(()),
            Err(e @ StoreError::Migrate(_)) => return Err(e.into()),
            Err(e) if tokio::time::Instant::now() < deadline => {
                if e.is_postgres_password_refused() {
                    tracing::warn!(error = %e, "PostgreSQL refuses the user or password of KAESO_POSTGRES_URL; it keeps the password it was first set up with, so use that one or change it in PostgreSQL ({PASSWORD_HELP}); retrying");
                } else {
                    tracing::warn!(error = %e, "PostgreSQL is not reachable yet; retrying");
                }
                tokio::select! {
                    () = stop.cancelled() => return Err(ServeError::Stopped),
                    () = tokio::time::sleep(STORE_RETRY_WAIT) => {}
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
}

/// `kaeso-instance migrate`'s ClickHouse half, which waits for a ClickHouse that starts beside it.
/// `false` while request logs are off.
pub async fn migrate_clickhouse(state: &AppState) -> Result<bool, StoreError> {
    let Some(clickhouse) = &state.clickhouse else {
        return Ok(false);
    };
    let deadline = tokio::time::Instant::now() + STORE_STARTUP_WAIT;
    loop {
        match clickhouse.migrate(&state.pg).await {
            Ok(()) => return Ok(true),
            Err(e) if e.is_unavailable() && tokio::time::Instant::now() < deadline => {
                tracing::warn!(error = %e, "ClickHouse is not reachable yet; retrying");
                tokio::time::sleep(STORE_RETRY_WAIT).await;
            }
            Err(e) => return Err(e),
        }
    }
}

fn instance_defaults(config: &Config) -> instance::InstanceSettings {
    let i = &config.instance;
    let days = |d: u32| i32::try_from(d).unwrap_or(i32::MAX);
    instance::InstanceSettings {
        org_creation: i.org_creation.as_str().to_owned(),
        account_creation: i.account_creation.as_str().to_owned(),
        allowed_domains: Vec::new(),
        metadata_retention_days: days(i.metadata_retention_days),
        content_retention_days: days(i.content_retention_days),
        max_metadata_retention_days: days(i.max_metadata_retention_days),
        max_content_retention_days: days(i.max_content_retention_days),
        org_deletion: i.org_deletion,
        org_deletion_grace_days: days(i.org_deletion_grace_days),
        timezone: i.timezone.trim().to_owned(),
        setup_completed_at: None,
    }
}

pub fn spawn_clickhouse_migrations(state: AppState, shutdown: CancellationToken) {
    let Some(clickhouse) = state.clickhouse.clone() else {
        tracing::info!("request logs are off: KAESO_CLICKHOUSE_URL is not set");
        return;
    };
    tokio::spawn(async move {
        let mut next_wait = CLICKHOUSE_FIRST_RETRY_WAIT;
        let mut warned = None::<(tokio::time::Instant, String)>;
        loop {
            let wait = match clickhouse.migrate(&state.pg).await {
                Ok(()) => {
                    // An insert before the migrations may have kept the old columns.
                    clickhouse.forget_columns().await;
                    state.logs.note_disk(Ok(()));
                    state.set_clickhouse_migrated();
                    if warned.is_some() {
                        tracing::info!("ClickHouse is reachable; its migrations have run");
                    }
                    return;
                }
                Err(e) if e.is_unavailable() => {
                    let reason = e.to_string();
                    let known = warned.as_ref().is_some_and(|(at, said)| {
                        *said == reason && at.elapsed() < CLICKHOUSE_WARNED_EVERY
                    });
                    if known {
                        tracing::debug!(error = %e, "ClickHouse is not reachable; retrying its migrations");
                    } else {
                        tracing::warn!(error = %e, "ClickHouse is not reachable; retrying its migrations");
                        warned = Some((tokio::time::Instant::now(), reason));
                    }
                    let wait = next_wait;
                    next_wait = (wait * 2).min(CLICKHOUSE_RETRY_WAIT);
                    wait
                }
                Err(e) => {
                    state.logs.note_disk(Err(&e));
                    tracing::error!(error = %e, "ClickHouse migrations failed; request logs are not written");
                    CLICKHOUSE_RETRY_WAIT
                }
            };
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(wait) => {}
            }
        }
    });
}

pub fn spawn_usage_flusher(state: AppState, draining: CancellationToken, stop: CancellationToken) {
    tokio::spawn(async move {
        loop {
            let every = if draining.is_cancelled() {
                SHUTDOWN_FLUSH_INTERVAL
            } else {
                USAGE_FLUSH_INTERVAL
            };
            tokio::select! {
                () = stop.cancelled() => return,
                () = draining.cancelled(), if !draining.is_cancelled() => {}
                () = tokio::time::sleep(every) => {}
            }
            match crate::services::usage::flush(&state).await {
                Ok(_) => crate::services::limits::settle_owed(&state).await,
                Err(e) => {
                    tracing::warn!(error = %e, retry_in = ?USAGE_FLUSH_INTERVAL, "cannot write usage; retrying");
                }
            }
        }
    });
}

pub async fn run(
    state: AppState,
    metrics: PrometheusHandle,
    signal: impl Future<Output = ()> + Send + 'static,
) -> Result<(), ServeError> {
    let stop = CancellationToken::new();
    let told = stop.clone();
    tokio::spawn(async move {
        signal.await;
        told.cancel();
    });
    run_until(state, metrics, stop, CancellationToken::new()).await
}

/// Serves until it is told to `stop`, after which open requests have the shutdown grace, or that
/// it `hands_over`: another gateway serves beside it, so nobody waits for this one to end, and
/// open requests have [`HAND_OVER_GRACE`]. A `stop` after that still counts.
pub async fn run_until(
    state: AppState,
    metrics: PrometheusHandle,
    stop: CancellationToken,
    hands_over: CancellationToken,
) -> Result<(), ServeError> {
    let shutdown = CancellationToken::new();
    crate::services::kpmr::spawn_reloader(&state);
    spawn_clickhouse_migrations(state.clone(), shutdown.clone());
    let beat = crate::jobs::spawn_all(&state, &shutdown);
    let upkeep = metrics.clone();
    crate::metrics::spawn_upkeep(move || upkeep.run_upkeep(), shutdown.clone());
    let flushing = CancellationToken::new();
    spawn_usage_flusher(state.clone(), shutdown.clone(), flushing.clone());
    crate::services::limits::others::listen(&state);
    crate::services::usage::spool::spawn_replay(state.clone());
    crate::services::logs::spawn_writer(state.clone(), shutdown.clone(), flushing.clone());
    crate::services::otel::spawn_exporter(state.clone(), shutdown.clone(), flushing.clone());
    crate::services::response_cache::spawn_memory_watch(state.clone(), shutdown.clone());
    state
        .caches
        .spawn_keep_warm(state.config.postgres.pool_size, shutdown.clone());
    tokio::spawn(pg::close_unused(state.pg.clone(), pg::LOOK_EVERY));
    // As long as open requests run, which may be minutes.
    crate::services::agent_protection::spawn_reload(state.clone(), flushing.clone());
    crate::services::running::publish::spawn(state.clone(), flushing.clone());
    crate::services::measurements::spawn_writer(state.clone(), flushing.clone());

    crate::services::settings_to_check::spawn_announce(state.clone(), shutdown.clone());
    crate::setup::announce(&state).await;
    crate::services::usage_report::announce(&state).await;
    // A restarted gateway says whether it is outdated before the update check's next run.
    crate::services::updates::report_available(&state).await;

    let config = &state.config;
    let public = bind(config.listen, WAITING_CONNECTIONS)?;
    let internal = bind(config.metrics_listen, METRICS_WAITING_CONNECTIONS)?;
    tracing::info!(listen = %config.listen, metrics = %config.metrics_listen, "Kaeso gateway is listening");

    let time_left = TimeLeft {
        usual: config.shutdown_grace,
        told_to_stop: stop.clone(),
        hands_over: hands_over.clone(),
    };
    let app = crate::app::router(state.clone());
    let metrics_app = crate::metrics::router(metrics);
    let trigger = shutdown.clone();
    let closing = state.running.closing();
    let stopping = state.clone();
    let overdue = CancellationToken::new();
    let time_up = overdue.clone();
    tokio::spawn(async move {
        tokio::select! {
            biased;
            () = stop.cancelled() => {
                tracing::info!("shutting down: no new connections; waiting for in-flight requests");
            }
            () = hands_over.cancelled() => {
                tracing::info!(at_most = ?HAND_OVER_GRACE, "handing over: no new connections; waiting for in-flight requests");
            }
        }
        trigger.cancel();
        closing.cancel();
        stopping.evals.close();
        time_left.over().await;
        time_up.cancel();
    });
    let header_read_timeout = config.server.header_read_timeout;
    let idle_timeout = config.server.idle_timeout;
    let (public, internal) = tokio::join!(
        serve_until_time_is_up(
            public,
            app,
            shutdown.clone(),
            overdue.clone().cancelled_owned(),
            Connections {
                header_read_timeout,
                idle_timeout,
                max: config.server.max_connections,
                metered: true,
            },
            state.in_flight.cutter()
        ),
        serve_until(
            internal,
            metrics_app,
            shutdown.clone(),
            METRICS_SHUTDOWN_GRACE,
            Connections {
                header_read_timeout,
                idle_timeout,
                max: METRICS_MAX_CONNECTIONS,
                metered: false,
            },
            CancellationToken::new()
        ),
    );
    public?;
    internal?;
    // Realtime sessions have left their connection, so the listener didn't wait for them.
    if !state.in_flight.end_by_themselves(&overdue).await {
        tracing::warn!("sessions still open after the shutdown grace period; ending them");
    }
    let open = state.in_flight.end(IN_FLIGHT_SHUTDOWN_WAIT).await;
    if open > 0 {
        tracing::error!(open, "requests could not record their outcome at shutdown");
    }
    flushing.cancel();
    // Usage goes to PostgreSQL and logs to ClickHouse: each gets its own window, side by side, so
    // the stop takes no longer than with one of them.
    let (usage, written, (), _) = tokio::join!(
        crate::services::usage::flush_at_shutdown(&state, USAGE_FLUSH_SHUTDOWN_WAIT),
        crate::services::logs::flush_all(&state, LOG_FLUSH_SHUTDOWN_WAIT),
        state.measurements.write(&state.valkey, state.clock.now()),
        // Out of the replica count before the pool closes; a beat stuck on PostgreSQL can't hold the stop.
        tokio::time::timeout(REPLICA_LEAVE_WAIT, beat),
    );
    tracing::info!(rows = usage.written, "usage written");
    let left = state.logs.held();
    if left > 0 {
        tracing::error!(
            written,
            left,
            "request logs could not all be written at shutdown"
        );
    } else {
        tracing::info!(rows = written, "request logs written");
    }
    if state.otel.is_some() {
        let spans = crate::services::otel::flush_all(&state, TRACE_FLUSH_SHUTDOWN_WAIT).await;
        tracing::info!(spans, "traces exported");
    }
    if tokio::time::timeout(MAIL_FLUSH_WAIT, state.mailer.flush())
        .await
        .is_err()
    {
        tracing::error!(wait = ?MAIL_FLUSH_WAIT, "queued emails could not all be sent at shutdown");
    }
    kaeso_store::pg::close_lock_connections().await;
    state.pg.close().await;
    tracing::info!("Kaeso gateway stopped");
    Ok(())
}

fn bind(addr: SocketAddr, waiting: u32) -> Result<TcpListener, ServeError> {
    listen(addr, waiting).map_err(|error| ServeError::Bind { addr, error })
}

// `TcpListener::bind`, which lets 128 connections wait, but for that number.
fn listen(addr: SocketAddr, waiting: u32) -> std::io::Result<TcpListener> {
    let socket = match addr {
        SocketAddr::V4(_) => TcpSocket::new_v4()?,
        SocketAddr::V6(_) => TcpSocket::new_v6()?,
    };
    // On Windows it would let another program take the port over.
    #[cfg(not(windows))]
    socket.set_reuseaddr(true)?;
    socket.bind(addr)?;
    socket.listen(waiting)
}

pub async fn serve_until(
    listener: TcpListener,
    router: Router,
    shutdown: CancellationToken,
    grace: Duration,
    connections: Connections,
    overdue: CancellationToken,
) -> Result<(), std::io::Error> {
    let stopped = shutdown.clone();
    let time_up = async move {
        stopped.cancelled().await;
        tokio::time::sleep(grace).await;
    };
    serve_until_time_is_up(listener, router, shutdown, time_up, connections, overdue).await
}

async fn serve_until_time_is_up(
    listener: TcpListener,
    router: Router,
    shutdown: CancellationToken,
    time_up: impl Future<Output = ()>,
    connections: Connections,
    overdue: CancellationToken,
) -> Result<(), std::io::Error> {
    let kill = CancellationToken::new();
    let server = accept_until(
        listener,
        router,
        shutdown.clone(),
        connections,
        kill.clone(),
    );
    let mut server = tokio::spawn(server);
    tokio::select! {
        result = &mut server => return flatten(result),
        () = shutdown.cancelled() => {}
    }
    tokio::select! {
        result = &mut server => return flatten(result),
        () = time_up => {}
    }
    tracing::warn!("requests still open after the shutdown grace period; ending them");
    overdue.cancel();
    if let Ok(result) = tokio::time::timeout(OVERDUE_ANSWER_WAIT, &mut server).await {
        return flatten(result);
    }
    tracing::warn!("connections still open after their requests were ended; closing them");
    kill.cancel();
    flatten(server.await)
}

fn flatten(result: Result<std::io::Result<()>, tokio::task::JoinError>) -> std::io::Result<()> {
    match result {
        Ok(r) => r,
        Err(e) => Err(std::io::Error::other(e)),
    }
}

fn connection_builder(header_read_timeout: Duration) -> Builder<TokioExecutor> {
    let mut builder = Builder::new(TokioExecutor::new());
    builder.http1().header_read_timeout(header_read_timeout);
    builder
        .http2()
        .timer(TokioTimer::new())
        .keep_alive_interval(HTTP2_PING_INTERVAL)
        .keep_alive_timeout(HTTP2_PING_TIMEOUT);
    builder
}

struct OpenConnection;

impl OpenConnection {
    fn start() -> OpenConnection {
        metrics::gauge!(crate::metrics::CONNECTIONS_OPEN).increment(1.0);
        OpenConnection
    }
}

impl Drop for OpenConnection {
    fn drop(&mut self) {
        metrics::gauge!(crate::metrics::CONNECTIONS_OPEN).decrement(1.0);
    }
}

async fn accept_until(
    listener: TcpListener,
    router: Router,
    shutdown: CancellationToken,
    limits: Connections,
    kill: CancellationToken,
) -> std::io::Result<()> {
    let header_read_timeout = limits.header_read_timeout;
    let builder = Arc::new(connection_builder(header_read_timeout));
    let connections = TaskTracker::new();
    let slots = Arc::new(Semaphore::new(limits.max));
    let idle = Arc::new(IdleConnections {
        timeout: limits.idle_timeout,
        slots: slots.clone(),
        max: limits.max,
    });
    if limits.metered {
        metrics::gauge!(crate::metrics::CONNECTIONS_MAX).set(limits.max as f64);
    }
    let serve = {
        let (shutdown, kill) = (shutdown.clone(), kill.clone());
        move |(stream, peer): (tokio::net::TcpStream, SocketAddr),
              first_request_within: Duration| {
            if let Err(e) = stream.set_nodelay(true) {
                tracing::debug!(error = %e, "cannot turn off Nagle's algorithm on a connection");
            }
            hold_little_unsent(&stream);
            serve_connection(
                builder.clone(),
                (stream, peer),
                router.clone(),
                shutdown.clone(),
                first_request_within,
                idle.clone(),
                kill.clone(),
            )
        }
    };
    let open = || limits.metered.then(OpenConnection::start);
    let mut full = false;
    loop {
        let slot = match slots.clone().try_acquire_owned() {
            Ok(slot) => {
                full = false;
                slot
            }
            Err(_) => {
                if !full {
                    tracing::warn!(
                        max = limits.max,
                        "the gateway serves its most connections at once; new ones wait"
                    );
                    full = true;
                }
                tokio::select! {
                    slot = slots.clone().acquire_owned() => match slot {
                        Ok(slot) => slot,
                        Err(_) => break,
                    },
                    () = shutdown.cancelled() => break,
                }
            }
        };
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            () = shutdown.cancelled() => break,
        };
        let connection = match accepted {
            Ok(connection) => connection,
            Err(e) if is_connection_error(&e) => continue,
            Err(e) => {
                tracing::warn!(error = %e, "cannot accept a connection; retrying");
                tokio::time::sleep(ACCEPT_RETRY_WAIT).await;
                continue;
            }
        };
        let served = serve(connection, header_read_timeout);
        connections.spawn(connection_task(served, open(), slot));
    }
    // The kernel resets what still waits when the listener closes, and a proxy that had a connection
    // doesn't send its request to another gateway: this one may have begun with it.
    let stopped = tokio::time::Instant::now();
    let mut last = Vec::new();
    if let Err(e) = take_the_last(listener, WAITING_CONNECTIONS as usize, &mut last) {
        tracing::warn!(error = %e, "cannot take the connections that waited as the gateway stopped");
    }
    for (stream, peer) in last {
        // Asked of the kernel, as the runtime hears of thousands in turns.
        let has_asked = !matches!(stream.peek(&mut [0; 1]), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock);
        let stream = match tokio::net::TcpStream::from_std(stream) {
            Ok(stream) => stream,
            Err(e) => {
                tracing::warn!(error = %e, "cannot serve a connection that waited as the gateway stopped");
                continue;
            }
        };
        let (serve, slots, kill) = (serve.clone(), slots.clone(), kill.clone());
        let open = open();
        connections.spawn(async move {
            let _open = open;
            // One that says nothing takes no place from those that ask.
            let asks = if has_asked {
                stream.readable().await.is_ok()
            } else {
                let asks = tokio::time::timeout(LAST_REQUEST_WAIT, stream.readable()).await;
                matches!(asks, Ok(Ok(())))
            };
            if !asks {
                return;
            }
            let _slot = tokio::select! {
                slot = slots.acquire_owned() => slot,
                () = kill.cancelled() => return,
            };
            // Together they have the time one has for its first request, so that many that never finish
            // it can't hold the stop up round after round.
            let left = header_read_timeout.saturating_sub(stopped.elapsed());
            serve((stream, peer), left).await;
        });
    }
    connections.close();
    connections.wait().await;
    Ok(())
}

// Takes the connections that wait, straight from the kernel, as the runtime may not have heard of all
// of them yet, and closes the listener at the first moment none does. Linux lets no others in meanwhile.
// Elsewhere a flood could go on, which must neither hold the stop nor use up the gateway's files: so it
// takes at most twice as many as can have waited, and those beyond them only for a moment. What is still
// lost is a connection whose handshake is under way as the listener closes: only the kernel could refuse
// it before the client has it.
fn take_the_last(
    listener: TcpListener,
    can_wait: usize,
    taken: &mut Vec<(std::net::TcpStream, SocketAddr)>,
) -> std::io::Result<()> {
    let listener = listener.into_std()?;
    #[cfg(target_os = "linux")]
    {
        if let Err(e) = socket2::SockRef::from(&listener).listen(0) {
            tracing::debug!(error = %e, "cannot stop the kernel from letting connections in");
        }
    }
    let until = std::time::Instant::now() + LAST_CONNECTIONS_WITHIN;
    for _ in 0..can_wait.saturating_mul(2) {
        match listener.accept() {
            Ok((stream, peer)) => {
                stream.set_nonblocking(true)?;
                taken.push((stream, peer));
            }
            Err(e) if is_connection_error(&e) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) => return Err(e),
        }
        // The kernel lets one more wait than it was asked to.
        if taken.len() > can_wait && std::time::Instant::now() >= until {
            break;
        }
    }
    Ok(())
}

// Not awaited inside an `async` block, which would keep a second copy of the connection's state in
// the task that every open connection holds.
fn connection_task(
    served: impl Future<Output = ()>,
    open: Option<OpenConnection>,
    slot: tokio::sync::OwnedSemaphorePermit,
) -> impl Future<Output = ()> {
    served.map(move |()| drop((open, slot)))
}

// Linux grows a connection's send buffer to megabytes, and a stream writes into it until it is
// full however little the app reads. Past this much unsent, the socket stops taking more, so a
// stream whose app stopped reading stops reading its provider too (see `READ_AHEAD`).
#[cfg(target_os = "linux")]
const UNSENT_LIMIT: u32 = 128 * 1024;

#[cfg(target_os = "linux")]
fn hold_little_unsent(stream: &tokio::net::TcpStream) {
    if let Err(e) = socket2::SockRef::from(stream).set_tcp_notsent_lowat(UNSENT_LIMIT) {
        tracing::debug!(error = %e, "cannot limit the unsent bytes of a connection");
    }
}

#[cfg(not(target_os = "linux"))]
fn hold_little_unsent(_: &tokio::net::TcpStream) {}

fn is_connection_error(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};
    matches!(
        e.kind(),
        ConnectionRefused | ConnectionAborted | ConnectionReset
    )
}

// What a connection's requests tell the task that holds it.
#[derive(Debug, Default)]
struct Requests {
    // The first one came, or one after the signal.
    news: tokio::sync::Notify,
    any: AtomicBool,
    http2: AtomicBool,
    unanswered: AtomicUsize,
}

struct Unanswered(Arc<Requests>);

impl Unanswered {
    fn start(requests: &Arc<Requests>, version: axum::http::Version, stopping: bool) -> Unanswered {
        requests.unanswered.fetch_add(1, Ordering::AcqRel);
        if version == axum::http::Version::HTTP_2 {
            requests.http2.store(true, Ordering::Release);
        }
        if !requests.any.swap(true, Ordering::AcqRel) || stopping {
            requests.news.notify_one();
        }
        Unanswered(requests.clone())
    }
}

impl Drop for Unanswered {
    fn drop(&mut self) {
        self.0.unanswered.fetch_sub(1, Ordering::AcqRel);
    }
}

async fn serve_connection(
    builder: Arc<Builder<TokioExecutor>>,
    (stream, peer): (tokio::net::TcpStream, SocketAddr),
    router: Router,
    shutdown: CancellationToken,
    first_request_within: Duration,
    idle: Arc<IdleConnections>,
    kill: CancellationToken,
) {
    let (shutdown, kill) = (shutdown.child_token(), kill.child_token());
    let requests = Arc::new(Requests::default());
    let (asked, signal) = (requests.clone(), shutdown.clone());
    let service = service_fn(move |request: axum::http::Request<Incoming>| {
        let stopping = signal.is_cancelled();
        let unanswered = Unanswered::start(&asked, request.version(), stopping);
        let router = router.clone();
        async move {
            if stopping {
                // The task below gets its turn before the answer, which then says that the connection closes.
                tokio::task::yield_now().await;
            }
            let mut request = request.map(Body::new);
            request.extensions_mut().insert(ConnectInfo(peer));
            let response = router.oneshot(request).await;
            drop(unanswered);
            response
        }
    });
    let mut builder = Builder::clone(&builder);
    builder.http1().timer(ConnectionTimer::new(idle));
    // Realtime sessions upgrade the connection (RFC 6455, section 4.2.2).
    let connection = builder.serve_connection_with_upgrades(TokioIo::new(stream), service);
    let mut connection = std::pin::pin!(connection);
    let turn = OwnTurn::default();
    let first_by = tokio::time::Instant::now() + first_request_within;
    let deadline = tokio::time::sleep_until(first_by);
    let mut deadline = std::pin::pin!(deadline);
    let mut arrived = false;
    let mut stopping = false;
    // hyper closes a connection between two requests at once when told to end it, even with a request
    // in the socket. So one that is unused at the signal waits for a last request first; HTTP/2 has
    // GOAWAY for that.
    let mut ending = false;
    loop {
        tokio::select! {
            // First, so a request that has arrived counts before the wait for it is over.
            biased;
            result = turn.of(connection.as_mut()) => {
                if let Err(e) = result {
                    tracing::debug!(error = %e, peer = %peer, "a connection ended with an error");
                }
                return;
            }
            () = kill.cancelled() => {
                tracing::debug!(peer = %peer, "closing a connection after the shutdown grace period");
                return;
            }
            () = requests.news.notified() => {
                arrived = true;
                if shutdown.is_cancelled() && !ending {
                    (stopping, ending) = (true, true);
                    connection.as_mut().graceful_shutdown();
                }
            }
            () = shutdown.cancelled(), if !stopping => {
                stopping = true;
                if requests.http2.load(Ordering::Acquire) || requests.unanswered.load(Ordering::Acquire) > 0 {
                    ending = true;
                    connection.as_mut().graceful_shutdown();
                } else {
                    let last = tokio::time::Instant::now() + LAST_REQUEST_WAIT;
                    deadline.as_mut().reset(last);
                }
            }
            () = deadline.as_mut(), if !arrived || (stopping && !ending) => {
                if !stopping || ending {
                    tracing::debug!(peer = %peer, "no request arrived in time; closing the connection");
                    return;
                }
                ending = true;
                connection.as_mut().graceful_shutdown();
                // One that has begun its first request keeps the time every first request has.
                deadline.as_mut().reset(first_by);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_connection_keeps_its_state_once() {
        let state = [0u8; 4096];
        let served = async move {
            tokio::task::yield_now().await;
            std::hint::black_box(&state);
        };
        let held = std::mem::size_of_val(&served);
        let slot = Arc::new(Semaphore::new(1)).try_acquire_owned().unwrap();
        let task = connection_task(served, None, slot);
        assert!(std::mem::size_of_val(&task) < held + 64);
    }

    #[tokio::test]
    async fn a_stopping_gateway_takes_no_flood_of_connections() {
        let listener = bind(SocketAddr::from(([127, 0, 0, 1], 0)), WAITING_CONNECTIONS).unwrap();
        let addr = listener.local_addr().unwrap();
        let waiting: Vec<_> = (0..5)
            .map(|_| std::net::TcpStream::connect(addr).unwrap())
            .collect();
        let mut taken = Vec::new();
        take_the_last(listener, 2, &mut taken).unwrap();
        let taken: Vec<_> = taken.into_iter().map(|(_, peer)| peer).collect();
        let first: Vec<_> = waiting.iter().map(|c| c.local_addr().unwrap()).collect();
        assert_eq!(taken, first[..4], "twice as many as can wait");
        assert!(
            std::net::TcpStream::connect(addr).is_err(),
            "the listener is closed"
        );
    }

    // Both ends of every connection are files of this process, and many systems start one with 1,024.
    #[cfg(target_os = "linux")]
    fn allow_many_files() {
        use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
        let maximum = getrlimit(Resource::Nofile).maximum;
        let current = maximum;
        setrlimit(Resource::Nofile, Rlimit { current, maximum }).unwrap();
    }

    // As many clients as were connected at their first try, each with its request sent, while the gateway
    // takes nobody. One the kernel had no room for would try again after a second.
    #[cfg(target_os = "linux")]
    fn a_thousand_wait_at(addr: SocketAddr) -> Vec<std::net::TcpStream> {
        use std::io::Write;
        let room = std::fs::read_to_string("/proc/sys/net/core/somaxconn").unwrap();
        let room: u32 = room.trim().parse().unwrap();
        assert!(
            room >= 1_000,
            "net.core.somaxconn is {room} here; the test needs 1,000"
        );
        allow_many_files();
        (0..1_000)
            .map(|i| {
                let at_once = Duration::from_millis(900);
                let mut client = std::net::TcpStream::connect_timeout(&addr, at_once)
                    .unwrap_or_else(|e| panic!("connection {i} has to try again: {e}"));
                client
                    .set_read_timeout(Some(Duration::from_secs(30)))
                    .unwrap();
                client
                    .write_all(b"GET / HTTP/1.1\r\nhost: kaeso.test\r\nconnection: close\r\n\r\n")
                    .unwrap();
                client
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    async fn all_are_answered(clients: Vec<std::net::TcpStream>) {
        use std::io::Read;
        tokio::task::spawn_blocking(move || {
            for (i, mut client) in clients.into_iter().enumerate() {
                let mut answer = String::new();
                client
                    .read_to_string(&mut answer)
                    .unwrap_or_else(|e| panic!("connection {i}: {e}"));
                assert!(answer.starts_with("HTTP/1.1 200 OK"), "{i}: {answer:?}");
            }
        })
        .await
        .unwrap();
    }

    #[cfg(target_os = "linux")]
    fn serving(
        listener: TcpListener,
        max: usize,
        shutdown: &CancellationToken,
    ) -> tokio::task::JoinHandle<std::io::Result<()>> {
        let router = Router::new().route("/", axum::routing::get(|| async { "hi" }));
        let connections = Connections {
            header_read_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(600),
            max,
            metered: false,
        };
        let grace = Duration::from_secs(30);
        let overdue = CancellationToken::new();
        tokio::spawn(serve_until(
            listener,
            router,
            shutdown.clone(),
            grace,
            connections,
            overdue,
        ))
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_thousand_connections_at_once_wait_for_their_turn_without_a_retry() {
        let listener = bind(SocketAddr::from(([127, 0, 0, 1], 0)), WAITING_CONNECTIONS).unwrap();
        let clients = a_thousand_wait_at(listener.local_addr().unwrap());
        let shutdown = CancellationToken::new();
        let server = serving(listener, 100, &shutdown);
        all_are_answered(clients).await;
        shutdown.cancel();
        server.await.unwrap().unwrap();
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_stopping_gateway_answers_all_of_a_long_queue() {
        let listener = bind(SocketAddr::from(([127, 0, 0, 1], 0)), WAITING_CONNECTIONS).unwrap();
        let clients = a_thousand_wait_at(listener.local_addr().unwrap());
        let shutdown = CancellationToken::new();
        shutdown.cancel();
        let server = serving(listener, 4_096, &shutdown);
        all_are_answered(clients).await;
        server.await.unwrap().unwrap();
    }
}

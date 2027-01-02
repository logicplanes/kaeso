use std::net::IpAddr;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use kaeso_core::clock::SharedClock;
use kaeso_crypto::KeyRing;
use kaeso_mail::Mailer;
use kaeso_store::clickhouse::ClickHouse;
use kaeso_store::valkey::Valkey;
use sqlx::PgPool;

use crate::cache::Caches;
use crate::config::Config;
use crate::reads::{PgParts, PgReads, Reads};
use crate::services::limits::{Counters, ValkeyCounters};

/// What the request path needs of a gateway whatever its keys, limits and settings come from:
/// PostgreSQL, Valkey and ClickHouse are out of its reach but for what [`Reads`] answers. A
/// function that takes it can't reach them either.
#[derive(Clone, Debug)]
pub struct CoreState(Arc<Core>);

#[derive(Debug)]
pub struct Core {
    pub config: Config,
    pub reads: Arc<dyn Reads>,
    request_logs: bool,
    pub keyring: Arc<KeyRing>,
    pub clock: SharedClock,
    pub server_clock: crate::services::server_clock::ServerClock,
    pub response_cache: crate::services::response_cache::Shared,
    pub kpmr: crate::services::kpmr::Kpmr,
    pub exchange_rates: crate::services::exchange_rates::Rates,
    pub upstream: kaeso_upstream::Upstream,
    pub guardrails: kaeso_upstream::mcp::McpUpstream,
    pub usage: Arc<crate::services::usage::Batch>,
    pub counters: Arc<dyn Counters>,
    pub distrusted: crate::services::limits::Distrusted,
    pub logs: crate::services::logs::Buffer,
    /// The trace exporter, when `otel.endpoint` is set.
    pub otel: Option<Arc<crate::services::otel::Exporter>>,
    pub in_flight: crate::model_api::in_flight::InFlight,
    pub running: crate::services::running::Running,
    /// When this gateway process started, on [`Core::clock`].
    pub started_at: time::OffsetDateTime,
    pub recent_input: crate::services::recent_input::RecentInput,
    pub translating: crate::model_api::memory::Budget,
    pub availability: crate::services::availability::Recall,
    pub cooldowns: crate::services::cooldowns::Cooldowns,
    pub measurements: crate::services::measurements::Measurements,
    pub accounts: crate::services::provider_accounts::Endpoints,
    pub google_tokens: crate::services::google_auth::GoogleTokens,
    pub azure_tokens: crate::services::azure_auth::AzureTokens,
    pub provider_series: crate::metrics::ProviderSeries,
    pub request_series: crate::metrics::RequestSeries,
    untrusted_proxy: OnceLock<IpAddr>,
}

/// A gateway with its stores. It leads to its [`CoreState`], so its fields are read, and it is
/// handed to a function that takes one, as if they were its own.
#[derive(Clone, Debug)]
pub struct AppState(Arc<Inner>);

#[derive(Debug)]
pub struct Inner {
    core: CoreState,
    pub(crate) pg_reads: PgReads,
    pub pg: PgPool,
    pub clickhouse: Option<ClickHouse>,
    pub valkey: Valkey,
    pub mailer: Mailer,
    pub caches: Caches,
    pub model_token_jwks: crate::auth::model_tokens::Jwks,
    pub mcp: kaeso_upstream::mcp::McpUpstream,
    pub public_mcp: kaeso_upstream::mcp::McpUpstream,
    pub limits: Arc<dyn crate::model_api::hooks::Limits>,
    pub sink: Arc<dyn crate::model_api::hooks::Sink>,
    pub usage_days_tidied: kaeso_store::pg::zone_days::Tidied,
    pub(crate) valkey_counters: ValkeyCounters,
    pub rebuilds: Arc<crate::services::limits::Rebuilds>,
    pub others: Arc<crate::services::limits::others::Others>,
    pub charging: Arc<crate::services::limits::Charging>,
    /// The clients webhook deliveries go through.
    pub webhooks: crate::services::webhooks::Http,
    pub evals: crate::services::evals::Flights,
    pub dns: Arc<dyn crate::services::dns::TxtLookup>,
    pub github_stars: crate::services::updates::GitHubStars,
    pub announcement_keys: crate::services::announcements::Keys,
    clickhouse_migrated: AtomicBool,
    clickhouse_intercepted: AtomicBool,
}

#[derive(Debug)]
pub struct Parts {
    pub config: Config,
    pub pg: PgPool,
    pub clickhouse: Option<ClickHouse>,
    pub valkey: Valkey,
    pub keyring: KeyRing,
    pub clock: SharedClock,
    pub mailer: Mailer,
    pub limits: Option<Arc<dyn crate::model_api::hooks::Limits>>,
    pub sink: Option<Arc<dyn crate::model_api::hooks::Sink>>,
    pub dns: Option<Arc<dyn crate::services::dns::TxtLookup>>,
    pub accounts: Option<crate::services::provider_accounts::Endpoints>,
    pub kpmr: Option<Arc<kaeso_core::kpmr::Catalogue>>,
}

impl AppState {
    pub(crate) fn downgrade(&self) -> std::sync::Weak<Inner> {
        Arc::downgrade(&self.0)
    }

    pub(crate) fn upgrade(gateway: &std::sync::Weak<Inner>) -> Option<AppState> {
        gateway.upgrade().map(AppState)
    }

    pub fn new(p: Parts) -> AppState {
        let caches = Caches::new(&p.valkey, &p.keyring, &p.clock);
        let response_cache = crate::services::response_cache::Shared::new(&p.keyring);
        let connect_timeout = p.config.upstream.connect_timeout;
        let reach = kaeso_upstream::guard::Reach::networks(
            p.config.custom_providers.allowed_networks.clone(),
        );
        let mcp_networks = p.config.mcp_servers.allowed_networks.clone();
        let guardrail_networks = p.config.guardrails.allowed_networks.clone();
        let in_flight = p.config.body_limits.in_flight.0;
        let translating = crate::model_api::memory::Budget::new(in_flight);
        let otel = crate::services::otel::Exporter::new(&p.config.otel).map(Arc::new);
        let webhooks =
            crate::services::webhooks::Http::new(p.config.webhooks.allowed_networks.clone());
        caches.listen(&p.valkey);
        p.valkey.keep_healthy();
        let journal = p.config.usage.spool().and_then(|dir| {
            crate::services::usage::spool::Journal::open(&dir)
                .inspect_err(|e| {
                    tracing::warn!(error = %e, dir = %dir.display(), "the usage spool folder can't be written: usage of a gateway that is killed or stops while PostgreSQL is away would be lost; set KAESO_USAGE_SPOOL_DIR to a folder on a volume");
                })
                .ok()
        });
        let started_at = p.clock.now();
        let keyring = Arc::new(p.keyring);
        let pg_reads = PgReads::new(PgParts {
            pg: p.pg.clone(),
            valkey: p.valkey.clone(),
            caches: caches.clone(),
            keyring: keyring.clone(),
            clock: p.clock.clone(),
            key_failures: p.config.key_failures,
        });
        let usage = Arc::new(crate::services::usage::Batch::new(journal));
        let valkey_counters = ValkeyCounters::new(crate::services::limits::Parts {
            pg: p.pg.clone(),
            valkey: p.valkey.clone(),
            usage: usage.clone(),
            charging: Arc::default(),
            rebuilds: Arc::default(),
            others: Arc::default(),
        });
        let core = Core {
            config: p.config,
            reads: Arc::new(pg_reads.clone()),
            request_logs: p.clickhouse.is_some(),
            keyring,
            server_clock: crate::services::server_clock::ServerClock::new(p.clock.clone()),
            clock: p.clock,
            response_cache,
            kpmr: match p.kpmr {
                Some(snapshot) => crate::services::kpmr::Kpmr::built_in(snapshot),
                None => crate::services::kpmr::Kpmr::embedded(),
            },
            exchange_rates: crate::services::exchange_rates::Rates::default(),
            upstream: kaeso_upstream::Upstream::new(
                connect_timeout,
                concat!("kaeso-gateway/", env!("CARGO_PKG_VERSION")),
            )
            .guarding(reach)
            .holding_answers_in(kaeso_upstream::memory::AnswerMemory::new(
                in_flight,
                crate::model_api::memory::PER_ANSWER_BYTE,
                crate::model_api::memory::WAIT,
            )),
            guardrails: kaeso_upstream::mcp::McpUpstream::new(
                kaeso_upstream::guard::Reach::networks(guardrail_networks),
                kaeso_upstream::guard::Lookup::default(),
                connect_timeout,
                concat!("kaeso-gateway/", env!("CARGO_PKG_VERSION")),
            ),
            usage,
            counters: Arc::new(valkey_counters.clone()),
            distrusted: crate::services::limits::Distrusted::default(),
            logs: crate::services::logs::Buffer::default(),
            otel,
            in_flight: crate::model_api::in_flight::InFlight::default(),
            running: crate::services::running::Running::default(),
            started_at,
            recent_input: crate::services::recent_input::RecentInput::default(),
            translating,
            availability: crate::services::availability::Recall::default(),
            cooldowns: crate::services::cooldowns::Cooldowns::default(),
            measurements: crate::services::measurements::Measurements::default(),
            accounts: p.accounts.unwrap_or_default(),
            google_tokens: crate::services::google_auth::GoogleTokens::default(),
            azure_tokens: crate::services::azure_auth::AzureTokens::default(),
            provider_series: crate::metrics::ProviderSeries::default(),
            request_series: crate::metrics::RequestSeries::default(),
            untrusted_proxy: OnceLock::new(),
        };
        AppState(Arc::new(Inner {
            core: CoreState(Arc::new(core)),
            pg_reads,
            pg: p.pg,
            clickhouse: p.clickhouse,
            valkey: p.valkey,
            mailer: p.mailer,
            caches,
            model_token_jwks: Default::default(),
            mcp: kaeso_upstream::mcp::McpUpstream::new(
                kaeso_upstream::guard::Reach::networks(mcp_networks),
                kaeso_upstream::guard::Lookup::default(),
                connect_timeout,
                concat!("kaeso-gateway/", env!("CARGO_PKG_VERSION")),
            ),
            // Anyone can name a client document's address before signing in, so the networks an
            // admin opened for MCP servers never apply to it.
            public_mcp: kaeso_upstream::mcp::McpUpstream::new(
                kaeso_upstream::guard::Reach::public_only(),
                kaeso_upstream::guard::Lookup::default(),
                connect_timeout,
                concat!("kaeso-gateway/", env!("CARGO_PKG_VERSION")),
            ),
            limits: p
                .limits
                .unwrap_or_else(|| Arc::new(crate::services::limits::ValkeyLimits)),
            sink: p
                .sink
                .unwrap_or_else(|| Arc::new(crate::services::logs::Recorder)),
            usage_days_tidied: kaeso_store::pg::zone_days::Tidied::default(),
            rebuilds: valkey_counters.rebuilds.clone(),
            others: valkey_counters.others.clone(),
            charging: valkey_counters.charging.clone(),
            valkey_counters,
            webhooks,
            evals: crate::services::evals::Flights::default(),
            dns: p
                .dns
                .unwrap_or_else(|| Arc::new(crate::services::dns::SystemResolver::default())),
            github_stars: crate::services::updates::GitHubStars::default(),
            announcement_keys: crate::services::announcements::Keys::default(),
            clickhouse_migrated: AtomicBool::new(false),
            clickhouse_intercepted: AtomicBool::new(false),
        }))
    }

    pub fn clickhouse_migrated(&self) -> bool {
        self.0.clickhouse_migrated.load(Ordering::Acquire)
    }

    /// Notes whether something else answers in ClickHouse's place, and gives what was noted before.
    pub(crate) fn note_clickhouse_intercepted(&self, intercepted: bool) -> bool {
        self.0
            .clickhouse_intercepted
            .swap(intercepted, Ordering::AcqRel)
    }

    pub(crate) fn set_clickhouse_migrated(&self) {
        self.0.clickhouse_migrated.store(true, Ordering::Release);
    }
}

impl CoreState {
    pub fn request_logs(&self) -> bool {
        self.0.request_logs
    }

    /// Notes, and says once in the log, that an address passes requests on without being a
    /// trusted proxy. On the internet anyone may write the header, so only a private one counts.
    pub(crate) fn note_proxy(&self, address: IpAddr) {
        use crate::services::settings_to_check;
        if settings_to_check::on_a_private_network(address)
            && self.0.untrusted_proxy.set(address).is_ok()
        {
            settings_to_check::warn_about_proxy(address);
        }
    }

    pub(crate) fn untrusted_proxy(&self) -> Option<IpAddr> {
        self.0.untrusted_proxy.get().copied()
    }
}

impl Deref for CoreState {
    type Target = Core;
    fn deref(&self) -> &Core {
        &self.0
    }
}

impl Deref for Inner {
    type Target = CoreState;
    fn deref(&self) -> &CoreState {
        &self.core
    }
}

impl Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

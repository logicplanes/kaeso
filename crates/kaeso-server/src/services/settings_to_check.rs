//! Settings the gateway starts with although they are likely a mistake, and what it knows to be
//! wrong with its server and stores: each is a warning in the log and a line on the console's
//! System page.

use std::net::IpAddr;
use std::time::Duration;

use ipnet::IpNet;
use serde::Serialize;
use tokio_util::sync::CancellationToken;
use utoipa::ToSchema;

use crate::config::{Config, MailTransport, SmtpTls};
use crate::health::{ClickHouseTrouble, Readiness};
use crate::state::AppState;

const UP: &str = "ok";

// A gateway counts those that noted themselves since it started, and each does so every `BEAT`.
const EVERY_GATEWAY_COUNTED: Duration =
    crate::services::usage_report::BEAT.saturating_add(Duration::from_secs(60));

// A full disk refuses only what needs more room, and nothing says when it has some again, so what
// it refused counts for a while.
const DISK_FULL_COUNTS: Duration = Duration::from_secs(10 * 60);

// The clock has no setting of Kaeso's.
const CLOCK: &str = "clock";

/// The connections a gateway usually has beside its pool, at most: the one that holds the locks of
/// its jobs, and for a while the one before it, until its jobs end.
const BEYOND_THE_POOL: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(
    description = "Why a setting is likely a mistake, or what is wrong with the server or a store."
)]
pub enum SettingProblem {
    #[doc = "Requests come from an address on a private network that passes them on for others and isn't a trusted proxy, so every caller behind it has its address."]
    ProxyNotTrusted,
    #[doc = "The trusted proxies cover every address, so a caller can choose the address Kaeso sees."]
    EveryProxyTrusted,
    #[doc = "The allowed networks cover every address, private ones included."]
    EveryNetworkAllowed,
    #[doc = "Valkey may evict keys when it is full, and limit counters with them."]
    ValkeyEvictsKeys,
    #[doc = "The gateways may open more PostgreSQL connections than the server takes."]
    TooFewPostgresConnections,
    #[doc = "Emails are sent from an address at `localhost`, which mail servers refuse."]
    SenderIsLocalhost,
    #[doc = "The SMTP password is sent without TLS to a server outside this network."]
    SmtpPasswordWithoutTls,
    #[doc = "Passwords are off and sign-in links are only logged, so only single sign-on lets people in."]
    SignInLinksNotSent,
    #[doc = "The clock of the gateway's server is more than a minute off."]
    ClockWrong,
    #[doc = "PostgreSQL's disk was full within the last 10 minutes, so what needs more room can't be saved."]
    PostgresDiskFull,
    #[doc = "Valkey has used up its memory, or nearly, and refuses new keys once it is full."]
    ValkeyFull,
    #[doc = "ClickHouse's disk is full, so request logs wait in the gateway's memory."]
    ClickhouseDiskFull,
    #[doc = "ClickHouse refuses the user or the password."]
    ClickhousePasswordRefused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[schema(
    description = "A setting that is likely a mistake, or something wrong with the server or a store."
)]
pub struct SettingToCheck {
    #[doc = "What is likely wrong."]
    pub problem: SettingProblem,
    #[doc = "The environment variable of the setting or of the store, or `clock`."]
    #[schema(example = "KAESO_TRUSTED_PROXIES")]
    pub setting: &'static str,
    #[doc = "What the gateway found: an address, a network, a host, Valkey's eviction policy or the percent of its `maxmemory` in use, a number of connections, or for `clock_wrong` how many seconds the clock is fast, negative when it is slow."]
    pub found: Option<String>,
    #[doc = "The most PostgreSQL takes, for `too_few_postgres_connections`."]
    pub limit: Option<i64>,
}

impl SettingToCheck {
    fn new(problem: SettingProblem, setting: &'static str, found: impl Into<String>) -> Self {
        SettingToCheck {
            problem,
            setting,
            found: Some(found.into()),
            limit: None,
        }
    }

    fn advice(&self) -> &'static str {
        match self.problem {
            SettingProblem::ProxyNotTrusted => {
                "requests come from an address that passes them on for others and isn't listed here, so allowed networks and limits per address see it instead of the caller; if it is your proxy, add its address"
            }
            SettingProblem::EveryProxyTrusted => {
                "every address is a trusted proxy, so a caller can choose the address Kaeso sees, past allowed networks and limits per address; list only your proxies' networks"
            }
            SettingProblem::EveryNetworkAllowed => {
                "every address is allowed, your private networks included; list only the networks that are needed"
            }
            SettingProblem::ValkeyEvictsKeys => {
                "Valkey may drop keys when it is full, and limits and budgets then start again from zero; set its maxmemory-policy to noeviction"
            }
            SettingProblem::TooFewPostgresConnections => {
                "the gateways may open more connections than PostgreSQL takes; lower the pool size or raise max_connections"
            }
            SettingProblem::SenderIsLocalhost => {
                "emails are sent from an address at localhost, which most mail servers refuse; use an address your mail server may send for"
            }
            SettingProblem::SmtpPasswordWithoutTls => {
                "the SMTP password is sent without encryption; use starttls or tls"
            }
            SettingProblem::SignInLinksNotSent => {
                "passwords are off and sign-in links only go to the log, so people can sign in only through single sign-on; set up SMTP"
            }
            SettingProblem::ClockWrong => {
                "the clock of this server is wrong by that many seconds, so codes from authenticator apps and single sign-on can fail, and times in logs and usage are wrong; turn on its time synchronization (NTP)"
            }
            SettingProblem::PostgresDiskFull => {
                "PostgreSQL's disk is full, so new entries can't be saved and PostgreSQL may stop; make room or enlarge the disk"
            }
            SettingProblem::ValkeyFull => {
                "Valkey has used up its memory, or nearly; when it is full, requests under a hard budget are refused and other limits don't hold, so give it more (VALKEY_MAXMEMORY in the Compose package) or shorten continuity.reasoning_ttl"
            }
            SettingProblem::ClickhouseDiskFull => {
                "ClickHouse's disk is full, so request logs wait in memory and are lost if the gateway stops; make room or enlarge the disk"
            }
            SettingProblem::ClickhousePasswordRefused => {
                "ClickHouse refuses this user or password, so no request logs are written; set the one ClickHouse has and restart the gateway, or change it in ClickHouse"
            }
        }
    }

    fn warn(&self) {
        tracing::warn!(
            setting = self.setting,
            found = self.found.as_deref(),
            limit = self.limit,
            "a setting to check: {}",
            self.advice()
        );
    }
}

fn covers_everything(networks: &[IpNet]) -> Option<String> {
    let all: Vec<String> = networks
        .iter()
        .filter(|n| n.prefix_len() == 0)
        .map(ToString::to_string)
        .collect();
    (!all.is_empty()).then(|| all.join(", "))
}

pub fn on_a_private_network(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_private() || ip.is_loopback() || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local(),
    }
}

const NEARBY: &[&str] = &[
    ".localhost",
    ".local",
    ".internal",
    ".lan",
    ".home.arpa",
    ".svc",
];

// A name without a dot is a container or a machine beside the gateway, `mail.example.svc` a
// Kubernetes service.
fn is_nearby(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(ip) => on_a_private_network(ip),
        Err(_) => !host.contains('.') || NEARBY.iter().any(|end| host.ends_with(end)),
    }
}

fn domain_of(sender: &str) -> &str {
    sender
        .rsplit_once('@')
        .map_or("", |(_, domain)| domain.trim_end_matches('>').trim())
}

pub fn in_config(config: &Config) -> Vec<SettingToCheck> {
    use SettingProblem as P;
    let mut found = Vec::new();
    if let Some(n) = covers_everything(&config.trusted_proxies) {
        found.push(SettingToCheck::new(
            P::EveryProxyTrusted,
            "KAESO_TRUSTED_PROXIES",
            n,
        ));
    }
    for (setting, networks) in [
        (
            "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
            &config.custom_providers.allowed_networks,
        ),
        (
            "KAESO_MCP_SERVERS_ALLOWED_NETWORKS",
            &config.mcp_servers.allowed_networks,
        ),
        (
            "KAESO_WEBHOOKS_ALLOWED_NETWORKS",
            &config.webhooks.allowed_networks,
        ),
        (
            "KAESO_GUARDRAILS_ALLOWED_NETWORKS",
            &config.guardrails.allowed_networks,
        ),
    ] {
        if let Some(n) = covers_everything(networks) {
            found.push(SettingToCheck::new(P::EveryNetworkAllowed, setting, n));
        }
    }
    match config.mail.transport {
        MailTransport::Smtp => {
            if domain_of(&config.smtp.from) == "localhost" && !config.is_local_development() {
                found.push(SettingToCheck::new(
                    P::SenderIsLocalhost,
                    "KAESO_SMTP_FROM",
                    config.smtp.from.clone(),
                ));
            }
            if let Some(host) = &config.smtp.host
                && config.smtp.tls == SmtpTls::None
                && config.smtp.password.is_some()
                && !is_nearby(host)
            {
                found.push(SettingToCheck::new(
                    P::SmtpPasswordWithoutTls,
                    "KAESO_SMTP_TLS",
                    host.clone(),
                ));
            }
        }
        MailTransport::Log => {
            if !config.auth.password && config.auth.magic_link {
                found.push(SettingToCheck {
                    problem: P::SignInLinksNotSent,
                    setting: "KAESO_MAIL_TRANSPORT",
                    found: None,
                    limit: None,
                });
            }
        }
    }
    found
}

fn proxy(address: IpAddr) -> SettingToCheck {
    SettingToCheck::new(
        SettingProblem::ProxyNotTrusted,
        "KAESO_TRUSTED_PROXIES",
        address.to_string(),
    )
}

fn clock(off: time::Duration) -> SettingToCheck {
    SettingToCheck::new(
        SettingProblem::ClockWrong,
        CLOCK,
        off.whole_seconds().to_string(),
    )
}

pub fn warn_about_clock(off: time::Duration) {
    clock(off).warn();
}

fn full_or_refused(health: &Readiness) -> impl Iterator<Item = SettingToCheck> {
    let of = |problem, setting| SettingToCheck {
        problem,
        setting,
        found: None,
        limit: None,
    };
    let postgres = kaeso_store::pg::disk_full_ago()
        .is_some_and(|ago| ago < DISK_FULL_COUNTS)
        .then(|| of(SettingProblem::PostgresDiskFull, "KAESO_POSTGRES_URL"));
    let clickhouse = health.clickhouse_trouble.map(|trouble| {
        let problem = match trouble {
            ClickHouseTrouble::DiskFull => SettingProblem::ClickhouseDiskFull,
            ClickHouseTrouble::PasswordRefused => SettingProblem::ClickhousePasswordRefused,
        };
        of(problem, "KAESO_CLICKHOUSE_URL")
    });
    postgres.into_iter().chain(clickhouse)
}

pub fn warn_about_proxy(address: IpAddr) {
    proxy(address).warn();
}

// Valkey refuses writes from 100 on. Keys that expire make room for a moment and others take it at once, so a full
// one is found a little below that at times.
const VALKEY_FULL_PERCENT: u64 = 95;

// Valkey evicts only once `maxmemory` is reached, so a server without one never does.
fn in_valkey(info: &str) -> Option<SettingToCheck> {
    let value = |name: &str| {
        info.lines()
            .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(':'))
            .map(str::trim)
    };
    let policy = value("maxmemory_policy")?;
    let memory = crate::services::response_cache::memory(info);
    let percent = memory.used.saturating_mul(100).checked_div(memory.max)?;
    let (problem, found) = match policy {
        "noeviction" if percent < VALKEY_FULL_PERCENT => return None,
        "noeviction" => (SettingProblem::ValkeyFull, percent.to_string()),
        evicts => (SettingProblem::ValkeyEvictsKeys, evicts.to_owned()),
    };
    Some(SettingToCheck::new(problem, "KAESO_VALKEY_URL", found))
}

fn in_postgres(pool: u32, gateways: i64, takes: i64) -> Option<SettingToCheck> {
    let needed = (i64::from(pool) + BEYOND_THE_POOL).saturating_mul(gateways.max(1));
    (needed > takes).then(|| SettingToCheck {
        limit: Some(takes),
        ..SettingToCheck::new(
            SettingProblem::TooFewPostgresConnections,
            "KAESO_POSTGRES_POOL_SIZE",
            needed.to_string(),
        )
    })
}

async fn postgres(state: &AppState) -> Option<SettingToCheck> {
    let since = crate::services::usage_report::replicas_since(state.started_at, state.clock.now());
    let (takes, gateways) = tokio::try_join!(
        kaeso_store::pg::max_connections(&state.pg),
        kaeso_store::pg::usage_report::replicas(&state.pg, since),
    )
    .inspect_err(|e| tracing::debug!(error = %e, "cannot read PostgreSQL's connection limit"))
    .ok()?;
    in_postgres(state.config.postgres.pool_size, gateways, takes)
}

async fn valkey(state: &AppState) -> Option<SettingToCheck> {
    let info = state
        .valkey
        .memory_info()
        .await
        .inspect_err(|e| tracing::debug!(error = %e, "cannot read Valkey's eviction policy"))
        .ok()?;
    in_valkey(&info)
}

/// Everything to check, without asking a store that `health` found down. The public demo has
/// none: each of its visitors may see the System page.
pub async fn all(state: &AppState, health: &Readiness) -> Vec<SettingToCheck> {
    if state.config.auth.demo_user().is_some() {
        return Vec::new();
    }
    let (valkey, postgres) = tokio::join!(
        async {
            match health.valkey {
                UP => valkey(state).await,
                _ => None,
            }
        },
        async {
            match health.postgres {
                UP => postgres(state).await,
                _ => None,
            }
        },
    );
    let proxy = state.untrusted_proxy().map(proxy);
    // What is wrong now comes before what may be a mistake.
    full_or_refused(health)
        .chain(state.server_clock.off().map(clock))
        .chain(proxy)
        .chain(in_config(&state.config))
        .chain(valkey)
        .chain(postgres)
        .collect()
}

/// Says in the log what there is to check, beside the start, and the connections once more when
/// every gateway that runs has been counted.
pub fn spawn_announce(state: AppState, shutdown: CancellationToken) {
    tokio::spawn(async move {
        let health = crate::health::check(&state).await;
        let found = all(&state, &health).await;
        // The clock was named when it was found wrong.
        found
            .iter()
            .filter(|s| s.problem != SettingProblem::ClockWrong)
            .for_each(SettingToCheck::warn);
        let connections = SettingProblem::TooFewPostgresConnections;
        if state.config.auth.demo_user().is_some() || found.iter().any(|s| s.problem == connections)
        {
            return;
        }
        tokio::select! {
            () = shutdown.cancelled() => {}
            () = tokio::time::sleep(EVERY_GATEWAY_COUNTED) => {
                if let Some(setting) = postgres(&state).await {
                    setting.warn();
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, MapSource};

    fn source() -> MapSource {
        MapSource::new()
            .set("KAESO_PUBLIC_URL", "https://kaeso.example.com")
            .set("KAESO_POSTGRES_URL", "postgres://kaeso@db/kaeso")
            .set("KAESO_VALKEY_URL", "redis://valkey:6379")
            .set("KAESO_MASTER_KEYS", "k1:AAAA")
            .set("KAESO_SMTP_HOST", "smtp.example.com")
            .set("KAESO_SMTP_FROM", "Kaeso <kaeso@example.com>")
    }

    fn found(source: &MapSource) -> Vec<(SettingProblem, &'static str, Option<String>)> {
        in_config(&config::load(source).unwrap())
            .into_iter()
            .map(|s| (s.problem, s.setting, s.found))
            .collect()
    }

    #[test]
    fn an_install_set_up_as_the_docs_say_has_nothing_to_check() {
        assert_eq!(found(&source()), []);
        let compose = source().set(
            "KAESO_TRUSTED_PROXIES",
            "127.0.0.0/8,::1/128,172.30.83.0/24",
        );
        assert_eq!(found(&compose), []);
    }

    #[test]
    fn a_network_of_every_address_is_named_with_its_setting() {
        for (setting, problem) in [
            ("KAESO_TRUSTED_PROXIES", SettingProblem::EveryProxyTrusted),
            (
                "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
                SettingProblem::EveryNetworkAllowed,
            ),
            (
                "KAESO_MCP_SERVERS_ALLOWED_NETWORKS",
                SettingProblem::EveryNetworkAllowed,
            ),
            (
                "KAESO_WEBHOOKS_ALLOWED_NETWORKS",
                SettingProblem::EveryNetworkAllowed,
            ),
            (
                "KAESO_GUARDRAILS_ALLOWED_NETWORKS",
                SettingProblem::EveryNetworkAllowed,
            ),
        ] {
            for everything in ["0.0.0.0/0", "::/0"] {
                let source = source().set(setting, format!("10.0.0.0/8, {everything}"));
                assert_eq!(
                    found(&source),
                    [(problem, setting, Some(everything.to_owned()))]
                );
            }
        }
    }

    #[test]
    fn both_kinds_of_every_address_are_named_together() {
        let source = source().set("KAESO_TRUSTED_PROXIES", "0.0.0.0/0,::/0");
        assert_eq!(
            in_config(&config::load(&source).unwrap())
                .first()
                .and_then(|s| s.found.as_deref()),
            Some("0.0.0.0/0, ::/0")
        );
    }

    #[test]
    fn a_sender_at_localhost_matters_only_when_email_is_sent() {
        let from = "Kaeso <kaeso@localhost>";
        let sent = source().set("KAESO_SMTP_FROM", from);
        assert_eq!(
            found(&sent),
            [(
                SettingProblem::SenderIsLocalhost,
                "KAESO_SMTP_FROM",
                Some(from.to_owned())
            )]
        );
        assert_eq!(found(&sent.clone().set("KAESO_MAIL_TRANSPORT", "log")), []);
        let bare = source().set("KAESO_SMTP_FROM", "kaeso@localhost");
        assert_eq!(found(&bare).len(), 1);
        let on_this_machine = sent.set("KAESO_PUBLIC_URL", "http://localhost:3000");
        assert_eq!(
            found(&on_this_machine),
            [],
            "a mail catcher takes any sender"
        );
    }

    #[test]
    fn an_smtp_password_without_tls_is_fine_only_on_the_same_network() {
        let with = |host: &str, tls: &str| {
            source()
                .set("KAESO_SMTP_HOST", host)
                .set("KAESO_SMTP_TLS", tls)
                .set("KAESO_SMTP_USER", "kaeso")
                .set("KAESO_SMTP_PASSWORD", "hunter2-of-the-mail-server")
        };
        let problems = found(&with("smtp.example.com", "none"));
        assert_eq!(
            problems,
            [(
                SettingProblem::SmtpPasswordWithoutTls,
                "KAESO_SMTP_TLS",
                Some("smtp.example.com".to_owned())
            )]
        );
        assert_eq!(found(&with("198.51.100.7", "none")).len(), 1);
        assert_eq!(found(&with("smtp.example.com", "starttls")), []);
        for near in [
            "mailpit",
            "localhost",
            "10.0.0.25",
            "::1",
            "mail.internal",
            "Mail.Internal.",
            "postfix.mail.svc",
            "postfix.mail.svc.cluster.local",
        ] {
            assert_eq!(found(&with(near, "none")), [], "{near}");
        }
        let no_password = source().set("KAESO_SMTP_TLS", "none");
        assert_eq!(found(&no_password), []);
    }

    #[test]
    fn sign_in_links_that_only_reach_the_log_need_another_way_in() {
        let logged = source()
            .set("KAESO_MAIL_TRANSPORT", "log")
            .set("KAESO_AUTH_PASSWORD", "false");
        assert_eq!(
            found(&logged),
            [(
                SettingProblem::SignInLinksNotSent,
                "KAESO_MAIL_TRANSPORT",
                None
            )]
        );
        assert_eq!(
            found(&logged.set("KAESO_AUTH_MAGIC_LINK", "false")),
            [],
            "an install that turned both off chose single sign-on"
        );
    }

    #[test]
    fn only_private_addresses_can_be_a_proxy_of_the_install() {
        for ip in [
            "172.18.0.5",
            "192.168.1.2",
            "100.64.0.3",
            "fd00::5",
            "127.0.0.1",
        ] {
            assert!(on_a_private_network(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["203.0.113.9", "100.128.0.1", "2001:db8::1"] {
            assert!(!on_a_private_network(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn valkey_evicts_only_below_a_memory_limit_and_with_a_policy_that_does() {
        let info = |max: &str, policy: &str| {
            format!(
                "# Memory\r\nused_memory:1\r\nmaxmemory:{max}\r\nmaxmemory_human:{max}B\r\nmaxmemory_policy:{policy}\r\n"
            )
        };
        for policy in ["allkeys-lru", "volatile-lru", "volatile-ttl"] {
            assert_eq!(
                in_valkey(&info("1048576", policy)).and_then(|s| s.found),
                Some(policy.to_owned())
            );
            assert_eq!(in_valkey(&info("0", policy)), None);
        }
        assert_eq!(in_valkey(&info("1048576", "noeviction")), None);
        assert_eq!(in_valkey(""), None);
    }

    #[test]
    fn a_valkey_without_room_is_named_with_how_full_it_is() {
        let info = |used: u64, max: u64| {
            format!("used_memory:{used}\r\nmaxmemory:{max}\r\nmaxmemory_policy:noeviction\r\n")
        };
        let found = |used, max| in_valkey(&info(used, max)).map(|s| (s.problem, s.found.unwrap()));
        let full = |percent: &str| Some((SettingProblem::ValkeyFull, percent.to_owned()));
        assert_eq!(found(949, 1000), None);
        assert_eq!(found(950, 1000), full("95"));
        assert_eq!(
            found(1_012, 1_000),
            full("101"),
            "a write may pass the limit once"
        );
        assert_eq!(found(u64::MAX, 0), None, "one without a limit");
    }

    #[test]
    fn postgres_needs_room_for_every_gateways_pool_and_jobs() {
        assert_eq!(in_postgres(20, 4, 100), None);
        let five = in_postgres(20, 5, 100).unwrap();
        assert_eq!(
            (five.found.as_deref(), five.limit),
            (Some("110"), Some(100))
        );
        assert_eq!(in_postgres(20, 0, 22), None, "this gateway counts");
        assert!(in_postgres(20, 0, 21).is_some());
        assert!(in_postgres(u32::MAX, i64::MAX, 100).is_some());
    }
}

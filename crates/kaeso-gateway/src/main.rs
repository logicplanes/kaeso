#![forbid(unsafe_code)]

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use kaeso_server::config::{self, Config, ProcessSource, Source};
use kaeso_server::services::admin_sso::OperatorAdminSso;
use kaeso_server::services::notifications::dispatch::notifying;
use kaeso_server::services::sso::OperatorVerify;
use kaeso_server::services::users::{OperatorReset, OperatorSignIn};
use secrecy::ExposeSecret;

mod tls_check;

#[derive(Parser)]
#[command(name = "kaeso-gateway", version, about = "The Kaeso gateway", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Run the gateway (the default)")]
    Serve,
    #[command(about = "Run pending PostgreSQL and ClickHouse migrations, then exit")]
    Migrate,
    #[command(subcommand, about = "Create and rotate master keys")]
    MasterKey(MasterKeyCommand),
    #[command(about = "Print a first-start setup link (only while no user exists)")]
    SetupLink,
    #[command(subcommand, about = "Operator actions on user accounts")]
    User(UserCommand),
    #[command(subcommand, about = "Operator actions on single sign-on")]
    Sso(SsoCommand),
    #[command(subcommand, about = "Operator actions on the instance settings")]
    Instance(InstanceCommand),
    #[command(subcommand, about = "Check the settings without starting the gateway")]
    Config(ConfigCommand),
    #[command(subcommand, about = "Test sending email")]
    Mail(MailCommand),
    #[command(
        subcommand,
        about = "Model data from KPMR, the Kaeso Provider & Model Registry"
    )]
    Kpmr(KpmrCommand),
    #[command(subcommand, about = "Check the TLS connections Kaeso opens")]
    Tls(TlsCommand),
    #[command(
        hide = true,
        about = "Exit 0 when the local gateway answers `GET /healthz`, or with --ready `GET /readyz` (for container health checks)"
    )]
    Healthcheck {
        /// Ask `/readyz` instead, print its answer, and exit 0 only while PostgreSQL and Valkey
        /// answer: for a readiness check, not a liveness check.
        #[arg(long)]
        ready: bool,
    },
    #[command(
        hide = true,
        about = "Print the Platform API's OpenAPI document (`kaeso-gateway openapi > openapi.json`)"
    )]
    Openapi,
}

#[derive(Subcommand)]
enum UserCommand {
    #[command(
        about = "List the accounts with their address, name, state, whether they are instance admins and use two-factor authentication, and when they were created"
    )]
    List {
        #[arg(long, help = "Only instance admins")]
        instance_admins: bool,
        #[arg(long, help = "Only accounts whose address or name contains this text")]
        search: Option<String>,
    },
    #[command(
        name = "reset-2fa",
        about = "Remove a user's TOTP and recovery codes and end their sessions, as a last resort when they lost their device"
    )]
    Reset2fa {
        #[arg(help = "The user's email address")]
        email: String,
    },
    #[command(
        name = "sign-in-link",
        about = "Print a one-time sign-in link for a user, for when no other way to sign in works, such as before single sign-on is set up"
    )]
    SignInLink {
        #[arg(help = "The user's email address")]
        email: String,
    },
}

#[derive(Subcommand)]
enum SsoCommand {
    #[command(
        name = "verify-domain",
        about = "Mark an SSO email domain as verified without its DNS TXT record, for a domain public DNS doesn't answer for"
    )]
    VerifyDomain {
        #[arg(help = "The email domain, such as acme.example")]
        domain: String,
        #[arg(long, help = "The organization, when several list the domain")]
        org: Option<String>,
    },
}

#[derive(Subcommand)]
enum InstanceCommand {
    #[command(
        name = "admin-sso",
        about = "Choose the organization whose single sign-on may administer the instance, or none, for when no instance admin can change it in the console"
    )]
    AdminSso {
        #[arg(help = "The organization's id, such as org_…, or none")]
        org: String,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    #[command(
        about = "Load the settings and parse the master keys, without a database; exit 1 with the error the gateway would stop with"
    )]
    Check,
}

#[derive(Subcommand)]
enum MailCommand {
    #[command(
        about = "Send a test email with the configured mail settings and print what the mail server answered"
    )]
    Test {
        #[arg(help = "The address to send it to")]
        address: String,
    },
}

#[derive(Subcommand)]
enum KpmrCommand {
    #[command(about = "Fetch the model data from KPMR now, as the scheduled sync does")]
    Sync,
}

#[derive(Subcommand)]
enum TlsCommand {
    #[command(
        about = "Connect to each address as Kaeso does and print the TLS version, the key exchange, whether it is post-quantum, and the certificate's key; without addresses, check the ones the settings name"
    )]
    Check {
        #[arg(
            help = "Addresses such as https://api.openai.com, kaeso.example.com or rediss://valkey.example.com"
        )]
        addresses: Vec<String>,
        #[arg(
            long,
            help = "A PEM file of authorities to trust besides the system's, such as a private one's"
        )]
        ca: Option<std::path::PathBuf>,
        #[arg(
            long,
            help = "Exit 1 unless every address settles on a post-quantum key exchange"
        )]
        require_post_quantum: bool,
    },
}

#[derive(Subcommand)]
enum MasterKeyCommand {
    #[command(about = "Print a new master key as `id:base64` for KAESO_MASTER_KEYS")]
    Generate,
    #[command(
        about = "Re-wrap every stored data key with the active (first) master key and report which key ids are still in use"
    )]
    Rewrap,
}

macro_rules! say {
    ($($arg:tt)*) => {
        writeln!(std::io::stdout(), $($arg)*).context("cannot write to standard output")?
    };
}

// glibc's allocator kept the memory each worker thread had freed and made threads take turns on
// its locks; mimalloc gave the gateway 50% more requests a second at 40% less CPU each, and less
// memory, in the gateway benchmark on Linux. Without transparent huge pages (`no_thp`), which
// Linux would back its segments with, a stalled stream holds less than glibc's, not more.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

// The image keeps the old name as a link to this binary, so health checks and scripts written
// for it keep working; the note goes to standard error, so what a script reads stays the same.
const OLD_NAME: &str = "kaeso";
const OLD_NAME_NOTE: &str = "note: `kaeso` is the old name of this command and still works for now; use `kaeso-gateway` instead (https://docs.kaeso.app/self-hosting/upgrades#the-gateways-command-is-kaeso-gateway)";

fn called_by_old_name(program: Option<&std::ffi::OsStr>) -> bool {
    program
        .and_then(|p| std::path::Path::new(p).file_stem())
        .is_some_and(|name| name == OLD_NAME)
}

fn main() -> Result<()> {
    if called_by_old_name(std::env::args_os().next().as_deref()) {
        writeln!(std::io::stderr(), "{OLD_NAME_NOTE}").ok();
    }
    kaeso_crypto::tls::install();
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Serve) {
        Command::MasterKey(MasterKeyCommand::Generate) => {
            say!("{}", kaeso_crypto::generate_master_key().expose_secret());
            Ok(())
        }
        // Docker runs it every few seconds: one thread is all one request needs.
        Command::Healthcheck { ready } => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("cannot start the async runtime")?
            .block_on(healthcheck(&ProcessSource, ready)),
        // Before the logs and without a database: a bad setting is what it is there to find.
        Command::Config(ConfigCommand::Check) => {
            let unknown = config::check(&ProcessSource).map_err(anyhow::Error::msg)?;
            for variable in &unknown {
                say!("{variable} names no setting and is ignored.");
            }
            say!("The configuration is valid.");
            Ok(())
        }
        Command::Openapi => {
            let doc = kaeso_server::platform::openapi();
            say!(
                "{}",
                doc.to_pretty_json()
                    .context("cannot serialize the OpenAPI document")?
            );
            Ok(())
        }
        // Without the settings when addresses are given: the check runs from anywhere.
        Command::Tls(TlsCommand::Check {
            addresses,
            ca,
            require_post_quantum,
        }) => runtime()?.block_on(tls_check(&addresses, ca.as_deref(), require_post_quantum)),
        other => runtime()?.block_on(run(other)),
    }
}

async fn tls_check(
    addresses: &[String],
    ca: Option<&std::path::Path>,
    require_post_quantum: bool,
) -> Result<()> {
    let (targets, roots, timeout) =
        tls_check::targets_and_roots(addresses, ca, || load_config(&ProcessSource)).await?;
    let report = tls_check::report(&tls_check::check(targets, roots, timeout).await);
    say!("{}", report.table);
    for failure in &report.failures {
        writeln!(std::io::stderr(), "{failure}").context("cannot write to standard error")?;
    }
    say!("{}", report.summary);
    anyhow::ensure!(
        report.failures.is_empty(),
        "some addresses could not be checked"
    );
    anyhow::ensure!(
        !require_post_quantum || report.all_post_quantum,
        "not every address settled on a post-quantum key exchange"
    );
    Ok(())
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")
}

// Each open stream holds two sockets, one to the app and one to the provider, and Rust keeps
// the soft open-file limit it was started with, often 1,024 in a container.
#[cfg(unix)]
fn open_files(max_connections: usize) {
    let wanted = u64::try_from(max_connections)
        .unwrap_or(u64::MAX)
        .saturating_mul(2)
        .saturating_add(256);
    let now = raise_open_files();
    if now < wanted {
        tracing::warn!(
            open_files = now,
            wanted,
            "the open-file limit is below what the most connections need; raise the container's nofile limit or lower KAESO_SERVER_MAX_CONNECTIONS"
        );
    }
}

#[cfg(not(unix))]
fn open_files(_max_connections: usize) {}

// macOS refuses a soft limit above OPEN_MAX (10,240) even when the hard limit is unlimited.
#[cfg(unix)]
fn raise_open_files() -> u64 {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let limit = getrlimit(Resource::Nofile);
    let soft = limit.current.unwrap_or(u64::MAX);
    let hard = limit.maximum.unwrap_or(u64::MAX);
    [hard, 10_240]
        .into_iter()
        .filter(|&n| n > soft && n <= hard)
        .find(|&n| {
            setrlimit(
                Resource::Nofile,
                Rlimit {
                    current: Some(n),
                    maximum: limit.maximum,
                },
            )
            .is_ok()
        })
        .unwrap_or(soft)
}

fn load_config(source: &dyn Source) -> Result<Config> {
    config::load(source).map_err(|e| anyhow::anyhow!("configuration: {e}"))
}

async fn run(command: Command) -> Result<()> {
    let config = load_config(&ProcessSource)?;
    kaeso_server::telemetry::init_logging(&config.log)?;
    for variable in config::unknown_variables(&ProcessSource) {
        tracing::warn!(
            %variable,
            "ignoring an environment variable that names no setting; see https://docs.kaeso.app/self-hosting/configuration"
        );
    }
    for retired in config::retired_settings(&ProcessSource) {
        tracing::warn!(
            setting = retired.key,
            variable = retired.env,
            "ignoring a setting Kaeso no longer reads: {}; remove it",
            retired.why
        );
    }
    match command {
        Command::Serve => {
            open_files(config.server.max_connections);
            let metrics = kaeso_server::telemetry::init_metrics()?;
            let state = kaeso_server::serve::prepare(config).await?;
            kaeso_server::serve::run(state, metrics, shutdown_signal()).await?;
        }
        Command::Migrate => {
            let state = kaeso_server::serve::prepare(config).await?;
            match &state.clickhouse {
                Some(clickhouse) => {
                    clickhouse.migrate(&state.pg).await?;
                    say!("Migrations are up to date.");
                }
                None => say!(
                    "PostgreSQL migrations are up to date. Request logs are off, so ClickHouse has none to run."
                ),
            }
        }
        Command::SetupLink => {
            let state = kaeso_server::serve::prepare(config).await?;
            match kaeso_server::setup::issue_link(&state).await? {
                Some(url) => say!(
                    "{url}\n\nThe link works once, for 24 hours. Older setup links no longer work."
                ),
                None => say!("Kaeso is already set up: a user exists. Sign in instead."),
            }
        }
        Command::User(UserCommand::List {
            instance_admins,
            search,
        }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            let listed = kaeso_server::services::users::operator_list(
                &state,
                instance_admins,
                search.as_deref(),
            )
            .await?;
            say!("{}", user_table(&listed));
        }
        Command::User(UserCommand::Reset2fa { email }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            match kaeso_server::services::users::operator_reset_2fa(&state, &email).await? {
                OperatorReset::UnknownEmail => anyhow::bail!("no user has the address {email}"),
                OperatorReset::Removed => say!(
                    "Two-factor authentication of {email} was reset and every session ended. They set it up again at their next sign-in."
                ),
                OperatorReset::NothingToRemove => {
                    say!("{email} had no two-factor authentication; every session ended.")
                }
            }
            state.mailer.flush().await;
        }
        Command::User(UserCommand::SignInLink { email }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            match kaeso_server::services::users::operator_sign_in_link(&state, &email).await? {
                OperatorSignIn::UnknownEmail => anyhow::bail!("no user has the address {email}"),
                OperatorSignIn::Deactivated => {
                    anyhow::bail!("the account of {email} is deactivated; reactivate it first")
                }
                OperatorSignIn::Link(url) => say!(
                    "{}\n\nThe link signs {email} in once, within 15 minutes, even while sign-in links by email are off. Anyone who has it can sign in as {email}: open it yourself and don't share it.",
                    url.expose_secret()
                ),
            }
        }
        Command::Sso(SsoCommand::VerifyDomain { domain, org }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            match notifying(
                &state,
                kaeso_server::services::sso::operator_verify_domain(
                    &state,
                    &domain,
                    org.as_deref(),
                ),
            )
            .await?
            {
                OperatorVerify::NotADomain => anyhow::bail!("{domain} is not a domain"),
                OperatorVerify::NotAnOrg => {
                    anyhow::bail!("--org must be an organization id, such as org_…")
                }
                OperatorVerify::NotListed => {
                    anyhow::bail!("no organization's SSO connection lists {domain}")
                }
                OperatorVerify::Several(orgs) => anyhow::bail!(
                    "several organizations list {domain}; name one with --org: {}",
                    orgs.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                OperatorVerify::VerifiedElsewhere => {
                    anyhow::bail!("another organization has already verified {domain}")
                }
                OperatorVerify::AlreadyVerified(org) => {
                    say!("{domain} was already verified for {org}.")
                }
                OperatorVerify::Verified(org) => say!(
                    "{domain} is verified for {org}: its addresses sign in through the organization's identity provider."
                ),
            }
        }
        Command::Instance(InstanceCommand::AdminSso { org }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            match notifying(
                &state,
                kaeso_server::services::admin_sso::operator_set(&state, &org),
            )
            .await?
            {
                OperatorAdminSso::NotAnOrg => {
                    anyhow::bail!(
                        "{org} is not an organization id; give one such as org_…, or none"
                    )
                }
                OperatorAdminSso::UnknownOrg => anyhow::bail!("no organization has the id {org}"),
                OperatorAdminSso::NotConnected => {
                    anyhow::bail!("{org} has no SSO connection; connect one first")
                }
                OperatorAdminSso::Chosen { org, name } => say!(
                    "Instance admins may now sign in through the single sign-on of {name} ({org})."
                ),
                OperatorAdminSso::Cleared => {
                    say!("Instance admins may no longer sign in through single sign-on.")
                }
            }
        }
        Command::MasterKey(MasterKeyCommand::Rewrap) => {
            let state = kaeso_server::serve::prepare(config).await?;
            let report =
                kaeso_server::services::master_key::rewrap(&state.pg, &state.keyring).await?;
            let active = state.keyring.active().id().to_owned();
            say!(
                "Re-wrapped {} data keys with the active master key `{active}`.",
                report.rewrapped
            );
            for (id, n) in &report.usage {
                say!("  `{id}` wraps {n} stored secrets");
            }
            let unused: Vec<&str> = state
                .keyring
                .ids()
                .filter(|id| *id != active && !report.usage.contains_key(*id))
                .collect();
            if unused.is_empty() {
                say!("No older master key can be removed yet.");
            } else {
                say!(
                    "No stored secret uses {}; remove {} from KAESO_MASTER_KEYS once every instance runs with the new list. Unsubscribe links in emails sent before the rotation stop working then.",
                    unused
                        .iter()
                        .map(|i| format!("`{i}`"))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if unused.len() == 1 { "it" } else { "them" }
                );
            }
        }
        Command::Mail(MailCommand::Test { address }) => {
            let logged =
                config.mail.transport == config::MailTransport::Log || config.smtp.host.is_none();
            kaeso_server::serve::send_test_email(&config, &address)
                .await
                .map_err(|e| anyhow::anyhow!("the email was not sent: {e}"))?;
            if logged {
                say!(
                    "No SMTP server is set, so the email went to the gateway's log instead of {address}; see KAESO_MAIL_TRANSPORT and KAESO_SMTP_HOST."
                );
            } else {
                say!("The mail server took the email for {address}.");
            }
        }
        Command::Kpmr(KpmrCommand::Sync) => {
            anyhow::ensure!(
                config.kpmr.sync,
                "model data sync is off; set KAESO_KPMR_SYNC=true to fetch model data"
            );
            let state = kaeso_server::serve::prepare(config).await?;
            match kaeso_server::services::kpmr::sync(&state).await? {
                kaeso_server::services::kpmr::Synced::Unchanged => {
                    say!("The model data is current: KPMR has nothing new.");
                }
                kaeso_server::services::kpmr::Synced::Applied(a) => say!(
                    "Applied new model data: {} price changes, {} models no longer listed, {} listed again. Every gateway reloads it.",
                    a.price_changes,
                    a.delisted,
                    a.relisted
                ),
            }
        }
        Command::MasterKey(MasterKeyCommand::Generate)
        | Command::Config(_)
        | Command::Healthcheck { .. }
        | Command::Tls(_)
        | Command::Openapi => {}
    }
    Ok(())
}

// Tab-separated, so it reads in a terminal and splits with `cut -f`.
fn user_table(listed: &[kaeso_server::services::users::Listed]) -> String {
    if listed.is_empty() {
        return "No account matches.".to_owned();
    }
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut lines = vec!["EMAIL\tNAME\tSTATE\tINSTANCE ADMIN\tTWO-FACTOR\tCREATED".to_owned()];
    lines.extend(listed.iter().map(|u| {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            u.email,
            u.name,
            u.state,
            yes(u.instance_admin),
            yes(u.two_factor),
            u.created_at.date()
        )
    }));
    lines.join("\n")
}

fn probe_address(config: &Config) -> SocketAddr {
    let ip = match config.listen.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, config.listen.port())
}

// `/healthz` answers while the process runs, for a liveness check: a database outage must not
// make an orchestrator restart every gateway. `/readyz` answers 503 while PostgreSQL or Valkey
// can't be reached, for a readiness check; `degraded` (ClickHouse only) still passes.
async fn healthcheck(source: &dyn Source, ready: bool) -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let probe = probe_address(&load_config(source)?);
    let path = if ready { "/readyz" } else { "/healthz" };
    let check = async {
        let mut stream = tokio::net::TcpStream::connect(probe).await?;
        stream
            .write_all(format!("GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n").as_bytes())
            .await?;
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await?;
        anyhow::Ok(response)
    };
    let response = match tokio::time::timeout(std::time::Duration::from_secs(3), check).await {
        Ok(Ok(response)) => response,
        _ if ready => anyhow::bail!("the gateway is not ready"),
        _ => anyhow::bail!("the gateway is not healthy"),
    };
    let ok = response.starts_with(b"HTTP/1.0 200") || response.starts_with(b"HTTP/1.1 200");
    if ready {
        let body = response
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .and_then(|at| response.get(at + 4..));
        if let Some(body) = body {
            say!("{}", String::from_utf8_lossy(body).trim_end());
        }
        anyhow::ensure!(ok, "the gateway is not ready");
        return Ok(());
    }
    anyhow::ensure!(ok, "the gateway is not healthy");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::warn!(error = %e, "cannot listen for Ctrl-C; only SIGTERM stops the gateway");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => {
                tracing::warn!(error = %e, "cannot listen for SIGTERM; only Ctrl-C stops the gateway");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

#[cfg(test)]
mod tests {
    use kaeso_server::config::MapSource;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn only_the_old_name_gets_the_note_wherever_it_lives() {
        let called = |program: &str| called_by_old_name(Some(std::ffi::OsStr::new(program)));
        for old in ["kaeso", "/usr/local/bin/kaeso", "./kaeso", "kaeso.exe"] {
            assert!(called(old), "{old}");
        }
        for other in [
            "kaeso-gateway",
            "/usr/local/bin/kaeso-gateway",
            "target/debug/kaeso-gateway",
            "/usr/local/bin/kaeso/serve",
            "kaeso-testkit",
            "",
        ] {
            assert!(!called(other), "{other}");
        }
        assert!(!called_by_old_name(None));
    }

    #[cfg(unix)]
    #[test]
    fn the_open_file_limit_is_raised_as_far_as_the_system_lets_it() {
        use rustix::process::{Resource, getrlimit};
        let before = getrlimit(Resource::Nofile);
        let raised = raise_open_files();
        let after = getrlimit(Resource::Nofile).current.unwrap_or(u64::MAX);
        assert_eq!(raised, after);
        assert!(after >= before.current.unwrap_or(u64::MAX));
        assert!(after >= before.maximum.unwrap_or(u64::MAX).min(10_240));
    }

    fn source(listen: &str) -> MapSource {
        MapSource::new()
            .set("KAESO_PUBLIC_URL", "https://kaeso.example.com")
            .set("KAESO_POSTGRES_URL", "postgres://kaeso@db/kaeso")
            .set("KAESO_CLICKHOUSE_URL", "http://kaeso:pw@clickhouse:8123")
            .set("KAESO_VALKEY_URL", "redis://valkey:6379")
            .set("KAESO_MASTER_KEYS", "k1:AAAA")
            .set("KAESO_MAIL_TRANSPORT", "log")
            .set("KAESO_CONFIG", "/etc/kaeso.toml")
            .file("/etc/kaeso.toml", format!("listen = \"{listen}\"\n"))
    }

    fn probe(listen: &str) -> SocketAddr {
        probe_address(&load_config(&source(listen)).unwrap())
    }

    #[test]
    fn the_user_list_is_one_tab_separated_line_per_account() {
        use kaeso_server::services::users::Listed;
        let at = time::macros::datetime!(2026-10-01 08:00 UTC);
        let listed = [
            Listed {
                email: "ada@example.com".into(),
                name: "Ada Lovelace".into(),
                state: "active".into(),
                instance_admin: true,
                two_factor: true,
                created_at: at,
            },
            Listed {
                email: "grace@example.com".into(),
                name: "Grace Hopper".into(),
                state: "deactivated".into(),
                instance_admin: false,
                two_factor: false,
                created_at: at,
            },
        ];
        assert_eq!(
            user_table(&listed),
            "EMAIL\tNAME\tSTATE\tINSTANCE ADMIN\tTWO-FACTOR\tCREATED\n\
             ada@example.com\tAda Lovelace\tactive\tyes\tyes\t2026-10-01\n\
             grace@example.com\tGrace Hopper\tdeactivated\tno\tno\t2026-10-01"
        );
        assert_eq!(user_table(&[]), "No account matches.");
    }

    #[test]
    fn the_probe_uses_the_loopback_of_the_listen_family() {
        assert_eq!(probe("0.0.0.0:9000"), "127.0.0.1:9000".parse().unwrap());
        assert_eq!(probe("[::]:9000"), "[::1]:9000".parse().unwrap());
        assert_eq!(probe("10.0.0.5:9000"), "10.0.0.5:9000".parse().unwrap());
    }

    #[tokio::test]
    async fn the_healthcheck_reaches_the_port_of_the_config_file() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let gateway = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 64];
            let n = stream.read(&mut request).await.unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
            String::from_utf8_lossy(&request[..n]).into_owned()
        });
        healthcheck(&source(&format!("0.0.0.0:{port}")), false)
            .await
            .unwrap();
        assert!(gateway.await.unwrap().starts_with("GET /healthz "));
    }

    async fn answering(status: &'static str) -> (u16, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let gateway = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 64];
            let n = stream.read(&mut request).await.unwrap();
            stream
                .write_all(
                    format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\n\r\n{{\"status\":\"x\"}}")
                        .as_bytes(),
                )
                .await
                .unwrap();
            String::from_utf8_lossy(&request[..n]).into_owned()
        });
        (port, gateway)
    }

    #[tokio::test]
    async fn the_ready_check_asks_readyz_and_passes_only_on_a_200() {
        let (port, gateway) = answering("200 OK").await;
        healthcheck(&source(&format!("0.0.0.0:{port}")), true)
            .await
            .unwrap();
        assert!(gateway.await.unwrap().starts_with("GET /readyz "));

        let (port, gateway) = answering("503 Service Unavailable").await;
        let err = healthcheck(&source(&format!("0.0.0.0:{port}")), true)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "the gateway is not ready");
        assert!(gateway.await.unwrap().starts_with("GET /readyz "));

        let (port, _) = answering("503 Service Unavailable").await;
        let err = healthcheck(&source(&format!("0.0.0.0:{port}")), false)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "the gateway is not healthy");
    }

    #[tokio::test]
    async fn the_healthcheck_fails_when_nothing_answers() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let err = healthcheck(&source(&format!("0.0.0.0:{port}")), false)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "the gateway is not healthy");
        let err = healthcheck(&source(&format!("0.0.0.0:{port}")), true)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "the gateway is not ready");
    }
}

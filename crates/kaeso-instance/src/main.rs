#![forbid(unsafe_code)]

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use kaeso_server::config::{self, Config, ProcessSource, Source};
use kaeso_server::serve::ServeError;
use kaeso_server::services::admin_sso::OperatorAdminSso;
use kaeso_server::services::invites::OperatorInvite;
use kaeso_server::services::notifications::dispatch::notifying;
use kaeso_server::services::sso::OperatorVerify;
use kaeso_server::services::users::{OperatorPassword, OperatorReset, OperatorSignIn};
use secrecy::ExposeSecret;
use tokio_util::sync::CancellationToken;

mod tls_check;

const GROUPS: [(&str, &[&str]); 5] = [
    ("Run", &["serve", "migrate"]),
    ("First start and sign-in", &["setup-link", "user", "sso"]),
    ("Settings and keys", &["config", "master-key", "kpmr"]),
    ("Checks", &["mail", "tls"]),
    (
        "For containers and development",
        &["healthcheck", "openapi"],
    ),
];

const AFTER_HELP: &str = "\
Examples:
  kaeso-instance config check
  kaeso-instance setup-link
  kaeso-instance user list --instance-admins
  docker compose exec gateway kaeso-instance setup-link

Settings come from KAESO_… environment variables and the file KAESO_CONFIG names.
A failing command prints its error on standard error and exits 1; a mistyped one exits 2.
Run `kaeso-instance <COMMAND> --help` for a command's own options.
Documentation: https://docs.kaeso.app/self-hosting/installation#run-kaesos-commands";

#[derive(Parser)]
#[command(
    name = "kaeso-instance",
    version,
    about = "The server of a Kaeso instance: the gateway, and the commands its operator runs beside it",
    long_about = None,
    disable_help_subcommand = true
)]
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
    #[command(about = "Print a one-time setup link while no user exists")]
    SetupLink,
    #[command(
        subcommand,
        about = "List accounts, print one-time links for people, reset two-factor authentication"
    )]
    User(UserCommand),
    #[command(
        subcommand,
        about = "Verify an SSO domain, choose the SSO that may administer the instance"
    )]
    Sso(SsoCommand),
    #[command(subcommand, about = "Check the settings without starting the gateway")]
    Config(ConfigCommand),
    #[command(subcommand, about = "Create and rotate master keys")]
    MasterKey(MasterKeyCommand),
    #[command(
        subcommand,
        about = "Fetch model data from KPMR, the Kaeso Provider & Model Registry"
    )]
    Kpmr(KpmrCommand),
    #[command(subcommand, about = "Send a test email")]
    Mail(MailCommand),
    #[command(subcommand, about = "Check the TLS connections Kaeso opens")]
    Tls(TlsCommand),
    #[command(
        about = "Exit 0 when the local gateway answers, for container health checks",
        long_about = "Exit 0 when the local gateway answers `GET /healthz`, or with --ready `GET /readyz`, for container health checks"
    )]
    Healthcheck {
        #[arg(
            long,
            help = "Ask `/readyz` instead, print its answer, and exit 0 only while PostgreSQL and Valkey answer: for a readiness check, not a liveness check"
        )]
        ready: bool,
    },
    #[command(
        about = "Print the Platform API's OpenAPI document",
        long_about = "Print the Platform API's OpenAPI document (`kaeso-instance openapi > openapi.json`)"
    )]
    Openapi,
}

#[derive(Subcommand)]
enum UserCommand {
    #[command(
        about = "List the accounts, one tab-separated line each",
        long_about = "List the accounts with their address, name, state, whether they are instance admins and use two-factor authentication, and when they were created, one tab-separated line each"
    )]
    List {
        #[arg(long, help = "Only instance admins")]
        instance_admins: bool,
        #[arg(
            long,
            value_name = "TEXT",
            help = "Only accounts whose address or name contains this text"
        )]
        search: Option<String>,
    },
    #[command(
        name = "sign-in-link",
        about = "Print a one-time sign-in link for a user",
        long_about = "Print a one-time sign-in link for a user, for when no other way to sign in works, such as before single sign-on is set up"
    )]
    SignInLink {
        #[arg(help = "The user's email address")]
        email: String,
    },
    #[command(
        name = "invite-link",
        about = "Print a new link to someone's invitation, for you to pass on",
        long_about = "Print a new link to someone's unanswered invitation, for you to pass on when no email reaches them; the link before stops working"
    )]
    InviteLink {
        #[arg(help = "The invited email address")]
        email: String,
        #[arg(
            long,
            value_name = "ORG",
            help = "The organization's id, or none for the install itself, when the address has several invitations"
        )]
        org: Option<String>,
    },
    #[command(
        name = "password-link",
        about = "Print a one-time link to set a new password for a user",
        long_about = "Print a one-time link to set a new password for a user, as the email from Forgot your password? holds; links before it stop working"
    )]
    PasswordLink {
        #[arg(help = "The user's email address")]
        email: String,
    },
    #[command(
        name = "reset-2fa",
        about = "Remove a user's two-factor authentication and end their sessions",
        long_about = "Remove a user's TOTP and recovery codes and end their sessions, as a last resort when they lost their device"
    )]
    Reset2fa {
        #[arg(help = "The user's email address")]
        email: String,
    },
}

#[derive(Subcommand)]
enum SsoCommand {
    #[command(
        name = "verify-domain",
        about = "Mark an SSO email domain as verified without its DNS record",
        long_about = "Mark an SSO email domain as verified without its DNS TXT record, for a domain public DNS doesn't answer for"
    )]
    VerifyDomain {
        #[arg(help = "The email domain, such as acme.example")]
        domain: String,
        #[arg(
            long,
            value_name = "ORG",
            help = "The organization's id, when several list the domain"
        )]
        org: Option<String>,
    },
    #[command(
        name = "instance-admins",
        about = "Choose the organization whose SSO may administer the instance, or none",
        long_about = "Choose the organization whose single sign-on may administer the instance, or none, for when no instance admin can change it in the console"
    )]
    InstanceAdmins {
        #[arg(help = "The organization's id, such as org_…, or none")]
        org: String,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    #[command(
        about = "Load the settings and parse the master keys, without a database",
        long_about = "Load the settings and parse the master keys, without a database; exit 1 with the error the gateway would stop with"
    )]
    Check,
}

#[derive(Subcommand)]
enum MailCommand {
    #[command(
        about = "Send a test email and print what the mail server answered",
        long_about = "Send a test email with the configured mail settings and print what the mail server answered"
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
        about = "Connect to each address as Kaeso does and print what TLS settled on",
        long_about = "Connect to each address as Kaeso does and print the TLS version, the key exchange, whether it is post-quantum, and the certificate's key; without addresses, check the ones the settings name"
    )]
    Check {
        #[arg(
            value_name = "ADDRESS",
            help = "Addresses such as https://api.openai.com, kaeso.example.com or rediss://valkey.example.com"
        )]
        addresses: Vec<String>,
        #[arg(
            long,
            value_name = "FILE",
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
        about = "Re-wrap every stored data key with the active (first) master key",
        long_about = "Re-wrap every stored data key with the active (first) master key and report which key ids are still in use"
    )]
    Rewrap,
}

fn wrapped(text: &str, width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines.join("\n")
}

// clap wraps help only with a terminal-size dependency, so the long texts are wrapped here.
fn wrap_help(command: clap::Command) -> clap::Command {
    let long = command
        .get_long_about()
        .map(|about| wrapped(&about.to_string(), 90));
    let command = match long {
        Some(about) => command.long_about(about),
        None => command,
    };
    command
        .mut_args(|arg| match arg.get_help().map(ToString::to_string) {
            Some(help) => arg.help(wrapped(&help, 80)),
            None => arg,
        })
        .mut_subcommands(wrap_help)
}

// clap 4 lists subcommands under one heading, so the grouped list is the help's own template.
fn cli() -> clap::Command {
    use clap::CommandFactory as _;
    let command = wrap_help(Cli::command());
    let width = GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter())
        .map(|name| name.len())
        .max()
        .unwrap_or(0);
    let mut groups = String::new();
    for (heading, names) in GROUPS {
        groups.push_str(&format!("{heading}:\n"));
        for name in names {
            let about = command
                .find_subcommand(name)
                .and_then(|c| c.get_about())
                .map(ToString::to_string)
                .unwrap_or_default();
            groups.push_str(&format!("  {name:width$}  {about}\n"));
        }
        groups.push('\n');
    }
    command.help_template(format!(
        "{{about}}\n\n{{usage-heading}} {{usage}}\n\n{groups}Options:\n{{options}}\n\n{AFTER_HELP}\n"
    ))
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

// From 3.7 on, mimalloc gives memory back only while it hands out more, so a gateway nobody calls
// would keep what its start needed. On a thread of its own, so that no request waits for it.
async fn give_memory_back() {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        if tokio::task::spawn_blocking(|| mimalloc::collect(false))
            .await
            .is_err()
        {
            return;
        }
    }
}

fn main() -> Result<()> {
    kaeso_crypto::tls::install();
    use clap::FromArgMatches as _;
    let cli = Cli::from_arg_matches(&cli().get_matches()).unwrap_or_else(|e| e.exit());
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
        other => {
            let runtime = runtime()?;
            let ran = runtime.block_on(run(other));
            runtime.shutdown_timeout(BLOCKING_WORK_WAIT);
            ran
        }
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

// A name lookup that nobody answers runs on a thread that can't be stopped, and the runtime would
// wait for it at the end.
const BLOCKING_WORK_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")
}

// Each open stream holds two sockets, one to the app and one to the provider, and a stopping gateway
// takes all that still wait for it. Rust keeps the soft open-file limit it was started with, often 1,024
// in a container.
#[cfg(unix)]
fn open_files(max_connections: usize) {
    let wanted = u64::try_from(max_connections)
        .unwrap_or(u64::MAX)
        .saturating_mul(2)
        .saturating_add(u64::from(kaeso_server::serve::WAITING_CONNECTIONS))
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
    let Signals {
        stop,
        hand_over,
        deaf,
    } = match command {
        Command::Serve => signals(),
        _ => Signals::default(),
    };
    let mut config = load_config(&ProcessSource)?;
    kaeso_server::telemetry::init_logging(&config.log)?;
    for why in deaf {
        tracing::warn!("{why}");
    }
    // Only a running gateway counts usage. The other commands would leave an empty journal in the
    // spool, or warn where they have none, as in the chart's migration Job.
    if !matches!(command, Command::Serve) {
        config.usage.spool_dir = "off".into();
    }
    for variable in config::unknown_variables(&ProcessSource) {
        tracing::warn!(
            %variable,
            "ignoring an environment variable that names no setting; see https://docs.kaeso.app/self-hosting/configuration"
        );
    }
    match command {
        Command::Serve => {
            open_files(config.server.max_connections);
            tokio::spawn(give_memory_back());
            let metrics = kaeso_server::telemetry::init_metrics()?;
            let overrides = kaeso_server::serve::Overrides::default();
            // One that serves nobody yet has nothing to hand over.
            let starting = CancellationToken::new();
            let (told, either) = ((stop.clone(), hand_over.clone()), starting.clone());
            tokio::spawn(async move {
                tokio::select! {
                    () = told.0.cancelled() => {}
                    () = told.1.cancelled() => {}
                }
                either.cancel();
            });
            match kaeso_server::serve::prepare_until(config, overrides, &starting).await {
                Ok(state) => {
                    kaeso_server::serve::run_until(state, metrics, stop, hand_over).await?;
                }
                Err(ServeError::Stopped) => {
                    tracing::info!("the gateway was told to stop while it started");
                }
                Err(e) => return Err(e.into()),
            }
        }
        Command::Migrate => {
            let state = kaeso_server::serve::prepare(config).await?;
            if kaeso_server::serve::migrate_clickhouse(&state).await? {
                say!("Migrations are up to date.");
            } else {
                say!(
                    "PostgreSQL migrations are up to date. Request logs are off, so ClickHouse has none to run."
                );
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
                OperatorReset::UnknownEmail => anyhow::bail!("{}", unknown_email(&email)),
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
                OperatorSignIn::UnknownEmail => anyhow::bail!("{}", unknown_email(&email)),
                OperatorSignIn::Deactivated => {
                    anyhow::bail!(
                        "the account of {email} is deactivated; reactivate it in the console first"
                    )
                }
                OperatorSignIn::Link(url) => say!(
                    "{}\n\nThe link signs {email} in once, within 15 minutes, even while sign-in links by email are off. Anyone who has it can sign in as {email}: open it yourself and don't share it.",
                    url.expose_secret()
                ),
            }
        }
        Command::User(UserCommand::InviteLink { email, org }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            match kaeso_server::services::invites::operator_link(&state, &email, org.as_deref())
                .await?
            {
                OperatorInvite::NotAnOrg => anyhow::bail!(
                    "--org must be an organization id, such as org_…, or none for the install itself"
                ),
                OperatorInvite::NoInvite => anyhow::bail!(
                    "no unanswered invitation for {email}{}; invite the address in the console first",
                    if org.is_some() { " there" } else { "" }
                ),
                OperatorInvite::AlreadyMember(org) => {
                    anyhow::bail!("{email} is already a member of {org}")
                }
                OperatorInvite::Several(orgs) => anyhow::bail!(
                    "{email} has several invitations; name one with --org: {}",
                    orgs.into_iter()
                        .map(|org| match org {
                            Some((id, name)) => format!("{id} ({name})"),
                            None => "none (the install itself)".to_owned(),
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                OperatorInvite::Link {
                    url,
                    email,
                    joins,
                    expires_at,
                } => say!(
                    "{}\n\nThe link invites {email} to {} and works once, until {}. The link before no longer works. Whoever opens it joins as {email}: send it only to them.",
                    url.expose_secret(),
                    match joins {
                        Some((org, role)) => format!("{org} with the role {role}"),
                        None => "this install".to_owned(),
                    },
                    expires_at.date()
                ),
            }
        }
        Command::User(UserCommand::PasswordLink { email }) => {
            let state = kaeso_server::serve::prepare(config).await?;
            match kaeso_server::services::users::operator_password_link(&state, &email).await? {
                OperatorPassword::UnknownEmail => anyhow::bail!("{}", unknown_email(&email)),
                OperatorPassword::Deactivated => anyhow::bail!(
                    "the account of {email} is deactivated; reactivate it in the console first"
                ),
                OperatorPassword::PasswordsOff => anyhow::bail!(
                    "passwords are off on this install; `kaeso-instance user sign-in-link` signs {email} in"
                ),
                OperatorPassword::SsoOnly(org) => anyhow::bail!(
                    "{org} requires its single sign-on for {email}, so a password wouldn't sign them in"
                ),
                OperatorPassword::Link(url) => say!(
                    "{}\n\nThe link sets a new password for {email} once, within 15 minutes, and then ends every session of theirs. Links before it no longer work. Whoever opens it can take the account over: send it only to them.",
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
        Command::Sso(SsoCommand::InstanceAdmins { org }) => {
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
                    anyhow::bail!("{org} has no SSO connection; connect one in the console first")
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
                    "No SMTP server is set, so no email went to {address}; set KAESO_MAIL_TRANSPORT=smtp and KAESO_SMTP_HOST to send."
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
fn unknown_email(email: &str) -> String {
    format!("no user has the address {email}; `kaeso-instance user list` shows every account")
}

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

#[derive(Default)]
struct Signals {
    stop: CancellationToken,
    // Another gateway serves beside this one, such as the next release's in an update.
    hand_over: CancellationToken,
    deaf: Vec<String>,
}

// Listens from the call on, not from the first poll: as process 1 of a container, the gateway
// would lose a signal that comes while it migrates, and run on until Docker kills it.
// The logs aren't set up yet, so what it can't listen for is given back.
fn signals() -> Signals {
    let stop = CancellationToken::new();
    let hand_over = CancellationToken::new();
    #[cfg_attr(not(unix), expect(unused_mut))]
    let mut deaf = Vec::new();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        for (kind, name, told) in [
            (SignalKind::interrupt(), "SIGINT", &stop),
            (SignalKind::terminate(), "SIGTERM", &stop),
            (SignalKind::user_defined1(), "SIGUSR1", &hand_over),
        ] {
            match signal(kind) {
                Ok(mut signals) => {
                    let told = told.clone();
                    tokio::spawn(async move {
                        if signals.recv().await.is_some() {
                            tracing::info!(signal = name, "told to stop");
                            told.cancel();
                        }
                    });
                }
                Err(e) => deaf.push(format!("cannot listen for {name}: {e}")),
            }
        }
    }
    #[cfg(not(unix))]
    {
        let stop = stop.clone();
        tokio::spawn(async move {
            match tokio::signal::ctrl_c().await {
                Ok(()) => stop.cancel(),
                Err(e) => tracing::warn!(error = %e, "cannot listen for Ctrl-C"),
            }
        });
    }
    Signals {
        stop,
        hand_over,
        deaf,
    }
}

#[cfg(test)]
mod tests {
    use kaeso_server::config::MapSource;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn every_command_is_in_exactly_one_group_of_the_help() {
        let mut grouped: Vec<&str> = GROUPS
            .iter()
            .flat_map(|(_, names)| names.iter().copied())
            .collect();
        let command = cli();
        let mut commands: Vec<&str> = command.get_subcommands().map(|c| c.get_name()).collect();
        grouped.sort_unstable();
        commands.sort_unstable();
        assert_eq!(grouped, commands);
    }

    #[test]
    fn an_unknown_address_points_at_the_list_of_accounts() {
        assert_eq!(
            unknown_email("owner@example.com"),
            "no user has the address owner@example.com; `kaeso-instance user list` shows every account"
        );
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

//! `kaeso.toml`, the one file of a Kaeso without a database: read, checked, and turned into the
//! types a request uses. Every name in it is the Platform API's. No network, no Tokio, and no
//! file is opened here: the caller hands in the text and reads the secrets it names.

#![forbid(unsafe_code)]

mod id;
mod keys;
mod limits;
mod models;
mod problem;
mod provider_keys;
mod providers;
mod reader;
mod request_log;
mod routes;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ipnet::IpNet;
use kaeso_core::calendar::Zone;
use kaeso_core::catalogue::resolve::Catalogue;
use kaeso_core::catalogue::route::MAX_RETRIES;
use kaeso_core::id::{ApiKeyId, CredentialId};
use kaeso_core::kpmr;
use kaeso_core::limits::Limit;
use kaeso_core::provider::AuthMethod;
use kaeso_core::providers::OrgProviders;
use secrecy::SecretString;
use time::OffsetDateTime;
use toml::de::{DeTable, DeValue};
use uuid::Uuid;

pub use problem::{Problem, Problems};

use crate::models::Models;
use crate::problem::Notes;
use crate::providers::Providers;
use crate::reader::{Table, shown};

/// What a Kaeso that runs from a file serves.
#[derive(Debug, Default)]
pub struct File {
    /// The one organization and project everything in the file belongs to.
    pub org_id: Uuid,
    pub project_id: Uuid,
    /// The time zone the limits' calendar windows follow; `None` is the instance's.
    pub limits_time_zone: Option<String>,
    pub provider_keys: Vec<ProviderKey>,
    pub custom_providers: OrgProviders,
    /// The models and aliases.
    pub catalogue: Catalogue,
    pub retries: u8,
    pub serve_replacement: bool,
    pub keys: Vec<ApiKey>,
    pub limits: Vec<Limit>,
    pub request_log: Option<RequestLog>,
    /// The settings outside `[gateway]`, for the caller to check and read.
    pub settings: Vec<Setting>,
    pub warnings: Vec<Problem>,
}

#[derive(Debug)]
pub struct ProviderKey {
    pub id: CredentialId,
    pub name: String,
    pub provider: String,
    pub auth_method: AuthMethod,
    pub secret: SecretString,
    /// Where the secret was read; `None` for an `aws_role` without one.
    pub from: Option<SecretFrom>,
    pub location: Option<String>,
    pub account_id: Option<String>,
    pub gateway_id: Option<String>,
    pub endpoint: Option<String>,
    pub priority: u8,
    pub weight: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretFrom {
    Env(String),
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiKey {
    pub id: ApiKeyId,
    pub name: String,
    /// The SHA-256 of the key, as [`kaeso_core::secret::hash`] makes it.
    pub hash: [u8; 32],
    /// The catalogue models it may call; `None` is every model.
    pub models: Option<BTreeSet<Uuid>>,
    /// The networks it may be used from; empty is every network.
    pub allowed_networks: Vec<IpNet>,
    pub expires_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestLog {
    pub to: LogTarget,
    /// How many days its files are kept; `None` is the instance's setting.
    pub metadata_retention_days: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogTarget {
    Stdout,
    File(PathBuf),
}

/// A setting outside `[gateway]` by its whole name, such as `log.level`, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub key: String,
    pub line: usize,
    pub column: usize,
}

/// Reads what a file's `secret = { env = … }` and `secret = { file = … }` name. No secret is
/// longer than 16 KiB, so a reader stops one byte after that instead of filling the memory.
pub trait Secrets {
    fn var(&self, name: &str) -> Option<String>;
    fn read_file(&self, path: &Path) -> std::io::Result<String>;
}

/// Reads a file whole, or names everything wrong with it. `snapshot` is the newest model data
/// there is; a model it doesn't list is a warning, so a file that worked never stops working
/// because the data at hand is older.
pub fn read(
    text: &str,
    snapshot: &kpmr::Catalogue,
    now: OffsetDateTime,
    secrets: &dyn Secrets,
) -> Result<File, Problems> {
    let (file, problems) = build(text, snapshot, now, Some(secrets));
    if problems.errors.is_empty() {
        Ok(File {
            warnings: problems.warnings,
            ..file
        })
    } else {
        Err(problems)
    }
}

/// Everything [`read`] would say of a file but for its secrets, which aren't read, as where a
/// file is written they often aren't there.
pub fn check(text: &str, snapshot: &kpmr::Catalogue, now: OffsetDateTime) -> Problems {
    build(text, snapshot, now, None).1
}

const START: std::ops::Range<usize> = 0..0;

const FROM_A_DATABASE: &[&str] = &[
    "postgres",
    "valkey",
    "clickhouse",
    "master_keys",
    "public_url",
];

const ABSENT: &[(&str, &str)] = &[
    ("agent_protection", "agent protection"),
    ("batches", "batches"),
    ("groups", "groups"),
    ("guardrails", "guardrails"),
    ("mcp_servers", "MCP servers"),
    ("members", "members"),
    ("projects", "projects"),
    ("prompts", "prompts"),
    ("response_cache", "response cache"),
    ("service_accounts", "service accounts"),
    ("sources", "sources"),
    ("webhooks", "webhooks"),
];

fn build(
    text: &str,
    snapshot: &kpmr::Catalogue,
    now: OffsetDateTime,
    secrets: Option<&dyn Secrets>,
) -> (File, Problems) {
    let mut notes = Notes::default();
    let (root, broken) = DeTable::parse_recoverable(text);
    for error in &broken {
        let at = error.span().unwrap_or(START);
        let message = match error.message() {
            "duplicate key" => "This name is in the file twice; keep one of the two.".to_owned(),
            said => format!("This isn't valid TOML: {said}."),
        };
        notes.error(&at, message);
    }
    // What a broken line meant isn't known, so checking the rest would blame the wrong places.
    if notes.has_errors() {
        return (File::default(), notes.placed(text));
    }
    let mut root = Table::root(root.get_ref());
    runs_from_file(&mut root, &mut notes);
    for name in FROM_A_DATABASE {
        root.refuse(
            name,
            &format!(
                "`{name}` belongs to a Kaeso with a database; leave it out with `store = \"file\"`."
            ),
            &mut notes,
        );
    }
    let mut file = File {
        org_id: id::of("org", ""),
        project_id: id::of("project", ""),
        settings: settings(&root, text),
        ..File::default()
    };
    match root.get("gateway") {
        Some(value) => {
            if let Some(table) = Table::of(value, "`[gateway]`", &mut notes) {
                gateway(table, snapshot, now, secrets, &mut file, &mut notes);
            }
        }
        None => notes.error(
            &START,
            "There is no `[gateway]`, which holds the provider keys, the models and the API keys.",
        ),
    }
    (file, notes.placed(text))
}

fn runs_from_file(root: &mut Table<'_, '_>, notes: &mut Notes) {
    const NEEDED: &str = "`store = \"file\"` is missing: it says that Kaeso runs from this file, without a database.";
    match root.get("store") {
        None => notes.error(&START, NEEDED),
        Some(value) if value.get_ref().as_str() == Some("file") => {}
        Some(value) => {
            let given = value.get_ref().as_str().and_then(shown);
            let message = match given {
                Some(given) => {
                    format!("`store` can't be {given} here; only `file` goes with `[gateway]`.")
                }
                None => "`store` takes `\"file\"`.".to_owned(),
            };
            notes.error(&value.span(), message);
        }
    }
}

fn gateway(
    mut table: Table<'_, '_>,
    snapshot: &kpmr::Catalogue,
    now: OffsetDateTime,
    secrets: Option<&dyn Secrets>,
    file: &mut File,
    notes: &mut Notes,
) {
    for (name, words) in ABSENT {
        table.refuse(
            name,
            &format!("A Kaeso that runs from a file has no {words}; leave `{name}` out."),
            notes,
        );
    }
    table.refuse(
        "currency",
        "Prices and budgets in a file are in US dollars; leave `currency` out.",
        notes,
    );
    file.limits_time_zone = time_zone(&mut table, notes);
    file.retries = table
        .number("retries", 0..=i64::from(MAX_RETRIES), notes)
        .unwrap_or(0);
    file.serve_replacement = table.flag("serve_replacement", notes).unwrap_or(false);

    let providers = Providers::read(&mut table, notes);
    let provider_keys = provider_keys::read(&mut table, &providers, secrets, notes);
    let mut models = Models::read(
        &mut table,
        &providers,
        &provider_keys.keyed,
        snapshot,
        notes,
    );
    let aliases = table.entries("aliases", "an alias", notes);
    models.with_aliases(table.names("aliases").into_iter());
    let keys = table.entries("keys", "an API key", notes);
    let key_ids: BTreeMap<&str, ApiKeyId> = table
        .names("keys")
        .into_iter()
        .map(|name| (name, ApiKeyId::from_uuid(id::of("key", name))))
        .collect();
    if key_ids.is_empty() {
        notes.warning(
            &table.at,
            "There is no key under `[gateway.keys]`, so every request is refused.",
        );
    }
    let aliases = routes::aliases(aliases, &models, &key_ids, notes);
    file.keys = keys::read(keys, &key_ids, &models, now, notes);
    file.limits = limits::read(
        &mut table,
        &limits::Named {
            project: file.project_id,
            zone: file.limits_time_zone.as_deref(),
            keys: &key_ids,
            models: &models,
            providers: &providers,
        },
        notes,
    );
    file.request_log = request_log::read(&mut table, notes);
    table.finish(notes);
    file.provider_keys = provider_keys.keys;
    file.catalogue = Catalogue::new(models.entries, aliases);
    file.custom_providers = providers.known;
}

fn time_zone(table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<String> {
    let given = table.text("limits_time_zone", notes)?;
    // A name it doesn't know reads as UTC.
    let known = !given.value.is_empty() && Zone::new(given.value).name() == given.value;
    if !known {
        notes.error(
            &given.at,
            "`limits_time_zone` isn't a known time zone; choose one such as `Europe/Berlin`.",
        );
    }
    known.then(|| given.value.to_owned())
}

fn settings(root: &Table<'_, '_>, text: &str) -> Vec<Setting> {
    let mut found = Vec::new();
    for (key, value) in root.fields() {
        let name: &str = key.get_ref().as_ref();
        if name != "store" && name != "gateway" && !FROM_A_DATABASE.contains(&name) {
            collect(
                name.to_owned(),
                key.span().start,
                value.get_ref(),
                &mut found,
            );
        }
    }
    // Placed as problems are, so both name the same line and column.
    let mut notes = Notes::default();
    for (key, at) in found {
        notes.error(&(at..at), key);
    }
    notes
        .placed(text)
        .errors
        .into_iter()
        .map(|p| Setting {
            key: p.message,
            line: p.line,
            column: p.column,
        })
        .collect()
}

// No setting's name has more than three parts, such as `providers.openai.base_url`.
const MAX_PARTS: usize = 4;

fn collect(name: String, at: usize, value: &DeValue<'_>, found: &mut Vec<(String, usize)>) {
    match value {
        DeValue::Table(fields) if name.split('.').count() < MAX_PARTS && !fields.is_empty() => {
            for (key, value) in fields {
                let part: &str = key.get_ref().as_ref();
                collect(
                    format!("{name}.{part}"),
                    key.span().start,
                    value.get_ref(),
                    found,
                );
            }
        }
        _ => found.push((name, at)),
    }
}

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::settings::{
    Kind, PROVIDER_ENV_PREFIX, REQUIRED, Setting, parse_provider_env, setting, settings,
};
use super::{AllowedOrigins, Config};

pub trait Source {
    fn var(&self, name: &str) -> Option<String>;
    fn var_names(&self) -> Vec<String>;
    fn read_file(&self, path: &Path) -> std::io::Result<String>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessSource;

impl Source for ProcessSource {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
    fn var_names(&self) -> Vec<String> {
        std::env::vars_os()
            .filter_map(|(name, _)| name.into_string().ok())
            .collect()
    }
    fn read_file(&self, path: &Path) -> std::io::Result<String> {
        std::fs::read_to_string(path)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MapSource {
    vars: std::collections::HashMap<String, String>,
    files: std::collections::HashMap<PathBuf, String>,
}

impl MapSource {
    pub fn new() -> MapSource {
        MapSource::default()
    }

    #[must_use]
    pub fn set(mut self, name: &str, value: impl Into<String>) -> MapSource {
        self.vars.insert(name.to_owned(), value.into());
        self
    }

    #[must_use]
    pub fn file(mut self, path: &str, contents: impl Into<String>) -> MapSource {
        self.files.insert(PathBuf::from(path), contents.into());
        self
    }
}

impl Source for MapSource {
    fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }
    fn var_names(&self) -> Vec<String> {
        self.vars.keys().cloned().collect()
    }
    fn read_file(&self, path: &Path) -> std::io::Result<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such file"))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{env} ({key}) is required: {description}")]
    Missing {
        key: &'static str,
        env: &'static str,
        description: &'static str,
    },
    #[error("{env} ({key}) {reason}")]
    Invalid {
        key: String,
        env: String,
        reason: String,
    },
    #[error("cannot read {what} {path}: {reason}")]
    File {
        what: String,
        path: PathBuf,
        reason: String,
    },
    #[error(
        "unknown setting `{key}` in {path}; see https://docs.kaeso.app/self-hosting/configuration for every setting"
    )]
    UnknownKey { key: String, path: PathBuf },
    #[error(
        "{origin} {reason}; see https://docs.kaeso.app/self-hosting/configuration#provider-settings"
    )]
    Provider { origin: String, reason: String },
}

impl ConfigError {
    pub(crate) fn invalid(key: &str, reason: String) -> ConfigError {
        let env = setting(key).map_or_else(|| key.to_owned(), |s| s.env.to_string());
        ConfigError::Invalid {
            key: key.to_owned(),
            env,
            reason,
        }
    }
}

pub fn load(source: &dyn Source) -> Result<Config, ConfigError> {
    let mut table = Table::new();
    for s in settings() {
        if let Some(default) = s.default {
            insert(&mut table, &s.key, typed(s, default)?);
        }
    }
    let mut set = HashSet::new();
    if let Some(ConfigFile { path, keys }) = config_file(source)? {
        for (key, value) in keys {
            if setting(&key).is_none() {
                return Err(unknown_file_key(key, path));
            }
            insert(&mut table, &key, value);
            set.insert(key);
        }
    }
    check_provider_vars(source)?;
    for s in settings() {
        if let Some(value) = env_value(source, s)? {
            insert(&mut table, &s.key, typed(s, &value)?);
            set.insert(s.key.to_string());
        }
    }
    // The header timeout alone ended idle connections once; whoever chose it keeps what it did.
    if set.contains("server.header_read_timeout")
        && !set.contains("server.idle_timeout")
        && let Some(chosen) = get(&table, "server.header_read_timeout").cloned()
    {
        insert(&mut table, "server.idle_timeout", chosen);
    }
    for key in REQUIRED {
        if get(&table, key).is_none() {
            let s = setting(key).ok_or_else(|| ConfigError::invalid(key, "is unknown".into()))?;
            return Err(ConfigError::Missing {
                key: &s.key,
                env: &s.env,
                description: &s.description,
            });
        }
    }
    let given = table.clone();
    let mut config: Config = serde_path_to_error::deserialize(Value::Table(table)).map_err(
        |e: serde_path_to_error::Error<toml::de::Error>| {
            let path = e.path().to_string();
            let message = e.inner().message();
            match setting(&path) {
                // Serde quotes the value it could not take, such as a password of digits without quotes.
                Some(s) if s.secret => ConfigError::invalid(
                    &s.key,
                    "is invalid: the configuration file must hold it as text in quotes".into(),
                ),
                Some(s) => {
                    let reason = match get(&given, &path) {
                        Some(Value::String(value)) => without_address(message, value),
                        _ => message.to_owned(),
                    };
                    ConfigError::invalid(&s.key, format!("is invalid: {reason}"))
                }
                None => ConfigError::invalid(
                    "configuration",
                    format!("is invalid at `{path}`: {message}"),
                ),
            }
        },
    )?;
    config.cors.origins = AllowedOrigins::parse(&config.cors.allowed_origins)
        .map_err(|e| ConfigError::invalid("cors.allowed_origins", e.to_string()))?;
    config.cors.headers = crate::http::cors::ExtraHeaders::parse(&config.cors.allowed_headers)
        .map_err(|e| ConfigError::invalid("cors.allowed_headers", e.to_string()))?;
    if config.api_url.as_ref() == Some(&config.public_url) {
        config.api_url = None;
    }
    config.validate()?;
    Ok(config)
}

// `url` ends its errors with the address it could not read, which may hold a mirror's password.
fn without_address(message: &str, value: &str) -> String {
    if value.contains("://") {
        message
            .replace(&format!(": {value:?}"), "")
            .replace(value, "the address")
    } else {
        message.to_owned()
    }
}

struct ConfigFile {
    path: PathBuf,
    keys: Vec<(String, Value)>,
}

fn config_file(source: &dyn Source) -> Result<Option<ConfigFile>, ConfigError> {
    let Some(path) = source.var("KAESO_CONFIG").filter(|p| !p.is_empty()) else {
        return Ok(None);
    };
    let path = PathBuf::from(path);
    let text = source.read_file(&path).map_err(|e| ConfigError::File {
        what: "the configuration file (KAESO_CONFIG)".into(),
        path: path.clone(),
        reason: e.to_string(),
    })?;
    let file: Table = toml::from_str(&text).map_err(|e| ConfigError::File {
        what: "the configuration file (KAESO_CONFIG)".into(),
        path: path.clone(),
        reason: e.message().to_owned(),
    })?;
    let mut keys = Vec::new();
    flatten("", &file, &mut keys);
    Ok(Some(ConfigFile { path, keys }))
}

pub fn unknown_variables(source: &dyn Source) -> Vec<String> {
    let all = source.var_names();
    let linked: Vec<&str> = all
        .iter()
        .filter_map(|n| n.strip_suffix("_SERVICE_HOST"))
        .collect();
    let mut names: Vec<String> = all
        .iter()
        .filter(|n| !linked.iter().any(|service| is_service_link(n, service)))
        .filter(|n| n.starts_with("KAESO_") && *n != "KAESO_CONFIG")
        .filter(|n| !n.starts_with(PROVIDER_ENV_PREFIX))
        .filter(|n| {
            !settings().iter().any(|s| {
                s.env == n.as_str() || (s.secret && n.strip_suffix("_FILE") == Some(&s.env))
            })
        })
        .cloned()
        .collect();
    names.sort();
    names
}

// Kubernetes gives every container variables for each Service of its namespace, such as
// `KAESO_GATEWAY_SERVICE_HOST` and `KAESO_GATEWAY_PORT_8080_TCP_ADDR` for a Service `kaeso-gateway`:
// https://kubernetes.io/docs/concepts/services-networking/service/#environment-variables
fn is_service_link(name: &str, service: &str) -> bool {
    let Some(rest) = name.strip_prefix(service) else {
        return false;
    };
    let port = |rest: &str| {
        let mut parts = rest.splitn(3, '_');
        parts.next().is_some_and(|n| n.parse::<u16>().is_ok())
            && matches!(parts.next(), Some("TCP" | "UDP" | "SCTP"))
            && matches!(parts.next(), None | Some("PROTO" | "PORT" | "ADDR"))
    };
    matches!(rest, "_SERVICE_HOST" | "_SERVICE_PORT" | "_PORT")
        || rest.starts_with("_SERVICE_PORT_")
        || rest.strip_prefix("_PORT_").is_some_and(port)
}

fn unknown_file_key(key: String, path: PathBuf) -> ConfigError {
    let mut parts = key.splitn(3, '.');
    let (Some("providers"), Some(id)) = (parts.next(), parts.next()) else {
        return ConfigError::UnknownKey { key, path };
    };
    match kaeso_core::provider::lookup(id) {
        Ok(_) => ConfigError::UnknownKey { key, path },
        Err(e) => ConfigError::Provider {
            origin: format!("`{key}` in {}:", path.display()),
            reason: e.to_string(),
        },
    }
}

fn check_provider_vars(source: &dyn Source) -> Result<(), ConfigError> {
    let mut names: Vec<String> = source
        .var_names()
        .into_iter()
        .filter(|n| n.starts_with(PROVIDER_ENV_PREFIX))
        .filter(|n| source.var(n).is_some_and(|v| !v.is_empty()))
        .collect();
    names.sort();
    for name in names {
        if let Err(e) = parse_provider_env(&name) {
            return Err(ConfigError::Provider {
                origin: name,
                reason: e.to_string(),
            });
        }
    }
    Ok(())
}

fn env_value(source: &dyn Source, s: &Setting) -> Result<Option<String>, ConfigError> {
    let direct = source.var(&s.env).filter(|v| !v.is_empty());
    if !s.secret {
        return Ok(direct);
    }
    let file_var = format!("{}_FILE", s.env);
    let Some(path) = source.var(&file_var).filter(|v| !v.is_empty()) else {
        return Ok(direct);
    };
    if direct.is_some() {
        return Err(ConfigError::Invalid {
            key: s.key.to_string(),
            env: s.env.to_string(),
            reason: format!("and {file_var} are both set; use one of them"),
        });
    }
    let path = PathBuf::from(path);
    let contents = source.read_file(&path).map_err(|e| ConfigError::File {
        what: format!("the secret file of {} ({file_var})", s.env),
        path,
        reason: e.to_string(),
    })?;
    Ok(Some(contents.trim_end_matches(['\n', '\r']).to_owned()))
}

fn typed(s: &Setting, raw: &str) -> Result<Value, ConfigError> {
    let invalid = |reason: &str| ConfigError::Invalid {
        key: s.key.to_string(),
        env: s.env.to_string(),
        reason: reason.to_owned(),
    };
    Ok(match s.kind {
        Kind::Text => Value::String(raw.to_owned()),
        Kind::Bool => match raw.trim() {
            "true" | "1" | "yes" | "on" => Value::Boolean(true),
            "false" | "0" | "no" | "off" => Value::Boolean(false),
            _ => return Err(invalid("must be true or false")),
        },
        Kind::Integer => Value::Integer(
            raw.trim()
                .parse::<u32>()
                .map(i64::from)
                .map_err(|_| invalid("must be a whole number"))?,
        ),
    })
}

fn insert(table: &mut Table, key: &str, value: Value) {
    let mut parts = key.split('.').peekable();
    let mut current = table;
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            current.insert(part.to_owned(), value);
            return;
        }
        let entry = current
            .entry(part.to_owned())
            .or_insert_with(|| Value::Table(Table::new()));
        if !entry.is_table() {
            *entry = Value::Table(Table::new());
        }
        let Value::Table(next) = entry else { return };
        current = next;
    }
}

fn get<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    let mut parts = key.split('.');
    let first = parts.next()?;
    parts.try_fold(table.get(first)?, |v, p| v.as_table()?.get(p))
}

fn flatten(prefix: &str, table: &Table, out: &mut Vec<(String, Value)>) {
    for (k, v) in table {
        let key = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            Value::Table(t) if setting(&key).is_none() => flatten(&key, t, out),
            other => out.push((key, other.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use secrecy::ExposeSecret;

    use super::*;
    use crate::config::{AccountCreation, MailTransport, OrgCreation};

    #[derive(Default)]
    struct Map {
        vars: HashMap<String, String>,
        files: HashMap<PathBuf, String>,
    }

    impl Map {
        fn minimal() -> Map {
            let mut m = Map::default();
            for (k, v) in [
                ("KAESO_PUBLIC_URL", "https://kaeso.example.com"),
                ("KAESO_POSTGRES_URL", "postgres://kaeso@db/kaeso"),
                ("KAESO_CLICKHOUSE_URL", "http://kaeso:pw@clickhouse:8123"),
                ("KAESO_VALKEY_URL", "redis://valkey:6379"),
                ("KAESO_MASTER_KEYS", "k1:AAAA"),
                ("KAESO_MAIL_TRANSPORT", "log"),
            ] {
                m.vars.insert(k.into(), v.into());
            }
            m
        }
        fn set(mut self, k: &str, v: &str) -> Self {
            self.vars.insert(k.into(), v.into());
            self
        }
        fn file(mut self, p: &str, contents: &str) -> Self {
            self.files.insert(p.into(), contents.into());
            self
        }
    }

    impl Source for Map {
        fn var(&self, name: &str) -> Option<String> {
            self.vars.get(name).cloned()
        }
        fn var_names(&self) -> Vec<String> {
            self.vars.keys().cloned().collect()
        }
        fn read_file(&self, path: &Path) -> std::io::Result<String> {
            self.files
                .get(path)
                .cloned()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not found"))
        }
    }

    #[test]
    fn defaults_fill_everything_optional() {
        let c = load(&Map::minimal()).unwrap();
        assert_eq!(c.listen.to_string(), "0.0.0.0:8080");
        assert_eq!(c.metrics_listen.to_string(), "127.0.0.1:9100");
        assert_eq!(c.postgres.pool_size, 20);
        assert_eq!(c.upstream.connect_timeout.as_secs(), 10);
        assert_eq!(c.upstream.request_timeout.as_secs(), 600);
        assert_eq!(c.upstream.first_byte_timeout.as_secs(), 60);
        assert_eq!(c.upstream.stream_idle_timeout.as_secs(), 300);
        assert_eq!(c.streams.keepalive_interval.as_secs(), 15);
        assert_eq!(c.continuity.reasoning_ttl.as_secs(), 3600);
        assert_eq!(c.server.header_read_timeout.as_secs(), 30);
        assert_eq!(c.server.idle_timeout.as_secs(), 620);
        assert_eq!(c.key_failures.per_address, 100);
        assert_eq!(c.key_failures.window.as_secs(), 60);
        assert_eq!(c.body_limits.model_api.0, 32 << 20);
        assert_eq!(c.body_limits.images.0, 64 << 20);
        assert_eq!(c.body_limits.audio.0, 26 << 20);
        assert_eq!(c.body_limits.decisions.0, 64 << 20);
        assert_eq!(c.body_limits.in_flight.0, 512 << 20);
        assert_eq!(c.body_limits.platform_api.0, 1 << 20);
        assert_eq!(c.body_limits.provider_response.0, 128 << 20);
        assert_eq!(c.logs.buffer_size.0, 256 << 20);
        assert_eq!(c.logs.flush_rows, 5000);
        assert_eq!(c.kpmr.interval, crate::config::KpmrInterval::Auto);
        assert!(c.kpmr.public_keys.is_empty());
        assert_eq!(c.instance.org_creation, OrgCreation::InstanceAdmins);
        assert_eq!(c.instance.account_creation, AccountCreation::InvitationOnly);
        assert_eq!(c.instance.metadata_retention_days, 90);
        assert_eq!(c.instance.content_retention_days, 30);
        assert!(c.instance.org_deletion);
        assert_eq!(c.instance.org_deletion_grace_days, 7);
        assert_eq!(c.mail.transport, MailTransport::Log);
        assert_eq!(
            c.providers.get("anthropic").unwrap().base_url.as_str(),
            "https://api.anthropic.com/"
        );
        let mut known: Vec<&str> = kaeso_core::provider::PROVIDERS
            .iter()
            .map(|p| p.id)
            .collect();
        known.sort_unstable();
        assert_eq!(
            c.providers
                .iter()
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>(),
            known
        );
        for p in kaeso_core::provider::PROVIDERS {
            assert_eq!(
                c.providers
                    .get(p.id)
                    .unwrap()
                    .base_url
                    .as_str()
                    .trim_end_matches('/'),
                p.default_base_url,
                "default base URL of {}",
                p.id
            );
        }
        assert!(!c.is_local_development());
    }

    #[test]
    fn legal_links_are_unset_until_set_and_must_be_https() {
        let c = load(&Map::minimal()).unwrap();
        assert_eq!((c.legal.imprint_url(), c.legal.privacy_url()), (None, None));
        let c = load(
            &Map::minimal()
                .set("KAESO_LEGAL_IMPRINT_URL", "https://example.com/imprint")
                .set("KAESO_LEGAL_PRIVACY_URL", " "),
        )
        .unwrap();
        assert_eq!(
            (c.legal.imprint_url(), c.legal.privacy_url()),
            (Some("https://example.com/imprint"), None)
        );
        for value in [
            "http://example.com/privacy",
            "/privacy",
            "javascript:alert(1)",
        ] {
            let err = load(&Map::minimal().set("KAESO_LEGAL_PRIVACY_URL", value))
                .unwrap_err()
                .to_string();
            assert!(err.contains("legal.privacy_url"), "{value}: {err}");
            assert!(err.contains("must be an https URL"), "{value}: {err}");
        }
    }

    #[test]
    fn missing_required_settings_are_named() {
        let mut m = Map::minimal();
        m.vars.remove("KAESO_VALKEY_URL");
        let err = load(&m).unwrap_err().to_string();
        assert!(
            err.starts_with("KAESO_VALKEY_URL (valkey.url) is required"),
            "{err}"
        );
    }

    #[test]
    fn environment_wins_over_the_file() {
        let m = Map::minimal()
            .set("KAESO_CONFIG", "/etc/kaeso.toml")
            .set("KAESO_POSTGRES_POOL_SIZE", "7")
            .file(
                "/etc/kaeso.toml",
                "listen = \"127.0.0.1:9000\"\n[postgres]\npool_size = 3\n[providers.openai]\nbase_url = \"http://mock:1\"\n",
            );
        let c = load(&m).unwrap();
        assert_eq!(c.listen.port(), 9000);
        assert_eq!(c.postgres.pool_size, 7);
        assert_eq!(
            c.providers.get("openai").unwrap().base_url.as_str(),
            "http://mock:1/"
        );
    }

    #[test]
    fn provider_variables_are_read_from_their_names() {
        let c = load(
            &Map::minimal()
                .set("KAESO_PROVIDERS_OPENAI_BASE_URL", "http://mock:2")
                .set(
                    "KAESO_PROVIDERS_ANTHROPIC_BASE_URL",
                    "https://proxy.example.com/anthropic",
                ),
        )
        .unwrap();
        assert_eq!(
            c.providers.get("openai").unwrap().base_url.as_str(),
            "http://mock:2/"
        );
        assert_eq!(
            c.providers.get("anthropic").unwrap().base_url.as_str(),
            "https://proxy.example.com/anthropic"
        );
        let err = load(&Map::minimal().set("KAESO_PROVIDERS_OPENAI_BASE_URL", "ftp://mock"))
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "KAESO_PROVIDERS_OPENAI_BASE_URL (providers.openai.base_url) must be an http or https URL"
        );
    }

    #[test]
    fn unknown_provider_variables_are_refused_with_the_rule() {
        let docs = "; see https://docs.kaeso.app/self-hosting/configuration#provider-settings";
        let unknown = format!(
            "names the provider `azure-openai`, which Kaeso does not know; the providers are {}",
            kaeso_core::provider::ids()
        );
        for (name, reason) in [
            ("KAESO_PROVIDERS_AZURE_OPENAI_BASE_URL", unknown.as_str()),
            (
                "KAESO_PROVIDERS_AZURE__OPENAI_BASE_URL",
                "names `AZURE__OPENAI`, which is not a provider id: the id in upper case with `_` for `-`, made of lowercase letters and digits, with single hyphens between them",
            ),
            (
                "KAESO_PROVIDERS_BASE_URL",
                "is not a provider setting; provider variables end in `_BASE_URL`",
            ),
            (
                "KAESO_PROVIDERS_OPENAI_URL",
                "is not a provider setting; provider variables end in `_BASE_URL`",
            ),
        ] {
            let err = load(&Map::minimal().set(name, "http://mock:1"))
                .unwrap_err()
                .to_string();
            assert_eq!(err, format!("{name} {reason}{docs}"));
        }
        let unrelated = Map::minimal().set("KAESO_GATEWAY_IMAGE", "kaeso-gateway:dev");
        assert!(load(&unrelated).is_ok());
    }

    #[test]
    fn unknown_provider_tables_in_the_file_are_refused_with_the_rule() {
        let docs = "; see https://docs.kaeso.app/self-hosting/configuration#provider-settings";
        let unknown = format!(
            "`providers.together-ai.base_url` in /k.toml: `together-ai` is not a provider Kaeso knows; the providers are {}",
            kaeso_core::provider::ids()
        );
        for (toml, message) in [
            (
                "[providers.together-ai]\nbase_url = \"https://api.together.example.com\"\n",
                unknown.as_str(),
            ),
            (
                "[providers.azure_openai]\nbase_url = \"https://azure.example.com\"\n",
                "`providers.azure_openai.base_url` in /k.toml: `azure_openai` is not a provider id: lowercase letters and digits, with single hyphens between them",
            ),
        ] {
            let m = Map::minimal()
                .set("KAESO_CONFIG", "/k.toml")
                .file("/k.toml", toml);
            assert_eq!(
                load(&m).unwrap_err().to_string(),
                format!("{message}{docs}")
            );
        }
        let m = Map::minimal()
            .set("KAESO_CONFIG", "/k.toml")
            .file("/k.toml", "[providers.openai]\nurl = \"http://mock:1\"\n");
        assert_eq!(
            load(&m).unwrap_err().to_string(),
            "unknown setting `providers.openai.url` in /k.toml; see https://docs.kaeso.app/self-hosting/configuration for every setting"
        );
    }

    #[test]
    fn a_secret_of_the_wrong_type_is_refused_without_quoting_it() {
        for (toml, setting) in [
            (
                "[smtp]\nuser = \"kaeso\"\npassword = 90210777\n",
                "KAESO_SMTP_PASSWORD (smtp.password)",
            ),
            (
                "[updater]\ntoken = 90210777\n",
                "KAESO_UPDATER_TOKEN (updater.token)",
            ),
            (
                "[otel]\nheaders = [\"authorization=Bearer 90210777\"]\n",
                "KAESO_OTEL_HEADERS (otel.headers)",
            ),
        ] {
            let m = Map::minimal()
                .set("KAESO_CONFIG", "/k.toml")
                .file("/k.toml", toml);
            assert_eq!(
                load(&m).unwrap_err().to_string(),
                format!(
                    "{setting} is invalid: the configuration file must hold it as text in quotes"
                )
            );
        }
    }

    #[test]
    fn an_address_that_cannot_be_read_is_refused_without_quoting_its_password() {
        for name in [
            "KAESO_KPMR_URL",
            "KAESO_EXCHANGE_RATES_URL",
            "KAESO_UPDATES_RELEASES_URL",
            "KAESO_UPDATER_URL",
            "KAESO_OTEL_ENDPOINT",
            "KAESO_PUBLIC_URL",
            "KAESO_API_URL",
            "KAESO_PROVIDERS_OPENAI_BASE_URL",
        ] {
            let address = "https://mirror:pa/ss10777@mirror.example.com/";
            let err = load(&Map::minimal().set(name, address))
                .unwrap_err()
                .to_string();
            assert!(err.starts_with(name), "{err}");
            assert!(err.contains("invalid port number"), "{err}");
            assert!(!err.contains("10777"), "{err}");
        }
    }

    #[test]
    fn variables_that_name_no_setting_are_listed_to_warn_about() {
        let m = Map::minimal()
            .set("KAESO_AUTH_PASSWROD", "false")
            .set("KAESO_MASTER_KEYS_FILE", "/run/secrets/master_keys")
            .set("KAESO_LISTEN_FILE", "/run/listen")
            .set("KAESO_CONFIG", "/etc/kaeso.toml")
            .set(
                "KAESO_PROVIDERS_OPENAI_BASE_URL",
                "https://api.openai.com/v1",
            )
            .set("HOME", "/home/kaeso");
        assert_eq!(
            unknown_variables(&m),
            ["KAESO_AUTH_PASSWROD", "KAESO_LISTEN_FILE"]
        );
    }

    #[test]
    fn unknown_file_keys_are_refused() {
        let m = Map::minimal()
            .set("KAESO_CONFIG", "/k.toml")
            .file("/k.toml", "[postgres]\npool = 3\n");
        let err = load(&m).unwrap_err().to_string();
        assert_eq!(
            err,
            "unknown setting `postgres.pool` in /k.toml; see https://docs.kaeso.app/self-hosting/configuration for every setting"
        );
    }

    #[test]
    fn secrets_come_from_files() {
        let mut m = Map::minimal()
            .set("KAESO_MASTER_KEYS_FILE", "/run/secrets/master_keys")
            .file("/run/secrets/master_keys", "k9:BBBB\n");
        m.vars.remove("KAESO_MASTER_KEYS");
        let c = load(&m).unwrap();
        assert_eq!(c.master_keys.expose_secret(), "k9:BBBB");
        let both = Map::minimal()
            .set("KAESO_MASTER_KEYS_FILE", "/run/secrets/master_keys")
            .file("/run/secrets/master_keys", "k9:BBBB");
        let err = load(&both).unwrap_err().to_string();
        assert!(err.contains("are both set"), "{err}");
        assert!(!err.contains("BBBB"));
    }

    #[test]
    fn invalid_values_name_the_setting_and_never_echo_secrets() {
        let err = load(&Map::minimal().set("KAESO_AUTH_PASSWORD", "maybe")).unwrap_err();
        assert!(
            err.to_string()
                .starts_with("KAESO_AUTH_PASSWORD (auth.password)"),
            "{err}"
        );
        let err =
            load(&Map::minimal().set("KAESO_PUBLIC_URL", "http://kaeso.example.com")).unwrap_err();
        assert!(err.to_string().contains("must be an https URL"), "{err}");
        for url in [
            "https://admin:secret@kaeso.example.com",
            "https://kaeso.example.com/#top",
            "https://kaeso.example.com/console",
        ] {
            let err = load(&Map::minimal().set("KAESO_PUBLIC_URL", url)).unwrap_err();
            assert!(err.to_string().contains("bare origin"), "{url}: {err}");
            assert!(!err.to_string().contains("secret"), "{err}");
        }
        let err = load(&Map::minimal().set("KAESO_BODY_LIMITS_MODEL_API", "0")).unwrap_err();
        assert!(err.to_string().contains("larger than zero"), "{err}");
        let err = load(&Map::minimal().set("KAESO_SMTP_TLS", "sometimes")).unwrap_err();
        assert!(err.to_string().contains("smtp.tls"), "{err}");
        let err =
            load(&Map::minimal().set("KAESO_INSTANCE_CONTENT_RETENTION_DAYS", "120")).unwrap_err();
        assert!(
            err.to_string().contains("content is never kept longer"),
            "{err}"
        );
        let err = load(&Map::minimal().set("KAESO_MAIL_TRANSPORT", "smtp")).unwrap_err();
        assert!(err.to_string().starts_with("KAESO_SMTP_HOST"), "{err}");
    }

    #[test]
    fn smtp_takes_a_user_and_a_password_together_or_neither() {
        let smtp = || {
            Map::minimal()
                .set("KAESO_MAIL_TRANSPORT", "smtp")
                .set("KAESO_SMTP_HOST", "mail.example.com")
        };
        assert!(load(&smtp()).is_ok());
        assert!(
            load(
                &smtp()
                    .set("KAESO_SMTP_USER", "kaeso")
                    .set("KAESO_SMTP_PASSWORD", "pw")
            )
            .is_ok()
        );
        let err = load(&smtp().set("KAESO_SMTP_PASSWORD", "pw"))
            .unwrap_err()
            .to_string();
        assert!(err.starts_with("KAESO_SMTP_USER (smtp.user)"), "{err}");
        for user_alone in [
            smtp().set("KAESO_SMTP_USER", "AKIAEXAMPLE"),
            smtp()
                .set("KAESO_SMTP_USER", "AKIAEXAMPLE")
                .set("KAESO_SMTP_PASSWORD", ""),
            Map::minimal().set("KAESO_SMTP_USER", "AKIAEXAMPLE"),
        ] {
            let err = load(&user_alone).unwrap_err().to_string();
            assert_eq!(
                err,
                "KAESO_SMTP_PASSWORD (smtp.password) is required when smtp.user is set: set KAESO_SMTP_PASSWORD, or `password` under `[smtp]` in the configuration file; for a server without authentication, remove KAESO_SMTP_USER, or `user` under `[smtp]`"
            );
            assert!(!err.contains("AKIAEXAMPLE"), "{err}");
        }
    }

    #[test]
    fn every_unreadable_value_names_its_own_setting() {
        for (env, value, named) in [
            (
                "KAESO_UPSTREAM_REQUEST_TIMEOUT",
                "abc",
                "upstream.request_timeout",
            ),
            (
                "KAESO_STREAMS_KEEPALIVE_INTERVAL",
                "5",
                "streams.keepalive_interval",
            ),
            ("KAESO_KPMR_URL", "not a url", "kpmr.url"),
            ("KAESO_KPMR_INTERVAL", "soon", "kpmr.interval"),
            ("KAESO_KPMR_PUBLIC_KEYS", "mirror:short", "kpmr.public_keys"),
            (
                "KAESO_BODY_LIMITS_MODEL_API",
                "lots",
                "body_limits.model_api",
            ),
            ("KAESO_LISTEN", "nope", "listen"),
            ("KAESO_TRUSTED_PROXIES", "1.2.3", "trusted_proxies"),
            ("KAESO_LOG_FORMAT", "yaml", "log.format"),
            ("KAESO_UPDATES_CHANNEL", "beta", "updates.channel"),
            ("KAESO_OTEL_SAMPLE_RATIO", "1.5", "otel.sample_ratio"),
            ("KAESO_OTEL_SAMPLE_RATIO", "half", "otel.sample_ratio"),
            ("KAESO_OTEL_ENDPOINT", "not a url", "otel.endpoint"),
            (
                "KAESO_UPDATES_INSTALLED_WITH",
                "kubernetes",
                "updates.installed_with",
            ),
            (
                "KAESO_PROVIDERS_OPENAI_BASE_URL",
                "not a url",
                "providers.openai.base_url",
            ),
        ] {
            let err = load(&Map::minimal().set(env, value))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with(&format!("{env} ({named}) is invalid")),
                "{err}"
            );
        }
        let file = Map::minimal().set("KAESO_CONFIG", "/etc/kaeso.toml").file(
            "/etc/kaeso.toml",
            "[upstream]\nrequest_timeout = \"soon\"\n",
        );
        let err = load(&file).unwrap_err().to_string();
        assert!(
            err.starts_with("KAESO_UPSTREAM_REQUEST_TIMEOUT (upstream.request_timeout)"),
            "{err}"
        );
        let err = load(&Map::minimal().set("KAESO_INSTANCE_CONTENT_RETENTION_DAYS", "0"))
            .unwrap_err()
            .to_string();
        assert!(
            err.starts_with("KAESO_INSTANCE_CONTENT_RETENTION_DAYS"),
            "{err}"
        );
        for (env, value) in [
            ("KAESO_OTEL_ENDPOINT", "ftp://collector.example.com"),
            (
                "KAESO_OTEL_ENDPOINT",
                "http://collector.example.com:4318/?x=1",
            ),
            ("KAESO_OTEL_HEADERS", "authorization"),
            ("KAESO_OTEL_HEADERS", "bad name=1"),
            ("KAESO_OTEL_BUFFER_SIZE", "0"),
            ("KAESO_OTEL_FLUSH_INTERVAL", "10ms"),
            ("KAESO_OTEL_SERVICE_NAME", " "),
        ] {
            let err = load(&Map::minimal().set(env, value))
                .unwrap_err()
                .to_string();
            assert!(err.starts_with(env), "{env}={value}: {err}");
        }
        let file = Map::minimal()
            .set("KAESO_CONFIG", "/etc/kaeso.toml")
            .file("/etc/kaeso.toml", "[otel]\nsample_ratio = 0.25\n");
        assert!((load(&file).unwrap().otel.sample_ratio - 0.25).abs() < f64::EPSILON);
        let c = load(&Map::minimal().set("KAESO_OTEL_CONTENT", "on")).unwrap();
        assert!(c.otel.content && c.otel.endpoint.is_none());
    }

    #[test]
    fn keepalives_are_off_at_zero_and_bounded_otherwise() {
        for off in ["0", "0s"] {
            let c = load(&Map::minimal().set("KAESO_STREAMS_KEEPALIVE_INTERVAL", off)).unwrap();
            assert!(c.streams.keepalive_interval.is_zero());
        }
        let c = load(&Map::minimal().set("KAESO_STREAMS_KEEPALIVE_INTERVAL", "300s")).unwrap();
        assert_eq!(c.streams.keepalive_interval.as_secs(), 300);
        for bad in ["500ms", "301s", "1h"] {
            let err = load(&Map::minimal().set("KAESO_STREAMS_KEEPALIVE_INTERVAL", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_STREAMS_KEEPALIVE_INTERVAL (streams.keepalive_interval)"),
                "{err}"
            );
        }
    }

    #[test]
    fn the_label_cache_is_off_at_zero_and_bounded_otherwise() {
        assert_eq!(
            load(&Map::minimal())
                .unwrap()
                .routes
                .classify_cache_ttl
                .as_secs(),
            3600
        );
        let c = load(&Map::minimal().set("KAESO_ROUTES_CLASSIFY_CACHE_TTL", "0s")).unwrap();
        assert!(c.routes.classify_cache_ttl.is_zero());
        for bad in ["30s", "25h"] {
            let err = load(&Map::minimal().set("KAESO_ROUTES_CLASSIFY_CACHE_TTL", bad))
                .unwrap_err()
                .to_string();
            assert!(err.starts_with("KAESO_ROUTES_CLASSIFY_CACHE_TTL"), "{err}");
        }
    }

    #[test]
    fn reasoning_ttl_is_off_at_zero_and_bounded_otherwise() {
        let c = load(&Map::minimal().set("KAESO_CONTINUITY_REASONING_TTL", "0s")).unwrap();
        assert!(c.continuity.reasoning_ttl.is_zero());
        for bad in ["30s", "25h"] {
            let err = load(&Map::minimal().set("KAESO_CONTINUITY_REASONING_TTL", bad))
                .unwrap_err()
                .to_string();
            assert!(err.starts_with("KAESO_CONTINUITY_REASONING_TTL"), "{err}");
        }
    }

    #[test]
    fn upstream_timeouts_and_retention_have_upper_bounds() {
        let c = load(
            &Map::minimal()
                .set("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "24h")
                .set("KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS", "36500"),
        )
        .unwrap();
        assert_eq!(c.upstream.stream_idle_timeout.as_secs(), 86_400);
        assert_eq!(c.instance.max_metadata_retention_days, 36_500);
        for env in [
            "KAESO_UPSTREAM_CONNECT_TIMEOUT",
            "KAESO_UPSTREAM_REQUEST_TIMEOUT",
            "KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT",
            "KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT",
        ] {
            for bad in ["25h", "100000000years"] {
                let err = load(&Map::minimal().set(env, bad)).unwrap_err().to_string();
                assert!(err.starts_with(env), "{err}");
                assert!(err.ends_with("must be at most 24h"), "{err}");
            }
        }
        for env in [
            "KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS",
            "KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS",
        ] {
            let err = load(&Map::minimal().set(env, "36501"))
                .unwrap_err()
                .to_string();
            assert!(err.starts_with(env), "{err}");
            assert!(err.ends_with("must be at most 36500 days"), "{err}");
        }
    }

    #[test]
    fn the_body_read_timeout_is_bounded_and_streams_are_unlimited_by_default() {
        let c = load(&Map::minimal()).unwrap();
        assert_eq!(c.server.body_read_timeout.as_secs(), 30);
        assert!(c.streams.max_duration.is_zero());
        assert_eq!(c.streams.max_bytes.0, 0);
        let c = load(
            &Map::minimal()
                .set("KAESO_STREAMS_MAX_DURATION", "2h")
                .set("KAESO_STREAMS_MAX_BYTES", "64MiB"),
        )
        .unwrap();
        assert_eq!(c.streams.max_duration.as_secs(), 7200);
        assert_eq!(c.streams.max_bytes.0, 64 << 20);
        for bad in ["0s", "601s"] {
            let err = load(&Map::minimal().set("KAESO_SERVER_BODY_READ_TIMEOUT", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_SERVER_BODY_READ_TIMEOUT (server.body_read_timeout)"),
                "{err}"
            );
        }
    }

    #[test]
    fn a_whole_body_has_a_deadline_and_connections_are_capped_by_default() {
        let c = load(&Map::minimal()).unwrap();
        assert_eq!(c.server.body_read_deadline.as_secs(), 60);
        assert_eq!(c.server.max_connections, 4096);
        let c = load(
            &Map::minimal()
                .set("KAESO_SERVER_BODY_READ_DEADLINE", "1h")
                .set("KAESO_SERVER_MAX_CONNECTIONS", "1"),
        )
        .unwrap();
        assert_eq!(c.server.body_read_deadline.as_secs(), 3600);
        assert_eq!(c.server.max_connections, 1);
        for bad in ["0s", "3601s"] {
            let err = load(&Map::minimal().set("KAESO_SERVER_BODY_READ_DEADLINE", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_SERVER_BODY_READ_DEADLINE (server.body_read_deadline)"),
                "{err}"
            );
            assert!(err.ends_with("must be between 1s and 1h"), "{err}");
        }
        let err = load(&Map::minimal().set("KAESO_SERVER_MAX_CONNECTIONS", "0"))
            .unwrap_err()
            .to_string();
        assert!(
            err.starts_with("KAESO_SERVER_MAX_CONNECTIONS (server.max_connections)"),
            "{err}"
        );
    }

    #[test]
    fn the_removed_models_dev_settings_are_unknown_again() {
        let file = Map::minimal()
            .set("KAESO_CONFIG", "/etc/kaeso.toml")
            .file("/etc/kaeso.toml", "[models_dev]\nsync = false\n");
        let err = load(&file).unwrap_err().to_string();
        assert!(err.contains("models_dev.sync"), "{err}");
        let env = Map::minimal().set("KAESO_MODELS_DEV_SYNC", "false");
        assert_eq!(unknown_variables(&env), ["KAESO_MODELS_DEV_SYNC"]);
    }

    #[test]
    fn kubernetes_variables_of_a_service_named_like_kaeso_are_no_unknown_settings() {
        let mut env = Map::minimal();
        for service in ["KAESO", "KAESO_GATEWAY", "KAESO_GATEWAY_METRICS"] {
            for name in [
                "SERVICE_HOST",
                "SERVICE_PORT",
                "SERVICE_PORT_HTTP",
                "PORT",
                "PORT_8080_TCP",
                "PORT_8080_TCP_PROTO",
                "PORT_8080_TCP_PORT",
                "PORT_8080_TCP_ADDR",
            ] {
                env = env.set(&format!("{service}_{name}"), "tcp://192.0.2.10:8080");
            }
        }
        assert!(unknown_variables(&env).is_empty());
        let env = env
            .set("KAESO_CONSOLE_PORT", "3000")
            .set("KAESO_GATEWAY_PORTS", "8080")
            .set("KAESO_GATEWAY_PORT_8080", "8080")
            .set("KAESO_PUBLIC_ULR", "https://kaeso.example.com");
        assert_eq!(
            unknown_variables(&env),
            [
                "KAESO_CONSOLE_PORT",
                "KAESO_GATEWAY_PORTS",
                "KAESO_GATEWAY_PORT_8080",
                "KAESO_PUBLIC_ULR"
            ],
            "a name without its Service, or of another shape, may be a mistake"
        );
    }

    #[test]
    fn the_update_mode_is_automatic_or_manual() {
        use kaeso_update::schedule::Mode;
        assert_eq!(load(&Map::minimal()).unwrap().updates.mode, Mode::Automatic);
        let file = Map::minimal()
            .set("KAESO_CONFIG", "/etc/kaeso.toml")
            .file("/etc/kaeso.toml", "[updates]\nmode = \"manual\"\n");
        assert_eq!(load(&file).unwrap().updates.mode, Mode::Manual);
        let env = Map::minimal().set("KAESO_UPDATES_MODE", "manual");
        assert_eq!(load(&env).unwrap().updates.mode, Mode::Manual);
        assert!(unknown_variables(&env).is_empty());
        let err = load(&Map::minimal().set("KAESO_UPDATES_MODE", "sometimes"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("updates.mode"), "{err}");
    }

    #[test]
    fn kpmr_is_asked_at_its_own_interval_or_a_positive_one() {
        let every = load(&Map::minimal().set("KAESO_KPMR_INTERVAL", "6h")).unwrap();
        assert_eq!(
            every.kpmr.interval,
            crate::config::KpmrInterval::Every(std::time::Duration::from_secs(6 * 3600))
        );
        let shortest = load(&Map::minimal().set("KAESO_KPMR_INTERVAL", "5m")).unwrap();
        assert_eq!(
            shortest.kpmr.interval,
            crate::config::KpmrInterval::Every(std::time::Duration::from_secs(300))
        );
        for (short, shown) in [("0", "0s"), ("0s", "0s"), ("1m", "1m"), ("299s", "4m 59s")] {
            let err = load(&Map::minimal().set("KAESO_KPMR_INTERVAL", short))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!(
                    "KAESO_KPMR_INTERVAL (kpmr.interval) is {shown}, and it must be `auto` or at least 5m: set KAESO_KPMR_INTERVAL=5m or longer, or `interval = \"5m\"` under `[kpmr]` in the configuration file, or remove it for `auto`"
                ),
                "{short}"
            );
        }
    }

    #[test]
    fn mcp_servers_are_asked_for_their_tools_at_most_once_a_minute() {
        for shortest in ["1m", "60s"] {
            let c = load(&Map::minimal().set("KAESO_MCP_SERVERS_SYNC_INTERVAL", shortest)).unwrap();
            assert_eq!(c.mcp_servers.sync_interval.as_secs(), 60);
        }
        for (short, shown) in [("0s", "0s"), ("1s", "1s"), ("59s", "59s")] {
            let err = load(&Map::minimal().set("KAESO_MCP_SERVERS_SYNC_INTERVAL", short))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!(
                    "KAESO_MCP_SERVERS_SYNC_INTERVAL (mcp_servers.sync_interval) is {shown}, and it must be at least 1m: set KAESO_MCP_SERVERS_SYNC_INTERVAL=1m or longer, or `sync_interval = \"1m\"` under `[mcp_servers]` in the configuration file, or remove it for the default"
                ),
                "{short}"
            );
        }
    }

    // The updater's compose runner checks an install's gateway with these rules before it
    // switches, so they must refuse exactly what the gateway refuses, in its words.
    #[test]
    fn the_updater_refuses_what_the_gateway_refuses_in_its_words() {
        use kaeso_update::settings as refused;
        for s in refused::CHECKED {
            assert_eq!(setting(s.key).map(|r| &*r.env), Some(s.env), "{}", s.key);
        }
        let file = |toml: &str| {
            Map::minimal()
                .set("KAESO_CONFIG", "/etc/kaeso.toml")
                .file("/etc/kaeso.toml", toml)
        };
        let cases = [
            (
                Map::minimal().set("KAESO_KPMR_INTERVAL", "4m"),
                vec![("kpmr.interval", "4m")],
            ),
            (
                file("[kpmr]\ninterval = \"1m\"\n"),
                vec![("kpmr.interval", "1m")],
            ),
            (
                Map::minimal().set("KAESO_KPMR_INTERVAL", "5m"),
                vec![("kpmr.interval", "5m")],
            ),
            (
                Map::minimal().set("KAESO_KPMR_INTERVAL", "auto"),
                vec![("kpmr.interval", "auto")],
            ),
            (
                file("[mcp_servers]\nsync_interval = \"30s\"\n"),
                vec![("mcp_servers.sync_interval", "30s")],
            ),
            (
                Map::minimal().set("KAESO_MCP_SERVERS_SYNC_INTERVAL", "1m"),
                vec![("mcp_servers.sync_interval", "1m")],
            ),
            (
                file("[smtp]\nuser = \"kaeso\"\n"),
                vec![("smtp.user", "kaeso")],
            ),
            (
                Map::minimal()
                    .set("KAESO_SMTP_USER", "kaeso")
                    .set("KAESO_SMTP_PASSWORD", "pw"),
                vec![("smtp.user", "kaeso"), ("smtp.password", "pw")],
            ),
        ];
        for (source, values) in cases {
            let gateway = load(&source).err().map(|e| e.to_string());
            let updater = refused::refused(|s| {
                values
                    .iter()
                    .find(|(key, _)| *key == s.key)
                    .map(|(_, v)| (*v).to_owned())
            });
            assert_eq!(gateway, updater.first().cloned(), "{values:?}");
        }
    }

    #[test]
    fn the_usage_spool_is_an_absolute_folder_or_off() {
        let spool = |value: Option<&str>| {
            let source = match value {
                Some(v) => Map::minimal().set("KAESO_USAGE_SPOOL_DIR", v),
                None => Map::minimal(),
            };
            load(&source).map(|c| c.usage.spool())
        };
        assert_eq!(
            spool(None).unwrap(),
            Some(PathBuf::from("/var/lib/kaeso/spool"))
        );
        assert_eq!(
            spool(Some("/data/spool")).unwrap(),
            Some(PathBuf::from("/data/spool"))
        );
        assert_eq!(spool(Some("off")).unwrap(), None);
        let err = spool(Some("spool")).unwrap_err().to_string();
        assert!(
            err.starts_with("KAESO_USAGE_SPOOL_DIR (usage.spool_dir)"),
            "{err}"
        );
    }

    #[test]
    fn an_empty_kaeso_config_counts_as_unset() {
        let c = load(&Map::minimal().set("KAESO_CONFIG", "")).unwrap();
        assert_eq!(c.kpmr.interval, crate::config::KpmrInterval::Auto);
    }

    #[test]
    fn kpmr_is_fetched_over_https_or_from_localhost() {
        for ok in [
            "https://models.example.com/api.json",
            "http://127.0.0.1:9/api.json",
            "http://localhost/api.json",
        ] {
            let c = load(&Map::minimal().set("KAESO_KPMR_URL", ok)).unwrap();
            assert_eq!(c.kpmr.url.as_str(), ok);
        }
        for bad in [
            "http://models.example.com/api.json",
            "ftp://models.example.com/api.json",
        ] {
            let err = load(&Map::minimal().set("KAESO_KPMR_URL", bad))
                .unwrap_err()
                .to_string();
            assert!(err.starts_with("KAESO_KPMR_URL (kpmr.url)"), "{err}");
        }
    }

    #[test]
    fn the_clickhouse_read_timeout_is_two_minutes_and_bounded() {
        let c = load(&Map::minimal()).unwrap();
        assert_eq!(c.clickhouse.read_timeout.as_secs(), 120);
        for (ok, secs) in [("1s", 1), ("10m", 600), ("1h", 3600)] {
            let c = load(&Map::minimal().set("KAESO_CLICKHOUSE_READ_TIMEOUT", ok)).unwrap();
            assert_eq!(c.clickhouse.read_timeout.as_secs(), secs);
        }
        for bad in ["0s", "500ms", "3601s"] {
            let err = load(&Map::minimal().set("KAESO_CLICKHOUSE_READ_TIMEOUT", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_CLICKHOUSE_READ_TIMEOUT (clickhouse.read_timeout)"),
                "{err}"
            );
        }
    }

    #[test]
    fn postgres_connections_carry_keepalive_and_a_user_timeout_only_when_turned_on() {
        let c = load(&Map::minimal()).unwrap();
        assert_eq!(
            c.postgres.tcp(),
            kaeso_store::pg::Tcp::default(),
            "a direct connection by default"
        );
        let on = load(
            &Map::minimal()
                .set("KAESO_POSTGRES_TCP_KEEPALIVE", "10s")
                .set("KAESO_POSTGRES_TCP_USER_TIMEOUT", "30s"),
        )
        .unwrap();
        assert_eq!(
            on.postgres.tcp(),
            kaeso_store::pg::Tcp {
                keepalive: Some(Duration::from_secs(10)),
                user_timeout: Some(Duration::from_secs(30)),
            }
        );
        let zero = load(&Map::minimal().set("KAESO_POSTGRES_TCP_USER_TIMEOUT", "0s")).unwrap();
        assert_eq!(zero.postgres.tcp(), kaeso_store::pg::Tcp::default());
        for (env, key) in [
            ("KAESO_POSTGRES_TCP_KEEPALIVE", "postgres.tcp_keepalive"),
            (
                "KAESO_POSTGRES_TCP_USER_TIMEOUT",
                "postgres.tcp_user_timeout",
            ),
        ] {
            let c = load(&Map::minimal().set(env, "1h")).unwrap();
            assert!(c.postgres.tcp() != kaeso_store::pg::Tcp::default(), "{env}");
            for bad in ["500ms", "3601s"] {
                let err = load(&Map::minimal().set(env, bad)).unwrap_err().to_string();
                assert!(err.starts_with(&format!("{env} ({key})")), "{err}");
            }
        }
    }

    #[test]
    fn the_header_read_timeout_is_bounded() {
        for (ok, secs) in [("1s", 1), ("90s", 90), ("10m", 600)] {
            let c = load(&Map::minimal().set("KAESO_SERVER_HEADER_READ_TIMEOUT", ok)).unwrap();
            assert_eq!(c.server.header_read_timeout.as_secs(), secs);
        }
        for bad in ["0s", "500ms", "601s", "1h"] {
            let err = load(&Map::minimal().set("KAESO_SERVER_HEADER_READ_TIMEOUT", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_SERVER_HEADER_READ_TIMEOUT (server.header_read_timeout)"),
                "{err}"
            );
        }
    }

    #[test]
    fn idle_connections_end_after_the_header_timeout_someone_chose_unless_they_set_their_own() {
        let idle = |m: Map| load(&m).unwrap().server.idle_timeout.as_secs();
        let header = "KAESO_SERVER_HEADER_READ_TIMEOUT";
        let own = "KAESO_SERVER_IDLE_TIMEOUT";
        let file = |text: &str| {
            Map::minimal()
                .set("KAESO_CONFIG", "/kaeso.toml")
                .file("/kaeso.toml", text)
        };
        assert_eq!(idle(Map::minimal()), 620);
        assert_eq!(idle(Map::minimal().set(header, "10s")), 10);
        assert_eq!(idle(file("[server]\nheader_read_timeout = \"10s\"")), 10);
        assert_eq!(idle(Map::minimal().set(own, "90s")), 90);
        assert_eq!(idle(Map::minimal().set(header, "10s").set(own, "90s")), 90);
        assert_eq!(
            idle(file("[server]\nidle_timeout = \"90s\"").set(header, "10s")),
            90,
            "set in the file, the other one as a variable"
        );
    }

    #[test]
    fn the_idle_timeout_is_bounded() {
        for (ok, secs) in [("1s", 1), ("3620s", 3620), ("24h", 86_400)] {
            let c = load(&Map::minimal().set("KAESO_SERVER_IDLE_TIMEOUT", ok)).unwrap();
            assert_eq!(c.server.idle_timeout.as_secs(), secs);
        }
        for bad in ["0s", "500ms", "86401s"] {
            let err = load(&Map::minimal().set("KAESO_SERVER_IDLE_TIMEOUT", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_SERVER_IDLE_TIMEOUT (server.idle_timeout)"),
                "{err}"
            );
        }
    }

    #[test]
    fn the_key_failure_throttle_is_bounded() {
        let c = load(
            &Map::minimal()
                .set("KAESO_KEY_FAILURES_PER_ADDRESS", "0")
                .set("KAESO_KEY_FAILURES_WINDOW", "1h"),
        )
        .unwrap();
        assert_eq!(c.key_failures.per_address, 0);
        assert_eq!(c.key_failures.window.as_secs(), 3600);
        for bad in ["0s", "500ms", "61m"] {
            let err = load(&Map::minimal().set("KAESO_KEY_FAILURES_WINDOW", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_KEY_FAILURES_WINDOW (key_failures.window)"),
                "{err}"
            );
        }
    }

    #[test]
    fn account_and_org_creation_seed_without_allowed_domains() {
        let c = load(
            &Map::minimal()
                .set("KAESO_INSTANCE_ACCOUNT_CREATION", "everyone")
                .set("KAESO_INSTANCE_ORG_CREATION", "everyone"),
        )
        .unwrap();
        assert_eq!(c.instance.account_creation, AccountCreation::Everyone);
        assert_eq!(c.instance.org_creation, OrgCreation::Everyone);
        for (var, key) in [
            (
                "KAESO_INSTANCE_ACCOUNT_CREATION",
                "instance.account_creation",
            ),
            ("KAESO_INSTANCE_ORG_CREATION", "instance.org_creation"),
        ] {
            let err = load(&Map::minimal().set(var, "allowed_domains"))
                .unwrap_err()
                .to_string();
            assert!(
                err.contains(key) && err.contains("instance settings"),
                "{err}"
            );
        }
        assert!(load(&Map::minimal().set("KAESO_INSTANCE_ACCOUNT_CREATION", "anyone")).is_err());
    }

    #[test]
    fn cors_origins_are_off_by_default_and_checked_at_startup() {
        let c = load(&Map::minimal()).unwrap();
        assert!(c.cors.origins.is_empty());
        let c = load(&Map::minimal().set("KAESO_CORS_ALLOWED_ORIGINS", "")).unwrap();
        assert!(c.cors.origins.is_empty());
        let c = load(&Map::minimal().set(
            "KAESO_CORS_ALLOWED_ORIGINS",
            "https://App.example.com/, http://localhost:5173",
        ))
        .unwrap();
        assert_eq!(
            c.cors.origins.iter().collect::<Vec<_>>(),
            ["http://localhost:5173", "https://app.example.com"]
        );
        let file = Map::minimal().set("KAESO_CONFIG", "/etc/kaeso.toml").file(
            "/etc/kaeso.toml",
            "[cors]\nallowed_origins = \"https://app.example.com\"\n",
        );
        assert!(
            load(&file)
                .unwrap()
                .cors
                .origins
                .allows("https://app.example.com")
        );
        for (bad, reason) in [
            ("*", "must not be `*`"),
            ("https://app.example.com,*", "must not be `*`"),
            ("https://app.example.com/chat", "has a path, query or user"),
            ("app.example.com", "is not an http or https origin"),
        ] {
            let err = load(&Map::minimal().set("KAESO_CORS_ALLOWED_ORIGINS", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_CORS_ALLOWED_ORIGINS (cors.allowed_origins) ")
                    && err.contains(reason),
                "{err}"
            );
        }
    }

    #[test]
    fn extra_cors_headers_are_lowercased_and_checked_at_startup() {
        let c =
            load(&Map::minimal().set("KAESO_CORS_ALLOWED_HEADERS", "X-Plan, x-user-id")).unwrap();
        assert!(c.cors.headers.contains("x-plan") && c.cors.headers.contains("x-user-id"));
        for (bad, reason) in [
            ("*", "must not be `*`"),
            ("x-plan, x plan", "`x plan`, which is not a header name"),
            ("Cookie", "`cookie`, which a browser app must never set"),
            (
                "x-forwarded-for",
                "`x-forwarded-for`, which a browser app must never set",
            ),
            (
                "forwarded",
                "`forwarded`, which a browser app must never set",
            ),
        ] {
            let err = load(&Map::minimal().set("KAESO_CORS_ALLOWED_HEADERS", bad))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_CORS_ALLOWED_HEADERS (cors.allowed_headers) ")
                    && err.contains(reason),
                "{err}"
            );
        }
    }

    #[test]
    fn the_model_api_has_the_installs_address_unless_it_gets_its_own() {
        let own = load(&Map::minimal().set("KAESO_API_URL", "https://LLM.example.com/")).unwrap();
        assert_eq!(own.api_origin(), "https://llm.example.com");
        assert_eq!(own.public_origin(), "https://kaeso.example.com");
        assert!(own.public_url_serves_api);
        let off = load(
            &Map::minimal()
                .set("KAESO_API_URL", "https://llm.example.com")
                .set("KAESO_PUBLIC_URL_SERVES_API", "false"),
        )
        .unwrap();
        assert!(!off.public_url_serves_api);
        let local = Map::minimal()
            .set("KAESO_PUBLIC_URL", "http://localhost:8080")
            .set("KAESO_API_URL", "http://api.localhost:8080");
        assert_eq!(
            load(&local).unwrap().api_origin(),
            "http://api.localhost:8080"
        );
        for same in [
            "",
            "https://kaeso.example.com",
            "https://Kaeso.example.com:443/",
        ] {
            let c = load(&Map::minimal().set("KAESO_API_URL", same)).unwrap();
            assert!(c.api_url.is_none(), "{same}");
            assert_eq!(c.api_origin(), "https://kaeso.example.com");
        }
        let file = Map::minimal()
            .set("KAESO_CONFIG", "/etc/kaeso/kaeso.toml")
            .file("/etc/kaeso/kaeso.toml", "api_url = \"\"");
        assert!(load(&file).unwrap().api_url.is_none());
    }

    #[test]
    fn an_api_address_that_is_no_origin_of_its_own_is_refused() {
        for (url, reason) in [
            ("http://llm.example.com", "must be an https URL"),
            ("ftp://llm.example.com", "must be an https URL"),
            (
                "https://llm.example.com/v1",
                "must be the bare origin of the model API",
            ),
            ("https://llm.example.com/?a=1", "bare origin"),
            ("https://llm.example.com/#top", "bare origin"),
            ("https://ada:secret@llm.example.com", "bare origin"),
            ("https://kaeso.example.com:8443", "another hostname"),
            ("https://kaeso.example.com.", "another hostname"),
            ("llm.example.com", "is invalid"),
        ] {
            let err = load(&Map::minimal().set("KAESO_API_URL", url))
                .unwrap_err()
                .to_string();
            assert!(
                err.starts_with("KAESO_API_URL (api_url) ") && err.contains(reason),
                "{url}: {err}"
            );
            assert!(!err.contains("secret"), "{err}");
        }
        for map in [
            Map::minimal(),
            Map::minimal().set("KAESO_API_URL", "https://kaeso.example.com"),
        ] {
            let err = load(&map.set("KAESO_PUBLIC_URL_SERVES_API", "off")).unwrap_err();
            assert_eq!(
                err.to_string(),
                "KAESO_PUBLIC_URL_SERVES_API (public_url_serves_api) is off, so the model API needs an address of its own: set KAESO_API_URL (api_url)"
            );
        }
    }

    #[test]
    fn localhost_is_development() {
        let c = load(&Map::minimal().set("KAESO_PUBLIC_URL", "http://localhost:8080")).unwrap();
        assert!(c.is_local_development());
        assert_eq!(c.public_origin(), "http://localhost:8080");
    }
}

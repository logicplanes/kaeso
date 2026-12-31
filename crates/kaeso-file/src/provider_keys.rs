use std::io::ErrorKind;
use std::path::PathBuf;

use kaeso_core::azure::{self, ServicePrincipal};
use kaeso_core::google::{KeyProblem, ServiceAccountKey};
use kaeso_core::id::CredentialId;
use kaeso_core::provider::{AccountScope, AuthMethod, EndpointProblem};
use kaeso_core::providers::ProviderRef;
use secrecy::{ExposeSecret, SecretString};

use crate::problem::Notes;
use crate::providers::Providers;
use crate::reader::{Table, Text, kind, listed, not_one_of, shown};
use crate::{ProviderKey, SecretFrom, Secrets, id};

const AMAZON_BEDROCK: &str = "amazon-bedrock";

const HOW: &str = "`{ env = \"…\" }` names a variable that holds it, `{ file = \"…\" }` a file.";

const MIN_SECRET: usize = 12;
const MAX_SECRET: usize = 4096;

// A Google service account's file is the longest secret a key takes.
const MAX_SECRET_BYTES: usize = kaeso_core::google::MAX_KEY_LEN;

/// The methods a file can name: an account someone signed in to can't stand in one.
const METHODS: [AuthMethod; 5] = [
    AuthMethod::ApiKey,
    AuthMethod::GoogleServiceAccount,
    AuthMethod::AwsAccessKey,
    AuthMethod::AwsRole,
    AuthMethod::AzureServicePrincipal,
];

pub(crate) struct Read {
    pub(crate) keys: Vec<ProviderKey>,
    /// The providers some key is for, also where that key has a mistake.
    pub(crate) keyed: Vec<String>,
}

/// Reads the provider keys, and their secrets when `secrets` is there to read them.
pub(crate) fn read(
    gateway: &mut Table<'_, '_>,
    providers: &Providers<'_>,
    secrets: Option<&dyn Secrets>,
    notes: &mut Notes,
) -> Read {
    let mut keys = Vec::new();
    let mut keyed = Vec::new();
    for mut entry in gateway.entries("provider_keys", "a provider key", notes) {
        let provider = entry
            .table
            .needed("provider", "name the provider it is for.", notes)
            .and_then(|name| {
                let provider = providers.named(&name, notes)?;
                if provider.auth().is_none() {
                    notes.error(
                        &name.at,
                        format!(
                            "The custom provider `{}` takes no key; Kaeso calls it without one.",
                            provider.id()
                        ),
                    );
                }
                Some(provider)
            });
        keyed.extend(provider.as_ref().map(|p| p.id().to_owned()));
        keys.extend(provider_key(
            &entry.name,
            &mut entry.table,
            provider,
            secrets,
            notes,
        ));
        entry.table.finish(notes);
    }
    Read { keys, keyed }
}

fn provider_key(
    name: &Text<'_>,
    table: &mut Table<'_, '_>,
    provider: Option<ProviderRef>,
    secrets: Option<&dyn Secrets>,
    notes: &mut Notes,
) -> Option<ProviderKey> {
    let method = method(table, notes);
    let from = secret_from(table, method, notes);
    let location = table.text("location", notes);
    let account_id = table.text("account_id", notes);
    let gateway_id = table.text("gateway_id", notes);
    let endpoint = table.text("endpoint", notes);
    let priority = table.number("priority", 1..=100, notes);
    let weight = table.number("weight", 1..=100, notes);
    let secret = match (&from, secrets, method) {
        (Some((from, text)), Some(secrets), Some(method)) => {
            secret(from, text, method, secrets, notes)
        }
        (None, Some(_), Some(AuthMethod::AwsRole)) => Some(SecretString::from("{}")),
        _ => None,
    };
    let provider = provider?;
    let method = method?;
    let location = place(table, &provider, method, location.as_ref(), notes);
    let account_id = account(table, &provider, method, account_id.as_ref(), notes);
    let gateway_id = gateway(&provider, method, gateway_id.as_ref(), notes);
    let endpoint = resource(table, &provider, method, endpoint.as_ref(), notes);
    Some(ProviderKey {
        id: CredentialId::from_uuid(id::of("provider_key", name.value)),
        name: name.value.to_owned(),
        provider: provider.id().to_owned(),
        auth_method: method,
        secret: secret?,
        from: from.map(|(from, _)| from),
        location,
        account_id,
        gateway_id,
        endpoint,
        priority: priority.unwrap_or(1),
        weight: weight.unwrap_or(1),
    })
}

fn method(table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<AuthMethod> {
    if table.get("auth_method").is_none() {
        return Some(AuthMethod::ApiKey);
    }
    let given = table.text("auth_method", notes)?;
    let found = METHODS.into_iter().find(|m| m.as_str() == given.value);
    if found.is_none() {
        let words: Vec<&str> = METHODS.iter().map(|m| m.as_str()).collect();
        not_one_of("auth_method", &given, &words, notes);
    }
    found
}

/// Where the secret is, and where the file says so.
fn secret_from<'t>(
    table: &mut Table<'t, '_>,
    method: Option<AuthMethod>,
    notes: &mut Notes,
) -> Option<(SecretFrom, Text<'t>)> {
    let named_key = table.fields().contains_key("key");
    table.refuse(
        "key",
        &format!("Say in `secret` where the key is: {HOW}"),
        notes,
    );
    let Some(value) = table.get("secret") else {
        if method != Some(AuthMethod::AwsRole) && !named_key {
            table.missing("secret", HOW, notes);
        }
        return None;
    };
    if !value.get_ref().is_table() {
        let message = match value.get_ref().as_str() {
            Some(_) => format!("A key never stands in this file; {HOW}"),
            None => format!("`secret` can't be {}; {HOW}", kind(value.get_ref())),
        };
        notes.error(&value.span(), message);
        return None;
    }
    let mut from = Table::of(value, "a secret", notes)?;
    let at = from.at.clone();
    let env = from.text("env", notes);
    let file = from.text("file", notes);
    let given = from.fields().len();
    from.finish(notes);
    match (env, file) {
        (Some(_), Some(_)) => {
            notes.error(&at, "Give `env` or `file`, not both.");
            None
        }
        (Some(env), None) if !is_variable(env.value) => {
            notes.error(
                &env.at,
                "`env` takes the name of a variable, such as `OPENAI_API_KEY`, never the key itself.",
            );
            None
        }
        (Some(env), None) => Some((SecretFrom::Env(env.value.to_owned()), env)),
        (None, Some(file)) if file.value.trim().is_empty() => {
            notes.error(
                &file.at,
                "`file` takes the path of a file, such as `/run/secrets/openai`.",
            );
            None
        }
        (None, Some(file)) => Some((SecretFrom::File(PathBuf::from(file.value)), file)),
        (None, None) => {
            if given == 0 {
                notes.error(&at, format!("Say where the secret is: {HOW}"));
            }
            None
        }
    }
}

fn is_variable(name: &str) -> bool {
    !name.starts_with(|c: char| c.is_ascii_digit())
        && !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// Someone may have put the key where its variable or its path belongs, so an error only repeats
// what can't be one.
fn variable(name: &str) -> String {
    let conventional = name.contains('_')
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    if conventional && kaeso_core::secret::redact_tokens(name) == name {
        format!("The variable `{name}`")
    } else {
        "The variable named here".to_owned()
    }
}

fn path(text: &str) -> String {
    let rooted = ["/", "./", "../", "~/"].iter().any(|p| text.starts_with(p))
        || text.get(1..3) == Some(":\\");
    let plain = rooted
        && !text.chars().any(kaeso_core::text::hidden)
        && kaeso_core::secret::redact_tokens(text) == text;
    if plain {
        format!("`{text}`")
    } else {
        "the file named here".to_owned()
    }
}

fn secret(
    from: &SecretFrom,
    text: &Text<'_>,
    method: AuthMethod,
    secrets: &dyn Secrets,
    notes: &mut Notes,
) -> Option<SecretString> {
    let read = match from {
        SecretFrom::Env(name) => match secrets.var(name) {
            Some(value) => value,
            None => {
                notes.error(&text.at, format!("{} isn't set.", variable(name)));
                return None;
            }
        },
        SecretFrom::File(file) => match secrets.read_file(file) {
            Ok(value) => value,
            Err(e) => {
                let named = path(text.value);
                let message = match e.kind() {
                    ErrorKind::NotFound => format!("Kaeso finds no secret at {named}."),
                    ErrorKind::PermissionDenied => format!(
                        "Kaeso may not read {named}; let the user it runs as read the file."
                    ),
                    other => format!("Kaeso can't read {named}: {other}."),
                };
                notes.error(&text.at, message);
                return None;
            }
        },
    };
    let read = SecretString::from(read);
    let value = read.expose_secret().trim();
    let problem = if value.is_empty() {
        Some(match from {
            SecretFrom::Env(name) => format!("{} is empty.", variable(name)),
            SecretFrom::File(_) => format!("There is nothing in {}.", path(text.value)),
        })
    } else if value.len() > MAX_SECRET_BYTES {
        Some("The secret is longer than 16 KiB, which no provider's key is.".to_owned())
    } else {
        refused(value, method)
    };
    match problem {
        Some(message) => {
            notes.error(&text.at, message);
            None
        }
        None => Some(SecretString::from(value)),
    }
}

// What the console refuses of a new key's secret; none of it repeats the secret.
fn refused(value: &str, method: AuthMethod) -> Option<String> {
    match method {
        AuthMethod::GoogleServiceAccount => service_account(value),
        AuthMethod::AzureServicePrincipal => {
            ServicePrincipal::parse(value).err().map(|p| match p {
                azure::Problem::NotJson => {
                    "The service principal must be a JSON object.".to_owned()
                }
                azure::Problem::Missing(field) => {
                    format!("The service principal has no `{field}`.")
                }
                azure::Problem::Malformed(field) => {
                    format!("The service principal's `{field}` isn't valid.")
                }
            })
        }
        AuthMethod::AwsAccessKey => aws(
            value,
            &["access_key_id", "secret_access_key", "session_token"],
            &["access_key_id", "secret_access_key"],
        ),
        AuthMethod::AwsRole => aws(value, &["role_arn", "external_id"], &[]),
        AuthMethod::ApiKey | AuthMethod::ChatGpt | AuthMethod::Grok => {
            if !(MIN_SECRET..=MAX_SECRET).contains(&value.chars().count()) {
                Some("The secret must be 12 to 4096 characters.".to_owned())
            } else if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
                Some("The secret must not contain spaces or control characters.".to_owned())
            } else {
                None
            }
        }
    }
}

fn service_account(value: &str) -> Option<String> {
    let key = match ServiceAccountKey::parse(value) {
        Ok(key) => key,
        Err(problem) => {
            return Some(match problem {
                KeyProblem::NotJson => {
                    "The secret must be the service account's whole JSON key file.".to_owned()
                }
                KeyProblem::TooLong => "The JSON key is longer than 16 KiB.".to_owned(),
                KeyProblem::NotServiceAccount => {
                    "The JSON key isn't a service account key; its `type` must be `service_account`."
                        .to_owned()
                }
                KeyProblem::Missing(field) => {
                    format!("The JSON key has no `{field}`; download a new key from Google Cloud.")
                }
                KeyProblem::Malformed(field) => format!(
                    "The JSON key's `{field}` isn't valid; download a new key from Google Cloud."
                ),
                KeyProblem::TokenUri => {
                    "The JSON key's `token_uri` must be `https://oauth2.googleapis.com/token`."
                        .to_owned()
                }
                KeyProblem::Universe => {
                    "The JSON key belongs to another Google Cloud universe, which Kaeso can't call."
                        .to_owned()
                }
            });
        }
    };
    kaeso_crypto::RsaSigner::from_pkcs8_pem(key.private_key_pem())
        .is_err()
        .then(|| {
            "The JSON key's `private_key` isn't an RSA key; download a new key from Google Cloud."
                .to_owned()
        })
}

// A field left unread could be a role to assume, without which the key would sign in as the
// gateway itself.
fn aws(value: &str, takes: &[&str], needed: &[&str]) -> Option<String> {
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(value) else {
        return Some("The AWS key must be a JSON object.".to_owned());
    };
    let fits = |(name, field): (&String, &serde_json::Value)| {
        takes.contains(&name.as_str()) && (field.is_string() || field.is_null())
    };
    if !fields.iter().all(fits) {
        return Some(format!(
            "The AWS key takes only {}, each as text.",
            listed(takes)
        ));
    }
    needed
        .iter()
        .find(|name| {
            fields
                .get(**name)
                .and_then(serde_json::Value::as_str)
                .is_none_or(str::is_empty)
        })
        .map(|name| format!("The AWS key has no `{name}`."))
}

// A custom provider goes by its id, as its name is free text.
fn label(provider: &ProviderRef) -> String {
    match provider.built_in() {
        Some(built_in) => built_in.name.to_owned(),
        None => format!("`{}`", provider.id()),
    }
}

fn takes_no(field: &str, provider: &ProviderRef) -> String {
    format!(
        "A key of {} takes no `{field}`; leave it out.",
        label(provider)
    )
}

/// The location or region a key calls, after checking that the provider takes its method.
fn place(
    table: &Table<'_, '_>,
    provider: &ProviderRef,
    method: AuthMethod,
    given: Option<&Text<'_>>,
    notes: &mut Notes,
) -> Option<String> {
    let built_in = provider.built_in();
    let taken = match method {
        AuthMethod::GoogleServiceAccount => built_in.is_some_and(|p| p.service_account.is_some()),
        AuthMethod::AzureServicePrincipal => built_in.is_some_and(|p| p.id == azure::AZURE),
        m if m.is_aws() => built_in.is_some_and(|p| p.id == AMAZON_BEDROCK),
        _ => true,
    };
    if !taken {
        notes.error(
            &table.place("auth_method"),
            format!(
                "{} takes no `{}`; give an API key.",
                label(provider),
                method.as_str()
            ),
        );
        return None;
    }
    let sign_in = built_in
        .and_then(|p| p.service_account)
        .filter(|_| method == AuthMethod::GoogleServiceAccount);
    let places = match (sign_in, built_in.and_then(|p| p.regional)) {
        (Some(sign_in), _) => sign_in.locations,
        (None, Some(regional)) => regional.regions,
        (None, None) => {
            if let Some(given) = given {
                notes.error(&given.at, takes_no("location", provider));
            }
            return None;
        }
    };
    match (given, sign_in) {
        (Some(given), _) => {
            let found = places.iter().find(|p| **p == given.value.trim());
            if found.is_none() {
                let given_here = shown(given.value).unwrap_or_else(|| "this location".to_owned());
                notes.error(
                    &given.at,
                    format!("Kaeso doesn't call {given_here} for {}.", label(provider)),
                );
            }
            found.map(|p| (*p).to_owned())
        }
        (None, Some(sign_in)) => Some(sign_in.default_location.to_owned()),
        (None, None) => {
            table.missing(
                "location",
                &format!("{} keys call one region.", label(provider)),
                notes,
            );
            None
        }
    }
}

fn account(
    table: &Table<'_, '_>,
    provider: &ProviderRef,
    method: AuthMethod,
    given: Option<&Text<'_>>,
    notes: &mut Notes,
) -> Option<String> {
    if !names_an_account(provider, method) {
        if let Some(given) = given {
            notes.error(&given.at, takes_no("account_id", provider));
        }
        return None;
    }
    let Some(given) = given else {
        table.missing(
            "account_id",
            &format!("{} calls an account.", label(provider)),
            notes,
        );
        return None;
    };
    let id = given.value.trim().to_ascii_lowercase();
    if !AccountScope::is_account_id(&id) {
        notes.error(
            &given.at,
            "The account id is 32 hexadecimal characters, as the dashboard shows it.",
        );
        return None;
    }
    Some(id)
}

fn gateway(
    provider: &ProviderRef,
    method: AuthMethod,
    given: Option<&Text<'_>>,
    notes: &mut Notes,
) -> Option<String> {
    let given = given?;
    if !names_an_account(provider, method) {
        notes.error(&given.at, takes_no("gateway_id", provider));
        return None;
    }
    let id = given.value.trim();
    if !AccountScope::is_gateway_id(id) {
        notes.error(
            &given.at,
            "The gateway id is 1 to 64 letters, digits, hyphens and underscores.",
        );
        return None;
    }
    Some(id.to_owned())
}

fn names_an_account(provider: &ProviderRef, method: AuthMethod) -> bool {
    method == AuthMethod::ApiKey
        && provider
            .built_in()
            .is_some_and(|p| p.account_scope.is_some())
}

fn resource(
    table: &Table<'_, '_>,
    provider: &ProviderRef,
    method: AuthMethod,
    given: Option<&Text<'_>>,
    notes: &mut Notes,
) -> Option<String> {
    let rule = provider
        .built_in()
        .and_then(|p| p.key_endpoint)
        .filter(|_| {
            matches!(
                method,
                AuthMethod::ApiKey | AuthMethod::AzureServicePrincipal
            )
        });
    match (rule, given) {
        (None, None) => None,
        (None, Some(given)) => {
            notes.error(&given.at, takes_no("endpoint", provider));
            None
        }
        (Some(_), None) => {
            table.missing(
                "endpoint",
                &format!("{} keys belong to a resource.", label(provider)),
                notes,
            );
            None
        }
        (Some(rule), Some(given)) => match rule.parse(given.value) {
            Ok(endpoint) => Some(endpoint),
            Err(problem) => {
                let message = match problem {
                    EndpointProblem::NotUrl
                    | EndpointProblem::NotHttps
                    | EndpointProblem::UserInfo
                    | EndpointProblem::Query => {
                        "The endpoint must be an https URL without a user name, query or fragment."
                            .to_owned()
                    }
                    EndpointProblem::Host => format!(
                        "The endpoint must be a resource's address, such as `{}`.",
                        rule.example
                    ),
                    EndpointProblem::Path => {
                        "The endpoint has a path Kaeso doesn't call; give the resource's address only."
                            .to_owned()
                    }
                };
                notes.error(&given.at, message);
                None
            }
        },
    }
}

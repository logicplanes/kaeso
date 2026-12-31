use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use ipnet::{IpNet, Ipv4Net};
use kaeso_core::id::ApiKeyId;
use time::{Date, OffsetDateTime};
use toml::de::DeValue;
use uuid::Uuid;

use crate::ApiKey;
use crate::models::Models;
use crate::problem::Notes;
use crate::reader::{Entry, Table};

const MAX_NETWORKS: usize = 50;

const HASH: &str = "sha256:";

pub(crate) fn read(
    entries: Vec<Entry<'_, '_>>,
    ids: &BTreeMap<&str, ApiKeyId>,
    models: &Models<'_>,
    now: OffsetDateTime,
    notes: &mut Notes,
) -> Vec<ApiKey> {
    let mut keys: Vec<ApiKey> = Vec::with_capacity(entries.len());
    for mut entry in entries {
        let table = &mut entry.table;
        let hash = hash(table, notes);
        let allowed = allowed(table, models, notes);
        let allowed_networks = networks(table, notes);
        let expires_at = expiry(table, now, notes);
        if hash.is_some_and(|h| keys.iter().any(|k| k.hash == h)) {
            notes.error(
                &table.place("hash"),
                "Another key in the file has this hash; give each app a key of its own.",
            );
        }
        entry.table.finish(notes);
        let (Some(hash), Some(id)) = (hash, ids.get(entry.name.value)) else {
            continue;
        };
        keys.push(ApiKey {
            id: *id,
            name: entry.name.value.to_owned(),
            hash,
            models: allowed,
            allowed_networks,
            expires_at,
        });
    }
    keys
}

fn hash(table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<[u8; 32]> {
    let text = table.needed(
        "hash",
        "give `sha256:` and the 64 hexadecimal digits of the key's SHA-256.",
        notes,
    )?;
    let hash = text.value.strip_prefix(HASH).and_then(digest);
    if hash.is_none() {
        let message = if text.value.starts_with(kaeso_core::keys::PROJECT_PREFIX) {
            "This is a key itself, which never stands in this file; put its hash here, and a new key into use."
        } else {
            "`hash` is `sha256:` and the 64 hexadecimal digits of the key's SHA-256."
        };
        notes.error(&text.at, message);
    }
    hash
}

fn digest(hex: &str) -> Option<[u8; 32]> {
    let mut digits = hex.chars().map(|c| c.to_digit(16));
    let mut out = [0; 32];
    for byte in &mut out {
        let (high, low) = (digits.next()??, digits.next()??);
        *byte = u8::try_from(high * 16 + low).ok()?;
    }
    digits.next().is_none().then_some(out)
}

fn allowed(
    table: &mut Table<'_, '_>,
    models: &Models<'_>,
    notes: &mut Notes,
) -> Option<BTreeSet<Uuid>> {
    let names = table.texts("models", notes)?;
    if table.is_empty_list("models") {
        notes.error(
            &table.place("models"),
            "Name at least one model, or leave `models` out for every model.",
        );
    }
    Some(
        names
            .iter()
            .filter_map(|name| models.named(name, notes))
            .map(|id| id.uuid())
            .collect(),
    )
}

fn networks(table: &mut Table<'_, '_>, notes: &mut Notes) -> Vec<IpNet> {
    let Some(entries) = table.texts("allowed_networks", notes) else {
        return Vec::new();
    };
    if table.is_empty_list("allowed_networks") {
        notes.error(
            &table.place("allowed_networks"),
            "Name at least one network, or leave `allowed_networks` out for every network.",
        );
    }
    if entries.len() > MAX_NETWORKS {
        notes.error(
            &table.place("allowed_networks"),
            "`allowed_networks` takes at most 50 networks.",
        );
    }
    let mut nets = Vec::with_capacity(entries.len().min(MAX_NETWORKS));
    for entry in entries {
        match network(entry.value) {
            Some(net) if !nets.contains(&net) => nets.push(net),
            Some(_) => {}
            None => notes.error(
                &entry.at,
                "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.",
            ),
        }
    }
    nets
}

// As the Platform API keeps them: a caller's address is compared in canonical form, so an
// IPv4-mapped network is the IPv4 network it means, and one shorter than /96 means none.
fn network(text: &str) -> Option<IpNet> {
    let text = text.trim();
    let net = text
        .parse::<IpNet>()
        .ok()
        .or_else(|| text.parse::<IpAddr>().ok().map(IpNet::from))?;
    let IpNet::V6(v6) = net else {
        return Some(net.trunc());
    };
    let Some(v4) = v6.addr().to_ipv4_mapped() else {
        return Some(net.trunc());
    };
    let prefix = v6.prefix_len().checked_sub(96)?;
    Ipv4Net::new(v4, prefix).ok().map(|n| IpNet::V4(n.trunc()))
}

fn expiry(
    table: &mut Table<'_, '_>,
    now: OffsetDateTime,
    notes: &mut Notes,
) -> Option<OffsetDateTime> {
    let value = table.get("expires_on")?;
    let text = match value.get_ref() {
        DeValue::String(text) => (**text).to_owned(),
        DeValue::Datetime(at) => at.to_string(),
        _ => String::new(),
    };
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let Ok(date) = Date::parse(&text, &format) else {
        notes.error(
            &value.span(),
            "`expires_on` is a date, such as `2027-06-30`; the key stops when that day begins in UTC.",
        );
        return None;
    };
    let at = date.midnight().assume_utc();
    if at <= now {
        notes.warning(
            &value.span(),
            "This key has expired; every request with it is refused.",
        );
    }
    Some(at)
}

use std::collections::BTreeMap;

use kaeso_core::currency::{RateBook, USD};
use kaeso_core::id::ApiKeyId;
use kaeso_core::limits::{
    self, Kind, Limit, Measure, Period, Resets, Scope, Subject, Weekday, window,
};
use rust_decimal::Decimal;
use serde::de::value::StrDeserializer;
use toml::de::DeValue;
use uuid::Uuid;

use crate::id;
use crate::models::Models;
use crate::problem::Notes;
use crate::providers::Providers;
use crate::reader::{FRACTION, Refused, Table, Value, kind, whole};
use crate::routes::key_named;

pub(crate) struct Named<'a> {
    pub(crate) project: Uuid,
    pub(crate) zone: Option<&'a str>,
    pub(crate) keys: &'a BTreeMap<&'a str, ApiKeyId>,
    pub(crate) models: &'a Models<'a>,
    pub(crate) providers: &'a Providers<'a>,
}

pub(crate) fn read(
    gateway: &mut Table<'_, '_>,
    names: &Named<'_>,
    notes: &mut Notes,
) -> Vec<Limit> {
    if let Some(value) = gateway.get("limits").filter(|v| v.get_ref().is_table()) {
        notes.error(
            &value.span(),
            "Each limit stands under `[[gateway.limits]]`, with two brackets on each side.",
        );
        return Vec::new();
    }
    let mut read: Vec<(Limit, &Value<'_>)> = Vec::new();
    for item in gateway.list("limits", notes).unwrap_or_default() {
        let Some(mut table) = Table::of(item, "a limit", notes) else {
            continue;
        };
        let limit = limit(&mut table, names, notes);
        if let Some(limit) = limit {
            if read.iter().any(|(other, _)| other.id == limit.id) {
                notes.error(
                    &table.at,
                    "Another limit in the file counts the same; keep one of the two.",
                );
            }
            read.push((limit, item));
        }
        table.finish(notes);
    }
    check_keys(&read, notes);
    read.into_iter().map(|(limit, _)| limit).collect()
}

fn limit(table: &mut Table<'_, '_>, names: &Named<'_>, notes: &mut Notes) -> Option<Limit> {
    table.refuse(
        "currency",
        "Spend budgets in a file are in US dollars; leave `currency` out.",
        notes,
    );
    let key = table.text("key", notes);
    let of_key = key.as_ref().map(|k| key_named(k, names.keys, notes));
    let kind =
        table.needed_word::<Kind>("kind", "say what it counts, such as `spend_budget`.", notes);
    let period =
        table.needed_word::<Period>("period", "say how long it counts, such as `month`.", notes);
    let rolling = table.number("rolling", 1..=i64::from(window::MAX_ROLLING_HOURS), notes);
    let resets = Resets {
        hour: table.number("reset_hour", 0..=23, notes).unwrap_or(0),
        weekday: table
            .word::<Weekday>("week_starts_on", notes)
            .unwrap_or_default(),
        day: table.number("reset_day", 1..=28, notes).unwrap_or(1),
    };
    let measure = table.word::<Measure>("measure", notes).unwrap_or_default();
    let amount = amount(table, notes);
    let hard = table.flag("hard", notes);
    let thresholds = thresholds(table, notes);
    let scope = scope(table, names, notes);
    let (kind, period) = (kind?, period?);
    if kind == Kind::ToolCallRate {
        notes.error(
            &table.place("kind"),
            "A Kaeso that runs from a file has no MCP portal, whose tool calls `tool_call_rate` counts.",
        );
    }
    if kind.is_rate() && hard == Some(false) {
        notes.error(
            &table.place("hard"),
            "Rates are always hard; leave `hard` out.",
        );
    }
    let subject = match of_key {
        Some(key) => Subject::Key(key?.uuid()),
        None => Subject::Project(names.project),
    };
    let mut limit = Limit {
        id: Uuid::nil(),
        subject,
        kind,
        scope: scope?,
        period,
        rolling,
        resets,
        measure,
        zone: names.zone.map(str::to_owned),
        zone_changed: None,
        amount: amount?,
        currency: (kind == Kind::SpendBudget).then(|| USD.to_owned()),
        hard: kind.is_rate() || hard.unwrap_or(true),
        thresholds: thresholds.unwrap_or_else(|| kind.default_thresholds_in(period)),
        projects: Vec::new(),
        session: None,
        each: false,
        bound: None,
        bound_org: None,
    };
    limit.id = identity(&limit);
    if let Err(e) = limits::validate(&limit, &RateBook::default()) {
        notes.error(&table.place(e.field), e.message);
    }
    Some(limit)
}

// A limit has no name of its own, so what it counts is its identity: a new amount goes on
// counting where the old one was.
fn identity(limit: &Limit) -> Uuid {
    let whose = match limit.subject {
        Subject::Key(key) => key.to_string(),
        _ => "project".to_owned(),
    };
    let rolling = limit.rolling.map_or_else(String::new, |n| n.to_string());
    let scope = limit.scope.fingerprint().unwrap_or_default();
    id::of(
        "limit",
        &format!(
            "{whose}/{}/{}/{rolling}/{}/{scope}",
            limit.kind.as_str(),
            limit.period.as_str(),
            limit.measure.as_str(),
        ),
    )
}

fn amount(table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<Decimal> {
    let Some(value) = table.get("amount") else {
        table.missing("amount", "say how much it allows.", notes);
        return None;
    };
    let text = match value.get_ref() {
        DeValue::String(text) => (**text).to_owned(),
        DeValue::Integer(_) => whole(value.get_ref())
            .map(|n| n.to_string())
            .unwrap_or_default(),
        DeValue::Float(_) => {
            notes.error(&value.span(), FRACTION);
            return None;
        }
        other => {
            notes.error(
                &value.span(),
                format!("`amount` takes a number, not {}.", kind(other)),
            );
            return None;
        }
    };
    let read = limits::amount(StrDeserializer::<Refused>::new(&text))
        .ok()
        .flatten();
    if read.is_none() {
        notes.error(
            &value.span(),
            "`amount` takes a positive number, such as `200` or `\"12.50\"`.",
        );
    }
    read
}

fn thresholds(table: &mut Table<'_, '_>, notes: &mut Notes) -> Option<Vec<u8>> {
    let items = table.list("alert_thresholds", notes)?;
    let read: Option<Vec<u8>> = items
        .iter()
        .map(|item| whole(item.get_ref()).and_then(|n| u8::try_from(n).ok()))
        .collect();
    if read.is_none() {
        notes.error(
            &table.place("alert_thresholds"),
            "Alert thresholds are up to 10 ascending percentages from 1 to 100.",
        );
    }
    read
}

fn scope(table: &mut Table<'_, '_>, names: &Named<'_>, notes: &mut Notes) -> Option<Scope> {
    let models = table.texts("models", notes);
    let providers = table.texts("providers", notes);
    for field in ["models", "providers"] {
        if table.is_empty_list(field) {
            notes.error(
                &table.place(field),
                format!("Name at least one, or leave `{field}` out to count every request."),
            );
        }
    }
    let mut scoped = Vec::new();
    let mut whole = true;
    for name in models.unwrap_or_default() {
        match names
            .models
            .named(&name, notes)
            .map(|id| names.models.scoped(id))
        {
            Some(Some(model)) => scoped.push(model),
            Some(None) | None => whole = false,
        }
    }
    let mut served = Vec::new();
    for name in providers.unwrap_or_default() {
        match names.providers.named(&name, notes) {
            Some(provider) => served.push(provider.id().to_owned()),
            None => whole = false,
        }
    }
    whole.then(|| Scope::new(scoped, served))
}

// As in a project: what a key may use stays within what all of them may use together.
fn check_keys(read: &[(Limit, &Value<'_>)], notes: &mut Notes) {
    let rates = RateBook::default();
    let (keys, every): (Vec<_>, Vec<_>) = read
        .iter()
        .partition(|(limit, _)| matches!(limit.subject, Subject::Key(_)));
    for (limit, item) in keys {
        let above = every
            .iter()
            .find(|(wider, _)| limits::exceeds(limit, wider, &rates));
        if let Some((wider, _)) = above {
            notes.error(
                &crate::reader::locate(item, "amount"),
                format!("This limit is higher than the file's {}.", wider.describe()),
            );
        }
    }
}

use std::collections::{BTreeMap, BTreeSet};

use kaeso_core::catalogue::prices::{PriceSchedule, PriceVersion};
use kaeso_core::catalogue::route::Known;
use kaeso_core::catalogue::{self, Entry, FIELD_NAMES, FieldError, Fields, PriceTier, UnitPrice};
use kaeso_core::id::CatalogueModelId;
use kaeso_core::kpmr;
use kaeso_core::limits::ScopedModel;
use kaeso_core::providers::ProviderRef;
use serde::de::DeserializeOwned;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::id;
use crate::problem::Notes;
use crate::providers::Providers;
use crate::reader::{Table, Text, Value, json, locate, nearest, scrubbed, shown, unknown};

/// The models of a file by the names it gives them, and the names of its aliases, which people
/// may take for models.
#[derive(Default)]
pub(crate) struct Models<'t> {
    pub(crate) entries: Vec<Entry>,
    ids: BTreeMap<&'t str, Uuid>,
    known: BTreeMap<Uuid, Known>,
    /// The models that label no requests, as far as the model data says.
    unfit: BTreeSet<Uuid>,
    aliases: BTreeSet<&'t str>,
}

impl<'t> Models<'t> {
    pub(crate) fn read(
        gateway: &mut Table<'t, '_>,
        providers: &Providers<'_>,
        keyed: &[String],
        snapshot: &kpmr::Catalogue,
        notes: &mut Notes,
    ) -> Models<'t> {
        let mut models = Models {
            ids: gateway
                .names("models")
                .into_iter()
                .map(|name| (name, id::of("model", name)))
                .collect(),
            ..Models::default()
        };
        for mut entry in gateway.entries("models", "a model", notes) {
            let id = id::of("model", entry.name.value);
            let read = model(id, &mut entry.table, providers, keyed, snapshot, notes);
            for name in FIELD_NAMES {
                entry.table.refuse(
                    name,
                    &format!("`{name}` goes under the model's `overrides`."),
                    notes,
                );
            }
            entry.table.finish(notes);
            let Some((read, known)) = read else {
                continue;
            };
            let twin = models
                .entries
                .iter()
                .any(|e| e.provider == read.provider && e.model_id == read.model_id);
            if twin {
                notes.error(
                    &entry.name.at,
                    "This provider's model is in the file already; keep one of the two.",
                );
            }
            // The model data changes without the file, so only what a file says itself of a custom
            // model makes a route wrong.
            if known == Known::Model && !read.custom {
                models.unfit.insert(id);
            } else {
                models.known.insert(id, known);
            }
            models.entries.push(read);
        }
        models
    }

    pub(crate) fn with_aliases(&mut self, aliases: impl Iterator<Item = &'t str>) {
        self.aliases = aliases.collect();
    }

    /// The model `text` names, as routes, keys and limits do.
    pub(crate) fn named(&self, text: &Text<'_>, notes: &mut Notes) -> Option<CatalogueModelId> {
        if let Some(id) = self.ids.get(text.value) {
            return Some(CatalogueModelId::from_uuid(*id));
        }
        let given = shown(text.value).unwrap_or_else(|| "This".to_owned());
        let message = if self.aliases.contains(text.value) {
            format!("{given} is an alias; name the models its route calls instead.")
        } else if let Some(name) = self.called(text.value) {
            format!("Name the model as this file does, `{name}`.")
        } else {
            match nearest(text.value, self.ids.keys().copied()) {
                Some(near) => format!(
                    "{given} isn't a model under `[gateway.models]`; did you mean `{near}`?"
                ),
                None => format!("{given} isn't a model under `[gateway.models]`."),
            }
        };
        notes.error(&text.at, message);
        None
    }

    // The file's name of a model someone wrote as apps do, `provider/model` or the model alone.
    fn called(&self, name: &str) -> Option<&'t str> {
        let entry = self.entries.iter().find(|e| {
            e.model_id == name
                || name
                    .split_once('/')
                    .is_some_and(|(p, m)| e.provider == p && e.model_id == m)
        })?;
        self.ids
            .iter()
            .find(|(_, id)| **id == entry.id)
            .map(|(name, _)| *name)
            .filter(|name| shown(name).is_some())
    }

    pub(crate) fn labels_nothing(&self, id: CatalogueModelId) -> bool {
        self.unfit.contains(&id.uuid())
    }

    /// What a route's check knows of a model. One with a mistake of its own counts as fitting, so
    /// the mistake is named once.
    pub(crate) fn known(&self, id: CatalogueModelId) -> Known {
        self.known
            .get(&id.uuid())
            .copied()
            .unwrap_or(Known::Decides)
    }

    pub(crate) fn scoped(&self, id: CatalogueModelId) -> Option<ScopedModel> {
        self.entries
            .iter()
            .find(|e| e.id == id.uuid())
            .map(|e| ScopedModel {
                id: e.id,
                provider: e.provider.clone(),
                called: e.called().to_owned(),
            })
    }
}

fn model(
    id: Uuid,
    table: &mut Table<'_, '_>,
    providers: &Providers<'_>,
    keyed: &[String],
    snapshot: &kpmr::Catalogue,
    notes: &mut Notes,
) -> Option<(Entry, Known)> {
    let provider = table
        .needed("provider", "name the provider that serves it.", notes)
        .and_then(|name| {
            let provider = providers.named(&name, notes)?;
            if provider.auth().is_some() && !keyed.iter().any(|k| k == provider.id()) {
                notes.warning(
                    &name.at,
                    format!(
                        "No provider key is for `{}`, so requests to this model fail.",
                        provider.id()
                    ),
                );
            }
            Some(provider)
        });
    let model_id = table
        .needed("model_id", "give the provider's id of the model.", notes)
        .and_then(|text| {
            let refused = refused_id(text.value);
            if let Some(message) = refused {
                notes.error(&text.at, message);
            }
            refused.is_none().then_some(text)
        });
    let custom = table.flag("custom", notes);
    let overrides = table.get("overrides");
    let fields = overrides.map_or_else(|| Some(Fields::default()), |o| read_fields(o, notes));
    let provider = provider?;
    let model_id = model_id?;
    let mut fields = fields?;
    let of_custom_provider = provider.custom().is_some();
    if of_custom_provider && custom == Some(false) {
        notes.error(
            &table.place("custom"),
            "A custom provider's models are always custom; leave `custom` out.",
        );
    }
    let custom = custom.unwrap_or(false) || of_custom_provider;
    let line = snapshot
        .providers
        .get(provider.id())
        .filter(|_| !custom)
        .and_then(|p| p.line(model_id.value));
    let listed = !of_custom_provider
        && (line.is_some() || snapshot.model(provider.id(), model_id.value).is_some());
    if !listed && !custom {
        let given = shown(model_id.value).unwrap_or_else(|| "this model".to_owned());
        notes.warning(
            &model_id.at,
            format!(
                "The model data doesn't list {given} for {}, so its price and abilities are unknown; check the id, or describe the model with `custom = true` and `overrides`.",
                provider.name()
            ),
        );
    }
    if of_custom_provider && fields.egress_dialect.is_none() {
        fields.egress_dialect = own_format(&fields, &provider);
    }
    if custom && !of_custom_provider && fields.egress_dialect.is_none() {
        fields.egress_dialect = provider.route(model_id.value);
    }
    check_fields(&fields, &provider, custom, table, overrides, notes);
    let prices = fields.sets_a_price().then(|| PriceSchedule {
        model: vec![PriceVersion {
            id: id::of("price", &id.to_string()),
            starts_at: OffsetDateTime::UNIX_EPOCH,
            prices: Some(fields.prices_only()),
            percent: None,
            removed: false,
        }],
        provider: Vec::new(),
    });
    let entry = Entry {
        id,
        provider: provider.id().to_owned(),
        model_id: model_id.value.to_owned(),
        overrides: fields.without_prices(),
        custom,
        delisted: !listed && !custom,
        last_known: None,
        availability: None,
        availability_checked_at: None,
        target: line.map(|l| l.model.clone()),
        prices,
    };
    let decides = entry.delisted
        || catalogue::effective(&entry, snapshot, &providers.known)
            .is_some_and(|e| e.labels_requests());
    let known = if decides {
        Known::Decides
    } else {
        Known::Model
    };
    Some((entry, known))
}

fn refused_id(id: &str) -> Option<&'static str> {
    if id.is_empty()
        || id.chars().count() > 200
        || id.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Some("A model id has 1 to 200 characters and no spaces.");
    }
    id.split('/')
        .any(|part| matches!(part, "." | ".."))
        .then_some("`model_id` can't be `.` or `..`, or have either between slashes.")
}

// The format a custom provider's model is sent in when it names none.
fn own_format(fields: &Fields, provider: &ProviderRef) -> Option<kaeso_kpp::DialectId> {
    let embeds = fields
        .output_modalities
        .as_ref()
        .is_some_and(|o| o.iter().any(|m| m == "embedding"));
    if embeds {
        provider.embeddings()
    } else {
        Some(provider.generation())
    }
}

fn read_fields(value: &Value<'_>, notes: &mut Notes) -> Option<Fields> {
    let table = Table::of(value, "a model's overrides", notes)?;
    let mut fields = Fields::default();
    let mut whole = true;
    for (key, value) in table.fields() {
        let name: &str = key.get_ref().as_ref();
        if !FIELD_NAMES.contains(&name) {
            notes.error(
                &key.span(),
                unknown(name, "a model's overrides", FIELD_NAMES),
            );
            whole = false;
            continue;
        }
        let Some(read) = json(value, notes) else {
            whole = false;
            continue;
        };
        let patch = serde_json::Map::from_iter([(name.to_owned(), read)]);
        if let Err(e) = fields.patch(&patch) {
            whole = false;
            let named = match name {
                "price_tiers" => misread::<PriceTier>(name, value, notes),
                "unit_prices" => misread::<UnitPrice>(name, value, notes),
                _ => false,
            };
            if !named {
                notes.error(&value.span(), scrubbed(e.message, value));
            }
        }
    }
    whole.then_some(fields)
}

// Names the items of a list that can't be read, each where it stands; `false` when none is.
fn misread<T: DeserializeOwned>(name: &str, value: &Value<'_>, notes: &mut Notes) -> bool {
    let Some(items) = value.get_ref().as_array() else {
        return false;
    };
    let mut named = false;
    for item in items {
        let Some(Err(e)) = json(item, notes).map(serde_json::from_value::<T>) else {
            continue;
        };
        named = true;
        // Serde's other messages repeat the value.
        let said = e.to_string();
        let reason = if said.starts_with("missing field") || said.starts_with("unknown field") {
            format!("An item of `{name}` can't be read: {said}.")
        } else {
            format!("An item of `{name}` has a value of the wrong type or form.")
        };
        notes.error(&item.span(), scrubbed(reason, item));
    }
    named
}

fn check_fields(
    fields: &Fields,
    provider: &ProviderRef,
    custom: bool,
    table: &Table<'_, '_>,
    overrides: Option<&Value<'_>>,
    notes: &mut Notes,
) {
    let place = |field: &str| overrides.map_or_else(|| table.at.clone(), |o| locate(o, field));
    if fields.currency.as_deref().is_some_and(|c| c != "USD") {
        notes.error(
            &place("currency"),
            "Prices in a file are in US dollars; convert them and leave `currency` out.",
        );
    }
    let fields = &Fields {
        currency: None,
        ..fields.clone()
    };
    let mut problems: Vec<FieldError> = fields.validate(provider).err().into_iter().collect();
    if let Some(first) = problems.first().map(|p| p.field.clone()) {
        // The check stops at its first problem, so every other field is checked alone.
        for name in fields.set_names() {
            if name != first {
                problems.extend(alone(fields, name).and_then(|f| f.validate(provider).err()));
            }
        }
    }
    if custom {
        problems.extend(fields.validate_custom().err());
    }
    for problem in problems {
        let message = match overrides {
            Some(o) => scrubbed(problem.message, o),
            None => problem.message,
        };
        notes.error(&place(&problem.field), message);
    }
}

fn alone(fields: &Fields, name: &str) -> Option<Fields> {
    let whole = serde_json::to_value(fields).ok()?;
    let one = serde_json::Map::from_iter([(name.to_owned(), whole.get(name)?.clone())]);
    serde_json::from_value(serde_json::Value::Object(one)).ok()
}

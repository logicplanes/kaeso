use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::Entry;
use super::route::Step;
use crate::id::CatalogueModelId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alias {
    pub id: Uuid,
    pub name: String,
    pub route: Step,
}

/// An alias whose stored route this release can't read, because a newer one saved a step or a rule
/// it doesn't know. It keeps its name: a request must not reach the model it may hide.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnreadableAlias {
    pub id: Uuid,
    pub name: String,
    /// Every model the stored route names.
    pub models: BTreeSet<CatalogueModelId>,
}

impl UnreadableAlias {
    /// Why a request that names it is refused.
    pub fn refused(&self) -> ResolveError {
        ResolveError::Unreadable {
            alias: self.name.clone(),
            models: self.models.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    Prefixed,
    Native,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolved<'a> {
    Model(&'a Entry, Via),
    Alias(&'a Alias),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error("`{0}` is not in the project's model catalogue")]
    NotInCatalogue(String),
    #[error(
        "The model name `{name}` is served by several providers in this project ({}). Use a prefixed name such as `{}/{name}`.",
        .providers.join(", "),
        .providers.first().map_or("provider", String::as_str)
    )]
    Ambiguous {
        name: String,
        providers: Vec<String>,
    },
    #[error("`{name}` reads as several aliases: {}", .aliases.join(", "))]
    SpelledLikeSeveral { name: String, aliases: Vec<String> },
    #[error(
        "This version of Kaeso can't read the alias `{alias}`, which a newer one saved; update Kaeso to use it."
    )]
    Unreadable {
        alias: String,
        models: BTreeSet<CatalogueModelId>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalogue {
    entries: Vec<Entry>,
    aliases: Vec<Alias>,
    unreadable: Vec<UnreadableAlias>,
    by_id: HashMap<Uuid, usize>,
    by_alias: HashMap<String, usize>,
    by_spelling: HashMap<String, Vec<usize>>,
    by_target: HashMap<Uuid, Vec<usize>>,
    by_provider: HashMap<String, HashMap<String, usize>>,
    by_model: HashMap<String, Vec<usize>>,
    // By provider and the model a request calls, so a line and the model it points at share it.
    measured: HashMap<String, HashSet<String>>,
}

impl Catalogue {
    pub fn new(entries: Vec<Entry>, aliases: Vec<Alias>) -> Catalogue {
        let mut by_id = HashMap::with_capacity(entries.len());
        let mut by_provider: HashMap<String, HashMap<String, usize>> = HashMap::new();
        let mut by_model: HashMap<String, Vec<usize>> = HashMap::with_capacity(entries.len());
        for (i, e) in entries.iter().enumerate() {
            by_id.entry(e.id).or_insert(i);
            by_provider
                .entry(e.provider.clone())
                .or_default()
                .entry(e.model_id.clone())
                .or_insert(i);
            by_model.entry(e.model_id.clone()).or_default().push(i);
        }
        let mut by_alias = HashMap::with_capacity(aliases.len());
        let mut by_spelling: HashMap<String, Vec<usize>> = HashMap::with_capacity(aliases.len());
        let mut by_target: HashMap<Uuid, Vec<usize>> = HashMap::with_capacity(aliases.len());
        let mut measured: HashMap<String, HashSet<String>> = HashMap::new();
        for (i, a) in aliases.iter().enumerate() {
            by_alias.entry(a.name.clone()).or_insert(i);
            by_spelling.entry(spelling(&a.name)).or_default().push(i);
            let measures = a
                .route
                .compares_by()
                .iter()
                .any(|b| *b != super::route::BestBy::LeastBusy);
            for model in a.route.models() {
                by_target.entry(model.uuid()).or_default().push(i);
                let entry = by_id.get(&model.uuid()).and_then(|e| entries.get(*e));
                if let Some(e) = entry.filter(|_| measures) {
                    measured
                        .entry(e.provider.clone())
                        .or_default()
                        .insert(e.called().to_owned());
                }
            }
        }
        Catalogue {
            entries,
            aliases,
            unreadable: Vec::new(),
            by_id,
            by_alias,
            by_spelling,
            by_target,
            by_provider,
            by_model,
            measured,
        }
    }

    /// With the aliases this release can't read, whose names no request gets past.
    pub fn with_unreadable(mut self, unreadable: Vec<UnreadableAlias>) -> Catalogue {
        self.unreadable = unreadable;
        self
    }

    pub fn unreadable(&self) -> &[UnreadableAlias] {
        &self.unreadable
    }

    /// Whether a route compares this model by its measurements, so every request it answers adds
    /// to them, also those that name it directly or through a line.
    pub fn measured(&self, entry: &Entry) -> bool {
        self.measured
            .get(&entry.provider)
            .is_some_and(|m| m.contains(entry.called()))
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn aliases(&self) -> &[Alias] {
        &self.aliases
    }

    pub fn entry(&self, id: Uuid) -> Option<&Entry> {
        self.by_id.get(&id).and_then(|i| self.entries.get(*i))
    }

    pub fn aliases_of(&self, id: Uuid) -> impl Iterator<Item = &Alias> {
        self.by_target
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|i| self.aliases.get(*i))
    }

    pub fn sharing(&self, model_id: &str) -> usize {
        self.by_model.get(model_id).map_or(0, Vec::len)
    }

    pub fn alias(&self, name: &str) -> Option<&Alias> {
        self.by_alias.get(name).and_then(|i| self.aliases.get(*i))
    }

    pub fn model(&self, id: CatalogueModelId) -> Option<&Entry> {
        self.entry(id.uuid())
    }

    // Every exact name keeps its meaning; only a name nothing knows is read as an alias's
    // spelling (`Opus 5.5` for `opus-5.5`), and a spelling two aliases share names neither.
    pub fn resolve(&self, name: &str) -> Result<Resolved<'_>, ResolveError> {
        if let Some(alias) = self.alias(name) {
            return Ok(Resolved::Alias(alias));
        }
        if let Some(alias) = self.unreadable.iter().find(|a| a.name == name) {
            return Err(alias.refused());
        }
        match self.resolve_model(name) {
            Err(ResolveError::NotInCatalogue(_)) => self.spelled(name),
            found => found.map(|(e, via)| Resolved::Model(e, via)),
        }
    }

    fn spelled(&self, name: &str) -> Result<Resolved<'_>, ResolveError> {
        let spelled = spelling(name);
        let alike = self
            .by_spelling
            .get(&spelled)
            .map_or(&[][..], Vec::as_slice);
        let unreadable: Vec<&UnreadableAlias> = self
            .unreadable
            .iter()
            .filter(|a| spelling(&a.name) == spelled)
            .collect();
        match (alike, unreadable.as_slice()) {
            ([], []) => Err(ResolveError::NotInCatalogue(name.to_owned())),
            ([], [one]) => Err(one.refused()),
            ([one], []) => self
                .aliases
                .get(*one)
                .map(Resolved::Alias)
                .ok_or_else(|| ResolveError::NotInCatalogue(name.to_owned())),
            (many, unreadable) => Err(ResolveError::SpelledLikeSeveral {
                name: name.to_owned(),
                aliases: many
                    .iter()
                    .filter_map(|i| self.aliases.get(*i))
                    .map(|a| a.name.clone())
                    .chain(unreadable.iter().map(|a| a.name.clone()))
                    .collect(),
            }),
        }
    }

    pub fn resolve_model(&self, name: &str) -> Result<(&Entry, Via), ResolveError> {
        if let Some(entry) = self.prefixed(name) {
            return Ok((entry, Via::Prefixed));
        }
        let native = self.by_model.get(name).map_or(&[][..], Vec::as_slice);
        match native {
            [one] => self
                .entries
                .get(*one)
                .map(|e| (e, Via::Native))
                .ok_or_else(|| ResolveError::NotInCatalogue(name.to_owned())),
            [] => Err(ResolveError::NotInCatalogue(name.to_owned())),
            many => Err(ResolveError::Ambiguous {
                name: name.to_owned(),
                providers: many
                    .iter()
                    .filter_map(|i| self.entries.get(*i))
                    .map(|e| e.provider.clone())
                    .collect(),
            }),
        }
    }

    pub fn shadows(&self, name: &str, snapshot: &crate::kpmr::Catalogue) -> bool {
        self.by_model.contains_key(name)
            || self.prefixed(name).is_some()
            || snapshot
                .providers
                .values()
                .any(|p| p.models.contains_key(name))
    }

    fn prefixed(&self, name: &str) -> Option<&Entry> {
        let (provider, model) = name.split_once('/')?;
        let i = self.by_provider.get(provider)?.get(model)?;
        self.entries.get(*i)
    }
}

// Alias names may hold `_` and repeated `-`, so runs of them collapse with the spaces: names that
// differ only there can't both be told apart from a display name such as `Opus 5.5`.
pub fn spelling(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut gap = false;
    for c in lower.chars() {
        if c.is_whitespace() || c == '_' || c == '-' {
            gap = true;
            continue;
        }
        if gap {
            out.push('-');
            gap = false;
        }
        out.push(c);
    }
    if gap {
        out.push('-');
    }
    out
}

pub fn validate_alias_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.chars().count() > 200 {
        return Err("must be 1 to 200 characters".into());
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || crate::text::hidden(c) || c == '/')
    {
        return Err("must not contain spaces, control characters or `/`".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessLevel {
    Member,
    Key,
}

impl AccessLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            AccessLevel::Member => "member",
            AccessLevel::Key => "key",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Access<'a> {
    pub member: Option<&'a BTreeSet<Uuid>>,
    pub key: Option<&'a BTreeSet<Uuid>>,
}

impl Access<'_> {
    pub fn check(&self, entry: Uuid) -> Result<(), AccessLevel> {
        if self.member.is_some_and(|m| !m.contains(&entry)) {
            return Err(AccessLevel::Member);
        }
        if self.key.is_some_and(|k| !k.contains(&entry)) {
            return Err(AccessLevel::Key);
        }
        Ok(())
    }

    pub fn allows(&self, entry: Uuid) -> bool {
        self.check(entry).is_ok()
    }
}

pub fn check_subset(list: &BTreeSet<Uuid>, allowed: Option<&BTreeSet<Uuid>>) -> Result<(), Uuid> {
    match allowed {
        None => Ok(()),
        Some(allowed) => match list.iter().find(|id| !allowed.contains(id)) {
            None => Ok(()),
            Some(id) => Err(*id),
        },
    }
}

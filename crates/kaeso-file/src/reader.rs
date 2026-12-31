//! Reads the tables of a file field by field and notes every mistake with its place, so that one
//! look at a file shows all of them.

use std::fmt;
use std::ops::{Range, RangeInclusive};

use kaeso_core::text::hidden;
use serde::de::DeserializeOwned;
use serde::de::value::StrDeserializer;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::problem::Notes;

pub(crate) type Value<'i> = Spanned<DeValue<'i>>;

const MAX_NAME: usize = 100;

/// The sections whose names have rules of their own, checked where they are read.
const OWN_RULES: [&str; 2] = ["aliases", "custom_providers"];

// Overrides nest three deep; the limit keeps a file of nested lists from growing the stack.
const MAX_NESTING: usize = 8;

const MAX_SHOWN: usize = 32;

const MAX_LISTED: usize = 20;

/// `text` in backticks, unless it could be a key someone put in the wrong place.
pub(crate) fn shown(text: &str) -> Option<String> {
    let mixed = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|run| run.len() >= 16 && run.bytes().any(|b| b.is_ascii_digit()));
    let plain = !text.is_empty()
        && text.chars().count() <= MAX_SHOWN
        && !text.chars().any(hidden)
        && !mixed
        && kaeso_core::secret::redact_tokens(text) == text;
    plain.then(|| format!("`{text}`"))
}

pub(crate) fn kind(value: &DeValue<'_>) -> &'static str {
    match value {
        DeValue::String(_) => "text",
        DeValue::Integer(_) => "a whole number",
        DeValue::Float(_) => "a fraction",
        DeValue::Boolean(_) => "`true` or `false`",
        DeValue::Datetime(_) => "a date",
        DeValue::Array(_) => "a list",
        DeValue::Table(_) => "a table",
    }
}

pub(crate) fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("`{one}`"),
        [first @ .., last] => {
            let first: Vec<String> = first.iter().map(|n| format!("`{n}`")).collect();
            format!("{} or `{last}`", first.join(", "))
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Text<'t> {
    pub(crate) value: &'t str,
    pub(crate) at: Range<usize>,
}

pub(crate) struct Table<'t, 'i> {
    fields: &'t DeTable<'i>,
    pub(crate) at: Range<usize>,
    what: &'static str,
    asked: Vec<&'static str>,
    refused: Vec<&'static str>,
}

/// A table of a section such as `[gateway.models]`, under the name the file gives it.
pub(crate) struct Entry<'t, 'i> {
    pub(crate) name: Text<'t>,
    pub(crate) table: Table<'t, 'i>,
}

impl<'t, 'i> Table<'t, 'i> {
    pub(crate) fn root(fields: &'t DeTable<'i>) -> Table<'t, 'i> {
        Table {
            fields,
            at: 0..0,
            what: "the file",
            asked: Vec::new(),
            refused: Vec::new(),
        }
    }

    pub(crate) fn of(
        value: &'t Value<'i>,
        what: &'static str,
        notes: &mut Notes,
    ) -> Option<Table<'t, 'i>> {
        let DeValue::Table(fields) = value.get_ref() else {
            notes.error(
                &value.span(),
                format!(
                    "This must be a table with the settings of {what}, not {}.",
                    kind(value.get_ref())
                ),
            );
            return None;
        };
        Some(Table {
            fields,
            at: value.span(),
            what,
            asked: Vec::new(),
            refused: Vec::new(),
        })
    }

    pub(crate) fn fields(&self) -> &'t DeTable<'i> {
        self.fields
    }

    pub(crate) fn get(&mut self, name: &'static str) -> Option<&'t Value<'i>> {
        if !self.asked.contains(&name) {
            self.asked.push(name);
        }
        self.fields.get(name)
    }

    /// Refuses a field people may expect here, with the reason.
    pub(crate) fn refuse(&mut self, name: &'static str, why: &str, notes: &mut Notes) {
        self.refused.push(name);
        if let Some((key, _)) = self.fields.get_key_value(name) {
            notes.error(&key.span(), why);
        }
    }

    pub(crate) fn missing(&self, name: &str, why: &str, notes: &mut Notes) {
        notes.error(
            &self.at,
            format!("`{name}` is missing from {}: {why}", self.what),
        );
    }

    fn wrong(&self, name: &str, value: &Value<'_>, wanted: &str, notes: &mut Notes) {
        notes.error(
            &value.span(),
            format!("`{name}` takes {wanted}, not {}.", kind(value.get_ref())),
        );
    }

    pub(crate) fn text(&mut self, name: &'static str, notes: &mut Notes) -> Option<Text<'t>> {
        let value = self.get(name)?;
        let DeValue::String(text) = value.get_ref() else {
            self.wrong(name, value, "text in quotes", notes);
            return None;
        };
        Some(Text {
            value: text.as_ref(),
            at: value.span(),
        })
    }

    pub(crate) fn needed(
        &mut self,
        name: &'static str,
        why: &str,
        notes: &mut Notes,
    ) -> Option<Text<'t>> {
        if !self.fields.contains_key(name) {
            self.asked.push(name);
            self.missing(name, why, notes);
            return None;
        }
        self.text(name, notes)
    }

    pub(crate) fn flag(&mut self, name: &'static str, notes: &mut Notes) -> Option<bool> {
        let value = self.get(name)?;
        let DeValue::Boolean(flag) = value.get_ref() else {
            self.wrong(name, value, "`true` or `false`", notes);
            return None;
        };
        Some(*flag)
    }

    pub(crate) fn number<T: TryFrom<i64>>(
        &mut self,
        name: &'static str,
        range: RangeInclusive<i64>,
        notes: &mut Notes,
    ) -> Option<T> {
        let value = self.get(name)?;
        let DeValue::Integer(_) = value.get_ref() else {
            self.wrong(name, value, "a whole number", notes);
            return None;
        };
        let number = whole(value.get_ref())
            .filter(|n| range.contains(n))
            .and_then(|n| T::try_from(n).ok());
        if number.is_none() {
            notes.error(
                &value.span(),
                format!("`{name}` is {} to {}.", range.start(), range.end()),
            );
        }
        number
    }

    pub(crate) fn list(
        &mut self,
        name: &'static str,
        notes: &mut Notes,
    ) -> Option<&'t [Value<'i>]> {
        let value = self.get(name)?;
        let DeValue::Array(items) = value.get_ref() else {
            self.wrong(name, value, "a list in square brackets", notes);
            return None;
        };
        Some(items)
    }

    pub(crate) fn texts(&mut self, name: &'static str, notes: &mut Notes) -> Option<Vec<Text<'t>>> {
        let items = self.list(name, notes)?;
        let mut texts = Vec::with_capacity(items.len());
        for item in items {
            match item.get_ref() {
                DeValue::String(text) => texts.push(Text {
                    value: text.as_ref(),
                    at: item.span(),
                }),
                other => notes.error(
                    &item.span(),
                    format!("`{name}` lists text in quotes, not {}.", kind(other)),
                ),
            }
        }
        Some(texts)
    }

    pub(crate) fn word<T: DeserializeOwned>(
        &mut self,
        name: &'static str,
        notes: &mut Notes,
    ) -> Option<T> {
        let text = self.text(name, notes)?;
        word(name, &text, notes)
    }

    pub(crate) fn needed_word<T: DeserializeOwned>(
        &mut self,
        name: &'static str,
        why: &str,
        notes: &mut Notes,
    ) -> Option<T> {
        let text = self.needed(name, why, notes)?;
        word(name, &text, notes)
    }

    pub(crate) fn words<T: DeserializeOwned>(
        &mut self,
        name: &'static str,
        notes: &mut Notes,
    ) -> Option<Vec<T>> {
        let given = self.list(name, notes)?.len();
        let texts = self.texts(name, notes)?;
        let read: Vec<Option<T>> = texts.iter().map(|t| word(name, t, notes)).collect();
        // A shorter list would be blamed for what the wrong word left out.
        if read.len() < given {
            return None;
        }
        read.into_iter().collect()
    }

    /// Where a field stands, or the table when it isn't there.
    pub(crate) fn place(&self, path: &str) -> Range<usize> {
        let (name, rest) = path.split_once('.').unwrap_or((path, ""));
        self.fields
            .get(name)
            .map_or_else(|| self.at.clone(), |value| locate(value, rest))
    }

    /// Whether a field is `[]`, not a list whose items were all refused.
    pub(crate) fn is_empty_list(&self, name: &str) -> bool {
        self.fields
            .get(name)
            .and_then(|value| value.get_ref().as_array())
            .is_some_and(|items| items.is_empty())
    }

    /// Every name in a section, also of an entry that can't be read, so that what refers to it
    /// isn't refused as well.
    pub(crate) fn names(&self, section: &str) -> Vec<&'t str> {
        let entries = self
            .fields
            .get(section)
            .and_then(|value| value.get_ref().as_table());
        entries.map_or_else(Vec::new, |entries| {
            entries.keys().map(|key| &**key.get_ref()).collect()
        })
    }

    /// The tables of a section in the order of the file, each under a name people can read.
    pub(crate) fn entries(
        &mut self,
        section: &'static str,
        what: &'static str,
        notes: &mut Notes,
    ) -> Vec<Entry<'t, 'i>> {
        let Some(value) = self.get(section) else {
            return Vec::new();
        };
        let DeValue::Table(tables) = value.get_ref() else {
            notes.error(
                &value.span(),
                format!(
                    "`{section}` takes a table for each entry, such as `[gateway.{section}.example]`, not {}.",
                    kind(value.get_ref())
                ),
            );
            return Vec::new();
        };
        let mut entries = Vec::with_capacity(tables.len());
        for (key, value) in tables {
            let name = Text {
                value: key.get_ref().as_ref(),
                at: key.span(),
            };
            check_name(&name, OWN_RULES.contains(&section), notes);
            if let Some(table) = Table::of(value, what, notes) {
                entries.push(Entry { name, table });
            }
        }
        entries.sort_by_key(|e| e.table.at.start);
        entries
    }

    /// Notes every field nobody asked for.
    pub(crate) fn finish(self, notes: &mut Notes) {
        for key in self.fields.keys() {
            let name: &str = key.get_ref().as_ref();
            if !self.asked.contains(&name) && !self.refused.contains(&name) {
                notes.error(&key.span(), unknown(name, self.what, &self.asked));
            }
        }
    }
}

fn check_name(name: &Text<'_>, own_rules: bool, notes: &mut Notes) {
    let length = name.value.chars().count();
    if name.value.starts_with("sk-") && length >= 20 {
        notes.error(
            &name.at,
            "This name looks like a key; give the entry a name of its own, such as `shop`.",
        );
        return;
    }
    if own_rules {
        return;
    }
    if name.value.trim() != name.value || !(1..=MAX_NAME).contains(&length) {
        notes.error(
            &name.at,
            "A name has 1 to 100 characters and no space at either end.",
        );
    } else if name.value.chars().any(hidden) {
        notes.error(
            &name.at,
            "A name can't contain line breaks or invisible characters.",
        );
    }
}

pub(crate) fn unknown(name: &str, what: &str, known: &[&str]) -> String {
    let subject = shown(name).unwrap_or_else(|| "This".to_owned());
    match nearest(name, known.iter().copied()) {
        Some(near) => {
            format!("{subject} isn't a setting of {what}; did you mean `{near}`?")
        }
        None if known.len() <= MAX_LISTED => {
            let names: Vec<String> = known.iter().map(|n| format!("`{n}`")).collect();
            format!(
                "{subject} isn't a setting of {what}; it has {}.",
                names.join(", ")
            )
        }
        None => format!("{subject} isn't a setting of {what}."),
    }
}

/// The name someone most likely meant: a slip of the pen, or a part of it such as `networks` for
/// `allowed_networks`.
pub(crate) fn nearest<'n>(name: &str, known: impl Iterator<Item = &'n str>) -> Option<&'n str> {
    let length = name.chars().count();
    if !(2..=MAX_NAME).contains(&length) {
        return None;
    }
    let slips = (length / 3).clamp(1, 2);
    let mut part = None;
    let mut best: Option<(usize, &'n str)> = None;
    for candidate in known.filter(|c| shown(c).is_some()) {
        let away = distance(name, candidate);
        if away <= slips && best.is_none_or(|(b, _)| away < b) {
            best = Some((away, candidate));
        }
        if part.is_none() && candidate.split('_').any(|p| p == name) {
            part = Some(candidate);
        }
    }
    best.map(|(_, candidate)| candidate).or(part)
}

// Levenshtein's distance, one row of its table at a time.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.chars().count()).collect();
    for (i, from) in a.chars().enumerate() {
        let mut diagonal = i;
        let mut left = i + 1;
        let mut next = vec![left];
        for (to, above) in b.chars().zip(row.iter().copied().skip(1)) {
            let here = (diagonal + usize::from(from != to))
                .min(left + 1)
                .min(above + 1);
            next.push(here);
            diagonal = above;
            left = here;
        }
        row = next;
    }
    row.last().copied().unwrap_or(0)
}

pub(crate) fn whole(value: &DeValue<'_>) -> Option<i64> {
    let DeValue::Integer(n) = value else {
        return None;
    };
    i64::from_str_radix(n.as_str(), n.radix()).ok()
}

/// Which words a type takes, as its own `Deserialize` tells them, so they are listed nowhere else.
#[derive(Debug)]
pub(crate) struct Refused(&'static [&'static str]);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&listed(self.0))
    }
}

impl std::error::Error for Refused {}

impl serde::de::Error for Refused {
    fn custom<T: fmt::Display>(_: T) -> Refused {
        Refused(&[])
    }

    fn unknown_variant(_: &str, expected: &'static [&'static str]) -> Refused {
        Refused(expected)
    }
}

fn word<T: DeserializeOwned>(name: &str, text: &Text<'_>, notes: &mut Notes) -> Option<T> {
    match T::deserialize(StrDeserializer::<Refused>::new(text.value)) {
        Ok(read) => Some(read),
        Err(Refused(words)) => {
            not_one_of(name, text, words, notes);
            None
        }
    }
}

pub(crate) fn not_one_of(name: &str, text: &Text<'_>, words: &[&str], notes: &mut Notes) {
    let message = match shown(text.value) {
        Some(given) => format!("`{name}` can't be {given}; it takes {}.", listed(words)),
        None => format!("`{name}` takes {}.", listed(words)),
    };
    notes.error(&text.at, message);
}

/// The value as JSON, which the types of the Platform API are read from.
pub(crate) fn json(value: &Value<'_>, notes: &mut Notes) -> Option<serde_json::Value> {
    nested(value, 0, notes)
}

fn nested(value: &Value<'_>, depth: usize, notes: &mut Notes) -> Option<serde_json::Value> {
    if depth > MAX_NESTING {
        notes.error(&value.span(), "Nothing in the file nests this deep.");
        return None;
    }
    Some(match value.get_ref() {
        DeValue::String(text) => serde_json::Value::String((**text).to_owned()),
        DeValue::Boolean(flag) => serde_json::Value::Bool(*flag),
        DeValue::Datetime(at) => serde_json::Value::String(at.to_string()),
        DeValue::Integer(_) => match whole(value.get_ref()) {
            Some(n) => serde_json::Value::from(n),
            None => {
                notes.error(&value.span(), "This number is too large.");
                return None;
            }
        },
        DeValue::Float(_) => {
            notes.error(&value.span(), FRACTION);
            return None;
        }
        DeValue::Array(items) => {
            let read: Vec<Option<serde_json::Value>> = items
                .iter()
                .map(|item| nested(item, depth + 1, notes))
                .collect();
            serde_json::Value::Array(read.into_iter().collect::<Option<_>>()?)
        }
        DeValue::Table(fields) => {
            let read: Vec<Option<(String, serde_json::Value)>> = fields
                .iter()
                .map(|(key, field)| {
                    let name: &str = key.get_ref().as_ref();
                    nested(field, depth + 1, notes).map(|v| (name.to_owned(), v))
                })
                .collect();
            serde_json::Value::Object(read.into_iter().collect::<Option<_>>()?)
        }
    })
}

pub(crate) const FRACTION: &str =
    "Write a fraction in quotes, such as `\"0.25\"`, so that it stays exact.";

/// `message` without the texts of `value` that could be a key, for messages that repeat a value.
pub(crate) fn scrubbed(message: String, value: &Value<'_>) -> String {
    let mut texts = Vec::new();
    collect(value.get_ref(), 0, &mut texts);
    texts
        .into_iter()
        .filter(|text| !text.is_empty() && shown(text).is_none())
        .fold(message, |said, text| {
            said.replace(&format!("`{text}`"), "This value")
                .replace(text, "…")
        })
}

fn collect<'t>(value: &'t DeValue<'_>, depth: usize, texts: &mut Vec<&'t str>) {
    match value {
        DeValue::String(text) => texts.push(text),
        DeValue::Array(items) if depth <= MAX_NESTING => {
            for item in items {
                collect(item.get_ref(), depth + 1, texts);
            }
        }
        DeValue::Table(fields) if depth <= MAX_NESTING => {
            for (key, field) in fields {
                texts.push(key.get_ref());
                collect(field.get_ref(), depth + 1, texts);
            }
        }
        _ => {}
    }
}

/// Where a path such as `route.branches.1.weight` leads in `value`, as far as the file has it.
pub(crate) fn locate(value: &Value<'_>, path: &str) -> Range<usize> {
    let mut here = value;
    for step in path.split('.') {
        let next = match here.get_ref() {
            DeValue::Table(fields) => fields.get(step),
            DeValue::Array(items) => step.parse::<usize>().ok().and_then(|i| items.get(i)),
            _ => None,
        };
        match next {
            Some(found) => here = found,
            None => break,
        }
    }
    here.span()
}

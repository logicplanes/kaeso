//! What Kaeso's maintainers announce: the signed documents update.kaeso.app lists, read and checked.
//!
//! Their own tool writes and signs them, the update service keeps and serves them, and every gateway
//! checks them itself: neither the service nor a mirror is believed. The rules are the same in all
//! three, tested against one file of examples (`tests/fixtures/announcements.json`).

use std::collections::BTreeSet;

use kaeso_crypto::signature::{self, Algorithm, PublicKey, SignatureError};
use semver::Version;
use serde::{Deserialize, Deserializer, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Stands before every signed document, so no other signature of Kaeso's can pass for one.
pub const SIGNED_PREFIX: &str = "kaeso-announcement\n";
pub const SCHEMA: u32 = 1;
/// The update service keeps its list below this by the limits of what it takes.
pub const MAX_LIST_BYTES: usize = 1 << 20;
pub const MAX_LISTED: usize = 25;
pub const MAX_DOCUMENT_BYTES: usize = 64 * 1024;
pub const MAX_PICTURE_BYTES: u32 = 512 * 1024;
const MAX_PICTURE_SIDE: u32 = 2000;
const MAX_PICTURES: usize = 6;
const MAX_TITLE: usize = 90;
const MAX_TEXT: usize = 6000;
const MAX_DESCRIPTION: usize = 300;
const MAX_BUTTON: usize = 32;
const MAX_URL: usize = 500;
const MAX_DAYS: i64 = 90;

// The keys announcements are signed with, in the key list form of `release-keys.txt`, and never one
// of those: a pair in use and a spare whose private half is offline.
const KEYS: &str = include_str!("../data/announcement-keys.txt");

pub fn built_in_keys() -> Vec<PublicKey> {
    KEYS.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| PublicKey::parse(l).ok())
        .collect()
}

#[derive(Clone, Debug, Deserialize)]
pub struct List {
    pub announcements: Vec<Signed>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Signed {
    pub document: String,
    pub signature: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    German,
    Chinese,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub title: String,
    /// Markdown; a picture stands between empty lines as `![description](picture:<sha256>)`.
    pub text: String,
    /// What the large picture shows.
    #[serde(deserialize_with = "present")]
    pub picture: Option<String>,
    #[serde(deserialize_with = "present")]
    pub button: Option<Button>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllWords {
    pub en: Words,
    pub de: Words,
    #[serde(rename = "zh-CN")]
    pub zh_cn: Words,
}

impl AllWords {
    pub fn of(&self, language: Language) -> &Words {
        match language {
            Language::English => &self.en,
            Language::German => &self.de,
            Language::Chinese => &self.zh_cn,
        }
    }

    fn each(&self) -> [&Words; 3] {
        [&self.en, &self.de, &self.zh_cn]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub sha256: String,
    #[serde(rename = "type")]
    pub content_type: String,
    pub bytes: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Announcement {
    schema: u32,
    kind: String,
    pub id: String,
    #[serde(with = "moment")]
    pub from: OffsetDateTime,
    #[serde(with = "moment")]
    pub until: OffsetDateTime,
    pub from_version: Version,
    #[serde(deserialize_with = "present")]
    pub picture: Option<String>,
    pub pictures: Vec<Picture>,
    pub words: AllWords,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Withdrawal {
    schema: u32,
    kind: String,
    pub id: String,
    #[serde(with = "moment")]
    pub until: OffsetDateTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Document {
    Announcement(Box<Announcement>),
    Withdrawal(Withdrawal),
}

impl Document {
    pub fn id(&self) -> &str {
        match self {
            Document::Announcement(a) => &a.id,
            Document::Withdrawal(w) => &w.id,
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("{0}")]
    Signature(#[from] SignatureError),
    #[error("it is of a kind this version doesn't know")]
    Later,
    #[error("it doesn't parse: {0}")]
    Parse(String),
    #[error("{0}")]
    Rule(&'static str),
}

/// Reads one entry of the list. The signature comes first: nothing in an unsigned text is looked at.
pub fn open(signed: &Signed, keys: &[PublicKey]) -> Result<Document, Refused> {
    let line = signature::parse_line(&signed.signature)?;
    let message = [SIGNED_PREFIX.as_bytes(), signed.document.as_bytes()].concat();
    let verified = signature::verify(&message, &line, keys)?;
    // Also where a key list holds only one of the two under an id.
    for algorithm in Algorithm::ALL {
        if !verified.algorithms.contains(&algorithm) {
            return Err(SignatureError::Incomplete(verified.key_id, algorithm).into());
        }
    }
    read(&signed.document)
}

/// Whether an install that runs `running` shows what is meant for `from` and later. A release
/// candidate shows what is meant for its release.
pub fn is_for(from: &str, running: &Version) -> bool {
    let release = Version::new(running.major, running.minor, running.patch);
    Version::parse(from).is_ok_and(|from| from <= release)
}

#[derive(Deserialize)]
struct Kind {
    schema: u32,
    kind: String,
}

/// The document alone, by its rules. `open` is what a gateway calls.
pub fn read(document: &str) -> Result<Document, Refused> {
    if document.len() > MAX_DOCUMENT_BYTES {
        return Err(Refused::Rule("it is larger than 64 KiB"));
    }
    if !document.starts_with('{') || !document.ends_with('}') {
        return Err(Refused::Rule("there is something around it"));
    }
    let parse = |e: serde_json::Error| Refused::Parse(e.to_string());
    let kind: Kind = serde_json::from_str(document).map_err(parse)?;
    if kind.schema != SCHEMA {
        return Err(Refused::Later);
    }
    match kind.kind.as_str() {
        "announcement" => {
            let a: Announcement = serde_json::from_str(document).map_err(parse)?;
            check(&a).map_err(Refused::Rule)?;
            Ok(Document::Announcement(Box::new(a)))
        }
        "withdrawal" => {
            let w: Withdrawal = serde_json::from_str(document).map_err(parse)?;
            is_id(&w.id).map_err(Refused::Rule)?;
            Ok(Document::Withdrawal(w))
        }
        _ => Err(Refused::Later),
    }
}

// An `Option` field that is missing is an error like any other: only `null` says there is none.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

mod moment {
    use super::{Deserialize, Deserializer, OffsetDateTime, Rfc3339};

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<OffsetDateTime, D::Error> {
        let text = String::deserialize(d)?;
        // Seconds in UTC and nothing else, as they are written.
        let shape = text.len() == "2027-01-02T08:00:00Z".len()
            && text.get(10..11) == Some("T")
            && text.ends_with('Z')
            && !text.ends_with(":60Z");
        if !shape {
            return Err(serde::de::Error::custom(
                "a time must be one such as 2027-01-02T08:00:00Z",
            ));
        }
        OffsetDateTime::parse(&text, &Rfc3339).map_err(serde::de::Error::custom)
    }
}

type Rule = Result<(), &'static str>;

fn rule(holds: bool, says: &'static str) -> Rule {
    if holds { Ok(()) } else { Err(says) }
}

fn is_id(id: &str) -> Rule {
    let dashes = [8, 13, 18, 23];
    let holds = id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if dashes.contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        });
    rule(holds, "its id is not a UUID in lower case")
}

pub fn is_sha256(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn check(a: &Announcement) -> Rule {
    is_id(&a.id)?;
    rule(a.until > a.from, "it ends before it begins")?;
    rule(
        a.until - a.from <= time::Duration::days(MAX_DAYS),
        "it shows for more than 90 days",
    )?;
    let v = &a.from_version;
    rule(
        [v.major, v.minor, v.patch].iter().all(|n| *n < 1_000_000) && v.build.is_empty(),
        "its version is none of Kaeso's",
    )?;
    rule(
        a.pictures.len() <= MAX_PICTURES,
        "it holds more than 6 pictures",
    )?;
    let mut held = BTreeSet::new();
    for p in &a.pictures {
        rule(is_sha256(&p.sha256), "a picture has no SHA-256")?;
        rule(
            ["image/png", "image/jpeg", "image/webp"].contains(&p.content_type.as_str()),
            "a picture is no PNG, JPEG or WebP",
        )?;
        let sides = 1..=MAX_PICTURE_SIDE;
        rule(
            (1..=MAX_PICTURE_BYTES).contains(&p.bytes)
                && sides.contains(&p.width)
                && sides.contains(&p.height),
            "a picture is too large",
        )?;
        rule(held.insert(p.sha256.as_str()), "it holds a picture twice")?;
    }
    let mut shown = BTreeSet::new();
    if let Some(large) = a.picture.as_deref() {
        rule(
            held.contains(large),
            "its large picture is not among its pictures",
        )?;
        shown.insert(large);
    }
    let buttons = a.words.each().iter().filter(|w| w.button.is_some()).count();
    rule(
        buttons == 0 || buttons == 3,
        "it has a button in some languages only",
    )?;
    for w in a.words.each() {
        line(&w.title, MAX_TITLE)?;
        text(&w.text, &held, &mut shown)?;
        rule(
            w.picture.is_some() == a.picture.is_some(),
            "a picture and its description don't go together",
        )?;
        if let Some(description) = &w.picture {
            line(description, MAX_DESCRIPTION)?;
        }
        if let Some(button) = &w.button {
            line(&button.label, MAX_BUTTON)?;
            link(&button.url)?;
        }
    }
    rule(shown == held, "it holds a picture it doesn't show")
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

// Control characters, line breaks no editor shows, and marks that turn the direction of reading.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn shows_something(c: char) -> bool {
    !is_space(c)
        && !is_hidden(c)
        && !matches!(c, '\u{ad}' | '\u{180e}' | '\u{200b}'..='\u{200d}' | '\u{2060}'..='\u{2065}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0000}'..='\u{e0fff}')
}

fn is_trimmed(value: &str) -> bool {
    !value.is_empty() && !value.starts_with(is_space) && !value.ends_with(is_space)
}

fn line(value: &str, max: usize) -> Rule {
    rule(is_trimmed(value), "a text is empty or has space around it")?;
    rule(value.chars().count() <= max, "a text is too long")?;
    rule(
        !value.contains(is_hidden),
        "a text holds a hidden character",
    )?;
    rule(value.contains(shows_something), "a text shows nothing")
}

fn link(url: &str) -> Rule {
    const SAYS: &str = "a link is no plain https address";
    line(url, MAX_URL)?;
    let rest = url.strip_prefix("https://").ok_or(SAYS)?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    let plain_host = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    let plain_port =
        port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()));
    let plain_path = !path.contains(|c: char| {
        is_space(c) || matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}')
    });
    rule(plain_host && plain_port && plain_path, SAYS)?;
    // What a browser opens is what is written: no number for a host, nothing it would rewrite.
    let same = url::Url::parse(url).is_ok_and(|u| u.host_str() == Some(host));
    rule(same, SAYS)
}

fn picture_line(row: &str) -> Option<(&str, &str)> {
    let (description, rest) = row.strip_prefix("![")?.split_once("](picture:")?;
    let hash = rest.strip_suffix(')')?;
    (!description.is_empty() && !description.contains(['[', ']']) && is_sha256(hash))
        .then_some((description, hash))
}

fn text<'a>(value: &'a str, held: &BTreeSet<&str>, shown: &mut BTreeSet<&'a str>) -> Rule {
    rule(is_trimmed(value), "a text is empty or has space around it")?;
    rule(value.chars().count() <= MAX_TEXT, "a text is too long")?;
    let rows: Vec<&str> = value.split('\n').collect();
    let is_empty = |i: Option<usize>| i.and_then(|i| rows.get(i)).is_none_or(|r| r.is_empty());
    for (i, row) in rows.iter().copied().enumerate() {
        rule(!row.contains(is_hidden), "a text holds a hidden character")?;
        rule(!holds_html(row), "a text holds HTML")?;
        rule(!holds_reference(row), "a text holds a character reference")?;
        rule(!nests_deep(row), "a text nests lists or quotes too deep")?;
        rule(
            !row.contains("```") && !row.contains("~~~"),
            "a text holds a block of code",
        )?;
        let alone = is_empty(i.checked_sub(1)) && is_empty(i.checked_add(1));
        if let Some((description, hash)) = picture_line(row).filter(|_| alone) {
            line(description, MAX_DESCRIPTION)?;
            rule(
                !description.contains(['`', '\\']),
                "a picture's description holds a mark of Markdown",
            )?;
            rule(
                held.contains(hash),
                "a text shows a picture it doesn't hold",
            )?;
            shown.insert(hash);
            continue;
        }
        rule(
            !row.contains("!["),
            "a text holds a picture that isn't one of its own, between empty lines",
        )?;
        rule(!row.contains("]:"), "a text holds a link by reference")?;
        rule(
            !["\\[", "\\]", "\\(", "\\)"].iter().any(|b| row.contains(b)),
            "a text holds a bracket behind a backslash",
        )?;
        let rest = without_links(row)?;
        rule(
            !rest.contains("]("),
            "a text holds a link that isn't complete",
        )?;
        rule(!holds_address(&rest), "a text holds a bare address")?;
    }
    Ok(())
}

fn holds_html(row: &str) -> bool {
    row.split('<').skip(1).any(|behind| {
        behind.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
    })
}

fn holds_reference(row: &str) -> bool {
    row.split('&').skip(1).any(|behind| {
        behind.starts_with('#')
            || (behind.starts_with(|c: char| c.is_ascii_alphabetic())
                && behind
                    .trim_start_matches(|c: char| c.is_ascii_alphanumeric())
                    .starts_with(';'))
    })
}

fn nests_deep(row: &str) -> bool {
    let mut rest = row;
    for _ in 0..4 {
        rest = rest.trim_start_matches(is_space);
        if let Some(behind) = rest.strip_prefix('>') {
            rest = behind;
            continue;
        }
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let behind = if digits == 0 {
            rest.strip_prefix(['-', '*', '+'])
        } else {
            rest.get(digits..)
                .filter(|_| digits <= 9)
                .and_then(|r| r.strip_prefix(['.', ')']))
        };
        match behind {
            Some(behind) if behind.starts_with(is_space) => rest = behind,
            _ => return false,
        }
    }
    true
}

// The row without its `[words](https://…)`, each of which must lead to a plain https address.
fn without_links(row: &str) -> Result<String, &'static str> {
    let mut out = String::with_capacity(row.len());
    let mut rest = row;
    while let Some(at) = rest.find('[') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let inside = from.get(1..).unwrap_or_default();
        let link_here = inside.split_once(']').and_then(|(words, behind)| {
            let (target, after) = behind.strip_prefix('(')?.split_once(')')?;
            (!words.is_empty() && !words.contains('[') && !target.contains('('))
                .then_some((words, target, after))
        });
        match link_here {
            Some((words, target, after)) => {
                link(target)?;
                out.push(' ');
                out.push_str(words);
                out.push(' ');
                rest = after;
            }
            None => {
                out.push('[');
                rest = inside;
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn holds_address(row: &str) -> bool {
    let row = row.to_ascii_lowercase();
    let ends_in = |text: &str, f: fn(u8) -> bool| text.bytes().next_back().is_some_and(f);
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let scheme = row
        .match_indices("://")
        .any(|(i, _)| ends_in(row.get(..i).unwrap_or_default(), |b| b.is_ascii_lowercase()));
    let mail = row.match_indices('@').any(|(i, _)| {
        let before = row.get(..i).unwrap_or_default();
        let behind = row.get(i + 1..).unwrap_or_default();
        let named = ends_in(before, |b| {
            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-')
        }) && behind
            .bytes()
            .next()
            .is_some_and(|b| is_word(b) || b == b'-');
        let in_angles = before
            .rsplit_once('<')
            .is_some_and(|(_, part)| !part.contains(|c: char| is_space(c) || c == '>'));
        named || in_angles
    });
    scheme || row.contains("www.") || mail
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        document: String,
        #[serde(default)]
        signature: String,
        #[serde(default)]
        trusted: bool,
    }

    #[derive(Deserialize)]
    struct Cases {
        keys: String,
        signed: Vec<Case>,
        accepted: Vec<Case>,
        refused: Vec<Case>,
    }

    // The same file the update service tests against.
    fn cases() -> Cases {
        serde_json::from_str(include_str!("../tests/fixtures/announcements.json")).unwrap()
    }

    fn keys(list: &str) -> Vec<PublicKey> {
        list.split(',')
            .map(|k| PublicKey::parse(k).unwrap())
            .collect()
    }

    fn signed(case: &Case) -> Signed {
        Signed {
            document: case.document.clone(),
            signature: case.signature.clone(),
        }
    }

    #[test]
    fn every_built_in_key_parses_and_none_is_a_release_key() {
        let lines = KEYS.lines().filter(|l| !l.trim().is_empty()).count();
        let own = built_in_keys();
        assert_eq!(own.len(), lines);
        let ids: BTreeSet<&str> = own.iter().map(PublicKey::id).collect();
        assert_eq!(
            Vec::from_iter(ids),
            ["kaeso-announcements-2026", "kaeso-announcements-2026-spare"]
        );
        let release = crate::signature::built_in_keys();
        for k in &own {
            assert!(release.iter().all(|r| r.id() != k.id()), "{}", k.id());
            for algorithm in Algorithm::ALL {
                let of_it = |o: &&PublicKey| o.id() == k.id() && o.algorithm() == algorithm;
                assert_eq!(own.iter().filter(of_it).count(), 1, "{}", k.id());
            }
        }
        // Nor one under another name.
        let bytes = |l: &'static str| l.trim().rsplit(':').next().unwrap();
        for line in KEYS.lines().filter(|l| !l.trim().is_empty()) {
            assert!(!crate::signature::KEYS.contains(bytes(line)));
        }
    }

    // The examples are signed well, by a key of their own, which gets nowhere under the name of one of ours either.
    #[test]
    fn the_built_in_keys_take_nothing_another_key_signed() {
        let cases = cases();
        let own = built_in_keys();
        let theirs = keys(&cases.keys);
        for case in cases.signed.iter().filter(|c| c.trusted) {
            assert!(open(&signed(case), &theirs).is_ok(), "{}", case.name);
            assert!(open(&signed(case), &own).is_err(), "{}", case.name);
            for id in own.iter().map(PublicKey::id) {
                let mut renamed = signed(case);
                for key in &theirs {
                    renamed.signature = renamed.signature.replace(key.id(), id);
                }
                assert!(open(&renamed, &own).is_err(), "{} as {id}", case.name);
            }
        }
    }

    #[test]
    fn a_time_is_written_in_one_way() {
        let withdrawal = |until: &str| {
            read(&format!(
                r#"{{"schema":1,"kind":"withdrawal","id":"3f1c2b7e-5a44-4c1d-9a6e-0b8f2d7c9e10","until":"{until}"}}"#
            ))
        };
        assert!(withdrawal("2027-01-31T23:59:59Z").is_ok());
        for until in [
            "2027-01-31 23:59:59Z",
            "2027-01-31t23:59:59Z",
            "2027-01-31T23:59:60Z",
            "2027-01-31T23:59:59z",
            "2027-02-30T23:59:59Z",
        ] {
            assert!(withdrawal(until).is_err(), "{until}");
        }
    }

    #[test]
    fn a_document_is_taken_only_with_both_signatures_of_a_trusted_key() {
        let cases = cases();
        let trusted = keys(&cases.keys);
        for case in &cases.signed {
            let opened = open(&signed(case), &trusted);
            assert_eq!(opened.is_ok(), case.trusted, "{}: {opened:?}", case.name);
        }
        // A list that forgot one of the two keys lets nothing through with the other alone.
        for algorithm in Algorithm::ALL {
            let mut half = trusted.clone();
            half.retain(|k| k.algorithm() == algorithm);
            for case in &cases.signed {
                assert!(open(&signed(case), &half).is_err(), "{}", case.name);
            }
        }
        for case in &cases.signed {
            assert!(open(&signed(case), &[]).is_err(), "{}", case.name);
            assert!(open(&signed(case), &crate::signature::built_in_keys()).is_err());
        }
    }

    #[test]
    fn the_rules_are_the_ones_the_update_service_keeps() {
        let cases = cases();
        for case in &cases.accepted {
            let read = read(&case.document);
            assert!(read.is_ok(), "{}: {read:?}", case.name);
        }
        let taken: Vec<&str> = cases
            .refused
            .iter()
            .filter(|c| read(&c.document).is_ok())
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(taken, Vec::<&str>::new());
    }

    #[test]
    fn a_release_candidate_shows_what_is_meant_for_its_release() {
        let runs = |v: &str| Version::parse(v).unwrap();
        for (from, running, shows) in [
            ("40.5.0", "40.5.0", true),
            ("40.5.0", "40.5.0-rc.1", true),
            ("40.5.0-rc.2", "40.5.0-rc.1", true),
            ("40.5.0", "41.0.0", true),
            ("40.5.1", "40.5.0", false),
            ("40.5.0-rc.1", "40.4.9", false),
            ("latest", "40.5.0", false),
        ] {
            assert_eq!(is_for(from, &runs(running)), shows, "{from} on {running}");
        }
    }

    #[test]
    fn what_a_later_kaeso_announces_is_told_apart_from_what_is_wrong() {
        assert_eq!(
            read(r#"{"schema":2,"kind":"announcement","more":[]}"#),
            Err(Refused::Later)
        );
        assert_eq!(read(r#"{"schema":1,"kind":"poll"}"#), Err(Refused::Later));
        assert!(matches!(read("{}"), Err(Refused::Parse(_))));
        assert!(matches!(read(""), Err(Refused::Rule(_))));
    }
}

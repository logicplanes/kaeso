use std::collections::HashSet;

use super::*;

/// What clients really send, with near misses: the user agent, the client's id, its name, its
/// version.
const CORPUS: &str = include_str!("clients_corpus.tsv");

fn corpus() -> Vec<[&'static str; 4]> {
    CORPUS
        .lines()
        .skip(1)
        .map(|l| {
            let mut cells = l.split('\t');
            std::array::from_fn(|_| cells.next().unwrap())
        })
        .collect()
}

#[test]
fn every_user_agent_of_the_corpus_gets_its_client_name_and_version() {
    let mut wrong = Vec::new();
    for [ua, id, name, version] in corpus() {
        let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        let expected = ClientSeen {
            id: client_names().into_iter().find(|n| *n == id).unwrap(),
            name: some(name),
            version: some(version),
        };
        let seen = client_seen(ua, "api");
        assert_eq!(seen.id, client_of(ua, "api"), "{ua}");
        if seen != expected {
            wrong.push(format!("{ua}\n  is {seen:?}\n  not {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_client_of_the_table_stands_in_the_corpus() {
    let seen: HashSet<&str> = corpus().iter().map(|[_, id, ..]| *id).collect();
    let missing: Vec<&str> = client_names()
        .into_iter()
        .filter(|id| !seen.contains(id))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn a_request_kaeso_sends_itself_is_kaesos_and_an_app_without_a_user_agent_has_no_name() {
    for source in ["eval", "route"] {
        let seen = client_seen("", source);
        assert_eq!((seen.id, seen.name.as_deref()), ("kaeso", Some("Kaeso")));
        assert_eq!(client_of("curl/8.7.1", source), "curl");
    }
    for source in ["api", "playground", "observed", "batch"] {
        assert_eq!(client_seen("", source), ClientSeen::default());
    }
}

#[test]
fn the_table_holds_each_id_and_each_product_once_in_lowercase() {
    let ids = client_names();
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    let mut names = HashSet::new();
    for (name, id) in captured() {
        assert!(names.insert(name), "{name} stands for two clients");
        assert_eq!(name.to_ascii_lowercase(), name, "compared in lowercase");
        for text in [name, id] {
            assert!(
                !text.contains(['\'', '\\', '?', '(', ')', '[', '|', '*', '+']),
                "{text} stands in SQL and in the pattern as it is"
            );
        }
    }
    assert!(PATTERNS.is_some(), "both patterns compile");
}

#[test]
fn a_name_from_outside_is_cut_and_loses_the_characters_that_hide_or_reorder_text() {
    let named = |ua: &str| client_seen(ua, "api").name;
    assert_eq!(
        named("Stu\u{202e}dio\u{200b}\u{7}/1.0").as_deref(),
        Some("Studio")
    );
    assert_eq!(named("\u{202e}/1.0"), None);
    let long = named(&format!("{}/1.0", "x".repeat(500))).unwrap();
    assert_eq!(long.chars().count(), MAX_CLIENT_NAME);
    assert!(long.ends_with('…'));
    let version = client_seen(&format!("Studio/1{}", "0".repeat(500)), "api").version;
    assert_eq!(version.unwrap().chars().count(), MAX_CLIENT_VERSION);
    assert_eq!(named("<b>Studio</b>/1.0").as_deref(), Some("<b>Studio<"));
}

//! Every `kaeso api <method> <path>` people are shown is an operation of the Platform API.

use std::path::{Path, PathBuf};

use serde_json::Value;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
// Where people read such commands: the help and examples in every language, the documentation,
// the console and the plugins.
const PLACES: [&str; 5] = [
    "crates/kaeso-cli/src",
    "apps/docs/content",
    "apps/console/src",
    "plugins",
    "README.md",
];
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

fn document() -> Value {
    let text = std::fs::read_to_string(format!("{ROOT}/openapi.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn files(at: &Path, into: &mut Vec<PathBuf>) {
    if at.is_file() {
        let read = ["rs", "md", "ts", "tsx", "json"];
        if at.extension().is_some_and(|e| read.iter().any(|r| e == *r)) {
            into.push(at.to_owned());
        }
        return;
    }
    let entries = std::fs::read_dir(at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    for entry in entries {
        files(&entry.unwrap().path(), into);
    }
}

// The method and the path after each `kaeso api` in a text, or what stands there instead.
// Options may stand between `kaeso` and `api`, not after `api`.
fn named(text: &str) -> Vec<(String, String)> {
    // A string of the code that goes on in the next line.
    let joined = text.replace("\\\n", " ");
    let words: Vec<&str> = joined.split_whitespace().collect();
    let mut found = Vec::new();
    for (at, _) in words
        .iter()
        .enumerate()
        .filter(|(_, w)| w.ends_with("kaeso"))
    {
        let mut rest = &words[at + 1..];
        while let [option, after @ ..] = rest
            && option.starts_with('-')
        {
            let takes_value = matches!(*option, "-i" | "--instance");
            rest = after.get(usize::from(takes_value)..).unwrap_or_default();
        }
        let ["api", method, path, ..] = rest else {
            continue;
        };
        if method.starts_with('<') {
            continue;
        }
        let path = path
            .split(['`', '"', '\'', '<', '?', ',', ';', ')', '，', '；', '。'])
            .next()
            .unwrap_or_default();
        found.push((method.to_lowercase(), path.to_owned()));
    }
    found
}

// `ORG`, or an id with the prefix the parameter's ids have. A plain word is neither.
fn fills(part: &str, prefix: Option<&str>) -> bool {
    let placeholder = part.starts_with(|c: char| c.is_ascii_uppercase())
        && part
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '_' | '-'));
    let id = prefix.is_some_and(|prefix| {
        part.strip_prefix(prefix).is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '…')
        })
    });
    placeholder || id
}

// `org_` for a parameter whose ids are described as `^org_[0-9a-z]{26}$`.
fn prefix_of(document: &Value, operation: &Value, parameter: &str) -> Option<String> {
    let schema = operation
        .get("parameters")?
        .as_array()?
        .iter()
        .find(|p| p["in"] == "path" && p["name"] == parameter)?
        .get("schema")?;
    let schema = match schema.get("$ref").and_then(Value::as_str) {
        Some(at) => document.pointer(at.trim_start_matches('#'))?,
        None => schema,
    };
    let pattern = schema.get("pattern")?.as_str()?.strip_prefix('^')?;
    let (prefix, _) = pattern.split_once('[')?;
    prefix.ends_with('_').then(|| prefix.to_owned())
}

fn exists(document: &Value, method: &str, path: &str) -> bool {
    let asked: Vec<&str> = path.split('/').collect();
    let paths = document["paths"].as_object().unwrap();
    paths.iter().any(|(known, operations)| {
        let Some(known) = known.strip_prefix("/platform/v1/") else {
            return false;
        };
        let Some(operation) = operations.get(method) else {
            return false;
        };
        let known: Vec<&str> = known.split('/').collect();
        known.len() == asked.len()
            && known.iter().zip(&asked).all(|(known, asked)| {
                match known.strip_prefix('{').and_then(|k| k.strip_suffix('}')) {
                    Some(parameter) => {
                        fills(asked, prefix_of(document, operation, parameter).as_deref())
                    }
                    None => known == asked,
                }
            })
    })
}

#[test]
fn every_path_named_for_kaeso_api_is_an_operation_of_the_platform_api() {
    let document = document();
    let mut all = Vec::new();
    for place in PLACES {
        files(&Path::new(ROOT).join(place), &mut all);
    }
    // This file's own samples aren't shown to anyone.
    all.retain(|file| !file.ends_with("resources/api_paths.rs"));
    let mut wrong = Vec::new();
    let mut found = Vec::new();
    for file in &all {
        let text = std::fs::read_to_string(file).unwrap();
        let shown = file.strip_prefix(ROOT).unwrap_or(file).display();
        for (method, path) in named(&text) {
            if !METHODS.contains(&method.as_str()) || !exists(&document, &method, &path) {
                wrong.push(format!("{shown}: kaeso api {method} {path}"));
            }
            found.push(shown.to_string());
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A search that finds nothing would pass for ever.
    for place in [
        "examples.rs",
        "access.rs",
        "en/cli/reference.md",
        "de/cli/reference.md",
        "zh-CN/cli/reference.md",
    ] {
        assert!(
            found.iter().any(|f| f.replace('\\', "/").ends_with(place)),
            "nothing found in {place}"
        );
    }
}

#[test]
fn the_paths_in_the_help_of_kaeso_api_exist() {
    let document = document();
    let root = crate::cli::build();
    let help = root
        .find_subcommand("api")
        .and_then(|api| api.get_arguments().find(|a| a.get_id() == "path"))
        .and_then(|path| path.get_help())
        .unwrap()
        .to_string();
    for path in super::raw::PATHS {
        assert!(exists(&document, "get", path), "{path}");
        assert!(help.contains(path), "{help}");
    }
}

#[test]
fn a_word_never_passes_as_an_id() {
    let document = document();
    let known = |method: &str, path: &str| exists(&document, method, path);
    assert!(known("get", "me/keys"));
    assert!(known("get", "orgs/ORG/webhooks"));
    assert!(known("get", "orgs/org_01hw/webhooks/whk_01hw"));
    assert!(known("get", "orgs/ORG/webhooks/WEBHOOK"));
    assert!(!known("get", "orgs"));
    assert!(!known("get", "orgs/ORG/webhooks/kinds"));
    assert!(!known("get", "orgs/ORG/webhooks/org_01hw"));
    assert!(!known("get", "orgs/acme/webhooks"));
    assert!(!known("delete", "me/keys"));
}

#[test]
fn commands_are_found_in_code_and_in_prose() {
    let one = |text: &str| named(text).pop();
    let is = |method: &str, path: &str| Some((method.to_owned(), path.to_owned()));
    assert_eq!(one("`kaeso api GET me/a`，后文"), is("get", "me/a"));
    assert_eq!(
        one("run kaeso api \\\n    get me/b\nthen"),
        is("get", "me/b")
    );
    assert_eq!(one("#### `kaeso api <method> <path>`"), None);
    assert_eq!(
        one("kaeso --instance Example --json api get me/c"),
        is("get", "me/c")
    );
    assert_eq!(one("kaeso api get me/d?limit=5 lists"), is("get", "me/d"));
}

// The help names what a webhook can send, since no endpoint lists it.
#[test]
fn the_help_names_every_event_a_webhook_takes() {
    let document = document();
    let described = document
        .pointer("/components/schemas/WebhookCreate/properties/kinds/description")
        .and_then(Value::as_str)
        .unwrap();
    let events: Vec<&str> = described.split('`').skip(1).step_by(2).collect();
    assert!(events.len() >= 14, "{described}");
    assert_eq!(
        super::catalog::values::WEBHOOK_EVENTS
            .split(", ")
            .collect::<Vec<_>>(),
        events
    );
}

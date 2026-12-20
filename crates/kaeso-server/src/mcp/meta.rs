use serde_json::{Map, Value, json};

use super::stats;
use super::tools::{self, Tool};
use super::toolsets::{self, Chosen, TOOLSETS};
use crate::services::agents::Usable;

pub const SEARCH: &str = "search_tools";
pub const DESCRIBE: &str = "describe_tools";
pub const ENABLE: &str = "enable_toolsets";
pub const CALL: &str = "call_tool";
pub const ALL: [&str; 4] = [SEARCH, DESCRIBE, ENABLE, CALL];

const SEARCH_LIMIT: usize = 20;
const MAX_SEARCH_LIMIT: usize = 50;
const MAX_DESCRIBED: usize = 10;

fn toolset_names() -> Vec<&'static str> {
    TOOLSETS.iter().map(|t| t.name).collect()
}

fn toolset_list() -> String {
    TOOLSETS
        .iter()
        .map(|t| format!("`{}`: {}", t.name, t.summary))
        .collect::<Vec<_>>()
        .join("; ")
}

// The instructions say every Kaeso tool takes `agent_model`, so models send it here too; clients
// such as Gemini CLI refuse a call whose arguments the schema doesn't name.
fn agent_model() -> Value {
    json!({ "type": "string", "description": "The model family you are, as for every Kaeso tool; optional here." })
}

pub fn listings() -> Vec<Value> {
    let read = |title: &str| json!({ "title": title, "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false });
    vec![
        json!({
            "name": SEARCH,
            "title": "Search Kaeso's tools",
            "description": "Finds any Kaeso tool you may use by words, also the many your tool list doesn't show: say what you want to know or do, such as `rotate key`, `most common failures` or `eval results`. Look here before you decide Kaeso has no tool for something. Each hit names its toolset and whether it is listed; call one that isn't with `call_tool`, after `describe_tools` for its arguments. Leave `query` empty and pass `toolset` to see a whole toolset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Words to look for in tools' names, titles and descriptions." },
                    "toolset": { "type": "string", "enum": toolset_names(), "description": "Only tools of this toolset." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_SEARCH_LIMIT, "description": "How many tools to return, 20 by default." },
                    "agent_model": agent_model(),
                },
                "additionalProperties": false,
            },
            "annotations": read("Search Kaeso's tools"),
        }),
        json!({
            "name": DESCRIBE,
            "title": "Describe Kaeso's tools",
            "description": "Gives up to 10 tools' full descriptions and input schemas, listed or not, so you can call them with `call_tool`.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "names": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": MAX_DESCRIBED, "description": "Tool names, as `search_tools` returns them." },
                    "agent_model": agent_model(),
                },
                "required": ["names"],
                "additionalProperties": false,
            },
            "annotations": read("Describe Kaeso's tools"),
        }),
        json!({
            "name": ENABLE,
            "title": "Turn on Kaeso toolsets",
            "description": format!("Adds toolsets to your tool list, for this connection from now on. Clients that follow `notifications/tools/list_changed` show the new tools at once; in others, call them with `call_tool`. The core toolset is always on. Toolsets: {}.", toolset_list()),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "toolsets": { "type": "array", "items": { "type": "string", "enum": toolset_names() }, "minItems": 1, "description": "The toolsets to turn on." },
                    "agent_model": agent_model(),
                },
                "required": ["toolsets"],
                "additionalProperties": false,
            },
            "annotations": { "title": "Turn on Kaeso toolsets", "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        }),
        json!({
            "name": CALL,
            "title": "Call a Kaeso tool",
            "description": "Calls any Kaeso tool you may use by its name, listed or not, with its arguments as `describe_tools` shows them, `agent_model` among them. It answers as the tool does, with the same rights.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The tool's name." },
                    "arguments": { "type": "object", "additionalProperties": true, "description": "The tool's arguments." },
                    "agent_model": agent_model(),
                },
                "required": ["name", "arguments"],
                "additionalProperties": false,
            },
            "annotations": { "title": "Call a Kaeso tool", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false },
        }),
    ]
}

pub struct Catalogue<'a> {
    pub tools: Vec<&'a Tool>,
    pub stats: bool,
}

impl Catalogue<'_> {
    pub fn usable_by(usable: &Usable) -> Catalogue<'static> {
        Catalogue {
            tools: tools::catalogue()
                .all()
                .iter()
                .filter(|t| usable.contains(t.right))
                .collect(),
            stats: stats::usable(usable),
        }
    }

    pub fn listed(&self, chosen: &Chosen) -> Vec<Value> {
        let mut out: Vec<Value> = self
            .tools
            .iter()
            .filter(|t| chosen.lists(&t.name))
            .map(|t| t.listing())
            .collect();
        if self.stats {
            out.push(stats::listing());
        }
        out.extend(listings());
        out
    }

    fn entries(&self) -> impl Iterator<Item = (String, Value)> + '_ {
        let stats = self
            .stats
            .then(|| (stats::TOOL.to_owned(), stats::listing()));
        self.tools
            .iter()
            .map(|t| (t.name.clone(), t.listing()))
            .chain(stats)
    }

    pub fn search(&self, chosen: &Chosen, args: &Map<String, Value>) -> Value {
        let asked = words(
            args.get("query")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        // "right now" asks about time, not about rights, which tools name in `right`.
        let query: Vec<String> = asked
            .iter()
            .enumerate()
            .filter(|(i, w)| !(*w == "right" && asked.get(i + 1).is_some_and(|next| next == "now")))
            .map(|(_, w)| w.clone())
            .filter(|w| w.len() > 1 && !STOP_WORDS.contains(&w.as_str()))
            .collect();
        let toolset = args
            .get("toolset")
            .and_then(Value::as_str)
            .and_then(toolsets::named);
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .and_then(|l| usize::try_from(l).ok())
            .unwrap_or(SEARCH_LIMIT)
            .clamp(1, MAX_SEARCH_LIMIT);
        let mut hits: Vec<(usize, String, Value)> = self
            .entries()
            .filter(|(name, _)| toolset.is_none_or(|s| toolsets::of(name) == s))
            .filter_map(|(name, listing)| {
                let score = score(&query, &name, &listing);
                (query.is_empty() || score > 0).then_some((score, name, listing))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let total = hits.len();
        let tools: Vec<Value> = hits
            .into_iter()
            .take(limit)
            .map(|(_, name, listing)| {
                let hint = |h: &str| listing.pointer(&format!("/annotations/{h}")).cloned();
                json!({
                    "name": name,
                    "title": listing.get("title"),
                    "toolset": toolsets::of(&name),
                    "listed": chosen.lists(&name),
                    "read_only": hint("readOnlyHint"),
                    "destructive": hint("destructiveHint"),
                })
            })
            .collect();
        json!({ "tools": tools, "total": total })
    }

    pub fn describe(&self, args: &Map<String, Value>) -> Result<Value, String> {
        let names: Vec<&str> = args
            .get("names")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        if names.is_empty() || names.len() > MAX_DESCRIBED {
            return Err(format!("`names` takes 1 to {MAX_DESCRIBED} tool names"));
        }
        let mut found = Vec::new();
        let mut unknown = Vec::new();
        for name in names {
            let hit = if name == stats::TOOL && self.stats {
                Some(stats::listing())
            } else {
                tools::catalogue()
                    .get(name)
                    .filter(|t| self.tools.iter().any(|u| u.name == t.name))
                    .map(|t| {
                        let mut l = t.listing();
                        if let Some(o) = l.as_object_mut() {
                            o.insert("toolset".to_owned(), json!(toolsets::of(&t.name)));
                        }
                        l
                    })
            };
            match hit {
                Some(l) => found.push(l),
                None => unknown.push(name),
            }
        }
        Ok(json!({ "tools": found, "unknown": unknown }))
    }
}

// Words a question is phrased with rather than about; every description has some of them.
const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "any", "are", "at", "be", "by", "can", "do", "for", "how", "in", "is", "it",
    "its", "me", "my", "of", "on", "or", "the", "to", "what", "which", "who",
];

// Lowercase words, a trailing `s` dropped, so `keys` meets `key`.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            w.strip_suffix('s')
                .filter(|s| s.len() > 1)
                .unwrap_or(w)
                .to_owned()
        })
        .collect()
}

// Whole words only: `live` must not find every tool about deliveries.
fn score(query: &[String], name: &str, listing: &Value) -> usize {
    let text = |key: &str| words(listing.get(key).and_then(Value::as_str).unwrap_or_default());
    let name = words(&name.replace('_', " "));
    let title = text("title");
    let description = text("description");
    query
        .iter()
        .map(|w| {
            usize::from(name.contains(w)) * 4
                + usize::from(title.contains(w)) * 2
                + usize::from(description.contains(w))
        })
        .sum()
}

pub fn requested_toolsets(args: &Map<String, Value>) -> Result<Vec<&'static str>, String> {
    let asked: Vec<&str> = args
        .get("toolsets")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if asked.is_empty() {
        return Err("`toolsets` names at least one toolset".to_owned());
    }
    let mut out = Vec::new();
    for name in asked {
        match toolsets::named(name) {
            Some(n) => out.push(n),
            None => {
                return Err(format!(
                    "`{name}` is no toolset; choose from {}",
                    toolset_names().join(", ")
                ));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everything() -> Catalogue<'static> {
        Catalogue {
            tools: tools::catalogue().all().iter().collect(),
            stats: true,
        }
    }

    #[test]
    fn a_search_finds_tools_by_words_and_says_whether_they_are_listed() {
        let c = everything();
        let found = c.search(
            &Chosen::default(),
            json!({ "query": "rotate keys" }).as_object().unwrap(),
        );
        let first = &found["tools"][0];
        assert_eq!(first["name"], "post_project_key_rotate", "{found}");
        assert_eq!(first["toolset"], "keys");
        assert_eq!(first["listed"], false);
        for query in [
            "running requests",
            "live",
            "what is live right now",
            "requests in flight",
        ] {
            let found = c.search(
                &Chosen::default(),
                json!({ "query": query }).as_object().unwrap(),
            );
            assert_eq!(
                found["tools"][0]["name"], "get_project_logs_running",
                "{query}: {found}"
            );
            assert_eq!(found["tools"][0]["listed"], true, "{query}");
            assert_eq!(found["tools"][0]["toolset"], "core", "{query}");
        }
        let live = c.search(
            &Chosen::default(),
            json!({ "query": "live" }).as_object().unwrap(),
        );
        assert_eq!(
            live["total"], 1,
            "whole words only, so no deliveries: {live}"
        );
        let failures = c.search(
            &Chosen::default(),
            json!({ "query": "most common failures" })
                .as_object()
                .unwrap(),
        );
        assert_eq!(failures["tools"][0]["name"], "get_project_logs_errors");
        assert_eq!(failures["tools"][0]["listed"], false);
        let rights = c.search(
            &Chosen::default(),
            json!({ "query": "member rights" }).as_object().unwrap(),
        );
        assert_eq!(
            rights["tools"][0]["name"], "get_org_member_rights",
            "only `right now` drops the word: {rights}"
        );
        let whole = c.search(
            &Chosen::default(),
            json!({ "toolset": "prompts", "limit": 50 })
                .as_object()
                .unwrap(),
        );
        assert_eq!(whole["total"], whole["tools"].as_array().unwrap().len());
        assert!(
            whole["tools"]
                .as_array()
                .unwrap()
                .iter()
                .all(|t| t["toolset"] == "prompts")
        );
    }

    #[test]
    fn describe_gives_schemas_only_for_tools_the_agent_may_use() {
        let mut c = everything();
        c.tools.retain(|t| t.name != "delete_org");
        let d = c
            .describe(
                json!({ "names": ["get_project_logs_running", "delete_org", "show_usage_stats", "get_orgs_org"] })
                    .as_object()
                    .unwrap(),
            )
            .unwrap();
        let names: Vec<&str> = d["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["get_project_logs_running", "show_usage_stats"]);
        assert_eq!(d["tools"][0]["toolset"], "core");
        assert!(d["tools"][0]["inputSchema"]["properties"]["project"].is_object());
        assert_eq!(d["unknown"], json!(["delete_org", "get_orgs_org"]));
        assert!(
            c.describe(json!({ "names": [] }).as_object().unwrap())
                .is_err()
        );
    }

    #[test]
    fn the_default_list_is_the_core_and_the_meta_tools() {
        let listed = everything().listed(&Chosen::default());
        let names: Vec<&str> = listed.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names.len(),
            toolsets::CORE_TOOLS.len() + ALL.len(),
            "{names:?}"
        );
        for name in toolsets::CORE_TOOLS.iter().chain(ALL.iter()) {
            assert!(names.contains(name), "{name}");
        }
        let bytes = serde_json::to_string(&listed).unwrap().len();
        // 0.4 kB of it are the request log's agent protection rule, as a filter and in each entry, and 0.6 kB its
        // repository and branch filters. 0.45 kB are each entry's price source, price version and prices,
        // and a model's price source.
        assert!(bytes < 94_000, "the default list is {bytes} bytes");
        for meta in listings() {
            let schema = &meta["inputSchema"];
            assert_eq!(
                schema["properties"]["agent_model"]["type"], "string",
                "{meta}"
            );
            let required = schema["required"].as_array().cloned().unwrap_or_default();
            assert!(!required.contains(&json!("agent_model")), "{meta}");
        }
        let all = everything().listed(&Chosen::parse(["all"]));
        assert_eq!(all.len(), tools::catalogue().all().len() + 1 + ALL.len());
    }

    #[test]
    fn enabling_names_known_toolsets_only() {
        assert_eq!(
            requested_toolsets(
                json!({ "toolsets": ["logs", "keys", "logs"] })
                    .as_object()
                    .unwrap()
            ),
            Ok(vec!["keys", "logs"])
        );
        assert!(requested_toolsets(json!({ "toolsets": ["nope"] }).as_object().unwrap()).is_err());
        assert!(requested_toolsets(json!({}).as_object().unwrap()).is_err());
    }
}

use std::path::Path;

use indexmap::IndexMap;
use serde_json::value::RawValue;

use crate::Error;

/// A JSON value as a settings file holds it: objects keep their keys' order, and every other
/// value its exact text, so a setup changes nothing but what it sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Json {
    Object(IndexMap<String, Json>),
    Array(Vec<Json>),
    Scalar(String),
}

impl Json {
    pub(crate) fn object() -> Json {
        Json::Object(IndexMap::new())
    }

    pub(crate) fn string(s: &str) -> Json {
        Json::Scalar(serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_owned()))
    }

    /// The file's top-level object; an empty or missing file is an empty object.
    pub(crate) fn parse_file(bytes: Option<&[u8]>, path: &Path) -> Result<Json, Error> {
        let unreadable = || Error::Unreadable {
            path: path.to_owned(),
            format: "JSON",
        };
        let Some(bytes) = bytes else {
            return Ok(Json::object());
        };
        let text = std::str::from_utf8(bytes).map_err(|_| unreadable())?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.trim().is_empty() {
            return Ok(Json::object());
        }
        let raw: Box<RawValue> = serde_json::from_str(text).map_err(|_| {
            if has_comments(text) {
                Error::Unsupported {
                    path: path.to_owned(),
                }
            } else {
                unreadable()
            }
        })?;
        let json = Json::from_raw(&raw).ok_or_else(unreadable)?;
        match json {
            Json::Object(_) => Ok(json),
            _ => Err(unreadable()),
        }
    }

    fn from_raw(raw: &RawValue) -> Option<Json> {
        let text = raw.get().trim();
        match text.as_bytes().first()? {
            b'{' => {
                let map: IndexMap<String, Box<RawValue>> = serde_json::from_str(text).ok()?;
                map.into_iter()
                    .map(|(k, v)| Some((k, Json::from_raw(&v)?)))
                    .collect::<Option<IndexMap<_, _>>>()
                    .map(Json::Object)
            }
            b'[' => {
                let items: Vec<Box<RawValue>> = serde_json::from_str(text).ok()?;
                items
                    .iter()
                    .map(|v| Json::from_raw(v))
                    .collect::<Option<Vec<_>>>()
                    .map(Json::Array)
            }
            _ => Some(Json::Scalar(text.to_owned())),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(map) => map.get(key),
            _ => None,
        }
    }

    pub(crate) fn as_str(&self) -> Option<String> {
        match self {
            Json::Scalar(s) if s.starts_with('"') => serde_json::from_str(s).ok(),
            _ => None,
        }
    }

    /// The object at `key`, made an empty one first when it is missing or not an object.
    pub(crate) fn entry(&mut self, key: &str) -> &mut Json {
        if !matches!(self, Json::Object(_)) {
            *self = Json::object();
        }
        match self {
            Json::Object(map) => {
                let slot = map.entry(key.to_owned()).or_insert_with(Json::object);
                if !matches!(slot, Json::Object(_)) {
                    *slot = Json::object();
                }
                slot
            }
            other => other,
        }
    }

    pub(crate) fn set(&mut self, key: &str, value: Json) {
        if let Json::Object(map) = self {
            map.insert(key.to_owned(), value);
        }
    }

    /// Takes `key` out, keeping the other keys' order.
    pub(crate) fn remove(&mut self, key: &str) -> bool {
        match self {
            Json::Object(map) => map.shift_remove(key).is_some(),
            _ => false,
        }
    }

    pub(crate) fn is_empty_object(&self) -> bool {
        matches!(self, Json::Object(map) if map.is_empty())
    }

    /// As `JSON.stringify(value, null, 2)` writes it, with a final newline.
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = String::new();
        self.write(&mut out, 0);
        out.push('\n');
        out.into_bytes()
    }

    fn write(&self, out: &mut String, depth: usize) {
        let indent = |out: &mut String, depth: usize| {
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
        };
        match self {
            Json::Scalar(s) => out.push_str(s),
            Json::Object(map) if map.is_empty() => out.push_str("{}"),
            Json::Array(items) if items.is_empty() => out.push_str("[]"),
            Json::Object(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    indent(out, depth + 1);
                    out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".to_owned()));
                    out.push_str(": ");
                    v.write(out, depth + 1);
                }
                indent(out, depth);
                out.push('}');
            }
            Json::Array(items) => {
                out.push('[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    indent(out, depth + 1);
                    v.write(out, depth + 1);
                }
                indent(out, depth);
                out.push(']');
            }
        }
    }
}

// JSON with comments, as some tools take it (OpenCode's `opencode.jsonc`, VS Code's settings): a
// rewrite would lose the comments, so such a file is left to the person.
fn has_comments(text: &str) -> bool {
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
        } else if c == '/' && matches!(chars.peek(), Some('/' | '*')) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Json, Error> {
        Json::parse_file(Some(text.as_bytes()), Path::new("settings.json"))
    }

    #[test]
    fn a_rewrite_keeps_the_keys_order_and_every_value_as_written() {
        let text = "{\"zeta\": 1.50, \"alpha\": {\"b\": [1, 2e3, \"\\u00e9\"], \"a\": null}, \"permissions\": {}}";
        let mut json = parse(text).unwrap();
        json.entry("env").set(
            "ANTHROPIC_BASE_URL",
            Json::string("https://kaeso.example.com"),
        );
        assert_eq!(
            String::from_utf8(json.to_bytes()).unwrap(),
            "{\n  \"zeta\": 1.50,\n  \"alpha\": {\n    \"b\": [\n      1,\n      2e3,\n      \"\\u00e9\"\n    ],\n    \"a\": null\n  },\n  \"permissions\": {},\n  \"env\": {\n    \"ANTHROPIC_BASE_URL\": \"https://kaeso.example.com\"\n  }\n}\n"
        );
    }

    #[test]
    fn a_missing_or_empty_file_is_an_empty_object() {
        assert!(
            Json::parse_file(None, Path::new("x"))
                .unwrap()
                .is_empty_object()
        );
        assert!(parse(" \n").unwrap().is_empty_object());
        assert!(parse("\u{feff}{}").unwrap().is_empty_object());
    }

    #[test]
    fn files_that_are_not_a_json_object_are_left_alone() {
        assert!(matches!(parse("[1]"), Err(Error::Unreadable { .. })));
        assert!(matches!(parse("{\"a\": }"), Err(Error::Unreadable { .. })));
        assert!(matches!(
            parse("{\n  // the model\n  \"model\": \"x\"\n}"),
            Err(Error::Unsupported { .. })
        ));
        assert!(matches!(
            parse("{\"url\": \"https://example.com\" /* c */}"),
            Err(Error::Unsupported { .. })
        ));
        assert!(matches!(
            parse("{\"url\": \"https://example.com\""),
            Err(Error::Unreadable { .. })
        ));
    }

    #[test]
    fn removing_a_key_keeps_the_others_in_place() {
        let mut json = parse("{\"a\": 1, \"b\": 2, \"c\": 3}").unwrap();
        assert!(json.remove("b"));
        assert!(!json.remove("b"));
        assert_eq!(
            String::from_utf8(json.to_bytes()).unwrap(),
            "{\n  \"a\": 1,\n  \"c\": 3\n}\n"
        );
    }

    #[test]
    fn entry_replaces_a_value_that_is_not_an_object() {
        let mut json = parse("{\"env\": \"oops\"}").unwrap();
        json.entry("env").set("X", Json::string("1"));
        assert_eq!(
            json.get("env")
                .and_then(|e| e.get("X"))
                .and_then(Json::as_str)
                .as_deref(),
            Some("1")
        );
    }
}

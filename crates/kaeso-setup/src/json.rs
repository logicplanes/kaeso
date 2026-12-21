use std::path::{Path, PathBuf};

use jsonc_parser::ParseOptions;
use jsonc_parser::ast::{self, Value as Ast};
use jsonc_parser::cst::{CstArray, CstInputValue, CstNode, CstObject, CstRootNode};

use crate::{At, Error, Kind};

// The tools read their settings as JSON with comments and trailing commas (OpenCode's
// `opencode.jsonc`, Gemini CLI's `settings.json`); nothing looser, so a file with single quotes
// or a missing comma is one the tool can't read either.
fn options() -> ParseOptions {
    ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_loose_object_property_names: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    }
}

// A settings file as the person wrote it: a change touches only the members it sets, and every
// comment, blank line, indent, line ending and byte order mark stays where it was.
pub(crate) struct JsonFile {
    path: PathBuf,
    text: String,
    bom: bool,
    root: CstRootNode,
}

pub(crate) struct Obj<'f> {
    file: &'f JsonFile,
    keys: Vec<String>,
    node: CstObject,
}

impl JsonFile {
    pub(crate) fn parse(bytes: Option<&[u8]>, path: &Path) -> Result<JsonFile, Error> {
        let text = crate::text::decode(bytes, path)?;
        let (bom, text) = match text.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest.to_owned()),
            None => (false, text),
        };
        let root = CstRootNode::parse(&text, &options()).map_err(|e| Error::Unreadable {
            path: path.to_owned(),
            format: "JSON",
            at: Some(At {
                line: e.line_display(),
                column: e.column_display(),
            }),
        })?;
        let file = JsonFile {
            path: path.to_owned(),
            text,
            bom,
            root,
        };
        match file.root.value() {
            None | Some(CstNode::Container(jsonc_parser::cst::CstContainerNode::Object(_))) => {
                Ok(file)
            }
            Some(_) => Err(file.wrong_type(&[], Kind::Object)),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.root
            .object_value()
            .is_none_or(|o| o.properties().is_empty())
    }

    pub(crate) fn root(&self) -> Obj<'_> {
        Obj {
            file: self,
            keys: Vec::new(),
            node: self.root.object_value_or_set(),
        }
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut text = self.root.to_string();
        if self.text.trim().is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        let mut out = Vec::with_capacity(text.len() + 3);
        if self.bom {
            out.extend_from_slice("\u{feff}".as_bytes());
        }
        out.extend_from_slice(text.as_bytes());
        out
    }

    fn wrong_type(&self, keys: &[String], expected: Kind) -> Error {
        Error::WrongType {
            path: self.path.clone(),
            key: keys.join("."),
            expected,
            at: self.locate(keys, false),
        }
    }

    fn duplicate(&self, keys: &[String]) -> Error {
        Error::Duplicate {
            path: self.path.clone(),
            key: keys.join("."),
            at: self.locate(keys, true),
        }
    }

    // Where the member at `keys` starts in the file as read, or its second occurrence: only
    // for the message, so the original text is parsed again with positions.
    fn locate(&self, keys: &[String], second: bool) -> Option<At> {
        let parsed =
            jsonc_parser::parse_to_ast(&self.text, &Default::default(), &options()).ok()?;
        let mut value = parsed.value.as_ref()?;
        let mut start = value_range(value).start;
        for (i, key) in keys.iter().enumerate() {
            let Ast::Object(object) = value else {
                return None;
            };
            let mut named = object
                .properties
                .iter()
                .filter(|p| prop_name(p) == key.as_str());
            let last = i + 1 == keys.len();
            let prop = if last && second {
                named.nth(1)
            } else {
                named.next()
            }?;
            start = prop.range.start;
            value = &prop.value;
        }
        Some(crate::text::position(&self.text, start))
    }
}

fn prop_name<'a>(prop: &'a ast::ObjectProp<'_>) -> &'a str {
    match &prop.name {
        ast::ObjectPropName::String(s) => &s.value,
        ast::ObjectPropName::Word(w) => w.value,
    }
}

fn value_range(value: &Ast<'_>) -> jsonc_parser::common::Range {
    match value {
        Ast::StringLit(v) => v.range,
        Ast::NumberLit(v) => v.range,
        Ast::BooleanLit(v) => v.range,
        Ast::Object(v) => v.range,
        Ast::Array(v) => v.range,
        Ast::NullKeyword(v) => v.range,
    }
}

impl<'f> Obj<'f> {
    fn keys_with(&self, key: &str) -> Vec<String> {
        let mut keys = self.keys.clone();
        keys.push(key.to_owned());
        keys
    }

    // The one member called `key`. Tools read the last of several, so which one a change
    // should touch can't be told: such a file is left to the person.
    fn prop(&self, key: &str) -> Result<Option<jsonc_parser::cst::CstObjectProp>, Error> {
        let mut named = self
            .node
            .properties()
            .into_iter()
            .filter(|p| p.name().and_then(|n| n.decoded_value().ok()).as_deref() == Some(key));
        let first = named.next();
        if named.next().is_some() {
            return Err(self.file.duplicate(&self.keys_with(key)));
        }
        Ok(first)
    }

    // The object at `key`, added when it isn't there; a value of another type is the person's
    // and stays, so the change stops.
    pub(crate) fn object(&self, key: &str) -> Result<Obj<'f>, Error> {
        let keys = self.keys_with(key);
        let node = match self.prop(key)? {
            None => self
                .node
                .append(key, CstInputValue::Object(Vec::new()))
                .object_value()
                .ok_or_else(|| self.file.wrong_type(&keys, Kind::Object))?,
            Some(prop) => prop
                .object_value()
                .ok_or_else(|| self.file.wrong_type(&keys, Kind::Object))?,
        };
        Ok(Obj {
            file: self.file,
            keys,
            node,
        })
    }

    // The object at `key` when there is one, without adding it.
    pub(crate) fn existing_object(&self, key: &str) -> Result<Option<Obj<'f>>, Error> {
        let keys = self.keys_with(key);
        let Some(prop) = self.prop(key)? else {
            return Ok(None);
        };
        let node = prop
            .object_value()
            .ok_or_else(|| self.file.wrong_type(&keys, Kind::Object))?;
        Ok(Some(Obj {
            file: self.file,
            keys,
            node,
        }))
    }

    pub(crate) fn has(&self, key: &str) -> Result<bool, Error> {
        Ok(self.prop(key)?.is_some())
    }

    // The text of `key`: `None` when it is missing, an error when it holds another type.
    pub(crate) fn string(&self, key: &str) -> Result<Option<String>, Error> {
        let Some(prop) = self.prop(key)? else {
            return Ok(None);
        };
        prop.value()
            .and_then(|v| v.as_string_lit())
            .and_then(|s| s.decoded_value().ok())
            .map(Some)
            .ok_or_else(|| self.file.wrong_type(&self.keys_with(key), Kind::String))
    }

    // Sets `key` to a text, replacing a value of the same type where it stands; a value of
    // another type stays and the change stops.
    pub(crate) fn set_string(&self, key: &str, value: &str) -> Result<(), Error> {
        match self.prop(key)? {
            None => {
                self.node
                    .append(key, CstInputValue::String(value.to_owned()));
            }
            Some(prop) => {
                let current = prop.value().and_then(|v| v.as_string_lit());
                let Some(current) = current else {
                    return Err(self.file.wrong_type(&self.keys_with(key), Kind::String));
                };
                if current.decoded_value().ok().as_deref() != Some(value) {
                    prop.set_value(CstInputValue::String(value.to_owned()));
                }
            }
        }
        Ok(())
    }

    // Replaces whatever `key` holds with an object of texts, as for a value only Kaeso writes.
    pub(crate) fn set_object(
        &self,
        key: &str,
        members: Vec<(String, CstInputValue)>,
    ) -> Result<(), Error> {
        let value = CstInputValue::Object(members);
        match self.prop(key)? {
            None => {
                self.node.append(key, value);
            }
            Some(prop) => {
                if prop.object_value().is_none() {
                    return Err(self.file.wrong_type(&self.keys_with(key), Kind::Object));
                }
                prop.set_value(value);
            }
        }
        Ok(())
    }

    pub(crate) fn remove(&self, key: &str) -> Result<bool, Error> {
        Ok(match self.prop(key)? {
            Some(prop) => {
                prop.remove();
                true
            }
            None => false,
        })
    }

    pub(crate) fn array(&self, key: &str) -> Result<Option<Array>, Error> {
        let Some(prop) = self.prop(key)? else {
            return Ok(None);
        };
        prop.array_value()
            .map(|node| Some(Array { node }))
            .ok_or_else(|| self.file.wrong_type(&self.keys_with(key), Kind::Array))
    }
}

pub(crate) struct Array {
    node: CstArray,
}

impl Array {
    pub(crate) fn contains(&self, text: &str) -> bool {
        self.node.elements().iter().any(|e| is_text(e, text))
    }

    pub(crate) fn push(&self, text: &str) {
        self.node.append(CstInputValue::String(text.to_owned()));
    }

    pub(crate) fn remove_all(&self, text: &str) -> bool {
        let mut removed = false;
        for e in self.node.elements() {
            if is_text(&e, text) {
                e.remove();
                removed = true;
            }
        }
        removed
    }
}

fn is_text(node: &CstNode, text: &str) -> bool {
    node.as_string_lit()
        .and_then(|s| s.decoded_value().ok())
        .is_some_and(|v| v == text)
}

pub(crate) fn text(value: &str) -> CstInputValue {
    CstInputValue::String(value.to_owned())
}

// For a snippet or a check: the file's content as plain JSON, comments left out.
pub(crate) fn to_value(text: &str) -> Option<serde_json::Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() {
        return Some(serde_json::Value::Object(Default::default()));
    }
    jsonc_parser::parse_to_serde_value::<serde_json::Value>(text, &options()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<JsonFile, Error> {
        JsonFile::parse(Some(text.as_bytes()), Path::new("settings.json"))
    }

    fn set_url(text: &str) -> String {
        let file = parse(text).unwrap();
        file.root()
            .object("env")
            .unwrap()
            .set_string("ANTHROPIC_BASE_URL", "https://kaeso.example.com")
            .unwrap();
        String::from_utf8(file.to_bytes()).unwrap()
    }

    #[test]
    fn a_change_keeps_comments_order_indent_and_every_value_as_written() {
        assert_eq!(
            set_url(
                "{\n\t// the theme\n\t\"zeta\": 1.50,\n\t\"alpha\": {\"b\": [1, 2e3, \"\\u00e9\"]},\n\t\"env\": {\n\t\t\"A\": \"1\", /* mine */\n\t},\n}\n"
            ),
            "{\n\t// the theme\n\t\"zeta\": 1.50,\n\t\"alpha\": {\"b\": [1, 2e3, \"\\u00e9\"]},\n\t\"env\": {\n\t\t\"A\": \"1\", /* mine */\n\t\t\"ANTHROPIC_BASE_URL\": \"https://kaeso.example.com\",\n\t},\n}\n"
        );
    }

    #[test]
    fn a_file_with_windows_line_endings_and_a_byte_order_mark_keeps_both() {
        let out = set_url("\u{feff}{\r\n  \"theme\": \"dark\"\r\n}\r\n");
        assert!(out.starts_with('\u{feff}'), "{out:?}");
        assert!(!out.replace("\r\n", "").contains('\n'), "{out:?}");
        assert!(out.contains("\"ANTHROPIC_BASE_URL\""), "{out:?}");
    }

    #[test]
    fn a_missing_empty_or_comment_only_file_becomes_an_object() {
        for text in ["", " \n", "\u{feff}", "// nothing yet\n"] {
            let out = set_url(text);
            let value = to_value(&out).unwrap_or_else(|| panic!("{out:?}"));
            assert_eq!(
                value["env"]["ANTHROPIC_BASE_URL"], "https://kaeso.example.com",
                "{text:?} → {out:?}"
            );
            assert!(out.ends_with('\n'), "{out:?}");
        }
        assert!(set_url("// nothing yet\n").starts_with("// nothing yet"));
        assert!(JsonFile::parse(None, Path::new("x")).unwrap().is_empty());
    }

    #[test]
    fn a_file_no_tool_can_read_names_the_line_and_column() {
        let at = |text: &str| match parse(text) {
            Err(Error::Unreadable { at, .. }) => at,
            other => panic!("{text:?}: {:?}", other.err()),
        };
        assert_eq!(at("{\n  \"theme\": \n}"), Some(At { line: 3, column: 1 }));
        assert_eq!(at("{\"a\": 'single'}").map(|a| a.line), Some(1));
        assert_eq!(at("{\"a\": 1 \"b\": 2}").map(|a| a.line), Some(1));
        assert!(at("{\"url\": \"https://example.com\"").is_some());
        assert!(matches!(
            JsonFile::parse(Some(&[0x7b, 0xff, 0x7d]), Path::new("x")),
            Err(Error::Encoding { .. })
        ));
    }

    #[test]
    fn a_value_of_another_type_is_never_replaced() {
        match parse("[1, 2]") {
            Err(Error::WrongType {
                key, expected, at, ..
            }) => {
                assert_eq!((key.as_str(), expected), ("", Kind::Object));
                assert_eq!(at, Some(At { line: 1, column: 1 }));
            }
            other => panic!("{:?}", other.err()),
        }
        let file = parse("{\n  \"env\": \"oops\"\n}").unwrap();
        match file.root().object("env") {
            Err(Error::WrongType {
                key, expected, at, ..
            }) => {
                assert_eq!((key.as_str(), expected), ("env", Kind::Object));
                assert_eq!(at, Some(At { line: 2, column: 3 }));
            }
            other => panic!("{:?}", other.err()),
        }
        let file = parse("{\"apiKeyHelper\": [\"a\"]}").unwrap();
        assert!(matches!(
            file.root().set_string("apiKeyHelper", "x"),
            Err(Error::WrongType {
                expected: Kind::String,
                ..
            })
        ));
        assert!(matches!(file.root().array("apiKeyHelper"), Ok(Some(_))));
    }

    #[test]
    fn a_member_written_twice_is_left_to_the_person_with_the_second_ones_line() {
        let file =
            parse("{\n  \"env\": {},\n  \"theme\": 1,\n  \"env\": {\"A\": \"1\"}\n}").unwrap();
        match file.root().object("env") {
            Err(Error::Duplicate { key, at, .. }) => {
                assert_eq!(key, "env");
                assert_eq!(at, Some(At { line: 4, column: 3 }));
            }
            other => panic!("{:?}", other.err()),
        }
        assert!(file.root().has("theme").unwrap(), "others stay readable");
    }

    #[test]
    fn removing_a_member_keeps_the_others_in_place() {
        let file = parse("{\"a\": 1, \"b\": 2, \"c\": 3}").unwrap();
        assert!(file.root().remove("b").unwrap());
        assert!(!file.root().remove("b").unwrap());
        assert_eq!(
            to_value(&String::from_utf8(file.to_bytes()).unwrap()),
            Some(serde_json::json!({"a": 1, "c": 3}))
        );
    }

    #[test]
    fn texts_are_escaped_as_json_needs() {
        let file = parse("{}").unwrap();
        file.root()
            .set_string(
                "apiKeyHelper",
                "'C:/Program Files/Kaeso/kaeso.exe' \"x\\y\"",
            )
            .unwrap();
        let out = String::from_utf8(file.to_bytes()).unwrap();
        assert_eq!(
            to_value(&out).unwrap()["apiKeyHelper"],
            "'C:/Program Files/Kaeso/kaeso.exe' \"x\\y\""
        );
    }

    #[test]
    fn nesting_beyond_what_a_settings_file_needs_is_refused_not_followed() {
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        assert!(matches!(
            parse(&format!("{{\"a\": {deep}}}")),
            Err(Error::Unreadable { .. })
        ));
    }
}

use std::collections::BTreeMap;

use kaeso_kpp::{Block, GenerateRequest, Message, ReasoningEffort, Role};
use serde::{Deserialize, Serialize};

pub const NAME_MAX: usize = 64;
pub const LABEL_MAX: usize = 36;
pub const VARIABLE_MAX: usize = 64;
pub const DESCRIPTION_MAX: usize = 300;
pub const NOTE_MAX: usize = 300;
pub const MESSAGES_MAX: usize = 64;
pub const VARIABLES_MAX: usize = 64;
/// Text of all messages of one version together, in bytes.
pub const TEXT_MAX: usize = 128 * 1024;
pub const VALUE_MAX: usize = 64 * 1024;
pub const PROMPTS_MAX: i64 = 500;
pub const VERSIONS_MAX: i32 = 1_000;
pub const LABELS_MAX: i64 = 20;

/// The label a request gets when it names no version.
pub const PRODUCTION: &str = "production";
/// Always the highest version; never stored.
pub const LATEST: &str = "latest";

pub const EFFORTS: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max"];

fn slug(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

pub fn valid_name(s: &str) -> bool {
    slug(s, NAME_MAX)
}

pub fn valid_label(s: &str) -> bool {
    slug(s, LABEL_MAX)
}

pub fn valid_variable(s: &str) -> bool {
    let mut bytes = s.bytes();
    s.len() <= VARIABLE_MAX
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// A `{{name}}` at the start of `text`: the name and the length of the whole placeholder.
fn placeholder_at(text: &str) -> Option<(&str, usize)> {
    let rest = text.strip_prefix("{{")?;
    let end = rest.find("}}")?;
    let name = &rest[..end];
    valid_variable(name).then_some((name, end + 4))
}

/// The variables a text uses, each once, in the order they first appear.
pub fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    let mut i = 0;
    while let Some(at) = text[i..].find("{{") {
        let start = i + at;
        match placeholder_at(&text[start..]) {
            Some((name, len)) => {
                if !found.contains(&name) {
                    found.push(name);
                }
                i = start + len;
            }
            None => i = start + 1,
        }
    }
    found
}

/// Replaces every placeholder that has a value, in one pass: a value that holds `{{…}}` stays as
/// written.
pub fn render(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(at) = text[i..].find("{{") {
        let start = i + at;
        out.push_str(&text[i..start]);
        match placeholder_at(&text[start..]).and_then(|(name, len)| Some((value(name)?, len))) {
            Some((v, len)) => {
                out.push_str(&v);
                i = start + len;
            }
            None => {
                out.push('{');
                i = start + 1;
            }
        }
    }
    out.push_str(&text[i..]);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnRole {
    System,
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub role: TurnRole,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

/// What a version holds, as stored and as filled in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub messages: Vec<Turn>,
    pub variables: Vec<Variable>,
    pub settings: Settings,
}

/// Why a version can't be saved, with the field it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub param: String,
    pub message: &'static str,
}

fn invalid(param: impl Into<String>, message: &'static str) -> Invalid {
    Invalid {
        param: param.into(),
        message,
    }
}

impl Template {
    /// Checks a new version's parts and lists its variables in the order the messages use them,
    /// each with the default given for it.
    pub fn new(
        messages: Vec<Turn>,
        defaults: &[Variable],
        settings: Settings,
    ) -> Result<Template, Invalid> {
        if messages.is_empty() {
            return Err(invalid("messages", "A version needs at least one message."));
        }
        if messages.len() > MESSAGES_MAX {
            return Err(invalid("messages", "A version holds at most 64 messages."));
        }
        let mut turns = false;
        let mut bytes = 0usize;
        for (i, m) in messages.iter().enumerate() {
            if m.content.trim().is_empty() {
                return Err(invalid(
                    format!("messages[{i}].content"),
                    "A message needs some text.",
                ));
            }
            bytes += m.content.len();
            match m.role {
                TurnRole::System if turns => {
                    return Err(invalid(
                        format!("messages[{i}].role"),
                        "System messages come before the first user or assistant message.",
                    ));
                }
                TurnRole::System => {}
                TurnRole::User | TurnRole::Assistant => turns = true,
            }
        }
        if bytes > TEXT_MAX {
            return Err(invalid(
                "messages",
                "A version's messages hold at most 128 KiB of text.",
            ));
        }
        let mut used: Vec<&str> = Vec::new();
        for m in &messages {
            for name in placeholders(&m.content) {
                if !used.contains(&name) {
                    used.push(name);
                }
            }
        }
        if used.len() > VARIABLES_MAX {
            return Err(invalid("messages", "A version uses at most 64 variables."));
        }
        for (i, d) in defaults.iter().enumerate() {
            if !used.contains(&d.name.as_str()) {
                return Err(invalid(
                    format!("variables[{i}].name"),
                    "No message uses this variable; add it to a message or leave it out.",
                ));
            }
            if defaults.iter().take(i).any(|e| e.name == d.name) {
                return Err(invalid(
                    format!("variables[{i}].name"),
                    "Each variable is listed once.",
                ));
            }
            if d.default.as_ref().is_some_and(|v| v.len() > VALUE_MAX) {
                return Err(invalid(
                    format!("variables[{i}].default"),
                    "A default holds at most 64 KiB.",
                ));
            }
        }
        check_settings(&settings)?;
        let variables = used
            .into_iter()
            .map(|name| Variable {
                name: name.to_owned(),
                default: defaults
                    .iter()
                    .find(|d| d.name == name)
                    .and_then(|d| d.default.clone()),
            })
            .collect();
        Ok(Template {
            messages,
            variables,
            settings,
        })
    }

    /// Fills this version into a request: its system text before the request's own, its turns
    /// before the request's, and each setting the request leaves out.
    pub fn fill(&self, req: &mut GenerateRequest, values: &Values) -> Result<(), Unfilled> {
        let value = self.values(values)?;
        let text = |t: &str| Block::text(render(t, |name| value.get(name).cloned()));
        let mut system = Vec::new();
        let mut turns = Vec::new();
        for m in &self.messages {
            match m.role {
                TurnRole::System => system.push(text(&m.content)),
                TurnRole::User => turns.push(Message::new(Role::User, vec![text(&m.content)])),
                TurnRole::Assistant => {
                    turns.push(Message::new(Role::Assistant, vec![text(&m.content)]));
                }
            }
        }
        system.append(&mut req.system);
        req.system = system;
        turns.append(&mut req.messages);
        req.messages = turns;
        let s = &self.settings;
        if req.model.is_empty()
            && let Some(m) = &s.model
        {
            req.model.clone_from(m);
        }
        let sampling = &mut req.sampling;
        sampling.temperature = sampling.temperature.or(s.temperature);
        sampling.top_p = sampling.top_p.or(s.top_p);
        sampling.max_output_tokens = sampling.max_output_tokens.or(s.max_output_tokens);
        if let Some(effort) = &s.reasoning_effort
            && req.reasoning.as_ref().is_none_or(|r| r.effort.is_none())
        {
            let mut cfg = req.reasoning.take().unwrap_or_default();
            cfg.effort = Some(ReasoningEffort::from_wire(effort));
            req.reasoning = Some(cfg);
        }
        Ok(())
    }

    /// This version's messages with the values filled in, as an MCP client gets them.
    pub fn turns(&self, values: &Values) -> Result<Vec<Turn>, Unfilled> {
        let value = self.values(values)?;
        Ok(self
            .messages
            .iter()
            .map(|m| Turn {
                role: m.role,
                content: render(&m.content, |name| value.get(name).cloned()),
            })
            .collect())
    }

    fn values(&self, given: &Values) -> Result<BTreeMap<String, String>, Unfilled> {
        if let Some(name) = given
            .0
            .keys()
            .find(|n| !self.variables.iter().any(|v| &v.name == *n))
        {
            return Err(Unfilled::Unknown(name.clone()));
        }
        let mut out = BTreeMap::new();
        for v in &self.variables {
            let value = given
                .0
                .get(&v.name)
                .or(v.default.as_ref())
                .ok_or_else(|| Unfilled::Missing(v.name.clone()))?;
            out.insert(v.name.clone(), value.clone());
        }
        Ok(out)
    }
}

fn check_settings(s: &Settings) -> Result<(), Invalid> {
    if let Some(m) = &s.model
        && (m.trim().is_empty() || m.len() > 200)
    {
        return Err(invalid(
            "settings.model",
            "Name a model of up to 200 characters.",
        ));
    }
    if s.temperature.is_some_and(|t| !(0.0..=2.0).contains(&t)) {
        return Err(invalid(
            "settings.temperature",
            "`temperature` is a number from 0 to 2.",
        ));
    }
    if s.top_p.is_some_and(|t| !(t > 0.0 && t <= 1.0)) {
        return Err(invalid(
            "settings.top_p",
            "`top_p` is a number above 0 and at most 1.",
        ));
    }
    if s.max_output_tokens == Some(0) {
        return Err(invalid(
            "settings.max_output_tokens",
            "`max_output_tokens` is at least 1.",
        ));
    }
    if let Some(e) = &s.reasoning_effort
        && !EFFORTS.contains(&e.as_str())
    {
        return Err(invalid(
            "settings.reasoning_effort",
            "`reasoning_effort` is none, minimal, low, medium, high, xhigh or max.",
        ));
    }
    Ok(())
}

/// The values a request gives a prompt's variables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values(pub BTreeMap<String, String>);

/// Why a request's values don't fill a version in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfilled {
    /// A variable the version uses got no value and has no default.
    Missing(String),
    /// A value for a variable the version doesn't have.
    Unknown(String),
}

/// Why `kaeso-prompt-variables` or a Responses prompt's `variables` can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadValues {
    NotAnObject,
    /// The variable whose value isn't a string.
    NotAString(String),
    /// The variable whose value is longer than [`VALUE_MAX`].
    TooLong(String),
}

impl Values {
    /// Reads a JSON object of strings.
    pub fn parse(json: &str) -> Result<Values, BadValues> {
        let v: serde_json::Value =
            serde_json::from_str(json).map_err(|_| BadValues::NotAnObject)?;
        Values::of(&v)
    }

    pub fn of(v: &serde_json::Value) -> Result<Values, BadValues> {
        let serde_json::Value::Object(map) = v else {
            return Err(BadValues::NotAnObject);
        };
        let mut out = BTreeMap::new();
        for (name, value) in map {
            let serde_json::Value::String(s) = value else {
                return Err(BadValues::NotAString(name.clone()));
            };
            if s.len() > VALUE_MAX {
                return Err(BadValues::TooLong(name.clone()));
            }
            out.insert(name.clone(), s.clone());
        }
        Ok(Values(out))
    }
}

/// Which version of a prompt a request asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Version(i32),
    Label(String),
    Latest,
}

impl Default for Pick {
    fn default() -> Self {
        Pick::Label(PRODUCTION.to_owned())
    }
}

impl Pick {
    pub fn parse(s: &str) -> Option<Pick> {
        if s == LATEST {
            return Some(Pick::Latest);
        }
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
            return s.parse::<i32>().ok().filter(|n| *n >= 1).map(Pick::Version);
        }
        valid_label(s).then(|| Pick::Label(s.to_owned()))
    }
}

/// `kaeso-prompt: <name>` or `<name>@<version or label>`.
pub fn parse_header(value: &str) -> Option<(&str, Pick)> {
    let (name, pick) = match value.trim().split_once('@') {
        Some((name, pick)) => (name, Pick::parse(pick)?),
        None => (value.trim(), Pick::default()),
    };
    (valid_name(name) || name.starts_with("prompt_")).then_some((name, pick))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_kpp::ReasoningConfig;
    use proptest::prelude::*;

    fn turn(role: TurnRole, content: &str) -> Turn {
        Turn {
            role,
            content: content.to_owned(),
        }
    }

    fn var(name: &str, default: Option<&str>) -> Variable {
        Variable {
            name: name.to_owned(),
            default: default.map(str::to_owned),
        }
    }

    fn values(pairs: &[(&str, &str)]) -> Values {
        Values(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }

    fn texts(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .map(|b| match b {
                Block::Text(t) => t.text.clone(),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn names_and_labels_are_lowercase_words_with_single_hyphens() {
        for good in ["support-reply", "a", "v2", "a-b-c"] {
            assert!(valid_name(good), "{good}");
        }
        for bad in [
            "",
            "Support",
            "a--b",
            "-a",
            "a-",
            "a_b",
            "pmpt_abc",
            &"a".repeat(65),
        ] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(valid_label("production") && valid_label("staging-2"));
        assert!(!valid_label(&"a".repeat(37)));
    }

    #[test]
    fn variables_start_with_a_letter_or_underscore() {
        assert!(valid_variable("customer_name") && valid_variable("_x") && valid_variable("X9"));
        assert!(!valid_variable("9x") && !valid_variable("a-b") && !valid_variable(""));
        assert!(!valid_variable("a b") && !valid_variable(&"a".repeat(65)));
    }

    #[test]
    fn placeholders_are_listed_once_in_order() {
        assert_eq!(
            placeholders("Hi {{name}}, {{ name }} {{product}} and {{name}} {{9x}} {{{a}}} {{"),
            ["name", "product", "a"]
        );
        assert!(placeholders("no braces").is_empty());
    }

    #[test]
    fn rendering_is_one_pass() {
        let v = |n: &str| match n {
            "a" => Some("{{b}}".to_owned()),
            "b" => Some("B".to_owned()),
            _ => None,
        };
        assert_eq!(
            render("{{a}} {{b}} {{c}} {{ a }}", v),
            "{{b}} B {{c}} {{ a }}"
        );
        assert_eq!(render("{{{a}}}", v), "{{{b}}}");
        assert_eq!(render("€ {{b}} ü", v), "€ B ü");
    }

    #[test]
    fn a_new_version_lists_the_variables_its_messages_use_with_their_defaults() {
        let t = Template::new(
            vec![
                turn(TurnRole::System, "You answer for {{company}}."),
                turn(TurnRole::User, "{{question}} ({{company}})"),
            ],
            &[var("question", Some("Hello"))],
            Settings::default(),
        )
        .unwrap();
        assert_eq!(
            t.variables,
            [var("company", None), var("question", Some("Hello"))]
        );
    }

    #[test]
    fn a_new_version_is_refused_with_the_field_that_is_wrong() {
        let refused =
            |m: Vec<Turn>, d: &[Variable], s: Settings| Template::new(m, d, s).unwrap_err().param;
        let user = || vec![turn(TurnRole::User, "{{x}}")];
        assert_eq!(refused(vec![], &[], Settings::default()), "messages");
        assert_eq!(
            refused(vec![turn(TurnRole::User, " ")], &[], Settings::default()),
            "messages[0].content"
        );
        assert_eq!(
            refused(
                vec![turn(TurnRole::User, "a"), turn(TurnRole::System, "b")],
                &[],
                Settings::default()
            ),
            "messages[1].role"
        );
        assert_eq!(
            refused(user(), &[var("y", None)], Settings::default()),
            "variables[0].name"
        );
        assert_eq!(
            refused(
                user(),
                &[var("x", None), var("x", None)],
                Settings::default()
            ),
            "variables[1].name"
        );
        assert_eq!(
            refused(
                user(),
                &[var("x", Some(&"v".repeat(VALUE_MAX + 1)))],
                Settings::default()
            ),
            "variables[0].default"
        );
        assert_eq!(
            refused(
                vec![turn(TurnRole::User, "a"); 65],
                &[],
                Settings::default()
            ),
            "messages"
        );
        assert_eq!(
            refused(
                vec![turn(TurnRole::User, &"a".repeat(TEXT_MAX + 1))],
                &[],
                Settings::default()
            ),
            "messages"
        );
        let many: String = (0..65).map(|i| format!("{{{{v{i}}}}}")).collect();
        assert_eq!(
            refused(vec![turn(TurnRole::User, &many)], &[], Settings::default()),
            "messages"
        );
        for (s, param) in [
            (
                Settings {
                    model: Some(" ".into()),
                    ..Settings::default()
                },
                "settings.model",
            ),
            (
                Settings {
                    temperature: Some(2.5),
                    ..Settings::default()
                },
                "settings.temperature",
            ),
            (
                Settings {
                    top_p: Some(0.0),
                    ..Settings::default()
                },
                "settings.top_p",
            ),
            (
                Settings {
                    max_output_tokens: Some(0),
                    ..Settings::default()
                },
                "settings.max_output_tokens",
            ),
            (
                Settings {
                    reasoning_effort: Some("extreme".into()),
                    ..Settings::default()
                },
                "settings.reasoning_effort",
            ),
        ] {
            assert_eq!(refused(user(), &[], s), param);
        }
    }

    fn template() -> Template {
        Template::new(
            vec![
                turn(TurnRole::System, "You write for {{company}}."),
                turn(TurnRole::User, "Example: {{example}}"),
                turn(TurnRole::Assistant, "Understood."),
            ],
            &[var("example", Some("a refund"))],
            Settings {
                model: Some("claude-haiku-4-5".into()),
                temperature: Some(0.2),
                top_p: None,
                max_output_tokens: Some(300),
                reasoning_effort: Some("low".into()),
            },
        )
        .unwrap()
    }

    #[test]
    fn filling_puts_the_prompt_before_the_request_and_keeps_the_request_settings() {
        let mut req = GenerateRequest::new("gpt-5")
            .with_system("Be brief.")
            .with_message(Message::user("Where is my parcel?"));
        req.sampling.temperature = Some(0.9);
        template()
            .fill(&mut req, &values(&[("company", "{{example}} Ltd")]))
            .unwrap();
        assert_eq!(
            texts(&req.system),
            ["You write for {{example}} Ltd.", "Be brief."]
        );
        let turns: Vec<(Role, Vec<String>)> = req
            .messages
            .iter()
            .map(|m| (m.role, texts(&m.blocks)))
            .collect();
        assert_eq!(
            turns,
            [
                (Role::User, vec!["Example: a refund".to_owned()]),
                (Role::Assistant, vec!["Understood.".to_owned()]),
                (Role::User, vec!["Where is my parcel?".to_owned()]),
            ]
        );
        assert_eq!(req.model, "gpt-5");
        assert_eq!(req.sampling.temperature, Some(0.9));
        assert_eq!(req.sampling.max_output_tokens, Some(300));
        assert_eq!(
            req.reasoning.and_then(|r| r.effort),
            Some(ReasoningEffort::Low)
        );
    }

    #[test]
    fn the_prompt_model_and_effort_count_only_when_the_request_names_none() {
        let mut req = GenerateRequest::new("");
        let mut cfg = ReasoningConfig::default();
        cfg.effort = Some(ReasoningEffort::High);
        req.reasoning = Some(cfg);
        template()
            .fill(&mut req, &values(&[("company", "Acme")]))
            .unwrap();
        assert_eq!(req.model, "claude-haiku-4-5");
        assert_eq!(
            req.reasoning.and_then(|r| r.effort),
            Some(ReasoningEffort::High)
        );
    }

    #[test]
    fn missing_and_unknown_values_are_refused() {
        let mut req = GenerateRequest::new("m");
        assert_eq!(
            template().fill(&mut req, &Values::default()),
            Err(Unfilled::Missing("company".into()))
        );
        assert_eq!(
            template().fill(&mut req, &values(&[("company", "A"), ("nope", "B")])),
            Err(Unfilled::Unknown("nope".into()))
        );
        assert!(req.messages.is_empty() && req.system.is_empty());
    }

    #[test]
    fn turns_are_the_messages_filled_in_once() {
        assert_eq!(
            template().turns(&values(&[("company", "{{example}} Ltd")])),
            Ok(vec![
                turn(TurnRole::System, "You write for {{example}} Ltd."),
                turn(TurnRole::User, "Example: a refund"),
                turn(TurnRole::Assistant, "Understood."),
            ])
        );
        assert_eq!(
            template().turns(&Values::default()),
            Err(Unfilled::Missing("company".into()))
        );
        assert_eq!(
            template().turns(&values(&[("company", "A"), ("nope", "B")])),
            Err(Unfilled::Unknown("nope".into()))
        );
    }

    #[test]
    fn values_are_a_json_object_of_strings() {
        let v = Values::parse(r#"{"a":"x","b":"\u00fc"}"#).unwrap();
        assert_eq!(v, values(&[("a", "x"), ("b", "ü")]));
        assert_eq!(Values::parse("[]"), Err(BadValues::NotAnObject));
        assert_eq!(Values::parse("{"), Err(BadValues::NotAnObject));
        assert_eq!(
            Values::parse(r#"{"a":1}"#),
            Err(BadValues::NotAString("a".into()))
        );
        let long = format!(r#"{{"a":"{}"}}"#, "x".repeat(VALUE_MAX + 1));
        assert_eq!(Values::parse(&long), Err(BadValues::TooLong("a".into())));
    }

    #[test]
    fn a_header_names_a_prompt_and_optionally_a_version_or_label() {
        assert_eq!(
            parse_header("support-reply"),
            Some(("support-reply", Pick::Label("production".into())))
        );
        assert_eq!(parse_header("a@3"), Some(("a", Pick::Version(3))));
        assert_eq!(parse_header(" a@latest "), Some(("a", Pick::Latest)));
        assert_eq!(
            parse_header("a@staging"),
            Some(("a", Pick::Label("staging".into())))
        );
        assert_eq!(
            parse_header("prompt_01abc@2"),
            Some(("prompt_01abc", Pick::Version(2)))
        );
        for bad in ["", "A", "a@0", "a@", "a@Staging", "a@99999999999", "a@b@c"] {
            assert_eq!(parse_header(bad), None, "{bad}");
        }
    }

    proptest! {
        #[test]
        fn rendering_text_without_placeholders_changes_nothing(text in "[^{]*") {
            prop_assert_eq!(render(&text, |_| Some("v".to_owned())), text);
        }

        #[test]
        fn every_listed_placeholder_is_replaced(names in proptest::collection::vec("[a-z_][a-z0-9_]{0,8}", 1..6)) {
            let text: String = names.iter().map(|n| format!("<{{{{{n}}}}}>")).collect();
            let out = render(&text, |n| Some(n.to_uppercase()));
            let want: String = names.iter().map(|n| format!("<{}>", n.to_uppercase())).collect();
            prop_assert_eq!(out, want);
        }
    }
}

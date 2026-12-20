#![forbid(unsafe_code)]

mod claude_code;
mod codex;
pub mod detect;
mod gemini_cli;
mod json;
pub mod layout;
mod opencode;
pub mod record;
#[cfg(test)]
mod tests_support;

use std::path::{Path, PathBuf};

pub use layout::{Layout, Os};
pub use record::{Applied, Record, Undone};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    ClaudeCode,
    Codex,
    OpenCode,
    GeminiCli,
}

impl Tool {
    pub const ALL: [Tool; 4] = [
        Tool::ClaudeCode,
        Tool::Codex,
        Tool::OpenCode,
        Tool::GeminiCli,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Tool::ClaudeCode => "claude-code",
            Tool::Codex => "codex",
            Tool::OpenCode => "opencode",
            Tool::GeminiCli => "gemini-cli",
        }
    }

    pub fn parse(s: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.id() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::ClaudeCode => "Claude Code",
            Tool::Codex => "Codex",
            Tool::OpenCode => "OpenCode",
            Tool::GeminiCli => "Gemini CLI",
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            Tool::ClaudeCode => "claude",
            Tool::Codex => "codex",
            Tool::OpenCode => "opencode",
            Tool::GeminiCli => "gemini",
        }
    }

    // Whether the tool runs a command for its key, so the key stays in the system's credential
    // store; the others read it from a file only the person can read.
    pub fn runs_a_key_command(self) -> bool {
        matches!(self, Tool::ClaudeCode | Tool::Codex)
    }

    pub fn has_repository_settings(self) -> bool {
        !matches!(self, Tool::GeminiCli)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "path")]
pub enum Scope {
    User,
    Repository(PathBuf),
    Managed,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub origin: String,
    pub key_command: Vec<String>,
    pub headers_program: String,
    // The command Claude Code runs for its status line, as program and arguments; empty for
    // none. A status line the person has stays, run first, only when `chain_status_line`.
    pub status_line: Vec<String>,
    pub chain_status_line: bool,
    pub key: Option<Secret>,
    pub key_file: PathBuf,
    pub models: Vec<Model>,
    pub default_model: Option<String>,
    pub web_search: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
}

#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Secret {
        Secret(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    pub private: bool,
}

// Settings files can hold the person's other credentials, and a key file a key: only sizes.
impl std::fmt::Debug for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Change")
            .field("path", &self.path)
            .field(
                "before",
                &self.before.as_ref().map(|b| format!("{} bytes", b.len())),
            )
            .field("after", &format!("{} bytes", self.after.len()))
            .field("private", &self.private)
            .finish()
    }
}

impl Change {
    pub fn changes_anything(&self) -> bool {
        self.before.as_deref() != Some(self.after.as_slice())
    }
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub tool: Tool,
    pub scope: Scope,
    pub changes: Vec<Change>,
    // Settings it takes out because they would send another credential, such as
    // `ANTHROPIC_API_KEY` in Claude Code's `env`.
    pub removed: Vec<String>,
    // A model the person had set that the key can't call, and the one set instead.
    pub replaced_model: Option<(String, String)>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("can't use {}: {source}", path.display())]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{} can't be read as {format}", path.display())]
    Unreadable { path: PathBuf, format: &'static str },
    #[error("{} is written in a form Kaeso doesn't change", path.display())]
    Unsupported { path: PathBuf },
    #[error("{} has no settings for a repository", tool.name())]
    NoRepositorySettings { tool: Tool },
    #[error("{} has no administrator's settings", tool.name())]
    NoManagedSettings { tool: Tool },
    #[error("no home folder")]
    NoHome,
    // A file changed after the setup wrote it, so undoing it would lose those changes.
    #[error("{} changed after the setup wrote it", path.display())]
    ChangedSince { path: PathBuf },
    #[error(transparent)]
    Instances(#[from] kaeso_instances::Error),
    #[error("{} can't be read", path.display())]
    Broken { path: PathBuf },
}

impl Error {
    pub(crate) fn file(path: &Path, source: std::io::Error) -> Error {
        Error::File {
            path: path.to_owned(),
            source,
        }
    }
}

pub fn plan(tool: Tool, scope: &Scope, layout: &Layout, target: &Target) -> Result<Plan, Error> {
    if matches!(scope, Scope::Repository(_)) && !tool.has_repository_settings() {
        return Err(Error::NoRepositorySettings { tool });
    }
    if *scope == Scope::Managed && layout.managed_file(tool).is_none() {
        return Err(Error::NoManagedSettings { tool });
    }
    match tool {
        Tool::ClaudeCode => claude_code::plan(scope, layout, target),
        Tool::Codex => codex::plan(scope, layout, target),
        Tool::OpenCode => opencode::plan(scope, layout, target),
        Tool::GeminiCli => gemini_cli::plan(layout, target),
    }
}

// Only what a change sets, for the person to read or copy: the JSON members that differ, or
// the TOML and `.env` lines that are new, each under its table's header. Never the file's
// other settings, which may hold the person's own credentials.
pub fn snippet(change: &Change) -> String {
    if change.private {
        return String::new();
    }
    let after = String::from_utf8_lossy(&change.after);
    let before = change
        .before
        .as_deref()
        .map(String::from_utf8_lossy)
        .unwrap_or_default();
    let parsed = (
        serde_json::from_str::<serde_json::Value>(if before.trim().is_empty() {
            "{}"
        } else {
            &before
        }),
        serde_json::from_str::<serde_json::Value>(&after),
    );
    if let (Ok(old), Ok(new)) = parsed {
        let set = json_set(&old, &new).unwrap_or(serde_json::Value::Null);
        return serde_json::to_string_pretty(&set).unwrap_or_default();
    }
    let mut seen = std::collections::HashSet::new();
    let mut header = "";
    for line in before.lines() {
        if line.trim_start().starts_with('[') {
            header = line.trim();
        }
        seen.insert((header, line.trim()));
    }
    let (mut out, mut header, mut shown) = (Vec::new(), "", "");
    for line in after.lines() {
        if line.trim_start().starts_with('[') {
            header = line.trim();
            continue;
        }
        if line.trim().is_empty() || seen.contains(&(header, line.trim())) {
            continue;
        }
        if header != shown {
            if !out.is_empty() {
                out.push(String::new());
            }
            out.push(header.to_owned());
            shown = header;
        }
        out.push(line.to_owned());
    }
    out.join("\n")
}

fn json_set(old: &serde_json::Value, new: &serde_json::Value) -> Option<serde_json::Value> {
    match (old, new) {
        (serde_json::Value::Object(o), serde_json::Value::Object(n)) => {
            let set: serde_json::Map<String, serde_json::Value> = n
                .iter()
                .filter_map(|(k, v)| match o.get(k) {
                    Some(was) => json_set(was, v).map(|d| (k.clone(), d)),
                    None => Some((k.clone(), v.clone())),
                })
                .collect();
            (!set.is_empty()).then_some(serde_json::Value::Object(set))
        }
        _ => (old != new).then(|| new.clone()),
    }
}

pub fn claude_status_line(scope: &Scope, layout: &Layout) -> Result<Option<String>, Error> {
    claude_code::status_line(scope, layout)
}

pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::file(path, e)),
    }
}

// Claude Code runs its commands in a POSIX shell, on Windows Git Bash, which reads a backslash
// as an escape: the program's path goes with forward slashes there, which Windows takes too.
pub fn shell_line(argv: &[String], os: Os) -> String {
    argv.iter()
        .enumerate()
        .map(|(i, a)| match os {
            Os::Windows if i == 0 => quote(&a.replace('\\', "/")),
            _ => quote(a),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=@+,".contains(c));
    if plain {
        return arg.to_owned();
    }
    format!("'{}'", arg.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_quote_what_a_shell_would_split() {
        let argv = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            shell_line(&argv(&["kaeso", "setup", "key", "claude-code"]), Os::Linux),
            "kaeso setup key claude-code"
        );
        assert_eq!(
            shell_line(&argv(&["/Users/ada/my tools/kaeso", "it's"]), Os::MacOs),
            "'/Users/ada/my tools/kaeso' 'it'\\''s'"
        );
        assert_eq!(
            shell_line(
                &argv(&["C:\\Program Files\\Kaeso\\kaeso.exe", "setup"]),
                Os::Windows
            ),
            "'C:/Program Files/Kaeso/kaeso.exe' setup"
        );
        assert_eq!(
            shell_line(&argv(&["C:\\kaeso\\kaeso.exe", ""]), Os::Windows),
            "C:/kaeso/kaeso.exe ''"
        );
    }

    #[test]
    fn tools_read_back_from_their_ids() {
        for t in Tool::ALL {
            assert_eq!(Tool::parse(t.id()), Some(t));
        }
        assert_eq!(Tool::parse("cursor"), None);
    }

    #[test]
    fn a_secret_stays_out_of_debug_output() {
        assert_eq!(format!("{:?}", Secret::new("sk-kso-abc")), "Secret(…)");
        let change = Change {
            path: "/home/ada/.gemini/.env".into(),
            before: Some(b"GEMINI_API_KEY=AIza-old".to_vec()),
            after: b"GEMINI_API_KEY=sk-kso-new".to_vec(),
            private: true,
        };
        let shown = format!("{change:?}");
        assert!(
            !shown.contains("AIza-old") && !shown.contains("sk-kso-new"),
            "{shown}"
        );
    }

    #[test]
    fn a_snippet_shows_only_what_the_setup_sets_never_the_files_other_settings() {
        let json = Change {
            path: "settings.json".into(),
            before: Some(br#"{"env": {"GITHUB_TOKEN": "ghp_mine", "DEBUG": "1"}, "model": "opus"}"#.to_vec()),
            after: br#"{"env": {"GITHUB_TOKEN": "ghp_mine", "DEBUG": "1", "ANTHROPIC_BASE_URL": "https://kaeso.example.com"}, "model": "opus", "apiKeyHelper": "kaeso setup key claude-code"}"#.to_vec(),
            private: false,
        };
        let shown = snippet(&json);
        assert!(
            !shown.contains("ghp_mine") && !shown.contains("opus"),
            "{shown}"
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&shown).unwrap(),
            serde_json::json!({"env": {"ANTHROPIC_BASE_URL": "https://kaeso.example.com"}, "apiKeyHelper": "kaeso setup key claude-code"})
        );
        let toml = Change {
            path: "config.toml".into(),
            before: Some(b"model = \"o4-mini\"\n\n[mcp_servers.github]\nenv = { TOKEN = \"ghp_mine\" }\n".to_vec()),
            after: b"model = \"o4-mini\"\nmodel_provider = \"kaeso\"\n\n[mcp_servers.github]\nenv = { TOKEN = \"ghp_mine\" }\n\n[model_providers.kaeso]\nname = \"Kaeso\"\n".to_vec(),
            private: false,
        };
        assert_eq!(
            snippet(&toml),
            "model_provider = \"kaeso\"\n\n[model_providers.kaeso]\nname = \"Kaeso\""
        );
        let key = Change {
            path: "k".into(),
            before: None,
            after: b"sk-kso-x".to_vec(),
            private: true,
        };
        assert_eq!(snippet(&key), "");
    }
}

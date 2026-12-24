#![forbid(unsafe_code)]

mod claude_code;
mod codex;
pub mod detect;
mod disk;
mod gemini_cli;
mod json;
pub mod layout;
#[cfg(test)]
mod malformed_tests;
mod opencode;
pub mod overrides;
pub mod record;
#[cfg(test)]
mod tests_support;
mod text;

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
    // Where the tool sends its requests: the address of the instance's model API.
    pub origin: String,
    // The instance's other addresses, which an earlier setup or the person may have written.
    pub other_origins: Vec<String>,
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

impl Target {
    pub(crate) fn origins(&self) -> Vec<&str> {
        std::iter::once(&self.origin)
            .chain(&self.other_origins)
            .map(String::as_str)
            .collect()
    }

    pub(crate) fn is_already_at(&self, address: &str) -> bool {
        self.origins().contains(&address.trim_end_matches('/'))
    }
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
    // Settings that pointed the tool at another address or provider, and what they held,
    // without any user name, password or query the address carried.
    pub replaced: Vec<(String, String)>,
    // A model the person had set that the key can't call, and the one set instead.
    pub replaced_model: Option<(String, String)>,
    // A provider the person had added for this instance by hand, changed in place.
    pub provider: Option<String>,
}

// Whether an address a tool has is one of this instance's, with or without `/v1` and a final slash.
pub(crate) fn same_instance(address: &str, origins: &[&str]) -> bool {
    let address = address.trim_end_matches('/');
    let address = address.strip_suffix("/v1").unwrap_or(address);
    origins
        .iter()
        .any(|origin| address.eq_ignore_ascii_case(origin.trim_end_matches('/')))
}

// The key a tool that reads it from a file has there now: OpenCode's key file, Gemini CLI's
// `.env`. The others ask `kaeso setup key`, whose key is in the credential store.
pub fn key_in_files(tool: Tool, layout: &Layout, key_file: &Path) -> Option<String> {
    let text = |p: &Path| {
        read(p)
            .ok()
            .flatten()
            .and_then(|b| String::from_utf8(b).ok())
    };
    let key = match tool {
        Tool::OpenCode => text(key_file)?.trim().to_owned(),
        Tool::GeminiCli => {
            gemini_cli::env_value(&text(&layout.gemini_dir().join(".env"))?, "GEMINI_API_KEY")?
        }
        Tool::ClaudeCode | Tool::Codex => return None,
    };
    (!key.is_empty()).then_some(key)
}

pub(crate) fn without_credentials(address: &str) -> String {
    let address = address.split(['?', '#']).next().unwrap_or(address);
    match address.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
            let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
            if path.is_empty() {
                format!("{scheme}://{host}")
            } else {
                format!("{scheme}://{host}/{path}")
            }
        }
        None => address.to_owned(),
    }
}

// Where in a file something is, counted from 1 as editors show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct At {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Object,
    Array,
    String,
    Table,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("can't use {}: {source}", path.display())]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{} can't be read as {format}", path.display())]
    Unreadable {
        path: PathBuf,
        format: &'static str,
        at: Option<At>,
    },
    #[error("{} isn't UTF-8 text", path.display())]
    Encoding { path: PathBuf },
    // A setting holds another type than the tool documents: it stays as the person wrote it.
    #[error("{} holds {key} as another type than {expected:?}", path.display())]
    WrongType {
        path: PathBuf,
        key: String,
        expected: Kind,
        at: Option<At>,
    },
    #[error("{} sets {key} twice", path.display())]
    Duplicate {
        path: PathBuf,
        key: String,
        at: Option<At>,
    },
    #[error("{} is larger than a settings file can be", path.display())]
    TooLarge { path: PathBuf },
    #[error("{} is a file where a folder belongs", path.display())]
    NotAFolder { path: PathBuf },
    #[error("{} is a folder where a file belongs", path.display())]
    IsAFolder { path: PathBuf },
    #[error("{} is neither a file nor a folder", path.display())]
    NotAFile { path: PathBuf },
    #[error("{} is read-only", path.display())]
    ReadOnly { path: PathBuf },
    #[error("{} may not be read or written by this account", path.display())]
    NoAccess { path: PathBuf },
    #[error("{} is open in another program", path.display())]
    InUse { path: PathBuf },
    #[error("{} links to a file that isn't there", path.display())]
    BrokenLink { path: PathBuf },
    #[error("no room left for {}", path.display())]
    Full { path: PathBuf },
    // A write failed, and some files written before it couldn't be put back either.
    #[error("{} files were left written", left.len())]
    HalfWritten {
        path: Option<PathBuf>,
        left: Vec<PathBuf>,
    },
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
        disk::classify(path, source)
    }

    // The file a problem is with, which the person fixes there; the others are about this run.
    pub fn file_to_fix(&self) -> Option<&Path> {
        match self {
            Error::Unreadable { path, .. }
            | Error::Encoding { path }
            | Error::WrongType { path, .. }
            | Error::Duplicate { path, .. }
            | Error::TooLarge { path }
            | Error::NotAFolder { path }
            | Error::IsAFolder { path }
            | Error::NotAFile { path }
            | Error::ReadOnly { path }
            | Error::NoAccess { path }
            | Error::InUse { path }
            | Error::BrokenLink { path }
            | Error::Full { path }
            | Error::File { path, .. } => Some(path),
            _ => None,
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
    let parsed = (json::to_value(&before), json::to_value(&after));
    if let (Some(old), Some(new)) = parsed {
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
    disk::read(path)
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
    fn a_replaced_address_is_named_without_what_could_be_a_credential() {
        assert_eq!(
            without_credentials("https://ada:pw@gw.example.com/v1?key=sk-x#y"),
            "https://gw.example.com/v1"
        );
        assert_eq!(
            without_credentials("http://192.0.2.1:4000"),
            "http://192.0.2.1:4000"
        );
        assert_eq!(without_credentials("not a url"), "not a url");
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

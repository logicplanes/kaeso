#![forbid(unsafe_code)]
//! Connects coding tools to a Kaeso instance by writing each tool's own settings, the way the
//! tool documents them, and undoes that byte for byte. No network and no words for people: the
//! `kaeso` command and the app for Windows and Linux ask the instance for a key, keep it, and
//! say what happened.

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

/// A coding tool `kaeso setup` connects.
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

    /// The name commands take, such as `claude-code`.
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

    /// The tool's own name, which is the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Tool::ClaudeCode => "Claude Code",
            Tool::Codex => "Codex",
            Tool::OpenCode => "OpenCode",
            Tool::GeminiCli => "Gemini CLI",
        }
    }

    /// The command that starts it.
    pub fn command(self) -> &'static str {
        match self {
            Tool::ClaudeCode => "claude",
            Tool::Codex => "codex",
            Tool::OpenCode => "opencode",
            Tool::GeminiCli => "gemini",
        }
    }

    /// Whether the tool runs a command for its key, so the key stays in the system's credential
    /// store; the others read it from a file only the person can read.
    pub fn runs_a_key_command(self) -> bool {
        matches!(self, Tool::ClaudeCode | Tool::Codex)
    }

    /// Whether the tool reads settings from a repository's own folder.
    pub fn has_repository_settings(self) -> bool {
        !matches!(self, Tool::GeminiCli)
    }
}

/// Where the settings go: the person's own, or a repository's.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "path")]
pub enum Scope {
    User,
    Repository(PathBuf),
    /// The administrator's settings, which apply to every account on the machine.
    Managed,
}

/// The instance a tool is connected to, and how the tool gets its key.
#[derive(Clone, Debug)]
pub struct Target {
    /// The instance's address without a trailing slash, such as `https://kaeso.example.com`.
    pub origin: String,
    /// The command a tool runs for its key, as program and arguments: `kaeso setup key …`.
    pub key_command: Vec<String>,
    /// The program a tool runs for the repository and branch it works in, which prints them as
    /// the headers `kaeso-repository` and `kaeso-branch`: `kaeso`, given `setup headers …`.
    /// Empty for none.
    pub headers_program: String,
    /// For a tool that can't run a command: the key itself, which goes into a file only the
    /// person can read.
    pub key: Option<Secret>,
    /// The file such a key goes into.
    pub key_file: PathBuf,
    /// The models the key may call, as the instance names them, for tools that list them in
    /// their settings.
    pub models: Vec<Model>,
    /// Make one of `models` the tool's model when the person has chosen none.
    pub default_model: Option<String>,
    /// Leave the tool's web search on; off writes Codex's `web_search = "disabled"`.
    pub web_search: bool,
}

/// A model a tool may offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
}

/// A key, kept out of `Debug` output.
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

/// One file a setup writes: its content before (none when it didn't exist) and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    /// The file holds a key, so only the person may read it.
    pub private: bool,
}

impl Change {
    pub fn changes_anything(&self) -> bool {
        self.before.as_deref() != Some(self.after.as_slice())
    }
}

/// What a setup would write for one tool.
#[derive(Clone, Debug)]
pub struct Plan {
    pub tool: Tool,
    pub scope: Scope,
    pub changes: Vec<Change>,
    /// Settings it takes out because they would send another credential, such as
    /// `ANTHROPIC_API_KEY` in Claude Code's `env`.
    pub removed: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("can't use {}: {source}", path.display())]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The file isn't in the format the tool reads, so it can't be changed safely.
    #[error("{} can't be read as {format}", path.display())]
    Unreadable { path: PathBuf, format: &'static str },
    /// The tool keeps its settings in a form Kaeso doesn't write, such as JSON with comments.
    #[error("{} is written in a form Kaeso doesn't change", path.display())]
    Unsupported { path: PathBuf },
    /// The tool has no settings of this scope.
    #[error("{} has no settings for a repository", tool.name())]
    NoRepositorySettings { tool: Tool },
    #[error("{} has no administrator's settings", tool.name())]
    NoManagedSettings { tool: Tool },
    /// The account has no home folder to find the tool's settings in.
    #[error("no home folder")]
    NoHome,
    /// A file changed after the setup wrote it, so undoing it would lose those changes.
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

/// What a setup of `tool` would write, from the files as they are now.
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

pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::file(path, e)),
    }
}

/// A command line as one string for a shell: POSIX quoting, or Windows' for `cmd.exe`.
pub fn shell_line(argv: &[String], os: Os) -> String {
    argv.iter()
        .map(|a| quote(a, os))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(arg: &str, os: Os) -> String {
    let plain = !arg.is_empty()
        && arg.chars().all(|c| {
            c.is_ascii_alphanumeric() || "-_./:=@+,".contains(c) || (os == Os::Windows && c == '\\')
        });
    if plain {
        return arg.to_owned();
    }
    match os {
        Os::Windows => format!("\"{}\"", arg.replace('"', "\"\"")),
        _ => format!("'{}'", arg.replace('\'', "'\\''")),
    }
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
            "\"C:\\Program Files\\Kaeso\\kaeso.exe\" setup"
        );
        assert_eq!(
            shell_line(&argv(&["C:\\kaeso\\kaeso.exe", ""]), Os::Windows),
            "C:\\kaeso\\kaeso.exe \"\""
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
    }
}

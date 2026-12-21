use std::path::{Path, PathBuf};

use crate::{Error, Scope, Tool};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Linux,
    Windows,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub os: Os,
    pub home: PathBuf,
    pub claude_config_dir: Option<PathBuf>,
    pub codex_home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub gemini_cli_home: Option<PathBuf>,
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

impl Layout {
    pub fn from_env() -> Result<Layout, Error> {
        let os = Os::current();
        let home = match os {
            Os::Windows => var("USERPROFILE").or_else(|| var("HOME")),
            _ => var("HOME"),
        }
        .ok_or(Error::NoHome)?;
        Ok(Layout {
            os,
            home,
            claude_config_dir: var("CLAUDE_CONFIG_DIR"),
            codex_home: var("CODEX_HOME"),
            xdg_config_home: var("XDG_CONFIG_HOME"),
            gemini_cli_home: var("GEMINI_CLI_HOME"),
        })
    }

    pub fn plain(os: Os, home: impl Into<PathBuf>) -> Layout {
        Layout {
            os,
            home: home.into(),
            claude_config_dir: None,
            codex_home: None,
            xdg_config_home: None,
            gemini_cli_home: None,
        }
    }

    // https://code.claude.com/docs/en/settings#settings-files
    pub fn claude_dir(&self) -> PathBuf {
        self.claude_config_dir
            .clone()
            .unwrap_or_else(|| self.home.join(".claude"))
    }

    // https://developers.openai.com/codex/config-basic: `CODEX_HOME`, default `~/.codex`.
    pub fn codex_dir(&self) -> PathBuf {
        self.codex_home
            .clone()
            .unwrap_or_else(|| self.home.join(".codex"))
    }

    // https://opencode.ai/docs/config: `~/.config/opencode` on every system, `XDG_CONFIG_HOME`
    // moving it.
    pub fn opencode_dir(&self) -> PathBuf {
        self.xdg_config_home
            .clone()
            .unwrap_or_else(|| self.home.join(".config"))
            .join("opencode")
    }

    pub fn gemini_dir(&self) -> PathBuf {
        self.gemini_cli_home
            .clone()
            .unwrap_or_else(|| self.home.clone())
            .join(".gemini")
    }

    pub fn settings_file(&self, tool: Tool, scope: &Scope) -> Result<PathBuf, Error> {
        Ok(match (tool, scope) {
            (Tool::ClaudeCode, Scope::User) => self.claude_dir().join("settings.json"),
            // The local file is the one Claude Code keeps out of version control.
            (Tool::ClaudeCode, Scope::Repository(root)) => {
                root.join(".claude").join("settings.local.json")
            }
            (Tool::Codex, Scope::User) => self.codex_dir().join("config.toml"),
            (Tool::Codex, Scope::Repository(root)) => root.join(".codex").join("config.toml"),
            (Tool::OpenCode, Scope::User) => self.opencode_dir().join("opencode.json"),
            (Tool::OpenCode, Scope::Repository(root)) => root.join("opencode.json"),
            (Tool::GeminiCli, Scope::User) => self.gemini_dir().join("settings.json"),
            (Tool::GeminiCli, Scope::Repository(_)) => {
                return Err(Error::NoRepositorySettings { tool });
            }
            (_, Scope::Managed) => self
                .managed_file(tool)
                .ok_or(Error::NoManagedSettings { tool })?,
        })
    }

    pub fn managed_file(&self, tool: Tool) -> Option<PathBuf> {
        match (tool, self.os) {
            // https://code.claude.com/docs/en/managed-settings#delivery-mechanisms
            (Tool::ClaudeCode, Os::MacOs) => Some(PathBuf::from(
                "/Library/Application Support/ClaudeCode/managed-settings.json",
            )),
            (Tool::ClaudeCode, Os::Linux) => {
                Some(PathBuf::from("/etc/claude-code/managed-settings.json"))
            }
            (Tool::ClaudeCode, Os::Windows) => Some(PathBuf::from(
                "C:\\Program Files\\ClaudeCode\\managed-settings.json",
            )),
            _ => None,
        }
    }
}

pub fn display(path: &Path, layout: &Layout) -> String {
    // A path git or the system names another way than the home folder does (macOS's `/var`
    // and `/private/var`, Windows' short and long names) is compared as both resolve.
    let resolved = || {
        let home = std::fs::canonicalize(&layout.home).ok()?;
        let path = std::fs::canonicalize(path).ok()?;
        path.strip_prefix(home).ok().map(Path::to_path_buf)
    };
    let rest = path
        .strip_prefix(&layout.home)
        .ok()
        .map(Path::to_path_buf)
        .or_else(resolved);
    match rest {
        Some(rest) if layout.os == Os::Windows => format!("%USERPROFILE%\\{}", rest.display()),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tool_keeps_its_settings_where_its_documentation_says_on_each_system() {
        let mac = Layout::plain(Os::MacOs, "/Users/ada");
        let linux = Layout::plain(Os::Linux, "/home/ada");
        let windows = Layout::plain(Os::Windows, "C:\\Users\\ada");
        let user = Scope::User;
        let s = |l: &Layout, t| l.settings_file(t, &user).unwrap();
        assert_eq!(
            s(&mac, Tool::ClaudeCode),
            Path::new("/Users/ada/.claude/settings.json")
        );
        assert_eq!(
            s(&linux, Tool::Codex),
            Path::new("/home/ada/.codex/config.toml")
        );
        assert_eq!(
            s(&mac, Tool::OpenCode),
            Path::new("/Users/ada/.config/opencode/opencode.json")
        );
        assert_eq!(
            s(&linux, Tool::GeminiCli),
            Path::new("/home/ada/.gemini/settings.json")
        );
        assert_eq!(
            s(&windows, Tool::ClaudeCode),
            Path::new("C:\\Users\\ada")
                .join(".claude")
                .join("settings.json")
        );
        assert_eq!(
            s(&windows, Tool::OpenCode),
            Path::new("C:\\Users\\ada")
                .join(".config")
                .join("opencode")
                .join("opencode.json")
        );

        let moved = Layout {
            claude_config_dir: Some("/srv/claude".into()),
            codex_home: Some("/srv/codex".into()),
            xdg_config_home: Some("/srv/xdg".into()),
            gemini_cli_home: Some("/srv/gemini".into()),
            ..linux.clone()
        };
        assert_eq!(
            s(&moved, Tool::ClaudeCode),
            Path::new("/srv/claude/settings.json")
        );
        assert_eq!(s(&moved, Tool::Codex), Path::new("/srv/codex/config.toml"));
        assert_eq!(
            s(&moved, Tool::OpenCode),
            Path::new("/srv/xdg/opencode/opencode.json")
        );
        assert_eq!(
            s(&moved, Tool::GeminiCli),
            Path::new("/srv/gemini/.gemini/settings.json")
        );

        let repo = Scope::Repository("/home/ada/src/checkout-api".into());
        assert_eq!(
            linux.settings_file(Tool::ClaudeCode, &repo).unwrap(),
            Path::new("/home/ada/src/checkout-api/.claude/settings.local.json")
        );
        assert_eq!(
            linux.settings_file(Tool::OpenCode, &repo).unwrap(),
            Path::new("/home/ada/src/checkout-api/opencode.json")
        );
        assert!(matches!(
            linux.settings_file(Tool::GeminiCli, &repo),
            Err(Error::NoRepositorySettings { .. })
        ));
    }

    #[test]
    fn managed_settings_go_where_claude_code_reads_them_on_each_system() {
        assert_eq!(
            Layout::plain(Os::Linux, "/home/ada").managed_file(Tool::ClaudeCode),
            Some(PathBuf::from("/etc/claude-code/managed-settings.json"))
        );
        assert_eq!(
            Layout::plain(Os::MacOs, "/Users/ada").managed_file(Tool::ClaudeCode),
            Some(PathBuf::from(
                "/Library/Application Support/ClaudeCode/managed-settings.json"
            ))
        );
        assert!(
            Layout::plain(Os::Linux, "/home/ada")
                .managed_file(Tool::OpenCode)
                .is_none()
        );
    }

    #[test]
    fn paths_under_the_home_folder_are_shown_from_it() {
        let linux = Layout::plain(Os::Linux, "/home/ada");
        assert_eq!(
            display(Path::new("/home/ada/.codex/config.toml"), &linux),
            "~/.codex/config.toml"
        );
        assert_eq!(
            display(Path::new("/etc/claude-code/x.json"), &linux),
            "/etc/claude-code/x.json"
        );
        #[cfg(unix)]
        {
            let home = crate::tests_support::temp_home();
            let linked = home.with_extension("link");
            std::os::unix::fs::symlink(&home, &linked).unwrap();
            std::fs::write(home.join("settings.json"), "{}").unwrap();
            let layout = Layout::plain(Os::Linux, &linked);
            assert_eq!(
                display(&home.join("settings.json"), &layout),
                "~/settings.json",
                "the home folder named through a link"
            );
        }
    }
}

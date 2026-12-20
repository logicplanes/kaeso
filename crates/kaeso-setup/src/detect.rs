use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::{Layout, Os, Tool};

/// A tool found on this machine: its command on `PATH`, or the settings folder it made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub tool: Tool,
    pub command: Option<PathBuf>,
    pub settings: Option<PathBuf>,
}

/// The tools on this machine, from `path` (the `PATH` variable) and the folders they keep their
/// settings in.
pub fn tools(layout: &Layout, path: Option<&OsStr>) -> Vec<Found> {
    Tool::ALL
        .into_iter()
        .filter_map(|tool| {
            let command = path.and_then(|p| find_command(tool.command(), p, layout.os));
            let dir = match tool {
                Tool::ClaudeCode => layout.claude_dir(),
                Tool::Codex => layout.codex_dir(),
                Tool::OpenCode => layout.opencode_dir(),
                Tool::GeminiCli => layout.gemini_dir(),
            };
            let settings = dir.is_dir().then_some(dir);
            (command.is_some() || settings.is_some()).then_some(Found {
                tool,
                command,
                settings,
            })
        })
        .collect()
}

/// The first `name` on `path` that is a file, with Windows' program extensions.
pub fn find_command(name: &str, path: &OsStr, os: Os) -> Option<PathBuf> {
    let names: Vec<String> = match os {
        Os::Windows => ["exe", "cmd", "bat", "ps1"]
            .iter()
            .map(|ext| format!("{name}.{ext}"))
            .collect(),
        _ => vec![name.to_owned()],
    };
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .find(|candidate| is_program(candidate, os))
}

fn is_program(path: &Path, os: Os) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    if os != Os::Windows {
        use std::os::unix::fs::PermissionsExt;
        return meta.permissions().mode() & 0o111 != 0;
    }
    let _ = os;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::temp_home;

    #[test]
    fn tools_are_found_by_their_command_or_their_settings_folder() {
        let home = temp_home();
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("codex"), "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(bin.join("codex"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
        }
        std::fs::write(bin.join("opencode"), "not a program").unwrap();
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        let layout = Layout::plain(Os::Linux, &home);
        let path = std::env::join_paths([bin.clone(), PathBuf::from("relative/bin")]).unwrap();
        let found = tools(&layout, Some(&path));
        assert_eq!(
            found,
            [
                Found {
                    tool: Tool::ClaudeCode,
                    command: None,
                    settings: Some(home.join(".claude"))
                },
                Found {
                    tool: Tool::Codex,
                    command: Some(bin.join("codex")),
                    settings: None
                },
            ]
        );
    }

    #[test]
    fn windows_finds_a_command_by_its_extension() {
        let home = temp_home();
        std::fs::write(home.join("claude.exe"), "").unwrap();
        let path = std::env::join_paths([home.clone()]).unwrap();
        assert_eq!(
            find_command("claude", &path, Os::Windows),
            Some(home.join("claude.exe"))
        );
        assert_eq!(find_command("claude", &path, Os::Linux), None);
    }
}

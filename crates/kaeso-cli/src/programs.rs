use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

// What the start script of an AppImage sets so that the app finds the libraries it carries.
const CARRIED: [&str; 13] = [
    "APPDIR",
    "APPIMAGE",
    "APPIMAGE_EXTRACT_AND_RUN",
    "ARGV0",
    "OWD",
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "GSETTINGS_SCHEMA_DIR",
    "PERLLIB",
    "PYTHONHOME",
    "PYTHONPATH",
    "WEBKIT_EXEC_PATH",
    "WEBKIT_INJECTED_BUNDLE_PATH",
];
const CARRIED_FAMILIES: [&str; 5] = ["GTK_", "GDK_", "GIO_", "GST_", "QT_"];
const LISTS: [&str; 2] = ["PATH", "XDG_DATA_DIRS"];

// What to set or, with `None`, take away for a program that isn't part of the AppImage `vars` were
// made for. Its libraries would break any other one.
fn without_the_app(vars: &[(OsString, OsString)]) -> Vec<(OsString, Option<OsString>)> {
    let Some((_, dir)) = vars
        .iter()
        .find(|(name, value)| name == "APPDIR" && !value.is_empty())
    else {
        return Vec::new();
    };
    let outside = |value: &OsStr| -> Option<OsString> {
        let kept =
            std::env::split_paths(value).filter(|folder| !folder.starts_with(Path::new(dir)));
        std::env::join_paths(kept)
            .ok()
            .filter(|kept| !kept.is_empty())
    };
    vars.iter()
        .filter_map(|(name, value)| {
            let text = name.to_str()?;
            if LISTS.contains(&text) {
                return Some((name.clone(), outside(value)));
            }
            (CARRIED.contains(&text) || CARRIED_FAMILIES.iter().any(|f| text.starts_with(f)))
                .then(|| (name.clone(), None))
        })
        .collect()
}

/// PATH without the folders of an AppImage.
pub fn path() -> Option<OsString> {
    let vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    match without_the_app(&vars)
        .into_iter()
        .find(|(name, _)| name == "PATH")
    {
        Some((_, path)) => path,
        None => std::env::var_os("PATH"),
    }
}

/// Makes a command one of the system's own, also when an app started kaeso.
pub fn of_the_system(command: &mut Command) {
    let vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    for (name, value) in without_the_app(&vars) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

/// Asked once, and before anything reads standard input: while a read of a pipe waits, Windows answers no question about that
/// pipe, so the command would stand still until its input closes.
#[cfg(windows)]
pub fn on_a_terminal() -> bool {
    use std::io::IsTerminal;
    static ON_ONE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON_ONE.get_or_init(|| std::io::stdin().is_terminal() || std::io::stderr().is_terminal())
}

/// For a program whose output kaeso reads: on Windows it gets no console window of its own. On a
/// terminal it shares that one, whose Ctrl+C has to reach it.
pub fn unseen(command: &mut Command) {
    #[cfg(windows)]
    if !on_a_terminal() {
        std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn vars(vars: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        vars.iter().map(|(n, v)| (n.into(), v.into())).collect()
    }

    #[test]
    fn a_program_gets_none_of_what_an_appimage_sets_for_itself() {
        let set = vars(&[
            ("APPDIR", "/tmp/.mount_KaesoX"),
            ("APPIMAGE", "/home/owner/Kaeso.AppImage"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_KaesoX/usr/lib"),
            ("GTK_PATH", "/tmp/.mount_KaesoX/usr/lib/gtk-3.0"),
            ("GDK_BACKEND", "x11"),
            ("PATH", "/tmp/.mount_KaesoX/usr/bin:/usr/local/bin:/usr/bin"),
            ("XDG_DATA_DIRS", "/tmp/.mount_KaesoX/usr/share"),
            ("HOME", "/home/owner"),
            ("DOCKER_HOST", "unix:///run/user/1000/docker.sock"),
        ]);
        let changed = without_the_app(&set);
        let gone: Vec<&str> = changed
            .iter()
            .filter(|(_, value)| value.is_none())
            .filter_map(|(name, _)| name.to_str())
            .collect();
        assert_eq!(
            gone,
            [
                "APPDIR",
                "APPIMAGE",
                "LD_LIBRARY_PATH",
                "GTK_PATH",
                "GDK_BACKEND",
                "XDG_DATA_DIRS"
            ]
        );
        let kept: Vec<_> = changed
            .iter()
            .filter(|(_, value)| value.is_some())
            .collect();
        assert_eq!(
            kept,
            [&("PATH".into(), Some("/usr/local/bin:/usr/bin".into()))]
        );
    }

    #[test]
    fn outside_an_appimage_nothing_is_changed() {
        let own = vars(&[("LD_LIBRARY_PATH", "/opt/lib"), ("PATH", "/usr/bin")]);
        assert_eq!(without_the_app(&own), []);
    }
}

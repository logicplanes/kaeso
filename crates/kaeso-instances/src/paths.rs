use std::path::PathBuf;

pub const CONFIG_DIR_VAR: &str = "KAESO_CONFIG_DIR";
pub const INSTANCES_FILE: &str = "instances.json";
pub const INSTANCES_LOCK: &str = "instances.lock";
pub const CREDENTIALS_FILE: &str = "credentials.json";
pub const CREDENTIALS_LOCK: &str = "credentials.lock";

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn chosen_dir() -> Option<PathBuf> {
    var(CONFIG_DIR_VAR)
}

// None when the account has no home folder to put the settings in.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = chosen_dir() {
        return Some(dir);
    }
    if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Application Support/Kaeso"))
    } else if cfg!(windows) {
        var("APPDATA").map(|roaming| roaming.join("Kaeso"))
    } else {
        var("XDG_CONFIG_HOME")
            .filter(|dir| dir.is_absolute())
            .or_else(|| var("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("kaeso"))
    }
}

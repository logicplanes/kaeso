use std::path::PathBuf;

use crate::error::{Failure, Outcome};
use crate::i18n::tr;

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

pub fn config_dir() -> Outcome<PathBuf> {
    if let Some(dir) = var(CONFIG_DIR_VAR) {
        return Ok(dir);
    }
    let found = if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Application Support/Kaeso"))
    } else if cfg!(windows) {
        var("APPDATA").map(|roaming| roaming.join("Kaeso"))
    } else {
        var("XDG_CONFIG_HOME")
            .filter(|dir| dir.is_absolute())
            .or_else(|| var("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("kaeso"))
    };
    found.ok_or_else(|| {
        Failure::failed(tr!(
            "Can't tell where your Kaeso settings live: this account has no home folder.",
            "Der Ort Ihrer Kaeso-Einstellungen ist unbekannt: Dieses Konto hat keinen Benutzerordner.",
            "无法确定 Kaeso 设置的位置：此账户没有主文件夹。"
        ))
        .hint(tr!(
            "Set {CONFIG_DIR_VAR} to a folder kaeso may write to.",
            "Setzen Sie {CONFIG_DIR_VAR} auf einen Ordner, in den kaeso schreiben darf.",
            "请将 {CONFIG_DIR_VAR} 设置为 kaeso 可写入的文件夹。"
        ))
    })
}

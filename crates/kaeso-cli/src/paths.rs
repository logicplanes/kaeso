use std::path::PathBuf;

pub use kaeso_instances::paths::{CONFIG_DIR_VAR, CREDENTIALS_FILE, CREDENTIALS_LOCK};

use crate::error::{Failure, Outcome};
use crate::i18n::tr;

pub fn config_dir() -> Outcome<PathBuf> {
    kaeso_instances::paths::config_dir().ok_or_else(|| {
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

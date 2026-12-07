use std::time::Duration;

use tauri::{AppHandle, Url};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

use crate::text::Locale;

pub const FEED: &str =
    "https://github.com/logicplanes/kaeso/releases/latest/download/desktop-update.json";
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

// Only the Release workflow passes the key, so every other build has no updater, as in the app for Mac.
pub const fn public_key() -> Option<&'static str> {
    match option_env!("KAESO_UPDATER_PUBLIC_KEY") {
        Some(key) if !key.is_empty() => Some(key),
        _ => None,
    }
}

pub const fn enabled() -> bool {
    public_key().is_some()
}

pub fn plugin() -> Option<tauri::plugin::TauriPlugin<tauri::Wry, tauri_plugin_updater::Config>> {
    public_key().map(|key| tauri_plugin_updater::Builder::new().pubkey(key).build())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    ByPerson,
    OnSchedule,
}

fn tell(app: &AppHandle, kind: MessageDialogKind, title: String, body: String) {
    app.dialog()
        .message(body)
        .title(title)
        .kind(kind)
        .blocking_show();
}

pub async fn check(app: AppHandle, locale: Locale, asked: Asked) {
    let current = app.package_info().version.to_string();
    let failed = |app: &AppHandle| {
        if asked == Asked::ByPerson {
            tell(
                app,
                MessageDialogKind::Warning,
                locale.text("update.failed.title"),
                locale.text("update.failed.body"),
            );
        }
    };
    let Ok(feed) = Url::parse(FEED) else { return };
    let Ok(updater) = app
        .updater_builder()
        .endpoints(vec![feed])
        .and_then(tauri_plugin_updater::UpdaterBuilder::build)
    else {
        return failed(&app);
    };
    let update = match updater.check().await {
        Ok(Some(update)) => update,
        Ok(None) => {
            if asked == Asked::ByPerson {
                tell(
                    &app,
                    MessageDialogKind::Info,
                    locale.text("update.current.title"),
                    locale.with("update.current.body", &[("version", &current)]),
                );
            }
            return;
        }
        Err(_) => return failed(&app),
    };
    let Ok(bytes) = update.download(|_, _| {}, || {}).await else {
        return failed(&app);
    };
    let install = app
        .dialog()
        .message(locale.with("update.ready.body", &[("version", &update.version)]))
        .title(locale.text("update.ready.title"))
        .buttons(MessageDialogButtons::OkCancelCustom(
            locale.text("update.ready.install"),
            locale.text("update.ready.later"),
        ))
        .blocking_show();
    if !install {
        return;
    }
    crate::app::remember_window(&app);
    if update.install(bytes).is_err() {
        return tell(
            &app,
            MessageDialogKind::Warning,
            locale.text("update.install.title"),
            locale.with("update.install.body", &[("version", &update.version)]),
        );
    }
    app.restart();
}

pub fn start(app: &AppHandle, locale: Locale) {
    if !enabled() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            check(app.clone(), locale, Asked::OnSchedule).await;
            tokio::time::sleep(EVERY).await;
        }
    });
}

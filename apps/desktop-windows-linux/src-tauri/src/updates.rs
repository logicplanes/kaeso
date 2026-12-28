use std::sync::Mutex;
use std::time::Duration;

use tauri::utils::config::BundleType;
use tauri::{AppHandle, Manager, Url};
use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::text::Locale;

pub const FEED: &str =
    "https://github.com/logicplanes/kaeso/releases/latest/download/desktop-update.json";
pub const RELEASES: &str = "https://github.com/logicplanes/kaeso/releases/latest";
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
// A native dialog has no scrolling, so what's new stops at about a dozen lines.
const WHATS_NEW: usize = 900;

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
pub enum Installed {
    UpdatesItself,
    ByPackageManager,
    NotUpdated,
}

impl Installed {
    // The bundler writes the package's kind into the binary. A deb or an rpm belongs to the system's package
    // manager, and a binary run from where it was built can't say what it would replace.
    pub const fn of(has_key: bool, bundle: Option<BundleType>) -> Self {
        match (has_key, bundle) {
            (true, Some(BundleType::Nsis | BundleType::Msi | BundleType::AppImage)) => {
                Self::UpdatesItself
            }
            (true, Some(BundleType::Deb | BundleType::Rpm | BundleType::Pacman)) => {
                Self::ByPackageManager
            }
            _ => Self::NotUpdated,
        }
    }

    pub fn current() -> Self {
        Self::of(enabled(), tauri::utils::platform::bundle_type())
    }

    pub const fn has_menu_item(self) -> bool {
        !matches!(self, Self::NotUpdated)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    ByPerson,
    OnSchedule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    InstallOnQuit,
    Ask,
    PointToPackage,
    Nothing,
}

pub fn next(
    installed: Installed,
    automatic: bool,
    asked: Asked,
    told: Option<&str>,
    version: &str,
) -> Next {
    match installed {
        Installed::NotUpdated => Next::Nothing,
        Installed::ByPackageManager if asked == Asked::ByPerson || told != Some(version) => {
            Next::PointToPackage
        }
        Installed::ByPackageManager => Next::Nothing,
        Installed::UpdatesItself if asked == Asked::OnSchedule && automatic => Next::InstallOnQuit,
        Installed::UpdatesItself => Next::Ask,
    }
}

// An update downloaded in the background waits here until the app quits.
pub struct Staged<T> {
    download: Mutex<Option<(String, T, Vec<u8>)>>,
    check: tauri::async_runtime::Mutex<()>,
}

pub type Pending = Staged<Update>;

impl<T> Default for Staged<T> {
    fn default() -> Self {
        Self {
            download: Mutex::new(None),
            check: tauri::async_runtime::Mutex::new(()),
        }
    }
}

impl<T> Staged<T> {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<(String, T, Vec<u8>)>> {
        self.download
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn hold(&self, version: &str, update: T, bytes: Vec<u8>) {
        *self.lock() = Some((version.to_owned(), update, bytes));
    }

    pub fn holds(&self, version: &str) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|(held, _, _)| held == version)
    }

    // Installing by hand empties it either way: an older download must not install over the newer version on quit.
    pub fn take_for(&self, version: &str) -> Option<Vec<u8>> {
        self.lock()
            .take()
            .filter(|(held, _, _)| held == version)
            .map(|(_, _, bytes)| bytes)
    }

    pub fn take(&self) -> Option<(T, Vec<u8>)> {
        self.lock().take().map(|(_, update, bytes)| (update, bytes))
    }
}

fn feed() -> Option<Url> {
    // A debug build built with a test key can try an update from a local feed; a release build reads only Kaeso's.
    #[cfg(debug_assertions)]
    if let Some(local) = std::env::var("KAESO_UPDATE_FEED")
        .ok()
        .and_then(|feed| Url::parse(&feed).ok())
    {
        return Some(local);
    }
    Url::parse(FEED).ok()
}

fn tell(app: &AppHandle, kind: MessageDialogKind, title: String, body: String) {
    crate::app::message(app, body)
        .title(title)
        .kind(kind)
        .blocking_show();
}

pub async fn check(app: AppHandle, locale: Locale, asked: Asked) {
    let installed = Installed::current();
    if installed == Installed::NotUpdated {
        return;
    }
    let pending = app.state::<Pending>();
    // Keep an older scheduled download from staging itself during a manual install.
    let _check = pending.check.lock().await;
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
    let Some(feed) = feed() else { return };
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
    let (automatic, told) = crate::app::update_choice(&app);
    match next(
        installed,
        automatic,
        asked,
        told.as_deref(),
        &update.version,
    ) {
        Next::Nothing => {}
        Next::PointToPackage => point_to_package(&app, locale, &update),
        Next::InstallOnQuit => {
            if pending.holds(&update.version) {
                return;
            }
            if let Ok(bytes) = update.download(|_, _| {}, || {}).await {
                let version = update.version.clone();
                pending.hold(&version, update.restart_after_install(false), bytes);
            }
        }
        Next::Ask => ask(&app, locale, update, &current).await,
    }
}

async fn ask(app: &AppHandle, locale: Locale, update: Update, current: &str) {
    let version = update.version.clone();
    let body = match whats_new(update.body.as_deref(), WHATS_NEW) {
        Some(notes) => locale.with(
            "update.available.notes",
            &[
                ("version", &version),
                ("current", current),
                ("notes", &notes),
            ],
        ),
        None => locale.with(
            "update.available.body",
            &[("version", &version), ("current", current)],
        ),
    };
    let install = crate::app::message(app, body)
        .title(locale.with("update.available.title", &[("version", &version)]))
        .buttons(MessageDialogButtons::OkCancelCustom(
            locale.text("update.available.install"),
            locale.text("update.available.later"),
        ))
        .blocking_show();
    if !install {
        return;
    }
    let installed_failed = |app: &AppHandle| {
        tell(
            app,
            MessageDialogKind::Warning,
            locale.text("update.install.title"),
            locale.with("update.install.body", &[("version", &version)]),
        );
    };
    let pending = app.state::<Pending>();
    let downloaded = pending.take_for(&version);
    let held = downloaded.is_some();
    let bytes = match downloaded {
        Some(bytes) => bytes,
        None => match update.download(|_, _| {}, || {}).await {
            Ok(bytes) => bytes,
            Err(_) => return installed_failed(app),
        },
    };
    // Installing ends the app at once on Windows, so whatever works here ends before it, and nothing begins any more.
    if !crate::local::may_leave(app, |_| {}).await {
        if held {
            pending.hold(&version, update.restart_after_install(false), bytes);
        }
        return;
    }
    crate::app::remember_window(app);
    if update.install(bytes).is_err() {
        crate::local::stays(app);
        return installed_failed(app);
    }
    app.restart();
}

fn point_to_package(app: &AppHandle, locale: Locale, update: &Update) {
    crate::app::remember_told(app, &update.version);
    let open = crate::app::message(app, locale.text("update.package.body"))
        .title(locale.with("update.available.title", &[("version", &update.version)]))
        .buttons(MessageDialogButtons::OkCancelCustom(
            locale.text("update.package.open"),
            locale.text("update.available.later"),
        ))
        .blocking_show();
    if open && let Ok(url) = Url::parse(RELEASES) {
        crate::app::open_url(app, &url);
    }
}

// A downloaded update installs as the app quits: the installer runs without opening the app again on Windows, and
// the AppImage is replaced for the next start on Linux.
pub fn install_pending(app: &AppHandle) {
    let pending = app.state::<Pending>().take();
    if let Some((update, bytes)) = pending {
        let _ = update.install(bytes);
    }
}

pub fn start(app: &AppHandle, locale: Locale) {
    if Installed::current() == Installed::NotUpdated {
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

// The feed's notes are the release's Markdown: what's new is its summary and highlights, or its first changes, as
// plain text for a native dialog. An older feed has only a link there.
pub fn whats_new(notes: Option<&str>, limit: usize) -> Option<String> {
    let notes = notes?.trim();
    if notes.is_empty() || notes.starts_with("http://") || notes.starts_with("https://") {
        return None;
    }
    let mut summary = Vec::new();
    let mut highlights = Vec::new();
    let mut changes = Vec::new();
    let mut section: Option<&str> = None;
    for line in notes.lines().map(str::trim) {
        if let Some(heading) = line.strip_prefix('#') {
            section = Some(heading.trim_start_matches('#').trim());
            continue;
        }
        match (section, line.strip_prefix("- ")) {
            (None, None) if !line.is_empty() => summary.push(plain(line)),
            (Some("Highlights"), Some(item)) => highlights.push(format!("• {}", plain(item))),
            (Some(_), Some(item)) => changes.push(format!("• {}", plain(item))),
            _ => {}
        }
    }
    let items = if highlights.is_empty() {
        changes
    } else {
        highlights
    };
    let mut lines: Vec<String> = Vec::new();
    for paragraph in summary {
        lines.push(paragraph);
        lines.push(String::new());
    }
    lines.extend(items);
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let mut text = String::new();
    for line in lines {
        let length = text.chars().count() + line.chars().count() + 1;
        if length > limit {
            text.push('…');
            break;
        }
        text.push_str(&line);
        text.push('\n');
    }
    let text = text.trim_end().to_owned();
    (!text.is_empty()).then_some(text)
}

fn plain(markdown: &str) -> String {
    let mut linked = String::new();
    let mut rest = markdown;
    while let Some((before, after)) = rest.split_once('[') {
        linked.push_str(before);
        let link = after
            .split_once("](")
            .and_then(|(label, tail)| tail.split_once(')').map(|(_, tail)| (label, tail)));
        match link {
            Some((label, tail)) if !label.contains('[') => {
                // A pull request's number means nothing in a dialog.
                if !label.starts_with('#') {
                    linked.push_str(label);
                }
                rest = tail;
            }
            _ => {
                linked.push('[');
                rest = after;
            }
        }
    }
    linked.push_str(rest);
    let mut text = String::new();
    let mut characters = linked.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' if characters.peek().is_some_and(char::is_ascii_punctuation) => {
                text.extend(characters.next());
            }
            '*' | '`' => {}
            _ => text.push(character),
        }
    }
    text.trim_end_matches(|c: char| c == ',' || c.is_whitespace())
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use tauri::utils::config::BundleType;

    use super::*;

    #[test]
    fn only_a_signed_installer_or_appimage_updates_itself() {
        assert_eq!(
            Installed::of(true, Some(BundleType::Nsis)),
            Installed::UpdatesItself
        );
        assert_eq!(
            Installed::of(true, Some(BundleType::Msi)),
            Installed::UpdatesItself
        );
        assert_eq!(
            Installed::of(true, Some(BundleType::AppImage)),
            Installed::UpdatesItself
        );
        for package in [BundleType::Deb, BundleType::Rpm, BundleType::Pacman] {
            assert_eq!(
                Installed::of(true, Some(package)),
                Installed::ByPackageManager
            );
        }
        assert_eq!(Installed::of(true, None), Installed::NotUpdated);
        for bundle in [
            None,
            Some(BundleType::Nsis),
            Some(BundleType::AppImage),
            Some(BundleType::Deb),
        ] {
            assert_eq!(Installed::of(false, bundle), Installed::NotUpdated);
        }
        assert!(Installed::UpdatesItself.has_menu_item());
        assert!(Installed::ByPackageManager.has_menu_item());
        assert!(!Installed::NotUpdated.has_menu_item());
    }

    #[test]
    fn a_found_update_installs_by_itself_or_asks_first_as_chosen() {
        use Asked::{ByPerson, OnSchedule};
        use Installed::{ByPackageManager, UpdatesItself};
        assert_eq!(
            next(UpdatesItself, true, OnSchedule, None, "2.0.0"),
            Next::InstallOnQuit
        );
        assert_eq!(
            next(UpdatesItself, false, OnSchedule, None, "2.0.0"),
            Next::Ask
        );
        assert_eq!(
            next(UpdatesItself, true, ByPerson, None, "2.0.0"),
            Next::Ask
        );
        assert_eq!(
            next(UpdatesItself, false, ByPerson, None, "2.0.0"),
            Next::Ask
        );
        assert_eq!(
            next(ByPackageManager, true, OnSchedule, None, "2.0.0"),
            Next::PointToPackage
        );
        assert_eq!(
            next(ByPackageManager, true, OnSchedule, Some("2.0.0"), "2.0.0"),
            Next::Nothing
        );
        assert_eq!(
            next(ByPackageManager, true, OnSchedule, Some("1.9.0"), "2.0.0"),
            Next::PointToPackage
        );
        assert_eq!(
            next(ByPackageManager, true, ByPerson, Some("2.0.0"), "2.0.0"),
            Next::PointToPackage
        );
    }

    #[test]
    fn installing_by_hand_drops_an_older_download_that_waited_for_the_quit() {
        let staged = Staged::<()>::default();
        staged.hold("2.0.0", (), vec![2]);
        assert!(staged.holds("2.0.0") && !staged.holds("2.1.0"));
        let manual_check = staged.check.try_lock().unwrap();
        assert!(staged.check.try_lock().is_err());
        assert_eq!(staged.take_for("2.1.0"), None);
        assert_eq!(staged.take(), None);
        drop(manual_check);

        staged.hold("2.1.0", (), vec![21]);
        assert_eq!(staged.take_for("2.1.0"), Some(vec![21]));
        assert!(!staged.holds("2.1.0"));

        staged.hold("2.1.0", (), vec![21]);
        assert_eq!(staged.take(), Some(((), vec![21])));
        assert_eq!(staged.take(), None);
    }

    const NOTES: &str = "Kaeso 3.4.6 fixes the Mac app crash on launch and reworks the docs.\n\n### Highlights\n\n- **Mac app opens again.** 3\\.4.5 of the app crashed on every start. [#1822](https://github.com/logicplanes/kaeso/pull/1822)\n- **Better docs search.** Results rank by relevance, see [the docs](https://docs.kaeso.app/). [#1805](https://github.com/logicplanes/kaeso/pull/1805), [#1806](https://github.com/logicplanes/kaeso/pull/1806)\n\n### Added\n\n- The docs search ranks results in three groups. [#1805](https://github.com/logicplanes/kaeso/pull/1805)\n\n**Contributors:** @someone\n";

    #[test]
    fn whats_new_is_the_summary_and_the_highlights_in_plain_text() {
        assert_eq!(
            whats_new(Some(NOTES), 1000).as_deref(),
            Some(
                "Kaeso 3.4.6 fixes the Mac app crash on launch and reworks the docs.\n\n• Mac app opens again. 3.4.5 of the app crashed on every start.\n• Better docs search. Results rank by relevance, see the docs."
            )
        );
    }

    #[test]
    fn whats_new_without_highlights_takes_the_first_changes_and_stops_at_the_limit() {
        let notes = "### Fixed\n\n- **Desktop:** One fix that is fairly long. [#1](https://example.com/1)\n- Another fix. [#2](https://example.com/2)\n";
        assert_eq!(
            whats_new(Some(notes), 1000).as_deref(),
            Some("• Desktop: One fix that is fairly long.\n• Another fix.")
        );
        assert_eq!(
            whats_new(Some(notes), 45).as_deref(),
            Some("• Desktop: One fix that is fairly long.\n…")
        );
    }

    #[test]
    fn a_feed_with_a_link_or_nothing_has_no_whats_new() {
        assert_eq!(
            whats_new(
                Some("https://github.com/logicplanes/kaeso/releases/tag/v1.0.0"),
                1000
            ),
            None
        );
        assert_eq!(whats_new(Some("  "), 1000), None);
        assert_eq!(whats_new(None, 1000), None);
    }
}

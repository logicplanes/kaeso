use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::window::{Color, WindowBuilder};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, Url, Webview, WebviewUrl, WebviewWindowBuilder,
    Window, WindowEvent,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogBuilder, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;
use time::OffsetDateTime;
use uuid::Uuid;

use kaeso_instances::address::{self, AddressProblem};
use kaeso_instances::paths;

use crate::instances::{Instance, InstanceStore, Refused, Seen, Trouble};
use crate::menu::{self, Command, Showing};
use crate::policy::{self, FirstPage, Navigation, NewWindow};
use crate::probe::{self, Problem};
use crate::question::{self, Question};
use crate::settings::{Settings, WindowFrame, zoom_step};
use crate::shell::{self, Platform, ShellInstall, ShellMessage, ShellUpdates, Theme};
use crate::sign_in::{Attempt, Outcome};
use crate::text::Locale;
use crate::{downloads, layout, local, updates};

const APP: &str = "Kaeso";
pub const MAIN: &str = "main";
pub const UI: &str = "ui";
const PAGE: &str = "instance-";
const CHANGED: &str = "changed";
// How soon a change the kaeso command or another app makes to the list shows here.
const LOOK: Duration = Duration::from_millis(500);
const TO_READ: Duration = Duration::from_millis(1500);
const DOCUMENTATION: &str = "https://docs.kaeso.app/console/desktop-app-windows-linux";
const REPOSITORY: &str = "https://github.com/logicplanes/kaeso";
const SETTINGS: &str = "/settings/account/appearance";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Front {
    Selector,
    Connecting { instance: Uuid },
    Problem { instance: Uuid, problem: Problem },
    Page { instance: Uuid },
}

impl Front {
    pub const fn instance(self) -> Option<Uuid> {
        match self {
            Self::Selector => None,
            Self::Connecting { instance }
            | Self::Problem { instance, .. }
            | Self::Page { instance } => Some(instance),
        }
    }

    pub const fn page(self) -> Option<Uuid> {
        match self {
            Self::Page { instance } => Some(instance),
            _ => None,
        }
    }
}

pub struct Kaeso {
    locale: Locale,
    platform: Platform,
    folder: PathBuf,
    store: Mutex<InstanceStore>,
    settings: Mutex<Settings>,
    front: Mutex<Front>,
    current: Mutex<Option<Uuid>>,
    handoff: Mutex<HashMap<Uuid, bool>>,
    themes: Mutex<HashMap<Uuid, Option<Theme>>>,
    // The instances whose page was reloaded while the install didn't answer, so it holds the web view's own error.
    failed: Mutex<HashSet<Uuid>>,
    // The install that was just set up, until its page opens.
    ready: Mutex<Option<Uuid>>,
    // The instance whose page waits until the window is no longer minimized.
    unseen: Mutex<Option<Uuid>>,
    attempt: Mutex<Option<Attempt>>,
    saving: Mutex<HashMap<String, PathBuf>>,
    popups: AtomicU32,
    asking: Mutex<policy::Asking>,
}

// A panic while a lock is held leaves plain data behind, never a half-made change, so the app keeps going with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn state(app: &AppHandle) -> State<'_, Kaeso> {
    app.state::<Kaeso>()
}

fn label(instance: Uuid) -> String {
    format!("{PAGE}{instance}")
}

fn instance_of(label: &str) -> Option<Uuid> {
    label
        .strip_prefix(PAGE)
        .and_then(|id| Uuid::parse_str(id).ok())
}

pub fn front(app: &AppHandle) -> Front {
    *lock(&state(app).front)
}

pub fn focused(app: &AppHandle) -> bool {
    app.get_window(MAIN)
        .is_some_and(|window| window.is_focused().unwrap_or(false))
}

// The app's own page is on screen and somebody is there to see it.
pub fn looked_at(app: &AppHandle) -> bool {
    front(app).page().is_none() && focused(app)
}

pub fn in_front(app: &AppHandle) -> Option<Instance> {
    instance(app, front(app).instance()?)
}

pub fn selects(app: &AppHandle) {
    show_ui(app, Front::Selector);
}

pub fn updates_local(app: &AppHandle, id: Uuid) -> bool {
    lock(&state(app).settings).updates_local(id)
}

pub fn set_updates_local(app: &AppHandle, id: Uuid, automatic: bool) {
    lock(&state(app).settings).set_updates_local(id, automatic);
}

// The console of an install that was updated is a newer one.
pub fn reloads(app: &AppHandle, id: Uuid) {
    lock(&state(app).failed).remove(&id);
    if let Some(page) = app.get_webview(&label(id)) {
        let _ = page.reload();
    }
}

pub fn instance_at(app: &AppHandle, url: &Url) -> Option<Uuid> {
    lock(&state(app).store).owner_of(url).map(|known| known.id)
}

fn instance(app: &AppHandle, id: Uuid) -> Option<Instance> {
    lock(&state(app).store).get(id).cloned()
}

fn data_folder(app: &AppHandle, instance: Uuid) -> PathBuf {
    state(app)
        .folder
        .join("instances")
        .join(instance.to_string())
}

pub fn open_url(app: &AppHandle, url: &Url) {
    let _ = app.opener().open_url(url.as_str(), None::<&str>);
}

fn ask_before_opening(app: &AppHandle, window: &str, url: &Url) {
    if !lock(&state(app).asking).begin(window) {
        return;
    }
    let locale = state(app).locale;
    let question = Question {
        title: locale.text("link.other_app.title"),
        body: url.to_string(),
        stay: locale.text("link.other_app.cancel"),
        act: locale.text("link.other_app.open"),
    };
    let (opener, url, asked_in) = (app.clone(), url.clone(), window.to_owned());
    question::ask(app, window, question, move |opens| {
        lock(&state(&opener).asking).end(&asked_in);
        if opens {
            open_url(&opener, &url);
        }
    });
}

#[derive(Serialize)]
struct Row {
    id: Uuid,
    name: String,
    address: String,
}

#[derive(Serialize)]
pub struct Snapshot {
    locale: &'static str,
    platform: &'static str,
    front: Front,
    ready: bool,
    current: Option<Uuid>,
    instances: Vec<Row>,
    trouble: Option<Trouble>,
    list: String,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum AddressCheck {
    Invalid {
        reason: &'static str,
    },
    Known {
        id: Uuid,
        name: String,
    },
    Kaeso {
        url: Url,
    },
    Problem {
        url: Url,
        address: String,
        problem: Problem,
    },
}

fn changed(app: &AppHandle) {
    let _ = app.emit_to(UI, CHANGED, ());
    refresh_menu(app);
}

fn showing(app: &AppHandle) -> Showing {
    let front = *lock(&state(app).front);
    Showing {
        page: front.page(),
        instance: front.instance(),
        updates: updates::Installed::current().has_menu_item(),
        hosts: local::hosts(app),
        local: local::in_front(app),
    }
}

pub fn refresh_menu(app: &AppHandle) {
    let kaeso = state(app);
    let showing = showing(app);
    // Building a menu waits for the main thread, which may itself be waiting for the store.
    let instances = lock(&kaeso.store).all().to_vec();
    let built = menu::build(app, kaeso.locale, kaeso.platform, &instances, showing);
    if let (Ok(built), Some(window)) = (built, app.get_window(MAIN)) {
        let _ = window.set_menu(built);
    }
}

fn pages(app: &AppHandle) -> Vec<(Uuid, Webview)> {
    app.webviews()
        .into_iter()
        .filter_map(|(label, webview)| instance_of(&label).map(|id| (id, webview)))
        .collect()
}

fn page(app: &AppHandle) -> Option<(Instance, Webview)> {
    let id = lock(&state(app).front).page()?;
    Some((instance(app, id)?, app.get_webview(&label(id))?))
}

// Only the instance's own page takes what the app sends it: a provider's sign-in page that is in front gets nothing.
fn own_page(app: &AppHandle) -> Option<(Instance, Webview)> {
    page(app).filter(|(instance, webview)| {
        webview
            .url()
            .is_ok_and(|url| address::same_origin(&url, &instance.url))
    })
}

fn set_title(app: &AppHandle, name: Option<&str>) {
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    let title = name.filter(|name| *name != APP).map_or_else(
        || APP.to_owned(),
        |name| state(app).locale.with("window.title", &[("name", name)]),
    );
    let _ = window.set_title(&title);
}

// What the app's own page stands on before it has loaded, so a dark desktop never sees a white window first.
const fn ground(theme: tauri::Theme) -> Color {
    match theme {
        tauri::Theme::Dark => Color(0, 0, 0, 255),
        _ => Color(255, 255, 255, 255),
    }
}

fn set_theme(app: &AppHandle, theme: Option<Theme>) {
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    let _ = window.set_theme(theme.map(|theme| match theme {
        Theme::Light => tauri::Theme::Light,
        Theme::Dark => tauri::Theme::Dark,
    }));
}

fn show_ui(app: &AppHandle, front: Front) {
    *lock(&state(app).front) = front;
    if let Some(ui) = app.get_webview(UI) {
        let others: Vec<Webview> = pages(app).into_iter().map(|(_, page)| page).collect();
        layout::bring_front(&ui, &others);
    }
    let name = front
        .instance()
        .and_then(|id| instance(app, id))
        .map(|instance| instance.name);
    set_title(app, name.as_deref());
    set_theme(app, None);
    changed(app);
}

fn show_page(app: &AppHandle, known: &Instance) {
    let kaeso = state(app);
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    // Windows gives a minimized window no room, and a web view made in it stays black. A set-up ends while its window is
    // minimized often enough.
    if cfg!(windows)
        && app.get_webview(&label(known.id)).is_none()
        && window.is_minimized().unwrap_or(false)
    {
        *lock(&kaeso.unseen) = Some(known.id);
        return;
    }
    let failed = lock(&kaeso.failed).remove(&known.id);
    let link = local::take_link(app, known);
    let webview = match app.get_webview(&label(known.id)) {
        Some(webview) => {
            if let Some(link) = link {
                let _ = webview.navigate(link);
            } else if failed {
                let _ = webview.reload();
            }
            webview
        }
        None => match create_page(app, &window, known, link) {
            Ok(webview) => webview,
            Err(_) => {
                return show_ui(
                    app,
                    Front::Problem {
                        instance: known.id,
                        problem: Problem::Unreachable,
                    },
                );
            }
        },
    };
    let others: Vec<Webview> = pages(app)
        .into_iter()
        .filter(|(id, _)| *id != known.id)
        .map(|(_, page)| page)
        .chain(app.get_webview(UI))
        .collect();
    let zoom = lock(&kaeso.settings).zoom(known.id);
    let _ = webview.set_zoom(zoom);
    layout::bring_front(&webview, &others);
    *lock(&kaeso.front) = Front::Page { instance: known.id };
    *lock(&kaeso.current) = Some(known.id);
    *lock(&kaeso.ready) = None;
    let _ = lock(&kaeso.store).opened(known.id, OffsetDateTime::now_utc());
    set_title(app, Some(&known.name));
    let theme = lock(&kaeso.themes).get(&known.id).copied().flatten();
    set_theme(app, theme);
    changed(app);
}

fn seen_again(app: &AppHandle) {
    let minimized = app
        .get_window(MAIN)
        .is_none_or(|window| window.is_minimized().unwrap_or(false));
    if minimized {
        return;
    }
    let unseen = lock(&state(app).unseen).take();
    if let Some(id) = unseen
        && front(app).instance() == Some(id)
    {
        connects(app, id);
    }
}

fn allow_bridge(app: &AppHandle, known: &Instance) {
    if let Some(capability) = shell::bridge(known.id, &label(known.id), &known.url) {
        let _ = app.add_capability(capability);
    }
}

#[cfg(windows)]
fn open_menu(app: &AppHandle, key: Option<char>) {
    if let Some(window) = app.get_window(MAIN) {
        crate::accelerators::open_menu(&window, key);
    }
}

#[cfg(windows)]
fn listen_for_shortcuts(app: &AppHandle, webview: &Webview) {
    let app = app.clone();
    let locale = state(&app).locale;
    crate::accelerators::listen(webview, locale, move |pressed| {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || act(&handle, pressed));
    });
}

#[cfg(not(windows))]
const fn listen_for_shortcuts(_: &AppHandle, _: &Webview) {}

fn act(app: &AppHandle, pressed: menu::Pressed) {
    match pressed {
        #[cfg(windows)]
        menu::Pressed::Menu(key) => open_menu(app, Some(key)),
        #[cfg(windows)]
        menu::Pressed::MenuBar => open_menu(app, None),
        #[cfg(not(windows))]
        menu::Pressed::Menu(_) | menu::Pressed::MenuBar => {}
        menu::Pressed::Command(command) if showing(app).offers(command) => run(app, command),
        menu::Pressed::Command(_) => {}
        menu::Pressed::Instance(place) => {
            let known = lock(&state(app).store)
                .all()
                .get(place)
                .map(|known| known.id);
            if let Some(id) = known {
                open(app, id);
            }
        }
    }
}

// The window hears a key before the menu's accelerators and the web view do.
#[cfg(target_os = "linux")]
fn listen_for_unlisted_keys(app: &AppHandle, window: &Window) {
    use gtk::gdk::ModifierType;
    use gtk::glib::Propagation;
    use gtk::prelude::WidgetExt;

    let Ok(frame) = window.gtk_window() else {
        return;
    };
    let app = app.clone();
    frame.connect_key_press_event(move |_, event| {
        let held = event.state();
        let pressed = event.keyval().name().and_then(|name| {
            menu::unlisted(
                held.contains(ModifierType::CONTROL_MASK),
                held.contains(ModifierType::SHIFT_MASK),
                held.contains(ModifierType::MOD1_MASK),
                &name,
            )
        });
        match pressed {
            Some(pressed) => {
                act(&app, pressed);
                Propagation::Stop
            }
            None => Propagation::Proceed,
        }
    });
}

#[cfg(not(target_os = "linux"))]
const fn listen_for_unlisted_keys(_: &AppHandle, _: &Window) {}

fn create_page(
    app: &AppHandle,
    window: &Window,
    known: &Instance,
    link: Option<Url>,
) -> tauri::Result<Webview> {
    let kaeso = state(app);
    let id = known.id;
    let origin = known.url.clone();
    allow_bridge(app, known);

    let navigate = {
        let (app, origin) = (app.clone(), origin.clone());
        move |to: &Url| {
            let from = app
                .get_webview(&label(id))
                .and_then(|webview| webview.url().ok());
            let handoff = lock(&state(&app).handoff)
                .get(&id)
                .copied()
                .unwrap_or(false);
            match policy::navigation(to, from.as_ref(), &origin, handoff) {
                Navigation::Allow => true,
                Navigation::OpenExternally => {
                    open_url(&app, to);
                    false
                }
                Navigation::AskBeforeOpening => {
                    if lock(&state(&app).front).page() == Some(id) {
                        ask_before_opening(&app, MAIN, to);
                    }
                    false
                }
                Navigation::SignInInBrowser => {
                    sign_in(&app, id, false);
                    false
                }
            }
        }
    };

    let open = {
        let (app, origin, name) = (app.clone(), origin.clone(), known.name.clone());
        move |url: Url, features| match policy::new_window(&url, &origin) {
            NewWindow::OpenExternally => {
                open_url(&app, &url);
                NewWindowResponse::Deny
            }
            NewWindow::AskBeforeOpening => {
                if lock(&state(&app).front).page() == Some(id) {
                    ask_before_opening(&app, MAIN, &url);
                }
                NewWindowResponse::Deny
            }
            NewWindow::OpenInApp => {
                let number = state(&app).popups.fetch_add(1, Ordering::Relaxed);
                let Ok(blank) = Url::parse("about:blank") else {
                    return NewWindowResponse::Deny;
                };
                let waits = policy::starts_empty(&url)
                    && app
                        .get_webview(&label(id))
                        .and_then(|webview| webview.url().ok())
                        .is_some_and(|page| address::same_origin(&page, &origin));
                let origin = origin.clone();
                let opener = app.clone();
                let popup = format!("opened-{number}");
                let asking_from = popup.clone();
                let unseen = AtomicBool::new(waits);
                let built = WebviewWindowBuilder::new(&app, popup, WebviewUrl::External(blank))
                    .window_features(features)
                    .title(&name)
                    .visible(!waits)
                    .on_document_title_changed({
                        let name = name.clone();
                        move |window, title| {
                            let _ = window.set_title(policy::popup_title(&title, &name));
                        }
                    })
                    .data_directory(data_folder(&app, id))
                    .on_navigation(move |to| {
                        if unseen.load(Ordering::Relaxed) {
                            let window = || opener.get_webview_window(&asking_from);
                            match policy::first_page(to, &origin) {
                                FirstPage::NotYet => return true,
                                FirstPage::OpenInBrowser => {
                                    open_url(&opener, to);
                                    if let Some(window) = window() {
                                        let _ = window.close();
                                    }
                                    return false;
                                }
                                FirstPage::OpenInApp => {
                                    unseen.store(false, Ordering::Relaxed);
                                    if let Some(window) = window() {
                                        let _ = window.show();
                                        let _ = window.set_focus();
                                    }
                                }
                            }
                        }
                        match policy::popup_navigation(to) {
                            Navigation::Allow | Navigation::SignInInBrowser => true,
                            Navigation::OpenExternally => {
                                open_url(&opener, to);
                                false
                            }
                            Navigation::AskBeforeOpening => {
                                ask_before_opening(&opener, &asking_from, to);
                                false
                            }
                        }
                    })
                    .build();
                built.map_or(NewWindowResponse::Deny, |window| {
                    NewWindowResponse::Create { window }
                })
            }
        }
    };

    let download = {
        let app = app.clone();
        move |_: Webview, event: DownloadEvent<'_>| {
            let kaeso = state(&app);
            match event {
                DownloadEvent::Requested { url, destination } => {
                    let Ok(folder) = app.path().download_dir() else {
                        return false;
                    };
                    let suggested = destination
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .or_else(|| {
                            url.path_segments()
                                .and_then(|mut parts| parts.next_back().map(str::to_owned))
                        })
                        .unwrap_or_default();
                    *destination =
                        downloads::destination(&folder, &suggested, |path| path.exists());
                    lock(&kaeso.saving).insert(url.to_string(), destination.clone());
                    true
                }
                DownloadEvent::Finished { url, path, success } => {
                    let saved = lock(&kaeso.saving).remove(url.as_str()).or(path);
                    match saved {
                        Some(path) if success => {
                            let _ = app.opener().reveal_item_in_dir(path);
                        }
                        saved => {
                            let name = saved
                                .and_then(|path| {
                                    path.file_name()
                                        .map(|name| name.to_string_lossy().into_owned())
                                })
                                .unwrap_or_else(|| downloads::file_name(url.path()));
                            let locale = kaeso.locale;
                            message(
                                &app,
                                locale.with("download.failed.body", &[("name", &name)]),
                            )
                            .title(locale.text("download.failed.title"))
                            .kind(MessageDialogKind::Warning)
                            .show(|_| {});
                        }
                    }
                    true
                }
                _ => true,
            }
        }
    };

    let builder = WebviewBuilder::new(label(id), WebviewUrl::External(link.unwrap_or(origin)))
        .data_directory(data_folder(app, id))
        .initialization_script(shell::script(
            kaeso.platform,
            &known.url,
            shell_updates(app).as_ref(),
            shell_install(app, id),
        ))
        .zoom_hotkeys_enabled(false)
        .devtools(cfg!(debug_assertions))
        .auto_resize()
        .on_page_load({
            let own = known.url.clone();
            move |page, load| {
                // The script a page starts with was written when its web view was made; a reload may follow a newer
                // choice. Another site's page, such as an identity provider's, never hears it.
                if load.event() == PageLoadEvent::Finished && address::same_origin(load.url(), &own)
                {
                    if let Some(updates) = shell_updates(page.app_handle()) {
                        let _ = page.eval(shell::updates_event(&updates, &own));
                    }
                    let install = shell_install(page.app_handle(), id);
                    let _ = page.eval(shell::install_event(install, &own));
                }
            }
        })
        .on_navigation(navigate)
        .on_new_window(open)
        .on_download(download);
    let page = layout::add_child(window, builder)?;
    listen_for_shortcuts(app, &page);
    Ok(page)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wants {
    // Somebody chose the instance, so an install on this computer that is stopped starts.
    Opened,
    // A launch, a reload or a new try starts nothing on its own.
    Shown,
    // The command has just done what it can for the install.
    AsItIs,
}

pub fn open(app: &AppHandle, id: Uuid) {
    show(app, id, Wants::Opened);
}

// An install that somebody stopped, restarted or updated has another page than the web view still holds.
pub fn loads_anew(app: &AppHandle, id: Uuid) {
    if app.get_webview(&label(id)).is_some() {
        lock(&state(app).failed).insert(id);
    }
}

pub fn covers(app: &AppHandle, id: Uuid) {
    show_ui(app, Front::Connecting { instance: id });
}

// "Kaeso is ready" stays long enough to be read before the console takes its place.
pub async fn opens_when_read(app: &AppHandle, id: Uuid) {
    let front = Front::Connecting { instance: id };
    *lock(&state(app).ready) = Some(id);
    show_ui(app, front);
    tokio::time::sleep(TO_READ).await;
    if self::front(app) == front {
        connects(app, id);
    }
}

// What failed shows in place of the page, until the person has read it.
pub fn fails(app: &AppHandle, id: Uuid) {
    let problem = Problem::Unreachable;
    show_ui(
        app,
        Front::Problem {
            instance: id,
            problem,
        },
    );
}

pub fn connects(app: &AppHandle, id: Uuid) {
    let Some(known) = instance(app, id) else {
        return;
    };
    let (app, from) = (app.clone(), front(app));
    tauri::async_runtime::spawn(async move { connect(&app, known, from, Wants::AsItIs).await });
}

fn show(app: &AppHandle, id: Uuid, wants: Wants) {
    let Some(known) = instance(app, id) else {
        return show_ui(app, Front::Selector);
    };
    let front = Front::Connecting { instance: id };
    show_ui(app, front);
    let app = app.clone();
    tauri::async_runtime::spawn(async move { connect(&app, known, front, wants).await });
}

async fn connect(app: &AppHandle, known: Instance, from: Front, wants: Wants) {
    let result = probe::check(&known.url).await;
    let kaeso = state(app);
    if *lock(&kaeso.front) != from {
        return;
    }
    match result {
        Ok(methods) => {
            lock(&kaeso.handoff).insert(known.id, methods.app_handoff);
            if methods.set_up || wants == Wants::AsItIs || !local::fetches_link(app, &known).await {
                show_page(app, &known);
            }
        }
        Err(problem) if problem.has_page() => show_page(app, &known),
        Err(problem) => {
            if wants == Wants::Opened {
                local::see(app).await;
                // Looking takes a moment, in which the person may have gone elsewhere.
                if front(app) != from || local::starts(app, &known) {
                    return;
                }
            }
            let found = Front::Problem {
                instance: known.id,
                problem,
            };
            if found != from && front(app) == from {
                show_ui(app, found);
            }
        }
    }
}

fn sign_in(app: &AppHandle, id: Uuid, recent: bool) {
    let Some(known) = instance(app, id) else {
        return;
    };
    let kaeso = state(app);
    let mut pending = lock(&kaeso.attempt);
    // A second request of the same kind opens the same sign-in again, so the code that comes back still fits.
    let same = pending
        .as_ref()
        .is_some_and(|attempt| attempt.instance == id && attempt.recent == recent);
    if !same {
        *pending = Attempt::begin(id, known.url, recent);
    }
    let start = pending.as_ref().map(Attempt::start_url);
    drop(pending);
    if let Some(start) = start {
        open_url(app, &start);
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_window(MAIN) {
        let _ = window.hide();
    }
}

pub fn bring_forward(app: &AppHandle) {
    if let Some(window) = app.get_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn signed_in(app: &AppHandle, callback: &str) {
    let kaeso = state(app);
    let (id, outcome) = {
        let mut pending = lock(&kaeso.attempt);
        let Some(outcome) = pending
            .as_ref()
            .and_then(|attempt| attempt.outcome(callback))
        else {
            return;
        };
        let Some(attempt) = pending.take() else {
            return;
        };
        (attempt.instance, outcome)
    };
    bring_forward(app);
    let Some(known) = instance(app, id) else {
        return;
    };
    let Some(webview) = app.get_webview(&label(id)) else {
        return;
    };
    match outcome {
        Outcome::Page(url) => {
            let _ = webview.navigate(url);
            if lock(&kaeso.front).page() != Some(id) {
                show_page(app, &known);
            }
        }
        Outcome::Handoff { code, verifier } => {
            if webview
                .url()
                .is_ok_and(|url| address::same_origin(&url, &known.url))
            {
                let _ = webview.eval(shell::sign_in_code_event(&code, &verifier, &known.url));
            }
        }
    }
}

// What the console's Desktop page shows: only a copy that installs its own updates has a choice.
fn shell_updates(app: &AppHandle) -> Option<ShellUpdates> {
    (updates::Installed::current() == updates::Installed::UpdatesItself).then(|| ShellUpdates {
        automatic: lock(&state(app).settings).automatic_updates(),
        version: app.package_info().version.to_string(),
    })
}

fn choose_updates(app: &AppHandle, automatic: bool) {
    if updates::Installed::current() != updates::Installed::UpdatesItself {
        return;
    }
    lock(&state(app).settings).set_automatic_updates(automatic);
    let Some(chosen) = shell_updates(app) else {
        return;
    };
    for (id, page) in pages(app) {
        let Some(known) = instance(app, id) else {
            continue;
        };
        if page
            .url()
            .is_ok_and(|url| address::same_origin(&url, &known.url))
        {
            let _ = page.eval(shell::updates_event(&chosen, &known.url));
        }
    }
}

fn shell_install(app: &AppHandle, id: Uuid) -> Option<ShellInstall> {
    local::updated_here(app, id).map(|_| ShellInstall {
        automatic: updates_local(app, id),
    })
}

// The command finds an install only after its page has begun, and the choice is also made in the app's own list.
pub fn tell_installs(app: &AppHandle) {
    for (id, page) in pages(app) {
        let Some(known) = instance(app, id) else {
            continue;
        };
        if page
            .url()
            .is_ok_and(|url| address::same_origin(&url, &known.url))
        {
            let _ = page.eval(shell::install_event(shell_install(app, id), &known.url));
        }
    }
}

pub fn update_choice(app: &AppHandle) -> (bool, Option<String>) {
    let kaeso = state(app);
    let settings = lock(&kaeso.settings);
    (
        settings.automatic_updates(),
        settings.told_version().map(str::to_owned),
    )
}

pub fn remember_told(app: &AppHandle, version: &str) {
    lock(&state(app).settings).set_told_version(version);
}

pub fn remember_window(app: &AppHandle) {
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    let kaeso = state(app);
    let maximized = window.is_maximized().unwrap_or(false);
    let size = (!maximized && !window.is_fullscreen().unwrap_or(false))
        .then(|| window.inner_size().ok().zip(window.scale_factor().ok()))
        .flatten()
        .map(|(size, scale)| size.to_logical::<f64>(scale));
    let mut settings = lock(&kaeso.settings);
    let mut frame = settings.window();
    frame.maximized = maximized;
    if let Some(size) = size {
        frame.width = size.width;
        frame.height = size.height;
    }
    settings.set_window(frame);
}

fn zoom(app: &AppHandle, by: i32) {
    let Some((known, webview)) = page(app) else {
        return;
    };
    let kaeso = state(app);
    let mut settings = lock(&kaeso.settings);
    let zoom = if by == 0 {
        1.0
    } else {
        zoom_step(settings.zoom(known.id), by)
    };
    settings.set_zoom(known.id, zoom);
    drop(settings);
    let _ = webview.set_zoom(zoom);
}

// A dialog without a parent opens wherever the window manager likes instead of over the app's window.
pub fn message(app: &AppHandle, body: String) -> MessageDialogBuilder<tauri::Wry> {
    let dialog = app.dialog().message(body);
    match app.get_window(MAIN) {
        Some(window) => dialog.parent(&window),
        None => dialog,
    }
}

fn about(app: &AppHandle) {
    let locale = state(app).locale;
    let version = app.package_info().version.to_string();
    message(app, locale.with("about.body", &[("version", &version)]))
        .title(locale.text("about.title"))
        .kind(MessageDialogKind::Info)
        .show(|_| {});
}

// The web view shows an error of its own for a page it can't load, with no way on. The app's problem screen
// takes its place, and showing the page again loads it anew.
fn check_reload(app: &AppHandle, known: Instance) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Err(problem) = probe::check(&known.url).await else {
            return;
        };
        let kaeso = state(&app);
        if problem.has_page() || *lock(&kaeso.front) != (Front::Page { instance: known.id }) {
            return;
        }
        lock(&kaeso.failed).insert(known.id);
        show_ui(
            &app,
            Front::Problem {
                instance: known.id,
                problem,
            },
        );
    });
}

// The page takes a setup link's token out of its address, but only once it runs.
fn without_token(mut url: Url) -> Url {
    if url.fragment().is_some_and(|part| part.contains("token=")) {
        url.set_fragment(None);
    }
    url
}

fn leave_once_asked(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if local::may_leave(&app, hide).await {
            app.exit(0);
        }
    });
}

fn run(app: &AppHandle, command: Command) {
    let kaeso = state(app);
    match command {
        Command::AddInstance | Command::SwitchInstance => {
            show_ui(app, Front::Selector);
            local::to_list(app);
        }
        Command::Quit => {
            remember_window(app);
            if local::works(app) {
                leave_once_asked(app);
            } else {
                app.exit(0);
            }
        }
        Command::Reload => {
            let front = *lock(&kaeso.front);
            if let Some((known, webview)) = page(app) {
                let _ = webview.reload();
                check_reload(app, known);
            } else if let Some(id) = front.instance() {
                show(app, id, Wants::Shown);
            }
        }
        Command::Print => {
            if let Some((_, webview)) = page(app) {
                let _ = webview.print();
            }
        }
        Command::Back | Command::Forward => {
            if let Some((_, webview)) = page(app) {
                let _ = webview.eval(if command == Command::Back {
                    "window.history.back();"
                } else {
                    "window.history.forward();"
                });
            }
        }
        Command::Settings => {
            if let Some((_, webview)) = own_page(app) {
                let _ = webview.eval(shell::show_path(SETTINGS));
            }
        }
        Command::ToggleSidebar => {
            if let Some((_, webview)) = own_page(app) {
                let _ = webview.eval(shell::toggle_sidebar_event());
            }
        }
        Command::ActualSize => zoom(app, 0),
        Command::ZoomIn => zoom(app, 1),
        Command::ZoomOut => zoom(app, -1),
        Command::FullScreen => {
            if let Some(window) = app.get_window(MAIN) {
                let _ = window.set_fullscreen(!window.is_fullscreen().unwrap_or(false));
            }
        }
        Command::OpenInBrowser => {
            if let Some(url) = page(app)
                .and_then(|(_, webview)| webview.url().ok())
                .filter(|url| matches!(url.scheme(), "http" | "https"))
            {
                open_url(app, &without_token(url));
            }
        }
        Command::CopyAddress => {
            if let Some(url) = page(app).and_then(|(_, webview)| webview.url().ok()) {
                let _ = app.clipboard().write_text(without_token(url).as_str());
            }
        }
        Command::Help => {
            if let Ok(url) = Url::parse(DOCUMENTATION) {
                open_url(app, &url);
            }
        }
        Command::GitHub => {
            if let Ok(url) = Url::parse(REPOSITORY) {
                open_url(app, &url);
            }
        }
        Command::Updates => {
            tauri::async_runtime::spawn(updates::check(
                app.clone(),
                kaeso.locale,
                updates::Asked::ByPerson,
            ));
        }
        Command::About => about(app),
        Command::NewLocal
        | Command::StartLocal
        | Command::StopLocal
        | Command::RestartLocal
        | Command::LocalLog
        | Command::CopyApiAddress
        | Command::ShowFolder
        | Command::DeleteLocal => local::run(app, command),
    }
}

#[tauri::command]
fn snapshot(kaeso: State<'_, Kaeso>) -> Snapshot {
    let front = *lock(&kaeso.front);
    let store = lock(&kaeso.store);
    Snapshot {
        locale: kaeso.locale.tag(),
        platform: kaeso.platform.name(),
        front,
        ready: front.instance().is_some() && front.instance() == *lock(&kaeso.ready),
        current: *lock(&kaeso.current),
        trouble: store.trouble(),
        list: store.path().display().to_string(),
        instances: store
            .all()
            .iter()
            .map(|instance| Row {
                id: instance.id,
                name: instance.name.clone(),
                address: address::label(&instance.url),
            })
            .collect(),
    }
}

#[tauri::command]
async fn check_address(app: AppHandle, text: String) -> AddressCheck {
    let url = match address::normalize(&text) {
        Ok(url) => url,
        Err(problem) => {
            return AddressCheck::Invalid {
                reason: match problem {
                    AddressProblem::Empty | AddressProblem::Invalid => "empty",
                    AddressProblem::Insecure => "insecure",
                },
            };
        }
    };
    if let Some(known) = lock(&state(&app).store).owner_of(&url) {
        return AddressCheck::Known {
            id: known.id,
            name: known.name.clone(),
        };
    }
    match probe::check(&url).await {
        Ok(_) => AddressCheck::Kaeso { url },
        Err(problem) => AddressCheck::Problem {
            address: address::label(&url),
            url,
            problem,
        },
    }
}

#[tauri::command]
async fn add_instance(app: AppHandle, address: String) -> Result<Uuid, ()> {
    let url = address::normalize(&address).map_err(|_| ())?;
    let id = lock(&state(&app).store)
        .add(url, OffsetDateTime::now_utc())
        .map_err(|_| ())?;
    open(&app, id);
    Ok(id)
}

#[tauri::command]
async fn open_instance(app: AppHandle, id: Uuid) {
    open(&app, id);
}

// The problem stays on screen while the app asks again, so an install that is still down changes nothing.
#[tauri::command]
async fn retry_instance(app: AppHandle, id: Uuid, starts: bool) {
    let front = *lock(&state(&app).front);
    if front.instance() != Some(id) || !matches!(front, Front::Problem { .. }) {
        return;
    }
    if let Some(known) = instance(&app, id) {
        let wants = if starts { Wants::Shown } else { Wants::AsItIs };
        connect(&app, known, front, wants).await;
    }
}

#[tauri::command]
fn rename_instance(app: AppHandle, id: Uuid, name: String) -> Result<(), Refused> {
    lock(&state(&app).store).rename(id, &name)?;
    if lock(&state(&app).front).instance() == Some(id) {
        set_title(&app, Some(name.trim()));
    }
    changed(&app);
    Ok(())
}

#[tauri::command]
async fn remove_instance(app: AppHandle, id: Uuid) -> Result<(), ()> {
    let kaeso = state(&app);
    lock(&kaeso.store).remove(id).map_err(|_| ())?;
    forget(&app, id);
    changed(&app);
    Ok(())
}

#[tauri::command]
fn move_instance(app: AppHandle, id: Uuid, to: usize) -> Result<(), ()> {
    lock(&state(&app).store).reorder(id, to).map_err(|_| ())?;
    changed(&app);
    Ok(())
}

#[tauri::command]
fn show_selector(app: AppHandle) {
    show_ui(&app, Front::Selector);
}

#[tauri::command]
async fn close_selector(app: AppHandle) {
    let current = *lock(&state(&app).current);
    if let Some(known) = current.and_then(|id| instance(&app, id))
        && app.get_webview(&label(known.id)).is_some()
    {
        if lock(&state(&app).failed).contains(&known.id) {
            open(&app, known.id);
        } else {
            show_page(&app, &known);
        }
    }
}

#[tauri::command]
fn open_in_browser(app: AppHandle, id: Uuid) {
    if let Some(known) = instance(&app, id) {
        open_url(&app, &known.url);
    }
}

#[tauri::command]
fn copy_address(app: AppHandle, id: Uuid) {
    if let Some(known) = instance(&app, id) {
        let _ = app.clipboard().write_text(known.url.as_str());
    }
}

// The capability lets only an instance's own origin call this, and only in that instance's web view; the checks here
// hold even if a page were to navigate between the call and its arrival.
#[tauri::command]
fn shell_post(app: AppHandle, webview: Webview, message: Value) {
    let Some(id) = instance_of(webview.label()) else {
        return;
    };
    let Some(known) = instance(&app, id) else {
        return;
    };
    let Some(message) = ShellMessage::read(&message) else {
        return;
    };
    let own = webview
        .url()
        .is_ok_and(|url| address::same_origin(&url, &known.url));
    if message.needs_instance_origin() && !own {
        return;
    }
    let kaeso = state(&app);
    let in_front = lock(&kaeso.front).page() == Some(id);
    match message {
        ShellMessage::Theme(theme) => {
            lock(&kaeso.themes).insert(id, theme);
            if in_front {
                set_theme(&app, theme);
            }
        }
        ShellMessage::SwitchInstance if in_front => show_ui(&app, Front::Selector),
        ShellMessage::BrowserSignIn { recent } if in_front => sign_in(&app, id, recent),
        ShellMessage::Updates { automatic } => choose_updates(&app, automatic),
        ShellMessage::CheckForUpdates if in_front => run(&app, Command::Updates),
        ShellMessage::Install { automatic } => local::set_automatic(&app, id, automatic),
        ShellMessage::UpdateInstall if in_front => local::update(&app, id),
        ShellMessage::OpenLink(link)
            if in_front
                && policy::opens_in_browser(&link, webview.url().ok().as_ref(), &known.url) =>
        {
            open_url(&app, &link);
        }
        _ => {}
    }
}

// Everything the app keeps for an instance that left the list, here or through the kaeso command.
fn forget(app: &AppHandle, id: Uuid) {
    let kaeso = state(app);
    if let Some(webview) = app.get_webview(&label(id)) {
        let _ = webview.clear_all_browsing_data();
        let _ = webview.close();
    }
    let _ = std::fs::remove_dir_all(data_folder(app, id));
    lock(&kaeso.settings).forget(id);
    lock(&kaeso.handoff).remove(&id);
    lock(&kaeso.themes).remove(&id);
    lock(&kaeso.failed).remove(&id);
    local::forget(app, id);
    set_updates_local(app, id, false);
    let mut current = lock(&kaeso.current);
    if *current == Some(id) {
        *current = None;
    }
}

pub fn look(app: &AppHandle) {
    let kaeso = state(app);
    let Seen { changed: any, gone } = lock(&kaeso.store).refresh();
    if !any {
        return;
    }
    let front = *lock(&kaeso.front);
    for id in &gone {
        forget(app, *id);
    }
    match front.instance() {
        Some(id) if gone.contains(&id) => return show_ui(app, Front::Selector),
        Some(id) => {
            let name = instance(app, id).map(|instance| instance.name);
            set_title(app, name.as_deref());
        }
        None => {}
    }
    changed(app);
}

// The list the app kept for itself before it shared one. An instance whose address the shared list already had
// under another id keeps its browsing data and zoom under that id.
fn adopt(folder: &Path, store: &mut InstanceStore, settings: &mut Settings) {
    let former = folder.join(paths::INSTANCES_FILE);
    let same = |a: &Path, b: &Path| {
        a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
    };
    if same(folder, store.folder()) {
        return;
    }
    let Ok(adopted) = store.adopt(&former) else {
        return;
    };
    for (from, to) in adopted.renumbered {
        let data = folder.join("instances");
        let (from_data, to_data) = (data.join(from.to_string()), data.join(to.to_string()));
        if !to_data.exists() {
            let _ = std::fs::rename(from_data, to_data);
        }
        settings.renumber(from, to);
    }
}

// A web view's folder outlives its instance when Windows still holds it open at removal; the next launch clears it.
fn sweep(folder: &Path, store: &InstanceStore) {
    if store.trouble().is_some() || store.absent() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder.join("instances")) else {
        return;
    };
    for entry in entries.flatten() {
        let known = entry
            .file_name()
            .to_str()
            .and_then(|name| Uuid::parse_str(name).ok())
            .is_some_and(|id| store.get(id).is_some());
        if !known {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let folder = app.path().app_data_dir()?;
    std::fs::create_dir_all(&folder)?;
    let mut settings = Settings::open(folder.join("settings.json"));
    let mut store = InstanceStore::open(paths::config_dir().unwrap_or_else(|| folder.clone()));
    adopt(&folder, &mut store, &mut settings);
    sweep(&folder, &store);
    let frame = settings.window();
    let locale = Locale::system();
    let platform = Platform::current();
    let first = store
        .most_recent()
        .or_else(|| store.all().first())
        .map(|instance| instance.id);
    let showing = Showing {
        page: None,
        instance: None,
        updates: updates::Installed::current().has_menu_item(),
        hosts: false,
        local: None,
    };
    let built = menu::build(app, locale, platform, store.all(), showing)?;
    app.manage(updates::Pending::default());
    app.manage(Kaeso {
        locale,
        platform,
        folder,
        store: Mutex::new(store),
        settings: Mutex::new(settings),
        front: Mutex::new(Front::Selector),
        current: Mutex::new(None),
        handoff: Mutex::new(HashMap::new()),
        themes: Mutex::new(HashMap::new()),
        failed: Mutex::new(HashSet::new()),
        ready: Mutex::new(None),
        unseen: Mutex::new(None),
        attempt: Mutex::new(None),
        saving: Mutex::new(HashMap::new()),
        popups: AtomicU32::new(0),
        asking: Mutex::new(policy::Asking::default()),
    });

    local::start(app, locale);

    let window = WindowBuilder::new(app, MAIN)
        .title(APP)
        .inner_size(frame.width, frame.height)
        .min_inner_size(WindowFrame::MIN_WIDTH, WindowFrame::MIN_HEIGHT)
        .maximized(frame.maximized)
        .menu(built)
        .build()?;
    let ui = WebviewBuilder::new(UI, WebviewUrl::App("index.html".into()))
        .zoom_hotkeys_enabled(false)
        .background_color(ground(window.theme().unwrap_or(tauri::Theme::Light)))
        .devtools(cfg!(debug_assertions))
        .auto_resize();
    let ui = layout::add_child(&window, ui)?;
    listen_for_shortcuts(app, &ui);
    listen_for_unlisted_keys(app, &window);

    {
        let app = app.clone();
        window.on_window_event(move |event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                remember_window(&app);
                if local::works(&app) {
                    api.prevent_close();
                    leave_once_asked(&app);
                }
            }
            WindowEvent::Focused(focused) => {
                seen_again(&app);
                local::focus(&app, MAIN, *focused);
            }
            WindowEvent::Resized(_) => seen_again(&app),
            WindowEvent::Destroyed => app.exit(0),
            // On Windows a menu bar keeps the light or dark look the window had when it was set.
            #[cfg(windows)]
            WindowEvent::ThemeChanged(_) => refresh_menu(&app),
            _ => {}
        });
    }
    {
        let handle = app.clone();
        app.on_menu_event(move |_, event| {
            let id = event.id().as_ref();
            if let Some(command) = Command::of(id) {
                run(&handle, command);
            } else if let Some(instance) = menu::instance_id(id) {
                open(&handle, instance);
            }
        });
    }
    {
        let handle = app.clone();
        app.deep_link().on_open_url(move |event| {
            for url in event.urls() {
                signed_in(&handle, url.as_str());
            }
        });
    }
    // An installer registers the kaeso scheme; an AppImage and a build run from its folder have none, so they register themselves.
    if cfg!(any(target_os = "linux", debug_assertions)) {
        let _ = app.deep_link().register_all();
    }

    if let Some(id) = first {
        show(app, id, Wants::Shown);
    }
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut every = tokio::time::interval(LOOK);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                look(&app);
            }
        });
    }
    updates::start(app, locale);
    Ok(())
}

pub fn run_app() {
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            bring_forward(app)
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init());
    if let Some(updater) = updates::plugin() {
        builder = builder.plugin(updater);
    }
    let built = builder
        .setup(|app| setup(app.handle()))
        .invoke_handler(tauri::generate_handler![
            snapshot,
            check_address,
            add_instance,
            open_instance,
            retry_instance,
            rename_instance,
            remove_instance,
            move_instance,
            show_selector,
            close_selector,
            open_in_browser,
            copy_address,
            local::local_state,
            local::local_look,
            local::local_set_up,
            local::local_start,
            local::local_stop,
            local::local_restart,
            local::local_update,
            local::local_remove,
            local::local_cancel,
            local::local_try_now,
            local::local_watch,
            local::local_dismiss,
            local::local_set_automatic,
            local::local_set_servers,
            local::local_show_log,
            local::local_follow_log,
            local::local_log_read,
            local::local_save_log,
            local::local_reveal,
            local::local_copy_api_address,
            local::local_copy_details,
            local::local_open_guide,
            local::local_open_notes,
            shell_post
        ])
        .build(tauri::generate_context!());
    match built {
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event {
                local::shut_down(app);
                updates::install_pending(app);
            }
        }),
        Err(error) => {
            #[allow(clippy::print_stderr)]
            {
                eprintln!("Kaeso couldn't start: {error}");
            }
            std::process::exit(1);
        }
    }
}

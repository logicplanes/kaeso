use std::collections::{HashMap, HashSet};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::utils::config::BundleType;
use tauri::{
    AppHandle, Emitter, Manager, State, Url, Webview, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Notify;
use uuid::Uuid;

use kaeso_instances::address;

use crate::app::{self, Front, UI};
use crate::host::{
    self, Action, Host, Install, InstallState, LogLine, Name, Outcome, Reason, Refusal, SetupLink,
    Task, View,
};
use crate::instances::{Instance, Refused};
use crate::menu::Command;
use crate::notice;
use crate::question::{self, Question};
use crate::shell::Platform;
use crate::text::Locale;

const CHANGED: &str = "local";
const LOGGED: &str = "local-log";
const LOG_SHOWN: &str = "local-log-shown";
const LOGS: &str = "log-";
const GO: &str = "go";
// A gentle look while the selector or a problem is on screen; anything the app does itself is seen at once.
const LOOK: Duration = Duration::from_secs(15);
const SERVER_GUIDE: &str = "https://docs.kaeso.app/self-hosting/installation";
const RELEASES: &str = "https://github.com/logicplanes/kaeso/releases/";
#[cfg(target_os = "linux")]
const OS_RELEASE: &str = "/etc/os-release";

pub struct Local {
    host: Arc<Host>,
    locale: Locale,
    // A link is here only for the moment until its instance's own page opens.
    links: Mutex<HashMap<Uuid, SetupLink>>,
    watched: Mutex<Option<Name>>,
    // The window of a log says when it has taken in what it got.
    read: Mutex<HashMap<String, Arc<Notify>>>,
    leaving: AtomicBool,
    // Somebody quit although something still worked.
    cut_off: AtomicBool,
    progress: Mutex<Option<Option<u64>>>,
    away: Mutex<Away>,
}

impl Local {
    fn links(&self) -> MutexGuard<'_, HashMap<Uuid, SetupLink>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self) -> MutexGuard<'_, HashMap<String, Arc<Notify>>> {
        self.read.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn watched(&self) -> MutexGuard<'_, Option<Name>> {
        self.watched.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn local(app: &AppHandle) -> State<'_, Local> {
    app.state::<Local>()
}

fn command(app: &AppHandle) -> Option<std::path::PathBuf> {
    // A debug build runs from its folder, which carries no command.
    #[cfg(debug_assertions)]
    if let Some(built) = std::env::var_os("KAESO_COMMAND") {
        return Some(built.into());
    }
    let in_appimage = tauri::utils::platform::bundle_type() == Some(BundleType::AppImage);
    host::carried(&app.path().resource_dir().ok()?, in_appimage)
}

pub fn start(app: &AppHandle, locale: Locale) {
    let host = Host::new(command(app), host::clean(std::env::vars_os(), locale));
    app.manage(Local {
        host: Arc::new(host),
        locale,
        links: Mutex::default(),
        watched: Mutex::default(),
        read: Mutex::default(),
        leaving: AtomicBool::new(false),
        cut_off: AtomicBool::new(false),
        progress: Mutex::new(None),
        away: Mutex::default(),
    });
    if !local(app).host.available() {
        return;
    }
    tauri::async_runtime::spawn(update_quietly(app.clone()));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut every = tokio::time::interval(LOOK);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            if app::looked_at(&app) {
                see(&app).await;
            }
        }
    });
}

fn changed(app: &AppHandle) {
    let _ = app.emit_to(UI, CHANGED, ());
}

fn show_progress(app: &AppHandle) {
    let kept = local(app);
    let progress = kept.host.progress();
    let mut shown = kept.progress.lock().unwrap_or_else(PoisonError::into_inner);
    if *shown != progress {
        *shown = progress;
        drop(shown);
        notice::progress(app, progress);
    }
}

pub async fn see(app: &AppHandle) {
    if local(app).host.look().await {
        changed(app);
        app::refresh_menu(app);
        app::tell_installs(app);
    }
}

async fn see_anew(app: &AppHandle) {
    if local(app).host.look_anew().await {
        changed(app);
        app::refresh_menu(app);
        app::tell_installs(app);
    }
}

pub fn look(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { see(&app).await });
}

fn name_of(app: &AppHandle, known: &Instance) -> Option<(Name, InstallState)> {
    local(app)
        .host
        .installs()
        .into_iter()
        .find(|install| address::same_origin(&install.url, &known.url))
        .map(|install| (install.name, install.state))
}

// Whether opening the instance started the install behind it, which then opens it once it answers.
pub fn starts(app: &AppHandle, known: &Instance) -> bool {
    match name_of(app, known) {
        // Without a running Docker nobody can say more than that the install isn't known to run.
        Some((name, InstallState::Stopped | InstallState::Unknown)) => comes_up(app, name),
        _ => false,
    }
}

// An install here that nobody has set up yet: the command makes a new link for it, as the terminal would.
pub async fn fetches_link(app: &AppHandle, known: &Instance) -> bool {
    if local(app).links().contains_key(&known.id) {
        return false;
    }
    if name_of(app, known).is_none() {
        see(app).await;
    }
    let Some((name, _)) = name_of(app, known) else {
        return false;
    };
    comes_up(app, name)
}

fn comes_up(app: &AppHandle, name: Name) -> bool {
    let task = Task::Start { name };
    matches!(begin(app, task), Ok(()) | Err(Refusal::Busy))
}

pub fn take_link(app: &AppHandle, known: &Instance) -> Option<Url> {
    let link = local(app).links().remove(&known.id)?;
    link.at(&known.url)
}

pub fn forget(app: &AppHandle, id: Uuid) {
    local(app).links().remove(&id);
}

// How long the app has been in the background before it takes an install down for a moment to update it.
const AWAY: Duration = Duration::from_secs(10 * 60);
const EVERY: Duration = Duration::from_secs(60);

// Which of the app's windows has the focus, and since when none has. The systems don't agree on whether one window gains it
// before the other loses it.
#[derive(Default)]
struct Away {
    focused: HashSet<String>,
    since: Option<Instant>,
}

impl Away {
    fn hears(&mut self, window: &str, focused: bool, now: Instant) {
        let there = !self.focused.is_empty();
        if focused {
            self.focused.insert(window.to_owned());
        } else {
            self.focused.remove(window);
        }
        if !self.focused.is_empty() {
            self.since = None;
        } else if there {
            self.since = Some(now);
        }
    }
}

pub fn focus(app: &AppHandle, window: &str, focused: bool) {
    local(app)
        .away
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .hears(window, focused, Instant::now());
    if focused {
        look(app);
    }
}

// The versions that didn't go in by themselves, and until when the app leaves each alone: without an end for one that needs a
// person, such as one with steps by hand.
type Left = HashMap<(Name, String), Option<Instant>>;

// Without a network the next try comes this much later.
const LATER: Duration = Duration::from_secs(60 * 60);

fn updates_now(
    installs: &[Install],
    chosen: impl Fn(Uuid) -> bool,
    away: Option<Duration>,
    works: bool,
    left: &Left,
) -> Option<(Name, String)> {
    if works || away.is_none_or(|away| away < AWAY) {
        return None;
    }
    installs
        .iter()
        // An install with an updater of its own keeps its own choice.
        .filter(|install| !install.updater && install.state == InstallState::Running)
        .filter(|install| install.instance.is_some_and(&chosen))
        .filter_map(|install| Some((install.name.clone(), install.update.clone()?)))
        .find(|update| {
            left.get(update)
                .is_none_or(|until| until.is_some_and(|until| until <= Instant::now()))
        })
}

async fn update_quietly(app: AppHandle) {
    let mut left = Left::new();
    let mut every = tokio::time::interval(EVERY);
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let next = |left: &Left| {
        let kept = local(&app);
        let away = kept
            .away
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .since;
        updates_now(
            &kept.host.installs(),
            |id| app::updates_local(&app, id),
            away.map(|since| since.elapsed()),
            !kept.host.working().is_empty() || kept.leaving.load(Ordering::Acquire),
            left,
        )
    };
    loop {
        every.tick().await;
        if next(&left).is_none() {
            continue;
        }
        // What was seen last may be hours old.
        see(&app).await;
        let Some((name, version)) = next(&left) else {
            continue;
        };
        let task = Task::Update {
            name: name.clone(),
            steps_read: false,
            by_itself: true,
        };
        let Ok(job) = local(&app).host.begin(task.clone()) else {
            continue;
        };
        let outcome = job
            .run(|| {
                changed(&app);
                show_progress(&app);
            })
            .await;
        if let Outcome::Failed(failure) = &outcome {
            let offline = matches!(
                failure.reason,
                Some(Reason::ReleaseUnreachable | Reason::ImageUnreachable)
            );
            let until = offline.then(|| Instant::now() + LATER);
            left.insert((name.clone(), version), until);
            // The install runs as before, so nobody needs to hear of it.
            if local(&app).host.changed_nothing(&name) {
                local(&app).host.dismiss(&name);
                changed(&app);
                // Somebody opened it meanwhile, and waits.
                if let Some(id) = instance_of(&app, &name)
                    && app::front(&app) == (Front::Connecting { instance: id })
                {
                    app::connects(&app, id);
                }
                continue;
            }
        }
        let done = matches!(outcome, Outcome::Done(_));
        ended(&app, &task, outcome, false).await;
        if done
            && let Some(id) = instance_of(&app, &name)
            && app::front(&app).page() == Some(id)
        {
            app::reloads(&app, id);
        }
    }
}

fn instance_of(app: &AppHandle, name: &Name) -> Option<Uuid> {
    let install = local(app).host.install(name)?;
    app::instance_at(app, &install.url)
}

fn begin(app: &AppHandle, task: Task) -> Result<(), Refusal> {
    // The app is about to end.
    if local(app).leaving.load(Ordering::Acquire) {
        return Err(Refusal::Busy);
    }
    let job = local(app).host.begin(task.clone())?;
    // The console of an install that stops or changes has nothing more to say, so the work itself comes to the front.
    if let Some(install) = local(app).host.install(task.name())
        && let Some(id) = app::instance_at(app, &install.url)
        && app::front(app).page() == Some(id)
    {
        app::covers(app, id);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // The page turns to something else as soon as it hears that the work is over.
        let watched = AtomicBool::new(false);
        let outcome = job
            .run(|| {
                let watches = local(&app).watched().as_ref() == Some(task.name());
                watched.store(watches, Ordering::Release);
                changed(&app);
                show_progress(&app);
            })
            .await;
        ended(&app, &task, outcome, watched.into_inner()).await;
    });
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    Open,
    Connect,
    // The app's own page says what went wrong.
    Fail,
    Stay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Done,
    Failed,
    Cancelled,
}

// `watched`: the app's own page shows this very work.
fn then(front: Front, watched: bool, action: Action, how: How, id: Uuid) -> Then {
    match front {
        // In another instance, or back in the list, a person goes on with what they do.
        Front::Selector if watched && how == How::Done => match action {
            Action::SetUp | Action::Start | Action::Update => Then::Open,
            Action::Stop | Action::Restart | Action::LocalServers | Action::Remove => Then::Stay,
        },
        Front::Connecting { instance } | Front::Problem { instance, .. } if instance == id => {
            // An install that failed to stop still answers, and its console would hide that.
            if how == How::Failed {
                Then::Fail
            } else {
                Then::Connect
            }
        }
        // Its console is in front, but what it shows no longer runs.
        Front::Page { instance } if instance == id && how == How::Failed => Then::Fail,
        _ => Then::Stay,
    }
}

async fn ended(app: &AppHandle, task: &Task, outcome: Outcome, watched: bool) {
    // The command writes the list of instances itself; the app reads it before it looks for the new one.
    app::look(app);
    let action = task.action();
    let how = match &outcome {
        Outcome::Done(_) => How::Done,
        Outcome::Failed(_) => How::Failed,
        Outcome::Cancelled => How::Cancelled,
    };
    // What runs now opens at once; a look at Docker first could take seconds.
    if how == How::Done && !matches!(action, Action::Stop | Action::Remove) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { see_anew(&app).await });
    } else {
        see_anew(app).await;
    }
    let instance = match &outcome {
        Outcome::Done(done) => done.instance,
        _ => None,
    }
    .or_else(|| instance_of(app, task.name()));
    tell(app, task, &outcome);
    let Some(id) = instance else {
        return;
    };
    // An update that was cancelled in time left everything as it was.
    if !matches!(action, Action::SetUp | Action::Start) && how != How::Cancelled {
        app::loads_anew(app, id);
    }
    let next = then(app::front(app), watched, action, how, id);
    // The command makes a new link at every start until somebody has an account, so one that nobody opens now is dropped.
    if matches!(next, Then::Open | Then::Connect)
        && let Outcome::Done(done) = &outcome
        && let Some(link) = done.setup.clone()
    {
        local(app).links().insert(id, link);
    }
    match next {
        Then::Open if action == Action::SetUp => app::opens_when_read(app, id).await,
        Then::Open | Then::Connect => app::connects(app, id),
        Then::Fail => app::fails(app, id),
        Then::Stay => {}
    }
}

fn tell(app: &AppHandle, task: &Task, outcome: &Outcome) {
    if app::focused(app) || local(app).leaving.load(Ordering::Acquire) {
        return;
    }
    let locale = local(app).locale;
    let (title, body) = match (task.action(), outcome) {
        (Action::SetUp, Outcome::Done(done)) if done.created => {
            ("local.ready.title", "local.notice.account")
        }
        (Action::SetUp | Action::Start, Outcome::Done(_)) => {
            ("local.ready.title", "local.notice.running")
        }
        (Action::Update, Outcome::Done(_)) => ("local.notice.updated", "local.notice.running"),
        (Action::SetUp, Outcome::Failed(_)) => ("local.notice.setUpFailed", "local.notice.look"),
        (Action::Start | Action::Restart, Outcome::Failed(_)) => {
            ("local.notice.startFailed", "local.notice.look")
        }
        (Action::Update, Outcome::Failed(_)) => ("local.notice.updateFailed", "local.notice.look"),
        _ => return,
    };
    let values = [("name", task.name().as_str())];
    notice::show(app, locale.with(title, &values), locale.with(body, &values));
}

pub fn works(app: &AppHandle) -> bool {
    !local(app).host.working().is_empty()
}

// Quitting stops what a person waits for, so the app asks them first. What must not stop halfway ends before the app does.
pub async fn may_leave(app: &AppHandle, waits: impl Fn(&AppHandle) + Send) -> bool {
    let kept = local(app);
    if kept.leaving.swap(true, Ordering::AcqRel) {
        return false;
    }
    let leaves = leaves(app, waits).await;
    // Once it leaves, nothing new begins.
    if !leaves {
        stays(app);
    }
    leaves
}

pub fn stays(app: &AppHandle) {
    local(app).leaving.store(false, Ordering::Release);
}

async fn leaves(app: &AppHandle, waits: impl Fn(&AppHandle) + Send) -> bool {
    let kept = local(app);
    for (action, name) in kept.host.interruptible() {
        let key = match action {
            Action::SetUp => "local.quit.setUp",
            Action::Update => "local.quit.update",
            _ => "local.quit.start",
        };
        if !quits(app, key, &name, "local.quit.stay").await {
            return false;
        }
    }
    waits(app);
    while !kept.host.shut_down().await {
        let Some(name) = kept.host.working().into_iter().next() else {
            break;
        };
        app::bring_forward(app);
        if quits(app, "local.quit.still", &name, "local.quit.wait").await {
            kept.cut_off.store(true, Ordering::Release);
            break;
        }
        waits(app);
    }
    true
}

async fn quits(app: &AppHandle, key: &str, name: &Name, stay: &str) -> bool {
    let locale = local(app).locale;
    let values = [("name", name.as_str())];
    let question = Question {
        title: locale.with(&format!("{key}.title"), &values),
        body: locale.with(&format!("{key}.body"), &values),
        stay: locale.text(stay),
        act: locale.text("local.quit.leave"),
    };
    let (answer, answered) = tokio::sync::oneshot::channel();
    question::ask(app, app::MAIN, question, move |leaves| {
        let _ = answer.send(leaves);
    });
    answered.await.unwrap_or(false)
}

pub fn shut_down(app: &AppHandle) {
    if let Some(local) = app.try_state::<Local>()
        && !local.cut_off.load(Ordering::Acquire)
    {
        tauri::async_runtime::block_on(local.host.shut_down());
    }
}

pub fn hosts(app: &AppHandle) -> bool {
    local(app).host.available()
}

// The install behind the instance in front, for the Instance menu.
pub fn in_front(app: &AppHandle) -> Option<InstallState> {
    let known = app::in_front(app)?;
    name_of(app, &known).map(|(_, state)| state)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "place", rename_all = "kebab-case")]
enum Place {
    List,
    SetUp,
    Delete { name: Name },
}

// The app's own page may stand on a set-up, which goes on while its person looks at the other instances.
pub fn to_list(app: &AppHandle) {
    let _ = app.emit_to(UI, GO, Place::List);
}

pub fn run(app: &AppHandle, command: Command) {
    if command == Command::NewLocal {
        app::selects(app);
        let _ = app.emit_to(UI, GO, Place::SetUp);
        return;
    }
    let known = app::in_front(app).and_then(|known| name_of(app, &known));
    let Some((name, _)) = known else { return };
    let _ = match command {
        Command::StartLocal => {
            comes_up(app, name);
            Ok(())
        }
        Command::StopLocal => begin(app, Task::Stop { name }),
        Command::RestartLocal => begin(app, Task::Restart { name }),
        // On Windows a window that is made inside an event's handler never appears.
        Command::LocalLog => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { show_log(&app, &name) });
            Ok(())
        }
        Command::CopyApiAddress => {
            copy_api_address(app, &name);
            Ok(())
        }
        Command::ShowFolder => {
            reveal(app, &name);
            Ok(())
        }
        Command::DeleteLocal => {
            app::selects(app);
            let _ = app.emit_to(UI, GO, Place::Delete { name });
            Ok(())
        }
        _ => Ok(()),
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Guide {
    Docker,
    DockerDesktop,
    Compose,
    // How an account gets to use Docker.
    Access,
    Server,
}

fn guide(guide: Guide, system: &str) -> String {
    let path = match guide {
        Guide::Docker if cfg!(windows) => "desktop/setup/install/windows-install/".to_owned(),
        Guide::Docker => format!("engine/install/{}", distribution(system)),
        Guide::DockerDesktop if cfg!(windows) => {
            "desktop/setup/install/windows-install/".to_owned()
        }
        Guide::DockerDesktop => "desktop/setup/install/linux/".to_owned(),
        Guide::Compose => "compose/install/".to_owned(),
        Guide::Access if cfg!(windows) => {
            "desktop/setup/install/windows-permission-requirements/".to_owned()
        }
        Guide::Access => "engine/install/linux-postinstall/".to_owned(),
        Guide::Server => return SERVER_GUIDE.to_owned(),
    };
    format!("https://docs.docker.com/{path}")
}

// Docker has a page of its own for these distributions; one that is built on another follows that one's.
fn distribution(os_release: &str) -> &'static str {
    let field = |name: &str| {
        os_release
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .map(|value| value.trim_matches(['"', '\'']))
            .unwrap_or_default()
    };
    let (id, like) = (field("ID"), field("ID_LIKE"));
    std::iter::once(id)
        .chain(like.split_whitespace())
        .find_map(|id| match id {
            "ubuntu" => Some("ubuntu/"),
            "debian" => Some("debian/"),
            "raspbian" => Some("raspberry-pi-os/"),
            "fedora" => Some("fedora/"),
            "rhel" => Some("rhel/"),
            "centos" => Some("centos/"),
            _ => None,
        })
        .unwrap_or_default()
}

fn os_release() -> String {
    #[cfg(target_os = "linux")]
    return std::fs::read_to_string(OS_RELEASE).unwrap_or_default();
    #[cfg(not(target_os = "linux"))]
    String::new()
}

#[derive(Serialize)]
pub struct Page {
    #[serde(flatten)]
    view: View,
    updates_itself: Vec<Name>,
}

#[tauri::command]
pub fn local_state(app: AppHandle) -> Page {
    let kept = local(&app);
    let installs = kept.host.installs().into_iter();
    Page {
        view: kept.host.view(),
        updates_itself: installs
            .filter(|install| {
                install
                    .instance
                    .is_some_and(|id| app::updates_local(&app, id))
            })
            .map(|install| install.name)
            .collect(),
    }
}

#[tauri::command]
pub fn local_set_automatic(app: AppHandle, name: Name, automatic: bool) {
    let install = local(&app).host.install(&name);
    if let Some(id) = install.and_then(|install| install.instance) {
        app::set_updates_local(&app, id, automatic);
    }
    changed(&app);
    app::tell_installs(&app);
}

// The install whose own console may set and ask for its updates here. One with an updater of its own is in its console's hands.
pub fn updated_here(app: &AppHandle, id: Uuid) -> Option<Name> {
    without_updater(&local(app).host.installs(), id)
}

fn without_updater(installs: &[Install], id: Uuid) -> Option<Name> {
    installs
        .iter()
        .find(|install| install.instance == Some(id) && !install.updater)
        .map(|install| install.name.clone())
}

pub fn set_automatic(app: &AppHandle, id: Uuid, automatic: bool) {
    if updated_here(app, id).is_some() {
        app::set_updates_local(app, id, automatic);
        changed(app);
        app::tell_installs(app);
    }
}

// To the newest release, which the command looks for anew. While something else is under way nothing begins.
pub fn update(app: &AppHandle, id: Uuid) {
    if let Some(name) = updated_here(app, id) {
        let _ = begin(
            app,
            Task::Update {
                name,
                steps_read: false,
                by_itself: false,
            },
        );
    }
}

#[tauri::command]
pub async fn local_look(app: AppHandle) {
    see(&app).await;
}

#[tauri::command]
pub async fn local_set_up(
    app: AppHandle,
    name: Name,
    port: Option<NonZeroU16>,
    local_servers: bool,
) -> Result<(), Refusal> {
    let task = Task::SetUp {
        name,
        port,
        local_servers,
    };
    begin(&app, task)
}

#[tauri::command]
pub async fn local_set_servers(app: AppHandle, name: Name, on: bool) -> Result<(), Refusal> {
    begin(&app, Task::LocalServers { name, on })
}

#[tauri::command]
pub async fn local_start(app: AppHandle, name: Name) -> Result<(), Refusal> {
    begin(&app, Task::Start { name })
}

#[tauri::command]
pub async fn local_stop(app: AppHandle, name: Name) -> Result<(), Refusal> {
    begin(&app, Task::Stop { name })
}

#[tauri::command]
pub async fn local_restart(app: AppHandle, name: Name) -> Result<(), Refusal> {
    begin(&app, Task::Restart { name })
}

#[tauri::command]
pub async fn local_update(app: AppHandle, name: Name, steps_read: bool) -> Result<(), Refusal> {
    let by_itself = false;
    begin(
        &app,
        Task::Update {
            name,
            steps_read,
            by_itself,
        },
    )
}

#[tauri::command]
pub async fn local_remove(
    app: AppHandle,
    name: Name,
    address: String,
    instance: Option<Uuid>,
) -> Result<(), Refusal> {
    let still = local(&app).host.is_still(&name, &address, instance).await;
    changed(&app);
    if !still.ok_or(Refusal::Unavailable)? {
        return Err(Refusal::Unknown);
    }
    begin(&app, Task::Remove { name })
}

#[tauri::command]
pub fn local_cancel(app: AppHandle, name: Name) {
    local(&app).host.cancel(&name);
}

#[tauri::command]
pub fn local_try_now(app: AppHandle, name: Name) {
    local(&app).host.try_now(&name);
}

#[tauri::command]
pub fn local_watch(app: AppHandle, name: Option<Name>) {
    *local(&app).watched() = name;
}

#[tauri::command]
pub fn local_copy_details(app: AppHandle, name: Name) {
    let home = std::env::home_dir();
    if let Some(details) = local(&app).host.details(&name, home.as_deref()) {
        let version = &app.package_info().version;
        let system = Platform::current().name();
        let text = format!("Kaeso {version} ({system})\n{details}");
        let _ = app.clipboard().write_text(text);
    }
}

#[tauri::command]
pub fn local_dismiss(app: AppHandle, name: Name) {
    local(&app).host.dismiss(&name);
    changed(&app);
}

fn log_window(name: &Name) -> String {
    format!("{LOGS}{name}")
}

// A window reads the log of the install it was opened for and no other.
fn log_of(webview: &Webview) -> Option<Name> {
    let name = webview.label().strip_prefix(LOGS)?;
    Name::try_from(name.to_owned()).ok()
}

pub fn show_log(app: &AppHandle, name: &Name) {
    let label = log_window(name);
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = app.emit_to(label, LOG_SHOWN, ());
        return;
    }
    let locale = local(app).locale;
    let page = WebviewUrl::App(format!("index.html?log={name}").into());
    let built = WebviewWindowBuilder::new(app, label, page)
        .title(locale.with("local.log.title", &[("name", name.as_str())]))
        .inner_size(900.0, 600.0)
        .min_inner_size(480.0, 320.0)
        .build();
    if let Ok(window) = built {
        let (app, name) = (app.clone(), name.clone());
        window.on_window_event(move |event| match event {
            // Whoever reads a log is there.
            WindowEvent::Focused(focused) => focus(&app, &log_window(&name), *focused),
            WindowEvent::Destroyed => {
                focus(&app, &log_window(&name), false);
                let kept = local(&app);
                kept.host.stop_log(&name);
                kept.read().remove(&log_window(&name));
            }
            _ => {}
        });
    }
}

#[tauri::command]
pub async fn local_show_log(app: AppHandle, name: Name) {
    show_log(&app, &name);
}

#[derive(Clone, Serialize)]
struct Logged {
    // The page counts what it follows, so lines of an earlier one that are still on their way stay out.
    run: u32,
    lines: Vec<LogLine>,
}

#[tauri::command]
pub async fn local_follow_log(
    app: AppHandle,
    webview: Webview,
    service: Option<Name>,
    run: u32,
) -> Result<(), Refusal> {
    let name = log_of(&webview).ok_or(Refusal::Unknown)?;
    let kept = local(&app);
    if kept.host.install(&name).is_none() {
        kept.host.look().await;
    }
    let label = webview.label();
    let read = Arc::new(Notify::new());
    kept.read().insert(label.to_owned(), Arc::clone(&read));
    let open = || app.get_webview(label).is_some();
    let send = |lines| {
        let _ = app.emit_to(label, LOGGED, Logged { run, lines });
        read.notified()
    };
    kept.host.follow(name, service, open, send).await
}

#[tauri::command]
pub fn local_log_read(app: AppHandle, webview: Webview) {
    if let Some(read) = local(&app).read().get(webview.label()) {
        read.notify_one();
    }
}

// The person chooses the file in the system's own dialog; the page only says what goes into it.
#[tauri::command]
pub async fn local_save_log(app: AppHandle, webview: Webview, text: String) -> Result<(), Refused> {
    let name = log_of(&webview).ok_or(Refused::Unsaved)?;
    let dialog = app
        .dialog()
        .file()
        .set_parent(&webview.window())
        .set_file_name(format!("kaeso-{name}.log"));
    let chosen = tauri::async_runtime::spawn_blocking(|| dialog.blocking_save_file())
        .await
        .map_err(|_| Refused::Unsaved)?;
    let Some(path) = chosen.and_then(|chosen| chosen.into_path().ok()) else {
        return Ok(());
    };
    std::fs::write(path, text).map_err(|_| Refused::Unsaved)
}

fn reveal(app: &AppHandle, name: &Name) {
    let install = local(app).host.install(name);
    if let Some(folder) = install.and_then(|install| install.folder) {
        let _ = app.opener().reveal_item_in_dir(folder);
    }
}

#[tauri::command]
pub fn local_reveal(app: AppHandle, name: Name) {
    reveal(&app, &name);
}

fn copy_api_address(app: &AppHandle, name: &Name) {
    if let Some(install) = local(app).host.install(name) {
        let address = format!("{}/v1", install.address());
        let _ = app.clipboard().write_text(address);
    }
}

#[tauri::command]
pub fn local_copy_api_address(app: AppHandle, name: Name) {
    copy_api_address(&app, &name);
}

#[tauri::command]
pub fn local_open_guide(app: AppHandle, which: Guide) {
    if let Ok(url) = Url::parse(&guide(which, &os_release())) {
        app::open_url(&app, &url);
    }
}

// The release whose steps by hand the command named, or the one an update would bring.
#[tauri::command]
pub fn local_open_notes(app: AppHandle, name: Name) {
    let version = local(&app)
        .host
        .install(&name)
        .and_then(|install| install.update);
    let failed = local(&app).host.notes(&name);
    let notes = failed.or_else(|| version.map(|version| format!("{RELEASES}tag/v{version}")));
    if let Some(url) = notes.and_then(|notes| release_page(&notes)) {
        app::open_url(&app, &url);
    }
}

fn release_page(notes: &str) -> Option<Url> {
    let url = Url::parse(notes).ok()?;
    url.as_str().starts_with(RELEASES).then_some(url)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::probe::Problem;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_missing_docker_leads_to_the_distributions_own_page() {
        for (os_release, page) in [
            ("ID=ubuntu\nID_LIKE=debian\n", "ubuntu/"),
            ("NAME=\"Debian GNU/Linux\"\nID=debian\n", "debian/"),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", "ubuntu/"),
            ("ID=raspbian\nID_LIKE=debian\n", "raspberry-pi-os/"),
            ("ID=\"fedora\"\n", "fedora/"),
            ("ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n", "rhel/"),
            ("ID=arch\nBUILD_ID=rolling\n", ""),
            ("", ""),
        ] {
            assert_eq!(
                guide(Guide::Docker, os_release),
                format!("https://docs.docker.com/engine/install/{page}"),
                "{os_release}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_missing_docker_leads_to_docker_desktops_page() {
        for which in [Guide::Docker, Guide::DockerDesktop] {
            assert_eq!(
                guide(which, ""),
                "https://docs.docker.com/desktop/setup/install/windows-install/"
            );
        }
    }

    #[test]
    fn finished_work_opens_where_somebody_waits_for_it_and_interrupts_nobody() {
        let (id, other) = (Uuid::new_v4(), Uuid::new_v4());
        let connecting = |instance| Front::Connecting { instance };
        let problem = |instance| Front::Problem {
            instance,
            problem: Problem::Unreachable,
        };
        for (front, watched, action, how, expected) in [
            (Front::Selector, true, Action::SetUp, How::Done, Then::Open),
            (Front::Selector, true, Action::Update, How::Done, Then::Open),
            (Front::Selector, false, Action::SetUp, How::Done, Then::Stay),
            (
                Front::Selector,
                true,
                Action::SetUp,
                How::Failed,
                Then::Stay,
            ),
            (Front::Selector, true, Action::Remove, How::Done, Then::Stay),
            (
                Front::Page { instance: other },
                true,
                Action::SetUp,
                How::Done,
                Then::Stay,
            ),
            (
                connecting(id),
                false,
                Action::Start,
                How::Done,
                Then::Connect,
            ),
            (
                connecting(id),
                false,
                Action::Start,
                How::Failed,
                Then::Fail,
            ),
            (connecting(id), false, Action::Stop, How::Failed, Then::Fail),
            (
                connecting(id),
                false,
                Action::Start,
                How::Cancelled,
                Then::Connect,
            ),
            (
                Front::Page { instance: id },
                false,
                Action::Update,
                How::Failed,
                Then::Fail,
            ),
            (
                Front::Page { instance: id },
                false,
                Action::Update,
                How::Done,
                Then::Stay,
            ),
            (
                connecting(id),
                false,
                Action::Stop,
                How::Done,
                Then::Connect,
            ),
            (problem(id), false, Action::Start, How::Done, Then::Connect),
            (
                connecting(other),
                false,
                Action::Start,
                How::Done,
                Then::Stay,
            ),
        ] {
            assert_eq!(
                then(front, watched, action, how, id),
                expected,
                "{front:?} {watched} {action:?} {how:?}"
            );
        }
    }

    fn install(name: &str, state: InstallState, update: Option<&str>, updater: bool) -> Install {
        Install {
            name: Name::try_from(name.to_owned()).unwrap(),
            state,
            url: Url::parse("http://localhost:8080").unwrap(),
            instance: Some(Uuid::nil()),
            port: Some(8080),
            version: Some("1.3.0".to_owned()),
            update: update.map(str::to_owned),
            updater,
            local_servers: None,
            folder: None,
        }
    }

    #[test]
    fn only_an_install_without_an_updater_is_updated_from_its_own_console() {
        let id = Uuid::nil();
        let without = install("work", InstallState::Running, None, false);
        let with = install("work", InstallState::Running, None, true);
        assert_eq!(
            without_updater(std::slice::from_ref(&without), id),
            Some(without.name.clone())
        );
        assert_eq!(without_updater(&[with], id), None);
        assert_eq!(without_updater(&[without], Uuid::from_u128(1)), None);
    }

    #[test]
    fn nobody_is_away_who_goes_from_one_window_to_the_other() {
        let mut away = Away::default();
        let now = Instant::now();
        away.hears("main", true, now);
        away.hears("log-local", true, now);
        away.hears("main", false, now);
        assert_eq!(away.since, None);
        away.hears("main", true, now);
        away.hears("log-local", false, now);
        assert_eq!(away.since, None);
        away.hears("main", false, now);
        assert_eq!(away.since, Some(now));
        away.hears("log-local", false, now + LATER);
        assert_eq!(
            away.since,
            Some(now),
            "a window that closes changes nothing"
        );
    }

    #[test]
    fn an_update_goes_in_by_itself_only_when_somebody_chose_that_and_nobody_is_there() {
        let running = InstallState::Running;
        let newer = install("local", running, Some("1.4.0"), false);
        let long = Some(AWAY);
        let none = Left::new();
        let next = |install: &Install, chosen: bool, away, works, left: &Left| {
            updates_now(std::slice::from_ref(install), |_| chosen, away, works, left)
                .map(|(_, version)| version)
        };
        assert_eq!(
            next(&newer, true, long, false, &none).as_deref(),
            Some("1.4.0")
        );
        assert_eq!(next(&newer, false, long, false, &none), None, "not chosen");
        assert_eq!(next(&newer, true, None, false, &none), None, "in front");
        let short = Some(AWAY - Duration::from_secs(1));
        assert_eq!(next(&newer, true, short, false, &none), None, "just left");
        assert_eq!(next(&newer, true, long, true, &none), None, "works");
        let left = |until| Left::from([((newer.name.clone(), "1.4.0".to_owned()), until)]);
        assert_eq!(
            next(&newer, true, long, false, &left(None)),
            None,
            "asks for steps"
        );
        let now = Instant::now();
        let soon = left(Some(now + LATER));
        assert_eq!(next(&newer, true, long, false, &soon), None, "offline");
        assert!(next(&newer, true, long, false, &left(Some(now))).is_some());
        for other in [
            install("local", InstallState::Stopped, Some("1.4.0"), false),
            install("local", running, None, false),
            install("local", running, Some("1.4.0"), true),
        ] {
            assert_eq!(next(&other, true, long, false, &none), None, "{other:?}");
        }
    }

    #[test]
    fn the_page_names_what_it_wants_and_never_an_address() {
        assert_eq!(
            serde_json::from_value::<Guide>(json!("docker-desktop")).unwrap(),
            Guide::DockerDesktop
        );
        assert!(serde_json::from_value::<Guide>(json!("https://example.com")).is_err());
    }

    #[test]
    fn only_kaesos_own_releases_open_as_notes() {
        let own = "https://github.com/logicplanes/kaeso/releases/tag/v2.0.0";
        assert_eq!(release_page(own).unwrap().as_str(), own);
        for other in [
            "https://github.com/logicplanes/kaeso/releases/../../../other",
            "https://github.com.example.com/logicplanes/kaeso/releases/tag/v2",
            "http://github.com/logicplanes/kaeso/releases/tag/v2.0.0",
            "file:///etc/passwd",
            "notes",
        ] {
            assert_eq!(release_page(other), None, "{other}");
        }
    }
}

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::error::{Failure, Outcome, Reason};
use crate::i18n::tr;
use crate::output::Out;
use crate::programs;

use super::docker::{self, Engine, Info, Unasked};

// Where to look for `docker` after PATH instead of the usual folders; the tests keep the Docker of
// the machine they run on out with it.
const FOLDERS_VAR: &str = "KAESO_DOCKER_FOLDERS";
const ASKED_AGAIN: Duration = Duration::from_secs(2);
const ONE_ANSWER: Duration = Duration::from_secs(10);
// The first start of Colima downloads the machine it runs.
#[cfg(not(windows))]
const BEGINS_WITHIN: Duration = Duration::from_secs(900);
// A virtual machine that starts. Docker Desktop also shows its terms and may ask for more.
const STARTS_WITHIN: Duration = Duration::from_secs(180);
const DESKTOP_STARTS_WITHIN: Duration = Duration::from_secs(600);
const SLOW: Duration = Duration::from_secs(60);
// For a password somebody has to look up first.
#[cfg(not(windows))]
const ALLOWED_WITHIN: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    DockerDesktop,
    OrbStack,
    Colima,
    Engine,
    Podman,
    Unknown,
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::DockerDesktop => "docker_desktop",
            Kind::OrbStack => "orbstack",
            Kind::Colima => "colima",
            Kind::Engine => "engine",
            Kind::Podman => "podman",
            Kind::Unknown => "unknown",
        }
    }

    pub(super) fn named(name: &str) -> Option<Kind> {
        [
            Kind::DockerDesktop,
            Kind::OrbStack,
            Kind::Colima,
            Kind::Engine,
            Kind::Podman,
            Kind::Unknown,
        ]
        .into_iter()
        .find(|kind| kind.name() == name)
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Kind::DockerDesktop => "Docker Desktop",
            Kind::OrbStack => "OrbStack",
            Kind::Colima => "Colima",
            Kind::Engine => "Docker Engine",
            Kind::Podman => "Podman",
            Kind::Unknown => "Docker",
        }
    }
}

pub(super) struct Place {
    pub(super) docker: PathBuf,
    // For the programs Docker runs in turn, such as docker-credential-desktop.
    pub(super) path: Option<OsString>,
}

fn is_program(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    path.is_file()
}

fn found_in<'a>(name: &str, folders: impl IntoIterator<Item = &'a PathBuf>) -> Option<PathBuf> {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    folders
        .into_iter()
        .map(|folder| folder.join(&name))
        .find(|path| is_program(path))
}

fn home() -> Option<PathBuf> {
    std::env::home_dir().filter(|home| home.is_absolute())
}

// An app is started without the PATH a terminal has.
fn usual_folders() -> Vec<PathBuf> {
    if let Some(given) = std::env::var_os(FOLDERS_VAR) {
        return std::env::split_paths(&given).collect();
    }
    let mut folders: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for root in ["ProgramFiles", "ProgramW6432"] {
            if let Some(root) = std::env::var_os(root) {
                folders.push(Path::new(&root).join(r"Docker\Docker\resources\bin"));
            }
        }
        if let Some(root) = std::env::var_os("LOCALAPPDATA") {
            folders.push(Path::new(&root).join(r"Programs\DockerDesktop\resources\bin"));
        }
        return folders;
    }
    let absolute: &[&str] = if cfg!(target_os = "macos") {
        &["/usr/local/bin", "/opt/homebrew/bin"]
    } else {
        &[
            "/usr/bin",
            "/usr/local/bin",
            "/snap/bin",
            "/home/linuxbrew/.linuxbrew/bin",
        ]
    };
    folders.extend(absolute.iter().map(PathBuf::from));
    if let Some(home) = home() {
        // Where Docker's script for a Docker without root puts it.
        folders.extend([".docker/bin", ".orbstack/bin", "bin"].map(|own| home.join(own)));
    }
    if cfg!(target_os = "macos") {
        folders.extend(applications().into_iter().flat_map(|dir| {
            [
                dir.join("Docker.app/Contents/Resources/bin"),
                dir.join("OrbStack.app/Contents/MacOS/xbin"),
                dir.join("OrbStack.app/Contents/MacOS/bin"),
            ]
        }));
    }
    folders
}

fn applications() -> Vec<PathBuf> {
    let own = home().map(|home| home.join("Applications"));
    std::iter::once(PathBuf::from("/Applications"))
        .chain(own)
        .collect()
}

fn placed(path: Option<&OsStr>, usual: Vec<PathBuf>) -> (Place, Vec<PathBuf>) {
    let mut folders: Vec<PathBuf> = path
        .map(|path| std::env::split_paths(path).collect())
        .unwrap_or_default();
    for folder in usual {
        if folder.is_dir() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    let place = Place {
        docker: found_in("docker", &folders).unwrap_or_else(|| PathBuf::from("docker")),
        path: std::env::join_paths(&folders).ok(),
    };
    (place, folders)
}

static PLACE: OnceLock<(Place, Vec<PathBuf>)> = OnceLock::new();

fn looked() -> &'static (Place, Vec<PathBuf>) {
    PLACE.get_or_init(|| placed(programs::path().as_deref(), usual_folders()))
}

pub(super) fn place() -> &'static Place {
    &looked().0
}

fn program(name: &str) -> Option<PathBuf> {
    found_in(name, &looked().1)
}

// The context in use and where its Docker listens; DOCKER_HOST and DOCKER_CONTEXT count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Context {
    pub(super) name: String,
    pub(super) host: String,
}

pub(super) async fn context(limit: Duration) -> Context {
    let format = "{{.Name}}\t{{.Endpoints.docker.Host}}";
    let ran = docker::run_within(limit, ["context", "inspect", "--format", format]).await;
    let Ok(Some(ran)) = ran else {
        return Context::default();
    };
    let (name, host) = ran.out.trim().split_once('\t').unwrap_or_default();
    Context {
        name: name.to_owned(),
        host: host.to_owned(),
    }
}

fn of_context(context: &Context) -> Option<Kind> {
    let Context { name, host } = context;
    let has = |parts: &[&str]| parts.iter().any(|part| host.contains(part));
    if name == "orbstack" || has(&["/.orbstack/"]) {
        Some(Kind::OrbStack)
    } else if name == "colima" || name.starts_with("colima-") || has(&["/.colima/", "/colima/"]) {
        Some(Kind::Colima)
    } else if name.starts_with("desktop-")
        || has(&["/.docker/run/", "/.docker/desktop/", "dockerDesktop"])
    {
        Some(Kind::DockerDesktop)
    } else if has(&["podman"]) {
        Some(Kind::Podman)
    } else {
        None
    }
}

pub(super) fn kind(context: &Context, engine: Option<&Engine>) -> Kind {
    let (system, host) = engine.map_or(("", ""), |engine| {
        (engine.system.as_str(), engine.host.as_str())
    });
    if system.contains("Docker Desktop") {
        Kind::DockerDesktop
    } else if system.contains("OrbStack") {
        Kind::OrbStack
    } else if host == "colima" || host.starts_with("colima-") {
        Kind::Colima
    } else if let Some(kind) = of_context(context) {
        kind
    } else if cfg!(target_os = "linux") && context.host.starts_with("unix://") {
        Kind::Engine
    } else {
        Kind::Unknown
    }
}

// Somebody's Docker elsewhere: nothing on this machine starts it.
fn is_elsewhere(context: &Context) -> bool {
    !(context.host.is_empty()
        || context.host.starts_with("unix://")
        || context.host.starts_with("npipe://"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Way {
    kind: Kind,
    program: PathBuf,
    args: Vec<String>,
    // The system asks for a password, on the terminal when there is one.
    asks: bool,
}

struct Machine<'a> {
    program: &'a dyn Fn(&str) -> Option<PathBuf>,
    // Docker Desktop itself, not its `docker`.
    desktop: Option<PathBuf>,
    linux: bool,
}

fn desktop() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return applications()
            .into_iter()
            .map(|dir| dir.join("Docker.app"))
            .find(|app| app.is_dir());
    }
    if cfg!(windows) {
        return looked()
            .1
            .iter()
            .filter(|folder| folder.ends_with(r"resources\bin"))
            .filter_map(|folder| Some(folder.parent()?.parent()?.join("Docker Desktop.exe")))
            .find(|program| program.is_file());
    }
    let unit = "systemd/user/docker-desktop.service";
    ["/usr/lib", "/lib", "/etc"]
        .iter()
        .map(|dir| Path::new(dir).join(unit))
        .find(|unit| unit.is_file())
}

fn machine() -> Machine<'static> {
    Machine {
        program: &program,
        desktop: desktop(),
        linux: cfg!(target_os = "linux"),
    }
}

// How to start the Docker in use, the most likely way first: as deploy/install.sh does.
fn ways(context: &Context, machine: &Machine) -> Vec<Way> {
    let way = |kind: Kind, name: &str, args: &[&str]| {
        (machine.program)(name).map(|program| Way {
            kind,
            program,
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            asks: false,
        })
    };
    let orbstack = || way(Kind::OrbStack, "orb", &["start"]);
    let colima = || {
        let profile = context.name.strip_prefix("colima-").or_else(|| {
            let (_, rest) = context.host.split_once("/.colima/")?;
            rest.split('/')
                .next()
                .filter(|name| *name != "default" && *name != "docker.sock")
        });
        match profile {
            Some(profile) => way(Kind::Colima, "colima", &["start", "--profile", profile]),
            None => way(Kind::Colima, "colima", &["start"]),
        }
    };
    let desktop = || {
        let at = machine.desktop.as_ref()?;
        if machine.linux {
            way(
                Kind::DockerDesktop,
                "systemctl",
                &["--user", "start", "docker-desktop"],
            )
        } else if cfg!(windows) {
            Some(Way {
                kind: Kind::DockerDesktop,
                program: at.clone(),
                args: Vec::new(),
                asks: false,
            })
        } else {
            way(
                Kind::DockerDesktop,
                "open",
                &["-a", &at.display().to_string()],
            )
        }
    };
    let found: Vec<Option<Way>> = match of_context(context) {
        _ if is_elsewhere(context) => Vec::new(),
        Some(Kind::OrbStack) => vec![orbstack()],
        Some(Kind::Colima) => vec![colima()],
        Some(Kind::DockerDesktop) => vec![desktop()],
        Some(_) => Vec::new(),
        None if machine.linux => {
            // A Docker without root listens in the user's own folder.
            let own = context.host.contains("/run/user/");
            vec![
                desktop().filter(|_| !own),
                way(Kind::Engine, "systemctl", &["--user", "start", "docker"]).filter(|_| own),
                way(Kind::Engine, "systemctl", &["start", "docker"])
                    .filter(|_| !own)
                    .map(|way| Way { asks: true, ..way }),
            ]
        }
        None => vec![orbstack().or_else(colima).or_else(desktop)],
    };
    found.into_iter().flatten().collect()
}

pub(super) fn can_start(context: &Context) -> Option<Kind> {
    ways(context, &machine()).first().map(|way| way.kind)
}

#[cfg(windows)]
async fn begin(_out: &Out, way: &Way) -> bool {
    use std::os::windows::process::CommandExt;
    // The app that runs kaeso may end everything it started when it ends, and Docker isn't
    // part of it. A job that lets nothing out refuses the first.
    const OUT_OF_THE_JOB: u32 = 0x0100_0000;
    const DETACHED: u32 = 0x0000_0008;
    [OUT_OF_THE_JOB | DETACHED, DETACHED].iter().any(|flags| {
        let mut command = std::process::Command::new(&way.program);
        command
            .args(&way.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(*flags);
        command.spawn().is_ok()
    })
}

#[cfg(not(windows))]
async fn begin(out: &Out, way: &Way) -> bool {
    let mut command = docker::program(&way.program);
    if way.asks && out.interactive {
        // systemctl asks on the terminal only when that is its own standard input.
        let asked = command.args(&way.args).stdin(Stdio::inherit()).status();
        return matches!(tokio::time::timeout(ALLOWED_WITHIN, asked).await, Ok(Ok(status)) if status.success());
    }
    command.args(&way.args);
    let limit = if way.asks {
        ALLOWED_WITHIN
    } else {
        BEGINS_WITHIN
    };
    matches!(
        tokio::time::timeout(limit, docker::succeeds(command)).await,
        Ok(true)
    )
}

fn said_nothing(kind: Kind, waited: Duration) -> Failure {
    let title = kind.title();
    let minutes = waited.as_secs() / 60;
    Failure::failed(tr!(
        "{title} was started and didn't answer within {minutes} minutes.",
        "{title} wurde gestartet und hat innerhalb von {minutes} Minuten nicht geantwortet.",
        "{title} 已启动，但在 {minutes} 分钟内没有响应。"
    ))
    .hint(tr!(
        "Look whether it asks for something, such as accepting its terms, then run this again.",
        "Sehen Sie nach, ob es etwas verlangt, etwa die Zustimmung zu seinen Bedingungen, und führen Sie den Befehl erneut aus.",
        "请查看它是否需要您操作（例如接受其条款），然后重新运行。"
    ))
    .because(Reason::DockerStopped)
    .details(json!({ "engine": kind.name() }))
}

// Starts the Docker this machine has and waits until it answers. It never installs one.
pub(super) async fn start(out: &Out) -> Outcome<Info> {
    let context = context(ONE_ANSWER).await;
    for way in ways(&context, &machine()) {
        let (kind, title) = (way.kind, way.kind.title());
        let password = tr!(
            "The system may ask for your password.",
            "Das System fragt möglicherweise nach Ihrem Passwort.",
            "系统可能会要求输入密码。"
        );
        out.event(&json!({ "event": "starting_docker", "engine": kind.name() }));
        out.note(
            Some(Reason::DockerStopped),
            &tr!(
                "Docker isn't running; starting {title}, which can take a minute…",
                "Docker läuft nicht; {title} wird gestartet, was eine Minute dauern kann …",
                "Docker 未运行；正在启动 {title}，可能需要一分钟…"
            ),
            way.asks.then_some(password.as_str()),
            &json!({ "engine": kind.name() }),
        );
        if begin(out, &way).await {
            let limit = if kind == Kind::DockerDesktop {
                DESKTOP_STARTS_WITHIN
            } else {
                STARTS_WITHIN
            };
            return match answered(out, kind, limit).await {
                Ok(info) => {
                    STARTED.store(true, Ordering::Relaxed);
                    Ok(info)
                }
                Err(Unasked::Fails(failure)) => Err(failure),
                Err(_) => Err(said_nothing(kind, limit)),
            };
        }
    }
    Err(docker::not_running())
}

// Docker listens and says nothing, as it does for a while after the computer started.
pub(super) async fn wait(out: &Out) -> Outcome<Info> {
    out.note(
        Some(Reason::DockerStopped),
        &tr!(
            "Docker doesn't answer yet; waiting for it…",
            "Docker antwortet noch nicht; es wird darauf gewartet …",
            "Docker 尚未响应；正在等待…"
        ),
        None,
        &Value::Null,
    );
    answered(out, Kind::Unknown, STARTS_WITHIN)
        .await
        .map_err(Unasked::failure)
}

static STARTED: AtomicBool = AtomicBool::new(false);

// Whether this command started the Docker that answers now.
pub(super) fn was_started() -> bool {
    STARTED.load(Ordering::Relaxed)
}

async fn answered(out: &Out, kind: Kind, limit: Duration) -> Result<Info, Unasked> {
    let begun = Instant::now();
    let mut told = false;
    loop {
        let silent = match docker::asked(ONE_ANSWER).await {
            Err(silent @ (Unasked::Stopped | Unasked::Hangs)) => silent,
            asked => return asked,
        };
        if begun.elapsed() >= limit {
            return Err(silent);
        }
        if kind == Kind::DockerDesktop && !told && begun.elapsed() >= SLOW {
            told = true;
            out.note(
                Some(Reason::DockerStopped),
                &tr!(
                    "Docker Desktop hasn't answered yet.",
                    "Docker Desktop hat noch nicht geantwortet.",
                    "Docker Desktop 尚未响应。"
                ),
                Some(&tr!(
                    "Look whether it asks for something, such as accepting its terms.",
                    "Sehen Sie nach, ob es etwas verlangt, etwa die Zustimmung zu seinen Bedingungen.",
                    "请查看它是否需要您操作，例如接受其条款。"
                )),
                &json!({ "engine": kind.name() }),
            );
        }
        tokio::time::sleep(ASKED_AGAIN).await;
    }
}

// The Dockers on this machine, and which of them run, without asking or starting any.
pub(super) async fn all() -> Vec<(Kind, bool)> {
    let machine = machine();
    let home = home().unwrap_or_default();
    let own = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let own = |socket: &str| own.iter().map(|dir| dir.join(socket)).collect::<Vec<_>>();
    let has = |name: &str| (machine.program)(name).is_some();
    let mut found = Vec::new();
    if machine.desktop.is_some() {
        let sockets = [".docker/run/docker.sock", ".docker/desktop/docker.sock"];
        let runs = one_listens(&sockets.map(|socket| home.join(socket))).await;
        found.push((
            Kind::DockerDesktop,
            runs || pipe("dockerDesktopLinuxEngine"),
        ));
    }
    if has("orb") {
        let socket = home.join(".orbstack/run/docker.sock");
        found.push((Kind::OrbStack, one_listens(&[socket]).await));
    }
    if has("colima") {
        let profiles = std::fs::read_dir(home.join(".colima"));
        let sockets: Vec<PathBuf> = profiles
            .into_iter()
            .flatten()
            .flatten()
            .map(|profile| profile.path().join("docker.sock"))
            .collect();
        found.push((Kind::Colima, one_listens(&sockets).await));
    }
    if machine.linux && has("dockerd") {
        let mut sockets = own("docker.sock");
        sockets.push(PathBuf::from("/var/run/docker.sock"));
        found.push((Kind::Engine, one_listens(&sockets).await));
    }
    if has("podman") {
        found.push((Kind::Podman, one_listens(&own("podman/podman.sock")).await));
    }
    found
}

#[cfg(unix)]
async fn one_listens(sockets: &[PathBuf]) -> bool {
    for socket in sockets {
        let connect = tokio::net::UnixStream::connect(socket);
        let listens = match tokio::time::timeout(Duration::from_millis(200), connect).await {
            Ok(Ok(_)) => true,
            // Somebody else's, or one that is too busy to take another.
            Ok(Err(e)) => matches!(
                e.kind(),
                std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
            ),
            Err(_) => true,
        };
        if listens {
            return true;
        }
    }
    false
}

#[cfg(not(unix))]
async fn one_listens(_sockets: &[PathBuf]) -> bool {
    false
}

#[cfg(windows)]
fn pipe(name: &str) -> bool {
    std::fs::read_dir(r"\\.\pipe\")
        .into_iter()
        .flatten()
        .flatten()
        .any(|pipe| pipe.file_name() == OsStr::new(name))
}

#[cfg(not(windows))]
fn pipe(_name: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(name: &str, host: &str) -> Context {
        Context {
            name: name.to_owned(),
            host: host.to_owned(),
        }
    }

    // How the ways are called on a machine that has these programs.
    fn called(context: &Context, programs: &[&str], desktop: bool, linux: bool) -> Vec<String> {
        let machine = Machine {
            program: &|name| {
                programs
                    .contains(&name)
                    .then(|| PathBuf::from(format!("/bin/{name}")))
            },
            desktop: desktop.then(|| PathBuf::from("/Applications/Docker.app")),
            linux,
        };
        ways(context, &machine)
            .iter()
            .map(|way| {
                let program = way
                    .program
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                format!("{program} {}", way.args.join(" "))
            })
            .collect()
    }

    const SOCKET: &str = "unix:///var/run/docker.sock";

    #[cfg(unix)]
    #[test]
    fn on_a_mac_the_context_in_use_decides_what_is_started() {
        let all = ["orb", "colima", "open"];
        let mac = |name, host| called(&context(name, host), &all, true, false);
        let desktop = "open -a /Applications/Docker.app";
        assert_eq!(mac("orbstack", ""), ["orb start"]);
        assert_eq!(mac("colima", ""), ["colima start"]);
        assert_eq!(mac("colima-work", ""), ["colima start --profile work"]);
        assert_eq!(mac("desktop-linux", ""), [desktop]);
        let own = "unix:///Users/owner/.colima/work/docker.sock";
        assert_eq!(mac("default", own), ["colima start --profile work"]);
        let own = "unix:///Users/owner/.colima/default/docker.sock";
        assert_eq!(mac("default", own), ["colima start"]);
        // Then the one that is there.
        assert_eq!(mac("default", SOCKET), ["orb start"]);
        let default = context("default", SOCKET);
        assert_eq!(
            called(&default, &["colima", "open"], true, false),
            ["colima start"]
        );
        assert_eq!(called(&default, &["open"], true, false), [desktop]);
        assert!(called(&default, &["open"], false, false).is_empty());
        let gone = context("orbstack", "");
        assert!(
            called(&gone, &["colima"], true, false).is_empty(),
            "another has other installs"
        );
    }

    #[cfg(unix)]
    #[test]
    fn on_linux_the_user_s_own_docker_comes_first_and_nothing_asks_for_sudo() {
        let linux =
            |context: &Context, desktop| called(context, &["systemctl", "colima"], desktop, true);
        let default = context("default", SOCKET);
        assert_eq!(linux(&default, false), ["systemctl start docker"]);
        assert_eq!(
            linux(&default, true),
            [
                "systemctl --user start docker-desktop",
                "systemctl start docker"
            ]
        );
        let rootless = context("rootless", "unix:///run/user/1000/docker.sock");
        assert_eq!(linux(&rootless, true), ["systemctl --user start docker"]);
        let desktop = context(
            "desktop-linux",
            "unix:///home/owner/.docker/desktop/docker.sock",
        );
        assert_eq!(
            linux(&desktop, true),
            ["systemctl --user start docker-desktop"]
        );
        assert_eq!(linux(&context("colima", ""), true), ["colima start"]);
        assert!(
            called(&default, &[], false, true).is_empty(),
            "no systemd here"
        );
    }

    #[test]
    fn a_docker_elsewhere_is_never_started() {
        for host in ["ssh://owner@server.example.com", "tcp://192.0.2.10:2376"] {
            let away = context("server", host);
            assert!(called(&away, &["orb", "colima", "systemctl", "open"], true, false).is_empty());
            assert!(called(&away, &["systemctl"], true, true).is_empty());
        }
        let podman = context("default", "unix:///run/user/1000/podman/podman.sock");
        assert!(called(&podman, &["systemctl"], true, true).is_empty());
    }

    #[test]
    fn a_docker_is_told_by_its_context_and_by_what_it_says_of_itself() {
        let says = |system: &str, host: &str| Engine {
            system: system.to_owned(),
            host: host.to_owned(),
            ..Engine::default()
        };
        let default = context("default", SOCKET);
        for (system, host, expected) in [
            ("Docker Desktop", "docker-desktop", Kind::DockerDesktop),
            ("OrbStack", "orbstack", Kind::OrbStack),
            ("Ubuntu 24.04", "colima", Kind::Colima),
        ] {
            assert_eq!(kind(&default, Some(&says(system, host))), expected);
        }
        let podman = context("default", "unix:///run/user/1000/podman/podman.sock");
        assert_eq!(kind(&podman, None), Kind::Podman);
        assert_eq!(
            kind(&context("server", "tcp://192.0.2.10:2376"), None),
            Kind::Unknown
        );
        let engine = if cfg!(target_os = "linux") {
            Kind::Engine
        } else {
            Kind::Unknown
        };
        assert_eq!(
            kind(&default, Some(&says("Ubuntu 24.04", "server"))),
            engine
        );
        let kinds = [
            Kind::DockerDesktop,
            Kind::OrbStack,
            Kind::Colima,
            Kind::Engine,
            Kind::Podman,
            Kind::Unknown,
        ];
        let names: std::collections::BTreeSet<&str> = kinds.iter().map(|k| k.name()).collect();
        assert_eq!(names.len(), kinds.len());
        assert!(kinds.iter().all(|kind| !kind.title().is_empty()));
        assert!(
            kinds
                .iter()
                .all(|kind| Kind::named(kind.name()) == Some(*kind))
        );
    }

    #[cfg(unix)]
    #[test]
    fn docker_is_looked_for_on_the_path_first_and_then_in_the_usual_folders() {
        let root = std::env::temp_dir().join(format!("kaeso-places-{}", uuid::Uuid::now_v7()));
        let folder = |name: &str, mode: Option<u32>| -> PathBuf {
            use std::os::unix::fs::PermissionsExt;
            let folder = root.join(name);
            std::fs::create_dir_all(&folder).ok();
            if let Some(mode) = mode {
                let docker = folder.join("docker");
                std::fs::write(&docker, "").ok();
                std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(mode)).ok();
            }
            folder
        };
        let (first, plain) = (folder("first", Some(0o755)), folder("plain", Some(0o644)));
        let (usual, empty) = (folder("usual", Some(0o755)), folder("empty", None));
        let gone = root.join("gone");
        let at = |path: &[&PathBuf], usual: &[&PathBuf]| {
            let path = std::env::join_paths(path).unwrap_or_default();
            let usual = usual.iter().map(|folder| (*folder).clone()).collect();
            placed(Some(&path), usual).0
        };
        assert_eq!(
            at(&[&empty, &first], &[&usual]).docker,
            first.join("docker")
        );
        let found = at(&[&plain], &[&gone, &usual]);
        assert_eq!(
            found.docker,
            usual.join("docker"),
            "a file nobody can run is none"
        );
        let path = found.path.unwrap_or_default();
        assert_eq!(
            std::env::split_paths(&path).collect::<Vec<_>>(),
            [plain, usual],
            "for docker-credential-desktop and the like"
        );
        assert_eq!(at(&[&empty], &[&gone]).docker, PathBuf::from("docker"));
        assert_eq!(placed(None, Vec::new()).0.docker, PathBuf::from("docker"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_docker_that_was_started_and_says_nothing_may_ask_for_something() {
        let failure = said_nothing(Kind::DockerDesktop, DESKTOP_STARTS_WITHIN);
        assert_eq!(
            failure.message,
            "Docker Desktop was started and didn't answer within 10 minutes."
        );
        assert_eq!(failure.reason, Some(Reason::DockerStopped));
    }
}

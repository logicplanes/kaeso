use std::cell::Cell;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome, Reason};
use crate::i18n::tr;
use crate::output::Out;
use crate::programs;
use crate::stop::stopped;

use super::engine;
use super::pull::Line;
use super::steps::Step;

const COMPOSE_MAJOR: u64 = 2;
const COMPOSE_MINOR: u64 = 24;
// The documented minimum is 4 GB; Docker reports a little less than the machine has.
const LOW_MEMORY: u64 = 3_500_000_000;
// The images take about 2 GB and the databases grow from there.
pub(super) const NEEDED: u64 = 5_000_000_000;
// Before 28.0.0 a port published on 127.0.0.1 took packets routed from a neighbour on the LAN:
// https://docs.docker.com/engine/release-notes/28/#2800
const LOOPBACK_ENGINE: u64 = 28;
// Docker answers within a second, unless its machine is busy; one that hangs never does.
const ANSWERS_WITHIN: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Default)]
pub(super) struct Ran {
    pub(super) code: Option<i32>,
    pub(super) out: String,
    pub(super) err: String,
}

impl Ran {
    pub(super) fn ok(&self) -> bool {
        self.code == Some(0)
    }

    pub(super) fn all(&self) -> String {
        format!("{}\n{}", self.out, self.err)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Engine {
    pub(super) version: String,
    // As images name it.
    pub(super) architecture: String,
    // Docker on Windows runs either Windows or Linux containers.
    pub(super) windows: bool,
    pub(super) desktop: bool,
    pub(super) root: String,
    pub(super) rootless: bool,
    // Of the folder it keeps images and volumes in.
    pub(super) id: String,
    // What tells one Docker from another.
    pub(super) system: String,
    pub(super) host: String,
}

// An install is configured by its .env alone: a COMPOSE_ or KAESO_ variable left in the shell
// would otherwise win over the file and start it under another name or with another password.
fn from_the_shell(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    [
        "COMPOSE_",
        "KAESO_",
        "POSTGRES_",
        "CLICKHOUSE_",
        "VALKEY_",
        "GATEWAY_",
        "CADDY_",
        "CONSOLE_",
        "UPDATER_",
        "DOCKER_PROXY_",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || name == "EDGE_SUBNET"
        || name == "DOCKER_SOCKET"
}

// A program that watches the command cancels it without a terminal, whose Ctrl+C would reach every
// Docker command with its plugins. So each then runs in a process group of its own, and its number
// is kept until it has ended.
static CANCELS_THEM: AtomicBool = AtomicBool::new(false);
static RUNNING: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

pub(super) fn cancel_with_the_command(on: bool) {
    CANCELS_THEM.store(on, Ordering::Relaxed);
}

struct Runs(Option<u32>);

impl Runs {
    fn now(child: &tokio::process::Child) -> Runs {
        if CANCELS_THEM.load(Ordering::Relaxed) {
            Runs::of(child)
        } else {
            Runs(None)
        }
    }

    fn of(child: &tokio::process::Child) -> Runs {
        let id = child.id();
        if let Some(id) = id {
            RUNNING
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id);
        }
        Runs(id)
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            RUNNING
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
        }
    }
}

// Once the command is cancelled, it begins nothing new in Docker.
static CUT: AtomicBool = AtomicBool::new(false);
const QUIET_WITHIN: Duration = Duration::from_secs(3);

pub fn cancel() {
    CUT.store(true, Ordering::SeqCst);
    interrupt();
}

// For what puts the updater back after that.
pub(super) fn go_on() {
    CUT.store(false, Ordering::SeqCst);
}

// Every Docker command that was interrupted has ended, or won't.
pub async fn quiet() {
    let ended = async {
        while !RUNNING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let _ = tokio::time::timeout(QUIET_WITHIN, ended).await;
}

// What Ctrl+C on a terminal does to them.
fn interrupt() {
    let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    for id in running.iter() {
        #[cfg(unix)]
        if let Some(group) = i32::try_from(*id)
            .ok()
            .and_then(rustix::process::Pid::from_raw)
        {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::INT);
        }
        #[cfg(not(unix))]
        {
            let mut command = std::process::Command::new("taskkill");
            programs::unseen(&mut command);
            let _ = command
                .args(["/T", "/F", "/PID", &id.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

pub(super) fn program(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    programs::of_the_system(command.as_std_mut());
    if let Some(path) = &engine::place().path {
        command.env("PATH", path);
    }
    command.kill_on_drop(true);
    command
}

fn command(dir: Option<&Path>) -> Command {
    let mut command = program(&engine::place().docker);
    for (name, _) in std::env::vars_os() {
        if from_the_shell(&name) {
            command.env_remove(name);
        }
    }
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command
}

pub(super) fn missing() -> Failure {
    let hint = if cfg!(target_os = "linux") {
        tr!(
            "Install Docker Engine (https://docs.docker.com/engine/install/), then run this again.",
            "Installieren Sie Docker Engine (https://docs.docker.com/engine/install/) und führen Sie den Befehl erneut aus.",
            "请安装 Docker Engine（https://docs.docker.com/engine/install/），然后重新运行。"
        )
    } else {
        tr!(
            "Install Docker Desktop (https://docs.docker.com/get-started/get-docker/), start it, then run this again.",
            "Installieren Sie Docker Desktop (https://docs.docker.com/get-started/get-docker/), starten Sie es und führen Sie den Befehl erneut aus.",
            "请安装 Docker Desktop（https://docs.docker.com/get-started/get-docker/）并启动，然后重新运行。"
        )
    };
    Failure::failed(tr!(
        "Docker isn't installed, and a local Kaeso runs in it.",
        "Docker ist nicht installiert, und ein lokales Kaeso läuft darin.",
        "未安装 Docker，而本地 Kaeso 需要在其中运行。"
    ))
    .hint(hint)
    .because(Reason::DockerMissing)
}

fn spawn_failure(e: &std::io::Error) -> Failure {
    if e.kind() == std::io::ErrorKind::NotFound {
        return missing();
    }
    Failure::failed(tr!(
        "Docker couldn't be run: {e}",
        "Docker ließ sich nicht ausführen: {e}",
        "无法运行 Docker：{e}"
    ))
}

pub(super) async fn run<I, S>(dir: Option<&Path>, args: I) -> Outcome<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    output(command(dir), args, CANCELS_THEM.load(Ordering::Relaxed)).await
}

// `None` when Docker didn't answer in time.
pub(super) async fn run_within<I, S>(limit: Duration, args: I) -> Outcome<Option<Ran>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    match tokio::time::timeout(limit, run(None, args)).await {
        Ok(ran) => ran.map(Some),
        Err(_) => Ok(None),
    }
}

// Compose says on standard error what it does, line by line: as JSON where it reads
// COMPOSE_PROGRESS, as text before that.
pub(super) async fn run_heard<I, S>(dir: &Path, args: I, hear: impl Fn(&Line)) -> Outcome<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let failed = |e: std::io::Error| spawn_failure(&e);
    let mut command = command(Some(dir));
    command
        .args(args)
        .env("COMPOSE_PROGRESS", "json")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, _runs) = spawned(command, CANCELS_THEM.load(Ordering::Relaxed))?;
    let (mut out, mut err) = (Vec::new(), String::new());
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let read = async {
        if let Some(mut stdout) = stdout {
            stdout.read_to_end(&mut out).await?;
        }
        Ok(())
    };
    let heard = async {
        let Some(stderr) = stderr else {
            return Ok(());
        };
        let mut stderr = BufReader::new(stderr);
        let mut line = Vec::new();
        while stderr.read_until(b'\n', &mut line).await? > 0 {
            let heard = Line::read(&String::from_utf8_lossy(&line));
            hear(&heard);
            if !heard.is_a_layer() {
                err.push_str(&heard.text());
                err.push('\n');
            }
            line.clear();
        }
        Ok(())
    };
    tokio::try_join!(read, heard).map_err(failed)?;
    let status = child.wait().await.map_err(failed)?;
    Ok(Ran {
        code: status.code(),
        out: String::from_utf8_lossy(&out).into_owned(),
        err,
    })
}

// Out of reach of the signals a terminal sends every program it runs, for what has to happen
// after one of them.
pub(super) async fn run_apart<I, S>(args: I) -> Outcome<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = command(None);
    in_a_group(&mut command);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    ran(started(command)?).await
}

fn in_a_group(command: &mut Command) {
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(not(unix))]
    let _ = command;
}

fn started(mut command: Command) -> Outcome<tokio::process::Child> {
    programs::unseen(command.as_std_mut());
    command
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| spawn_failure(&e))
}

fn spawned(mut command: Command, cancels: bool) -> Outcome<(tokio::process::Child, Runs)> {
    if CUT.load(Ordering::SeqCst) {
        return Err(stopped());
    }
    if cancels {
        in_a_group(&mut command);
    }
    let child = started(command)?;
    let runs = if cancels {
        Runs::now(&child)
    } else {
        Runs(None)
    };
    Ok((child, runs))
}

async fn output<I, S>(mut command: Command, args: I, cancels: bool) -> Outcome<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (child, _runs) = spawned(command, cancels)?;
    ran(child).await
}

// Only whether it did what it should: a program that stays in the background may keep what it
// prints to open for ever.
#[cfg(not(windows))]
pub(super) async fn succeeds(mut command: Command) -> bool {
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let Ok((mut child, _runs)) = spawned(command, CANCELS_THEM.load(Ordering::Relaxed)) else {
        return false;
    };
    child.wait().await.is_ok_and(|status| status.success())
}

async fn ran(child: tokio::process::Child) -> Outcome<Ran> {
    let output = child
        .wait_with_output()
        .await
        .map_err(|e| spawn_failure(&e))?;
    Ok(Ran {
        code: output.status.code(),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

// What Docker prints goes straight to the terminal, so a secret a command prints is never held
// or logged by kaeso.
pub(super) async fn pass<I, S>(dir: Option<&Path>, args: I, stdin: bool) -> Outcome<Option<i32>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let status = command(dir)
        .args(args)
        .stdin(if stdin {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .status()
        .await
        .map_err(|e| spawn_failure(&e))?;
    Ok(status.code())
}

// A Docker command that goes on for as long as somebody reads it.
pub(super) struct Shown {
    child: tokio::process::Child,
    _runs: Runs,
}

pub(super) fn piped<I, S>(dir: &Path, args: I) -> Outcome<Shown>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = command(Some(dir));
    command.args(args).stdout(Stdio::piped());
    show(command, true)
}

// On a terminal it stays among what Ctrl+C there reaches.
pub(super) fn shown<I, S>(dir: &Path, args: I, terminal: bool) -> Outcome<Shown>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = command(Some(dir));
    command.args(args);
    show(command, !terminal)
}

fn show(mut command: Command, apart: bool) -> Outcome<Shown> {
    if apart {
        in_a_group(&mut command);
    }
    let child = command
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| spawn_failure(&e))?;
    let runs = if apart { Runs::of(&child) } else { Runs(None) };
    Ok(Shown { child, _runs: runs })
}

const READ_AGAIN: Duration = Duration::from_millis(250);

impl Shown {
    pub(super) fn stdout(&mut self) -> Option<tokio::process::ChildStdout> {
        self.child.stdout.take()
    }

    // `None` when nobody reads what kaeso prints any more, and Docker's command was ended for that.
    pub(super) async fn until_read(
        &mut self,
        unread: &Cell<bool>,
    ) -> Outcome<Option<std::process::ExitStatus>> {
        let nobody_reads = async {
            while !(unread.get() || nobody_reads()) {
                tokio::time::sleep(READ_AGAIN).await;
            }
        };
        tokio::select! {
            status = self.child.wait() => return status.map(Some).map_err(|e| spawn_failure(&e)),
            () = nobody_reads => {}
        }
        interrupt();
        if tokio::time::timeout(QUIET_WITHIN, self.child.wait())
            .await
            .is_err()
        {
            let _ = self.child.start_kill();
        }
        Ok(None)
    }
}

// Asked without writing: a log can be silent for hours.
#[cfg(unix)]
fn nobody_reads() -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let stdout = std::io::stdout();
    // macOS tells of a closed pipe only to somebody who asks whether it takes more.
    let mut asked = [PollFd::new(&stdout, PollFlags::OUT)];
    let at_once = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    poll(&mut asked, Some(&at_once)).is_ok()
        && asked
            .iter()
            .any(|fd| fd.revents().intersects(PollFlags::ERR | PollFlags::HUP))
}

#[cfg(not(unix))]
fn nobody_reads() -> bool {
    false
}

// The last thing Docker said, which names the cause more often than not.
pub(super) fn said(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        // `docker run` ends every failure with a pointer to its help.
        .rfind(|line| !line.is_empty() && !line.starts_with("Run 'docker "))
        .unwrap_or_default();
    let mut short: String = line.chars().take(300).collect();
    if short.len() < line.len() {
        short.push('…');
    }
    short
}

pub(super) fn with_what_docker_said(failure: Failure, text: &str) -> Failure {
    let said = said(text);
    if said.is_empty() {
        return failure;
    }
    let told = tr!(
        "Docker said: {said}",
        "Docker meldete: {said}",
        "Docker 的输出：{said}"
    );
    let hint = match &failure.hint {
        Some(hint) => format!("{hint}\n{told}"),
        None => told,
    };
    failure.hint(hint)
}

pub(super) fn unreadable(said: &str) -> Failure {
    with_what_docker_said(
        Failure::failed(tr!(
            "Docker Compose couldn't read this install's files.",
            "Docker Compose konnte die Dateien dieser Installation nicht lesen.",
            "Docker Compose 无法读取此安装的文件。"
        )),
        said,
    )
}

pub(super) fn not_running() -> Failure {
    let hint = if cfg!(target_os = "linux") {
        tr!(
            "Start it with `sudo systemctl start docker`, or start Docker Desktop, then run this again.",
            "Starten Sie es mit `sudo systemctl start docker` oder starten Sie Docker Desktop und führen Sie den Befehl erneut aus.",
            "请用 `sudo systemctl start docker` 启动，或启动 Docker Desktop，然后重新运行。"
        )
    } else {
        tr!(
            "Start Docker Desktop, wait until it is ready, then run this again.",
            "Starten Sie Docker Desktop, warten Sie, bis es bereit ist, und führen Sie den Befehl erneut aus.",
            "请启动 Docker Desktop，待其就绪后重新运行。"
        )
    };
    Failure::failed(tr!(
        "Docker isn't running.",
        "Docker läuft nicht.",
        "Docker 未运行。"
    ))
    .hint(hint)
    .because(Reason::DockerStopped)
}

// Docker's own command can't say, such as with a context that is gone. Starting one won't help.
fn unusable(said: &str) -> Failure {
    with_what_docker_said(
        Failure::failed(tr!(
            "Docker can't be used here.",
            "Docker lässt sich hier nicht verwenden.",
            "此处无法使用 Docker。"
        )),
        said,
    )
}

fn no_answer() -> Failure {
    Failure::failed(tr!(
        "Docker runs but doesn't answer.",
        "Docker läuft, antwortet aber nicht.",
        "Docker 正在运行，但没有响应。"
    ))
    .hint(tr!(
        "Restart Docker, then run this again.",
        "Starten Sie Docker neu und führen Sie den Befehl erneut aus.",
        "请重启 Docker，然后重新运行。"
    ))
    .because(Reason::DockerStopped)
}

fn not_allowed() -> Failure {
    Failure::new(
        Code::PermissionDenied,
        tr!(
            "Your account may not use Docker.",
            "Ihr Konto darf Docker nicht verwenden.",
            "您的账户无权使用 Docker。"
        ),
    )
    .hint(tr!(
        "Add it to the docker group with `sudo usermod -aG docker $USER`, log in again, then run this again.",
        "Nehmen Sie es mit `sudo usermod -aG docker $USER` in die Gruppe docker auf, melden Sie sich neu an und führen Sie den Befehl erneut aus.",
        "请用 `sudo usermod -aG docker $USER` 将其加入 docker 组，重新登录后再运行。"
    ))
    .because(Reason::DockerNotAllowed)
}

pub(super) fn at_least(version: &str, major: u64, minor: u64) -> bool {
    let mut parts = version
        .trim()
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u64>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(found), _) if found > major => true,
        (Some(found), Some(found_minor)) => found == major && found_minor >= minor,
        _ => false,
    }
}

pub(super) struct Info {
    pub(super) engine: Engine,
    pub(super) memory: u64,
}

pub(super) fn info(ran: &Ran) -> Result<Info, Unasked> {
    let json: Value = serde_json::from_str(ran.out.trim()).unwrap_or(Value::Null);
    let text = |key: &str| {
        json.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let errors = json
        .get("ServerErrors")
        .and_then(Value::as_array)
        .map(|errors| {
            errors
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let version = text("ServerVersion");
    if !ran.ok() || version.is_empty() {
        let said = format!("{errors}\n{}", ran.err).to_lowercase();
        return Err(Unasked::of(&said));
    }
    let options = json
        .get("SecurityOptions")
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    Ok(Info {
        engine: Engine {
            version,
            desktop: text("OperatingSystem").contains("Docker Desktop")
                || cfg!(target_os = "macos")
                || cfg!(windows),
            root: text("DockerRootDir"),
            rootless: options.contains("rootless"),
            architecture: text("Architecture"),
            windows: text("OSType") == "windows",
            id: text("ID"),
            system: text("OperatingSystem"),
            host: text("Name"),
        },
        memory: json.get("MemTotal").and_then(Value::as_u64).unwrap_or(0),
    })
}

pub(super) fn compose_checked(ran: &Ran) -> Outcome<()> {
    let version = ran.out.trim();
    if !ran.ok() || version.is_empty() {
        return Err(Failure::failed(tr!(
            "Docker Compose isn't installed.",
            "Docker Compose ist nicht installiert.",
            "未安装 Docker Compose。"
        ))
        .hint(tr!(
            "Kaeso needs Compose {COMPOSE_MAJOR}.{COMPOSE_MINOR} or newer: https://docs.docker.com/compose/install/",
            "Kaeso braucht Compose {COMPOSE_MAJOR}.{COMPOSE_MINOR} oder neuer: https://docs.docker.com/compose/install/",
            "Kaeso 需要 Compose {COMPOSE_MAJOR}.{COMPOSE_MINOR} 或更高版本：https://docs.docker.com/compose/install/"
        ))
        .because(Reason::ComposeMissing));
    }
    if !at_least(version, COMPOSE_MAJOR, COMPOSE_MINOR) {
        let version = version.trim_start_matches('v');
        return Err(Failure::failed(tr!(
            "Kaeso needs Docker Compose {COMPOSE_MAJOR}.{COMPOSE_MINOR} or newer; this is {version}.",
            "Kaeso braucht Docker Compose {COMPOSE_MAJOR}.{COMPOSE_MINOR} oder neuer; installiert ist {version}.",
            "Kaeso 需要 Docker Compose {COMPOSE_MAJOR}.{COMPOSE_MINOR} 或更高版本；当前为 {version}。"
        ))
        .hint(tr!(
            "Update Docker, then run this again.",
            "Aktualisieren Sie Docker und führen Sie den Befehl erneut aus.",
            "请更新 Docker，然后重新运行。"
        ))
        .because(Reason::ComposeOld)
        .details(json!({ "version": version })));
    }
    Ok(())
}

pub(super) fn linux_checked(engine: &Engine) -> Outcome<()> {
    if !engine.windows {
        return Ok(());
    }
    Err(Failure::failed(tr!(
        "Docker runs Windows containers, and Kaeso needs Linux containers.",
        "Docker führt Windows-Container aus, und Kaeso braucht Linux-Container.",
        "Docker 正在运行 Windows 容器，而 Kaeso 需要 Linux 容器。"
    ))
    .hint(tr!(
        "Choose “Switch to Linux containers…” in the menu of Docker Desktop's icon in the taskbar, then run this again.",
        "Wählen Sie „Switch to Linux containers…“ im Menü des Symbols von Docker Desktop in der Taskleiste und führen Sie den Befehl erneut aus.",
        "请在任务栏 Docker Desktop 图标的菜单中选择 “Switch to Linux containers…”，然后重新运行。"
    ))
    .because(Reason::WindowsContainers))
}

pub(super) fn architecture_checked(architecture: &str) -> Outcome<()> {
    if matches!(architecture, "x86_64" | "amd64" | "aarch64" | "arm64") {
        return Ok(());
    }
    Err(Failure::failed(tr!(
        "Kaeso's images run on x86_64 and arm64, and this Docker runs on {architecture}.",
        "Kaesos Images laufen auf x86_64 und arm64, und dieses Docker läuft auf {architecture}.",
        "Kaeso 的镜像支持 x86_64 和 arm64，而此 Docker 运行在 {architecture} 上。"
    ))
    .because(Reason::Architecture))
}

// Neither keeps Kaeso from running, so they are said and not refused.
pub(super) struct Concern {
    pub(super) reason: Reason,
    pub(super) message: String,
    pub(super) hint: String,
    pub(super) details: Value,
}

pub(super) fn low_memory(info: &Info) -> Option<Concern> {
    if info.memory == 0 || info.memory >= LOW_MEMORY {
        return None;
    }
    let megabytes = info.memory / 1_000_000;
    Some(Concern {
        reason: Reason::MemoryLow,
        message: tr!(
            "Docker has {megabytes} MB of memory, and Kaeso needs 4 GB.",
            "Docker hat {megabytes} MB Arbeitsspeicher, und Kaeso braucht 4 GB.",
            "Docker 只有 {megabytes} MB 内存，而 Kaeso 需要 4 GB。"
        ),
        hint: tr!(
            "Give Docker more if a service runs out of memory.",
            "Geben Sie Docker mehr, falls einem Dienst der Speicher ausgeht.",
            "如有服务内存不足，请为 Docker 分配更多内存。"
        ),
        details: json!({ "memory": info.memory }),
    })
}

pub(super) fn opens_local_ports(engine: &Engine) -> Option<Concern> {
    if engine.desktop || at_least(&engine.version, LOOPBACK_ENGINE, 0) {
        return None;
    }
    let version = &engine.version;
    Some(Concern {
        reason: Reason::DockerOld,
        message: tr!(
            "Docker {version} lets other machines on your network reach ports meant for this machine only.",
            "Docker {version} lässt andere Rechner in Ihrem Netz auf Ports zugreifen, die nur für diesen Rechner gedacht sind.",
            "Docker {version} 会让同一网络中的其他机器访问仅供本机使用的端口。"
        ),
        hint: tr!(
            "Update Docker to 28 or newer.",
            "Aktualisieren Sie Docker auf 28 oder neuer.",
            "请将 Docker 更新到 28 或更高版本。"
        ),
        details: json!({ "version": version }),
    })
}

impl Concern {
    pub(super) fn say(&self, out: &Out) {
        out.note(
            Some(self.reason),
            &self.message,
            Some(&self.hint),
            &self.details,
        );
    }
}

// Why Docker didn't say what it is.
#[derive(Clone, Debug)]
pub(super) enum Unasked {
    // Nothing listens, so starting it may help.
    Stopped,
    // It listens and says nothing. Starting it does nothing for one that runs.
    Hangs,
    Fails(Failure),
}

// What the versions of Docker's command say when nothing listens, or only what forwards to a
// machine that is off.
const NOBODY_LISTENS: [&str; 9] = [
    "cannot connect",
    "failed to connect",
    "error during connect",
    "is the docker daemon running",
    "connection refused",
    "cannot find the file",
    "internal server error",
    "request returned",
    "eof",
];

impl Unasked {
    fn of(said: &str) -> Unasked {
        let lower = said.to_lowercase();
        if lower.contains("permission denied") {
            Unasked::Fails(not_allowed())
        } else if said.trim().is_empty() || NOBODY_LISTENS.iter().any(|sign| lower.contains(sign)) {
            Unasked::Stopped
        } else {
            Unasked::Fails(unusable(said))
        }
    }

    pub(super) fn failure(self) -> Failure {
        match self {
            Unasked::Stopped => not_running(),
            Unasked::Hangs => no_answer(),
            Unasked::Fails(failure) => failure,
        }
    }
}

pub(super) async fn asked(limit: Duration) -> Result<Info, Unasked> {
    match run_within(limit, ["info", "--format", "{{json .}}"]).await {
        Ok(Some(ran)) => info(&ran),
        Ok(None) => Err(Unasked::Hangs),
        Err(failure) => Err(Unasked::Fails(failure)),
    }
}

// Less than `docker info` says, but at once: that also asks each of Docker's plugins what it is.
pub(super) async fn asked_quickly(limit: Duration) -> Result<Info, Unasked> {
    let ran = match run_within(limit, ["version", "--format", "{{json .}}"]).await {
        Ok(Some(ran)) => ran,
        Ok(None) => return Err(Unasked::Hangs),
        Err(failure) => return Err(Unasked::Fails(failure)),
    };
    let json: Value = serde_json::from_str(ran.out.trim()).unwrap_or(Value::Null);
    let text = |pointer: &str| {
        let value = json.pointer(pointer).and_then(Value::as_str);
        value.unwrap_or_default().to_owned()
    };
    let version = text("/Server/Version");
    if !ran.ok() || version.is_empty() {
        return Err(Unasked::of(&ran.err));
    }
    let system = text("/Server/Platform/Name");
    let parts = json.pointer("/Server/Components").and_then(Value::as_array);
    Ok(Info {
        engine: Engine {
            version,
            // `docker version` has no word for it, but names what such an engine runs in.
            rootless: parts.is_some_and(|parts| {
                parts
                    .iter()
                    .any(|part| part.get("Name").and_then(Value::as_str) == Some("rootlesskit"))
            }),
            desktop: system.contains("Docker Desktop")
                || cfg!(target_os = "macos")
                || cfg!(windows),
            architecture: text("/Server/Arch"),
            windows: text("/Server/Os") == "windows",
            system,
            ..Engine::default()
        },
        memory: 0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stopped {
    // The command brings the install up, and that needs Docker.
    Starts,
    // An install in a Docker that is stopped is stopped, too.
    Says,
}

pub(super) async fn ready(ctx: &Ctx, stopped: Stopped) -> Outcome<Engine> {
    ctx.steps.enter(&ctx.out, Step::Docker);
    let info = match asked(ANSWERS_WITHIN).await {
        Err(Unasked::Stopped) if stopped == Stopped::Starts => engine::start(&ctx.out).await?,
        Err(Unasked::Hangs) if stopped == Stopped::Starts => engine::wait(&ctx.out).await?,
        asked => asked.map_err(Unasked::failure)?,
    };
    linux_checked(&info.engine)?;
    compose_checked(&run(None, ["compose", "version", "--short"]).await?)?;
    architecture_checked(&info.engine.architecture)?;
    if let Some(concern) = low_memory(&info) {
        concern.say(&ctx.out);
    }
    ctx.steps.end(&ctx.out);
    Ok(info.engine)
}

// Only where Docker's disk is this machine's: Docker Desktop keeps its images in a disk of its own
// Linux machine, which only a container could measure.
pub(super) async fn free_bytes(engine: &Engine) -> Option<u64> {
    if engine.desktop || engine.root.is_empty() || !Path::new(&engine.root).is_absolute() {
        return None;
    }
    let mut df = Command::new("df");
    programs::of_the_system(df.as_std_mut());
    let output = df
        .kill_on_drop(true)
        .args(["-Pk", &engine.root])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    free_of(&String::from_utf8_lossy(&output.stdout))
}

fn free_of(df: &str) -> Option<u64> {
    let kilobytes: u64 = df.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
    kilobytes.checked_mul(1024)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    Port,
    Subnet,
    Disk,
    RateLimit,
}

pub(super) fn trouble(text: &str) -> Option<Trouble> {
    let text = text.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));
    if has(&["no space left on device"]) {
        Some(Trouble::Disk)
    } else if has(&[
        "address already in use",
        "port is already allocated",
        "ports are not available",
    ]) {
        Some(Trouble::Port)
    } else if has(&["pool overlaps"]) {
        Some(Trouble::Subnet)
    } else if has(&["toomanyrequests", "too many requests"]) {
        Some(Trouble::RateLimit)
    } else {
        None
    }
}

pub(super) fn disk_full(free: Option<u64>) -> Failure {
    let needed_gb = NEEDED / 1_000_000_000;
    let message = match free {
        Some(free) => {
            let free = format!("{:.1}", free as f64 / 1e9);
            tr!(
                "Docker's disk has {free} GB free, and Kaeso needs about {needed_gb} GB.",
                "Auf Dockers Datenträger sind {free} GB frei, und Kaeso braucht etwa {needed_gb} GB.",
                "Docker 的磁盘剩余 {free} GB，而 Kaeso 约需 {needed_gb} GB。"
            )
        }
        None => tr!(
            "Docker's disk is full.",
            "Dockers Datenträger ist voll.",
            "Docker 的磁盘已满。"
        ),
    };
    Failure::failed(message).hint(tr!(
        "Free space, for example with `docker system prune`, or give Docker Desktop a larger disk in its settings, then run this again.",
        "Schaffen Sie Platz, etwa mit `docker system prune`, oder geben Sie Docker Desktop in dessen Einstellungen einen größeren Datenträger und führen Sie den Befehl erneut aus.",
        "请释放空间（例如使用 `docker system prune`），或在 Docker Desktop 的设置中增大磁盘，然后重新运行。"
    ))
    .because(Reason::DiskFull)
    .details(json!({ "needed": NEEDED, "free": free }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(code: i32, out: &str, err: &str) -> Ran {
        Ran {
            code: Some(code),
            out: out.to_owned(),
            err: err.to_owned(),
        }
    }

    #[test]
    fn a_stopped_docker_and_one_the_account_may_not_use_are_told_apart() {
        let stopped = ran(
            1,
            r#"{"ServerErrors":["Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?"]}"#,
            "",
        );
        let failure = info(&stopped)
            .err()
            .map(|e| e.failure())
            .map(|f| (f.code, f.message));
        assert_eq!(
            failure,
            Some((Code::Failed, "Docker isn't running.".to_owned()))
        );
        let refused = ran(
            1,
            "",
            "permission denied while trying to connect to the Docker daemon socket",
        );
        let failure = info(&refused)
            .err()
            .map(|e| e.failure())
            .map(|f| (f.code, f.message));
        assert_eq!(
            failure,
            Some((
                Code::PermissionDenied,
                "Your account may not use Docker.".to_owned()
            ))
        );
    }

    #[test]
    fn only_a_docker_nobody_answers_for_is_a_stopped_one() {
        for said in [
            "Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?",
            "failed to connect to the docker API at unix:///var/run/docker.sock; check if the path is correct",
            "error during connect: open //./pipe/docker_engine: The system cannot find the file specified.",
            "request returned 500 Internal Server Error for API route and version",
        ] {
            assert!(matches!(Unasked::of(said), Unasked::Stopped), "{said}");
        }
        let gone =
            Unasked::of("Failed to initialize: context \"nope\": context not found").failure();
        assert_eq!(gone.message, "Docker can't be used here.");
        assert_eq!(gone.reason, None);
        assert!(gone.hint.unwrap_or_default().contains("context not found"));
    }

    #[test]
    fn a_running_docker_names_its_version_and_whether_it_is_docker_desktop() {
        let linux = ran(
            0,
            r#"{"ServerVersion":"29.1.0","OperatingSystem":"Ubuntu 24.04","DockerRootDir":"/var/lib/docker","Architecture":"x86_64","MemTotal":8000000000,"SecurityOptions":["name=seccomp","name=rootless"]}"#,
            "",
        );
        let info = info(&linux).ok();
        let engine = info.as_ref().map(|i| i.engine.clone()).unwrap_or_default();
        assert_eq!(engine.version, "29.1.0");
        assert_eq!(engine.root, "/var/lib/docker");
        assert!(engine.rootless);
        assert_eq!(info.map(|i| i.memory), Some(8_000_000_000));
    }

    #[test]
    fn compose_must_be_there_and_new_enough() {
        assert!(compose_checked(&ran(0, "v2.24.0\n", "")).is_ok());
        assert!(compose_checked(&ran(0, "5.8.0\n", "")).is_ok());
        let old = compose_checked(&ran(0, "2.23.3\n", ""))
            .err()
            .map(|f| f.message);
        assert_eq!(
            old.as_deref(),
            Some("Kaeso needs Docker Compose 2.24 or newer; this is 2.23.3.")
        );
        let none = compose_checked(&ran(1, "", "docker: 'compose' is not a docker command."))
            .err()
            .map(|f| f.message);
        assert_eq!(none.as_deref(), Some("Docker Compose isn't installed."));
        assert!(!at_least("", 2, 24));
        assert!(at_least("3.0", 2, 24));
        assert!(!at_least("1.29.2", 2, 24));
    }

    #[test]
    fn a_docker_that_runs_windows_containers_is_refused_with_the_way_out() {
        let on = |os: &str| {
            let said =
                format!(r#"{{"ServerVersion":"29.7.2","OSType":"{os}","Architecture":"x86_64"}}"#);
            let engine = info(&ran(0, &said, ""))
                .ok()
                .unwrap_or_else(|| unreachable!())
                .engine;
            linux_checked(&engine)
                .err()
                .and_then(|failure| failure.reason)
        };
        assert_eq!(on("windows"), Some(Reason::WindowsContainers));
        assert_eq!(on("linux"), None);
    }

    #[test]
    fn only_architectures_with_images_pass() {
        assert!(architecture_checked("aarch64").is_ok());
        let other = architecture_checked("riscv64").err().map(|f| f.message);
        assert_eq!(
            other.as_deref(),
            Some("Kaeso's images run on x86_64 and arm64, and this Docker runs on riscv64.")
        );
    }

    #[test]
    fn what_docker_printed_names_the_trouble() {
        let port = "Error response from daemon: failed to set up container networking: driver failed programming external connectivity on endpoint kaeso-local-caddy-1: Bind for 127.0.0.1:8080 failed: port is already allocated";
        assert_eq!(trouble(port), Some(Trouble::Port));
        assert_eq!(
            trouble("Ports are not available: exposing port TCP 127.0.0.1:8080"),
            Some(Trouble::Port)
        );
        assert_eq!(
            trouble(
                "failed to create network kaeso-local_edge: Pool overlaps with other one on this address space"
            ),
            Some(Trouble::Subnet)
        );
        assert_eq!(
            trouble("failed to register layer: write /usr/bin/clickhouse: no space left on device"),
            Some(Trouble::Disk)
        );
        assert_eq!(
            trouble("unexpected status from HEAD request: 429 Too Many Requests"),
            Some(Trouble::RateLimit)
        );
        assert_eq!(trouble("gateway is unhealthy"), None);
    }

    #[test]
    fn the_last_line_docker_printed_is_what_it_said() {
        assert_eq!(said("pulling\n\nError: denied\n \n"), "Error: denied");
        assert_eq!(
            said("docker: Error: denied\n\nRun 'docker run --help' for more information\n"),
            "docker: Error: denied"
        );
        assert_eq!(said(""), "");
        assert_eq!(said(&"x".repeat(400)).chars().count(), 301);
        let plain = with_what_docker_said(Failure::failed("It broke."), "");
        assert_eq!(plain.hint, None);
        let told = with_what_docker_said(Failure::failed("It broke.").hint("Try again."), "a\nb");
        assert_eq!(told.hint.as_deref(), Some("Try again.\nDocker said: b"));
    }

    #[test]
    fn free_space_is_read_from_df_and_a_full_disk_says_how_much_is_missing() {
        let df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 100000 60000 2000000 60% /\n";
        assert_eq!(free_of(df), Some(2_048_000_000));
        assert_eq!(free_of("nothing"), None);
        assert_eq!(
            disk_full(Some(2_048_000_000)).message,
            "Docker's disk has 2.0 GB free, and Kaeso needs about 5 GB."
        );
        assert_eq!(disk_full(None).message, "Docker's disk is full.");
    }

    #[test]
    fn a_free_disk_that_is_too_small_gives_its_numbers() {
        let failure = disk_full(Some(2_048_000_000));
        assert_eq!(failure.reason, Some(Reason::DiskFull));
        assert_eq!(
            failure.details,
            json!({ "needed": 5_000_000_000_u64, "free": 2_048_000_000_u64 })
        );
    }

    #[test]
    fn variables_that_configure_an_install_never_reach_docker_from_the_shell() {
        for name in [
            "COMPOSE_PROJECT_NAME",
            "KAESO_DOMAIN",
            "POSTGRES_PASSWORD",
            "EDGE_SUBNET",
        ] {
            assert!(from_the_shell(OsStr::new(name)), "{name}");
        }
        for name in [
            "DOCKER_HOST",
            "DOCKER_CONTEXT",
            "DOCKER_CONFIG",
            "PATH",
            "HOME",
        ] {
            assert!(!from_the_shell(OsStr::new(name)), "{name}");
        }
    }
}

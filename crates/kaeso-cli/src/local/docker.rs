use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::output::Out;

const COMPOSE_MAJOR: u64 = 2;
const COMPOSE_MINOR: u64 = 24;
// The documented minimum is 4 GB; Docker reports a little less than the machine has.
const LOW_MEMORY: u64 = 3_500_000_000;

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
    pub(super) desktop: bool,
    pub(super) root: String,
    pub(super) rootless: bool,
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

fn command(dir: Option<&Path>) -> Command {
    let mut command = Command::new("docker");
    for (name, _) in std::env::vars_os() {
        if from_the_shell(&name) {
            command.env_remove(name);
        }
    }
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command.kill_on_drop(true);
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
    output(command(dir), args).await
}

// Compose says on standard error what it does, line by line.
pub(super) async fn run_heard<I, S>(dir: &Path, args: I, hear: impl Fn(&str)) -> Outcome<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let failed = |e: std::io::Error| spawn_failure(&e);
    let mut child = command(Some(dir))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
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
            let text = String::from_utf8_lossy(&line);
            hear(&text);
            err.push_str(&text);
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
    let command = command(None);
    #[cfg(unix)]
    let command = {
        let mut command = command;
        command.process_group(0);
        command
    };
    output(command, args).await
}

async fn output<I, S>(mut command: Command, args: I) -> Outcome<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let output = command
        .args(args)
        .stdin(Stdio::null())
        .output()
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

pub(super) fn piped<I, S>(dir: &Path, args: I) -> Outcome<tokio::process::Child>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    command(Some(dir))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| spawn_failure(&e))
}

// The last thing Docker said, which names the cause more often than not.
pub(super) fn said(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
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

fn not_running() -> Failure {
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

struct Info {
    engine: Engine,
    architecture: String,
    memory: u64,
}

fn info(ran: &Ran) -> Outcome<Info> {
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
        if said.contains("permission denied") {
            return Err(not_allowed());
        }
        return Err(not_running());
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
        },
        architecture: text("Architecture"),
        memory: json.get("MemTotal").and_then(Value::as_u64).unwrap_or(0),
    })
}

fn compose_checked(ran: &Ran) -> Outcome<()> {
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
        )));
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
        )));
    }
    Ok(())
}

fn architecture_checked(architecture: &str) -> Outcome<()> {
    if matches!(architecture, "x86_64" | "amd64" | "aarch64" | "arm64") {
        return Ok(());
    }
    Err(Failure::failed(tr!(
        "Kaeso's images run on x86_64 and arm64, and this Docker runs on {architecture}.",
        "Kaesos Images laufen auf x86_64 und arm64, und dieses Docker läuft auf {architecture}.",
        "Kaeso 的镜像支持 x86_64 和 arm64，而此 Docker 运行在 {architecture} 上。"
    )))
}

pub(super) async fn ready(out: &Out) -> Outcome<Engine> {
    let info = info(&run(None, ["info", "--format", "{{json .}}"]).await?)?;
    compose_checked(&run(None, ["compose", "version", "--short"]).await?)?;
    architecture_checked(&info.architecture)?;
    if info.memory > 0 && info.memory < LOW_MEMORY {
        let megabytes = info.memory / 1_000_000;
        out.progress(&tr!(
            "Docker has {megabytes} MB of memory, and Kaeso needs 4 GB; give Docker more if a service runs out of memory.",
            "Docker hat {megabytes} MB Arbeitsspeicher, und Kaeso braucht 4 GB; geben Sie Docker mehr, falls einem Dienst der Speicher ausgeht.",
            "Docker 只有 {megabytes} MB 内存，而 Kaeso 需要 4 GB；如有服务内存不足，请为 Docker 分配更多内存。"
        ));
    }
    Ok(info.engine)
}

// Only where Docker's disk is this machine's: Docker Desktop keeps its images in a disk of its own
// Linux machine, which only a container could measure.
pub(super) async fn free_bytes(engine: &Engine) -> Option<u64> {
    if engine.desktop || engine.root.is_empty() || !Path::new(&engine.root).is_absolute() {
        return None;
    }
    let output = Command::new("df")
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

pub(super) fn disk_full(free: Option<u64>, needed_gb: u64) -> Failure {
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
        let failure = info(&stopped).err().map(|f| (f.code, f.message));
        assert_eq!(
            failure,
            Some((Code::Failed, "Docker isn't running.".to_owned()))
        );
        let refused = ran(
            1,
            "",
            "permission denied while trying to connect to the Docker daemon socket",
        );
        let failure = info(&refused).err().map(|f| (f.code, f.message));
        assert_eq!(
            failure,
            Some((
                Code::PermissionDenied,
                "Your account may not use Docker.".to_owned()
            ))
        );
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
            disk_full(Some(2_048_000_000), 5).message,
            "Docker's disk has 2.0 GB free, and Kaeso needs about 5 GB."
        );
        assert_eq!(disk_full(None, 5).message, "Docker's disk is full.");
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

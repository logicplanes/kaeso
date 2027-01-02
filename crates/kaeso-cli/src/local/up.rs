use std::convert::Infallible;

use clap::ArgMatches;
use kaeso_update::Version;
use serde_json::{Value, json};

use crate::commands::{Ctx, confirmed};
use crate::error::{Code, Failure, Outcome, Reason};
use crate::i18n::tr;
use crate::output::Reply;
use crate::stop::stopped;
use crate::{browser, files};

use super::docker::{self, Engine, Stopped, Trouble};
use super::install::{self, Install};
use super::manage::{self, State};
use super::progress::{Database, Download, Progress};
use super::pull::{self, Pull};
use super::steps::Step;
use super::{
    Names, chosen, computer, enlist, forward, home, named, release, root, string, updater,
};

const CADDY: [&str; 2] = ["caddy", "caddy-init"];
// With Caddy, the services of Kaeso's own in the edge network.
const BEHIND_CADDY: [&str; 2] = ["gateway", "console"];
const TAKEN_OUT: &str = " is not connected to the network ";
const NETWORK_CHANGED: [&str; 3] = [
    "has active endpoints",
    TAKEN_OUT,
    "config has changed but it is still used by",
];
const WAIT_SECONDS: &str = "900";
const UPDATER_ENGINE: u64 = 25;
// The gateway reads its master key as this user.
#[cfg(unix)]
const GATEWAY_USER: u32 = 65532;

fn secret() -> String {
    kaeso_crypto::random_bytes::<24>()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn used_subnets(installs: &[Install]) -> Outcome<Vec<String>> {
    let mut used: Vec<String> = installs
        .iter()
        .filter_map(|install| install.subnet().map(str::to_owned))
        .collect();
    let networks = docker::run(None, ["network", "ls", "-q"]).await?;
    let ids: Vec<&str> = networks.out.split_whitespace().collect();
    if ids.is_empty() {
        return Ok(used);
    }
    let mut args = vec![
        "network",
        "inspect",
        "--format",
        "{{range .IPAM.Config}}{{.Subnet}} {{end}}",
    ];
    args.extend(ids);
    let inspected = docker::run(None, &args).await?;
    used.extend(inspected.out.split_whitespace().map(str::to_owned));
    Ok(used)
}

fn no_subnet() -> Failure {
    Failure::failed(tr!(
        "No address range is free for Kaeso's network in Docker.",
        "In Docker ist kein Adressbereich für Kaesos Netzwerk frei.",
        "Docker 中没有可供 Kaeso 网络使用的空闲地址段。"
    ))
    .hint(tr!(
        "Remove networks nothing uses with `docker network prune`, then run this again.",
        "Entfernen Sie ungenutzte Netzwerke mit `docker network prune` und führen Sie den Befehl erneut aus.",
        "请用 `docker network prune` 删除未使用的网络，然后重新运行。"
    ))
}

async fn rootless_socket(engine: &Engine) -> Option<String> {
    if !engine.rootless {
        return None;
    }
    let ran = docker::run(
        None,
        [
            "context",
            "inspect",
            "--format",
            "{{.Endpoints.docker.Host}}",
        ],
    )
    .await
    .ok()?;
    ran.out.trim().strip_prefix("unix://").map(str::to_owned)
}

pub(super) async fn images(install: &Install) -> Outcome<(String, String)> {
    let ran = docker::run(Some(&install.dir), ["compose", "config", "--images"]).await?;
    let image = |name: &str| {
        ran.out
            .lines()
            .map(str::trim)
            .find(|line| line.contains(name))
            .map(str::to_owned)
    };
    match (image("/kaeso-gateway"), image("/kaeso-console")) {
        (Some(gateway), Some(console)) if ran.ok() => Ok((gateway, console)),
        _ => Err(docker::unreadable(&ran.err)),
    }
}

#[cfg(unix)]
fn group_of(dir: &std::path::Path) -> Option<u32> {
    std::os::unix::fs::MetadataExt::gid(&std::fs::metadata(dir).ok()?).into()
}

#[cfg(unix)]
fn mode(path: &std::path::Path, mode: u32) -> Outcome<()> {
    let permissions = std::os::unix::fs::PermissionsExt::from_mode(mode);
    std::fs::set_permissions(path, permissions).map_err(|e| Failure::file(path, &e))
}

// Takes back what was written when the step that needs it fails or is cancelled: a command that is
// cancelled just stops, wherever it waits.
pub(super) struct TakeBack<F: FnMut()> {
    back: F,
    kept: bool,
}

impl<F: FnMut()> TakeBack<F> {
    pub(super) fn unless_kept(back: F) -> TakeBack<F> {
        TakeBack { back, kept: false }
    }

    pub(super) fn keep(mut self) {
        self.kept = true;
    }
}

impl<F: FnMut()> Drop for TakeBack<F> {
    fn drop(&mut self) {
        if !self.kept {
            (self.back)();
        }
    }
}

async fn master_key(ctx: &Ctx, install: &Install, engine: &Engine) -> Outcome<()> {
    let path = install.dir.join(install::MASTER_KEYS_FILE);
    if path.is_file() {
        return Ok(());
    }
    ctx.out.progress(&tr!(
        "Creating the master key…",
        "Der Hauptschlüssel wird erstellt …",
        "正在创建主密钥…"
    ));
    let (gateway, console) = images(install).await?;
    let failed = |ran: &docker::Ran| {
        let failure = match docker::trouble(&ran.all()) {
            Some(Trouble::Disk) => docker::disk_full(None),
            _ => Failure::failed(tr!(
                "The master key couldn't be created.",
                "Der Hauptschlüssel ließ sich nicht erstellen.",
                "无法创建主密钥。"
            )),
        };
        docker::with_what_docker_said(failure, &ran.err)
    };
    let ran = docker::run(
        None,
        [
            "run",
            "--rm",
            "--log-driver",
            "none",
            &gateway,
            "master-key",
            "generate",
        ],
    )
    .await?;
    if !ran.ok() || ran.out.trim().is_empty() {
        return Err(failed(&ran));
    }
    files::replace(&path, ran.out.as_bytes())?;
    // Docker Desktop reads the folder as you; an engine on this machine reads it as the gateway's user.
    #[cfg(unix)]
    if engine.desktop {
        mode(&path, 0o400)?;
    } else {
        let unread = TakeBack::unless_kept(|| {
            let _ = std::fs::remove_file(&path);
        });
        let group = group_of(&install.dir).unwrap_or(GATEWAY_USER);
        let mount = format!("{}:/kaeso", install.dir.display());
        let own = format!(
            "chown {GATEWAY_USER}:{group} /kaeso/master-keys && chmod 0440 /kaeso/master-keys"
        );
        let ran = docker::run(
            None,
            [
                "run",
                "--rm",
                "--user",
                "0:0",
                "--volume",
                &mount,
                "--entrypoint",
                "sh",
                &console,
                "-c",
                &own,
            ],
        )
        .await?;
        if !ran.ok() {
            return Err(failed(&ran));
        }
        unread.keep();
    }
    #[cfg(not(unix))]
    let _ = (engine, console);
    Ok(())
}

// The images to download, with what the registry says of each once it has answered.
async fn follow(download: &Download<'_>, images: Vec<String>, engine: &Engine) -> Infallible {
    let ask = images.iter().map(async |image| {
        if let Some(layers) = pull::sizes(image, &engine.architecture).await {
            download.sized(image, layers);
        }
    });
    futures::future::join_all(ask).await;
    std::future::pending().await
}

async fn pull(ctx: &Ctx, install: &Install, engine: &Engine) -> Outcome<()> {
    ctx.steps.enter(&ctx.out, Step::Images);
    ctx.out.progress(&tr!(
        "Downloading Kaeso's images…",
        "Kaesos Images werden heruntergeladen …",
        "正在下载 Kaeso 的镜像…"
    ));
    ctx.out.event(&json!({ "event": "pulling" }));
    let wanted = if ctx.out.is_followed() {
        let config = ["compose", "config", "--format", "json"];
        Pull::of(&docker::run(Some(&install.dir), config).await?.out)
    } else {
        Pull::default()
    };
    let images = wanted.images();
    let download = Download::new(&ctx.out, &ctx.steps, wanted);
    let work = async {
        let hear = |line: &pull::Line| download.heard(line);
        tokio::select! {
            ran = docker::run_heard(&install.dir, ["compose", "pull"], hear) => ran,
            never = follow(&download, images, engine) => match never {},
        }
    };
    let ran = download.during(work).await?;
    if ran.ok() {
        ctx.steps.end(&ctx.out);
        return Ok(());
    }
    if ctx.stop.is_asked() {
        return Err(stopped());
    }
    let failure = match docker::trouble(&ran.all()) {
        Some(Trouble::Disk) => docker::disk_full(None),
        Some(Trouble::RateLimit) => Failure::new(
            Code::RateLimited,
            tr!(
                "The image registry answers that this machine downloaded too much for now.",
                "Die Image-Registry meldet, dass dieser Rechner vorerst zu viel heruntergeladen hat.",
                "镜像仓库提示本机当前的下载量已超出限制。"
            ),
        )
        .hint(tr!(
            "Wait a while or sign in with `docker login`, then run this again.",
            "Warten Sie eine Weile oder melden Sie sich mit `docker login` an und führen Sie den Befehl erneut aus.",
            "请稍候或使用 `docker login` 登录，然后重新运行。"
        ))
        .because(Reason::ImageUnreachable),
        _ => Failure::new(
            Code::Unreachable,
            tr!(
                "Kaeso's images couldn't be downloaded.",
                "Kaesos Images ließen sich nicht herunterladen.",
                "无法下载 Kaeso 的镜像。"
            ),
        )
        .hint(tr!(
            "Check the connection, then run this again.",
            "Prüfen Sie die Verbindung und führen Sie den Befehl erneut aus.",
            "请检查网络连接，然后重新运行。"
        ))
        .because(Reason::ImageUnreachable),
    };
    Err(docker::with_what_docker_said(failure, &ran.err))
}

async fn move_subnet(ctx: &Ctx, install: &Install) -> Outcome<()> {
    let others: Vec<Install> = install::all(&root(ctx))?
        .into_iter()
        .filter(|other| other.name != install.name)
        .collect();
    let mut used = used_subnets(&others).await?;
    used.extend(install.subnet().map(str::to_owned));
    let subnet = install::free_subnet(&used).ok_or_else(no_subnet)?;
    let path = install.dir.join(install::ENV_FILE);
    let env = files::read(&path)?.unwrap_or_default();
    let env = install::with_subnet(&String::from_utf8_lossy(&env), &subnet);
    files::replace(&path, env.as_bytes())
}

async fn didnt_start(ctx: &Ctx, install: &Install, progress: &Progress<'_>, said: &str) -> Failure {
    let name = &install.name;
    let mut failing = Vec::new();
    if let Ok(services) = manage::services(install).await {
        for service in services.iter().filter(|s| s.failing()) {
            failing.push(service.name.clone());
            if ctx.out.json {
                continue;
            }
            let service = &service.name;
            ctx.out.progress(&tr!(
                "\n{service}, the last lines of its log:",
                "\n{service}, die letzten Zeilen des Protokolls:",
                "\n{service} 日志的最后几行："
            ));
            let _ = docker::pass(
                Some(&install.dir),
                [
                    "compose",
                    "logs",
                    "--no-log-prefix",
                    "--tail",
                    "15",
                    service,
                ],
                false,
            )
            .await;
        }
    }
    let newer_data = failing.iter().any(|service| service == manage::GATEWAY)
        && forward::refuses_its_data(install).await;
    // What Compose says when its --wait-timeout is over.
    let timed_out = ["not healthy after", "deadline exceeded"]
        .iter()
        .any(|sign| said.contains(sign));
    let service = failing.first().cloned().or_else(|| progress.waited_for());
    progress.broke_at(service.as_deref());
    let failure = Failure::failed(if failing.is_empty() {
        match progress.gave_up_on().filter(|_| timed_out) {
            Some((what, lasted)) => tr!(
                "Kaeso \"{name}\" didn't start: after {lasted}, it still waited for {what}.",
                "Kaeso „{name}“ ist nicht gestartet: Nach {lasted} wartete es noch auf {what}.",
                "Kaeso“{name}”未能启动：{lasted}后仍在等待{what}。"
            ),
            None => tr!(
                "Kaeso \"{name}\" didn't start.",
                "Kaeso „{name}“ ist nicht gestartet.",
                "Kaeso“{name}”未能启动。"
            ),
        }
    } else {
        let failing = failing.join(&super::comma());
        tr!(
            "Kaeso \"{name}\" didn't start: {failing} didn't become healthy.",
            "Kaeso „{name}“ ist nicht gestartet: {failing} wurde nicht gesund.",
            "Kaeso“{name}”未能启动：{failing} 未能进入健康状态。"
        )
    })
    .hint(if newer_data {
        tr!(
            "A newer release changed its database already, and an older one can't run on it. `kaeso update -i {name}` brings it to the newest release.",
            "Ein neueres Release hat die Datenbank bereits umgestellt, und ein älteres läuft nicht darauf. `kaeso update -i {name}` bringt Kaeso auf das neueste Release.",
            "更新的版本已迁移数据库，旧版本无法在其上运行。可用 `kaeso update -i {name}` 更新到最新版本。"
        )
    } else {
        tr!(
        "`kaeso logs -i {name}` shows more; fix the cause, then run `kaeso up {name}` again.",
        "`kaeso logs -i {name}` zeigt mehr; beheben Sie die Ursache und führen Sie `kaeso up {name}` erneut aus.",
        "`kaeso logs -i {name}` 可查看更多信息；排除原因后请重新运行 `kaeso up {name}`。"
    )})
    .because(Reason::DidNotStart)
    .details(json!({ "service": service }));
    docker::with_what_docker_said(failure, said)
}

fn port_in_use(install: &Install, port: u16) -> Failure {
    let name = &install.name;
    install::port_taken(port).hint(tr!(
        "Kaeso \"{name}\" answers on that port. Stop the other program, then run `kaeso up {name}` again.",
        "Kaeso „{name}“ antwortet auf diesem Port. Beenden Sie das andere Programm und führen Sie `kaeso up {name}` erneut aus.",
        "Kaeso“{name}”使用该端口。请停止另一个程序，然后重新运行 `kaeso up {name}`。"
    ))
}

// A service from compose.override.yaml in a network that changed. Compose has taken it out of that
// network and fails when it does so again.
async fn left_out(said: &str) -> Option<Failure> {
    let (before, after) = said.rsplit_once(TAKEN_OUT)?;
    let container = before.split_whitespace().next_back()?;
    let network = after.split_whitespace().next()?;
    let label = "{{index .Config.Labels \"com.docker.compose.service\"}}";
    let service = match docker::run(None, ["inspect", "--format", label, container]).await {
        Ok(ran) if ran.ok() && !ran.out.trim().is_empty() => ran.out.trim().to_owned(),
        _ => container.to_owned(),
    };
    Some(Failure::failed(tr!(
        "Docker's network {network} changed, and the service {service}, which isn't one of Kaeso's own, is still set to use it.",
        "Dockers Netzwerk {network} hat sich geändert, und der Dienst {service}, der nicht zu Kaeso gehört, soll es weiterhin nutzen.",
        "Docker 网络 {network} 已更改，而不属于 Kaeso 的服务 {service} 仍设置为使用该网络。"
    ))
    .hint(tr!(
        "Take {service} out of that network in compose.override.yaml, or stop and remove it with `docker compose rm --stop {service}`, then run this again.",
        "Nehmen Sie {service} in der compose.override.yaml aus diesem Netzwerk, oder stoppen und entfernen Sie ihn mit `docker compose rm --stop {service}`, und führen Sie den Befehl erneut aus.",
        "请在 compose.override.yaml 中将 {service} 移出该网络，或用 `docker compose rm --stop {service}` 停止并删除它，然后重新运行。"
    )))
}

async fn compose_up(
    install: &Install,
    progress: &Progress<'_>,
    options: &[&str],
    services: &[String],
) -> Outcome<docker::Ran> {
    let mut args: Vec<String> = ["compose", "up", "--detach"].map(str::to_owned).into();
    args.extend(options.iter().map(|option| (*option).to_owned()));
    args.extend(["--wait", "--wait-timeout", WAIT_SECONDS].map(str::to_owned));
    args.extend(services.iter().cloned());
    let up = docker::run_heard(&install.dir, &args, |line| progress.heard(line));
    progress.during(install, up).await
}

fn in_the_way(container: &str, said: &str) -> Failure {
    docker::with_what_docker_said(
        Failure::failed(tr!(
            "The container {container}, which an update left behind, couldn't be cleared away.",
            "Der Container {container}, den ein Update zurückgelassen hat, ließ sich nicht aufräumen.",
            "无法清理更新留下的容器 {container}。"
        )),
        said,
    )
}

// Compose takes a container an update left behind for the service itself, and then fails on it:
// it never became healthy, or has the name the next one needs. One that is the service's only
// container may hold data in a volume without a name, so it gets its name back instead.
pub(super) async fn clear_away(ctx: &Ctx, install: &Install) -> Outcome<()> {
    let mut services = manage::services(install).await?;
    services.sort_by_key(|s| s.state != "running");
    let names: Vec<String> = services.iter().map(|s| s.container.clone()).collect();
    for service in &mut services {
        let Some(name) = service.stands_in_for().map(str::to_owned) else {
            continue;
        };
        if names.contains(&name) {
            continue;
        }
        let container = service.container.clone();
        let again = docker::run(None, ["rename", &service.id, &name]).await?;
        // In use when another one just took the name; then this one is left over.
        if again.ok() {
            ctx.out.note(None, &tr!(
                "Renamed the container {container} to {name}, which an update that broke off didn't get to.",
                "Container {container} in {name} umbenannt; dazu war ein abgebrochenes Update nicht mehr gekommen.",
                "已将容器 {container} 重命名为 {name}，中断的更新未能完成这一步。"
            ), None, &Value::Null);
            service.container = name;
        } else if !again.err.to_lowercase().contains("already in use") {
            return Err(in_the_way(&container, &again.err));
        }
    }
    let left: Vec<&manage::Service> = services
        .iter()
        .filter(|s| s.stands_in_for().is_some())
        .collect();
    if left.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = left.iter().map(|s| s.container.as_str()).collect();
    let listed = names.join(&super::comma());
    ctx.out.note(None, &tr!(
        "Removing the containers an update that broke off left behind: {listed}…",
        "Container, die ein abgebrochenes Update zurückgelassen hat, werden entfernt: {listed} …",
        "正在删除中断的更新留下的容器：{listed}…"
    ), None, &Value::Null);
    ctx.out
        .event(&json!({ "event": "removing_left_over", "containers": names }));
    for service in left {
        for command in ["stop", "rm"] {
            let ran = docker::run(None, [command, &service.id]).await?;
            if !ran.ok() && !ran.err.to_lowercase().contains("no such container") {
                return Err(in_the_way(&service.container, &ran.err));
            }
        }
    }
    Ok(())
}

// docker-proxy turns unhealthy while docker-filter is away, and Compose gives up on a service
// that is unhealthy already. One that starts anew waits for docker-filter first.
async fn refresh_proxy(install: &Install, has_filter: bool) -> Outcome<()> {
    let services = manage::services(install).await?;
    let is_up = |s: &&manage::Service| s.state == "running";
    let filtered = services
        .iter()
        .filter(is_up)
        .any(|s| s.name == "docker-filter");
    for proxy in services.iter().filter(is_up) {
        if proxy.name == "docker-proxy" && (proxy.failing() || (has_filter && !filtered)) {
            docker::run(None, ["stop", &proxy.id]).await?;
        }
    }
    Ok(())
}

// Compose removes every container it replaces before it starts the first new one, and starts
// Caddy after the gateway. So Caddy comes after the others: until then, the one that runs
// answers that Kaeso isn't back yet. The updater starts once everything else is up: one that
// starts beside it could install a release into containers Compose is still replacing.
async fn all_up(install: &Install, progress: &Progress<'_>) -> Outcome<docker::Ran> {
    let known = manage::known_services(install).await?;
    let updater = [updater::UPDATER.to_owned()];
    let has_updater = known.contains(&updater[0]);
    // Releases before 0.9.0 have no docker-filter.
    let has_filter = known.iter().any(|name| name == "docker-filter");
    let (caddy, first): (Vec<String>, Vec<String>) = known
        .into_iter()
        .filter(|name| !updater::starts_last(name))
        .partition(|name| CADDY.contains(&name.as_str()));
    let mut ran = compose_up(install, progress, &[], &first).await?;
    if NETWORK_CHANGED.iter().any(|sign| ran.err.contains(sign)) {
        // A network that changed, such as by EDGE_SUBNET, is only replaced together with Caddy:
        // Compose fails on it, or since 5.7 keeps it and only says so. It takes the others out of
        // it on the way, fails when it does so again, and since 5.2 puts them back without the
        // names they are found by. So Kaeso's own containers there start anew. A service from
        // compose.override.yaml keeps its container: a new one would start without the old one's
        // anonymous volumes.
        let all = [first, caddy].concat();
        let apart = all
            .iter()
            .filter(|name| CADDY.contains(&name.as_str()) || BEHIND_CADDY.contains(&name.as_str()));
        let mut args: Vec<&str> = vec!["compose", "rm", "--stop", "--force"];
        args.extend(apart.map(String::as_str));
        ran = docker::run(Some(&install.dir), &args).await?;
        if ran.ok() {
            ran = compose_up(install, progress, &[], &all).await?;
        }
    } else if ran.ok() && !caddy.is_empty() {
        ran = compose_up(install, progress, &["--no-deps"], &caddy).await?;
    }
    if !ran.ok() || !has_updater {
        return Ok(ran);
    }
    refresh_proxy(install, has_filter).await?;
    compose_up(install, progress, &[], &updater).await
}

// Brings every service up and waits until all of them are healthy.
pub(super) async fn start(
    ctx: &Ctx,
    mut install: Install,
    engine: &Engine,
    database: Database,
) -> Outcome<Install> {
    let services = manage::services(&install).await?;
    let serving = services
        .iter()
        .any(|s| s.name == "caddy" && s.state == "running");
    if !serving
        && let Some(port) = install.port()
        && !install::port_free(port)
    {
        return Err(port_in_use(&install, port));
    }
    master_key(ctx, &install, engine).await?;
    computer::follow(ctx, &install, engine).await?;
    clear_away(ctx, &install).await?;
    ctx.out.event(&json!({ "event": "starting" }));
    let mut moved = false;
    let progress = Progress::new(&ctx.out, &ctx.steps, &install.name, database);
    loop {
        let ran = all_up(&install, &progress).await?;
        if ran.ok() {
            progress.is_up();
            let answers = forward::answers_after_start(&install);
            progress.until_it_answers(answers).await?;
            ctx.steps.end(&ctx.out);
            return Ok(install);
        }
        if ctx.stop.is_asked() {
            return Err(stopped());
        }
        if let Some(failure) = left_out(&ran.err).await {
            return Err(failure);
        }
        match docker::trouble(&ran.all()) {
            Some(Trouble::Subnet) if !moved => {
                moved = true;
                move_subnet(ctx, &install).await?;
                install = install::load(&root(ctx), &install.name)?.unwrap_or(install);
            }
            Some(Trouble::Subnet) => return Err(no_subnet()),
            Some(Trouble::Port) => {
                let _ = docker::run(Some(&install.dir), ["compose", "down"]).await;
                return Err(port_in_use(&install, install.port().unwrap_or_default()));
            }
            Some(Trouble::Disk) => {
                return Err(docker::disk_full(docker::free_bytes(engine).await));
            }
            _ => return Err(didnt_start(ctx, &install, &progress, &ran.err).await),
        }
    }
}

async fn left_behind(name: &str) -> Outcome<()> {
    let project = install::project(name);
    let filter = format!("label=com.docker.compose.project={project}");
    let volumes = docker::run(None, ["volume", "ls", "-q", "--filter", &filter]).await?;
    if volumes.out.trim().is_empty() {
        return Ok(());
    }
    Err(Failure::new(
        Code::Conflict,
        tr!(
            "Docker still holds the data of an earlier install named \"{name}\", without the passwords that open it.",
            "Docker hält noch die Daten einer früheren Installation namens „{name}“, ohne die Passwörter, die sie öffnen.",
            "Docker 中仍保留着名为“{name}”的旧安装的数据，但打开它们的密码已不存在。"
        ),
    )
    .hint(tr!(
        "Take another name, or delete that data with `docker compose -p {project} down -v` and run this again.",
        "Nehmen Sie einen anderen Namen oder löschen Sie diese Daten mit `docker compose -p {project} down -v` und führen Sie den Befehl erneut aus.",
        "请换一个名称，或用 `docker compose -p {project} down -v` 删除这些数据后重新运行。"
    )))
}

async fn create(ctx: &Ctx, name: &str, matches: &ArgMatches, engine: &Engine) -> Outcome<Install> {
    let root = root(ctx);
    let config = root.parent().unwrap_or(&root).to_path_buf();
    let wanted = release::wanted(string(matches, "version"))?;
    let _locked = files::lock_beside(&config, install::LOCK).await?;
    left_behind(name).await?;
    if let Some(free) = docker::free_bytes(engine).await
        && free < docker::NEEDED
    {
        return Err(docker::disk_full(Some(free)));
    }
    let mut installs = install::all(&root)?;
    installs.retain(|other| other.name != name);
    let port = install::choose_port(
        matches.get_one::<u16>("port").copied(),
        &install::reserved(&installs),
        install::port_free,
    )?;
    let subnet = install::free_subnet(&used_subnets(&installs).await?).ok_or_else(no_subnet)?;
    ctx.out.progress(&tr!(
        "Installing Kaeso \"{name}\" on port {port}…",
        "Kaeso „{name}“ wird auf Port {port} installiert …",
        "正在安装 Kaeso“{name}”，端口 {port}…"
    ));
    ctx.out
        .event(&json!({ "event": "installing", "name": name, "port": port }));
    ctx.steps.enter(&ctx.out, Step::Release);
    let release = release::fetch(wanted.as_ref()).await?;
    ctx.steps.end(&ctx.out);
    let dir = root.join(name);
    let _install_locked = files::lock_beside(&dir, install::INSTALL_LOCK).await?;
    let with_updater = !matches.get_flag("no-updater")
        && cfg!(target_os = "linux")
        && !engine.desktop
        && docker::at_least(&engine.version, UPDATER_ENGINE, 0);
    let socket = rootless_socket(engine).await;
    let settings = install::Settings {
        name,
        port,
        subnet: &subnet,
        secrets: [secret(), secret(), secret(), secret()],
        updater: with_updater.then(|| install::Updater {
            token: format!("{}{}", secret(), secret()),
            dir: &dir,
            socket: socket.as_deref(),
        }),
    };
    write_compose(&dir, &release.compose)?;
    files::replace(
        &dir.join(install::OVERRIDE_FILE),
        install::Override {
            port,
            computer: None,
        }
        .text()
        .as_bytes(),
    )?;
    files::replace(
        &dir.join(install::ENV_FILE),
        install::env_file(&settings).as_bytes(),
    )?;
    install::load(&root, name)?.ok_or_else(|| {
        Failure::failed(tr!(
            "The new install's files couldn't be read back.",
            "Die Dateien der neuen Installation ließen sich nicht wieder lesen.",
            "无法读回新安装的文件。"
        ))
    })
}

// The updater's container reads compose.yaml as another user, so it is the one file here
// that isn't private; it holds no secret. One that is there is written in place, so it keeps
// the group and mode that let the updater write it.
fn write_compose(dir: &std::path::Path, compose: &[u8]) -> Outcome<()> {
    let path = dir.join(install::COMPOSE_FILE);
    if path.is_file() {
        match std::fs::write(&path, compose) {
            // Its folder is yours, so a file that isn't, as after `sudo`, is replaced.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {}
            written => return written.map_err(|e| Failure::file(&path, &e)),
        }
    }
    files::replace(&path, compose)?;
    #[cfg(unix)]
    mode(&path, 0o644)?;
    Ok(())
}

fn link_in(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|word| {
            (word.starts_with("http://") || word.starts_with("https://"))
                && word.contains("/setup#token=")
        })
        .map(str::to_owned)
}

// A new one each time while nobody has an account, so somebody who lost the last one gets in.
// `None` when there is an account.
async fn setup_link(install: &Install) -> Outcome<Option<String>> {
    let binary = manage::binary(install).await?;
    let ran = docker::run(
        Some(&install.dir),
        ["compose", "exec", "-T", "gateway", binary, "setup-link"],
    )
    .await?;
    if ran.ok() {
        return Ok(link_in(&ran.out));
    }
    let name = &install.name;
    Err(Failure::failed(tr!(
        "Kaeso \"{name}\" didn't say whether it still needs its first user.",
        "Kaeso „{name}“ hat nicht gesagt, ob noch der erste Benutzer fehlt.",
        "Kaeso“{name}”未能说明是否仍需创建第一个用户。"
    ))
    .hint(tr!(
        "If nobody can sign in yet, run `kaeso up {name}` again for the setup link.",
        "Falls sich noch niemand anmelden kann, führen Sie `kaeso up {name}` erneut aus, um den Einrichtungslink zu erhalten.",
        "如果还没有人能登录，请重新运行 `kaeso up {name}` 以获取设置链接。"
    )))
}

fn fixed_at_creation(install: &Install, matches: &ArgMatches, unfinished: bool) -> Outcome<()> {
    let name = &install.name;
    if let Some(port) = matches.get_one::<u16>("port").copied()
        && let Some(own) = install.port()
        && port != own
    {
        return Err(Failure::new(
            Code::Conflict,
            tr!(
                "Kaeso \"{name}\" is installed already and answers on port {own}.",
                "Kaeso „{name}“ ist bereits installiert und antwortet auf Port {own}.",
                "Kaeso“{name}”已安装，使用端口 {own}。"
            ),
        )
        .hint(tr!(
            "Leave --port out to start it, or give another name to install a second Kaeso on port {port}.",
            "Lassen Sie --port weg, um es zu starten, oder geben Sie einen anderen Namen an, um ein zweites Kaeso auf Port {port} zu installieren.",
            "省略 --port 即可启动它；如需在端口 {port} 上安装第二个 Kaeso，请使用其他名称。"
        )));
    }
    if matches.get_flag("local-servers") && !unfinished {
        return Err(Failure::new(
            Code::Conflict,
            tr!(
                "Kaeso \"{name}\" is installed already, and --local-servers is only for a new install.",
                "Kaeso „{name}“ ist bereits installiert, und --local-servers gilt nur für eine neue Installation.",
                "Kaeso“{name}”已安装，而 --local-servers 仅用于新安装。"
            ),
        )
        .hint(tr!(
            "Let it reach servers on this computer with `kaeso local servers on -i {name}`.",
            "Erlauben Sie ihm die Server auf diesem Computer mit `kaeso local servers on -i {name}`.",
            "可用 `kaeso local servers on -i {name}` 允许它访问这台电脑上的服务器。"
        )));
    }
    // The same command again goes on with a download that was cancelled.
    let same = unfinished
        && release::wanted(string(matches, "version"))?.map(|version| version.to_string())
            == install.version();
    if string(matches, "version").is_some() && !same {
        return Err(Failure::new(
            Code::Conflict,
            tr!(
                "Kaeso \"{name}\" is installed already, and --version only chooses a new install's release.",
                "Kaeso „{name}“ ist bereits installiert, und --version wählt nur das Release einer neuen Installation.",
                "Kaeso“{name}”已安装，而 --version 仅用于选择新安装的版本。"
            ),
        )
        .hint(tr!(
            "Change its release with `kaeso update -i {name} --version <version>`.",
            "Ändern Sie das Release mit `kaeso update -i {name} --version <Version>`.",
            "请用 `kaeso update -i {name} --version <版本>` 更改其版本。"
        )));
    }
    Ok(())
}

pub(super) async fn up(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let installs = install::all(&root(ctx))?;
    let existing = match string(matches, "name") {
        Some(name) => {
            let name = install::valid_name(name)?;
            installs
                .iter()
                .find(|i| i.name == name)
                .cloned()
                .ok_or(name)
        }
        None if ctx.chosen.is_some() || !installs.is_empty() => Ok(match &ctx.chosen {
            Some(wanted) => named(ctx, &installs, wanted, Names::of(ctx))?,
            None => chosen(ctx)?,
        }),
        None => Err(install::DEFAULT_NAME.to_owned()),
    };
    // The first start was cut off while it downloaded.
    let unfinished = existing
        .as_ref()
        .is_ok_and(|install| !install.dir.join(install::MASTER_KEYS_FILE).is_file());
    let fixed = existing.as_ref().map_or(Ok(()), |install| {
        fixed_at_creation(install, matches, unfinished)
    });
    // Nothing of it ran yet, so another port or release is chosen as for a new install.
    let anew = unfinished && fixed.is_err();
    match &existing {
        Ok(_) if !unfinished => ctx.steps.expect(&ctx.out, &Step::START),
        Ok(_) if !anew => ctx.steps.expect(&ctx.out, &Step::GO_ON),
        _ => ctx.steps.expect(&ctx.out, &Step::INSTALL),
    }
    if !anew {
        fixed.clone()?;
    }
    let engine = docker::ready(ctx, Stopped::Starts).await?;
    let existing = match existing {
        Ok(install) if anew => {
            if home::has_data(&install).await {
                fixed?;
            }
            Err(install.name)
        }
        existing => existing,
    };
    let servers = (existing.is_err() || unfinished) && computer::wanted(ctx, matches, &engine)?;
    let (install, created) = match existing {
        Ok(install) => {
            if !unfinished {
                home::checked(&install, &engine).await?;
            }
            (install, false)
        }
        Err(name) => {
            if let Some(concern) = docker::opens_local_ports(&engine) {
                concern.say(&ctx.out);
            }
            (create(ctx, &name, matches, &engine).await?, true)
        }
    };
    let _locked = install.lock().await?;
    if created || unfinished {
        home::remember(&install, &engine).await?;
    }
    let name = install.name.clone();
    let held = updater::hold(ctx, &install, updater::Then::Starts).await?;
    let job = held.job();
    let install = held
        .during(async {
            if created || unfinished {
                pull(ctx, &install, &engine).await?;
                ctx.steps.enter(&ctx.out, Step::Databases);
                if servers {
                    computer::allow(ctx, &install, &engine).await?;
                } else {
                    computer::refuse(&install)?;
                }
            } else if let Some(install) = go_on(ctx, &install, &engine, job.as_ref()).await? {
                return Ok(install);
            }
            master_key(ctx, &install, &engine).await?;
            ctx.out.progress(&if created || unfinished {
                tr!(
                    "Starting Kaeso \"{name}\"; the first start can take a few minutes…",
                    "Kaeso „{name}“ wird gestartet; der erste Start kann einige Minuten dauern …",
                    "正在启动 Kaeso“{name}”；首次启动可能需要几分钟…"
                )
            } else {
                tr!(
                    "Starting Kaeso \"{name}\"…",
                    "Kaeso „{name}“ wird gestartet …",
                    "正在启动 Kaeso“{name}”…"
                )
            });
            let database = if created || unfinished {
                Database::SetUp
            } else {
                Database::Kept
            };
            start(ctx, install.clone(), &engine, database).await
        })
        .await?;
    let (instance, added) = enlist(ctx, &install, !matches.get_flag("no-use"))?;
    let list = ctx.store.load()?;
    let current = list.current == Some(instance.id);
    let setup = setup_link(&install).await.unwrap_or_else(|failure| {
        ctx.out.note(
            None,
            &failure.message,
            failure.hint.as_deref(),
            &Value::Null,
        );
        None
    });
    let address = install.address();
    let mut text = ctx.out.done(&tr!(
        "Kaeso \"{name}\" runs at {address}.",
        "Kaeso „{name}“ läuft unter {address}.",
        "Kaeso“{name}”正在运行，地址为 {address}。"
    ));
    let listed = &instance.name;
    if added {
        text.push('\n');
        text.push_str(&if current {
            tr!(
                "It is in your instance list as \"{listed}\" and is the current instance.",
                "Es steht als „{listed}“ in Ihrer Instanzliste und ist die aktuelle Instanz.",
                "它已作为“{listed}”加入实例列表，并成为当前实例。"
            )
        } else {
            tr!(
                "It is in your instance list as \"{listed}\"; make it the current one with `kaeso instance use {listed}`.",
                "Es steht als „{listed}“ in Ihrer Instanzliste; machen Sie es mit `kaeso instance use {listed}` zur aktuellen Instanz.",
                "它已作为“{listed}”加入实例列表；可用 `kaeso instance use {listed}` 将其设为当前实例。"
            )
        });
    }
    if servers && let Some(said) = computer::said(&install)? {
        text.push('\n');
        text.push_str(&said);
    }
    let mut opened = false;
    if let Some(link) = &setup {
        opened = ctx.out.interactive && !matches.get_flag("no-open") && browser::open(link);
        text.push_str("\n\n");
        text.push_str(&if opened {
            tr!(
                "Create the first user on the page that opened in your browser, or with this link:",
                "Legen Sie den ersten Benutzer auf der Seite an, die sich im Browser geöffnet hat, oder mit diesem Link:",
                "请在浏览器打开的页面中创建第一个用户，或使用此链接："
            )
        } else {
            tr!(
                "Open this link to create the first user:",
                "Öffnen Sie diesen Link, um den ersten Benutzer anzulegen:",
                "请打开此链接创建第一个用户："
            )
        });
        text.push_str(&format!("\n  {link}"));
    } else if created || added {
        text.push('\n');
        text.push_str(&tr!(
            "Sign in to it with `kaeso login`.",
            "Melden Sie sich mit `kaeso login` dort an.",
            "请用 `kaeso login` 登录。"
        ));
    }
    let mut data = manage::install_json(&install, State::Running, Some(&(instance, current)));
    if let Some(object) = data.as_object_mut() {
        object.insert("created".to_owned(), json!(created));
        object.insert("setup_url".to_owned(), json!(setup));
        object.insert("opened".to_owned(), json!(opened));
    }
    Ok(Reply { data, text })
}

fn restore(install: &Install, earlier: Option<&[u8]>) -> Outcome<()> {
    let previous = install.dir.join(install::PREVIOUS_FILE);
    if let Some(running) = files::read(&previous)? {
        write_compose(&install.dir, &running)?;
    }
    match earlier {
        Some(earlier) => files::replace(&previous, earlier),
        None => {
            let _ = std::fs::remove_file(&previous);
            Ok(())
        }
    }
}

fn update_json(install: &Install, from: Option<&Version>, to: &Version, updated: bool) -> Value {
    json!({
        "name": install.name,
        "url": install.address(),
        "from": from.map(Version::to_string),
        "version": to.to_string(),
        "updated": updated,
        "release_notes": release::notes(to),
    })
}

// What the install runs, and what its compose.yaml names. After an update that stopped halfway,
// compose.yaml already names the new release while the old one still runs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Versions {
    on_disk: Option<Version>,
    running: Option<Version>,
}

impl Versions {
    async fn of(install: &Install) -> Outcome<Versions> {
        let services = manage::services(install).await?;
        let parsed = |v: Option<String>| v.and_then(|v| Version::parse(&v).ok());
        Ok(Versions {
            on_disk: parsed(install.version()),
            running: parsed(manage::running_version(&services)),
        })
    }

    fn from(&self) -> Option<&Version> {
        self.running.as_ref().or(self.on_disk.as_ref())
    }

    fn are(&self, target: &Version) -> bool {
        self.on_disk.as_ref() == Some(target) && self.running.as_ref().is_none_or(|r| r == target)
    }

    // compose.yaml names a newer release than the one that runs. The other way round, the
    // updater switched the gateway and never wrote the file.
    fn halfway(&self) -> bool {
        matches!((&self.on_disk, &self.running), (Some(named), Some(runs)) if named > runs)
    }

    fn before(&self, target: &Version) -> Option<&Version> {
        self.running
            .as_ref()
            .filter(|runs| *runs < target)
            .or(self.on_disk.as_ref())
    }
}

// Starts the release this install went on to, when compose.yaml still names the one before.
pub(super) async fn go_on(
    ctx: &Ctx,
    install: &Install,
    engine: &Engine,
    job: Option<&updater::Job>,
) -> Outcome<Option<Install>> {
    let Some(release) = forward::ahead(ctx, install, job).await? else {
        return Ok(None);
    };
    let versions = Versions::of(install).await?;
    switch(ctx, install, engine, &release, &versions, true)
        .await
        .map(Some)
}

fn never_back(name: &str, from: &Version, target: &Version) -> Failure {
    Failure::new(
        Code::Conflict,
        tr!(
            "Kaeso \"{name}\" is on {from}, which is newer than {target}.",
            "Kaeso „{name}“ ist auf {from} und damit neuer als {target}.",
            "Kaeso“{name}”当前为 {from}，比 {target} 更新。"
        ),
    )
    .hint(tr!(
        "Kaeso's data only moves forward; going back needs a backup from before the update: https://docs.kaeso.app/self-hosting/upgrades#downgrade",
        "Kaesos Daten gehen nur vorwärts; der Weg zurück braucht eine Sicherung von vor dem Update: https://docs.kaeso.app/de/self-hosting/upgrades#downgrade",
        "Kaeso 的数据只能向前迁移；回退需要更新前的备份：https://docs.kaeso.app/zh-CN/self-hosting/upgrades#降级"
    ))
    .because(Reason::NeverBack)
    .details(json!({ "installed": from.to_string(), "version": target.to_string() }))
}

// The newer release may not run right now, and starting is what gets it going again.
fn gone_on(name: &str, newer: &Version, target: &Version) -> Failure {
    let failure = never_back(name, newer, target);
    let start = tr!(
        "`kaeso up {name}` starts it on {newer}.",
        "`kaeso up {name}` startet es auf {newer}.",
        "可用 `kaeso up {name}` 以 {newer} 启动。"
    );
    let hint = match &failure.hint {
        Some(why) => format!("{start}\n{why}"),
        None => start,
    };
    failure.hint(hint)
}

fn steps_done(ctx: &Ctx, target: &Version) -> Outcome<()> {
    let notes = release::notes(target);
    let cancelled = || {
        Failure::new(
            Code::Cancelled,
            tr!(
                "Kaeso {target} asks for steps by hand, so nothing was updated.",
                "Kaeso {target} verlangt Handarbeit; nichts wurde aktualisiert.",
                "Kaeso {target} 需要手动步骤，因此未进行更新。"
            ),
        )
        .hint(tr!(
            "Read {notes}, do what it lists, then run this again with --yes.",
            "Lesen Sie {notes}, erledigen Sie, was dort steht, und führen Sie den Befehl mit --yes erneut aus.",
            "请阅读 {notes} 并完成其中列出的步骤，然后加上 --yes 重新运行。"
        ))
        .because(Reason::StepsByHand)
        .details(json!({ "version": target.to_string(), "notes": notes }))
    };
    if !ctx.out.interactive {
        return Err(cancelled());
    }
    ctx.out.progress(&tr!(
        "Kaeso {target} asks for steps by hand before or after the update: {notes}",
        "Kaeso {target} verlangt Handarbeit vor oder nach dem Update: {notes}",
        "Kaeso {target} 在更新前后需要手动步骤：{notes}"
    ));
    if confirmed(&tr!(
        "Have you done them, and should the update go on?",
        "Haben Sie sie erledigt, und soll das Update fortfahren?",
        "您已完成这些步骤并要继续更新吗？"
    ))? {
        Ok(())
    } else {
        Err(cancelled())
    }
}

pub(super) async fn update(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    let wanted = release::wanted(string(matches, "version"))?;
    ctx.steps.expect(&ctx.out, &Step::UPDATE);
    let _locked = install.lock().await?;
    let engine = docker::ready(ctx, Stopped::Starts).await?;
    home::checked(&install, &engine).await?;
    let name = install.name.clone();
    ctx.steps.enter(&ctx.out, Step::Release);
    ctx.out.progress(&if wanted.is_some() {
        tr!(
            "Looking for the release…",
            "Das Release wird gesucht …",
            "正在查找版本…"
        )
    } else {
        tr!(
            "Finding the newest version…",
            "Die neueste Version wird gesucht …",
            "正在查找最新版本…"
        )
    });
    let release = release::fetch(wanted.as_ref()).await?;
    ctx.steps.end(&ctx.out);
    let target = release.version.clone();
    let mut agreed = matches.get_flag("yes");
    let (held, versions) = loop {
        let installed = updater::settled(ctx, &install).await?;
        let versions = Versions::of(&install).await?;
        if versions.are(&target) {
            let text = if installed == Some(target.to_string()) {
                tr!(
                    "The updater has just installed {target}, so Kaeso \"{name}\" is on it already.",
                    "Der Updater hat {target} gerade installiert; Kaeso „{name}“ ist daher bereits darauf.",
                    "更新器刚刚安装了 {target}，因此 Kaeso“{name}”已是该版本。"
                )
            } else {
                tr!(
                    "Kaeso \"{name}\" is on {target} already.",
                    "Kaeso „{name}“ ist bereits auf {target}.",
                    "Kaeso“{name}”已是 {target} 版本。"
                )
            };
            let done = |text: String| Reply {
                data: update_json(&install, versions.from(), &target, false),
                text,
            };
            // `kaeso down` removes every container, so somebody stopped it on purpose.
            if manage::services(&install).await?.is_empty() {
                return Ok(done(format!(
                    "{text}\n{}",
                    tr!(
                        "It is stopped; start it with `kaeso up {name}`.",
                        "Es ist angehalten; starten Sie es mit `kaeso up {name}`.",
                        "它已停止；可用 `kaeso up {name}` 启动。"
                    )
                )));
            }
            if versions.running.is_some()
                && !manage::lacks_something(&install).await?
                && forward::answers(&install, 3).await.is_ok()
            {
                return Ok(done(text));
            }
            let held = updater::hold(ctx, &install, updater::Then::Starts).await?;
            let job = held.job();
            held.during(async {
                if let Some(newer) = forward::beyond(&install, job.as_ref(), &target).await? {
                    return Err(gone_on(&name, &newer, &target));
                }
            ctx.out.progress(&tr!(
                "Kaeso \"{name}\" is on {target} already, but not all of it runs and answers; starting it…",
                "Kaeso „{name}“ ist bereits auf {target}, aber es läuft und antwortet nicht vollständig; es wird gestartet …",
                "Kaeso“{name}”已是 {target} 版本，但未能完全运行并响应；正在启动…"
            ));
                start(ctx, install.clone(), &engine, Database::Kept).await
            })
            .await?;
            let address = install.address();
            return Ok(done(ctx.out.done(&tr!(
                "Kaeso \"{name}\" is on {target} and runs at {address}.",
                "Kaeso „{name}“ ist auf {target} und läuft unter {address}.",
                "Kaeso“{name}”为 {target} 版本，正在 {address} 运行。"
            ))));
        }
        if let Some(from) = versions.from().filter(|from| **from > target) {
            return Err(never_back(&name, from, &target));
        }
        let by_hand = versions
            .from()
            .is_none_or(|from| release.manifest.asks_for_steps_after(from));
        if by_hand && !agreed {
            steps_done(ctx, &target)?;
            agreed = true;
        }
        let held = updater::hold(ctx, &install, updater::Then::Starts).await?;
        // The updater may have installed a release while the question waited for its answer.
        let still = Versions::of(&install).await;
        if still.as_ref().is_ok_and(|still| *still == versions) {
            break (held, versions);
        }
        held.release().await;
        still?;
    };
    let job = held.job();
    let install = held
        .during(async {
            if let Some(newer) = forward::beyond(&install, job.as_ref(), &target).await? {
                return Err(gone_on(&name, &newer, &target));
            }
            switch(ctx, &install, &engine, &release, &versions, false).await
        })
        .await?;
    let address = install.address();
    let notes = release::notes(&target);
    let text = ctx.out.done(&tr!(
        "Kaeso \"{name}\" is on {target} now and runs at {address}.\nWhat changed: {notes}",
        "Kaeso „{name}“ ist jetzt auf {target} und läuft unter {address}.\nWas sich geändert hat: {notes}",
        "Kaeso“{name}”现已更新到 {target}，地址为 {address}。\n变更内容：{notes}"
    ));
    Ok(Reply {
        data: update_json(&install, versions.before(&target), &target, true),
        text,
    })
}

async fn switch(
    ctx: &Ctx,
    install: &Install,
    engine: &Engine,
    release: &release::Release,
    versions: &Versions,
    going_on: bool,
) -> Outcome<Install> {
    let name = &install.name;
    let target = &release.version;
    let notes = release::notes(target);
    let from = versions.before(target);
    let previous = install.dir.join(install::PREVIOUS_FILE);
    let earlier = files::read(&previous)?;
    if !versions.halfway()
        && let Some(current) = files::read(&install.dir.join(install::COMPOSE_FILE))?
    {
        files::replace(&previous, &current)?;
    }
    let written = TakeBack::unless_kept(|| {
        if let Err(failure) = restore(install, earlier.as_deref()) {
            ctx.out.note(
                None,
                &failure.message,
                failure.hint.as_deref(),
                &Value::Null,
            );
        }
    });
    write_compose(&install.dir, &release.compose)?;
    let settings = install.dir.join(install::ENV_FILE);
    if let Some(env) = files::read(&settings)?
        && let Some(env) = install::said_local(&String::from_utf8_lossy(&env))
    {
        files::replace(&settings, env.as_bytes())?;
    }
    let was = from.map_or_else(
        || tr!("its release", "ihrem Release", "原版本"),
        Version::to_string,
    );
    ctx.out.progress(&tr!(
        "Updating Kaeso \"{name}\" from {was} to {target}…",
        "Kaeso „{name}“ wird von {was} auf {target} aktualisiert …",
        "正在将 Kaeso“{name}”从 {was} 更新到 {target}…"
    ));
    ctx.out.event(&json!({ "event": "updating", "from": from.map(Version::to_string), "version": target.to_string() }));
    pull(ctx, install, engine).await?;
    ctx.steps.enter(&ctx.out, Step::Settings);
    let checked = docker::run(
        Some(&install.dir),
        [
            "compose",
            "run",
            "--rm",
            "--no-deps",
            "-T",
            "gateway",
            "config",
            "check",
        ],
    )
    .await?;
    if ctx.stop.is_asked() {
        return Err(stopped());
    }
    // 2 is a check the release doesn't know; Compose answers its own errors with 1, which
    // starting explains better.
    if !matches!(checked.code, Some(0 | 2)) && checked.all().contains("Error: configuration: ") {
        return Err(docker::with_what_docker_said(
            Failure::failed(if going_on || versions.running.as_ref().is_some_and(|r| r >= target) {
                tr!(
                    "Kaeso {target} refused this install's settings, so nothing of \"{name}\" was started or changed.",
                    "Kaeso {target} hat die Einstellungen dieser Installation abgelehnt; daher wurde an „{name}“ nichts gestartet oder geändert.",
                    "Kaeso {target} 拒绝了此安装的设置，因此未启动或更改“{name}”的任何部分。"
                )
            } else {
                tr!(
                    "Kaeso {target} refused this install's settings, so \"{name}\" stays on {was}.",
                    "Kaeso {target} hat die Einstellungen dieser Installation abgelehnt; „{name}“ bleibt daher auf {was}.",
                    "Kaeso {target} 拒绝了此安装的设置，因此“{name}”保持在 {was}。"
                )
            })
            .hint(tr!(
                "Correct them in the install's .env, then update again; {notes} says what changed.",
                "Korrigieren Sie sie in der .env der Installation und aktualisieren Sie erneut; {notes} nennt die Änderungen.",
                "请在该安装的 .env 中更正后再次更新；{notes} 说明了变更内容。"
            )),
            &checked.all(),
        ));
    }
    written.keep();
    ctx.steps.end(&ctx.out);
    start(ctx, install.clone(), engine, Database::Updated).await.map_err(|failure| {
            let hint = tr!(
                "The compose.yaml of {was} is in {}. Going back to it needs the database backup from before the update: https://docs.kaeso.app/self-hosting/upgrades#downgrade",
                "Die compose.yaml von {was} liegt in {}. Der Weg zurück braucht die Datenbanksicherung von vor dem Update: https://docs.kaeso.app/de/self-hosting/upgrades#downgrade",
                "{was} 的 compose.yaml 位于 {}。回退需要更新前的数据库备份：https://docs.kaeso.app/zh-CN/self-hosting/upgrades#降级",
                previous.display()
            );
            let hint = match &failure.hint {
                Some(first) => format!("{first}\n{hint}"),
                None => hint,
            };
            failure.hint(hint)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_link_is_found_in_what_the_instance_prints() {
        let printed = "Open this link to create the first user:\n\n  http://localhost:8080/setup#token=abc123\n\nIt works once.\n";
        assert_eq!(
            link_in(printed).as_deref(),
            Some("http://localhost:8080/setup#token=abc123")
        );
        assert_eq!(
            link_in("Kaeso is set up already; sign in at http://localhost:8080"),
            None
        );
    }

    #[test]
    fn passwords_are_48_hex_characters_and_never_the_same() {
        let (a, b) = (secret(), secret());
        assert_eq!(a.len(), 48);
        assert!(a.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}

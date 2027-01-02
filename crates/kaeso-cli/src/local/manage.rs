use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::time::Duration;

use clap::ArgMatches;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::instances::Instance;
use crate::output::{Cut, Reply};

use super::computer::{self, Access};
use super::docker::Stopped;
use super::install::{self, Install};
use super::progress::Database;
use super::steps::Step;
use super::{
    Names, chosen, chosen_by, docker, home, latest, many, named, of_instance, root, string, updater,
};

pub(super) const GATEWAY: &str = "gateway";
const PROJECT_LABEL: &str = "com.docker.compose.project";
const TAIL: u32 = 100;
// Longer than a Docker that works needs, and short enough to list the installs beside one that hangs.
const LISTED_WITHIN: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Service {
    pub(super) project: String,
    pub(super) name: String,
    pub(super) state: String,
    pub(super) health: Option<&'static str>,
    pub(super) exit_code: Option<i32>,
    pub(super) image: String,
    pub(super) id: String,
    pub(super) container: String,
    // What its image says it is: one the updater created names its image by digest alone.
    pub(super) version: String,
    // Runs to its end, as the init services do. Unknown until the Compose files were read.
    pub(super) once: bool,
    // Turned off in the Compose files, so what its container does says nothing about the install.
    pub(super) off: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Running,
    Starting,
    Degraded,
    Stopped,
    Unknown,
}

impl State {
    pub(super) fn name(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Starting => "starting",
            State::Degraded => "degraded",
            State::Stopped => "stopped",
            State::Unknown => "unknown",
        }
    }

    fn word(self) -> String {
        match self {
            State::Running => tr!("running", "läuft", "运行中"),
            State::Starting => tr!("starting", "startet", "启动中"),
            State::Degraded => tr!("not healthy", "gestört", "异常"),
            State::Stopped => tr!("stopped", "angehalten", "已停止"),
            State::Unknown => tr!("unknown", "unbekannt", "未知"),
        }
    }
}

impl Service {
    fn running(&self) -> bool {
        self.state == "running"
    }

    pub(super) fn is_up(&self) -> bool {
        self.finished() || (self.running() && self.health.is_none_or(|h| h == "healthy"))
    }

    fn finished(&self) -> bool {
        self.state == "exited" && self.exit_code == Some(0) && self.once
    }

    // Compose calls the container that takes over from another one `<its id>_<name>` until the
    // other is gone, and the updater keeps the one it replaced as `<name>-previous`. Both have
    // the service's labels, so Compose counts them as the service. This is the name such a
    // container stands in for.
    pub(super) fn stands_in_for(&self) -> Option<&str> {
        if let Some((id, name)) = self.container.split_once('_')
            && id.len() == 12
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && !name.is_empty()
        {
            return Some(name);
        }
        self.container
            .strip_suffix("-previous")
            .filter(|_| matches!(self.name.as_str(), GATEWAY | "console"))
    }

    // Not created yet, or not started: what comes up in the order of its dependencies.
    fn pending(&self) -> bool {
        matches!(self.state.as_str(), "missing" | "created")
    }

    // How far a container is from what its service should be, so the worst of several speaks for
    // the service.
    fn trouble(&self) -> u8 {
        if self.failing() {
            3
        } else if !(self.running() || self.finished()) {
            2
        } else {
            u8::from(self.health == Some("starting"))
        }
    }

    pub(super) fn failing(&self) -> bool {
        self.health == Some("unhealthy")
            || self.state == "restarting"
            || self.state == "dead"
            || (self.state == "exited" && self.exit_code != Some(0))
    }

    fn word(&self) -> String {
        match (self.state.as_str(), self.health) {
            ("running", Some("unhealthy")) => tr!("not healthy", "gestört", "异常"),
            ("running", Some("starting")) => tr!("starting", "startet", "启动中"),
            ("running", _) => tr!("running", "läuft", "运行中"),
            ("restarting", _) => tr!("keeps restarting", "startet immer wieder neu", "反复重启"),
            ("exited", _) if self.finished() => tr!("finished", "fertig", "已完成"),
            ("missing", _) => tr!("missing", "fehlt", "缺失"),
            ("exited", _) if self.exit_code == Some(0) => {
                tr!("stopped", "angehalten", "已停止")
            }
            ("exited" | "dead", _) => match self.exit_code {
                Some(code) => tr!(
                    "stopped with code {code}",
                    "mit Code {code} beendet",
                    "已停止，退出码 {code}"
                ),
                None => tr!("stopped", "angehalten", "已停止"),
            },
            ("created", _) => tr!("not started", "nicht gestartet", "未启动"),
            ("paused", _) => tr!("paused", "pausiert", "已暂停"),
            (other, _) => other.to_owned(),
        }
    }
}

fn exit_code(status: &str) -> Option<i32> {
    let (_, rest) = status.split_once("Exited (")?;
    rest.split_once(')')?.0.parse().ok()
}

fn health(status: &str) -> Option<&'static str> {
    if status.contains("(unhealthy)") {
        Some("unhealthy")
    } else if status.contains("(healthy)") {
        Some("healthy")
    } else if status.contains("(health: starting)") {
        Some("starting")
    } else {
        None
    }
}

fn parse(listing: &str) -> Vec<Service> {
    let mut services: Vec<Service> = listing
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let project = fields.next()?.to_owned();
            let name = fields.next()?.to_owned();
            let state = fields.next()?.to_owned();
            let status = fields.next()?;
            let image = fields.next().unwrap_or_default().to_owned();
            let id = fields.next().unwrap_or_default().to_owned();
            let container = fields.next().unwrap_or_default().to_owned();
            // A container `docker compose run` made isn't the service.
            let one_off = fields.next() == Some("True");
            let version = fields.next().unwrap_or_default().to_owned();
            (!name.is_empty() && !one_off).then(|| Service {
                project,
                name,
                state,
                health: health(status),
                exit_code: exit_code(status),
                image,
                id,
                container,
                version,
                once: true,
                off: false,
            })
        })
        .collect();
    services.sort_by(|a, b| (&a.project, &a.name).cmp(&(&b.project, &b.name)));
    services
}

pub(super) fn state(services: &[Service]) -> State {
    let on = || services.iter().filter(|s| !s.off);
    let starting = on().any(|s| s.health == Some("starting"));
    if !services.iter().any(Service::running) {
        State::Stopped
    } else if on().any(|s| s.trouble() > 1 && !(starting && s.pending())) {
        State::Degraded
    } else if starting {
        State::Starting
    } else {
        State::Running
    }
}

// Every Compose container on this machine, or one project's: one call answers for every install.
pub(super) async fn containers(project: Option<&str>) -> Outcome<Vec<Service>> {
    let filter = match project {
        Some(project) => format!("label={PROJECT_LABEL}={project}"),
        None => format!("label={PROJECT_LABEL}"),
    };
    let format = format!(
        "{{{{.Label \"{PROJECT_LABEL}\"}}}}\t{{{{.Label \"com.docker.compose.service\"}}}}\t{{{{.State}}}}\t{{{{.Status}}}}\t{{{{.Image}}}}\t{{{{.ID}}}}\t{{{{.Names}}}}\t{{{{.Label \"com.docker.compose.oneoff\"}}}}\t{{{{.Label \"org.opencontainers.image.version\"}}}}"
    );
    let ran = docker::run(
        None,
        ["ps", "--all", "--filter", &filter, "--format", &format],
    )
    .await?;
    if !ran.ok() {
        return Err(docker::with_what_docker_said(
            Failure::failed(tr!(
                "Docker didn't answer.",
                "Docker hat nicht geantwortet.",
                "Docker 没有响应。"
            )),
            &ran.err,
        ));
    }
    Ok(parse(&ran.out))
}

pub(super) async fn services(install: &Install) -> Outcome<Vec<Service>> {
    containers(Some(&install.project())).await
}

struct Expected {
    name: String,
    once: bool,
}

// The services the install's Compose files start, without the ones scaled to none.
fn expected(config: &str) -> Vec<Expected> {
    let config: Value = serde_json::from_str(config).unwrap_or(Value::Null);
    let services = config.get("services").and_then(Value::as_object);
    services
        .into_iter()
        .flatten()
        .filter(|(_, service)| {
            let none = |pointer: &str| service.pointer(pointer).and_then(Value::as_u64) == Some(0);
            !none("/deploy/replicas") && !none("/scale")
        })
        .map(|(name, service)| Expected {
            name: name.clone(),
            once: service
                .get("restart")
                .and_then(Value::as_str)
                .is_none_or(|restart| restart == "no" || restart.starts_with("on-failure")),
        })
        .collect()
}

// Each service once: the worst of its containers, or that it has none.
fn merged(containers: Vec<Service>, expected: &[Expected]) -> Vec<Service> {
    let mut services: BTreeMap<String, Service> = BTreeMap::new();
    for mut container in containers {
        match expected.iter().find(|e| e.name == container.name) {
            Some(known) => container.once = known.once,
            None => container.off = !expected.is_empty(),
        }
        let worse = services.get(&container.name).is_none_or(|kept| {
            let stands_in = |s: &Service| s.stands_in_for().is_some();
            // One that was left behind counts only while the service has no other.
            (stands_in(kept), container.trouble()) > (stands_in(&container), kept.trouble())
        });
        if worse {
            services.insert(container.name.clone(), container);
        }
    }
    // One that runs once may have been cleaned away since.
    for missing in expected.iter().filter(|e| !e.once) {
        services
            .entry(missing.name.clone())
            .or_insert_with(|| Service {
                project: String::new(),
                name: missing.name.clone(),
                state: "missing".to_owned(),
                health: None,
                exit_code: None,
                image: String::new(),
                id: String::new(),
                container: String::new(),
                version: String::new(),
                once: false,
                off: false,
            });
    }
    services.into_values().collect()
}

// A stopped install has no containers, or only stopped ones, and lacks nothing.
async fn as_services(install: &Install, containers: Vec<Service>) -> Vec<Service> {
    if !containers.iter().any(Service::running) {
        return merged(containers, &[]);
    }
    let config = docker::run(
        Some(&install.dir),
        ["compose", "config", "--format", "json"],
    )
    .await;
    let expected = config.map(|ran| expected(&ran.out)).unwrap_or_default();
    merged(containers, &expected)
}

// The containers left beside the one with their name.
pub(super) fn left_over(containers: &[Service]) -> Vec<&Service> {
    containers
        .iter()
        .filter(|s| {
            s.stands_in_for()
                .is_some_and(|name| containers.iter().any(|other| other.container == name))
        })
        .collect()
}

// Whether starting the install would help: a service that runs but isn't healthy stays as it is.
pub(super) async fn lacks_something(install: &Install) -> Outcome<bool> {
    let containers = services(install).await?;
    let left = !left_over(&containers).is_empty();
    let services = as_services(install, containers).await;
    Ok(left
        || services
            .iter()
            .any(|s| !s.off && !s.running() && !s.finished()))
}

pub(super) fn running_version(services: &[Service]) -> Option<String> {
    services
        .iter()
        .filter(|s| s.name == GATEWAY && s.running())
        .min_by_key(|s| s.stands_in_for().is_some())
        .and_then(release_of)
}

fn release_of(service: &Service) -> Option<String> {
    install::gateway_version(&service.image)
        .or_else(|| (!service.version.is_empty()).then(|| service.version.clone()))
}

pub(super) fn serves(services: &[Service]) -> bool {
    services
        .iter()
        .any(|s| s.name == GATEWAY && s.running() && s.health == Some("healthy"))
}

// The newest gateway that ran here, whether or not it still does.
pub(super) fn started_version(services: &[Service]) -> Option<String> {
    services
        .iter()
        .filter(|s| s.name == GATEWAY && s.state != "created")
        .filter_map(release_of)
        .filter_map(|v| kaeso_update::Version::parse(&v).ok())
        .max()
        .map(|v| v.to_string())
}

fn listed(ctx: &Ctx, install: &Install) -> Outcome<Option<(Instance, bool)>> {
    let list = ctx.store.load()?;
    Ok(list
        .instances
        .iter()
        .find(|i| {
            install
                .url()
                .is_some_and(|url| url.origin() == i.url.origin())
        })
        .map(|i| (i.clone(), list.current == Some(i.id))))
}

pub(super) fn install_json(
    install: &Install,
    state: State,
    instance: Option<&(Instance, bool)>,
) -> Value {
    json!({
        "name": install.name,
        "state": state.name(),
        "url": install.address(),
        "port": install.port(),
        "version": install.version(),
        "directory": install.dir.display().to_string(),
        "project": install.project(),
        "updater": install.updater(),
        "instance": instance.map(|(i, current)| json!({
            "id": i.id,
            "name": i.name,
            "current": current,
        })),
    })
}

fn services_json(services: &[Service]) -> Value {
    services
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "state": s.state,
                "health": s.health,
                "exit_code": s.exit_code,
            })
        })
        .collect()
}

pub(super) async fn down(ctx: &Ctx) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    ctx.steps.expect(&ctx.out, &Step::STOP);
    let _locked = install.lock().await?;
    docker::ready(ctx, Stopped::Says).await?;
    let name = &install.name;
    let held = updater::hold(ctx, &install, updater::Then::Ends).await?;
    ctx.out.progress(&tr!(
        "Stopping Kaeso \"{name}\"…",
        "Kaeso „{name}“ wird angehalten …",
        "正在停止 Kaeso“{name}”…"
    ));
    ctx.steps.enter(&ctx.out, Step::Stop);
    held.during(async {
        let ran = docker::run(Some(&install.dir), ["compose", "down"]).await?;
        if ran.ok() {
            return Ok(());
        }
        Err(docker::with_what_docker_said(
            Failure::failed(tr!(
                "Kaeso \"{name}\" couldn't be stopped.",
                "Kaeso „{name}“ ließ sich nicht anhalten.",
                "无法停止 Kaeso“{name}”。"
            )),
            &ran.err,
        ))
    })
    .await?;
    ctx.steps.end(&ctx.out);
    let text = ctx.out.done(&tr!(
        "Kaeso \"{name}\" is stopped. Its data is kept; start it again with `kaeso up {name}`.",
        "Kaeso „{name}“ ist angehalten. Die Daten bleiben erhalten; starten Sie es mit `kaeso up {name}` wieder.",
        "Kaeso“{name}”已停止。数据已保留；可用 `kaeso up {name}` 再次启动。"
    ));
    Ok(Reply {
        data: install_json(&install, State::Stopped, listed(ctx, &install)?.as_ref()),
        text,
    })
}

pub(super) async fn known_services(install: &Install) -> Outcome<Vec<String>> {
    let ran = docker::run(Some(&install.dir), ["compose", "config", "--services"]).await?;
    if !ran.ok() {
        return Err(docker::unreadable(&ran.err));
    }
    let mut names: Vec<String> = ran
        .out
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    names.sort();
    Ok(names)
}

pub(super) async fn services_checked(install: &Install, wanted: &[String]) -> Outcome<()> {
    if wanted.is_empty() {
        return Ok(());
    }
    let known = known_services(install).await?;
    let Some(unknown) = wanted.iter().find(|name| !known.contains(name)) else {
        return Ok(());
    };
    let known = known.join(&super::comma());
    Err(Failure::usage(tr!(
        "Kaeso has no service \"{unknown}\".",
        "Kaeso hat keinen Dienst „{unknown}“.",
        "Kaeso 没有名为“{unknown}”的服务。"
    ))
    .hint(tr!(
        "Its services are: {known}.",
        "Seine Dienste sind: {known}.",
        "可用的服务有：{known}。"
    )))
}

// `start` brings the updater back, once everything else runs again.
async fn restart_services(install: &Install, wanted: &[String]) -> Outcome<()> {
    let known = known_services(install).await?;
    let mut args = vec!["compose".to_owned(), "restart".to_owned()];
    if known.iter().any(|name| name == updater::UPDATER) {
        let named = if wanted.is_empty() { &known } else { wanted };
        args.extend(
            named
                .iter()
                .filter(|name| *name != updater::UPDATER)
                .cloned(),
        );
        if args.len() == 2 {
            return Ok(());
        }
    } else {
        args.extend(wanted.iter().cloned());
    }
    let ran = docker::run(Some(&install.dir), &args).await?;
    if ran.ok() {
        return Ok(());
    }
    let name = &install.name;
    Err(docker::with_what_docker_said(
        Failure::failed(tr!(
            "Kaeso \"{name}\" couldn't be restarted.",
            "Kaeso „{name}“ ließ sich nicht neu starten.",
            "无法重启 Kaeso“{name}”。"
        )),
        &ran.err,
    ))
}

pub(super) async fn restart(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    let wanted = many(matches, "services");
    ctx.steps.expect(&ctx.out, &Step::START);
    let _locked = install.lock().await?;
    let engine = docker::ready(ctx, Stopped::Starts).await?;
    home::checked(&install, &engine).await?;
    services_checked(&install, &wanted).await?;
    let name = &install.name.clone();
    let held = updater::hold(ctx, &install, updater::Then::Starts).await?;
    ctx.out.progress(&tr!(
        "Restarting Kaeso \"{name}\"…",
        "Kaeso „{name}“ wird neu gestartet …",
        "正在重启 Kaeso“{name}”…"
    ));
    let job = held.job();
    let install = held
        .during(async {
            if let Some(install) = super::up::go_on(ctx, &install, &engine, job.as_ref()).await? {
                return Ok(install);
            }
            ctx.steps.enter(&ctx.out, Step::Databases);
            super::up::clear_away(ctx, &install).await?;
            restart_services(&install, &wanted).await?;
            super::up::start(ctx, install.clone(), &engine, Database::Kept).await
        })
        .await?;
    let address = install.address();
    let text = ctx.out.done(&if wanted.is_empty() {
        tr!(
            "Kaeso \"{name}\" restarted and runs at {address}.",
            "Kaeso „{name}“ wurde neu gestartet und läuft unter {address}.",
            "Kaeso“{name}”已重启，地址为 {address}。"
        )
    } else {
        let services = wanted.join(&super::comma());
        tr!(
            "Restarted {services} of Kaeso \"{name}\".",
            "{services} von Kaeso „{name}“ neu gestartet.",
            "已重启 Kaeso“{name}”的 {services}。"
        )
    });
    let mut data = install_json(&install, State::Running, listed(ctx, &install)?.as_ref());
    if let Some(object) = data.as_object_mut() {
        object.insert("restarted".to_owned(), json!(wanted));
    }
    Ok(Reply { data, text })
}

fn headline(install: &Install, state: State) -> String {
    let name = &install.name;
    let address = install.address();
    match state {
        State::Running => tr!(
            "Kaeso \"{name}\" runs at {address}.",
            "Kaeso „{name}“ läuft unter {address}.",
            "Kaeso“{name}”正在运行，地址为 {address}。"
        ),
        State::Starting => tr!(
            "Kaeso \"{name}\" is starting at {address}.",
            "Kaeso „{name}“ startet unter {address}.",
            "Kaeso“{name}”正在启动，地址为 {address}。"
        ),
        State::Degraded => tr!(
            "Kaeso \"{name}\" at {address} isn't healthy; `kaeso logs` shows why.",
            "Kaeso „{name}“ unter {address} ist gestört; `kaeso logs` zeigt, warum.",
            "{address} 上的 Kaeso“{name}”状态异常；可用 `kaeso logs` 查看原因。"
        ),
        State::Stopped | State::Unknown => tr!(
            "Kaeso \"{name}\" is stopped; start it with `kaeso up {name}`.",
            "Kaeso „{name}“ ist angehalten; starten Sie es mit `kaeso up {name}`.",
            "Kaeso“{name}”已停止；可用 `kaeso up {name}` 启动。"
        ),
    }
}

pub(super) async fn status(ctx: &Ctx) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    docker::ready(ctx, Stopped::Says).await?;
    let containers = services(&install).await?;
    let mut left: Vec<String> = left_over(&containers)
        .iter()
        .map(|s| s.container.clone())
        .collect();
    let services = as_services(&install, containers).await;
    let state = state(&services);
    let instance = listed(ctx, &install)?;
    let out = &ctx.out;
    let mut facts = vec![(
        tr!("Version", "Version", "版本"),
        install
            .version()
            .unwrap_or_else(|| tr!("unknown", "unbekannt", "未知")),
    )];
    facts.push((
        tr!("Folder", "Ordner", "文件夹"),
        install.dir.display().to_string(),
    ));
    facts.push((
        tr!("Updates", "Updates", "更新"),
        if install.updater() {
            tr!(
                "by the updater, from the console",
                "durch den Updater, aus der Konsole",
                "由更新器执行，在控制台中操作"
            )
        } else {
            tr!(
                "with `kaeso update`",
                "mit `kaeso update`",
                "使用 `kaeso update`"
            )
        },
    ));
    let access = Access::of(&install)?;
    facts.push((
        tr!("Local servers", "Lokale Server", "本机服务器"),
        access.word(),
    ));
    facts.push((
        tr!("Instance", "Instanz", "实例"),
        match &instance {
            Some((i, true)) => {
                let name = &i.name;
                tr!(
                    "{name}, the current one",
                    "{name}, die aktuelle",
                    "{name}（当前实例）"
                )
            }
            Some((i, false)) => i.name.clone(),
            None => tr!(
                "not in your list; `kaeso up` adds it",
                "nicht in Ihrer Liste; `kaeso up` fügt sie hinzu",
                "不在列表中；`kaeso up` 会添加"
            ),
        },
    ));
    let rows: Vec<Vec<String>> = facts
        .into_iter()
        .map(|(label, fact)| vec![label, fact])
        .collect();
    let mut text = format!(
        "{}\n\n{}",
        out.bold(&headline(&install, state)),
        plain_table(out, &rows)
    );
    if !services.is_empty() {
        let rows: Vec<Vec<String>> = services
            .iter()
            .map(|s| vec![s.name.clone(), s.word()])
            .collect();
        text.push_str("\n\n");
        text.push_str(&out.table(
            &[
                tr!("SERVICE", "DIENST", "服务"),
                tr!("STATE", "ZUSTAND", "状态"),
            ],
            &rows,
            &[],
        ));
    }
    let name = &install.name;
    // Halfway through an update, services are away and containers stand aside for a moment.
    let installing = if left.is_empty() && state != State::Degraded {
        None
    } else {
        updater::installing(&install).await
    };
    if let Some(to) = &installing {
        left.clear();
        text.push_str("\n\n");
        text.push_str(&tr!(
            "The updater is installing Kaeso {to} right now.",
            "Der Updater installiert gerade Kaeso {to}.",
            "更新器正在安装 Kaeso {to}。"
        ));
    } else if !left.is_empty() {
        let left = left.join(&super::comma());
        text.push_str("\n\n");
        text.push_str(&tr!(
            "An update that broke off left containers behind: {left}. `kaeso up {name}` removes them.",
            "Ein abgebrochenes Update hat Container zurückgelassen: {left}. `kaeso up {name}` entfernt sie.",
            "一次中断的更新留下了容器：{left}。可用 `kaeso up {name}` 删除。"
        ));
    }
    let mut data = install_json(&install, state, instance.as_ref());
    if let Some(object) = data.as_object_mut() {
        object.insert("services".to_owned(), services_json(&services));
        object.insert("local_servers".to_owned(), json!(access.name()));
        object.insert("left_over".to_owned(), json!(left));
        object.insert("installing".to_owned(), json!(installing));
    }
    let reply = Reply { data, text };
    if state != State::Degraded {
        return Ok(reply);
    }
    // The state is the answer, so it goes out before the failure that sets the exit status.
    ctx.out.print(&reply);
    let ill: Vec<&str> = services
        .iter()
        .filter(|s| !s.off && s.trouble() > 1)
        .map(|s| s.name.as_str())
        .collect();
    let ill = ill.join(&super::comma());
    Err(Failure::new(
        Code::InstanceError,
        tr!(
            "Kaeso \"{name}\" isn't healthy: {ill}.",
            "Kaeso „{name}“ ist gestört: {ill}.",
            "Kaeso“{name}”状态异常：{ill}。"
        ),
    )
    .hint(tr!(
        "`kaeso logs -i {name}` shows why; `kaeso up {name}` starts what is missing.",
        "`kaeso logs -i {name}` zeigt, warum; `kaeso up {name}` startet, was fehlt.",
        "`kaeso logs -i {name}` 可查看原因；`kaeso up {name}` 可启动缺少的服务。"
    )))
}

// The table without its header line.
pub(super) fn plain_table(out: &crate::output::Out, rows: &[Vec<String>]) -> String {
    let table = out.table(&[String::new(), String::new()], rows, &[]);
    table.lines().skip(1).collect::<Vec<_>>().join("\n")
}

pub(super) async fn list(ctx: &Ctx) -> Outcome<Reply> {
    let installs = install::all(&root(ctx))?;
    // Without Docker the installs are still listed; only whether they run is unknown.
    let (containers, newest) = if installs.is_empty() {
        (Some(Vec::new()), None)
    } else {
        let folder = root(ctx);
        let newest = async {
            if ctx.out.json {
                latest::release(&folder).await
            } else {
                None
            }
        };
        let (containers, newest) = tokio::join!(
            tokio::time::timeout(LISTED_WITHIN, containers(None)),
            newest
        );
        (containers.ok().and_then(Result::ok), newest)
    };
    let list = ctx.store.load()?;
    let mut rows = Vec::new();
    let mut data = Vec::new();
    for install in &installs {
        let state = match &containers {
            Some(all) => {
                let project = install.project();
                let own: Vec<Service> = all
                    .iter()
                    .filter(|s| s.project == project)
                    .cloned()
                    .collect();
                state(&as_services(install, own).await)
            }
            None => State::Unknown,
        };
        let instance = of_listed(&list, install);
        let current = instance.as_ref().is_some_and(|(_, current)| *current);
        rows.push(vec![
            if current { "*" } else { "" }.to_owned(),
            install.name.clone(),
            state.word(),
            install.address(),
            install.version().unwrap_or_default(),
        ]);
        let mut item = install_json(install, state, instance.as_ref());
        if let Some(object) = item.as_object_mut() {
            let update = latest::newer(newest.as_ref(), install.version().as_deref());
            object.insert("update".to_owned(), json!(update));
            let servers = computer::set(install).map(Access::name);
            object.insert("local_servers".to_owned(), json!(servers));
        }
        data.push(item);
    }
    let text = if installs.is_empty() {
        tr!(
            "No Kaeso is installed on this machine yet. Install and start one with `kaeso up`.",
            "Auf diesem Rechner ist noch kein Kaeso installiert. Installieren und starten Sie eines mit `kaeso up`.",
            "本机尚未安装 Kaeso。请用 `kaeso up` 安装并启动。"
        )
    } else {
        let mut text = ctx.out.table(
            &[
                String::new(),
                tr!("NAME", "NAME", "名称"),
                tr!("STATE", "ZUSTAND", "状态"),
                tr!("ADDRESS", "ADRESSE", "地址"),
                tr!("VERSION", "VERSION", "版本"),
            ],
            &rows,
            &Cut::name_at(1, 4),
        );
        if containers.is_none() {
            text.push_str("\n\n");
            text.push_str(&tr!(
                "Docker didn't answer, so whether they run is unknown.",
                "Docker hat nicht geantwortet; ob sie laufen, ist daher unbekannt.",
                "Docker 没有响应，因此无法得知它们是否在运行。"
            ));
        }
        text
    };
    Ok(Reply {
        data: json!({ "installs": data }),
        text,
    })
}

fn of_listed(list: &crate::instances::List, install: &Install) -> Option<(Instance, bool)> {
    let installs = std::slice::from_ref(install);
    list.instances
        .iter()
        .find(|i| of_instance(installs, i).is_some())
        .map(|i| (i.clone(), list.current == Some(i.id)))
}

fn stopped(install: &Install) -> Failure {
    let name = &install.name;
    Failure::failed(tr!(
        "Kaeso \"{name}\" isn't running.",
        "Kaeso „{name}“ läuft nicht.",
        "Kaeso“{name}”未在运行。"
    ))
    .hint(tr!(
        "Start it with `kaeso up {name}`.",
        "Starten Sie es mit `kaeso up {name}`.",
        "请用 `kaeso up {name}` 启动。"
    ))
}

// `gateway-1  | text` is how Compose prefixes a line.
fn log_line(line: &str) -> Value {
    match line.split_once(" | ") {
        Some((container, text)) => {
            let container = container.trim();
            let service = container
                .rsplit_once('-')
                .filter(|(_, number)| number.bytes().all(|b| b.is_ascii_digit()))
                .map_or(container, |(service, _)| service);
            json!({ "service": service, "line": text })
        }
        None => json!({ "service": null, "line": line }),
    }
}

// How Docker ends when Ctrl+C stops it: killed by the signal, 130 from its own handler, or
// Windows' STATUS_CONTROL_C_EXIT.
fn interrupted(code: Option<i32>) -> bool {
    matches!(code, None | Some(130 | -1_073_741_510))
}

pub(super) async fn logs(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    let wanted = many(matches, "services");
    docker::ready(ctx, Stopped::Says).await?;
    services_checked(&install, &wanted).await?;
    // Docker keeps a log only as long as its container, and Compose prints nothing without one.
    let name = &install.name;
    let containers = services(&install).await?;
    if containers.is_empty() {
        return Err(stopped(&install).hint(tr!(
            "Its logs went with its containers; start it with `kaeso up {name}`.",
            "Die Protokolle sind mit den Containern verschwunden; starten Sie es mit `kaeso up {name}`.",
            "日志已随容器一起删除；请用 `kaeso up {name}` 启动。"
        )));
    }
    if let Some(service) = wanted
        .iter()
        .find(|wanted| !containers.iter().any(|s| s.name == **wanted))
    {
        return Err(Failure::failed(tr!(
            "The service {service} of Kaeso \"{name}\" has no container, so it has no log.",
            "Der Dienst {service} von Kaeso „{name}“ hat keinen Container und daher kein Protokoll.",
            "Kaeso“{name}”的服务 {service} 没有容器，因此没有日志。"
        ))
        .hint(tr!(
            "Start what is missing with `kaeso up {name}`.",
            "Starten Sie, was fehlt, mit `kaeso up {name}`.",
            "请用 `kaeso up {name}` 启动缺少的服务。"
        )));
    }
    let tail = matches.get_one::<u32>("tail").copied().unwrap_or(TAIL);
    let mut args = vec![
        "compose".to_owned(),
        "logs".to_owned(),
        "--tail".to_owned(),
        tail.to_string(),
    ];
    if matches.get_flag("follow") {
        args.push("--follow".to_owned());
    }
    if matches.get_flag("timestamps") {
        args.push("--timestamps".to_owned());
    }
    if let Some(since) = string(matches, "since") {
        args.push("--since".to_owned());
        args.push(since.clone());
    }
    let follow = matches.get_flag("follow");
    let failed = |code: Option<i32>| {
        (code != Some(0) && !(follow && interrupted(code))).then(|| {
            Failure::failed(tr!(
                "Docker couldn't show the logs.",
                "Docker konnte die Protokolle nicht anzeigen.",
                "Docker 无法显示日志。"
            ))
        })
    };
    if !ctx.out.json {
        args.extend(wanted);
        let mut shown = docker::shown(&install.dir, &args, ctx.out.interactive)?;
        return match shown.until_read(&Cell::new(false)).await? {
            Some(status) => failed(status.code()).map_or_else(|| Ok(Reply::nothing()), Err),
            None => Ok(Reply::nothing()),
        };
    }
    args.push("--no-color".to_owned());
    args.extend(wanted);
    let mut shown = docker::piped(&install.dir, &args)?;
    let lines = shown.stdout();
    let unread = Cell::new(false);
    let written = async {
        let Some(stdout) = lines else {
            return;
        };
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if writeln!(std::io::stdout(), "{}", log_line(&line)).is_err() {
                unread.set(true);
                return;
            }
        }
    };
    let mut written = std::pin::pin!(written);
    let mut whole = false;
    let ended = {
        let mut ended = std::pin::pin!(shown.until_read(&unread));
        loop {
            tokio::select! {
                ended = &mut ended => break ended?,
                () = &mut written, if !whole => whole = true,
            }
        }
    };
    if ended.is_some() && !whole {
        written.await;
    }
    match ended.and_then(|status| failed(status.code())) {
        Some(failure) => Err(failure),
        None => Ok(Reply::nothing()),
    }
}

// Releases before the server command was renamed call it `kaeso`.
pub(super) async fn binary(install: &Install) -> Outcome<&'static str> {
    let ran = docker::run(
        Some(&install.dir),
        [
            "compose",
            "exec",
            "-T",
            GATEWAY,
            "kaeso-instance",
            "--version",
        ],
    )
    .await?;
    if ran.ok() {
        return Ok("kaeso-instance");
    }
    if matches!(ran.code, Some(126 | 127)) || ran.all().contains("executable file not found") {
        return Ok("kaeso");
    }
    Err(stopped(install))
}

pub(super) async fn admin(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    let mut command = many(matches, "command");
    if command.is_empty() || command.first().is_some_and(|first| first == "help") {
        command = command.into_iter().skip(1).collect();
        command.push("--help".to_owned());
    }
    docker::ready(ctx, Stopped::Says).await?;
    let binary = binary(&install).await?;
    let mut args = vec!["compose".to_owned(), "exec".to_owned()];
    if !ctx.out.interactive {
        args.push("-T".to_owned());
    }
    args.push(GATEWAY.to_owned());
    args.push(binary.to_owned());
    args.extend(command);
    if ctx.out.json {
        let ran = docker::run(Some(&install.dir), &args).await?;
        let data = json!({
            "exit_code": ran.code,
            "stdout": ran.out,
            "stderr": ran.err,
        });
        if ran.ok() {
            return Ok(Reply {
                data,
                text: String::new(),
            });
        }
        return Err(refused(ran.code).hint(docker::said(&ran.all())));
    }
    match docker::pass(Some(&install.dir), &args, ctx.out.interactive).await? {
        Some(0) => Ok(Reply::nothing()),
        code => Err(refused(code)),
    }
}

fn refused(code: Option<i32>) -> Failure {
    match code {
        Some(code) => Failure::failed(tr!(
            "The command ended with exit code {code}.",
            "Der Befehl endete mit dem Exit-Code {code}.",
            "命令已结束，退出码为 {code}。"
        )),
        None => Failure::failed(tr!(
            "The command was stopped.",
            "Der Befehl wurde abgebrochen.",
            "命令已被中止。"
        )),
    }
}

fn typed(question: &str) -> Outcome<String> {
    let mut stderr = std::io::stderr();
    let _ = write!(stderr, "{question} ");
    let _ = stderr.flush();
    let mut answer = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e| Failure::failed(e.to_string()))?;
    Ok(answer.trim().to_owned())
}

fn kept() -> Failure {
    Failure::new(
        Code::Cancelled,
        tr!(
            "Nothing was deleted.",
            "Nichts wurde gelöscht.",
            "未删除任何内容。"
        ),
    )
}

pub(super) async fn remove(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let by = if matches.get_flag("yes") {
        Names::Own
    } else {
        Names::of(ctx)
    };
    let install = match string(matches, "name") {
        Some(name) => named(ctx, &install::all(&root(ctx))?, name, by)?,
        None => chosen_by(ctx, by)?,
    };
    ctx.steps.expect(&ctx.out, &Step::DELETE);
    let name = install.name.clone();
    let dir = install.dir.display().to_string();
    if !matches.get_flag("yes") {
        if !ctx.out.interactive {
            return Err(kept().hint(tr!(
                "Deleting \"{name}\" deletes its users, keys, settings and request logs for good; pass --yes to do it without a question.",
                "Das Löschen von „{name}“ löscht dessen Benutzer, Schlüssel, Einstellungen und Anfrageprotokolle endgültig; übergeben Sie --yes, um es ohne Rückfrage zu tun.",
                "删除“{name}”将永久删除其用户、密钥、设置和请求日志；传入 --yes 可不经询问直接删除。"
            )));
        }
        ctx.out.progress(&tr!(
            "This deletes Kaeso \"{name}\" in {dir} with all of its data: users, keys, settings and request logs.\nNothing of it can be brought back.",
            "Das löscht Kaeso „{name}“ in {dir} mit allen Daten: Benutzern, Schlüsseln, Einstellungen und Anfrageprotokollen.\nNichts davon lässt sich zurückholen.",
            "这将删除 {dir} 中的 Kaeso“{name}”及其全部数据：用户、密钥、设置和请求日志。\n删除后无法恢复。"
        ));
        let answer = typed(&tr!(
            "Type the install's name, {name}, to delete it:",
            "Geben Sie den Namen der Installation ein, {name}, um sie zu löschen:",
            "请输入安装的名称 {name} 以确认删除："
        ))?;
        if answer != name {
            return Err(kept().hint(tr!(
                "The name wasn't typed, so \"{name}\" stays as it is.",
                "Der Name wurde nicht eingegeben; „{name}“ bleibt, wie es ist.",
                "未输入名称，“{name}”保持不变。"
            )));
        }
    }
    let _locked = install.lock().await?;
    docker::ready(ctx, Stopped::Says).await?;
    let held = updater::hold(ctx, &install, updater::Then::Ends).await?;
    ctx.out.progress(&tr!(
        "Deleting Kaeso \"{name}\"…",
        "Kaeso „{name}“ wird gelöscht …",
        "正在删除 Kaeso“{name}”…"
    ));
    ctx.steps.enter(&ctx.out, Step::Delete);
    held.during(async {
        let ran = docker::run(
            Some(&install.dir),
            [
                "compose",
                "--profile",
                "*",
                "down",
                "--volumes",
                "--remove-orphans",
            ],
        )
        .await?;
        if ran.ok() {
            return Ok(());
        }
        Err(docker::with_what_docker_said(
            Failure::failed(tr!(
                "Docker couldn't delete Kaeso \"{name}\", so its folder stays.",
                "Docker konnte Kaeso „{name}“ nicht löschen; der Ordner bleibt daher.",
                "Docker 无法删除 Kaeso“{name}”，因此其文件夹已保留。"
            )),
            &ran.err,
        ))
    })
    .await?;
    let instance = listed(ctx, &install)?;
    let data = json!({ "removed": install_json(&install, State::Stopped, instance.as_ref()) });
    drop(_locked);
    std::fs::remove_dir_all(&install.dir).map_err(|e| Failure::file(&install.dir, &e))?;
    if let Some((instance, _)) = &instance {
        ctx.vault.remove(instance.id)?;
        ctx.store.change(|list| {
            list.instances.retain(|i| i.id != instance.id);
            if list.current == Some(instance.id) {
                list.current = None;
            }
            Ok(())
        })?;
    }
    ctx.steps.end(&ctx.out);
    let mut text = ctx.out.done(&tr!(
        "Deleted Kaeso \"{name}\" and its data.",
        "Kaeso „{name}“ und seine Daten gelöscht.",
        "已删除 Kaeso“{name}”及其数据。"
    ));
    let list = ctx.store.load()?;
    if instance.is_some() && list.current.is_none() && !list.instances.is_empty() {
        text.push('\n');
        text.push_str(&tr!(
            "No instance is the current one now; choose one with `kaeso instance use <instance>`.",
            "Jetzt ist keine Instanz die aktuelle; wählen Sie eine mit `kaeso instance use <Instanz>`.",
            "现在没有当前实例；请用 `kaeso instance use <实例>` 选择一个。"
        ));
    }
    Ok(Reply { data, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "kaeso-work\tgateway\trunning\tUp 2 minutes (healthy)\tghcr.io/logicplanes/kaeso-gateway:1.2.3@sha256:abc\nkaeso-work\tcaddy-init\texited\tExited (0) 2 minutes ago\tghcr.io/logicplanes/kaeso-console:1.2.3\nkaeso-work\tcaddy\trunning\tUp 2 minutes (health: starting)\tghcr.io/logicplanes/kaeso-console:1.2.3\nkaeso-other\tpostgres\texited\tExited (137) 1 minute ago\tpostgres:18\n\t\t\t\t\n";

    fn of(project: &str) -> Vec<Service> {
        parse(LISTING)
            .into_iter()
            .filter(|s| s.project == project)
            .collect()
    }

    #[test]
    fn docker_s_listing_becomes_services_with_health_and_exit_codes() {
        let work = of("kaeso-work");
        let read: Vec<_> = work
            .iter()
            .map(|s| (s.name.as_str(), s.state.as_str(), s.health, s.exit_code))
            .collect();
        assert_eq!(
            read,
            [
                ("caddy", "running", Some("starting"), None),
                ("caddy-init", "exited", None, Some(0)),
                ("gateway", "running", Some("healthy"), None),
            ]
        );
        assert_eq!(running_version(&work).as_deref(), Some("1.2.3"));
        assert_eq!(running_version(&of("kaeso-other")), None);
    }

    #[test]
    fn an_install_s_state_follows_its_services() {
        let mut work = of("kaeso-work");
        assert_eq!(state(&work), State::Starting);
        for service in &mut work {
            if service.health.is_some() {
                service.health = Some("healthy");
            }
        }
        assert_eq!(state(&work), State::Running);
        if let Some(first) = work.first_mut() {
            first.health = Some("unhealthy");
        }
        assert_eq!(state(&work), State::Degraded);
        assert_eq!(state(&of("kaeso-other")), State::Stopped);
        assert_eq!(state(&[]), State::Stopped);
    }

    #[test]
    fn a_container_an_update_left_behind_does_not_speak_for_its_service() {
        let half = "k\tconsole\tcreated\tCreated\timg\tc1\t499506a0bbcd_k-console-1\t\nk\tconsole\trunning\tUp 1 minute (healthy)\timg\tc2\tk-console-1\tFalse\nk\tconsole\texited\tExited (0) 1 minute ago\timg\tc3\tk-console-1-previous\t\nk\tgateway\trunning\tUp 1 minute (healthy)\timg\tg1\tk-gateway-1\t\nk\tgateway\trunning\tUp 1 minute (unhealthy)\timg\tg2\tk-gateway-2\t\nk\tgateway\texited\tExited (1) 1 minute ago\timg\tg3\tk-gateway-run-5f0c\tTrue\nk\tcaddy\tcreated\tCreated\timg\ty1\t0a1b2c3d4e5f_k-caddy-1\t\nk\tbackup\trunning\tUp 1 minute\timg\tb1\tnightly-previous\t\n";
        let containers = parse(half);
        let stand_in: Vec<_> = containers
            .iter()
            .filter_map(|s| Some((s.id.as_str(), s.stands_in_for()?)))
            .collect();
        assert_eq!(
            stand_in,
            [
                ("y1", "k-caddy-1"),
                ("c1", "k-console-1"),
                ("c3", "k-console-1")
            ]
        );
        let left: Vec<&str> = left_over(&containers)
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(left, ["c1", "c3"], "caddy has no other container");
        let services = merged(containers, &[]);
        let spoken: Vec<_> = services
            .iter()
            .map(|s| (s.name.as_str(), s.id.as_str()))
            .collect();
        assert_eq!(
            spoken,
            [
                ("backup", "b1"),
                ("caddy", "y1"),
                ("console", "c2"),
                ("gateway", "g2")
            ]
        );
    }

    #[test]
    fn a_service_without_a_container_and_one_that_ended_are_not_healthy() {
        let config = json!({ "services": {
            "caddy-init": { "restart": "no" },
            "caddy": { "restart": "unless-stopped" },
            "clickhouse": { "restart": "unless-stopped", "deploy": { "replicas": 0 } },
            "gateway": { "restart": "unless-stopped", "deploy": { "replicas": 1 } },
        }});
        let expected = expected(&config.to_string());
        let up = "k\tcaddy-init\texited\tExited (0) 1 minute ago\t\nk\tcaddy\trunning\tUp 1 minute (healthy)\t\n";
        let words = |listing: &str| -> Vec<String> {
            merged(parse(listing), &expected)
                .iter()
                .map(|s| format!("{} {}", s.name, s.word()))
                .collect()
        };
        assert_eq!(
            words(up),
            ["caddy running", "caddy-init finished", "gateway missing"]
        );
        assert_eq!(state(&merged(parse(up), &expected)), State::Degraded);
        let whole = format!("{up}k\tgateway\trunning\tUp 1 minute (healthy)\t\n");
        assert_eq!(state(&merged(parse(&whole), &expected)), State::Running);
        let ended = format!("{up}k\tgateway\texited\tExited (0) 1 minute ago\t\n");
        assert_eq!(
            words(&ended).last().map(String::as_str),
            Some("gateway stopped")
        );
        assert_eq!(state(&merged(parse(&ended), &expected)), State::Degraded);
    }

    #[test]
    fn a_healthy_install_and_one_that_starts_are_not_called_unhealthy() {
        let config = json!({ "services": {
            "caddy-init": { "restart": "no" },
            "nightly": { "restart": "on-failure:3" },
            "caddy": { "restart": "unless-stopped" },
            "gateway": { "restart": "unless-stopped" },
        }});
        let expected = expected(&config.to_string());
        let state_of = |listing: &str| state(&merged(parse(listing), &expected));
        let healthy = "k\tcaddy\trunning\tUp 1 minute (healthy)\t\nk\tgateway\trunning\tUp 1 minute (healthy)\t\n";
        assert_eq!(state_of(healthy), State::Running, "caddy-init was pruned");
        let job = format!("{healthy}k\tnightly\texited\tExited (0) 1 minute ago\t\n");
        assert_eq!(state_of(&job), State::Running);
        let off = format!("{healthy}k\tclickhouse\texited\tExited (137) 1 minute ago\t\n");
        assert_eq!(state_of(&off), State::Running, "a profile turned it off");
        let comes_up =
            "k\tgateway\trunning\tUp 1 second (health: starting)\t\nk\tcaddy\tcreated\tCreated\t\n";
        assert_eq!(state_of(comes_up), State::Starting);
        let stuck = "k\tgateway\trunning\tUp 1 minute (healthy)\t\nk\tcaddy\tcreated\tCreated\t\n";
        assert_eq!(state_of(stuck), State::Degraded);
        let failed =
            "k\tgateway\trunning\tUp 1 minute (unhealthy)\t\nk\tcaddy\tcreated\tCreated\t\n";
        assert_eq!(state_of(failed), State::Degraded);
    }

    #[test]
    fn every_service_state_has_words() {
        let words: Vec<String> = parse(LISTING).iter().map(Service::word).collect();
        assert_eq!(
            words,
            ["stopped with code 137", "starting", "finished", "running"]
        );
        let restarting = Service {
            project: String::new(),
            name: "gateway".into(),
            state: "restarting".into(),
            health: None,
            exit_code: None,
            image: String::new(),
            id: String::new(),
            container: String::new(),
            version: String::new(),
            once: false,
            off: false,
        };
        assert_eq!(restarting.word(), "keeps restarting");
        assert!(restarting.failing());
    }

    #[test]
    fn a_log_line_names_its_service() {
        assert_eq!(
            log_line("gateway-1  | {\"level\":\"INFO\"}"),
            json!({ "service": "gateway", "line": "{\"level\":\"INFO\"}" })
        );
        assert_eq!(
            log_line("docker-proxy-1  | ready | really"),
            json!({ "service": "docker-proxy", "line": "ready | really" })
        );
        assert_eq!(
            log_line("plain"),
            json!({ "service": null, "line": "plain" })
        );
    }
}

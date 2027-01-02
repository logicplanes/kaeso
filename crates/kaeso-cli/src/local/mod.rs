mod check;
mod computer;
mod docker;
mod engine;
mod forward;
mod home;
mod install;
mod latest;
mod manage;
mod progress;
mod pull;
mod release;
mod steps;
mod up;
mod updater;

use std::path::PathBuf;

use clap::{Arg, ArgMatches, Command};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::cli::{EVENTS, command, events, flag, group, options, positional};
use crate::commands::Ctx;
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::instances::{INSTANCE_VAR, Instance, Named};
use crate::output::Reply;
use crate::{address, instances};

use install::Install;

pub use docker::{cancel as cancel_docker, quiet as docker_is_quiet};
pub use steps::Steps;

const COMMANDS: [&str; 8] = [
    "up", "down", "restart", "status", "logs", "update", "admin", "local",
];

fn value(name: &'static str, value: String, help: String) -> Arg {
    Arg::new(name)
        .long(name)
        .value_name(value)
        .help(help)
        .help_heading(options())
}

fn version_value() -> String {
    tr!("VERSION", "VERSION", "版本")
}

fn services(help: String) -> Arg {
    positional("services", tr!("SERVICE", "DIENST", "服务"), help).num_args(0..)
}

fn yes(help: String) -> Arg {
    flag("yes", help).short('y')
}

pub fn commands() -> Vec<Command> {
    let up = command(
        "up",
        tr!(
            "Start a Kaeso on this machine with Docker; the first time, install it",
            "Ein Kaeso auf diesem Rechner mit Docker starten; beim ersten Mal installieren",
            "用 Docker 在本机启动 Kaeso；首次运行时会先安装"
        ),
    )
    .arg(positional(
        "name",
        tr!("NAME", "NAME", "名称"),
        tr!(
            "What to call the install, to run several side by side; by default `local`",
            "Wie die Installation heißen soll, um mehrere nebeneinander zu betreiben; ohne Angabe `local`",
            "安装的名称，用于并行运行多个安装；默认为 `local`"
        ),
    ))
    .arg(
        value(
            "port",
            tr!("PORT", "PORT", "端口"),
            tr!(
                "The port a new install answers on; by default the first free one from 8080",
                "Der Port, auf dem eine neue Installation antwortet; ohne Angabe der erste freie ab 8080",
                "新安装使用的端口；默认为 8080 起的第一个空闲端口"
            ),
        )
        .value_parser(clap::value_parser!(u16).range(1..)),
    )
    .arg(value(
        "version",
        version_value(),
        tr!(
            "The release a new install starts with; by default the newest stable one",
            "Das Release, mit dem eine neue Installation beginnt; ohne Angabe das neueste stabile",
            "新安装使用的版本；默认为最新稳定版"
        ),
    ))
    .arg(flag(
        "no-open",
        tr!(
            "Print the setup link without opening it in the browser",
            "Den Einrichtungslink ausgeben, ohne ihn im Browser zu öffnen",
            "只输出设置链接，不在浏览器中打开"
        ),
    ))
    .arg(flag(
        "no-use",
        tr!(
            "Keep the current instance as it is",
            "Die aktuelle Instanz beibehalten",
            "保持当前实例不变"
        ),
    ))
    .arg(flag(
        "no-updater",
        tr!(
            "Leave the updater out of a new install, so it updates only with `kaeso update`",
            "Den Updater bei einer neuen Installation weglassen; sie aktualisiert sich dann nur mit `kaeso update`",
            "新安装不启用更新器，仅通过 `kaeso update` 更新"
        ),
    ))
    .arg(flag(
        "local-servers",
        tr!(
            "Let a new install reach servers on this computer, such as LM Studio or Ollama; without it, kaeso asks at a terminal and otherwise leaves it off",
            "Einer neuen Installation die Server auf diesem Computer erlauben, etwa LM Studio oder Ollama; ohne die Option fragt kaeso am Terminal und lässt es sonst aus",
            "允许新安装访问这台电脑上的服务器，例如 LM Studio 或 Ollama；不带此选项时，kaeso 在终端中询问，否则保持关闭"
        ),
    ));
    let down = command(
        "down",
        tr!(
            "Stop a local install and keep its data",
            "Eine lokale Installation anhalten und ihre Daten behalten",
            "停止本地安装并保留其数据"
        ),
    );
    let restart = command(
        "restart",
        tr!(
            "Restart a local install, or only some of its services",
            "Eine lokale Installation neu starten oder nur einzelne ihrer Dienste",
            "重启本地安装，或仅重启其中某些服务"
        ),
    )
    .arg(services(tr!(
        "The services to restart, such as gateway; by default all",
        "Die neu zu startenden Dienste, etwa gateway; ohne Angabe alle",
        "要重启的服务，例如 gateway；默认全部"
    )));
    let status = command(
        "status",
        tr!(
            "Show whether a local install runs, and each of its services",
            "Anzeigen, ob eine lokale Installation läuft, samt jedem ihrer Dienste",
            "显示本地安装是否在运行及其各项服务的状态"
        ),
    );
    let logs = command(
        "logs",
        tr!(
            "Show what a local install's services logged",
            "Anzeigen, was die Dienste einer lokalen Installation protokolliert haben",
            "显示本地安装各服务的日志"
        ),
    )
    .arg(services(tr!(
        "The services to show, such as gateway or postgres; by default all",
        "Die anzuzeigenden Dienste, etwa gateway oder postgres; ohne Angabe alle",
        "要显示的服务，例如 gateway 或 postgres；默认全部"
    )))
    .arg(
        flag(
            "follow",
            tr!(
                "Keep showing new lines until you press Ctrl+C",
                "Neue Zeilen fortlaufend anzeigen, bis Sie Strg+C drücken",
                "持续显示新日志，直到按下 Ctrl+C"
            ),
        )
        .short('f'),
    )
    .arg(
        value(
            "tail",
            tr!("COUNT", "ANZAHL", "数量"),
            tr!(
                "Start with this many of each service's last lines; by default 100",
                "Mit so vielen der letzten Zeilen jedes Dienstes beginnen; ohne Angabe 100",
                "每个服务从最后这么多行开始显示；默认 100"
            ),
        )
        .value_parser(clap::value_parser!(u32)),
    )
    .arg(value(
        "since",
        tr!("TIME", "ZEIT", "时间"),
        tr!(
            "Only lines since then: a duration such as 10m or 2h, or a timestamp",
            "Nur Zeilen seitdem: eine Dauer wie 10m oder 2h oder ein Zeitstempel",
            "仅显示此后的日志：时长（如 10m、2h）或时间戳"
        ),
    ))
    .arg(
        flag(
            "timestamps",
            tr!(
                "Put the time in front of every line",
                "Jeder Zeile die Uhrzeit voranstellen",
                "在每行前显示时间"
            ),
        )
        .short('t'),
    );
    let update = command(
        "update",
        tr!(
            "Update a local install to the newest stable release, or to the one you name",
            "Eine lokale Installation auf das neueste stabile Release aktualisieren oder auf das genannte",
            "将本地安装更新到最新稳定版或指定版本"
        ),
    )
    .arg(value(
        "version",
        version_value(),
        tr!(
            "The release to update to; by default the newest stable one",
            "Das Release, auf das aktualisiert wird; ohne Angabe das neueste stabile",
            "要更新到的版本；默认为最新稳定版"
        ),
    ))
    .arg(yes(tr!(
        "Don't ask before a release whose notes list steps by hand",
        "Vor einem Release, dessen Hinweise Handarbeit nennen, nicht nachfragen",
        "遇到需要手动步骤的版本时不询问"
    )));
    let admin = command(
        "admin",
        tr!(
            "Run an operator command of a local install, such as setup-link or user reset-2fa",
            "Einen Betreiberbefehl einer lokalen Installation ausführen, etwa setup-link oder user reset-2fa",
            "运行本地安装的运维命令，例如 setup-link 或 user reset-2fa"
        ),
    )
    .arg(
        positional(
            "command",
            tr!("COMMAND", "BEFEHL", "命令"),
            tr!(
                "The command and its arguments, as `kaeso-instance` takes them; `kaeso admin help` lists them. Options of kaeso itself, such as --instance and --json, go before `admin`",
                "Der Befehl mit seinen Argumenten, wie `kaeso-instance` sie annimmt; `kaeso admin help` listet sie auf. Optionen von kaeso selbst, etwa --instance und --json, stehen vor `admin`",
                "命令及其参数，与 `kaeso-instance` 的用法相同；`kaeso admin help` 可列出全部命令。kaeso 自身的选项（如 --instance 和 --json）须写在 `admin` 之前"
            ),
        )
        .num_args(0..)
        .trailing_var_arg(true)
        .allow_hyphen_values(true),
    );
    let list = command(
        "list",
        tr!(
            "List the installs on this machine",
            "Die Installationen auf diesem Rechner auflisten",
            "列出本机上的安装"
        ),
    )
    .visible_alias("ls");
    let check = command(
        "check",
        tr!(
            "Check whether Kaeso can run in the Docker on this machine",
            "Prüfen, ob Kaeso im Docker dieses Rechners laufen kann",
            "检查 Kaeso 能否在本机的 Docker 中运行"
        ),
    );
    let servers = command(
        "servers",
        tr!(
            "Show or choose whether a local install may reach servers on this computer",
            "Anzeigen oder wählen, ob eine lokale Installation Server auf diesem Computer erreichen darf",
            "查看或选择本地安装能否访问这台电脑上的服务器"
        ),
    )
    .arg(
        positional(
            "access",
            "on|off".to_owned(),
            tr!(
                "`on` lets its custom providers and MCP servers reach every server on this computer, `off` ends that; without it, kaeso shows what is set",
                "`on` lässt eigene Anbieter und MCP-Server jeden Server auf diesem Computer erreichen, `off` beendet das; ohne Angabe zeigt kaeso die Einstellung",
                "`on` 允许自定义服务商和 MCP 服务器访问这台电脑上的所有服务器，`off` 则取消；省略时显示当前设置"
            ),
        )
        .value_parser(["on", "off"]),
    )
    .arg(events());
    let remove = command(
        "remove",
        tr!(
            "Delete a local install with all of its data",
            "Eine lokale Installation mit all ihren Daten löschen",
            "删除本地安装及其全部数据"
        ),
    )
    .visible_alias("rm")
    .arg(positional(
        "name",
        tr!("NAME", "NAME", "名称"),
        tr!(
            "The install's name; by default the one --instance or the current instance names",
            "Der Name der Installation; ohne Angabe die von --instance oder der aktuellen Instanz benannte",
            "安装的名称；默认为 --instance 或当前实例所指的安装"
        ),
    ))
    .arg(yes(tr!(
        "Don't ask before deleting; needed with --json and without a terminal",
        "Vor dem Löschen nicht nachfragen; nötig mit --json und ohne Terminal",
        "删除前不询问；使用 --json 或没有终端时必须指定"
    )))
    .arg(events());
    let local = group(
        "local",
        tr!(
            "List and delete the installs on this machine, choose whether they reach its servers, and check its Docker",
            "Die Installationen auf diesem Rechner auflisten und löschen, ihren Zugriff auf seine Server wählen und sein Docker prüfen",
            "列出和删除本机上的安装，选择它们能否访问本机的服务器，并检查本机的 Docker"
        ),
        vec![list, check, servers, remove],
    );
    let [up, down, restart, update] =
        [up, down, restart, update].map(|command| command.arg(events()));
    vec![up, down, restart, status, logs, update, admin, local]
}

pub fn handles(name: &str) -> bool {
    COMMANDS.contains(&name)
}

pub async fn run(ctx: &Ctx, name: &str, matches: &ArgMatches) -> Outcome<Reply> {
    docker::cancel_with_the_command(ctx.out.events);
    match name {
        "up" => up::up(ctx, matches).await,
        "down" => manage::down(ctx).await,
        "restart" => manage::restart(ctx, matches).await,
        "status" => manage::status(ctx).await,
        "logs" => manage::logs(ctx, matches).await,
        "update" => up::update(ctx, matches).await,
        "admin" => manage::admin(ctx, matches).await,
        _ => match matches.subcommand() {
            Some(("remove", m)) => manage::remove(ctx, m).await,
            Some(("check", _)) => check::check(ctx).await,
            Some(("servers", m)) => computer::servers(ctx, m).await,
            _ => manage::list(ctx).await,
        },
    }
}

fn root(ctx: &Ctx) -> PathBuf {
    let file = ctx.store.path();
    install::root(file.parent().unwrap_or(&file))
}

fn none_yet() -> Failure {
    Failure::new(
        Code::NoInstance,
        tr!(
            "No Kaeso is installed on this machine yet.",
            "Auf diesem Rechner ist noch kein Kaeso installiert.",
            "本机尚未安装 Kaeso。"
        ),
    )
    .hint(tr!(
        "Install and start one with `kaeso up`.",
        "Installieren und starten Sie eines mit `kaeso up`.",
        "请用 `kaeso up` 安装并启动。"
    ))
}

fn names(installs: &[Install]) -> String {
    installs
        .iter()
        .map(|install| install.name.as_str())
        .collect::<Vec<_>>()
        .join(&comma())
}

fn of_instance<'a>(installs: &'a [Install], instance: &Instance) -> Option<&'a Install> {
    installs.iter().find(|install| {
        install
            .url()
            .is_some_and(|url| url.origin() == instance.url.origin())
    })
}

// Which names count. An app that acts on an install, or a command that deletes one without a
// question, must not reach another one because an instance of the list has the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Names {
    Own,
    AndInstances,
}

impl Names {
    fn of(ctx: &Ctx) -> Names {
        if ctx.out.events {
            Names::Own
        } else {
            Names::AndInstances
        }
    }
}

// An install is named by its own name, or by the instance of the list that has its address.
fn named(ctx: &Ctx, installs: &[Install], wanted: &str, by: Names) -> Outcome<Install> {
    let lower = wanted.trim().to_lowercase();
    if let Some(install) = installs.iter().find(|install| install.name == lower) {
        return Ok(install.clone());
    }
    if by == Names::AndInstances
        && let Ok(instance) = ctx.store.load()?.find(wanted)
        && let Some(install) = of_instance(installs, instance)
    {
        return Ok(install.clone());
    }
    if installs.is_empty() {
        return Err(none_yet());
    }
    let names = names(installs);
    Err(Failure::new(
        Code::NoInstance,
        tr!(
            "\"{wanted}\" isn't an install on this machine.",
            "„{wanted}“ ist keine Installation auf diesem Rechner.",
            "“{wanted}”不是本机上的安装。"
        ),
    )
    .hint(tr!(
        "The installs here are: {names}. `kaeso local list` shows them.",
        "Die Installationen hier sind: {names}. `kaeso local list` zeigt sie.",
        "本机上的安装有：{names}。可用 `kaeso local list` 查看。"
    )))
}

// --instance or KAESO_INSTANCE first, then the current instance when it runs here, then the
// only install there is.
fn chosen(ctx: &Ctx) -> Outcome<Install> {
    chosen_by(ctx, Names::of(ctx))
}

fn chosen_by(ctx: &Ctx, by: Names) -> Outcome<Install> {
    let installs = install::all(&root(ctx))?;
    if let Some(wanted) = &ctx.chosen {
        return named(ctx, &installs, wanted, by);
    }
    let list = ctx.store.load()?;
    if let Some(install) = list.current().and_then(|c| of_instance(&installs, c)) {
        return Ok(install.clone());
    }
    match installs.as_slice() {
        [] => Err(none_yet()),
        [one] => Ok(one.clone()),
        many => {
            let names = names(many);
            Err(Failure::new(
                Code::NoInstance,
                tr!(
                    "Several installs are on this machine, and the current instance is none of them.",
                    "Auf diesem Rechner sind mehrere Installationen, und die aktuelle Instanz ist keine davon.",
                    "本机上有多个安装，而当前实例不是其中之一。"
                ),
            )
            .hint(tr!(
                "Name one with --instance or {INSTANCE_VAR}: {names}.",
                "Nennen Sie eine mit --instance oder {INSTANCE_VAR}: {names}.",
                "请用 --instance 或 {INSTANCE_VAR} 指定其中一个：{names}。"
            )))
        }
    }
}

// The install joins the list the apps share, under its own name while that is free.
fn enlist(ctx: &Ctx, install: &Install, switch: bool) -> Outcome<(Instance, bool)> {
    let url = address::normalize(&install.address())?;
    ctx.store.change(|list| {
        if let Some(known) = list.of_origin(&url).cloned() {
            return Ok((known, false));
        }
        let used = |name: &str| {
            let lower = name.to_lowercase();
            list.instances
                .iter()
                .any(|i| i.name.to_lowercase() == lower)
        };
        let label = address::label(&url);
        let name = [
            install.name.clone(),
            label.clone(),
            format!("{} ({label})", install.name),
        ]
        .into_iter()
        .find(|name| !used(name))
        .unwrap_or(label);
        let instance = Instance {
            id: Uuid::now_v7(),
            name: instances::valid_name(&name)?,
            url: url.clone(),
            added_at: OffsetDateTime::now_utc()
                .replace_nanosecond(0)
                .unwrap_or_else(|_| OffsetDateTime::now_utc()),
            last_opened_at: None,
            extra: serde_json::Map::new(),
        };
        // With nothing chosen before, there is no choice to keep.
        if switch || list.instances.is_empty() {
            list.current = Some(instance.id);
        }
        list.instances.push(instance.clone());
        Ok((instance, true))
    })
}

fn string<'a>(matches: &'a ArgMatches, name: &str) -> Option<&'a String> {
    matches.get_one::<String>(name)
}

fn many(matches: &ArgMatches, name: &str) -> Vec<String> {
    matches
        .get_many::<String>(name)
        .map(|values| values.cloned().collect())
        .unwrap_or_default()
}

// Docker's command must not go on after it.
pub fn shows_logs(matches: &ArgMatches) -> bool {
    matches.subcommand_name() == Some("logs")
}

pub fn ends_with_interrupt(matches: &ArgMatches) -> bool {
    matches.subcommand().is_some_and(|(name, sub)| match name {
        "logs" => sub.get_flag("follow"),
        "request" => sub.subcommand_name() == Some("follow"),
        _ => false,
    })
}

fn changing(matches: &ArgMatches) -> Option<&ArgMatches> {
    match matches.subcommand()? {
        ("up" | "down" | "restart" | "update", sub) => Some(sub),
        ("local", sub) => match sub.subcommand()? {
            ("remove" | "servers", sub) => Some(sub),
            _ => None,
        },
        _ => None,
    }
}

// The updater of the install must not stay stopped, however one of these commands ends.
pub fn changes_an_install(matches: &ArgMatches) -> bool {
    changing(matches).is_some()
}

pub fn wants_events(matches: &ArgMatches) -> bool {
    changing(matches).is_some_and(|sub| sub.get_flag(EVENTS))
}

pub(super) fn comma() -> String {
    tr!(", ", ", ", "、")
}

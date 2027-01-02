use std::net::Ipv4Addr;
use std::pin::pin;
use std::time::Duration;

use clap::ArgMatches;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use uuid::Uuid;

use crate::commands::{Ctx, confirmed};
use crate::error::{Code, Failure, Outcome, Reason};
use crate::files;
use crate::i18n::tr;
use crate::output::Reply;
use crate::stop::stopped;

use super::docker::{self, Engine, Stopped};
use super::install::{self, Computer, Install, Override};
use super::manage::{self, State};
use super::progress::Database;
use super::steps::Step;
use super::up::{self, TakeBack};
use super::{chosen, home, string, updater};

const LOOKED_UP_WITHIN: Duration = Duration::from_secs(60);
const SAID_WITHIN: Duration = Duration::from_millis(500);

// Whether an install's custom providers and MCP servers reach servers on this computer. Its
// compose.override.yaml says so itself: only what kaeso wrote there is read and written again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Access {
    Off,
    On(Computer),
    ByHand,
}

impl Access {
    pub(super) fn of(install: &Install) -> Outcome<Access> {
        Ok(match written(install)? {
            Some(file) => file.computer.map_or(Access::Off, Access::On),
            None => Access::ByHand,
        })
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Access::Off => "off",
            Access::On(_) => "on",
            Access::ByHand => "by_hand",
        }
    }

    pub(super) fn word(self) -> String {
        match self {
            Access::Off => tr!(
                "not reachable; `kaeso local servers on` allows them",
                "nicht erreichbar; `kaeso local servers on` erlaubt sie",
                "无法访问；可用 `kaeso local servers on` 允许"
            ),
            Access::On(_) => {
                let host = install::COMPUTER;
                tr!(
                    "reachable at {host}",
                    "erreichbar unter {host}",
                    "可通过 {host} 访问"
                )
            }
            Access::ByHand => tr!(
                "as compose.override.yaml says, which was changed by hand",
                "wie in der von Hand geänderten compose.override.yaml",
                "以手动修改过的 compose.override.yaml 为准"
            ),
        }
    }
}

// For an app that offers the choice: nothing before the first start, which decides it, or when
// nobody can read the file.
pub(super) fn set(install: &Install) -> Option<Access> {
    let started = install.dir.join(install::MASTER_KEYS_FILE).is_file();
    started.then(|| Access::of(install).ok()).flatten()
}

fn written(install: &Install) -> Outcome<Option<Override>> {
    let file = files::read(&install.dir.join(install::OVERRIDE_FILE))?.unwrap_or_default();
    Ok(Override::parse(&String::from_utf8_lossy(&file)))
}

// Reads the file again right before: somebody can have changed it while Docker was asked. `false`
// when it is theirs now, and then it stays as it is.
fn change(install: &Install, computer: Option<Computer>) -> Outcome<bool> {
    let Some(file) = written(install)? else {
        return Ok(false);
    };
    if file.computer != computer {
        files::replace(
            &install.dir.join(install::OVERRIDE_FILE),
            file.reaching(computer).text().as_bytes(),
        )?;
    }
    Ok(true)
}

// Kaeso never connects to link-local addresses, and a public one isn't this computer. Docker
// Desktop and Colima use private networks, OrbStack 0.250.250.254 and before that 198.19.0.0/16.
fn is_computers(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    ip.is_private()
        || (first == 0 && !ip.is_unspecified())
        || (first == 198 && (18..=19).contains(&second))
}

fn address_in(getent: &str) -> Option<Ipv4Addr> {
    let first = getent.split_whitespace().next()?;
    first.parse().ok().filter(|ip| is_computers(*ip))
}

// One right on this computer. In a virtual machine even a rootless engine gets its address from
// that machine, which leads here.
fn is_rootless(engine: &Engine) -> bool {
    engine.rootless && !engine.desktop
}

// Which servers here a new install could be allowed to reach, for an app that offers the choice:
// `all`, or only the `open` ones that don't listen only on 127.0.0.1. Nothing where it takes other
// settings of Docker first. What isn't known yet counts as the most.
pub(super) fn offered(engine: Option<&Engine>) -> Option<&'static str> {
    match engine {
        Some(engine) if is_rootless(engine) => None,
        Some(engine) if !engine.desktop => Some("open"),
        _ => Some("all"),
    }
}

// Asked in a container, as the gateway will ask. An engine in a virtual machine knows the name
// itself, and its own gateway would be that machine. One right on this computer has to be told it.
async fn find(ctx: &Ctx, install: &Install, engine: &Engine) -> Outcome<Option<Computer>> {
    let found = look_up(install, engine).await?;
    // One that was cut off found nothing, and that says nothing about the address.
    if ctx.stop.is_asked() {
        return Err(stopped());
    }
    Ok(found)
}

async fn look_up(install: &Install, engine: &Engine) -> Outcome<Option<Computer>> {
    let (_, console) = up::images(install).await?;
    let mapped = !engine.desktop;
    let mut args = vec!["run", "--rm", "--log-driver", "none"];
    if mapped {
        args.extend(["--add-host", install::MAPPING]);
    }
    args.extend(["--entrypoint", "getent", &console]);
    args.extend(["ahostsv4", install::COMPUTER]);
    let ran = docker::run_within(LOOKED_UP_WITHIN, &args).await?;
    let Some(address) = ran
        .filter(docker::Ran::ok)
        .and_then(|ran| address_in(&ran.out))
    else {
        return Ok(None);
    };
    if is_rootless(engine) && !reaches(&console, address).await? {
        return Ok(None);
    }
    Ok(Some(Computer { address, mapped }))
}

// A rootless engine names an address in any case: its bridge's, which lies in a network of its own
// and isn't this computer, or the one it was given, which leads here only when its network lets it.
async fn reaches(console: &str, address: Ipv4Addr) -> Outcome<bool> {
    // On every address, since the one it was given can lead to 127.0.0.1 or to this computer's own.
    let Ok(server) = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await else {
        return Ok(false);
    };
    let Ok(here) = server.local_addr() else {
        return Ok(false);
    };
    let asked_for = Uuid::now_v7().simple();
    let url = format!("http://{address}:{}/{asked_for}", here.port());
    let request = format!("GET /{asked_for} ");
    let mut args = vec!["run", "--rm", "--log-driver", "none"];
    args.extend(["--entrypoint", "wget", console]);
    args.extend(["-q", "-Y", "off", "-T", "3", "-O", "/dev/null", &url]);
    let mut asks = pin!(docker::run_within(LOOKED_UP_WITHIN, &args));
    tokio::select! {
        biased;
        () = heard(&server, request.as_bytes()) => {}
        ran = &mut asks => return ran.map(|_| false),
    }
    drop(server);
    asks.await?;
    Ok(true)
}

// Ends once somebody asks for exactly that. Anybody can connect meanwhile, and only the container
// knows what to ask for.
async fn heard(server: &TcpListener, request: &[u8]) {
    loop {
        let Ok((mut guest, _)) = server.accept().await else {
            return std::future::pending().await;
        };
        let mut said = vec![0; request.len()];
        let read = tokio::time::timeout(SAID_WITHIN, guest.read_exact(&mut said)).await;
        if matches!(read, Ok(Ok(_))) && said == request {
            return;
        }
    }
}

fn not_found(engine: &Engine) -> Failure {
    let failure = if is_rootless(engine) {
        Failure::failed(tr!(
            "The containers of this rootless Docker can't reach this computer.",
            "Die Container dieses Rootless-Dockers können diesen Computer nicht erreichen.",
            "此 rootless Docker 的容器无法访问这台电脑。"
        ))
        .hint(tr!(
            "Docker's own settings have to allow it first. How that works, and what else it opens: https://docs.kaeso.app/cli/local#rootless-docker",
            "Zuerst müssen es die Einstellungen von Docker erlauben. Wie das geht und was es noch öffnet: https://docs.kaeso.app/de/cli/local#rootless-docker",
            "需要先在 Docker 自身的设置中允许。具体方法及其额外影响：https://docs.kaeso.app/zh-CN/cli/local#rootless-docker"
        ))
    } else {
        Failure::failed(tr!(
            "This Docker doesn't say under which address containers reach this computer.",
            "Dieses Docker nennt keine Adresse, unter der Container diesen Computer erreichen.",
            "此 Docker 没有给出容器访问这台电脑所用的地址。"
        ))
    };
    failure.because(Reason::LocalServersUnreachable)
}

// What follows from it comes before what would change it.
fn so(failure: Failure, follows: String) -> Failure {
    let hint = match &failure.hint {
        Some(hint) => format!("{follows} {hint}"),
        None => follows,
    };
    failure.hint(hint)
}

fn not_in_effect(install: &Install) -> Failure {
    let name = &install.name;
    Failure::failed(tr!(
        "The choice is saved, but the gateway of Kaeso \"{name}\" may still run with the one before.",
        "Die Wahl ist gespeichert, aber das Gateway von Kaeso „{name}“ läuft womöglich noch mit der vorherigen.",
        "选择已保存，但 Kaeso“{name}”的网关可能仍按之前的设置运行。"
    ))
    .hint(tr!(
        "`kaeso restart -i {name}` puts it into effect.",
        "`kaeso restart -i {name}` setzt sie in Kraft.",
        "`kaeso restart -i {name}` 可使其生效。"
    ))
    .because(Reason::LocalServersNotInEffect)
}

fn consequence(engine: &Engine) -> String {
    if engine.desktop || engine.rootless {
        tr!(
            "The admins of this Kaeso can then reach every server on this computer, also those that listen only on 127.0.0.1.",
            "Die Admins dieses Kaeso können dann jeden Server auf diesem Computer erreichen, auch solche, die nur auf 127.0.0.1 lauschen.",
            "此 Kaeso 的管理员届时可以访问这台电脑上的所有服务器，包括仅监听 127.0.0.1 的服务器。"
        )
    } else {
        tr!(
            "The admins of this Kaeso can then reach every server on this computer that doesn't listen only on 127.0.0.1.",
            "Die Admins dieses Kaeso können dann jeden Server auf diesem Computer erreichen, der nicht nur auf 127.0.0.1 lauscht.",
            "此 Kaeso 的管理员届时可以访问这台电脑上所有并非仅监听 127.0.0.1 的服务器。"
        )
    }
}

// Off without a yes: the option, or an answer at a terminal.
pub(super) fn wanted(ctx: &Ctx, matches: &ArgMatches, engine: &Engine) -> Outcome<bool> {
    if matches.get_flag("local-servers") {
        return Ok(true);
    }
    if !ctx.out.interactive {
        return Ok(false);
    }
    ctx.out.progress(&consequence(engine));
    confirmed(&tr!(
        "Let custom providers and MCP servers reach servers on this computer, such as LM Studio or Ollama?",
        "Sollen eigene Anbieter und MCP-Server die Server auf diesem Computer erreichen, etwa LM Studio oder Ollama?",
        "是否允许自定义服务商和 MCP 服务器访问这台电脑上的服务器，例如 LM Studio 或 Ollama？"
    ))
}

fn note(ctx: &Ctx, failure: &Failure) {
    ctx.out.note(
        failure.reason,
        &failure.message,
        failure.hint.as_deref(),
        &Value::Null,
    );
}

// For an install that is being made: it starts either way.
pub(super) async fn allow(ctx: &Ctx, install: &Install, engine: &Engine) -> Outcome<()> {
    let found = find(ctx, install, engine).await?;
    let changed = change(install, found)?;
    let name = &install.name;
    let failure = match found {
        Some(_) if changed => return Ok(()),
        Some(computer) => by_hand(install, Some(computer)),
        None => so(
            not_found(engine),
            tr!(
                "So its servers stay out of reach; try again with `kaeso local servers on -i {name}`.",
                "Daher bleiben seine Server unerreichbar; versuchen Sie es mit `kaeso local servers on -i {name}` erneut.",
                "因此其服务器仍无法访问；可用 `kaeso local servers on -i {name}` 重试。"
            ),
        ),
    };
    note(ctx, &failure);
    Ok(())
}

// A first start that was cut off can have written a yes, and what counts is the answer to this one.
pub(super) fn refuse(install: &Install) -> Outcome<()> {
    change(install, None).map(|_| ())
}

// Docker can give the computer another address, and the one from before may then belong to another
// machine. So every start by kaeso asks again, and without an answer the access ends.
pub(super) async fn follow(ctx: &Ctx, install: &Install, engine: &Engine) -> Outcome<()> {
    let Access::On(known) = Access::of(install)? else {
        return Ok(());
    };
    let found = find(ctx, install, engine).await?;
    if found == Some(known) || !change(install, found)? {
        return Ok(());
    }
    let name = &install.name;
    let before = known.address;
    note(
        ctx,
        &match found {
            Some(Computer { address, .. }) => Failure::failed(tr!(
                "Kaeso \"{name}\" now reaches this computer's servers at {address} instead of {before}, as this Docker says.",
                "Kaeso „{name}“ erreicht die Server dieses Computers jetzt unter {address} statt {before}, wie dieses Docker angibt.",
                "根据此 Docker 的信息，Kaeso“{name}”现在通过 {address} 而不是 {before} 访问这台电脑上的服务器。"
            )),
            None => so(
                not_found(engine),
                tr!(
                    "So Kaeso \"{name}\" no longer reaches its servers; `kaeso local servers on -i {name}` allows them again.",
                    "Daher erreicht Kaeso „{name}“ seine Server nicht mehr; `kaeso local servers on -i {name}` erlaubt sie wieder.",
                    "因此 Kaeso“{name}”不再能访问其服务器；可用 `kaeso local servers on -i {name}` 重新允许。"
                ),
            ),
        },
    );
    Ok(())
}

fn by_hand(install: &Install, on: Option<Computer>) -> Failure {
    let name = &install.name;
    let failure = Failure::new(
        Code::Conflict,
        tr!(
            "The compose.override.yaml of Kaeso \"{name}\" was changed by hand, so kaeso leaves it as it is.",
            "Die compose.override.yaml von Kaeso „{name}“ wurde von Hand geändert, daher lässt kaeso sie, wie sie ist.",
            "Kaeso“{name}”的 compose.override.yaml 已被手动修改，因此 kaeso 不会改动它。"
        ),
    );
    let settings = install::NETWORKS.join(&super::comma());
    let path = install.dir.join(install::OVERRIDE_FILE);
    let path = path.display();
    failure.hint(match on {
        Some(computer) => {
            let lines = computer.lines();
            let lines = lines.trim_end();
            tr!(
                "Add this to `gateway:` under `services:` in {path}, then run `kaeso restart -i {name}`:\n{lines}",
                "Ergänzen Sie dies bei `gateway:` unter `services:` in {path} und führen Sie dann `kaeso restart -i {name}` aus:\n{lines}",
                "请在 {path} 中 `services:` 下的 `gateway:` 里添加以下内容，然后运行 `kaeso restart -i {name}`：\n{lines}"
            )
        }
        None => tr!(
            "Take this computer's address out of {settings} in {path}, then run `kaeso restart -i {name}`.",
            "Nehmen Sie die Adresse dieses Computers in {path} aus {settings} und führen Sie dann `kaeso restart -i {name}` aus.",
            "请在 {path} 中从 {settings} 去掉这台电脑的地址，然后运行 `kaeso restart -i {name}`。"
        ),
    })
}

fn unfinished(install: &Install, on: bool) -> Failure {
    let name = &install.name;
    let option = if on { " --local-servers" } else { "" };
    Failure::new(
        Code::Conflict,
        tr!(
            "Kaeso \"{name}\" isn't fully installed yet.",
            "Kaeso „{name}“ ist noch nicht fertig installiert.",
            "Kaeso“{name}”尚未安装完成。"
        ),
    )
    .hint(tr!(
        "Finish it with `kaeso up {name}{option}`.",
        "Schließen Sie das mit `kaeso up {name}{option}` ab.",
        "请用 `kaeso up {name}{option}` 完成安装。"
    ))
}

fn reply(install: &Install, access: Access) -> Reply {
    let name = &install.name;
    let host = install::COMPUTER;
    let (said, hint) = match access {
        Access::On(_) => (
            tr!(
                "Kaeso \"{name}\" may reach servers on this computer at `{host}`, such as LM Studio at `http://{host}:1234` or Ollama at `http://{host}:11434`.",
                "Kaeso „{name}“ darf Server auf diesem Computer unter `{host}` erreichen, etwa LM Studio unter `http://{host}:1234` oder Ollama unter `http://{host}:11434`.",
                "Kaeso“{name}”可以通过 `{host}` 访问这台电脑上的服务器，例如位于 `http://{host}:1234` 的 LM Studio 或位于 `http://{host}:11434` 的 Ollama。"
            ),
            tr!(
                "`kaeso local servers off` ends that.",
                "`kaeso local servers off` beendet das.",
                "可用 `kaeso local servers off` 取消。"
            ),
        ),
        Access::Off => (
            tr!(
                "Kaeso \"{name}\" may not reach servers on this computer.",
                "Kaeso „{name}“ darf keine Server auf diesem Computer erreichen.",
                "Kaeso“{name}”不能访问这台电脑上的服务器。"
            ),
            tr!(
                "`kaeso local servers on` allows it.",
                "`kaeso local servers on` erlaubt es.",
                "可用 `kaeso local servers on` 允许。"
            ),
        ),
        Access::ByHand => (
            tr!(
                "Whether Kaeso \"{name}\" may reach servers on this computer is set by hand.",
                "Ob Kaeso „{name}“ Server auf diesem Computer erreichen darf, ist von Hand eingestellt.",
                "Kaeso“{name}”能否访问这台电脑上的服务器由手动设置决定。"
            ),
            install
                .dir
                .join(install::OVERRIDE_FILE)
                .display()
                .to_string(),
        ),
    };
    Reply {
        data: json!({
            "name": name,
            "local_servers": access.name(),
            "host": host,
            "address": match access {
                Access::On(computer) => json!(computer.address),
                _ => Value::Null,
            },
        }),
        text: format!("{said}\n{hint}"),
    }
}

// The address to enter, for the end of `kaeso up`.
pub(super) fn said(install: &Install) -> Outcome<Option<String>> {
    let access = Access::of(install)?;
    Ok(matches!(access, Access::On(_)).then(|| reply(install, access).text))
}

pub(super) async fn servers(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let install = chosen(ctx)?;
    let Some(wanted) = string(matches, "access") else {
        return Ok(reply(&install, Access::of(&install)?));
    };
    let on = wanted == "on";
    ctx.steps.expect(&ctx.out, &Step::START);
    let _locked = install.lock().await?;
    if !install.dir.join(install::MASTER_KEYS_FILE).is_file() {
        return Err(unfinished(&install, on));
    }
    let engine = docker::ready(ctx, Stopped::Starts).await?;
    home::checked(&install, &engine).await?;
    let computer = if on {
        let found = find(ctx, &install, &engine).await?;
        Some(found.ok_or_else(|| not_found(&engine))?)
    } else {
        None
    };
    let set = || {
        if change(&install, computer)? {
            Ok(())
        } else {
            Err(by_hand(&install, computer))
        }
    };
    if Access::of(&install)? == Access::ByHand {
        return Err(by_hand(&install, computer));
    }
    if manage::state(&manage::services(&install).await?) == State::Stopped {
        set()?;
    } else {
        let name = &install.name;
        let held = updater::hold(ctx, &install, updater::Then::Starts).await?;
        ctx.out.progress(&tr!(
            "Restarting the gateway of Kaeso \"{name}\"…",
            "Das Gateway von Kaeso „{name}“ wird neu gestartet …",
            "正在重启 Kaeso“{name}”的网关…"
        ));
        let job = held.job();
        held.during(async {
            set()?;
            let not_yet = TakeBack::unless_kept(|| note(ctx, &not_in_effect(&install)));
            if up::go_on(ctx, &install, &engine, job.as_ref())
                .await?
                .is_none()
            {
                ctx.steps.enter(&ctx.out, Step::Databases);
                up::start(ctx, install.clone(), &engine, Database::Kept).await?;
            }
            not_yet.keep();
            Ok(())
        })
        .await?;
    }
    let access = Access::of(&install)?;
    if on && access == Access::Off {
        return Err(not_found(&engine));
    }
    let Reply { data, text } = reply(&install, access);
    let mut text = ctx.out.done(&text);
    if on {
        text = format!("{text}\n{}", consequence(&engine));
    }
    Ok(Reply { data, text })
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use kaeso_core::net::{is_link_local_or_metadata, is_public};
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpStream;

    use super::*;

    #[test]
    fn the_address_of_each_engine_is_taken() {
        for ip in [
            "192.168.65.254",
            "192.168.5.2",
            "0.250.250.254",
            "198.19.248.254",
            "172.17.0.1",
            "10.0.2.2",
        ] {
            let said = format!("{ip}  STREAM host.docker.internal\n{ip}  DGRAM\n{ip}  RAW\n");
            assert_eq!(address_in(&said), ip.parse().ok(), "{ip}");
        }
    }

    #[test]
    fn nothing_but_a_private_address_is_taken_for_this_computer() {
        for said in [
            "",
            "getent: unknown host",
            "0.0.0.0 STREAM",
            "127.0.0.1 STREAM host.docker.internal",
            "169.254.1.2 STREAM host.docker.internal",
            "169.254.169.254 STREAM",
            "100.100.100.200 STREAM",
            "168.63.129.16 STREAM",
            "1.1.1.1 STREAM",
            "255.255.255.255 STREAM",
            "fd00::1 STREAM",
        ] {
            assert_eq!(address_in(said), None, "{said}");
        }
    }

    #[tokio::test]
    async fn only_who_knows_what_to_ask_for_is_heard() {
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let here = server.local_addr().unwrap();
        let say = async |said: &[u8]| {
            let mut guest = TcpStream::connect(here).await.unwrap();
            guest.write_all(said).await.unwrap();
            guest
        };
        let within = async |time| tokio::time::timeout(time, heard(&server, b"GET /known ")).await;
        let _silent = say(b"").await;
        let _stranger = say(b"GET / HTTP/1.1\r\n\r\n").await;
        assert!(within(SAID_WITHIN * 3).await.is_err());
        let _silent = say(b"").await;
        let _known = say(b"GET /known HTTP/1.1\r\n\r\n").await;
        assert!(within(SAID_WITHIN * 20).await.is_ok());
    }

    #[test]
    fn a_choice_is_offered_only_where_it_can_work_and_names_the_most_it_may_open() {
        let engine = |desktop, rootless| Engine {
            desktop,
            rootless,
            ..Engine::default()
        };
        for (engine, servers) in [
            (None, Some("all")),
            (Some(engine(true, false)), Some("all")),
            (Some(engine(true, true)), Some("all")),
            (Some(engine(false, false)), Some("open")),
            (Some(engine(false, true)), None),
        ] {
            assert_eq!(offered(engine.as_ref()), servers, "{engine:?}");
        }
    }

    #[test]
    fn the_gateway_would_take_no_address_here_for_a_public_or_a_metadata_one() {
        for bits in (0..=u32::MAX).step_by(65_521) {
            let ip = Ipv4Addr::from(bits);
            if is_computers(ip) {
                assert!(!is_public(IpAddr::V4(ip)), "{ip}");
                assert!(!is_link_local_or_metadata(IpAddr::V4(ip)), "{ip}");
            }
        }
    }
}

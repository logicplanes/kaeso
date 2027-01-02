use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;
use url::Url;

use crate::error::{Code, Failure, Outcome, Reason};
use crate::files;
use crate::i18n::tr;

pub(super) const FOLDER: &str = "local";
pub(super) const LOCK: &str = "local.lock";
pub(super) const INSTALL_LOCK: &str = "install.lock";
pub(super) const ENV_FILE: &str = ".env";
pub(super) const COMPOSE_FILE: &str = "compose.yaml";
pub(super) const PREVIOUS_FILE: &str = "compose.yaml.previous";
pub(super) const OVERRIDE_FILE: &str = "compose.override.yaml";
pub(super) const MASTER_KEYS_FILE: &str = "master-keys";
pub(super) const DEFAULT_NAME: &str = "local";
pub(super) const FIRST_PORT: u16 = 8080;
const PORTS: u16 = 100;
const MAX_NAME: usize = 32;
const PROJECT_PREFIX: &str = "kaeso-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Install {
    pub(super) name: String,
    pub(super) dir: PathBuf,
    pub(super) env: Vec<(String, String)>,
}

// Compose reads KEY=value lines, with a value in double quotes taken as written between them.
pub(super) fn parse_env(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value);
            Some((key.trim().to_owned(), value.to_owned()))
        })
        .collect()
}

pub(super) fn gateway_version(compose: &str) -> Option<String> {
    let (_, rest) = compose.split_once("ghcr.io/logicplanes/kaeso-gateway:")?;
    let version: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
        .collect();
    (!version.is_empty()).then_some(version)
}

impl Install {
    pub(super) fn get(&self, key: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    pub(super) fn project(&self) -> String {
        self.get("COMPOSE_PROJECT_NAME")
            .map_or_else(|| project(&self.name), str::to_owned)
    }

    pub(super) fn url(&self) -> Option<Url> {
        Url::parse(self.get("KAESO_PUBLIC_URL")?).ok()
    }

    pub(super) fn address(&self) -> String {
        self.url()
            .map(|url| url.origin().ascii_serialization())
            .unwrap_or_default()
    }

    pub(super) fn port(&self) -> Option<u16> {
        self.url()?.port_or_known_default()
    }

    pub(super) fn subnet(&self) -> Option<&str> {
        self.get("EDGE_SUBNET")
    }

    pub(super) fn updater(&self) -> bool {
        self.get("KAESO_UPDATER_TOKEN").is_some()
    }

    pub(super) fn version(&self) -> Option<String> {
        gateway_version(&std::fs::read_to_string(self.dir.join(COMPOSE_FILE)).ok()?)
    }

    pub(super) async fn lock(&self) -> Outcome<files::Locked> {
        files::lock_beside(&self.dir, INSTALL_LOCK).await
    }
}

pub(super) fn project(name: &str) -> String {
    format!("{PROJECT_PREFIX}{name}")
}

pub(super) fn root(config: &Path) -> PathBuf {
    config.join(FOLDER)
}

// The name is also the folder and the end of the Compose project's name, which Docker only
// takes in lowercase letters, digits and hyphens.
pub(super) fn valid_name(raw: &str) -> Outcome<String> {
    let name = raw.trim();
    let fits = !name.is_empty()
        && name.len() <= MAX_NAME
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.starts_with('-')
        && !name.ends_with('-');
    if fits {
        return Ok(name.to_owned());
    }
    Err(Failure::usage(tr!(
        "A local install's name has 1 to {MAX_NAME} lowercase letters, digits and hyphens, such as `work` or `test-2`.",
        "Der Name einer lokalen Installation hat 1 bis {MAX_NAME} Kleinbuchstaben, Ziffern und Bindestriche, etwa `work` oder `test-2`.",
        "本地安装的名称由 1 到 {MAX_NAME} 个小写字母、数字和连字符组成，例如 `work` 或 `test-2`。"
    ))
    .because(Reason::NameInvalid))
}

pub(super) fn load(root: &Path, name: &str) -> Outcome<Option<Install>> {
    let dir = root.join(name);
    let Some(env) = files::read(&dir.join(ENV_FILE))? else {
        return Ok(None);
    };
    Ok(Some(Install {
        name: name.to_owned(),
        dir,
        env: parse_env(&String::from_utf8_lossy(&env)),
    }))
}

pub(super) fn all(root: &Path) -> Outcome<Vec<Install>> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Failure::file(root, &e)),
    };
    let mut installs = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if valid_name(&name).is_ok()
            && let Some(install) = load(root, &name)?
        {
            installs.push(install);
        }
    }
    installs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(installs)
}

pub(super) struct Settings<'a> {
    pub(super) name: &'a str,
    pub(super) port: u16,
    pub(super) subnet: &'a str,
    pub(super) secrets: [String; 4],
    pub(super) updater: Option<Updater<'a>>,
}

pub(super) struct Updater<'a> {
    pub(super) token: String,
    pub(super) dir: &'a Path,
    pub(super) socket: Option<&'a str>,
}

// What the installer writes for a port as the domain: plain HTTP on localhost, which browsers
// and this command trust without a certificate, and emails in the gateway's log.
pub(super) fn env_file(settings: &Settings) -> String {
    let [postgres, superuser, clickhouse, valkey] = &settings.secrets;
    let mut lines = vec![
        format!("COMPOSE_PROJECT_NAME={}", project(settings.name)),
        "KAESO_DOMAIN=:80".to_owned(),
        format!("KAESO_PUBLIC_URL=http://localhost:{}", settings.port),
        "KAESO_SMTP_FROM=\"Kaeso <kaeso@localhost>\"".to_owned(),
        format!("POSTGRES_PASSWORD={postgres}"),
        format!("POSTGRES_SUPERUSER_PASSWORD={superuser}"),
        format!("CLICKHOUSE_PASSWORD={clickhouse}"),
        format!("VALKEY_PASSWORD={valkey}"),
        "KAESO_MAIL_TRANSPORT=log".to_owned(),
        "KAESO_SEARCH_ENGINES=false".to_owned(),
        LOCAL.to_owned(),
        format!("EDGE_SUBNET={}", settings.subnet),
    ];
    if let Some(updater) = &settings.updater {
        lines.push(format!("KAESO_UPDATER_TOKEN={}", updater.token));
        lines.push(format!("KAESO_DIR={}", updater.dir.display()));
        if let Some(socket) = updater.socket {
            lines.push(format!("DOCKER_SOCKET={socket}"));
        }
        lines.push("COMPOSE_PROFILES=updater".to_owned());
    }
    lines.join("\n") + "\n"
}

// What Docker calls the computer its containers run on.
pub(super) const COMPUTER: &str = "host.docker.internal";
pub(super) const MAPPING: &str = "host.docker.internal:host-gateway";
pub(super) const NETWORKS: [&str; 2] = [
    "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
    "KAESO_MCP_SERVERS_ALLOWED_NETWORKS",
];

// This computer as the gateway reaches it: its one address, and whether the gateway has to be told
// the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Computer {
    pub(super) address: Ipv4Addr,
    pub(super) mapped: bool,
}

impl Computer {
    pub(super) fn lines(&self) -> String {
        let address = self.address;
        let mut lines = "  gateway:\n    environment:\n".to_owned();
        for setting in NETWORKS {
            lines.push_str(&format!("      {setting}: {address}/32\n"));
        }
        if self.mapped {
            lines.push_str(&format!("    extra_hosts:\n      - {MAPPING}\n"));
        }
        lines
    }
}

// An install's compose.override.yaml, as long as it is the one kaeso wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Override {
    pub(super) port: u16,
    pub(super) computer: Option<Computer>,
}

impl Override {
    // Only this machine reaches a local install: it answers in plain HTTP.
    pub(super) fn text(&self) -> String {
        let port = self.port;
        let computer = self.computer.as_ref().map(Computer::lines);
        format!(
            "services:\n  caddy:\n    ports: !override\n      - \"127.0.0.1:{port}:80\"\n{}",
            computer.unwrap_or_default()
        )
    }

    pub(super) fn parse(text: &str) -> Option<Override> {
        let between = |before: &str, after: &str| {
            let (_, rest) = text.split_once(before)?;
            rest.split_once(after).map(|(value, _)| value)
        };
        let computer = between(NETWORKS[0], "/32").and_then(|found| {
            Some(Computer {
                address: found.trim_start_matches(": ").parse().ok()?,
                mapped: text.contains(MAPPING),
            })
        });
        let found = Override {
            port: between("\"127.0.0.1:", ":80\"")?.parse().ok()?,
            computer,
        };
        (found.text() == text).then_some(found)
    }

    pub(super) fn reaching(self, computer: Option<Computer>) -> Override {
        Override { computer, ..self }
    }
}

// Its console then names this command for updates instead of the installer. A release whose compose.yaml doesn't hand the
// setting on yet never sees it.
const LOCAL: &str = "KAESO_UPDATES_INSTALLED_WITH=local";

// For an install from before the setting; `None` where it is set, to whatever it is.
pub(super) fn said_local(env: &str) -> Option<String> {
    let set = env.lines().any(|line| {
        line.trim_start()
            .starts_with("KAESO_UPDATES_INSTALLED_WITH=")
    });
    (!set).then(|| env.lines().chain([LOCAL]).collect::<Vec<_>>().join("\n") + "\n")
}

pub(super) fn with_subnet(env: &str, subnet: &str) -> String {
    let mut found = false;
    let mut lines: Vec<String> = env
        .lines()
        .map(|line| {
            if line.starts_with("EDGE_SUBNET=") {
                found = true;
                format!("EDGE_SUBNET={subnet}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    if !found {
        lines.push(format!("EDGE_SUBNET={subnet}"));
    }
    lines.join("\n") + "\n"
}

fn range(subnet: &str) -> Option<(u32, u32)> {
    let (address, prefix) = subnet.trim().split_once('/')?;
    let address = u32::from(address.parse::<Ipv4Addr>().ok()?);
    let prefix: u32 = prefix.parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask = u32::MAX.checked_shl(32 - prefix).unwrap_or(0);
    Some((address & mask, address | !mask))
}

fn overlaps(a: &str, b: &str) -> bool {
    match (range(a), range(b)) {
        (Some((a_low, a_high)), Some((b_low, b_high))) => a_low <= b_high && b_low <= a_high,
        _ => false,
    }
}

pub(super) fn subnet_free(subnet: &str, used: &[String]) -> bool {
    !used.iter().any(|other| overlaps(subnet, other))
}

// The edge network needs a range no other Docker network overlaps; the first is compose.yaml's own.
pub(super) fn free_subnet(used: &[String]) -> Option<String> {
    std::iter::once("172.30.83.0/24".to_owned())
        .chain((30..=250).map(|third| format!("10.83.{third}.0/24")))
        .find(|candidate| subnet_free(candidate, used))
}

// Bound and connected to: on some systems a listener on every address doesn't stop a second
// one on 127.0.0.1, but it does answer there.
pub(super) fn port_free(port: u16) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpListener::bind(address).is_ok()
        && TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_err()
}

pub(super) fn port_taken(port: u16) -> Failure {
    Failure::new(
        Code::Conflict,
        tr!(
            "Port {port} on this machine is taken by another program.",
            "Port {port} auf diesem Rechner ist von einem anderen Programm belegt.",
            "本机的端口 {port} 已被其他程序占用。"
        ),
    )
    .because(Reason::PortTaken)
    .details(json!({ "port": port }))
}

pub(super) fn reserved(installs: &[Install]) -> Vec<(String, u16)> {
    installs
        .iter()
        .filter_map(|install| Some((install.name.clone(), install.port()?)))
        .collect()
}

pub(super) fn first_free_port(reserved: &[(String, u16)]) -> Option<u16> {
    choose_port(None, reserved, port_free).ok()
}

pub(super) fn choose_port(
    wanted: Option<u16>,
    reserved: &[(String, u16)],
    free: impl Fn(u16) -> bool,
) -> Outcome<u16> {
    let holder = |port: u16| reserved.iter().find(|(_, used)| *used == port);
    if let Some(port) = wanted {
        if let Some((name, _)) = holder(port) {
            return Err(Failure::new(
                Code::Conflict,
                tr!(
                    "Port {port} belongs to the local install \"{name}\".",
                    "Port {port} gehört der lokalen Installation „{name}“.",
                    "端口 {port} 属于本地安装“{name}”。"
                ),
            )
            .because(Reason::PortTaken)
            .details(json!({ "port": port, "install": name }))
            .hint(tr!(
                "Give another port with --port, or leave it out and kaeso takes a free one.",
                "Geben Sie mit --port einen anderen Port an oder lassen Sie ihn weg, dann nimmt kaeso einen freien.",
                "请用 --port 指定其他端口，或省略该选项，由 kaeso 选取空闲端口。"
            )));
        }
        if !free(port) {
            return Err(port_taken(port).hint(tr!(
                "Give another port with --port, or leave it out and kaeso takes a free one.",
                "Geben Sie mit --port einen anderen Port an oder lassen Sie ihn weg, dann nimmt kaeso einen freien.",
                "请用 --port 指定其他端口，或省略该选项，由 kaeso 选取空闲端口。"
            )));
        }
        return Ok(port);
    }
    let last = FIRST_PORT + PORTS - 1;
    (FIRST_PORT..=last)
        .find(|port| holder(*port).is_none() && free(*port))
        .ok_or_else(|| {
            Failure::new(
                Code::Conflict,
                tr!(
                    "Every port from {FIRST_PORT} to {last} on this machine is taken.",
                    "Alle Ports von {FIRST_PORT} bis {last} auf diesem Rechner sind belegt.",
                    "本机从 {FIRST_PORT} 到 {last} 的端口均已被占用。"
                ),
            )
            .because(Reason::PortTaken)
            .details(json!({ "port": FIRST_PORT }))
            .hint(tr!(
                "Give a free port with --port.",
                "Geben Sie mit --port einen freien Port an.",
                "请用 --port 指定一个空闲端口。"
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings<'a>(updater: Option<Updater<'a>>) -> Settings<'a> {
        Settings {
            name: "work",
            port: 8081,
            subnet: "10.83.30.0/24",
            secrets: ["a".into(), "b".into(), "c".into(), "d".into()],
            updater,
        }
    }

    #[test]
    fn the_settings_file_names_the_project_the_address_and_the_passwords() {
        assert_eq!(
            env_file(&settings(None)),
            "COMPOSE_PROJECT_NAME=kaeso-work\nKAESO_DOMAIN=:80\nKAESO_PUBLIC_URL=http://localhost:8081\nKAESO_SMTP_FROM=\"Kaeso <kaeso@localhost>\"\nPOSTGRES_PASSWORD=a\nPOSTGRES_SUPERUSER_PASSWORD=b\nCLICKHOUSE_PASSWORD=c\nVALKEY_PASSWORD=d\nKAESO_MAIL_TRANSPORT=log\nKAESO_SEARCH_ENGINES=false\nKAESO_UPDATES_INSTALLED_WITH=local\nEDGE_SUBNET=10.83.30.0/24\n"
        );
        let with = env_file(&settings(Some(Updater {
            token: "t".into(),
            dir: Path::new("/home/owner/.config/kaeso/local/work"),
            socket: Some("/run/user/1000/docker.sock"),
        })));
        assert!(with.ends_with(
            "KAESO_UPDATER_TOKEN=t\nKAESO_DIR=/home/owner/.config/kaeso/local/work\nDOCKER_SOCKET=/run/user/1000/docker.sock\nCOMPOSE_PROFILES=updater\n"
        ));
    }

    #[test]
    fn an_install_reads_its_project_address_port_and_updater_from_the_settings_file() {
        let install = Install {
            name: "work".into(),
            dir: PathBuf::from("/nowhere"),
            env: parse_env(&env_file(&settings(None))),
        };
        assert_eq!(install.project(), "kaeso-work");
        assert_eq!(install.address(), "http://localhost:8081");
        assert_eq!(install.port(), Some(8081));
        assert_eq!(install.subnet(), Some("10.83.30.0/24"));
        assert_eq!(
            install.get("KAESO_SMTP_FROM"),
            Some("Kaeso <kaeso@localhost>")
        );
        assert!(!install.updater());
        assert_eq!(install.version(), None);
        let bare = Install {
            name: "bare".into(),
            dir: PathBuf::from("/nowhere"),
            env: parse_env("# a comment\nnot a line\nA='b'\n"),
        };
        assert_eq!(bare.project(), "kaeso-bare");
        assert_eq!(bare.address(), "");
        assert_eq!(bare.get("A"), Some("b"));
    }

    #[test]
    fn the_port_override_only_listens_on_this_machine() {
        let file = Override {
            port: 8081,
            computer: None,
        };
        assert_eq!(
            file.text(),
            "services:\n  caddy:\n    ports: !override\n      - \"127.0.0.1:8081:80\"\n"
        );
    }

    #[test]
    fn the_override_allows_this_computer_s_one_address_and_nothing_else() {
        let file = Override {
            port: 8080,
            computer: Some(Computer {
                address: Ipv4Addr::new(172, 17, 0, 1),
                mapped: true,
            }),
        };
        assert_eq!(
            file.text(),
            "services:\n  caddy:\n    ports: !override\n      - \"127.0.0.1:8080:80\"\n  gateway:\n    environment:\n      KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS: 172.17.0.1/32\n      KAESO_MCP_SERVERS_ALLOWED_NETWORKS: 172.17.0.1/32\n    extra_hosts:\n      - host.docker.internal:host-gateway\n"
        );
    }

    #[test]
    fn an_override_is_read_back_only_as_kaeso_wrote_it() {
        let address = Ipv4Addr::new(192, 168, 5, 2);
        for computer in [None, Some(false), Some(true)] {
            let computer = computer.map(|mapped| Computer { address, mapped });
            let file = Override {
                port: 8080,
                computer,
            };
            let text = file.text();
            assert_eq!(Override::parse(&text), Some(file));
            for changed in [
                format!("# mine\n{text}"),
                format!("{text}  postgres:\n    restart: always\n"),
                text.replace("127.0.0.1", "0.0.0.0"),
                text.replace("caddy", "gateway"),
            ] {
                assert_eq!(Override::parse(&changed), None, "{changed}");
            }
        }
        let wider = Override {
            port: 8080,
            computer: Some(Computer {
                address,
                mapped: false,
            }),
        }
        .text()
        .replace("5.2/32\n    ", "5.2/32,10.0.0.0/8\n    ");
        assert_eq!(Override::parse(&wider), None);
        assert_eq!(Override::parse(""), None);
    }

    #[test]
    fn the_release_is_read_from_the_gateway_image() {
        let compose =
            "  gateway:\n    image: ghcr.io/logicplanes/kaeso-gateway:1.2.3-rc.1@sha256:abc\n";
        assert_eq!(gateway_version(compose).as_deref(), Some("1.2.3-rc.1"));
        assert_eq!(gateway_version("image: postgres:18"), None);
    }

    #[test]
    fn names_are_what_docker_takes_as_a_project() {
        for name in ["local", "work", "test-2", "a"] {
            assert_eq!(valid_name(name).ok().as_deref(), Some(name));
        }
        for name in ["", "Work", "a b", "-a", "a-", "a_b", "ü", &"a".repeat(33)] {
            assert_eq!(
                valid_name(name).err().map(|f| f.code),
                Some(Code::Usage),
                "{name}"
            );
        }
    }

    #[test]
    fn the_edge_network_takes_the_first_range_nothing_overlaps() {
        assert_eq!(free_subnet(&[]).as_deref(), Some("172.30.83.0/24"));
        let used = vec![
            "172.16.0.0/12".to_owned(),
            "10.83.30.0/24".to_owned(),
            "junk".to_owned(),
        ];
        assert_eq!(free_subnet(&used).as_deref(), Some("10.83.31.0/24"));
        assert_eq!(free_subnet(&["0.0.0.0/0".to_owned()]), None);
        assert!(subnet_free("10.83.30.0/24", &["10.84.0.0/16".to_owned()]));
        assert!(!subnet_free("10.83.30.0/24", &["10.83.0.0/16".to_owned()]));
        assert!(subnet_free("10.83.30.0/33", &["10.83.0.0/16".to_owned()]));
    }

    #[test]
    fn an_older_install_says_at_its_next_update_that_this_command_brings_them() {
        assert_eq!(
            said_local("A=1\nB=2\n").as_deref(),
            Some("A=1\nB=2\nKAESO_UPDATES_INSTALLED_WITH=local\n")
        );
        assert_eq!(
            said_local("A=1\nKAESO_UPDATES_INSTALLED_WITH=compose\n"),
            None
        );
        assert_eq!(said_local(&env_file(&settings(None))), None);
    }

    #[test]
    fn a_moved_edge_network_replaces_the_range_in_the_settings_file() {
        assert_eq!(
            with_subnet("A=1\nEDGE_SUBNET=10.83.30.0/24\nB=2\n", "10.83.31.0/24"),
            "A=1\nEDGE_SUBNET=10.83.31.0/24\nB=2\n"
        );
        assert_eq!(
            with_subnet("A=1\n", "10.83.31.0/24"),
            "A=1\nEDGE_SUBNET=10.83.31.0/24\n"
        );
    }

    #[test]
    fn a_port_is_the_one_asked_for_or_the_first_nobody_has() {
        let reserved = vec![("work".to_owned(), 8080)];
        assert_eq!(
            choose_port(None, &reserved, |port| port != 8081).ok(),
            Some(8082)
        );
        assert_eq!(
            choose_port(Some(9000), &reserved, |_| true).ok(),
            Some(9000)
        );
        let held = choose_port(Some(8080), &reserved, |_| true).err();
        assert_eq!(
            held.map(|f| (f.code, f.message)),
            Some((
                Code::Conflict,
                "Port 8080 belongs to the local install \"work\".".to_owned()
            ))
        );
        let taken = choose_port(Some(9000), &reserved, |_| false).err();
        assert_eq!(
            taken.map(|f| (f.code, f.message)),
            Some((
                Code::Conflict,
                "Port 9000 on this machine is taken by another program.".to_owned()
            ))
        );
        let none = choose_port(None, &reserved, |_| false).err();
        assert_eq!(
            none.map(|f| f.message).as_deref(),
            Some("Every port from 8080 to 8179 on this machine is taken.")
        );
    }

    #[test]
    fn a_port_someone_listens_on_is_not_free() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
        let port = listener
            .as_ref()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())
            .unwrap_or_default();
        assert!(!port_free(port));
        drop(listener);
        assert!(port_free(port));
    }
}

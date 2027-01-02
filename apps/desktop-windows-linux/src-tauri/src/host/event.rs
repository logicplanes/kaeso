use std::fmt;

use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use url::Url;
use uuid::Uuid;

use kaeso_instances::address;

use super::request::Name;

const MAX_TEXT: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Docker,
    Release,
    Images,
    Settings,
    Databases,
    Gateway,
    Answer,
    Stop,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Bytes,
    Images,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Amount {
    pub done: u64,
    pub total: Option<u64>,
    pub unit: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    DockerMissing,
    DockerStopped,
    DockerNotAllowed,
    DockerOld,
    OtherDocker,
    WindowsContainers,
    ComposeMissing,
    ComposeOld,
    Architecture,
    MemoryLow,
    DiskFull,
    PortTaken,
    NameInvalid,
    ReleaseUnreachable,
    ReleaseUnknown,
    ImageUnreachable,
    DidNotStart,
    NoAnswer,
    StepsByHand,
    NeverBack,
    UpdateRunning,
    LocalServersUnreachable,
    LocalServersNotInEffect,
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Details {
    pub port: Option<u16>,
    pub needed: Option<u64>,
    pub free: Option<u64>,
    pub service: Option<String>,
    pub version: Option<String>,
    pub notes: Option<String>,
    // Which Docker the command is starting.
    pub engine: Option<Engine>,
    // For an install whose data is in another Docker: which one answers, and which one has the data.
    pub answers: Option<Docker>,
    pub holds: Option<Docker>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Docker {
    pub engine: Option<Engine>,
    pub context: Option<String>,
}

// What went wrong, in the command's own words. Without a reason the app knows, those words speak for it; without any words,
// the command ended before it could say anything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub reason: Option<Reason>,
    pub message: Option<String>,
    pub hint: Option<String>,
    pub details: Details,
}

// Holds the token that creates an install's first user, so nothing prints it and it can't be serialized.
#[derive(Clone, PartialEq, Eq)]
pub struct SetupLink(Url);

impl fmt::Debug for SetupLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SetupLink(…)")
    }
}

impl SetupLink {
    // A page of another address never gets opened as an instance's own.
    pub fn at(self, instance: &Url) -> Option<Url> {
        address::same_origin(&self.0, instance).then_some(self.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Done {
    pub instance: Option<Uuid>,
    pub created: bool,
    pub version: Option<String>,
    pub setup: Option<SetupLink>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Event {
    Hello {
        steps: Vec<Step>,
    },
    Step {
        step: Step,
        finished: bool,
        amount: Option<Amount>,
    },
    Note(Failure),
    Done(Done),
    Failed(Failure),
}

fn known<T: serde::de::DeserializeOwned>(value: &Value) -> Option<T> {
    T::deserialize(value).ok()
}

fn text(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| text.chars().take(MAX_TEXT).collect())
}

fn failure(body: &Value) -> Failure {
    let details = body.get("details").unwrap_or(&Value::Null);
    let number = |name: &str| details.get(name).and_then(Value::as_u64);
    let docker = |name: &str| {
        let docker = details.get(name).filter(|docker| docker.is_object())?;
        Some(Docker {
            engine: docker.get("engine").and_then(known),
            context: text(docker.get("context")),
        })
    };
    Failure {
        reason: body.get("reason").and_then(known),
        message: text(body.get("message")),
        hint: text(body.get("hint")),
        details: Details {
            port: number("port").and_then(|port| u16::try_from(port).ok()),
            needed: number("needed"),
            free: number("free"),
            service: text(details.get("service")),
            version: text(details.get("version")),
            notes: text(details.get("notes")),
            engine: details.get("engine").and_then(known),
            answers: docker("answers"),
            holds: docker("holds"),
        },
    }
}

fn amount(body: &Value) -> Option<Amount> {
    Some(Amount {
        done: body.get("done")?.as_u64()?,
        total: body.get("total").and_then(Value::as_u64),
        unit: known(body.get("unit")?)?,
    })
}

// One line of the command's output. What a newer command says and this app doesn't know is no event.
pub(super) fn read(line: &[u8]) -> Option<Event> {
    let body: Value = serde_json::from_slice(line).ok()?;
    match body.get("event")?.as_str()? {
        "hello" => Some(Event::Hello {
            steps: body
                .get("steps")
                .and_then(Value::as_array)
                .map(|steps| steps.iter().filter_map(known).collect())
                .unwrap_or_default(),
        }),
        "step" => Some(Event::Step {
            step: known(body.get("step")?)?,
            finished: match body.get("state")?.as_str()? {
                "running" => false,
                "done" => true,
                _ => return None,
            },
            amount: amount(&body),
        }),
        "note" => Some(Event::Note(failure(&body))),
        "done" => {
            let data = body.get("data").unwrap_or(&Value::Null);
            Some(Event::Done(Done {
                instance: data
                    .get("instance")
                    .and_then(|instance| instance.get("id"))
                    .and_then(known),
                created: data
                    .get("created")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                version: text(data.get("version")),
                setup: data
                    .get("setup_url")
                    .and_then(Value::as_str)
                    .and_then(|link| Url::parse(link).ok())
                    .map(SetupLink),
            }))
        }
        "failed" => Some(Event::Failed(failure(
            body.get("error").unwrap_or(&Value::Null),
        ))),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockerState {
    Running,
    Stopped,
    Missing,
    NotAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    DockerDesktop,
    Orbstack,
    Colima,
    #[serde(rename = "engine")]
    Daemon,
    Podman,
}

// Which servers on this computer a new install could be allowed to reach: all of them, or only those that don't listen only
// on 127.0.0.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    All,
    Open,
}

// What `local check` found. Numbers are Docker's own, and absent when it gives none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub docker: DockerState,
    pub engine: Option<Engine>,
    pub memory: Option<u64>,
    pub free: Option<u64>,
    pub problems: Vec<Failure>,
    pub port: Option<u16>,
    // None when this Docker gives no way there, and from a command that doesn't know the choice.
    pub local_servers: Option<Reach>,
}

pub(super) fn check(output: &[u8]) -> Option<Check> {
    let body: Value = serde_json::from_slice(output).ok()?;
    let docker = body.get("docker")?;
    let number = |name: &str| docker.get(name).and_then(Value::as_u64);
    Some(Check {
        docker: known(docker.get("state")?)?,
        engine: docker.get("engine").and_then(known),
        memory: number("memory"),
        free: number("free"),
        problems: body
            .get("problems")
            .and_then(Value::as_array)
            .map(|problems| problems.iter().map(failure).collect())
            .unwrap_or_default(),
        port: body
            .get("port")
            .and_then(Value::as_u64)
            .and_then(|port| u16::try_from(port).ok()),
        local_servers: body.get("local_servers").and_then(known),
    })
}

// Whether an install reaches servers on this computer. By hand, its file says so in a way only its owner can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Off,
    On,
    ByHand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallState {
    Running,
    Starting,
    Degraded,
    Stopped,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Install {
    pub name: Name,
    pub state: InstallState,
    #[serde(rename = "address", serialize_with = "origin")]
    pub url: Url,
    pub instance: Option<Uuid>,
    pub port: Option<u16>,
    pub version: Option<String>,
    pub update: Option<String>,
    // Its own updater chooses between automatic and manual updates, in the install's console.
    pub updater: bool,
    // None before its first start, and from a command that doesn't know the choice.
    pub local_servers: Option<Access>,
    #[serde(skip)]
    pub folder: Option<String>,
}

fn origin<S: Serializer>(url: &Url, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(&address::origin(url))
}

impl Install {
    pub fn address(&self) -> String {
        address::origin(&self.url)
    }
}

pub(super) fn installs(output: &[u8]) -> Option<Vec<Install>> {
    let body: Value = serde_json::from_slice(output).ok()?;
    let installs = body.get("installs")?.as_array()?;
    Some(installs.iter().filter_map(install).collect())
}

fn install(body: &Value) -> Option<Install> {
    Some(Install {
        name: known(body.get("name")?)?,
        state: body
            .get("state")
            .and_then(known)
            .unwrap_or(InstallState::Unknown),
        url: Url::parse(body.get("url")?.as_str()?).ok()?,
        instance: body
            .get("instance")
            .and_then(|instance| instance.get("id"))
            .and_then(known),
        port: body
            .get("port")
            .and_then(Value::as_u64)
            .and_then(|port| u16::try_from(port).ok()),
        version: text(body.get("version")),
        update: text(body.get("update")),
        updater: body
            .get("updater")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        local_servers: body.get("local_servers").and_then(known),
        folder: text(body.get("directory")),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogLine {
    pub service: Option<String>,
    pub line: String,
}

// Docker itself cuts a line after as much.
const MAX_LOG_LINE: usize = 16 << 10;

pub(super) fn log_line(line: &[u8]) -> Option<LogLine> {
    let body: Value = serde_json::from_slice(line).ok()?;
    let line = body.get("line")?.as_str()?;
    let end = line.floor_char_boundary(MAX_LOG_LINE);
    Some(LogLine {
        service: text(body.get("service")),
        line: line.get(..end).unwrap_or_default().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn event(body: &Value) -> Option<Event> {
        read(body.to_string().as_bytes())
    }

    #[test]
    fn the_first_line_names_the_steps_to_come() {
        assert_eq!(
            event(&json!({
                "event": "hello", "protocol": 1, "version": "1.4.0",
                "steps": ["docker", "release", "images", "polish", "databases", "gateway", "answer"],
            })),
            Some(Event::Hello {
                steps: vec![
                    Step::Docker,
                    Step::Release,
                    Step::Images,
                    Step::Databases,
                    Step::Gateway,
                    Step::Answer
                ]
            })
        );
    }

    #[test]
    fn an_amount_is_what_docker_reports_or_nothing() {
        let step = |rest: Value| {
            let mut body = json!({ "event": "step", "step": "images", "state": "running" });
            body.as_object_mut()
                .unwrap()
                .extend(rest.as_object().unwrap().clone());
            match event(&body) {
                Some(Event::Step { amount, .. }) => amount,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(
            step(json!({ "done": 734_003_200_u64, "total": 1_610_612_736_u64, "unit": "bytes" })),
            Some(Amount {
                done: 734_003_200,
                total: Some(1_610_612_736),
                unit: Unit::Bytes
            })
        );
        assert_eq!(
            step(json!({ "done": 2, "total": 7, "unit": "images" })),
            Some(Amount {
                done: 2,
                total: Some(7),
                unit: Unit::Images
            })
        );
        assert_eq!(
            step(json!({ "done": 2, "unit": "bytes" })).unwrap().total,
            None
        );
        for none in [
            json!({}),
            json!({ "total": 7, "unit": "images" }),
            json!({ "done": 2, "total": 7 }),
            json!({ "done": 2, "total": 7, "unit": "crates" }),
            json!({ "done": -1, "total": 7, "unit": "bytes" }),
        ] {
            assert_eq!(step(none.clone()), None, "{none}");
        }
    }

    #[test]
    fn a_failure_keeps_its_reason_and_what_belongs_to_it() {
        assert_eq!(
            event(&json!({ "event": "failed", "error": {
                "code": "failed", "message": "Port 8080 is taken.", "hint": "Take another.",
                "reason": "port_taken", "details": { "port": 8080 },
            } })),
            Some(Event::Failed(Failure {
                reason: Some(Reason::PortTaken),
                message: Some("Port 8080 is taken.".to_owned()),
                hint: Some("Take another.".to_owned()),
                details: Details {
                    port: Some(8080),
                    ..Details::default()
                },
            }))
        );
        let unknown = event(&json!({ "event": "failed", "error": {
            "message": "It broke.", "reason": "comet", "details": { "port": 99999 },
        } }));
        assert_eq!(
            unknown,
            Some(Event::Failed(Failure {
                message: Some("It broke.".to_owned()),
                ..Failure::default()
            }))
        );
        assert_eq!(
            event(&json!({ "event": "failed" })),
            Some(Event::Failed(Failure::default()))
        );
    }

    #[test]
    fn what_the_app_doesnt_know_is_no_event() {
        for body in [
            json!(null),
            json!([]),
            json!({}),
            json!({ "event": 1 }),
            json!({ "event": "applause" }),
            json!({ "event": "step", "step": "polish", "state": "running" }),
            json!({ "event": "step", "step": "images", "state": "paused" }),
            json!({ "event": "step", "step": "images" }),
        ] {
            assert_eq!(event(&body), None, "{body}");
        }
        for line in [&b""[..], b"Pulling gateway", b"{\"event\":", b"\xff\xfe"] {
            assert_eq!(read(line), None, "{line:?}");
        }
    }

    #[test]
    fn a_setup_link_opens_only_at_its_own_instance_and_is_never_printed() {
        let done = event(&json!({ "event": "done", "data": {
            "name": "local", "created": true, "version": "1.4.0",
            "instance": { "id": "0193f5c0-0000-7000-8000-000000000001", "name": "local" },
            "setup_url": "http://localhost:8080/setup#token=kst-secret",
        } }));
        assert!(!format!("{done:?}").contains("secret"), "{done:?}");
        let Some(Event::Done(done)) = done else {
            panic!("{done:?}")
        };
        assert!(done.created);
        assert_eq!(
            done.instance,
            Uuid::parse_str("0193f5c0-0000-7000-8000-000000000001").ok()
        );
        let link = done.setup.unwrap();
        let own = Url::parse("http://localhost:8080/").unwrap();
        assert_eq!(
            link.clone().at(&own).unwrap().as_str(),
            "http://localhost:8080/setup#token=kst-secret"
        );
        for other in [
            "http://localhost:8081/",
            "https://localhost:8080/",
            "http://127.0.0.1:8080/",
        ] {
            assert_eq!(
                link.clone().at(&Url::parse(other).unwrap()),
                None,
                "{other}"
            );
        }
        let without = event(&json!({ "event": "done", "data": { "setup_url": null } }));
        assert_eq!(without, Some(Event::Done(Done::default())));
    }

    #[test]
    fn a_look_at_docker_says_what_there_is() {
        let found = check(
            json!({
                "docker": { "state": "running", "engine": "docker_desktop", "version": "29.1.0",
                    "compose": "5.0.1", "memory": 8_000_000_000_u64, "free": null },
                "found": [{ "engine": "docker_desktop", "running": true }],
                "problems": [{ "reason": "memory_low", "message": "Little memory.", "hint": "More." }],
                "port": 8081,
            })
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(found.docker, DockerState::Running);
        assert_eq!(found.engine, Some(Engine::DockerDesktop));
        assert_eq!((found.memory, found.free), (Some(8_000_000_000), None));
        assert_eq!(found.problems[0].reason, Some(Reason::MemoryLow));
        assert_eq!(found.port, Some(8081));

        let missing = check(br#"{"docker":{"state":"missing","engine":null},"port":8080}"#);
        assert_eq!(missing.unwrap().docker, DockerState::Missing);
        assert_eq!(check(br#"{"docker":{"state":"dreaming"}}"#), None);
        assert_eq!(check(b"no"), None);
    }

    #[test]
    fn an_install_the_app_cant_name_is_left_out_and_an_unknown_state_is_unknown() {
        let read = installs(
            json!({ "installs": [
                { "name": "local", "state": "running", "url": "http://localhost:8080", "port": 8080,
                  "version": "1.4.0", "directory": "/home/ada/.config/kaeso/local", "updater": true,
                  "update": "1.4.1", "local_servers": "by_hand", "instance": { "id": "0193f5c0-0000-7000-8000-000000000001" } },
                { "name": "work", "state": "levitating", "url": "http://localhost:8081", "instance": null },
                { "name": "../up", "state": "running", "url": "http://localhost:8082" },
                { "name": "nowhere", "state": "running" },
            ] })
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        let names: Vec<&str> = read.iter().map(|install| install.name.as_str()).collect();
        assert_eq!(names, ["local", "work"]);
        assert_eq!(read[0].update.as_deref(), Some("1.4.1"));
        assert!(read[0].updater);
        assert_eq!(read[0].local_servers, Some(Access::ByHand));
        assert_eq!(
            read[1].local_servers, None,
            "a command that doesn't know it"
        );
        assert_eq!(read[1].state, InstallState::Unknown);
        let page = serde_json::to_string(&read).unwrap();
        assert!(!page.contains("/home/ada"), "{page}");
        assert_eq!(installs(b"{}"), None);
    }

    #[test]
    fn a_log_line_names_its_service() {
        assert_eq!(
            log_line(br#"{"service":"gateway","line":"  ready "}"#),
            Some(LogLine {
                service: Some("gateway".to_owned()),
                line: "  ready ".to_owned()
            })
        );
        assert_eq!(
            log_line(br#"{"service":null,"line":""}"#).unwrap().service,
            None
        );
        assert_eq!(log_line(b"plain"), None);
    }
}

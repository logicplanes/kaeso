#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::ffi::OsString;
use std::fs::File;
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kaeso_desktop::host::{
    DockerState, Failure, Host, InstallState, Name, Outcome, Reason, Refusal, Task, carried, clean,
};
use kaeso_desktop::text::Locale;
use serde_json::{Value, json};
use tempfile::TempDir;
use url::Url;
use uuid::Uuid;

const RECORDINGS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/kaeso-cli/tests/fixtures"
);
const PATIENCE: Duration = Duration::from_secs(30);

fn events(name: &str) -> String {
    format!("{RECORDINGS}/events/{name}.jsonl")
}

fn looking(name: &str) -> String {
    format!("{RECORDINGS}/looking/{name}.json")
}

// Cargo builds the examples with the tests, in a folder above the one this test runs from.
fn stand_in() -> PathBuf {
    let program = format!("examples/stand-in{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|folder| folder.join(&program))
        .find(|program| program.is_file())
        .expect("cargo build --examples builds it")
}

struct Computer {
    folder: TempDir,
    host: Arc<Host>,
}

fn name(name: &str) -> Name {
    Name::try_from(name.to_owned()).unwrap()
}

fn set_up(install: &str) -> Task {
    Task::SetUp {
        name: name(install),
        port: None,
        local_servers: false,
    }
}

fn variables(folder: &Path, more: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    let own = std::env::vars_os().filter(|(name, _)| name != "APPDIR");
    let more = more
        .iter()
        .map(|(name, value)| ((*name).into(), (*value).into()));
    let mut vars: Vec<(OsString, OsString)> = own.chain(more).collect();
    vars.push(("KAESO_CONFIG_DIR".into(), folder.into()));
    vars
}

impl Computer {
    fn with(script: Value) -> Self {
        Self::running(stand_in(), script, &[])
    }

    fn running(program: PathBuf, mut script: Value, more: &[(&str, &str)]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let turns = script.as_object_mut().unwrap();
        turns
            .entry("check")
            .or_insert_with(|| json!([{ "play": looking("check-running") }]));
        turns
            .entry("list")
            .or_insert_with(|| json!([{ "play": looking("list-running") }]));
        std::fs::write(folder.path().join("stand-in.json"), script.to_string()).unwrap();
        let environment = clean(variables(folder.path(), more), Locale::De);
        let host = Host::new(Some(program), environment).paced(
            Duration::from_millis(5),
            Duration::from_millis(500),
            Duration::from_secs(2),
        );
        Self {
            folder,
            host: Arc::new(host),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn calls(&self, command: &str) -> Vec<Value> {
        std::fs::read_to_string(self.path(&format!("{command}.calls")))
            .unwrap_or_default()
            .lines()
            .map(|call| serde_json::from_str(call).unwrap())
            .collect()
    }

    fn view(&self) -> Value {
        serde_json::to_value(self.host.view()).unwrap()
    }

    // Runs the task and keeps what the page saw at every change.
    async fn watched(&self, task: Task) -> (Outcome, Vec<Value>) {
        let seen = Mutex::new(Vec::new());
        let job = self.host.begin(task).unwrap();
        let running = job.run(|| seen.lock().unwrap().push(self.view()));
        let outcome = tokio::time::timeout(PATIENCE, running).await.unwrap();
        (outcome, seen.into_inner().unwrap())
    }

    // Does the task and `then` once the page shows the phase.
    async fn when(&self, task: Task, phase: &str, then: impl Fn() + Send + Sync) -> Outcome {
        let install = task.name().to_string();
        let done = Mutex::new(false);
        let job = self.host.begin(task).unwrap();
        let running = job.run(|| {
            let mut done = done.lock().unwrap();
            if !*done && self.view()["work"][&install]["phase"] == phase {
                *done = true;
                then();
            }
        });
        tokio::time::timeout(PATIENCE, running).await.unwrap()
    }
}

// The program that holds the file has ended once somebody else can lock it.
async fn ended(path: PathBuf) {
    let wait = tokio::task::spawn_blocking(move || File::open(path).unwrap().lock().unwrap());
    tokio::time::timeout(PATIENCE, wait).await.unwrap().unwrap();
}

fn holds(path: &Path) -> bool {
    File::open(path).unwrap().try_lock().is_err()
}

fn steps(view: &Value) -> Vec<String> {
    view["work"]["local"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|shown| format!("{}:{}", shown["step"], shown["state"]).replace('"', ""))
        .collect()
}

#[tokio::test]
async fn a_first_install_shows_its_steps_and_ends_with_the_link_only_its_own_page_gets() {
    let computer = Computer::with(json!({ "up": [{ "play": events("first-install") }] }));
    let (outcome, seen) = computer
        .watched(Task::SetUp {
            name: name("local"),
            port: NonZeroU16::new(8080),
            local_servers: false,
        })
        .await;

    let Outcome::Done(done) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(done.created);
    let own = Url::parse("http://localhost:8080").unwrap();
    assert_eq!(
        done.setup.unwrap().at(&own).unwrap().as_str(),
        "http://localhost:8080/setup#token=first-start"
    );

    assert_eq!(
        steps(&seen[1]),
        [
            "docker:ahead",
            "release:ahead",
            "images:ahead",
            "databases:ahead",
            "gateway:ahead",
            "answer:ahead"
        ]
    );
    let amounts: Vec<String> = seen
        .iter()
        .filter_map(|view| view["work"]["local"]["steps"].get(2))
        .filter(|images| images["state"] == "running" && !images["amount"].is_null())
        .map(|images| {
            let amount = &images["amount"];
            format!("{}/{} {}", amount["done"], amount["total"], amount["unit"]).replace('"', "")
        })
        .collect();
    assert_eq!(
        amounts,
        [
            "0/3 images",
            "31457280/419430400 bytes",
            "146800640/419430400 bytes",
            "293601280/419430400 bytes",
            "419430400/419430400 bytes"
        ]
    );
    assert!(
        steps(&seen[seen.len() - 2])
            .iter()
            .all(|step| step.ends_with(":done"))
    );
    for view in &seen {
        assert!(!view.to_string().contains("token"), "{view}");
        assert!(!view.to_string().contains("/home/owner"), "{view}");
    }
    assert_eq!(computer.view()["work"], json!({}));
    assert_eq!(
        computer.calls("up")[0]["arguments"],
        json!([
            "--json",
            "--events",
            "up",
            "local",
            "--no-open",
            "--no-use",
            "--port",
            "8080"
        ])
    );
}

#[tokio::test]
async fn an_install_nobody_has_an_account_on_brings_a_link_at_every_start() {
    let computer = Computer::with(json!({ "up": [{ "play": events("start-without-account") }] }));
    let (outcome, _) = computer.watched(set_up("local")).await;
    let Outcome::Done(done) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(!done.created && done.setup.is_some());
}

#[tokio::test]
async fn stopping_and_updating_play_their_recordings_to_the_end() {
    let computer = Computer::with(json!({
        "down": [{ "play": events("down") }],
        "update": [{ "play": events("update") }],
    }));
    computer.host.look().await;
    let local = || name("local");
    let (stopped, seen) = computer.watched(Task::Stop { name: local() }).await;
    assert!(matches!(stopped, Outcome::Done(_)), "{stopped:?}");
    assert_eq!(steps(&seen[seen.len() - 2]), ["docker:done", "stop:done"]);
    let task = Task::Update {
        name: local(),
        steps_read: false,
        by_itself: false,
    };
    let (updated, seen) = computer.watched(task).await;
    let Outcome::Done(done) = updated else {
        panic!("{updated:?}")
    };
    assert_eq!(done.version.as_deref(), Some("1.4.0"));
    assert!(steps(&seen[seen.len() - 2]).contains(&"settings:done".to_owned()));
}

#[tokio::test]
async fn the_choice_about_servers_here_reaches_the_command_and_stays_for_the_next_try() {
    let refused = "{\"event\":\"failed\",\"error\":{\"reason\":\"local_servers_unreachable\"}}\n";
    let computer = Computer::with(json!({
        "up": [{ "print": refused }],
        "servers": [{ "print": refused }],
    }));
    computer.host.look().await;
    let view = computer.view();
    assert_eq!(view["check"]["local_servers"], "open");
    assert_eq!(view["installs"][0]["local_servers"], "off");

    let allowed = |install: &str| Task::SetUp {
        name: name(install),
        port: None,
        local_servers: true,
    };
    let (outcome, _) = computer.watched(allowed("new")).await;
    let Outcome::Failed(failure) = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(failure.reason, Some(Reason::LocalServersUnreachable));
    assert_eq!(computer.view()["work"]["new"]["local_servers"], true);
    computer.watched(allowed("local")).await;
    for on in [true, false] {
        let task = Task::LocalServers {
            name: name("local"),
            on,
        };
        computer.watched(task).await;
        let work = &computer.view()["work"]["local"];
        assert_eq!(work["action"], "local-servers");
        assert_eq!(work["local_servers"], on);
    }

    let words = |command: &str| {
        computer
            .calls(command)
            .into_iter()
            .map(|call| serde_json::from_value::<Vec<String>>(call["arguments"].clone()).unwrap())
            .map(|words| words.join(" "))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        words("up"),
        [
            "--json --events up new --no-open --no-use --local-servers",
            "--json --events up local --no-open --no-use",
        ],
        "one that ran already has it decided"
    );
    assert_eq!(
        words("servers"),
        [
            "--json --events --instance local local servers on",
            "--json --events --instance local local servers off",
        ]
    );
}

#[tokio::test]
async fn quitting_asks_only_for_work_that_would_stop_halfway() {
    let hello = "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n";
    let download = "{\"event\":\"hello\",\"steps\":[\"docker\",\"images\"]}\n";
    let computer = Computer::with(json!({
        "down": [{ "print": hello, "ends": "waits" }],
        "up": [{ "print": hello, "ends": "waits" }, { "print": download, "ends": "waits" }],
    }));
    let host = &computer.host;
    host.look().await;
    let start = || Task::Start {
        name: name("local"),
    };
    for (task, asked) in [
        (
            Task::Stop {
                name: name("local"),
            },
            false,
        ),
        (start(), false),
        (start(), true),
        (set_up("local"), true),
    ] {
        let job = host.begin(task.clone()).unwrap();
        job.run(|| {
            let steps = &computer.view()["work"]["local"]["steps"];
            if steps.as_array().is_some_and(|steps| !steps.is_empty()) {
                assert_eq!(!host.interruptible().is_empty(), asked, "{task:?}");
                host.cancel(&name("local"));
            }
        })
        .await;
    }
}

#[tokio::test]
async fn a_docker_that_didnt_start_is_tried_again_at_once_when_the_person_asks() {
    let refused = "{\"event\":\"failed\",\"error\":{\"reason\":\"docker_stopped\"}}\n";
    let computer = Computer::with(json!({
        "up": [{ "print": refused }, { "play": events("second-start") }],
        "check": [{ "play": looking("check-stopped") }],
    }));
    let again = || computer.host.try_now(&name("local"));
    let outcome = computer
        .when(set_up("local"), "waits-for-docker-to-run", again)
        .await;
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

#[tokio::test]
async fn copied_details_say_what_failed_without_a_token_or_the_home_folder() {
    let failed = json!({ "event": "failed", "error": {
        "message": "The settings aren't valid.",
        "hint": "See /home/ada/.config/kaeso/local/.env and http://localhost:8080/setup#token=kst-1234 (Token=abc)",
        "reason": null, "details": null,
    } });
    let computer = Computer::with(json!({ "up": [{ "print": format!("{failed}\n") }] }));
    computer.watched(set_up("local")).await;
    let details = computer
        .host
        .details(&name("local"), Some(Path::new("/home/ada")))
        .unwrap();
    assert_eq!(
        details,
        "Doing: set-up\nMessage: The settings aren't valid.\n\
         Hint: See ~/.config/kaeso/local/.env and http://localhost:8080/setup#token=… (Token=…)"
    );
    assert_eq!(computer.host.details(&name("work"), None), None);
}

#[tokio::test]
async fn the_taskbar_shows_only_a_share_that_docker_reported() {
    let computer = Computer::with(json!({ "up": [{ "play": events("first-install") }] }));
    let shares = Mutex::new(Vec::new());
    let job = computer.host.begin(set_up("local")).unwrap();
    job.run(|| shares.lock().unwrap().push(computer.host.progress()))
        .await;
    let mut shares = shares.into_inner().unwrap();
    shares.dedup();
    assert_eq!(
        shares,
        [
            Some(None),
            Some(Some(7)),
            Some(Some(35)),
            Some(Some(70)),
            Some(Some(100)),
            Some(None),
            None
        ]
    );
}

#[tokio::test]
async fn every_failure_keeps_its_reason_until_the_person_has_read_it() {
    for (recording, reason, detail) in [
        ("port-taken", Reason::PortTaken, json!({ "port": 8080 })),
        (
            "disk-full",
            Reason::DiskFull,
            json!({ "needed": 5_000_000_000_u64 }),
        ),
        (
            "did-not-start",
            Reason::DidNotStart,
            json!({ "service": "gateway" }),
        ),
        (
            "other-docker",
            Reason::OtherDocker,
            json!({
                "answers": { "engine": "colima", "context": "colima" },
                "holds": { "engine": "orbstack", "context": "orbstack" },
            }),
        ),
        (
            "steps-by-hand",
            Reason::StepsByHand,
            json!({
                "version": "2.0.0",
                "notes": "https://github.com/logicplanes/kaeso/releases/tag/v2.0.0",
            }),
        ),
    ] {
        let computer = Computer::with(json!({ "up": [{ "play": events(recording) }] }));
        let (outcome, _) = computer.watched(set_up("local")).await;
        let Outcome::Failed(failure) = outcome else {
            panic!("{recording}: {outcome:?}")
        };
        assert_eq!(failure.reason, Some(reason), "{recording}");
        let work = &computer.view()["work"]["local"];
        assert_eq!(work["phase"], "failed", "{recording}");
        assert_eq!(work["failure"]["message"], json!(failure.message));
        for (key, value) in detail.as_object().unwrap() {
            assert_eq!(&work["failure"]["details"][key], value, "{recording}");
        }
        assert!(computer.host.working().is_empty());
        computer.host.dismiss(&name("local"));
        assert_eq!(computer.view()["work"], json!({}));
    }
}

#[tokio::test]
async fn a_set_up_goes_on_by_itself_the_moment_docker_is_installed() {
    let computer = Computer::with(json!({
        "up": [{ "play": events("docker-missing") }, { "play": events("docker-started") }],
        "check": [
            { "play": looking("check-missing") },
            { "play": looking("check-missing") },
            { "play": looking("check-stopped") },
        ],
    }));
    let (outcome, seen) = computer.watched(set_up("local")).await;
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    assert!(
        seen.iter()
            .any(|view| view["work"]["local"]["phase"] == "waits-for-docker")
    );
    let said = |view: &Value| view["work"]["local"]["notes"][0]["message"].clone();
    assert_eq!(
        said(&seen[seen.len() - 2]),
        "Docker isn't running; starting Colima, which can take a minute…"
    );
    assert_eq!(computer.calls("up").len(), 2);
    assert_eq!(computer.calls("check").len(), 3);
}

#[tokio::test]
async fn a_docker_that_wouldnt_start_is_tried_again_only_once_it_runs() {
    let refused = r#"{"event":"hello","protocol":1,"steps":["docker"]}
{"event":"failed","error":{"message":"Docker isn't running.","hint":null,"reason":"docker_stopped","details":null}}
"#;
    let computer = Computer::with(json!({
        "up": [{ "print": refused }, { "play": events("second-start") }],
        "check": [
            { "play": looking("check-stopped") },
            { "play": looking("check-stopped") },
            { "play": looking("check-running") },
        ],
    }));
    let (outcome, seen) = computer.watched(set_up("local")).await;
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    assert!(
        seen.iter()
            .any(|view| view["work"]["local"]["phase"] == "waits-for-docker-to-run")
    );
    assert_eq!(computer.calls("up").len(), 2);
}

#[tokio::test]
async fn cancelling_closes_the_commands_input_and_leaves_nothing_to_read() {
    let part = std::fs::read_to_string(events("cancelled")).unwrap();
    let part: String = part
        .lines()
        .take(8)
        .map(|line| format!("{line}\n"))
        .collect();
    let computer = Computer::with(json!({ "up": [{ "print": part, "ends": "waits" }] }));
    let stop = || {
        computer.host.cancel(&name("local"));
    };
    let outcome = computer.when(set_up("local"), "working", stop).await;
    assert_eq!(outcome, Outcome::Cancelled);
    assert!(
        computer.path("up.stopped").exists(),
        "it wasn't left to stop by itself"
    );
    assert_eq!(computer.view()["work"], json!({}));
}

#[tokio::test]
async fn waiting_for_docker_can_be_cancelled() {
    let computer = Computer::with(json!({
        "up": [{ "play": events("docker-missing") }],
        "check": [{ "play": looking("check-missing") }],
    }));
    let stop = || computer.host.cancel(&name("local"));
    let outcome = computer
        .when(set_up("local"), "waits-for-docker", stop)
        .await;
    assert_eq!(outcome, Outcome::Cancelled);
    assert_eq!(computer.calls("up").len(), 1);
}

#[tokio::test]
async fn a_command_that_doesnt_stop_is_ended_with_what_it_started() {
    let computer = Computer::with(json!({ "up": [{
        "print": "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n",
        "starts": "compose.held",
        "ends": "hangs",
    }] }));
    let host = Arc::clone(&computer.host);
    let held = computer.path("up.held");
    let job = host.begin(set_up("local")).unwrap();
    let cancel = async {
        while !held.exists() || !holds(&held) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        host.cancel(&name("local"));
    };
    let both = async { tokio::join!(job.run(|| {}), cancel).0 };
    let outcome = tokio::time::timeout(PATIENCE, both).await.unwrap();
    assert_eq!(outcome, Outcome::Cancelled);
    ended(computer.path("up.held")).await;
    ended(computer.path("compose.held")).await;
}

#[tokio::test]
async fn a_docker_the_command_started_apart_outlives_it() {
    let computer = Computer::with(json!({ "up": [{
        "play": events("docker-started"),
        "starts": "docker.held",
        "outside": true,
    }] }));
    let (outcome, _) = computer.watched(set_up("local")).await;
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    assert!(holds(&computer.path("docker.held")));
    std::fs::write(computer.path("docker.leave"), "").unwrap();
    ended(computer.path("docker.held")).await;
}

#[tokio::test]
async fn nothing_stays_behind_when_the_app_crashes() {
    let computer = Computer::with(json!({ "up": [{
        "print": "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n",
        "ends": "hangs",
    }] }));
    let app = tokio::process::Command::new(stand_in())
        .arg("app-that-crashes")
        .env("KAESO_CONFIG_DIR", computer.folder.path())
        .stdin(std::process::Stdio::null())
        .status();
    let status = tokio::time::timeout(PATIENCE, app).await.unwrap().unwrap();
    assert!(!status.success());
    ended(computer.path("up.held")).await;
}

#[tokio::test]
async fn shutting_down_stops_everything_that_works() {
    let hello = "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n";
    let computer = Computer::with(json!({ "up": [{ "print": hello, "ends": "waits" }] }));
    let started = tokio::sync::Semaphore::new(0);
    let run = |install: &str| {
        let job = computer.host.begin(set_up(install)).unwrap();
        let install = install.to_owned();
        let (computer, started) = (&computer, &started);
        async move {
            job.run(|| {
                let steps = &computer.view()["work"][&install]["steps"];
                if steps.as_array().is_some_and(|steps| !steps.is_empty()) {
                    started.add_permits(1);
                }
            })
            .await
        }
    };
    let quit = async {
        let _both = started.acquire_many(2).await.unwrap();
        assert!(computer.host.shut_down().await);
        assert!(computer.host.working().is_empty());
    };
    let all = async { tokio::join!(run("local"), run("work"), quit) };
    let (one, two, ()) = tokio::time::timeout(PATIENCE, all).await.unwrap();
    assert_eq!((one, two), (Outcome::Cancelled, Outcome::Cancelled));
    assert!(computer.path("up.stopped").exists());
}

#[tokio::test]
async fn an_install_has_one_thing_happening_at_a_time_and_only_one_the_app_knows() {
    let hello = "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n";
    let computer = Computer::with(json!({
        "up": [{ "print": hello, "ends": "waits" }],
        "remove": [{ "play": events("remove") }],
    }));
    let host = &computer.host;
    let stop = Task::Stop {
        name: name("local"),
    };
    assert_eq!(host.begin(stop.clone()).err(), Some(Refusal::Unknown));
    assert!(host.look().await);
    assert!(!host.look().await);

    let job = host.begin(set_up("local")).unwrap();
    assert_eq!(host.begin(stop).err(), Some(Refusal::Busy));
    host.cancel(&name("local"));
    assert_eq!(job.run(|| {}).await, Outcome::Cancelled);

    let remove = Task::Remove { name: name("work") };
    let (outcome, _) = computer.watched(remove).await;
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

#[tokio::test]
async fn a_look_reads_docker_and_the_installs() {
    let computer = Computer::with(json!({
        "check": [{ "play": looking("check-stopped") }],
        "list": [{ "play": looking("list-docker-stopped") }],
    }));
    let host = &computer.host;
    let (one, two) = tokio::join!(host.look(), host.look());
    assert!(one != two, "one look answers both");
    assert_eq!(computer.calls("list").len(), 1);

    let view = computer.view();
    assert_eq!(view["check"]["docker"], json!(DockerState::Stopped));
    assert_eq!(view["check"]["problems"][0]["reason"], "docker_stopped");
    let work = host.install(&name("work")).unwrap();
    assert_eq!(work.state, InstallState::Unknown);
    assert_eq!(work.update.as_deref(), Some("1.4.0"));
    assert_eq!(work.url.as_str(), "http://localhost:8081/");
}

#[tokio::test]
async fn nothing_of_an_appimage_reaches_the_command_and_it_speaks_the_apps_language() {
    let computer = Computer::running(
        stand_in(),
        json!({}),
        &[
            ("APPDIR", "/tmp/.mount_Kaeso"),
            ("APPIMAGE", "/home/ada/Kaeso.AppImage"),
            ("GTK_PATH", "/tmp/.mount_Kaeso/usr/lib/gtk-3.0"),
            ("KAESO_INSTANCE", "work"),
        ],
    );
    computer.host.look().await;
    let call = &computer.calls("list")[0];
    let variables = call["variables"].as_array().unwrap();
    for gone in ["APPDIR", "APPIMAGE", "GTK_PATH", "KAESO_INSTANCE"] {
        assert!(!variables.contains(&json!(gone)), "{gone}");
    }
    assert_eq!(call["language"], "de");
    assert_ne!(call["folder"], json!(std::env::current_dir().unwrap()));
}

#[tokio::test]
async fn a_command_that_ends_without_a_word_or_isnt_there_is_a_failure() {
    let computer = Computer::with(json!({ "up": [{ "print": "thread panicked\n" }] }));
    let (outcome, _) = computer.watched(set_up("local")).await;
    assert_eq!(outcome, Outcome::Failed(Failure::default()));

    let gone = Computer::running(PathBuf::from("/nowhere/kaeso"), json!({}), &[]);
    let (outcome, _) = gone.watched(set_up("local")).await;
    assert_eq!(outcome, Outcome::Failed(Failure::default()));

    let without = Arc::new(Host::new(None, Vec::new()));
    assert_eq!(
        without.begin(set_up("local")).err(),
        Some(Refusal::Unavailable)
    );
    assert!(!without.look().await);
}

#[tokio::test]
async fn the_log_comes_in_batches_and_another_one_takes_its_place() {
    let lines: String = (0..1200)
        .map(|n| format!("{{\"service\":\"gateway\",\"line\":\"line {n}\"}}\n"))
        .collect();
    let computer = Computer::with(json!({
        "logs": [{ "print": lines, "ends": "hangs" }, { "print": "{\"service\":\"postgres\",\"line\":\"ready\"}\n" }],
    }));
    let host = &computer.host;
    let follow = |service: &str, send: Box<dyn Fn(usize, String) + Send + Sync>| {
        host.follow(
            name("local"),
            Some(name(service)),
            || true,
            move |lines| {
                send(lines.len(), lines.last().unwrap().line.clone());
                std::future::ready(())
            },
        )
    };
    assert_eq!(
        follow("gateway", Box::new(|_, _| {})).await,
        Err(Refusal::Unknown)
    );
    host.look().await;

    let all = Arc::new(tokio::sync::Semaphore::new(0));
    let batches = Arc::new(Mutex::new(Vec::new()));
    let gateway = follow("gateway", {
        let (all, batches) = (Arc::clone(&all), Arc::clone(&batches));
        Box::new(move |count, last| {
            all.add_permits(count);
            batches.lock().unwrap().push((count, last));
        })
    });
    let postgres = async {
        let _read = all.acquire_many(1200).await.unwrap();
        follow("postgres", Box::new(|_, last| assert_eq!(last, "ready"))).await
    };
    let both = async { tokio::join!(gateway, postgres) };
    let ends = tokio::time::timeout(PATIENCE, both).await.unwrap();
    assert_eq!(ends, (Ok(()), Ok(())));
    let batches = batches.lock().unwrap();
    assert!(batches.len() < 20 && batches.iter().all(|(count, _)| *count <= 500));
    assert_eq!(batches.last().unwrap().1, "line 1199");
}

#[tokio::test]
async fn a_log_waits_for_its_reader_and_ends_with_its_window() {
    let line = |n: usize| format!("{{\"service\":\"gateway\",\"line\":\"line {n}\"}}\n");
    let all: String = (0..2000).map(line).collect();
    let computer = Computer::with(json!({ "logs": [{ "print": all, "ends": "hangs" }] }));
    let host = &computer.host;
    host.look().await;

    let (got, read) = (Arc::new(Mutex::new(0)), tokio::sync::Semaphore::new(1));
    let took = Arc::clone(&got);
    let follow = host.follow(
        name("local"),
        None,
        || true,
        |lines| {
            *took.lock().unwrap() += lines.len();
            async { read.acquire().await.unwrap().forget() }
        },
    );
    let window = async {
        ended_with(|| *got.lock().unwrap() == 1000).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(*got.lock().unwrap(), 1000, "nobody read the second batch");
        host.stop_log(&name("local"));
    };
    let (followed, ()) = tokio::time::timeout(PATIENCE, async { tokio::join!(follow, window) })
        .await
        .unwrap();
    assert_eq!(followed, Ok(()));

    let gone = host.follow(name("local"), None, || false, |_| std::future::ready(()));
    assert_eq!(gone.await, Ok(()));
    assert_eq!(
        computer.calls("logs").len(),
        1,
        "a window that is gone starts nothing"
    );
}

async fn ended_with(holds: impl Fn() -> bool) {
    let until = async {
        while !holds() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(PATIENCE, until).await.unwrap();
}

fn running(step: &str) -> String {
    let steps = ["docker", "release", "images", "databases"];
    let mut said = json!({ "event": "hello", "steps": steps }).to_string();
    for one in steps {
        let state = if one == step { "running" } else { "done" };
        said += &format!(
            "\n{}",
            json!({ "event": "step", "step": one, "state": state })
        );
        if one == step {
            break;
        }
    }
    said + "\n"
}

#[tokio::test]
async fn quitting_waits_for_what_must_not_stop_halfway_and_says_when_that_takes_too_long() {
    let local = || name("local");
    let update = |by_itself| Task::Update {
        name: local(),
        steps_read: false,
        by_itself,
    };
    let remove = Task::Remove { name: local() };
    for (task, step, asked, stops) in [
        (Task::Stop { name: local() }, "databases", false, false),
        (Task::Restart { name: local() }, "databases", false, false),
        (remove, "databases", false, false),
        (update(false), "images", true, true),
        (update(false), "databases", false, false),
        (update(true), "images", false, true),
        (update(true), "databases", false, false),
    ] {
        let turn = json!([{ "print": running(step), "ends": "waits" }]);
        let computer = Computer::with(json!({
            "down": turn, "restart": turn, "remove": turn, "update": turn,
        }));
        let host = &computer.host;
        host.look().await;
        let job = host.begin(task.clone()).unwrap();
        let what = format!("{task:?} at {step}");
        let quit = async {
            let at = || {
                let steps = computer.view()["work"]["local"]["steps"].clone();
                let steps = steps.as_array().cloned().unwrap_or_default();
                steps
                    .iter()
                    .any(|shown| shown["step"] == step && shown["state"] == "running")
            };
            ended_with(at).await;
            assert_eq!(!host.interruptible().is_empty(), asked, "{what}");
            assert_eq!(host.shut_down().await, stops, "{what}");
            assert_eq!(host.working().is_empty(), stops, "{what}");
        };
        let ends = async {
            if stops {
                return Some(tokio::join!(job.run(|| {}), quit).0);
            }
            tokio::select! {
                outcome = job.run(|| {}) => Some(outcome),
                () = quit => None,
            }
        };
        let outcome = tokio::time::timeout(PATIENCE, ends).await.unwrap();
        assert_eq!(outcome, stops.then_some(Outcome::Cancelled), "{what}");
    }
}

#[tokio::test]
async fn only_the_install_that_was_asked_about_is_the_same_one() {
    let running = json!({ "play": looking("list-running") });
    let computer = Computer::with(json!({ "list": [
        running, running, running, running, { "print": "no answer" },
    ] }));
    let host = &computer.host;
    let local = name("local");
    let id = |n| Uuid::parse_str(&format!("01920000-0000-7000-8000-00000000000{n}")).ok();
    let same = |address, instance| host.is_still(&local, address, instance);
    assert_eq!(same("http://localhost:8080", id(1)).await, Some(true));
    assert_eq!(same("http://localhost:8081", id(1)).await, Some(false));
    assert_eq!(same("http://localhost:8080", id(2)).await, Some(false));
    assert_eq!(same("http://localhost:8080", None).await, Some(false));
    assert_eq!(
        same("http://localhost:8080", id(1)).await,
        None,
        "nobody knows"
    );
}

#[tokio::test]
async fn a_look_after_something_was_done_is_a_new_one() {
    let computer = Computer::with(json!({}));
    let host = &computer.host;
    tokio::join!(host.look(), host.look_anew());
    assert_eq!(computer.calls("list").len(), 2);
    tokio::join!(host.look_anew(), host.look(), host.look());
    assert_eq!(computer.calls("list").len(), 3);
}

#[tokio::test]
async fn quitting_stops_a_start_that_only_waits_for_docker_and_asks_nobody() {
    let computer = Computer::with(json!({
        "up": [{ "print": "{\"event\":\"failed\",\"error\":{\"reason\":\"docker_stopped\"}}\n" }],
        "check": [{ "play": looking("check-stopped") }],
    }));
    let host = &computer.host;
    host.look().await;
    let start = Task::Start {
        name: name("local"),
    };
    let job = host.begin(start).unwrap();
    let quit = async {
        ended_with(|| computer.view()["work"]["local"]["phase"] == "waits-for-docker-to-run").await;
        assert!(host.interruptible().is_empty());
        assert!(host.shut_down().await);
    };
    let both = async { tokio::join!(job.run(|| {}), quit) };
    let (outcome, ()) = tokio::time::timeout(PATIENCE, both).await.unwrap();
    assert_eq!(outcome, Outcome::Cancelled);
    assert_eq!(computer.calls("up")[0]["arguments"][3], "local");
}

#[tokio::test]
async fn a_command_that_is_gone_ends_its_work_although_somebody_holds_its_output() {
    let hello = "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n";
    let turn =
        json!([{ "print": hello, "starts": "outsider.held", "outside": true, "inherits": true }]);
    let computer = Computer::with(json!({ "up": turn }));
    let (outcome, _) = computer.watched(set_up("local")).await;
    assert_eq!(outcome, Outcome::Failed(Failure::default()));
    std::fs::write(computer.path("outsider.leave"), "").unwrap();
}

#[test]
fn the_command_is_found_where_each_package_puts_it() {
    let root = tempfile::tempdir().unwrap();
    let resources = root.path().join("usr/lib/Kaeso");
    let program = format!("kaeso{}", std::env::consts::EXE_SUFFIX);
    let put = |folder: PathBuf| {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(&program), "").unwrap();
    };
    std::fs::create_dir_all(&resources).unwrap();
    put(root.path().join("usr/bin"));
    assert_eq!(carried(&resources, false), None);
    assert_eq!(carried(&resources, true), None);
    put(resources.join("command"));
    assert_eq!(
        carried(&resources, false),
        Some(resources.join("command").join(&program))
    );
    assert_eq!(carried(&resources, true), None);
    put(root.path().join("usr/share/Kaeso/command"));
    assert!(carried(&resources, true).unwrap().is_file());
}

// What an update of the app does to the command, on Windows too, where a running program's file can be renamed but not
// written over.
#[tokio::test]
async fn a_newer_command_takes_the_place_of_one_that_runs() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder
        .path()
        .join(format!("kaeso{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(stand_in(), &program).unwrap();
    let hello = "{\"event\":\"hello\",\"steps\":[\"docker\"]}\n";
    let script = json!({ "up": [{ "print": hello, "ends": "waits" }] });
    let computer = Computer::running(program.clone(), script, &[]);
    let replaced = || {
        std::fs::rename(&program, program.with_extension("old")).unwrap();
        std::fs::copy(stand_in(), &program).unwrap();
        computer.host.cancel(&name("local"));
    };
    let job = computer.host.begin(set_up("local")).unwrap();
    let once = Mutex::new(false);
    let running = job.run(|| {
        let mut once = once.lock().unwrap();
        if !*once && !steps_of(&computer).is_empty() {
            *once = true;
            replaced();
        }
    });
    let outcome = tokio::time::timeout(PATIENCE, running).await.unwrap();
    assert_eq!(outcome, Outcome::Cancelled);
    assert!(computer.host.look().await);
}

fn steps_of(computer: &Computer) -> Vec<Value> {
    computer.view()["work"]["local"]["steps"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

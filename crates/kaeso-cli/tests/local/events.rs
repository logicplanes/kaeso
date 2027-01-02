use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use super::{Machine, free_port, program};

// The apps' tests read the same files, so what kaeso prints can't drift from what they expect.
fn recording(name: &str) -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/events")
        .join(format!("{name}.jsonl"));
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn is_a_number(event: &Value) -> bool {
    event.get("unit").is_some()
}

// What a reader that knows protocol 1 makes of a stream: it skips what it doesn't know.
#[derive(Debug, Default, PartialEq)]
struct Read {
    expected: Vec<String>,
    running: Option<String>,
    done: Vec<String>,
    notes: Vec<Value>,
    end: Option<Value>,
}

const STEPS: [&str; 9] = [
    "docker",
    "release",
    "images",
    "settings",
    "databases",
    "gateway",
    "answer",
    "stop",
    "delete",
];

fn read(events: &[Value]) -> Read {
    let mut read = Read::default();
    let text = |event: &Value, key: &str| event[key].as_str().unwrap_or_default().to_owned();
    for (at, event) in events.iter().enumerate() {
        assert!(read.end.is_none(), "something came after the end: {event}");
        match event["event"].as_str().unwrap() {
            "hello" => {
                assert_eq!(at, 0, "hello comes first, and once");
                assert_eq!(event["protocol"], 1);
                let steps = event["steps"].as_array().unwrap();
                read.expected = steps
                    .iter()
                    .map(|s| s.as_str().unwrap().to_owned())
                    .collect();
            }
            _ if at == 0 => panic!("hello is missing: {event}"),
            "step" => {
                let step = text(event, "step");
                if !STEPS.contains(&step.as_str()) {
                    continue;
                }
                if event["state"] == "done" {
                    assert_eq!(read.running.take(), Some(step.clone()));
                    read.done.push(step);
                } else if read.running.as_ref() != Some(&step) {
                    assert_eq!(read.running, None, "{step} began before the last one ended");
                    assert!(!read.done.contains(&step), "{step} came twice");
                    read.running = Some(step);
                } else {
                    assert!(event["done"].as_u64() <= event["total"].as_u64(), "{event}");
                }
            }
            "note" => read.notes.push(event.clone()),
            "done" => {
                assert_eq!(read.running, None, "every step ended");
                read.end = Some(event["data"].clone());
            }
            "failed" => read.end = Some(event["error"].clone()),
            _ => {}
        }
    }
    let places: Vec<usize> = read
        .done
        .iter()
        .chain(&read.running)
        .map(|step| STEPS.iter().position(|s| s == step).unwrap())
        .collect();
    assert!(places.is_sorted(), "{:?}", read.done);
    assert!(read.end.is_some(), "the end is missing");
    read
}

#[derive(Clone, Copy)]
enum Until {
    End,
    // Closes standard input once that many numbers came.
    Number(usize),
    Step(&'static str),
    Signal(&'static str, &'static str),
}

struct Watched {
    code: i32,
    events: Vec<Value>,
    err: String,
}

// Watches the command as an app does. A script of the stand-in for Docker goes on to its next part
// once the numbers of the one before have been seen.
async fn watch(machine: &Machine, mut command: Command, until: Until) -> Watched {
    let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
    let id = child.id().unwrap();
    let mut input = child.stdin.take();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let (mut events, mut numbers) = (Vec::new(), 0);
    let read = async {
        while let Some(line) = lines.next_line().await.unwrap() {
            let event: Value =
                serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON: {line}"));
            if is_a_number(&event) {
                numbers += 1;
            }
            let step_runs = |wanted: &str| event["step"] == wanted && event["state"] == "running";
            match until {
                Until::Number(at) if at == numbers => drop(input.take()),
                Until::Step(step) if step_runs(step) => drop(input.take()),
                Until::Signal(signal, step) if step_runs(step) => {
                    std::process::Command::new("kill")
                        .args([signal, &id.to_string()])
                        .status()
                        .unwrap();
                }
                _ if is_a_number(&event) => machine.set(&format!("seen-{numbers}"), ""),
                _ => {}
            }
            events.push(event);
        }
    };
    tokio::time::timeout(Duration::from_secs(120), read)
        .await
        .unwrap();
    let output = child.wait_with_output().await.unwrap();
    Watched {
        code: output.status.code().unwrap(),
        events,
        err: String::from_utf8(output.stderr).unwrap(),
    }
}

// Everything the command told until it ended by itself.
pub(super) async fn told(machine: &Machine, args: &[&str]) -> Vec<Value> {
    watch(machine, events(machine, args), Until::End)
        .await
        .events
}

fn after(seen: usize) -> String {
    format!("until [ -f \"$state/seen-{seen}\" ]; do sleep 0.02; done\n")
}

const MB: u64 = 1024 * 1024;

// A download as Compose 2.40 reports it: two images are there but for one layer each that Docker
// has already, and the third is one layer that comes in pieces.
fn downloads(pieces: &[u64]) -> String {
    let mut script = String::from("cat >&2 <<'END'\n");
    for service in ["postgres", "gateway", "caddy"] {
        script.push_str(&format!("{{\"id\":\"{service}\",\"text\":\"Pulling\"}}\n"));
    }
    for layer in ["aaaaaaaaaaaa", "cccccccccccc"] {
        script.push_str(&format!(
            "{{\"id\":\"{layer}\",\"text\":\"Already exists\",\"percent\":100}}\n"
        ));
    }
    script.push_str("END\n");
    for (at, piece) in pieces.iter().enumerate() {
        if at > 0 {
            script.push_str(&after(at + 1));
        }
        script.push_str(&format!(
            "echo '{{\"id\":\"bbbbbbbbbbbb\",\"parent_id\":\"gateway\",\"text\":\"Downloading\",\"current\":{},\"total\":{}}}' >&2\n",
            piece * MB,
            400 * MB
        ));
    }
    script.push_str(&after(pieces.len() + 1));
    script
}

const PULLED: &str = "for service in postgres gateway caddy; do echo '{\"id\":\"'$service'\",\"text\":\"Pulled\"}' >&2; done\n";
const FULL: &str = "echo '{\"error\":true,\"message\":\"failed to register layer: write /usr/bin/clickhouse: no space left on device\"}' >&2; exit 1\n";

fn registry_answers(machine: &Machine) {
    for (image, layer, size) in [
        ("kaeso-console", 'a', 7 * MB),
        ("kaeso-gateway", 'b', 400 * MB),
        ("postgres", 'c', 9 * MB),
    ] {
        let digest = format!("sha256:{}", String::from(layer).repeat(64));
        let manifest =
            json!({ "schemaVersion": 2, "layers": [{ "digest": digest, "size": size }] });
        machine.set(&format!("manifest-{image}"), &manifest.to_string());
    }
    machine.set("at-manifest", &after(1));
}

// The recordings name the same port, folder and versions on every machine.
fn as_recorded(machine: &Machine, port: u16, events: &[Value]) -> Vec<Value> {
    let config = machine.config.display().to_string();
    let id = std::fs::read(machine.config.join("instances.json"))
        .ok()
        .and_then(|list| serde_json::from_slice::<Value>(&list).ok())
        .and_then(|list| list["instances"][0]["id"].as_str().map(str::to_owned));
    events
        .iter()
        .map(|event| {
            let mut event = event.clone();
            if event["event"] == "hello" {
                assert_eq!(event["version"], env!("CARGO_PKG_VERSION"));
                event["version"] = json!("1.4.0");
            }
            let mut text = event
                .to_string()
                .replace(&port.to_string(), "8080")
                .replace(&config, "/home/owner/.config/kaeso");
            if let Some(id) = &id {
                text = text.replace(id, "01920000-0000-7000-8000-000000000001");
            }
            serde_json::from_str(&text).unwrap()
        })
        .collect()
}

fn matches_its_recording(name: &str, machine: &Machine, port: u16, watched: &Watched) {
    let events = as_recorded(machine, port, &watched.events);
    let recorded = recording(name);
    for (at, event) in recorded.iter().enumerate() {
        assert_eq!(events.get(at), Some(event), "{name}, line {}", at + 1);
    }
    assert_eq!(events.len(), recorded.len(), "{name}: {:?}", events.last());
    assert_eq!(watched.err, "", "{name}: everything stands in the stream");
    read(&events);
}

pub(super) fn events(machine: &Machine, args: &[&str]) -> Command {
    let mut all = vec!["--json", "--events"];
    all.extend(args);
    machine.command(&all)
}

async fn installed(name: &str, version: &str) -> (Machine, u16) {
    let machine = Machine::new(name).await;
    let port = free_port();
    let up = machine
        .run(&[
            "up",
            "--port",
            &port.to_string(),
            "--version",
            version,
            "--no-updater",
        ])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    (machine, port)
}

#[tokio::test]
async fn a_first_install_goes_step_by_step_with_true_numbers() {
    let machine = Machine::new("events-first").await;
    let port = free_port();
    registry_answers(&machine);
    machine.set("at-pull", &(downloads(&[30, 140, 280, 400]) + PULLED));
    let up = events(
        &machine,
        &["up", "--port", &port.to_string(), "--no-updater"],
    );
    let watched = watch(&machine, up, Until::End).await;
    assert_eq!(watched.code, 0);
    matches_its_recording("first-install", &machine, port, &watched);
}

#[tokio::test]
async fn a_second_start_has_fewer_steps_and_no_setup_link() {
    let (machine, port) = installed("events-second", "1.4.0").await;
    machine.set("set-up", "");
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(watched.code, 0);
    matches_its_recording("second-start", &machine, port, &watched);
}

// Somebody who closed the app before the first account was made gets in with the next start.
#[tokio::test]
async fn a_start_without_an_account_gives_the_setup_link_again() {
    let (machine, port) = installed("events-account", "1.4.0").await;
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(watched.code, 0);
    matches_its_recording("start-without-account", &machine, port, &watched);

    machine.set("no-link", "");
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(watched.code, 0, "the install runs all the same");
    let read = read(&watched.events);
    assert_eq!(
        read.notes[0]["message"],
        "Kaeso \"local\" didn't say whether it still needs its first user."
    );
    assert_eq!(read.end.unwrap()["setup_url"], Value::Null);
}

#[tokio::test]
async fn an_update_also_checks_the_settings() {
    let (machine, port) = installed("events-update", "1.3.0").await;
    registry_answers(&machine);
    machine.set("at-pull", &(downloads(&[30, 140, 280, 400]) + PULLED));
    let watched = watch(&machine, events(&machine, &["update"]), Until::End).await;
    assert_eq!(watched.code, 0);
    matches_its_recording("update", &machine, port, &watched);
    let by_hand = events(&machine, &["update", "--version", "2.0.0"]);
    let watched = watch(&machine, by_hand, Until::End).await;
    assert_eq!(watched.code, 11);
    matches_its_recording("steps-by-hand", &machine, port, &watched);
}

#[tokio::test]
async fn a_stopped_docker_is_started_and_a_missing_one_named() {
    let (machine, port) = installed("events-docker", "1.4.0").await;
    machine.set("set-up", "");
    machine.set("stopped", "");
    machine.set(
        "context",
        "colima\tunix:///home/owner/.colima/default/docker.sock\n",
    );
    program(&machine.fake, "colima", "rm -f \"$state/stopped\"\n");
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(watched.code, 0);
    matches_its_recording("docker-started", &machine, port, &watched);
    assert_eq!(machine.programs(), ["colima start"]);

    let machine = Machine::new("events-missing").await;
    let mut up = events(&machine, &["up", "--port", &port.to_string()]);
    up.env("PATH", "/nowhere");
    let mut watched = watch(&machine, up, Until::End).await;
    assert_eq!(watched.code, 1);
    if !cfg!(target_os = "linux") {
        let hint = recording("docker-missing")[2]["error"]["hint"].clone();
        watched.events[2]["error"]["hint"] = hint;
    }
    matches_its_recording("docker-missing", &machine, port, &watched);
}

#[tokio::test]
async fn a_taken_port_a_full_disk_and_a_gateway_that_breaks_each_give_their_reason() {
    let machine = Machine::new("events-trouble").await;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let up = events(&machine, &["up", "--port", &port.to_string()]);
    let watched = watch(&machine, up, Until::End).await;
    assert_eq!(watched.code, 7);
    matches_its_recording("port-taken", &machine, port, &watched);

    let port = free_port();
    registry_answers(&machine);
    machine.set("at-pull", &(downloads(&[30, 140]) + FULL));
    let up = events(
        &machine,
        &["up", "--port", &port.to_string(), "--no-updater"],
    );
    let watched = watch(&machine, up, Until::End).await;
    assert_eq!(watched.code, 1);
    matches_its_recording("disk-full", &machine, port, &watched);

    let (machine, port) = installed("events-breaks", "1.4.0").await;
    machine.set("unhealthy", "");
    machine.set(
        "up-fails",
        "dependency failed to start: container kaeso-local-gateway-1 is unhealthy\n",
    );
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(watched.code, 1);
    matches_its_recording("did-not-start", &machine, port, &watched);
}

#[tokio::test]
async fn an_install_whose_data_is_in_another_docker_names_both() {
    let machine = Machine::new("events-other").await;
    let port = free_port();
    machine.set(
        "context",
        "orbstack\tunix:///Users/owner/.orbstack/run/docker.sock\n",
    );
    let up = machine
        .run(&["up", "--port", &port.to_string(), "--no-updater"])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    machine.set("id", "engine-2\n");
    machine.set(
        "context",
        "colima\tunix:///Users/owner/.colima/default/docker.sock\n",
    );
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(watched.code, 7);
    matches_its_recording("other-docker", &machine, port, &watched);
}

#[tokio::test]
async fn a_cancelled_download_goes_on_with_the_next_start() {
    let machine = Machine::new("events-cancelled").await;
    let port = free_port();
    registry_answers(&machine);
    machine.set("at-pull", &(downloads(&[30, 140]) + "sleep 600\n"));
    let up = events(
        &machine,
        &["up", "--port", &port.to_string(), "--no-updater"],
    );
    let watched = watch(&machine, up, Until::Number(3)).await;
    assert_eq!(watched.code, 11);
    matches_its_recording("cancelled", &machine, port, &watched);

    std::fs::remove_file(machine.fake.join("at-pull")).unwrap();
    let again = watch(&machine, events(&machine, &["up"]), Until::End).await;
    assert_eq!(again.code, 0);
    let read = read(&again.events);
    assert_eq!(
        read.expected,
        ["docker", "images", "databases", "gateway", "answer"]
    );
    assert_eq!(read.done, read.expected);
    let end = read.end.unwrap();
    assert_eq!(
        end["setup_url"],
        format!("http://localhost:{port}/setup#token=first-start")
    );
}

#[tokio::test]
async fn stopping_and_deleting_are_a_step_each() {
    let (machine, port) = installed("events-down", "1.4.0").await;
    let down = watch(&machine, events(&machine, &["down"]), Until::End).await;
    assert_eq!(down.code, 0);
    matches_its_recording("down", &machine, port, &down);
    let list = std::fs::read(machine.config.join("instances.json")).unwrap();
    let remove = events(&machine, &["local", "remove", "local", "--yes"]);
    let removed = watch(&machine, remove, Until::End).await;
    assert_eq!(removed.code, 0);
    std::fs::write(machine.config.join("instances.json"), list).unwrap();
    matches_its_recording("remove", &machine, port, &removed);
}

// Each script waits where the step does its work, and says which process that is.
pub(super) const WAITS: &str = "echo $$ >\"$state/waits\"\nsleep 600\n";

#[tokio::test]
async fn cancelling_works_at_every_step_and_leaves_no_half_install() {
    for (step, hook) in [
        ("docker", "at-info"),
        ("images", "at-pull"),
        ("databases", "at-up"),
        ("settings", "at-settings"),
        ("stop", "at-down"),
        ("delete", "at-down"),
    ] {
        let (machine, _) = installed(&format!("cancel-{step}"), "1.3.0").await;
        machine.set(hook, WAITS);
        let args: &[&str] = match step {
            "settings" | "images" => &["update"],
            "stop" => &["down"],
            "delete" => &["local", "remove", "--yes"],
            _ => &["up"],
        };
        let before = machine.file("local", "compose.yaml");
        let mut command = events(&machine, args);
        command.stdin(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let waits = machine.fake.join("waits");
        while std::fs::read_to_string(&waits)
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        drop(child.stdin.take());
        let ended = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
            .await
            .unwrap_or_else(|_| panic!("{step} goes on after it was cancelled"))
            .unwrap();
        let events: Vec<Value> = String::from_utf8(ended.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let read = read(&events);
        let end = read.end.unwrap();
        assert_eq!(end["reason"], "cancelled", "{step}: {end}");
        assert_eq!(end["code"], "cancelled");
        assert_eq!(ended.status.code(), Some(11), "{step}");
        let process = std::fs::read_to_string(&waits).unwrap();
        for _ in 0..500 {
            if !runs(process.trim()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!runs(process.trim()), "Docker still works at {step}");

        std::fs::remove_file(machine.fake.join(hook)).unwrap();
        if matches!(step, "images" | "settings") {
            assert_eq!(machine.file("local", "compose.yaml"), before);
        }
        let up = machine.run(&["up"]).await;
        assert_eq!(up.code, 0, "{step}: {}", up.err);
    }
}

// The gateway can't read a master key that isn't its user's yet.
#[tokio::test]
async fn a_master_key_that_was_cut_off_is_made_again() {
    let machine = Machine::new("cancel-key").await;
    let port = free_port().to_string();
    machine.set("at-own", WAITS);
    let mut up = events(&machine, &["up", "--port", &port, "--no-updater"]);
    let mut child = up.stdin(Stdio::piped()).spawn().unwrap();
    // tokio closes what is left in the child before it waits, and that cancels the command.
    let input = child.stdin.take();
    let waits = machine.fake.join("waits");
    if cfg!(target_os = "macos") {
        assert_eq!(child.wait().await.unwrap().code(), Some(0));
        drop(input);
        return;
    }
    while !waits.exists() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    drop(input);
    assert_eq!(child.wait().await.unwrap().code(), Some(11));
    assert!(!machine.install("local").join("master-keys").exists());
    std::fs::remove_file(machine.fake.join("at-own")).unwrap();
    let again = machine.run(&["up"]).await;
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(machine.install("local").join("master-keys").exists());
}

pub(super) fn runs(process: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", process])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[tokio::test]
async fn a_signal_cancels_like_closed_input() {
    for signal in ["-INT", "-TERM"] {
        let (machine, _) = installed(&format!("cancel{signal}"), "1.4.0").await;
        machine.set(
            "at-up",
            "echo ' Container kaeso-local-postgres-1  Starting ' >&2\nsleep 600\n",
        );
        let until = Until::Signal(signal, "databases");
        let watched = watch(&machine, events(&machine, &["up"]), until).await;
        assert_eq!(watched.code, 11);
        assert_eq!(read(&watched.events).end.unwrap()["reason"], "cancelled");
    }
}

#[tokio::test]
async fn an_answer_that_never_comes_can_be_cancelled_too() {
    let (machine, _) = installed("events-answer", "1.4.0").await;
    machine.set("at-up", "touch \"$state/flag\"\n");
    let watched = watch(&machine, events(&machine, &["up"]), Until::Step("answer")).await;
    let read = read(&watched.events);
    assert_eq!(read.running.as_deref(), Some("answer"));
    assert_eq!(read.end.unwrap()["reason"], "cancelled");
}

#[tokio::test]
async fn images_somebody_deleted_are_a_step_of_a_later_start() {
    let (machine, _) = installed("events-pruned", "1.4.0").await;
    machine.set(
        "at-up",
        "case \"$*\" in *--no-deps*) ;; *) printf ' postgres Pulling \\n postgres Pulled \\n Container kaeso-local-postgres-1  Creating \\n' >&2 ;; esac\n",
    );
    let watched = watch(&machine, events(&machine, &["up"]), Until::End).await;
    let read = read(&watched.events);
    assert_eq!(
        read.done,
        ["docker", "images", "databases", "gateway", "answer"]
    );
    assert_eq!(read.expected, ["docker", "databases", "gateway", "answer"]);
}

#[tokio::test]
async fn what_deserves_attention_is_a_note() {
    let machine = Machine::new("events-notes").await;
    machine.set("engine-version", "27.5.1\n");
    machine.set("memory", "2000000000");
    let port = free_port().to_string();
    let up = events(&machine, &["up", "--port", &port, "--no-updater"]);
    let watched = watch(&machine, up, Until::End).await;
    assert_eq!(watched.code, 0);
    let notes = read(&watched.events).notes;
    assert_eq!(
        notes[0],
        json!({
            "event": "note", "reason": "memory_low",
            "message": "Docker has 2000 MB of memory, and Kaeso needs 4 GB.",
            "hint": "Give Docker more if a service runs out of memory.",
            "details": { "memory": 2_000_000_000_u64 },
        })
    );
    if !cfg!(target_os = "macos") {
        assert_eq!(notes[1]["reason"], "docker_old");
        assert_eq!(notes[1]["details"], json!({ "version": "27.5.1" }));
    }
}

#[tokio::test]
async fn every_refusal_has_its_reason() {
    let (machine, _) = installed("events-reasons", "1.4.0").await;
    let refused = async |args: &[&str]| -> Value {
        let watched = watch(&machine, events(&machine, args), Until::End).await;
        assert_ne!(watched.code, 0);
        read(&watched.events).end.unwrap()
    };
    let reason = async |args: &[&str]| -> Value { refused(args).await["reason"].clone() };

    assert_eq!(reason(&["up", "Not a name"]).await, "name_invalid");
    let unknown = refused(&["update", "--version", "9.9.9"]).await;
    assert_eq!(unknown["reason"], "release_unknown");
    assert_eq!(unknown["details"], json!({ "version": "9.9.9" }));
    let back = refused(&["update", "--version", "1.3.0"]).await;
    assert_eq!(back["reason"], "never_back");
    assert_eq!(
        back["details"],
        json!({ "installed": "1.4.0", "version": "1.3.0" })
    );
    assert_eq!(reason(&["restart", "redis"]).await, Value::Null);
    assert_eq!(reason(&["up", "--port", "none"]).await, Value::Null);

    machine.set("compose-version", "2.20.1\n");
    assert_eq!(reason(&["up"]).await, "compose_old");
    machine.set("compose-version", "\n");
    assert_eq!(reason(&["up"]).await, "compose_missing");
    std::fs::remove_file(machine.fake.join("compose-version")).unwrap();

    machine.set(
        "pull-fails",
        "toomanyrequests: You have reached your pull rate limit.\n",
    );
    let port = free_port().to_string();
    let limited = refused(&["up", "other", "--port", &port]).await;
    assert_eq!(limited["reason"], "image_unreachable");
    assert_eq!(limited["code"], "rate_limited");

    let mut command = events(&machine, &["update"]);
    command.env("KAESO_RELEASES_URL", "http://127.0.0.1:9");
    let away = watch(&machine, command, Until::End).await;
    let read = read(&away.events);
    assert_eq!(read.running.as_deref(), Some("release"));
    assert_eq!(read.end.unwrap()["reason"], "release_unreachable");
}

#[tokio::test]
async fn events_need_json_and_a_command_that_has_some() {
    let machine = Machine::new("events-usage").await;
    let alone = machine.run(&["--events", "down"]).await;
    assert_eq!((alone.code, alone.out.as_str()), (2, ""));
    assert_eq!(alone.err, "Error: --events needs --json.\n");
    let elsewhere = events(&machine, &["local", "list"]);
    let elsewhere = watch(&machine, elsewhere, Until::End).await;
    assert_eq!(elsewhere.code, 2);
    let read = read(&elsewhere.events);
    assert_eq!(read.expected, Vec::<String>::new());
    assert_eq!(read.end.unwrap()["code"], "usage");
}

#[test]
fn a_reader_of_the_first_protocol_understands_every_recording_and_what_comes_later() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/events");
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| {
            file.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    assert!(names.len() >= 12, "{names:?}");
    for name in names {
        let events = recording(&name);
        let known = read(&events);
        let mut later = events.clone();
        for event in &mut later {
            event["added"] = json!({ "later": true });
        }
        later.insert(1, json!({ "event": "weather", "sun": true }));
        later.insert(
            2,
            json!({ "event": "step", "step": "polish", "state": "running" }),
        );
        later.insert(
            3,
            json!({ "event": "step", "step": "polish", "state": "done" }),
        );
        assert_eq!(read(&later).done, known.done, "{name}");
    }
}

// Secrets of an install: its passwords, its master key, and the token of its setup link.
#[tokio::test]
async fn only_the_result_holds_the_setup_link_and_nothing_a_password() {
    let machine = Machine::new("events-secrets").await;
    let port = free_port().to_string();
    let up = watch(
        &machine,
        events(&machine, &["up", "--port", &port]),
        Until::End,
    )
    .await;
    assert_eq!(up.code, 0);
    let (end, before) = up.events.split_last().unwrap();
    let before = serde_json::to_string(before).unwrap();
    assert!(
        end["data"]["setup_url"]
            .as_str()
            .unwrap()
            .contains("#token=")
    );
    assert!(!before.contains("token"), "{before}");
    let all = format!("{before}{end}{}", up.err);
    let env = machine.file("local", ".env");
    for line in env
        .lines()
        .filter(|line| line.contains("PASSWORD=") || line.contains("TOKEN="))
    {
        let (_, secret) = line.split_once('=').unwrap();
        assert!(!all.contains(secret), "{line}");
    }
    assert!(!all.contains("c29tZSBrZXkgbWF0ZXJpYWw"));
}

// With the updater held, the command has time to end what it does. It must not begin the next step.
#[tokio::test]
async fn a_cancelled_update_beside_the_updater_installs_nothing() {
    for (hook, step) in [("at-pull", "images"), ("at-settings", "settings")] {
        let machine = Machine::new(&format!("cancel-held-{step}")).await;
        let port = free_port().to_string();
        machine.set("updates-itself", "");
        let up = machine
            .run(&["up", "--port", &port, "--version", "1.3.0"])
            .await;
        assert_eq!(up.code, 0, "{}", up.err);
        machine.set(hook, "sleep 600\n");
        machine.forget_calls();
        let watched = watch(&machine, events(&machine, &["update"]), Until::Step(step)).await;
        let end = read(&watched.events).end.unwrap();
        assert_eq!(
            (watched.code, &end["reason"]),
            (11, &json!("cancelled")),
            "{end}"
        );
        assert!(
            machine
                .file("local", "compose.yaml")
                .contains("kaeso-gateway:1.3.0")
        );
        let calls = machine.calls();
        assert!(
            !calls.iter().any(|call| call.starts_with("compose up")),
            "{calls:?}"
        );
        let updater = std::fs::read_to_string(machine.fake.join("updater")).unwrap();
        assert_eq!(updater.trim(), "running", "it is back");
    }
}

#[tokio::test]
async fn cancelling_works_while_another_command_holds_the_install() {
    let (machine, _) = installed("cancel-lock", "1.4.0").await;
    let lock = std::fs::File::create(machine.install("local").join("install.lock")).unwrap();
    lock.lock().unwrap();
    let mut command = events(&machine, &["down"]);
    let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
    drop(child.stdin.take());
    let ended = child.wait_with_output().await.unwrap();
    assert_eq!(ended.status.code(), Some(11));
    assert!(
        String::from_utf8(ended.stdout)
            .unwrap()
            .contains("\"cancelled\"")
    );
}

#[tokio::test]
async fn a_step_never_comes_back_and_only_images_are_counted() {
    let (machine, _) = installed("events-order", "1.4.0").await;
    machine.set(
        "at-up",
        "printf ' postgres Pulling \n' >&2; sleep 0.6; printf ' postgres Pulled \n Container kaeso-local-postgres-1  Creating \n console Pulling \n' >&2; sleep 0.6; printf ' console Pulled \n' >&2\n",
    );
    for args in [&["restart"][..], &["up"]] {
        let watched = watch(&machine, events(&machine, args), Until::End).await;
        assert_eq!(watched.code, 0);
        read(&watched.events);
        for number in watched.events.iter().filter(|event| is_a_number(event)) {
            assert_eq!(number["step"], "images");
        }
    }
}

#[tokio::test]
async fn numbers_come_at_most_four_times_a_second() {
    let machine = Machine::new("events-rate").await;
    registry_answers(&machine);
    std::fs::remove_file(machine.fake.join("at-manifest")).unwrap();
    machine.set(
        "at-pull",
        &format!("echo ' gateway Pulling ' >&2; n=0; while [ $n -lt 150 ]; do n=$((n+1)); echo \" bbbbbbbbbbbb Downloading [=> ]  ${{n}}MB/419.4MB\" >&2; sleep 0.01; done\n{PULLED}"),
    );
    let port = free_port().to_string();
    let begun = std::time::Instant::now();
    let up = events(&machine, &["up", "--port", &port, "--no-updater"]);
    let watched = watch(&machine, up, Until::End).await;
    let most = begun.elapsed().as_millis() / 250 + 1;
    assert_eq!(watched.code, 0);
    let numbers = watched
        .events
        .iter()
        .filter(|event| is_a_number(event))
        .count();
    assert!(
        numbers > 1 && numbers as u128 <= most,
        "{numbers} of at most {most}"
    );
}

#[tokio::test]
async fn the_same_command_goes_on_after_a_cancelled_download_and_another_choice_counts() {
    let machine = Machine::new("events-same").await;
    let port = free_port().to_string();
    let first = ["up", "--port", &port, "--version", "1.3.0", "--no-updater"];
    machine.set("at-pull", "sleep 600\n");
    let cancelled = watch(&machine, events(&machine, &first), Until::Step("images")).await;
    assert_eq!(cancelled.code, 11);
    std::fs::remove_file(machine.fake.join("at-pull")).unwrap();

    let other = free_port().to_string();
    machine.set("pull-fails", "connection reset\n");
    let changed = machine
        .run(&["up", "--port", &other, "--version", "1.4.0", "--no-updater"])
        .await;
    assert_eq!(changed.code, 9, "{}", changed.err);
    assert!(
        machine
            .file("local", ".env")
            .contains(&format!("localhost:{other}"))
    );
    std::fs::remove_file(machine.fake.join("pull-fails")).unwrap();
    let again = machine
        .run(&["up", "--port", &other, "--version", "1.4.0", "--no-updater"])
        .await;
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.contains("/setup#token="));
}

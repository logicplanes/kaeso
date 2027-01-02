use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Machine, Ran, free_port, program};

fn recorded(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/looking")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

// The port is the first free one of the machine the test runs on, and so are the other Dockers.
fn checked(mut answer: Value) -> Value {
    assert!(answer["port"].as_u64().unwrap() >= 8080);
    answer["port"] = json!(8080);
    let found = answer["found"].as_array_mut().unwrap();
    found.retain(|found| found["engine"] == "colima");
    answer
}

#[tokio::test]
async fn check_says_which_docker_runs_and_whether_kaeso_can_run_in_it() {
    let machine = Machine::new("check").await;
    let mut running = checked(machine.run(&["--json", "local", "check"]).await.json());
    if !cfg!(target_os = "linux") {
        running["docker"]["engine"] = json!("engine");
        assert_eq!(running["local_servers"], "all");
        running["local_servers"] = json!("open");
    }
    assert_eq!(running, recorded("check-running"));
    let said = machine.run(&["local", "check"]).await;
    assert_eq!(said.code, 0);
    assert!(
        said.out
            .starts_with("✓ Kaeso can run on this machine: Docker"),
        "{}",
        said.out
    );
    assert!(said.out.contains("\nMemory     8.0 GB\n"), "{}", said.out);

    machine.set("stopped", "");
    machine.set(
        "context",
        "colima\tunix:///home/owner/.colima/default/docker.sock\n",
    );
    program(&machine.fake, "colima", "");
    let stopped = checked(machine.run(&["--json", "local", "check"]).await.json());
    assert_eq!(stopped, recorded("check-stopped"));
    assert_eq!(
        machine.programs(),
        Vec::<String>::new(),
        "looking starts nothing"
    );
    let said = machine.run(&["local", "check"]).await;
    assert!(
        said.out
            .starts_with("Kaeso can't run on this machine yet.\n")
    );
    assert!(
        said.out
            .ends_with("Docker isn't running.\n`kaeso up` starts Colima by itself.\n")
    );

    let mut command = machine.command(&["--json", "local", "check"]);
    command.env("PATH", "/nowhere");
    let missing = Ran::of(command.output().await.unwrap());
    assert_eq!(missing.code, 0, "that it is missing is the answer");
    let mut missing = checked(missing.json());
    if !cfg!(target_os = "linux") {
        missing["problems"][0]["hint"] = recorded("check-missing")["problems"][0]["hint"].clone();
    }
    assert_eq!(missing, recorded("check-missing"));
}

// Its containers reach nothing here until its own settings say so, and no answer of Docker shows those.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn check_offers_no_local_servers_in_a_rootless_docker() {
    let machine = Machine::new("check-rootless").await;
    machine.set("rootless", "");
    let answer = machine.run(&["--json", "local", "check"]).await.json();
    assert_eq!(answer["local_servers"], Value::Null);
    machine.set("at-info", "sleep 600\n");
    let mut command = machine.command(&["--json", "local", "check"]);
    command.env("KAESO_DOCKER_CHECK_MS", "3000");
    let answer = Ran::of(command.output().await.unwrap()).json();
    assert_eq!(answer["docker"]["state"], "running");
    assert_eq!(answer["docker"]["memory"], Value::Null);
    assert_eq!(answer["local_servers"], Value::Null);
}

#[tokio::test]
async fn check_names_every_problem_at_once() {
    let machine = Machine::new("check-problems").await;
    machine.set("compose-version", "2.20.1\n");
    machine.set("memory", "2000000000");
    machine.set("engine-version", "27.5.1\n");
    let answer = machine.run(&["--json", "local", "check"]).await.json();
    let reasons: Vec<&str> = answer["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["reason"].as_str().unwrap())
        .collect();
    let mut expected = vec!["compose_old", "memory_low"];
    if !cfg!(target_os = "macos") {
        expected.push("docker_old");
    }
    assert_eq!(reasons, expected);
    assert_eq!(answer["docker"]["compose"], "2.20.1");
    assert_eq!(answer["docker"]["memory"], 2_000_000_000_u64);
}

#[tokio::test]
async fn a_docker_that_hangs_is_not_waited_for() {
    let machine = Machine::new("hangs").await;
    let up = machine
        .run(&["up", "--port", &free_port().to_string()])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    machine.set("at-info", "sleep 600\n");
    machine.set("at-version", "sleep 600\n");
    machine.set("at-ps", "sleep 600\n");
    let mut command = machine.command(&["--json", "local", "check"]);
    command.env_remove("KAESO_DOCKER_CHECK_MS");
    let begun = Instant::now();
    let check = Ran::of(command.output().await.unwrap()).json();
    let took = begun.elapsed();
    assert!(
        took < Duration::from_secs(4),
        "two seconds and a slow machine: {took:?}"
    );
    assert_eq!(check["docker"]["state"], "stopped");
    assert_eq!(
        check["problems"][0]["message"],
        "Docker runs but doesn't answer."
    );
    let list = machine.run(&["--json", "local", "list"]).await.json();
    assert_eq!(list["installs"][0]["state"], "unknown");

    // `docker info` also asks every plugin, which can take long in a Docker that is fine.
    std::fs::remove_file(machine.fake.join("at-version")).unwrap();
    let mut command = machine.command(&["--json", "local", "check"]);
    command.env("KAESO_DOCKER_CHECK_MS", "3000");
    let check = Ran::of(command.output().await.unwrap()).json();
    assert_eq!(check["docker"]["state"], "running");
    assert_eq!(check["docker"]["version"], "29.1.0");
    assert_eq!(check["docker"]["memory"], Value::Null);
}

#[tokio::test]
async fn the_list_names_the_release_each_install_can_go_to() {
    let machine = Machine::new("list").await;
    let (first, second) = (free_port(), free_port());
    for args in [
        vec!["up", "--port", &first.to_string(), "--no-updater"],
        vec![
            "up",
            "work",
            "--port",
            &second.to_string(),
            "--version",
            "1.3.0",
            "--no-use",
            "--no-updater",
        ],
    ] {
        let up = machine.run(&args).await;
        assert_eq!(up.code, 0, "{}", up.err);
    }
    let ids: Vec<String> = machine.list()["instances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|instance| instance["id"].as_str().unwrap().to_owned())
        .collect();
    let as_recorded = |ran: &Ran| -> Value {
        assert_eq!(ran.code, 0, "{}", ran.err);
        let text = ran
            .out
            .replace(&first.to_string(), "8080")
            .replace(&second.to_string(), "8081")
            .replace(
                &machine.config.display().to_string(),
                "/home/owner/.config/kaeso",
            )
            .replace(&ids[0], "01920000-0000-7000-8000-000000000001")
            .replace(&ids[1], "01920000-0000-7000-8000-000000000002");
        serde_json::from_str(&text).unwrap()
    };
    let running = machine.run(&["--json", "local", "list"]).await;
    assert_eq!(as_recorded(&running), recorded("list-running"));

    // Without the network and without Docker, the answer of the last six hours stands.
    let mut command = machine.command(&["--json", "local", "list"]);
    command.env("PATH", "/nowhere");
    let gone = Ran::of(command.output().await.unwrap());
    assert_eq!(as_recorded(&gone), recorded("list-docker-stopped"));

    let mut away = machine.command(&["--json", "local", "list"]);
    away.env("KAESO_RELEASES_URL", "http://127.0.0.1:9");
    let away = Ran::of(away.output().await.unwrap());
    assert_eq!(away.code, 0, "{}", away.err);
    assert_eq!(away.json()["installs"][1]["update"], Value::Null);
}

#[tokio::test]
async fn docker_is_found_without_the_path_of_a_terminal() {
    let machine = Machine::new("no-path").await;
    let port = free_port().to_string();
    let mut command = machine.command(&["up", "--port", &port]);
    command
        .env("PATH", "/tmp/.mount_Kaeso/usr/bin:/nowhere")
        .env(
            "KAESO_DOCKER_FOLDERS",
            format!("{}:/usr/bin:/bin", machine.fake.display()),
        )
        .env("APPDIR", "/tmp/.mount_Kaeso")
        .env("LD_LIBRARY_PATH", "/tmp/.mount_Kaeso/usr/lib");
    let up = Ran::of(command.output().await.unwrap());
    assert_eq!(up.code, 0, "{}", up.err);
    assert!(
        !machine.fake.join("of-the-app").exists(),
        "Docker gets nothing of the app that started kaeso"
    );
}

#[tokio::test]
async fn a_docker_that_cannot_be_asked_is_not_started() {
    let machine = Machine::new("no-context").await;
    machine.set(
        "at-info",
        "echo 'Failed to initialize: unable to resolve docker endpoint: context \"nope\": context not found' >&2; exit 1\n",
    );
    let up = machine
        .run(&["up", "--port", &free_port().to_string()])
        .await;
    assert_eq!(up.code, 1);
    assert!(
        up.err.starts_with("Error: Docker can't be used here.\n"),
        "{}",
        up.err
    );
    assert!(up.err.contains("context \"nope\": context not found"));
    assert_eq!(machine.programs(), Vec::<String>::new());
}

// OrbStack beside Colima, or Docker Desktop beside Docker Engine: each has volumes of its own.
#[tokio::test]
async fn an_install_is_not_started_as_an_empty_one_in_another_docker() {
    let machine = Machine::new("other-docker").await;
    let up = machine
        .run(&["up", "--port", &free_port().to_string(), "--no-updater"])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    machine.set("id", "engine-2\n");
    for args in [&["up"][..], &["restart"], &["update"], &["up"]] {
        machine.forget_calls();
        let refused = machine.run(args).await;
        assert_eq!(refused.code, 7, "{args:?}");
        assert!(
            refused.err.contains("is in another Docker"),
            "{}",
            refused.err
        );
        assert!(
            !machine
                .calls()
                .iter()
                .any(|call| call.starts_with("compose up"))
        );
    }
    // Its volumes were moved there.
    machine.set("volumes", "kaeso-local_postgres\n");
    assert_eq!(machine.run(&["up"]).await.code, 0);
    std::fs::remove_file(machine.fake.join("volumes")).unwrap();
    assert_eq!(machine.run(&["up"]).await.code, 0, "that is its Docker now");
}

#[tokio::test]
async fn an_install_from_before_its_docker_was_written_down_goes_on() {
    let machine = Machine::new("older-install").await;
    let up = machine
        .run(&["up", "--port", &free_port().to_string(), "--no-updater"])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    let file = machine.install("local").join("docker.json");
    std::fs::remove_file(&file).unwrap();
    assert_eq!(machine.run(&["up"]).await.code, 0);
    assert!(!file.exists(), "nothing shows that this one has its data");
    machine.set("volumes", "kaeso-local_postgres\n");
    for args in [&["restart"][..], &["up"], &["update"]] {
        let _ = std::fs::remove_file(&file);
        assert_eq!(machine.run(args).await.code, 0, "{args:?}");
        assert!(file.exists(), "{args:?}");
    }

    // In a Docker that kaeso itself just chose, and that has nothing of it.
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_file(machine.fake.join("volumes")).unwrap();
    machine.set("stopped", "");
    machine.set(
        "context",
        "colima\tunix:///home/owner/.colima/default/docker.sock\n",
    );
    program(&machine.fake, "colima", "rm -f \"$state/stopped\"\n");
    for _ in 0..2 {
        assert_eq!(machine.run(&["up"]).await.code, 7);
    }
    machine.set("volumes", "kaeso-local_postgres\n");
    assert_eq!(machine.run(&["up"]).await.code, 0);
}

#[tokio::test]
async fn scripts_are_told_that_docker_is_being_started() {
    let machine = Machine::new("starting").await;
    machine.set("stopped", "");
    machine.set(
        "context",
        "colima\tunix:///home/owner/.colima/default/docker.sock\n",
    );
    program(&machine.fake, "colima", "rm -f \"$state/stopped\"\n");
    let up = machine
        .run(&["up", "--port", &free_port().to_string(), "--json"])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    let first: Value = serde_json::from_str(up.err.lines().next().unwrap()).unwrap();
    assert_eq!(
        first,
        json!({ "event": "starting_docker", "engine": "colima" })
    );
}

use serde_json::{Value, json};

use super::{Machine, free_port};

const COMPUTER: &str = "172.17.0.1";

fn closed(port: u16) -> String {
    format!("services:\n  caddy:\n    ports: !override\n      - \"127.0.0.1:{port}:80\"\n")
}

// The engine of a desktop knows the computer's name; one right on Linux has to be told it.
fn open(port: u16, address: &str) -> String {
    let told = if cfg!(target_os = "linux") {
        "    extra_hosts:\n      - host.docker.internal:host-gateway\n"
    } else {
        ""
    };
    format!(
        "{}  gateway:\n    environment:\n      KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS: {address}/32\n      KAESO_MCP_SERVERS_ALLOWED_NETWORKS: {address}/32\n{told}",
        closed(port)
    )
}

async fn installed(name: &str, options: &[&str]) -> (Machine, u16) {
    let machine = Machine::new(name).await;
    machine.set("computer", COMPUTER);
    let port = free_port();
    let given = port.to_string();
    let args = [&["up", "--port", &given][..], options].concat();
    let up = machine.run(&args).await;
    assert_eq!(up.code, 0, "{}", up.err);
    (machine, port)
}

fn asked(machine: &Machine) -> bool {
    machine.calls().iter().any(|call| call.contains("getent"))
}

fn started(machine: &Machine) -> bool {
    machine
        .calls()
        .iter()
        .any(|call| call.starts_with("compose up"))
}

fn written(machine: &Machine) -> String {
    machine.file("local", "compose.override.yaml")
}

#[tokio::test]
async fn a_new_install_reaches_no_server_on_this_computer_unless_somebody_says_so() {
    let (machine, port) = installed("computer-off", &[]).await;
    assert_eq!(written(&machine), closed(port));
    assert!(!asked(&machine));
    let shown = machine.run(&["local", "servers", "--json"]).await.json();
    assert_eq!(
        shown,
        json!({ "name": "local", "local_servers": "off", "host": "host.docker.internal", "address": null })
    );
    let status = machine.run(&["status", "--json"]).await.json();
    assert_eq!(status["local_servers"], "off");

    let late = machine.run(&["up", "--local-servers"]).await;
    assert_eq!(late.code, 7);
    assert_eq!(
        late.err,
        "Error: Kaeso \"local\" is installed already, and --local-servers is only for a new install.\nLet it reach servers on this computer with `kaeso local servers on -i local`.\n"
    );
    assert_eq!(written(&machine), closed(port));
}

#[tokio::test]
async fn up_with_the_option_allows_this_computer_s_one_address() {
    let (machine, port) = installed("computer-option", &["--local-servers"]).await;
    assert_eq!(written(&machine), open(port, COMPUTER));
    let calls = machine.calls();
    let at = |start: &str| calls.iter().position(|call| call.starts_with(start));
    assert!(at("compose pull") < calls.iter().position(|call| call.contains("getent")));
    assert!(calls.iter().position(|call| call.contains("getent")) < at("compose up"));
    let status = machine.run(&["status", "--json"]).await.json();
    assert_eq!(status["local_servers"], "on");
}

#[tokio::test]
async fn an_engine_without_an_address_leaves_a_new_install_closed_and_says_so() {
    let machine = Machine::new("computer-none").await;
    let port = free_port();
    let up = machine
        .run(&["up", "--port", &port.to_string(), "--local-servers"])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    assert!(
        up.err.contains(
            "This Docker doesn't say under which address containers reach this computer. So its servers stay out of reach; try again with `kaeso local servers on -i local`."
        ),
        "{}",
        up.err
    );
    assert_eq!(written(&machine), closed(port));
}

#[tokio::test]
async fn an_install_is_opened_and_closed_with_one_command_each() {
    let (machine, port) = installed("computer-switch", &[]).await;
    machine.forget_calls();
    let on = machine.run(&["local", "servers", "on"]).await;
    assert_eq!(on.code, 0, "{}", on.err);
    let reach = if cfg!(target_os = "linux") {
        "every server on this computer that doesn't listen only on 127.0.0.1"
    } else {
        "every server on this computer, also those that listen only on 127.0.0.1"
    };
    assert_eq!(
        on.out,
        format!(
            "✓ Kaeso \"local\" may reach servers on this computer at `host.docker.internal`, such as LM Studio at `http://host.docker.internal:1234` or Ollama at `http://host.docker.internal:11434`.\n`kaeso local servers off` ends that.\nThe admins of this Kaeso can then reach {reach}.\n"
        )
    );
    assert_eq!(written(&machine), open(port, COMPUTER));
    assert!(started(&machine));
    let shown = machine.run(&["local", "servers", "--json"]).await.json();
    assert_eq!(shown["local_servers"], "on");
    assert_eq!(shown["address"], COMPUTER);

    machine.forget_calls();
    let off = machine.run(&["local", "servers", "off", "--json"]).await;
    assert_eq!(off.json()["local_servers"], "off", "{}", off.err);
    assert_eq!(off.json()["address"], Value::Null);
    assert_eq!(written(&machine), closed(port));
    assert!(started(&machine));
}

#[tokio::test]
async fn a_stopped_install_is_changed_and_stays_stopped() {
    let (machine, port) = installed("computer-stopped", &[]).await;
    assert_eq!(machine.run(&["down"]).await.code, 0);
    machine.forget_calls();
    let on = machine.run(&["local", "servers", "on"]).await;
    assert_eq!(on.code, 0, "{}", on.err);
    assert_eq!(written(&machine), open(port, COMPUTER));
    assert!(!started(&machine));
}

#[tokio::test]
async fn every_start_follows_the_address_and_ends_the_access_when_there_is_none() {
    let (machine, port) = installed("computer-moved", &["--local-servers"]).await;
    machine.set("computer", "172.18.0.1");
    for command in [&["restart"][..], &["up"]] {
        let ran = machine.run(command).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(written(&machine), open(port, "172.18.0.1"));
    }
    std::fs::remove_file(machine.fake.join("computer")).unwrap();
    let ran = machine.run(&["restart"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(
        ran.err.contains(
            "So Kaeso \"local\" no longer reaches its servers; `kaeso local servers on -i local` allows them again."
        ),
        "{}",
        ran.err
    );
    assert_eq!(written(&machine), closed(port));
}

#[tokio::test]
async fn an_address_that_isn_t_this_computer_s_is_never_allowed() {
    let (machine, port) = installed("computer-wrong", &[]).await;
    for address in ["1.1.1.1", "169.254.169.254", "127.0.0.1", "0.0.0.0"] {
        machine.set("computer", address);
        let on = machine.run(&["local", "servers", "on"]).await;
        assert_eq!(on.code, 1, "{address}");
        assert_eq!(
            on.err,
            "Error: This Docker doesn't say under which address containers reach this computer.\n"
        );
        assert_eq!(written(&machine), closed(port), "{address}");
    }
}

#[tokio::test]
async fn a_file_somebody_changed_is_never_written_again() {
    let (machine, port) = installed("computer-by-hand", &[]).await;
    let path = machine.install("local").join("compose.override.yaml");
    let own = format!("{}  postgres:\n    shm_size: 1gb\n", closed(port));
    std::fs::write(&path, &own).unwrap();
    let on = machine.run(&["local", "servers", "on"]).await;
    assert_eq!(on.code, 7);
    let lines = open(port, COMPUTER).replace(&closed(port), "");
    assert_eq!(
        on.err,
        format!(
            "Error: The compose.override.yaml of Kaeso \"local\" was changed by hand, so kaeso leaves it as it is.\nAdd this under `services:` in {}, then run `kaeso restart -i local`:\n{lines}",
            path.display()
        )
    );
    for command in [&["local", "servers", "off"][..], &["restart"]] {
        machine.run(command).await;
        assert_eq!(written(&machine), own);
    }
    let shown = machine.run(&["local", "servers", "--json"]).await.json();
    assert_eq!(shown["local_servers"], "by_hand");
}

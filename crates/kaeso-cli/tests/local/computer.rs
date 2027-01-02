use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};

use super::{Machine, Ran, events, free_port};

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
    let (machine, port) =
        installed("computer-moved", &["--local-servers", "--version", "1.3.0"]).await;
    let mut before = COMPUTER;
    for (command, address) in [
        ("restart", "172.18.0.1"),
        ("up", "172.19.0.1"),
        ("update", "172.20.0.1"),
    ] {
        machine.set("computer", address);
        let ran = machine.run(&[command]).await;
        assert_eq!(ran.code, 0, "{command}: {}", ran.err);
        assert_eq!(written(&machine), open(port, address), "{command}");
        let said = format!(
            "Kaeso \"local\" now reaches this computer's servers at {address} instead of {before}, as this Docker says."
        );
        assert!(ran.err.contains(&said), "{command}: {}", ran.err);
        before = address;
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
            "Error: The compose.override.yaml of Kaeso \"local\" was changed by hand, so kaeso leaves it as it is.\nAdd this to `gateway:` under `services:` in {}, then run `kaeso restart -i local`:\n{lines}",
            path.display()
        )
    );
    for (command, code) in [(&["local", "servers", "off"][..], 7), (&["restart"], 0)] {
        let ran = machine.run(command).await;
        assert_eq!(ran.code, code, "{}", ran.err);
        assert_eq!(written(&machine), own);
    }
    let shown = machine.run(&["local", "servers", "--json"]).await.json();
    assert_eq!(shown["local_servers"], "by_hand");
}

#[tokio::test]
async fn the_list_names_what_is_set_and_nothing_where_nobody_can_tell() {
    let (machine, _) = installed("computer-listed", &["--local-servers"]).await;
    let listed = async || {
        let list = machine.run(&["--json", "local", "list"]).await.json();
        list["installs"][0]["local_servers"].clone()
    };
    assert_eq!(listed().await, "on");
    let path = machine.install("local").join("compose.override.yaml");
    std::fs::write(&path, "services: {}\n").unwrap();
    assert_eq!(listed().await, "by_hand");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(listed().await, Value::Null);
    std::fs::remove_dir(&path).unwrap();
    std::fs::remove_file(machine.install("local").join("master-keys")).unwrap();
    assert_eq!(listed().await, Value::Null, "its first start decides it");
}

#[tokio::test]
async fn a_restart_that_fails_says_that_the_choice_may_not_count_yet() {
    let (machine, port) = installed("computer-fails", &["--local-servers"]).await;
    for (access, file) in [("off", closed(port)), ("on", open(port, COMPUTER))] {
        machine.set("up-fails", "container kaeso-local-gateway-1 is unhealthy\n");
        let ran = machine.run(&["local", "servers", access]).await;
        assert_eq!(ran.code, 1, "{access}");
        assert!(
            ran.err.contains(
                "The choice is saved, but the gateway of Kaeso \"local\" may still run with the one before. `kaeso restart -i local` puts it into effect."
            ),
            "{access}: {}",
            ran.err
        );
        assert_eq!(written(&machine), file, "{access}");
    }
    machine.set("up-fails", "container kaeso-local-gateway-1 is unhealthy\n");
    let told = events::told(&machine, &["local", "servers", "off"]).await;
    assert!(
        told.iter()
            .any(|event| event["event"] == "note"
                && event["reason"] == "local_servers_not_in_effect"),
        "{told:?}"
    );
}

// Ends the command as an app does, while it looks the address up.
async fn cut_off(machine: &Machine, args: &[&str]) {
    machine.set("at-lookup", "touch \"$state/looks-up\"; exec sleep 4\n");
    let mut command = events::events(machine, args);
    let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
    let input = child.stdin.take();
    let looks_up = machine.fake.join("looks-up");
    while !looks_up.exists() {
        assert_eq!(child.try_wait().unwrap(), None, "it ended before it asked");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(input);
    let ran = Ran::of(child.wait_with_output().await.unwrap());
    assert_eq!(ran.code, 11, "{}", ran.out);
    std::fs::remove_file(machine.fake.join("at-lookup")).unwrap();
    std::fs::remove_file(looks_up).unwrap();
}

#[tokio::test]
async fn a_lookup_that_was_cut_off_takes_nothing_away() {
    let (machine, port) = installed("computer-cancelled", &["--local-servers"]).await;
    cut_off(&machine, &["restart"]).await;
    assert_eq!(written(&machine), open(port, COMPUTER));

    let machine = Machine::new("computer-cancelled-new").await;
    machine.set("computer", COMPUTER);
    let port = free_port();
    let given = port.to_string();
    let up = ["up", "--port", &given, "--local-servers"];
    cut_off(&machine, &up).await;
    assert!(!machine.install("local").join("master-keys").exists());
    let again = machine.run(&up).await;
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(written(&machine), open(port, COMPUTER));
}

#[tokio::test]
async fn a_first_start_that_was_cut_off_keeps_no_yes_for_the_next_one() {
    let (machine, port) = installed("computer-cut-off", &["--local-servers"]).await;
    assert_eq!(machine.run(&["down"]).await.code, 0);
    std::fs::remove_file(machine.install("local").join("master-keys")).unwrap();
    for (access, command) in [
        ("on", "kaeso up local --local-servers"),
        ("off", "kaeso up local"),
    ] {
        let ran = machine.run(&["local", "servers", access]).await;
        assert_eq!(ran.code, 7);
        assert_eq!(
            ran.err,
            format!(
                "Error: Kaeso \"local\" isn't fully installed yet.\nFinish it with `{command}`.\n"
            )
        );
    }
    assert_eq!(written(&machine), open(port, COMPUTER));
    let up = machine.run(&["up"]).await;
    assert_eq!(up.code, 0, "{}", up.err);
    assert_eq!(written(&machine), closed(port));
}

#[tokio::test]
async fn up_with_the_option_says_when_the_file_was_changed_by_hand() {
    let (machine, port) = installed("computer-own-file", &[]).await;
    assert_eq!(machine.run(&["down"]).await.code, 0);
    let dir = machine.install("local");
    std::fs::remove_file(dir.join("master-keys")).unwrap();
    let own = format!("{}  postgres:\n    shm_size: 1gb\n", closed(port));
    std::fs::write(dir.join("compose.override.yaml"), &own).unwrap();
    let up = machine.run(&["up", "--local-servers"]).await;
    assert_eq!(up.code, 0, "{}", up.err);
    assert!(
        up.err.contains(
            "The compose.override.yaml of Kaeso \"local\" was changed by hand, so kaeso leaves it as it is."
        ),
        "{}",
        up.err
    );
    assert_eq!(written(&machine), own);
}

#[cfg(target_os = "linux")]
mod rootless {
    use super::*;

    const UNREACHED: &str = "The containers of this rootless Docker can't reach this computer.";
    const HOW: &str = "Docker's own settings have to allow it first. How that works, and what else it opens: https://docs.kaeso.app/cli/local#rootless-docker";

    // `host-gateway` is its bridge's address there, which lies in a network of its own.
    #[tokio::test]
    async fn an_address_that_leads_elsewhere_is_refused_with_what_to_do() {
        let (machine, port) = installed("rootless-closed", &[]).await;
        machine.set("rootless", "");
        machine.forget_calls();
        let on = machine.run(&["local", "servers", "on"]).await;
        assert_eq!(on.code, 1);
        assert_eq!(on.err, format!("Error: {UNREACHED}\n{HOW}\n"));
        assert_eq!(written(&machine), closed(port));
        assert!(!started(&machine));

        let told = events::told(&machine, &["local", "servers", "on"]).await;
        let last = told.last().unwrap();
        assert_eq!(last["event"], "failed");
        assert_eq!(last["error"]["reason"], "local_servers_unreachable");
    }

    #[tokio::test]
    async fn a_new_install_starts_closed_and_says_why() {
        let machine = Machine::new("rootless-new").await;
        machine.set("rootless", "");
        machine.set("computer", COMPUTER);
        let port = free_port();
        let given = port.to_string();
        let up = ["up", "--port", &given, "--local-servers"];
        let told = events::told(&machine, &up).await;
        assert_eq!(told.last().unwrap()["event"], "done");
        let note = told
            .iter()
            .find(|event| event["reason"] == "local_servers_unreachable")
            .unwrap();
        assert_eq!(note["event"], "note");
        assert_eq!(note["message"], UNREACHED);
        assert_eq!(
            note["hint"],
            format!(
                "So its servers stay out of reach; try again with `kaeso local servers on -i local`. {HOW}"
            )
        );
        assert_eq!(written(&machine), closed(port));
    }

    #[tokio::test]
    async fn the_address_it_was_given_is_allowed_while_it_leads_here() {
        let (machine, port) = installed("rootless-open", &[]).await;
        machine.set("rootless", "");
        machine.set("computer", "10.0.2.2");
        machine.set("leads-here", "");
        let on = machine.run(&["local", "servers", "on"]).await;
        assert_eq!(on.code, 0, "{}", on.err);
        assert!(
            on.out.ends_with("The admins of this Kaeso can then reach every server on this computer, also those that listen only on 127.0.0.1.\n"),
            "{}",
            on.out
        );
        assert_eq!(written(&machine), open(port, "10.0.2.2"));

        std::fs::remove_file(machine.fake.join("leads-here")).unwrap();
        let ran = machine.run(&["restart"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains(&format!(
                "{UNREACHED} So Kaeso \"local\" no longer reaches its servers;"
            )),
            "{}",
            ran.err
        );
        assert_eq!(written(&machine), closed(port));
    }
}

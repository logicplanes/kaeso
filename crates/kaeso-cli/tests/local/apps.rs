use std::process::Stdio;
use std::time::Duration;

use super::events::{WAITS, events, runs};
use super::{Machine, Ran, free_port};

// An app names the install it showed. When that one is gone, an instance of the list may have its
// name and stand for another install.
#[tokio::test]
async fn an_app_and_a_delete_without_a_question_reach_an_install_only_by_its_own_name() {
    let machine = Machine::new("own-name").await;
    let up = machine
        .run(&[
            "up",
            "work",
            "--port",
            &free_port().to_string(),
            "--no-updater",
        ])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    let renamed = machine.run(&["instance", "rename", "work", "local"]).await;
    assert_eq!(renamed.code, 0, "{}", renamed.err);
    let list = machine.list();
    machine.forget_calls();

    let mut refused = Vec::new();
    for args in [
        &["up", "-i", "local"][..],
        &["down", "-i", "local"],
        &["restart", "-i", "local"],
        &["update", "-i", "local"],
        &["local", "remove", "local", "--yes"],
        &["local", "remove", "--yes", "-i", "local"],
    ] {
        let mut command = events(&machine, args);
        let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
        let input = child.stdin.take();
        let ended = Ran::of(child.wait_with_output().await.unwrap());
        drop(input);
        let last = ended.out.lines().last().unwrap().to_owned();
        assert!(
            last.contains("isn't an install on this machine"),
            "{args:?}: {last}"
        );
        assert!(last.contains("The installs here are: work."), "{last}");
        refused.push((args, ended.code));
    }
    for args in [
        &["local", "remove", "local", "--yes"][..],
        &["local", "remove", "local", "--yes", "--json"],
        &["local", "remove", "-y", "-i", "local"],
    ] {
        let ended = machine.run(args).await;
        assert!(
            ended.err.contains("isn't an install on this machine"),
            "{}",
            ended.err
        );
        refused.push((args, ended.code));
    }
    for (args, code) in refused {
        assert_eq!(code, 3, "{args:?}");
    }
    assert_eq!(
        machine.calls(),
        Vec::<String>::new(),
        "Docker wasn't even asked"
    );
    assert!(machine.install("work").join("master-keys").exists());
    assert_eq!(machine.list(), list);

    // A person sees which install is meant before it is deleted.
    let asked = machine.run(&["local", "remove", "local"]).await;
    assert_eq!(asked.code, 11);
    assert!(
        asked.err.contains("Deleting \"work\" deletes its users"),
        "{}",
        asked.err
    );
    assert_eq!(machine.run(&["down", "-i", "local"]).await.code, 0);
    let removed = machine.run(&["local", "remove", "work", "--yes"]).await;
    assert_eq!(removed.code, 0, "{}", removed.err);
}

#[tokio::test]
async fn following_the_logs_ends_with_the_one_who_reads_them() {
    let machine = Machine::new("logs-end").await;
    let up = machine
        .run(&["up", "--port", &free_port().to_string(), "--no-updater"])
        .await;
    assert_eq!(up.code, 0, "{}", up.err);
    machine.set("at-logs", WAITS);
    let waits = machine.fake.join("waits");
    for json in [true, false] {
        for end in ["-TERM", "-INT", "closed"] {
            let _ = std::fs::remove_file(&waits);
            let mut args = vec!["logs", "gateway", "--follow"];
            args.extend(json.then_some("--json"));
            let mut child = machine.command(&args).spawn().unwrap();
            let docker = loop {
                let waiting = std::fs::read_to_string(&waits).unwrap_or_default();
                if waiting.ends_with('\n') {
                    break waiting.trim().to_owned();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            };
            if end == "closed" {
                drop(child.stdout.take());
            } else {
                let kaeso = child.id().unwrap().to_string();
                let sent = std::process::Command::new("kill")
                    .args([end, &kaeso])
                    .status();
                assert!(sent.unwrap().success());
            }
            let ended = tokio::time::timeout(Duration::from_secs(30), child.wait())
                .await
                .unwrap_or_else(|_| panic!("{end}, json {json}: kaeso goes on"))
                .unwrap();
            assert_eq!(ended.code(), Some(0), "{end}, json {json}");
            for _ in 0..500 {
                if !runs(&docker) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert!(!runs(&docker), "{end}, json {json}: Docker goes on");
        }
    }
}

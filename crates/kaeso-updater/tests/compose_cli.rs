#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;

use common::*;
use kaeso_updater::compose_cli::{CADDY_LABEL, DONE, run};
use kaeso_updater::docker::Docker;
use serde_json::json;

const CONSOLE: &str = "ghcr.io/logicplanes/kaeso-console:40.2.1@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

// The daemon of an install whose Caddy runs from an image with the label `running`, asked to apply a release whose
// console image has the label `new`, and the services Compose was told to replace.
async fn replaced(name: &str, running: Option<&str>, new: Option<&str>, health: Health) -> String {
    let labels = |sources: Option<&str>| match sources {
        Some(s) => json!({ CADDY_LABEL: s }),
        None => json!({}),
    };
    let mut daemon = Daemon::install();
    let mut caddy = daemon.container("kaeso-console-1").unwrap().clone();
    caddy.id = format!("{:0<64}", "caddy");
    caddy.name = "kaeso-caddy-1".into();
    caddy.health = health;
    caddy
        .labels
        .insert("com.docker.compose.service".into(), "caddy".into());
    if let Some(sources) = running {
        caddy.labels.insert(CADDY_LABEL.into(), sources.into());
    }
    daemon.containers.push(caddy);
    let image = json!({ "Id": "sha256:new", "Config": { "Labels": labels(new) } });
    daemon.images.insert(CONSOLE.into(), image);
    let world = World::new(name, daemon, Verifier::default()).await;

    let updater = CONSOLE.replace("console", "updater");
    let config = json!({ "services": {
        "caddy": { "image": CONSOLE }, "caddy-init": { "image": CONSOLE }, "updater": { "image": updater },
    } });
    let (bin, calls) = (world.dir.join("compose.sh"), world.dir.join("calls"));
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = config ]; then echo '{config}'; exit 0; fi\necho \"$@\" >> '{}'\n",
        calls.display()
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let docker = Docker::new(&world.docker_url).unwrap();
    let args = ["replace".to_owned(), "60".to_owned()];
    assert_eq!(run(&bin, &args, &docker, "kaeso").await, DONE);
    let called = std::fs::read_to_string(calls).unwrap();
    let (_, services) = called.trim().split_once("--wait-timeout 60 ").unwrap();
    services.to_owned()
}

// One test: a script that another one's fork still holds open for writing can't be run (ETXTBSY).
#[tokio::test]
async fn an_update_replaces_caddy_unless_the_same_one_runs_already() {
    let healthy = Health::Healthy;
    let same = replaced("caddy-same", Some("a1"), Some("a1"), healthy).await;
    assert_eq!(same, "updater");

    let all = "caddy caddy-init updater";
    let other = replaced("caddy-other", Some("a1"), Some("b2"), healthy).await;
    assert_eq!(other, all);
    let before = replaced("caddy-before", None, Some("b2"), healthy).await;
    assert_eq!(before, all, "one from a release before the label");
    let unlabelled = replaced("caddy-unlabelled", None, None, healthy).await;
    assert_eq!(unlabelled, all, "two images without the label");
    let empty = replaced("caddy-empty", Some(""), Some(""), healthy).await;
    assert_eq!(empty, all, "images built without the argument");
    let failing = replaced("caddy-failing", Some("a1"), Some("a1"), Health::Unhealthy).await;
    assert_eq!(failing, all, "one that doesn't serve");
}

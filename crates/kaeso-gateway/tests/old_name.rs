#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::{Command, Output};

const GATEWAY: &str = env!("CARGO_BIN_EXE_kaeso-gateway");
const NOTE: &str = "note: `kaeso` is the old name of this command and still works for now; use `kaeso-gateway` instead (https://docs.kaeso.app/self-hosting/upgrades#the-gateways-command-is-kaeso-gateway)\n";

fn linked_as_kaeso(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kaeso-old-name-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let link = dir.join("kaeso");
    std::fs::remove_file(&link).ok();
    std::os::unix::fs::symlink(GATEWAY, &link).unwrap();
    link
}

fn run(program: &std::path::Path, args: &[&str]) -> Output {
    Command::new(program)
        .args(args)
        .env_clear()
        .output()
        .unwrap()
}

#[test]
fn the_old_name_runs_the_same_command_and_says_so_on_standard_error() {
    let old = run(&linked_as_kaeso("generate"), &["master-key", "generate"]);
    let new = run(GATEWAY.as_ref(), &["master-key", "generate"]);
    assert!(old.status.success() && new.status.success());
    let key = |out: &Output| String::from_utf8(out.stdout.clone()).unwrap();
    let shape = |key: String| key.split(':').map(str::len).collect::<Vec<_>>();
    assert_eq!(shape(key(&old)), [11, 45], "{}", key(&old));
    assert_eq!(
        shape(key(&new)),
        [11, 45],
        "standard output has the same shape"
    );
    assert_eq!(String::from_utf8(old.stderr).unwrap(), NOTE);
    assert!(new.stderr.is_empty(), "the new name prints no note");
}

#[test]
fn the_old_name_keeps_the_exit_code_of_a_failing_command() {
    let old = run(&linked_as_kaeso("healthcheck"), &["healthcheck"]);
    let new = run(GATEWAY.as_ref(), &["healthcheck"]);
    assert!(!old.status.success());
    assert_eq!(old.status.code(), new.status.code());
    let said = String::from_utf8(old.stderr).unwrap();
    assert!(said.starts_with(NOTE), "{said}");
    assert_eq!(&said[NOTE.len()..], String::from_utf8(new.stderr).unwrap());
}

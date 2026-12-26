#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};

const INSTANCE: &str = env!("CARGO_BIN_EXE_kaeso-instance");

fn run(args: &[&str]) -> Output {
    Command::new(INSTANCE)
        .args(args)
        .env_clear()
        .output()
        .unwrap()
}

fn out(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn err(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

const HELP: &str = "\
The server of a Kaeso instance: the gateway, and the commands its operator runs beside it

Usage: kaeso-instance [COMMAND]

Run:
  serve        Run the gateway (the default)
  migrate      Run pending PostgreSQL and ClickHouse migrations, then exit

First start and sign-in:
  setup-link   Print a one-time setup link while no user exists
  user         List accounts, print one-time links for people, reset two-factor authentication
  sso          Verify an SSO domain, choose the SSO that may administer the instance

Settings and keys:
  config       Check the settings without starting the gateway
  master-key   Create and rotate master keys
  kpmr         Fetch model data from KPMR, the Kaeso Provider & Model Registry

Checks:
  mail         Send a test email
  tls          Check the TLS connections Kaeso opens

For containers and development:
  healthcheck  Exit 0 when the local gateway answers, for container health checks
  openapi      Print the Platform API's OpenAPI document

Options:
  -h, --help     Print help
  -V, --version  Print version

Examples:
  kaeso-instance config check
  kaeso-instance setup-link
  kaeso-instance user list --instance-admins
  docker compose exec gateway kaeso-instance setup-link

Settings come from KAESO_… environment variables and the file KAESO_CONFIG names.
A failing command prints its error on standard error and exits 1; a mistyped one exits 2.
Run `kaeso-instance <COMMAND> --help` for a command's own options.
Documentation: https://docs.kaeso.app/self-hosting/installation#run-kaesos-commands
";

#[test]
fn help_groups_every_command_by_what_an_operator_does_with_it() {
    for flag in ["--help", "-h"] {
        let help = run(&[flag]);
        assert!(help.status.success());
        assert_eq!(out(&help), HELP);
        assert_eq!(err(&help), "");
    }
}

#[test]
fn no_line_of_any_help_screen_is_wider_than_100_columns() {
    let screens: [&[&str]; 21] = [
        &[],
        &["serve"],
        &["migrate"],
        &["setup-link"],
        &["user"],
        &["user", "list"],
        &["user", "sign-in-link"],
        &["user", "invite-link"],
        &["user", "password-link"],
        &["user", "reset-2fa"],
        &["sso"],
        &["sso", "verify-domain"],
        &["sso", "instance-admins"],
        &["config", "check"],
        &["master-key"],
        &["master-key", "rewrap"],
        &["mail", "test"],
        &["kpmr", "sync"],
        &["tls", "check"],
        &["healthcheck"],
        &["openapi"],
    ];
    for screen in screens {
        let help = run(&[screen, &["--help"][..]].concat());
        assert!(help.status.success(), "{screen:?}: {}", err(&help));
        let text = out(&help);
        assert!(
            text.contains(&format!("Usage: kaeso-instance {}", screen.join(" "))),
            "{screen:?}: {text}"
        );
        for line in text.lines() {
            assert!(line.chars().count() <= 100, "{screen:?}: {line}");
        }
    }
}

#[test]
fn the_version_names_the_command() {
    let version = run(&["--version"]);
    assert_eq!(
        out(&version),
        format!("kaeso-instance {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn a_group_without_a_command_lists_its_commands_and_exits_2() {
    let user = run(&["user"]);
    assert_eq!(user.status.code(), Some(2));
    assert_eq!(out(&user), "");
    assert_eq!(
        err(&user),
        "\
List accounts, print one-time links for people, reset two-factor authentication

Usage: kaeso-instance user <COMMAND>

Commands:
  list           List the accounts, one tab-separated line each
  sign-in-link   Print a one-time sign-in link for a user
  invite-link    Print a new link to someone's invitation, for you to pass on
  password-link  Print a one-time link to set a new password for a user
  reset-2fa      Remove a user's two-factor authentication and end their sessions

Options:
  -h, --help  Print help
"
    );
}

#[test]
fn a_mistyped_command_names_the_one_that_was_meant() {
    let typo = run(&["usr", "list"]);
    assert_eq!(typo.status.code(), Some(2));
    assert_eq!(out(&typo), "");
    assert_eq!(
        err(&typo),
        "\
error: unrecognized subcommand 'usr'

  tip: a similar subcommand exists: 'user'

Usage: kaeso-instance [COMMAND]

For more information, try '--help'.
"
    );
}

#[test]
fn a_missing_argument_is_named_with_the_commands_usage() {
    let reset = run(&["user", "reset-2fa"]);
    assert_eq!(reset.status.code(), Some(2));
    assert_eq!(
        err(&reset),
        "\
error: the following required arguments were not provided:
  <EMAIL>

Usage: kaeso-instance user reset-2fa <EMAIL>

For more information, try '--help'.
"
    );
}

#[test]
fn the_admin_sso_command_moved_under_sso_and_its_earlier_place_is_gone() {
    let moved = run(&["sso", "instance-admins", "--help"]);
    assert!(moved.status.success());
    assert!(out(&moved).contains("Usage: kaeso-instance sso instance-admins <ORG>"));
    let gone = run(&["instance", "admin-sso", "none"]);
    assert_eq!(gone.status.code(), Some(2));
    assert!(err(&gone).starts_with("error: unrecognized subcommand 'instance'"));
}

#[test]
fn a_command_that_fails_says_why_on_standard_error_and_exits_1() {
    let check = run(&["config", "check"]);
    assert_eq!(check.status.code(), Some(1));
    assert_eq!(out(&check), "");
    let said = err(&check);
    assert!(
        said.starts_with("Error: configuration: KAESO_PUBLIC_URL (public_url) is required"),
        "{said}"
    );
    assert_eq!(said.lines().count(), 1, "one line, no backtrace: {said}");
}

#[test]
fn a_new_master_key_is_the_only_thing_printed() {
    let key = run(&["master-key", "generate"]);
    assert!(key.status.success());
    assert_eq!(err(&key), "");
    let printed = out(&key);
    let (id, secret) = printed.trim_end().split_once(':').unwrap();
    assert!(!id.is_empty() && !secret.is_empty() && printed.lines().count() == 1);
}

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// PostgreSQL takes the connection and never answers, so the gateway is in the middle of its start.
// The shell has it ignore the signals until it listens for them, as the kernel does for process 1
// of a container.
#[test]
fn a_gateway_told_to_stop_while_it_starts_ends_by_itself() {
    for signal in ["TERM", "INT", "USR1"] {
        let postgres = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = postgres.local_addr().unwrap();
        let mut gateway = Command::new("sh")
            .args(["-c", "trap '' INT TERM USR1; exec \"$0\" serve"])
            .arg(env!("CARGO_BIN_EXE_kaeso-instance"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("KAESO_PUBLIC_URL", "https://kaeso.example.com")
            .env(
                "KAESO_MASTER_KEYS",
                "test:AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=",
            )
            .env(
                "KAESO_POSTGRES_URL",
                format!("postgres://kaeso@{address}/kaeso"),
            )
            .env("KAESO_VALKEY_URL", "redis://127.0.0.1:9")
            .env("KAESO_LISTEN", "127.0.0.1:0")
            .env("KAESO_METRICS_LISTEN", "127.0.0.1:0")
            .env("KAESO_USAGE_SPOOL_DIR", "off")
            .env("KAESO_MAIL_TRANSPORT", "log")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        postgres.set_nonblocking(true).unwrap();
        let began = Instant::now();
        let _silent = loop {
            if let Ok(connection) = postgres.accept() {
                break connection;
            }
            assert_eq!(gateway.try_wait().unwrap(), None, "it ended by itself");
            assert!(began.elapsed() < Duration::from_secs(30), "no connection");
            std::thread::sleep(Duration::from_millis(20));
        };
        let sent = Command::new("kill")
            .args(["-s", signal, &gateway.id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
        let asked = Instant::now();
        let ended = loop {
            if let Some(ended) = gateway.try_wait().unwrap() {
                break ended;
            }
            if asked.elapsed() > Duration::from_secs(5) {
                gateway.kill().unwrap();
                panic!("SIG{signal}: still there after 5 seconds");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(ended.code(), Some(0), "SIG{signal}: {ended}");
    }
}

#[test]
fn the_image_says_how_long_a_gateway_may_hand_over() {
    let dockerfile = include_str!("../../../deploy/gateway.Dockerfile");
    let seconds = kaeso_server::serve::HAND_OVER_GRACE.as_secs();
    assert!(dockerfile.contains(&format!("app.kaeso.hands-over=\"{seconds}\"")));
}

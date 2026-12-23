#![allow(clippy::unwrap_used)]

use std::process::Command;

use kaeso_testkit::services::TestServices;
use secrecy::ExposeSecret;

// As the chart's migration Job runs: a read-only root file system without a usage spool, beside
// the Services of a release named `kaeso`.
#[tokio::test]
async fn migrating_warns_neither_about_the_usage_spool_nor_about_kubernetes_variables() {
    let s = TestServices::start().await;
    let output = Command::new(env!("CARGO_BIN_EXE_kaeso-instance"))
        .arg("migrate")
        .env_clear()
        .env("KAESO_PUBLIC_URL", "https://kaeso.example.com")
        .env(
            "KAESO_MASTER_KEYS",
            "test:AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=",
        )
        .env("KAESO_POSTGRES_URL", s.pg_url.expose_secret())
        .env("KAESO_CLICKHOUSE_URL", s.clickhouse_url.expose_secret())
        .env("KAESO_CLICKHOUSE_DATABASE", &s.clickhouse_database)
        .env("KAESO_VALKEY_URL", s.valkey_url.expose_secret())
        .env("KAESO_MAIL_TRANSPORT", "log")
        .env("KAESO_USAGE_SPOOL_DIR", "/proc/kaeso")
        .env("KAESO_GATEWAY_SERVICE_HOST", "192.0.2.10")
        .env("KAESO_GATEWAY_SERVICE_PORT", "8080")
        .env("KAESO_GATEWAY_PORT", "tcp://192.0.2.10:8080")
        .env("KAESO_GATEWAY_PORT_8080_TCP_ADDR", "192.0.2.10")
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{said}");
    assert!(said.contains("Migrations are up to date."), "{said}");
    assert!(!said.contains("usage spool"), "{said}");
    assert!(!said.contains("names no setting"), "{said}");
    s.cleanup().await;
}

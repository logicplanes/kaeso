#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rustls::crypto::SupportedKxGroup;
use rustls::crypto::aws_lc_rs::{self, kx_group};
use rustls::pki_types::PrivateKeyDer;

const GATEWAY: &str = env!("CARGO_BIN_EXE_kaeso-instance");

// A server that speaks TLS with only `groups`; returns its port and its certificate's PEM file.
async fn server(groups: &[&'static dyn SupportedKxGroup], name: &str) -> (u16, std::path::PathBuf) {
    let signing_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()])
        .unwrap()
        .self_signed(&signing_key)
        .unwrap();
    let issued = rcgen::CertifiedKey { cert, signing_key };
    let pem =
        std::env::temp_dir().join(format!("kaeso-tls-check-{name}-{}.pem", std::process::id()));
    let der = STANDARD.encode(issued.cert.der());
    let lines: Vec<&str> = der
        .as_bytes()
        .chunks(64)
        .map(|l| std::str::from_utf8(l).unwrap())
        .collect();
    let text = format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        lines.join("\n")
    );
    std::fs::write(&pem, text).unwrap();
    let key = PrivateKeyDer::Pkcs8(issued.signing_key.serialize_der().into());
    let provider = rustls::crypto::CryptoProvider {
        kx_groups: groups.to_vec(),
        ..aws_lc_rs::default_provider()
    };
    let tls = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![issued.cert.der().clone()], key)
        .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let _ = acceptor.accept(tcp).await;
            });
        }
    });
    (port, pem)
}

async fn check(args: Vec<String>) -> Output {
    tokio::task::spawn_blocking(move || {
        Command::new(GATEWAY)
            .arg("tls")
            .arg("check")
            .args(args)
            .env_clear()
            .output()
            .unwrap()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_check_shows_the_post_quantum_exchange_kaeso_settles_on_without_any_settings() {
    let (port, pem) = server(&[kx_group::X25519MLKEM768], "pq").await;
    let out = check(vec![
        format!("127.0.0.1:{port}"),
        "--ca".to_owned(),
        pem.display().to_string(),
        "--require-post-quantum".to_owned(),
    ])
    .await;
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        stdout,
        format!(
            "ADDRESS\tTLS\tKEY EXCHANGE\tPOST-QUANTUM\tCERTIFICATE\n\
             127.0.0.1:{port}\tTLS 1.3\tX25519MLKEM768\tyes\tECDSA P-256\n\
             1 of 1 address settled on a post-quantum key exchange.\n"
        )
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_classical_peer_fails_the_check_only_when_post_quantum_is_required() {
    let (port, pem) = server(&[kx_group::X25519], "classical").await;
    let args = vec![
        format!("https://127.0.0.1:{port}/v1"),
        format!("--ca={}", pem.display()),
    ];
    let out = check(args.clone()).await;
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains(&format!("127.0.0.1:{port}\tTLS 1.3\tx25519\tno\t")),
        "{stdout}"
    );
    let required = check([args, vec!["--require-post-quantum".to_owned()]].concat()).await;
    assert_eq!(required.status.code(), Some(1));
    assert!(
        String::from_utf8(required.stderr)
            .unwrap()
            .contains("not every address settled on a post-quantum key exchange")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_untrusted_or_unreachable_address_is_named_and_fails_the_check() {
    let (port, _) = server(&[kx_group::X25519MLKEM768], "untrusted").await;
    let out = check(vec![format!("127.0.0.1:{port}")]).await;
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.starts_with(&format!("127.0.0.1:{port}: the TLS handshake failed")),
        "{stderr}"
    );
    let plain = check(vec!["http://kaeso.example.com".to_owned()]).await;
    assert_eq!(plain.status.code(), Some(1));
    assert!(
        String::from_utf8(plain.stderr)
            .unwrap()
            .contains("is not a TLS address")
    );
}

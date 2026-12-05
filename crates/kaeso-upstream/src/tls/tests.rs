#![allow(clippy::unwrap_used)]

use rustls::crypto::aws_lc_rs::kx_group;

use super::*;
use crate::post_quantum::provider;

#[tokio::test]
async fn a_probe_reports_the_hybrid_group_the_suite_and_the_certificate_key() {
    let (base, root, _) = provider(&[kx_group::X25519MLKEM768, kx_group::X25519]).await;
    let port = base.port().unwrap();
    let probe = probe("127.0.0.1", port, &[root], Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(
        probe,
        Probe {
            version: "TLS 1.3",
            group: "X25519MLKEM768",
            post_quantum: true,
            cipher_suite: "TLS13_AES_256_GCM_SHA384".to_owned(),
            certificate: "ECDSA P-256".to_owned(),
        }
    );
}

#[tokio::test]
async fn a_probe_of_a_classical_peer_says_its_exchange_is_not_post_quantum() {
    let (base, root, _) = provider(&[kx_group::SECP384R1]).await;
    let probe = probe(
        "127.0.0.1",
        base.port().unwrap(),
        &[root],
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert_eq!((probe.group, probe.post_quantum), ("secp384r1", false));
}

#[tokio::test]
async fn a_probe_trusts_only_the_systems_authorities_and_the_ones_it_is_given() {
    let (base, _, seen) = provider(&[kx_group::X25519MLKEM768]).await;
    let refused = probe(
        "127.0.0.1",
        base.port().unwrap(),
        &[],
        Duration::from_secs(5),
    )
    .await;
    assert!(
        matches!(refused, Err(ProbeError::Handshake(_))),
        "{refused:?}"
    );
    assert!(seen.lock().unwrap().is_empty());
    let nobody = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = nobody.local_addr().unwrap().port();
    drop(nobody);
    let closed = probe("127.0.0.1", port, &[], Duration::from_secs(5)).await;
    assert!(matches!(closed, Err(ProbeError::Connect(_))), "{closed:?}");
    assert!(matches!(
        probe("not a name", 443, &[], Duration::from_secs(5)).await,
        Err(ProbeError::Name)
    ));
}

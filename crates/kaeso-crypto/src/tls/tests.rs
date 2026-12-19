#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::io::Cursor;

use metrics_exporter_prometheus::PrometheusBuilder;
use rustls::crypto::aws_lc_rs::ALL_KX_GROUPS;
use rustls::crypto::aws_lc_rs::kx_group as aws;
use rustls::pki_types::{PrivateKeyDer, ServerName};
use rustls::version::{TLS12, TLS13};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection};

use super::*;

struct Peer {
    roots: RootCertStore,
    server: Arc<ServerConfig>,
}

fn server(
    groups: &[&'static dyn SupportedKxGroup],
    versions: &[&'static SupportedProtocolVersion],
) -> Peer {
    let signing_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["kaeso.example.com".to_owned()])
        .unwrap()
        .self_signed(&signing_key)
        .unwrap();
    let issued = rcgen::CertifiedKey { cert, signing_key };
    let mut roots = RootCertStore::empty();
    roots.add(issued.cert.der().clone()).unwrap();
    let key = PrivateKeyDer::Pkcs8(issued.signing_key.serialize_der().into());
    let provider = CryptoProvider {
        kx_groups: groups.to_vec(),
        ..aws_lc_rs::default_provider()
    };
    let server = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![issued.cert.der().clone()], key)
        .unwrap();
    Peer {
        roots,
        server: Arc::new(server),
    }
}

fn kaeso_client(peer: &Peer) -> Arc<ClientConfig> {
    Arc::new(
        ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(peer.roots.clone())
            .with_no_client_auth(),
    )
}

fn pump(
    from: &mut dyn FnMut(&mut Vec<u8>),
    to: &mut dyn FnMut(&[u8]) -> Result<(), Error>,
) -> Result<bool, Error> {
    let mut wire = Vec::new();
    from(&mut wire);
    let moved = !wire.is_empty();
    if moved {
        to(&wire)?;
    }
    Ok(moved)
}

struct Settled {
    client: NamedGroup,
    server: NamedGroup,
    version: ProtocolVersion,
    retried: bool,
}

// Runs a whole handshake in memory and says what both sides settled on.
fn handshake(client: Arc<ClientConfig>, peer: &Peer) -> Result<Settled, Error> {
    let name = ServerName::try_from("kaeso.example.com").unwrap();
    let mut c = ClientConnection::new(client, name)?;
    let mut s = ServerConnection::new(peer.server.clone())?;
    let mut flights = 0;
    while c.is_handshaking() || s.is_handshaking() {
        let to_server = pump(
            &mut |w| {
                while c.wants_write() {
                    c.write_tls(w).unwrap();
                }
            },
            &mut |bytes| {
                s.read_tls(&mut Cursor::new(bytes)).unwrap();
                s.process_new_packets().map(|_| ())
            },
        )?;
        let to_client = pump(
            &mut |w| {
                while s.wants_write() {
                    s.write_tls(w).unwrap();
                }
            },
            &mut |bytes| {
                c.read_tls(&mut Cursor::new(bytes)).unwrap();
                c.process_new_packets().map(|_| ())
            },
        )?;
        if to_server || to_client {
            flights += 1;
        }
        assert!(flights < 10, "the handshake doesn't finish");
    }
    Ok(Settled {
        client: c.negotiated_key_exchange_group().unwrap().name(),
        server: s.negotiated_key_exchange_group().unwrap().name(),
        version: c.protocol_version().unwrap(),
        retried: flights > 2,
    })
}

#[test]
fn kaeso_offers_the_hybrid_post_quantum_groups_first_and_the_classical_ones_after_them() {
    let offered: Vec<&str> = provider()
        .kx_groups
        .iter()
        .map(|g| group_name(g.name()))
        .collect();
    assert_eq!(
        offered,
        [
            "X25519MLKEM768",
            "SecP256r1MLKEM768",
            "x25519",
            "secp256r1",
            "secp384r1"
        ]
    );
    assert!(
        provider()
            .kx_groups
            .iter()
            .take(2)
            .all(|g| is_post_quantum(g.name()))
    );
    assert!(
        provider()
            .kx_groups
            .iter()
            .skip(2)
            .all(|g| !is_post_quantum(g.name()))
    );
}

#[test]
fn a_peer_with_ml_kem_settles_on_x25519mlkem768_in_one_round_trip() {
    let peer = server(ALL_KX_GROUPS, &[&TLS13, &TLS12]);
    let settled = handshake(kaeso_client(&peer), &peer).unwrap();
    assert_eq!(settled.client, NamedGroup::X25519MLKEM768);
    assert_eq!(settled.server, NamedGroup::X25519MLKEM768);
    assert_eq!(settled.version, ProtocolVersion::TLSv1_3);
    assert!(!settled.retried);
}

#[test]
fn a_peer_that_takes_only_ml_kem_hybrids_still_connects() {
    let peer = server(&[aws::X25519MLKEM768], &[&TLS13]);
    assert_eq!(
        handshake(kaeso_client(&peer), &peer).unwrap().server,
        NamedGroup::X25519MLKEM768
    );
}

#[test]
fn a_peer_that_wants_the_p256_hybrid_gets_it_after_asking_for_it() {
    let peer = server(&[aws::SECP256R1MLKEM768], &[&TLS13]);
    let settled = handshake(kaeso_client(&peer), &peer).unwrap();
    assert_eq!(settled.server, NamedGroup::secp256r1MLKEM768);
    assert_eq!(settled.client, NamedGroup::secp256r1MLKEM768);
    assert!(
        settled.retried,
        "the peer asked for that share with a HelloRetryRequest"
    );
}

#[test]
fn a_peer_without_ml_kem_gets_x25519_without_an_extra_round_trip() {
    let peer = server(&[aws::X25519, aws::SECP256R1], &[&TLS13]);
    let settled = handshake(kaeso_client(&peer), &peer).unwrap();
    assert_eq!(settled.server, NamedGroup::X25519);
    assert_eq!(
        settled.client,
        NamedGroup::X25519,
        "the client records the group it used"
    );
    assert!(
        !settled.retried,
        "the X25519 share went with the hybrid one"
    );
}

#[test]
fn peers_with_only_nist_curves_or_only_tls_1_2_still_connect() {
    let p384 = server(&[aws::SECP384R1], &[&TLS13]);
    assert_eq!(
        handshake(kaeso_client(&p384), &p384).unwrap().server,
        NamedGroup::secp384r1
    );
    let old = server(&[aws::SECP256R1], &[&TLS12]);
    let settled = handshake(kaeso_client(&old), &old).unwrap();
    assert_eq!(settled.version, ProtocolVersion::TLSv1_2);
    assert_eq!(settled.client, NamedGroup::secp256r1);
}

#[test]
fn a_peer_with_no_group_in_common_is_refused() {
    let peer = server(&[aws::MLKEM1024], &[&TLS13]);
    assert!(handshake(kaeso_client(&peer), &peer).is_err());
}

#[test]
fn each_handshake_counts_the_group_it_settled_on_once() {
    let recorder = PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    metrics::with_local_recorder(&recorder, || {
        let hybrid = server(ALL_KX_GROUPS, &[&TLS13]);
        handshake(kaeso_client(&hybrid), &hybrid).unwrap();
        handshake(kaeso_client(&hybrid), &hybrid).unwrap();
        let classical = server(&[aws::X25519], &[&TLS13]);
        handshake(kaeso_client(&classical), &classical).unwrap();
        let retried = server(&[aws::SECP384R1], &[&TLS13]);
        handshake(kaeso_client(&retried), &retried).unwrap();
        let old = server(&[aws::SECP256R1], &[&TLS12]);
        handshake(kaeso_client(&old), &old).unwrap();
    });
    let mut counted: Vec<String> = handle
        .render()
        .lines()
        .filter(|l| l.starts_with(KEY_EXCHANGES))
        .map(str::to_owned)
        .collect();
    counted.sort();
    assert_eq!(
        counted,
        [
            "kaeso_tls_key_exchanges_total{group=\"X25519MLKEM768\",post_quantum=\"true\"} 2",
            "kaeso_tls_key_exchanges_total{group=\"secp256r1\",post_quantum=\"false\"} 1",
            "kaeso_tls_key_exchanges_total{group=\"secp384r1\",post_quantum=\"false\"} 1",
            "kaeso_tls_key_exchanges_total{group=\"x25519\",post_quantum=\"false\"} 1",
        ]
    );
}

#[test]
fn installing_makes_kaesos_groups_the_process_default() {
    let installed = install();
    assert_eq!(installed.kx_groups[0].name(), NamedGroup::X25519MLKEM768);
    let again = install();
    assert!(Arc::ptr_eq(&installed, &again));
    assert_eq!(
        CryptoProvider::get_default().unwrap().kx_groups.len(),
        GROUPS.len()
    );
}

#[test]
fn every_group_kaeso_offers_has_a_name_and_only_ml_kem_counts_as_post_quantum() {
    for g in provider().kx_groups {
        assert_ne!(group_name(g.name()), "other");
    }
    assert_eq!(group_name(NamedGroup::Unknown(0x11ed)), "other");
    assert!(!is_post_quantum(NamedGroup::secp384r1));
    assert!(is_post_quantum(NamedGroup::MLKEM1024));
}

#[test]
fn certificates_are_described_by_the_key_they_prove_a_name_with() {
    let made = |alg: &'static rcgen::SignatureAlgorithm| {
        let key = rcgen::KeyPair::generate_for(alg).unwrap();
        let params = rcgen::CertificateParams::new(vec!["kaeso.example.com".to_owned()]).unwrap();
        params.self_signed(&key).unwrap().der().to_vec()
    };
    assert_eq!(
        certificate_key(&made(&rcgen::PKCS_ECDSA_P256_SHA256)),
        "ECDSA P-256"
    );
    assert_eq!(
        certificate_key(&made(&rcgen::PKCS_ECDSA_P384_SHA384)),
        "ECDSA P-384"
    );
    assert_eq!(certificate_key(&made(&rcgen::PKCS_ED25519)), "Ed25519");
    assert_eq!(certificate_key(&made(&rcgen::PKCS_RSA_SHA256)), "RSA 2048");
    assert_eq!(certificate_key(b"not a certificate"), "unreadable");
}

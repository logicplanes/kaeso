use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper_util::rt::TokioIo;
use kaeso_codecs::{EncodedRequest, HeaderList};
use kaeso_core::provider::AuthStyle;
use rustls::crypto::SupportedKxGroup;
use rustls::crypto::aws_lc_rs::{self, kx_group};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{HandshakeKind, NamedGroup};
use secrecy::SecretString;
use url::Url;

use crate::{Call, ResponseBody, Timeouts, Upstream};

pub(crate) type Seen = Arc<Mutex<Vec<NamedGroup>>>;

// What a client's first ClientHello offers: the groups it sends key shares for, in order, and
// every group it supports, in its order of preference.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Offer {
    shares: Vec<NamedGroup>,
    groups: Vec<NamedGroup>,
}

type Offers = Arc<Mutex<Vec<Offer>>>;
type Handshakes = Arc<Mutex<Vec<(NamedGroup, Option<HandshakeKind>)>>>;

// Whether `hello` holds a whole TLS record.
fn whole_record(hello: &[u8]) -> bool {
    match hello.get(3..5) {
        Some(&[high, low]) => hello.len() >= 5 + (usize::from(high) << 8 | usize::from(low)),
        _ => false,
    }
}

// The key_share (51) and supported_groups (10) extensions of the ClientHello at the start of
// `hello`, a whole TLS record; `None` for a record that isn't one.
fn offer(hello: &[u8]) -> Option<Offer> {
    let at = |i: usize| hello.get(i).copied().map(usize::from);
    let u16_at = |i: usize| Some(at(i)? << 8 | at(i + 1)?);
    if !whole_record(hello) || at(0)? != 0x16 || at(5)? != 0x01 {
        return None;
    }
    let mut i = 5 + 4 + 2 + 32;
    i += 1 + at(i)?;
    i += 2 + u16_at(i)?;
    i += 1 + at(i)?;
    let end = i + 2 + u16_at(i)?;
    i += 2;
    let mut offer = Offer::default();
    while i + 4 <= end {
        let (kind, len) = (u16_at(i)?, u16_at(i + 2)?);
        let body = i + 4;
        match kind {
            51 => {
                let mut j = body + 2;
                while j + 4 <= body + len {
                    offer.shares.push(NamedGroup::from(u16_at(j)? as u16));
                    j += 4 + u16_at(j + 2)?;
                }
            }
            10 => {
                for j in (body + 2..body + len).step_by(2) {
                    offer.groups.push(NamedGroup::from(u16_at(j)? as u16));
                }
            }
            _ => {}
        }
        i = body + len;
    }
    Some(offer)
}

// A provider that speaks TLS with only `groups` and keeps the group of every handshake.
pub(crate) async fn provider(
    groups: &[&'static dyn SupportedKxGroup],
) -> (Url, CertificateDer<'static>, Seen) {
    let (base, cert, seen, _, _) = listening(groups).await;
    (base, cert, seen)
}

// `provider`, which also keeps what every client offered in its first ClientHello and how each
// handshake went.
async fn listening(
    groups: &[&'static dyn SupportedKxGroup],
) -> (Url, CertificateDer<'static>, Seen, Offers, Handshakes) {
    let signing_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()])
        .unwrap()
        .self_signed(&signing_key)
        .unwrap();
    let issued = rcgen::CertifiedKey { cert, signing_key };
    let cert = issued.cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(issued.signing_key.serialize_der().into());
    let provider = rustls::crypto::CryptoProvider {
        kx_groups: groups.to_vec(),
        ..aws_lc_rs::default_provider()
    };
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], key)
        .unwrap();
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Seen::default();
    let offers = Offers::default();
    let handshakes = Handshakes::default();
    let (kept, offered, shook) = (seen.clone(), offers.clone(), handshakes.clone());
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let (kept, offered, shook) = (kept.clone(), offered.clone(), shook.clone());
            tokio::spawn(async move {
                let mut hello = vec![0; 1 << 14];
                loop {
                    let Ok(n) = tcp.peek(&mut hello).await else {
                        return;
                    };
                    // A whole record that isn't a ClientHello this reads is kept as an empty
                    // offer, so the test fails on the offer instead of the call's timeout.
                    if whole_record(&hello[..n]) {
                        offered
                            .lock()
                            .unwrap()
                            .push(offer(&hello[..n]).unwrap_or_default());
                        break;
                    }
                    if n == 0 || n == hello.len() {
                        return;
                    }
                    tokio::task::yield_now().await;
                }
                let Ok(tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let connection = tls.get_ref().1;
                if let Some(g) = connection.negotiated_key_exchange_group() {
                    kept.lock().unwrap().push(g.name());
                    shook
                        .lock()
                        .unwrap()
                        .push((g.name(), connection.handshake_kind()));
                }
                let service = hyper::service::service_fn(|_| async {
                    Ok::<_, Infallible>(hyper::Response::new(Full::new(Bytes::from_static(
                        b"{\"ok\":true}",
                    ))))
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(tls), service)
                    .await;
            });
        }
    });
    (
        Url::parse(&format!("https://{addr}")).unwrap(),
        cert,
        seen,
        offers,
        handshakes,
    )
}

async fn call(base: &Url, root: &CertificateDer<'static>) -> u16 {
    let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test")
        .trusting(reqwest::Certificate::from_der(root).unwrap());
    let credential = SecretString::from("sk-test");
    let resp = upstream
        .send(Call {
            base_url: base,
            auth: Some(AuthStyle::Bearer),
            guard: crate::Guard::Off,
            credential: &credential,
            sigv4: None,
            request: EncodedRequest::post_json(
                "/v1/chat/completions",
                HeaderList::new(),
                br#"{"model":"m"}"#.to_vec(),
            )
            .into(),
            stream: false,
            timeouts: Timeouts {
                request: Duration::from_secs(10),
                first_byte: Duration::from_secs(10),
                idle: Duration::from_secs(10),
            },
            max_body: 1 << 20,
        })
        .await
        .unwrap();
    assert!(matches!(resp.body, ResponseBody::Full(_)));
    resp.status
}

#[tokio::test]
async fn provider_calls_take_the_hybrid_post_quantum_group_and_still_reach_classical_providers() {
    kaeso_crypto::tls::install();
    // Kaeso's client offers the same groups to every provider: key shares for the hybrid
    // post-quantum group and X25519, in that order, and its whole order of preference.
    let offered = Offer {
        shares: vec![NamedGroup::X25519MLKEM768, NamedGroup::X25519],
        groups: vec![
            NamedGroup::X25519MLKEM768,
            NamedGroup::secp256r1MLKEM768,
            NamedGroup::X25519,
            NamedGroup::secp256r1,
            NamedGroup::secp384r1,
        ],
    };
    // Where each provider settles, and whether it had to ask for another key share first.
    let full = Some(HandshakeKind::Full);
    let retried = Some(HandshakeKind::FullWithHelloRetryRequest);
    let cases: [(&[&'static dyn SupportedKxGroup], &[_]); 5] = [
        (
            aws_lc_rs::ALL_KX_GROUPS,
            &[(NamedGroup::X25519MLKEM768, full)],
        ),
        (
            &[kx_group::X25519MLKEM768],
            &[(NamedGroup::X25519MLKEM768, full)],
        ),
        (
            &[kx_group::SECP256R1MLKEM768],
            &[(NamedGroup::secp256r1MLKEM768, retried)],
        ),
        (&[kx_group::X25519], &[(NamedGroup::X25519, full)]),
        // A classical provider that also has P-384 may pick either; rustls servers pick P-384.
        (
            &[kx_group::X25519, kx_group::SECP384R1],
            &[(NamedGroup::X25519, full), (NamedGroup::secp384r1, retried)],
        ),
    ];
    for (groups, settles) in cases {
        let (base, root, _, offers, handshakes) = listening(groups).await;
        assert_eq!(call(&base, &root).await, 200);
        let handshakes = handshakes.lock().unwrap().clone();
        assert!(
            handshakes.len() == 1 && settles.contains(&handshakes[0]),
            "{groups:?}: {handshakes:?}"
        );
        assert_eq!(
            *offers.lock().unwrap(),
            std::slice::from_ref(&offered),
            "{groups:?}"
        );
    }
}

#[test]
fn a_client_hello_is_read_whole_or_not_at_all() {
    // The record header, the handshake header, version and random, no session id, one cipher
    // suite, null compression, then supported_groups and key_share.
    let mut hello = vec![0x16, 0x03, 0x01, 0, 0, 0x01, 0, 0, 0, 0x03, 0x03];
    hello.extend([0; 32]);
    hello.extend([0, 0, 2, 0x13, 0x01, 1, 0]);
    let extensions = [
        &[0, 10, 0, 6, 0, 4, 0x11, 0xec, 0, 0x1d][..],
        &[0, 51, 0, 10, 0, 8, 0, 0x1d, 0, 4, 1, 2, 3, 4][..],
    ]
    .concat();
    hello.extend((extensions.len() as u16).to_be_bytes());
    hello.extend(&extensions);
    let record = (hello.len() - 5) as u16;
    hello[3..5].copy_from_slice(&record.to_be_bytes());
    assert_eq!(
        offer(&hello),
        Some(Offer {
            shares: vec![NamedGroup::X25519],
            groups: vec![NamedGroup::X25519MLKEM768, NamedGroup::X25519],
        })
    );
    assert!(whole_record(&hello));
    assert_eq!(offer(&hello[..hello.len() - 1]), None);
    assert!(!whole_record(&hello[..hello.len() - 1]));
    assert_eq!(offer(&hello[..3]), None);
    let mut alert = hello.clone();
    alert[0] = 0x15;
    assert!(whole_record(&alert));
    assert_eq!(offer(&alert), None);
}

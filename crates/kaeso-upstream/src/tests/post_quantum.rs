use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper_util::rt::TokioIo;
use kaeso_codecs::{EncodedRequest, HeaderList};
use kaeso_core::provider::AuthStyle;
use rustls::NamedGroup;
use rustls::crypto::SupportedKxGroup;
use rustls::crypto::aws_lc_rs::{self, kx_group};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use secrecy::SecretString;
use url::Url;

use crate::{Call, ResponseBody, Timeouts, Upstream};

pub(crate) type Seen = Arc<Mutex<Vec<NamedGroup>>>;

// A provider that speaks TLS with only `groups` and keeps the group of every handshake.
pub(crate) async fn provider(
    groups: &[&'static dyn SupportedKxGroup],
) -> (Url, CertificateDer<'static>, Seen) {
    let issued = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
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
    let kept = seen.clone();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let kept = kept.clone();
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(tcp).await else {
                    return;
                };
                if let Some(g) = tls.get_ref().1.negotiated_key_exchange_group() {
                    kept.lock().unwrap().push(g.name());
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
    (Url::parse(&format!("https://{addr}")).unwrap(), cert, seen)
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
    let cases: [(&[&'static dyn SupportedKxGroup], NamedGroup); 4] = [
        (aws_lc_rs::ALL_KX_GROUPS, NamedGroup::X25519MLKEM768),
        (&[kx_group::X25519MLKEM768], NamedGroup::X25519MLKEM768),
        (
            &[kx_group::SECP256R1MLKEM768],
            NamedGroup::secp256r1MLKEM768,
        ),
        (&[kx_group::X25519, kx_group::SECP384R1], NamedGroup::X25519),
    ];
    for (groups, expected) in cases {
        let (base, root, seen) = provider(groups).await;
        assert_eq!(call(&base, &root).await, 200);
        assert_eq!(*seen.lock().unwrap(), [expected], "{groups:?}");
    }
}

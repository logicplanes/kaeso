use std::sync::Arc;
use std::time::Duration;

use kaeso_crypto::tls;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ProtocolVersion};
use tokio::net::TcpStream;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub version: &'static str,
    pub group: &'static str,
    pub post_quantum: bool,
    pub cipher_suite: String,
    pub certificate: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error("not a host name or address")]
    Name,
    #[error("cannot connect ({0})")]
    Connect(#[source] std::io::Error),
    #[error("no answer within {0} s")]
    Timeout(u64),
    #[error("the TLS handshake failed ({0})")]
    Handshake(#[source] std::io::Error),
    #[error("cannot set up TLS ({0})")]
    Setup(#[source] rustls::Error),
}

fn config(extra_roots: &[CertificateDer<'static>]) -> Result<ClientConfig, rustls::Error> {
    let provider = Arc::new(tls::provider());
    let verifier = rustls_platform_verifier::Verifier::new_with_extra_roots(
        extra_roots.iter().cloned(),
        provider.clone(),
    )?;
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth())
}

fn version_name(v: ProtocolVersion) -> &'static str {
    match v {
        ProtocolVersion::TLSv1_3 => "TLS 1.3",
        ProtocolVersion::TLSv1_2 => "TLS 1.2",
        _ => "other",
    }
}

// Opens a TLS connection the way Kaeso's own clients do, with the system's authorities and
// `extra_roots`, and reports what the handshake settled on. It sends nothing after it.
pub async fn probe(
    host: &str,
    port: u16,
    extra_roots: &[CertificateDer<'static>],
    timeout: Duration,
) -> Result<Probe, ProbeError> {
    let host = host.trim_matches(['[', ']']);
    let name = ServerName::try_from(host.to_owned()).map_err(|_| ProbeError::Name)?;
    let config = Arc::new(config(extra_roots).map_err(ProbeError::Setup)?);
    let handshake = async {
        let tcp = TcpStream::connect((host, port))
            .await
            .map_err(ProbeError::Connect)?;
        tokio_rustls::TlsConnector::from(config)
            .connect(name, tcp)
            .await
            .map_err(ProbeError::Handshake)
    };
    let stream = tokio::time::timeout(timeout, handshake)
        .await
        .map_err(|_| ProbeError::Timeout(timeout.as_secs()))??;
    let (_, conn) = stream.get_ref();
    let group = conn.negotiated_key_exchange_group().map(|g| g.name());
    Ok(Probe {
        version: conn.protocol_version().map_or("other", version_name),
        group: group.map_or("other", tls::group_name),
        post_quantum: group.is_some_and(tls::is_post_quantum),
        cipher_suite: conn
            .negotiated_cipher_suite()
            .map(|s| format!("{:?}", s.suite()))
            .unwrap_or_default(),
        certificate: conn
            .peer_certificates()
            .and_then(<[_]>::first)
            .map_or_else(|| "none".to_owned(), |c| tls::certificate_key(c)),
    })
}

#[cfg(test)]
mod tests;

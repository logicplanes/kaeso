use std::sync::Arc;

use ::aws_lc_rs::rsa::PublicEncryptingKey;
use rustls::crypto::aws_lc_rs::{self, kx_group};
use rustls::crypto::{
    ActiveKeyExchange, CompletedKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup,
};
use rustls::ffdhe_groups::FfdheGroup;
use rustls::{Error, NamedGroup, ProtocolVersion, SupportedProtocolVersion};

pub const KEY_EXCHANGES: &str = "kaeso_tls_key_exchanges_total";

// The hybrid ML-KEM groups (RFC 10024) come first, so a peer that has them uses them and what
// is recorded today can't be decrypted later with a quantum computer; the classical groups
// after them keep every peer without ML-KEM reachable. rustls has no SecP384r1MLKEM1024 yet.
static GROUPS: [Counted; 5] = [
    Counted(kx_group::X25519MLKEM768),
    Counted(kx_group::SECP256R1MLKEM768),
    Counted(kx_group::X25519),
    Counted(kx_group::SECP256R1),
    Counted(kx_group::SECP384R1),
];

pub fn provider() -> CryptoProvider {
    CryptoProvider {
        kx_groups: GROUPS
            .iter()
            .map(|g| g as &'static dyn SupportedKxGroup)
            .collect(),
        ..aws_lc_rs::default_provider()
    }
}

// reqwest, the Valkey client and lettre take the process's default provider for every connection
// they open, so this runs first thing in `main`, before any client exists.
pub fn install() -> Arc<CryptoProvider> {
    let _ = provider().install_default();
    CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(provider()))
}

// The names of the IANA TLS Supported Groups registry, which `openssl s_client` prints too.
pub fn group_name(group: NamedGroup) -> &'static str {
    match group {
        NamedGroup::X25519MLKEM768 => "X25519MLKEM768",
        NamedGroup::secp256r1MLKEM768 => "SecP256r1MLKEM768",
        NamedGroup::MLKEM768 => "MLKEM768",
        NamedGroup::MLKEM1024 => "MLKEM1024",
        NamedGroup::X25519 => "x25519",
        NamedGroup::X448 => "x448",
        NamedGroup::secp256r1 => "secp256r1",
        NamedGroup::secp384r1 => "secp384r1",
        NamedGroup::secp521r1 => "secp521r1",
        _ => "other",
    }
}

pub fn is_post_quantum(group: NamedGroup) -> bool {
    matches!(
        group,
        NamedGroup::X25519MLKEM768
            | NamedGroup::secp256r1MLKEM768
            | NamedGroup::MLKEM768
            | NamedGroup::MLKEM1024
    )
}

// What a peer's certificate proves its name with. Every public CA still issues RSA and ECDSA
// certificates, which a quantum computer could forge, so `tls check` shows it beside the group.
pub fn certificate_key(der: &[u8]) -> String {
    use x509_cert::der::oid::ObjectIdentifier;
    use x509_cert::der::{Decode as _, Encode as _};
    let Ok(cert) = x509_cert::Certificate::from_der(der) else {
        return "unreadable".to_owned();
    };
    let spki = cert.tbs_certificate().subject_public_key_info();
    let curve = spki
        .algorithm
        .parameters
        .as_ref()
        .and_then(|p| p.decode_as::<ObjectIdentifier>().ok())
        .map(|oid| oid.to_string());
    let name = match (spki.algorithm.oid.to_string().as_str(), curve.as_deref()) {
        ("1.2.840.113549.1.1.1", _) => {
            return spki
                .to_der()
                .ok()
                .and_then(|d| PublicEncryptingKey::from_der(&d).ok())
                .map_or_else(
                    || "RSA".to_owned(),
                    |k| format!("RSA {}", k.key_size_bits()),
                );
        }
        ("1.2.840.113549.1.1.10", _) => "RSA-PSS",
        ("1.2.840.10045.2.1", Some("1.2.840.10045.3.1.7")) => "ECDSA P-256",
        ("1.2.840.10045.2.1", Some("1.3.132.0.34")) => "ECDSA P-384",
        ("1.2.840.10045.2.1", Some("1.3.132.0.35")) => "ECDSA P-521",
        ("1.2.840.10045.2.1", _) => "ECDSA",
        ("1.3.101.112", _) => "Ed25519",
        ("1.3.101.113", _) => "Ed448",
        ("2.16.840.1.101.3.4.3.17", _) => "ML-DSA-44",
        ("2.16.840.1.101.3.4.3.18", _) => "ML-DSA-65",
        ("2.16.840.1.101.3.4.3.19", _) => "ML-DSA-87",
        (oid, _) => return oid.to_owned(),
    };
    name.to_owned()
}

fn record(group: NamedGroup) {
    metrics::counter!(
        KEY_EXCHANGES,
        "group" => group_name(group),
        "post_quantum" => if is_post_quantum(group) { "true" } else { "false" },
    )
    .increment(1);
}

#[derive(Debug)]
struct Counted(&'static dyn SupportedKxGroup);

impl SupportedKxGroup for Counted {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        Ok(Box::new(Exchange(self.0.start()?)))
    }

    fn start_and_complete(&self, peer_pub_key: &[u8]) -> Result<CompletedKeyExchange, Error> {
        let done = self.0.start_and_complete(peer_pub_key)?;
        record(done.group);
        Ok(done)
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        self.0.ffdhe_group()
    }

    fn name(&self) -> NamedGroup {
        self.0.name()
    }

    fn fips(&self) -> bool {
        self.0.fips()
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        self.0.usable_for_version(version)
    }
}

// A client offers more shares than it completes; only `complete*` means the handshake used it.
struct Exchange(Box<dyn ActiveKeyExchange>);

impl ActiveKeyExchange for Exchange {
    fn complete(self: Box<Self>, peer_pub_key: &[u8]) -> Result<SharedSecret, Error> {
        let group = self.0.group();
        let secret = self.0.complete(peer_pub_key)?;
        record(group);
        Ok(secret)
    }

    fn complete_for_tls_version(
        self: Box<Self>,
        peer_pub_key: &[u8],
        tls_version: &SupportedProtocolVersion,
    ) -> Result<SharedSecret, Error> {
        let group = self.0.group();
        let secret = self.0.complete_for_tls_version(peer_pub_key, tls_version)?;
        record(group);
        Ok(secret)
    }

    fn hybrid_component(&self) -> Option<(NamedGroup, &[u8])> {
        self.0.hybrid_component()
    }

    fn complete_hybrid_component(
        self: Box<Self>,
        peer_pub_key: &[u8],
    ) -> Result<SharedSecret, Error> {
        let group = self.0.hybrid_component().map(|(g, _)| g);
        let secret = self.0.complete_hybrid_component(peer_pub_key)?;
        if let Some(group) = group {
            record(group);
        }
        Ok(secret)
    }

    fn pub_key(&self) -> &[u8] {
        self.0.pub_key()
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        self.0.ffdhe_group()
    }

    fn group(&self) -> NamedGroup {
        self.0.group()
    }
}

#[cfg(test)]
mod tests;

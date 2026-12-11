use std::collections::BTreeSet;
use std::fmt;

use aws_lc_rs::signature::{ED25519, ML_DSA_87, UnparsedPublicKey, VerificationAlgorithm};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

// Signatures that protect what an install runs: the KPMR catalogue and Kaeso's release
// manifests. Ed25519 falls to a quantum computer; ML-DSA-87 (FIPS 204, CNSA 2.0) doesn't, and
// signing with both keeps them safe while either one holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Algorithm {
    Ed25519,
    MlDsa87,
}

impl Algorithm {
    pub const ALL: [Algorithm; 2] = [Algorithm::Ed25519, Algorithm::MlDsa87];

    pub fn name(self) -> &'static str {
        match self {
            Algorithm::Ed25519 => "ed25519",
            Algorithm::MlDsa87 => "ml-dsa-87",
        }
    }

    pub fn from_name(name: &str) -> Option<Algorithm> {
        Algorithm::ALL.into_iter().find(|a| a.name() == name)
    }

    pub fn is_post_quantum(self) -> bool {
        self == Algorithm::MlDsa87
    }

    fn public_key_len(self) -> usize {
        match self {
            Algorithm::Ed25519 => 32,
            Algorithm::MlDsa87 => 2592,
        }
    }

    fn signature_len(self) -> usize {
        match self {
            Algorithm::Ed25519 => 64,
            Algorithm::MlDsa87 => 4627,
        }
    }

    fn verification(self) -> &'static dyn VerificationAlgorithm {
        match self {
            Algorithm::Ed25519 => &ED25519,
            Algorithm::MlDsa87 => &ML_DSA_87,
        }
    }
}

impl fmt::Display for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Algorithm::Ed25519 => "Ed25519",
            Algorithm::MlDsa87 => "ML-DSA-87",
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PublicKey {
    id: String,
    algorithm: Algorithm,
    key: Vec<u8>,
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PublicKey({}:{})", self.id, self.algorithm.name())
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error(
        "`{0}` is not `<key id>:<base64 Ed25519 public key>` or `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`"
    )]
    Form(String),
    #[error("the key `{0}` names the algorithm `{1}`; the algorithms are ed25519 and ml-dsa-87")]
    Algorithm(String, String),
    #[error("the key `{0}` is not a base64 {1} public key of {2} bytes")]
    Key(String, Algorithm, usize),
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.contains([',', ' ', '=', ':'])
}

impl PublicKey {
    pub fn new(id: &str, algorithm: Algorithm, base64: &str) -> Result<PublicKey, KeyError> {
        let id = id.trim();
        if !valid_id(id) {
            return Err(KeyError::Form(format!("{id}:{base64}")));
        }
        let key = STANDARD
            .decode(base64.trim())
            .ok()
            .filter(|k| k.len() == algorithm.public_key_len())
            .ok_or_else(|| KeyError::Key(id.to_owned(), algorithm, algorithm.public_key_len()))?;
        Ok(PublicKey {
            id: id.to_owned(),
            algorithm,
            key,
        })
    }

    // `<key id>:<base64>` is an Ed25519 key, the only form key lists had before ML-DSA-87;
    // `<key id>:<algorithm>:<base64>` names the algorithm. Base64 has no `:`.
    pub fn parse(entry: &str) -> Result<PublicKey, KeyError> {
        let form = || KeyError::Form(entry.trim().to_owned());
        let mut parts = entry.trim().splitn(3, ':');
        let (Some(id), Some(second)) = (parts.next(), parts.next()) else {
            return Err(form());
        };
        match parts.next() {
            None => PublicKey::new(id, Algorithm::Ed25519, second),
            Some(key) => {
                let algorithm = Algorithm::from_name(second.trim()).ok_or_else(|| {
                    KeyError::Algorithm(id.trim().to_owned(), second.trim().to_owned())
                })?;
                PublicKey::new(id, algorithm, key)
            }
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    fn verifies(&self, message: &[u8], signature: &[u8]) -> bool {
        signature.len() == self.algorithm.signature_len()
            && UnparsedPublicKey::new(self.algorithm.verification(), &self.key)
                .verify(message, signature)
                .is_ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub algorithm: Algorithm,
    pub key_id: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignatureError {
    #[error("it is not signed")]
    Missing,
    #[error("its signature is not `<algorithm>=<key id>:<base64>`, separated by commas")]
    Malformed,
    #[error("it is signed with `{0}`, a key this install does not trust")]
    UnknownKey(String),
    #[error("the {1} signature of `{0}` does not match it")]
    Mismatch(String, Algorithm),
    #[error("it lacks the {1} signature of `{0}`, which this install requires")]
    Incomplete(String, Algorithm),
}

// A signature line holds comma-separated `<algorithm>=<key id>:<base64>`. KPMR's header starts
// with `keyid=<id>, ed25519=<base64>`, the form gateways before ML-DSA-87 read, and those
// gateways skip the parts they don't know; so does this parser, for algorithms after these.
// While KPMR rotates its key the header repeats that pair, one per key, and each signature
// belongs to the `keyid` before it.
pub fn parse_line(line: &str) -> Result<Vec<Signature>, SignatureError> {
    let mut key_ids = Vec::new();
    let mut legacy = Vec::new();
    let mut signatures = Vec::new();
    for part in line.split(',') {
        let Some((name, value)) = part.trim().split_once('=') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if name == "keyid" {
            key_ids.push(value.to_owned());
            continue;
        }
        let Some(algorithm) = Algorithm::from_name(name) else {
            continue;
        };
        let (key_id, encoded) = match value.split_once(':') {
            Some((id, sig)) if valid_id(id) => (Some(id.to_owned()), sig),
            Some(_) => return Err(SignatureError::Malformed),
            None => (None, value),
        };
        let bytes = STANDARD
            .decode(encoded)
            .ok()
            .filter(|b| b.len() == algorithm.signature_len())
            .ok_or(SignatureError::Malformed)?;
        match key_id {
            Some(key_id) => signatures.push(Signature {
                algorithm,
                key_id,
                bytes,
            }),
            None => legacy.push((key_ids.len(), algorithm, bytes)),
        }
    }
    let legacy = legacy
        .into_iter()
        .map(|(ids_before, algorithm, bytes)| {
            let key_id = ids_before
                .checked_sub(1)
                .and_then(|last| key_ids.get(last))
                .or_else(|| key_ids.first())
                .cloned()
                .ok_or(SignatureError::Malformed)?;
            Ok(Signature {
                algorithm,
                key_id,
                bytes,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    signatures.splice(0..0, legacy);
    if signatures.is_empty() {
        return Err(SignatureError::Malformed);
    }
    Ok(signatures)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    pub key_id: String,
    pub algorithms: Vec<Algorithm>,
}

// Keys with the same id belong to one signer. A signer this install trusts must have a valid
// signature for every algorithm the install holds a key of under its id: once an ML-DSA-87 key
// joins an Ed25519 key's id, a message stripped of its ML-DSA-87 signature fails. A signature of
// a trusted key that doesn't match fails everything, and at least one trusted signer must pass.
pub fn verify(
    message: &[u8],
    signatures: &[Signature],
    keys: &[PublicKey],
) -> Result<Verified, SignatureError> {
    if signatures.is_empty() {
        return Err(SignatureError::Missing);
    }
    let signers: BTreeSet<&str> = signatures
        .iter()
        .map(|s| s.key_id.as_str())
        .filter(|id| keys.iter().any(|k| k.id == *id))
        .collect();
    let mut passed = None;
    for id in signers {
        let mut algorithms: Vec<Algorithm> = keys
            .iter()
            .filter(|k| k.id == id)
            .map(|k| k.algorithm)
            .collect();
        algorithms.sort_unstable();
        algorithms.dedup();
        for &algorithm in &algorithms {
            let trusted: Vec<&PublicKey> = keys
                .iter()
                .filter(|k| k.id == id && k.algorithm == algorithm)
                .collect();
            let mut theirs = signatures
                .iter()
                .filter(|s| s.key_id == id && s.algorithm == algorithm)
                .peekable();
            if theirs.peek().is_none() {
                return Err(SignatureError::Incomplete(id.to_owned(), algorithm));
            }
            for signature in theirs {
                if !trusted
                    .iter()
                    .any(|k| k.verifies(message, &signature.bytes))
                {
                    return Err(SignatureError::Mismatch(id.to_owned(), algorithm));
                }
            }
        }
        passed.get_or_insert(Verified {
            key_id: id.to_owned(),
            algorithms,
        });
    }
    passed.ok_or_else(|| {
        SignatureError::UnknownKey(
            signatures
                .first()
                .map(|s| s.key_id.clone())
                .unwrap_or_default(),
        )
    })
}

#[cfg(test)]
mod tests;

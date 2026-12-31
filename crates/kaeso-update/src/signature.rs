use kaeso_crypto::signature::{self, PublicKey, SignatureError, Verified};

pub const ASSET: &str = "release.json.sig";
pub const MAX_BYTES: usize = 64 * 1024;

// One key per line, in the key list form `<key id>:<base64 Ed25519 key>` or
// `<key id>:ml-dsa-87:<base64 key>`; scripts/release-signature.mjs signs with the same list.
pub(crate) const KEYS: &str = include_str!("../data/release-keys.txt");

pub fn built_in_keys() -> Vec<PublicKey> {
    KEYS.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| PublicKey::parse(l).ok())
        .collect()
}

// Without trusted keys nothing is required, as before releases were signed; with them,
// `release.json.sig` must hold a valid signature of every algorithm listed under a key id.
pub fn verify(
    manifest: &[u8],
    signature: Option<&[u8]>,
    keys: &[PublicKey],
) -> Result<Option<Verified>, SignatureError> {
    if keys.is_empty() {
        return Ok(None);
    }
    let line = signature
        .map(|s| String::from_utf8_lossy(s).trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or(SignatureError::Missing)?;
    signature::verify(manifest, &signature::parse_line(&line)?, keys).map(Some)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _, ML_DSA_87_SIGNING, PqdsaKeyPair};
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use kaeso_crypto::signature::Algorithm;

    use super::*;

    #[test]
    fn every_built_in_release_key_parses() {
        let lines = KEYS.lines().filter(|l| !l.trim().is_empty()).count();
        assert_eq!(built_in_keys().len(), lines);
    }

    #[test]
    fn without_trusted_keys_a_release_needs_no_signature_and_with_them_both_halves() {
        let manifest = br#"{"schema":1}"#;
        assert_eq!(verify(manifest, None, &[]), Ok(None));
        let ed = Ed25519KeyPair::from_seed_unchecked(&[5; 32]).unwrap();
        let pq = PqdsaKeyPair::from_seed(&ML_DSA_87_SIGNING, &[5; 32]).unwrap();
        let keys = [
            PublicKey::parse(&format!("release-1:{}", STANDARD.encode(ed.public_key()))).unwrap(),
            PublicKey::parse(&format!(
                "release-1:ml-dsa-87:{}",
                STANDARD.encode(pq.public_key())
            ))
            .unwrap(),
        ];
        let mut pq_sig = vec![0; 4627];
        pq.sign(manifest, &mut pq_sig).unwrap();
        let line = format!(
            "ed25519=release-1:{}, ml-dsa-87=release-1:{}\n",
            STANDARD.encode(ed.sign(manifest)),
            STANDARD.encode(&pq_sig)
        );
        let verified = verify(manifest, Some(line.as_bytes()), &keys)
            .unwrap()
            .unwrap();
        assert_eq!(
            verified.algorithms,
            [Algorithm::Ed25519, Algorithm::MlDsa87]
        );
        assert_eq!(verify(manifest, None, &keys), Err(SignatureError::Missing));
        assert_eq!(
            verify(manifest, Some(b" \n"), &keys),
            Err(SignatureError::Missing)
        );
        let ed_only = format!("ed25519=release-1:{}", STANDARD.encode(ed.sign(manifest)));
        assert_eq!(
            verify(manifest, Some(ed_only.as_bytes()), &keys),
            Err(SignatureError::Incomplete(
                "release-1".into(),
                Algorithm::MlDsa87
            ))
        );
        assert!(verify(br#"{"schema":2}"#, Some(line.as_bytes()), &keys).is_err());
    }
}

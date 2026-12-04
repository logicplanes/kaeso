use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use secrecy::{ExposeSecret, SecretBox};

use crate::CryptoError;
use crate::random::random_bytes;

pub const SEED_LEN: usize = 32;
pub const PUBLIC_KEY_LEN: usize = 32;

pub struct Ed25519Signer {
    pair: Ed25519KeyPair,
    public: [u8; PUBLIC_KEY_LEN],
}

impl std::fmt::Debug for Ed25519Signer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ed25519Signer({})", crate::random::hex(&self.public))
    }
}

pub fn new_seed() -> SecretBox<[u8; SEED_LEN]> {
    SecretBox::new(Box::new(random_bytes::<SEED_LEN>()))
}

impl Ed25519Signer {
    pub fn from_seed(seed: &SecretBox<[u8; SEED_LEN]>) -> Result<Ed25519Signer, CryptoError> {
        Ed25519Signer::from_seed_bytes(seed.expose_secret())
    }

    pub fn from_seed_bytes(seed: &[u8]) -> Result<Ed25519Signer, CryptoError> {
        if seed.len() != SEED_LEN {
            return Err(CryptoError::Malformed);
        }
        let pair = Ed25519KeyPair::from_seed_unchecked(seed).map_err(|_| CryptoError::Malformed)?;
        let public = pair
            .public_key()
            .as_ref()
            .try_into()
            .map_err(|_| CryptoError::Malformed)?;
        Ok(Ed25519Signer { pair, public })
    }

    pub fn public_key(&self) -> [u8; PUBLIC_KEY_LEN] {
        self.public
    }

    pub fn sign(&self, message: &[u8]) -> Result<[u8; 64], CryptoError> {
        let signature = self.pair.try_sign(message).map_err(|_| CryptoError::Sign)?;
        signature.as_ref().try_into().map_err(|_| CryptoError::Sign)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signature::{Algorithm, PublicKey, Signature, verify};
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    #[test]
    fn signs_what_the_signature_check_accepts() {
        let seed = new_seed();
        let signer = Ed25519Signer::from_seed(&seed).unwrap();
        let message = b"kaeso feedback";
        let signature = signer.sign(message).unwrap();
        let key = PublicKey::new(
            "k",
            Algorithm::Ed25519,
            &STANDARD.encode(signer.public_key()),
        )
        .unwrap();
        let signed = Signature {
            key_id: "k".to_owned(),
            algorithm: Algorithm::Ed25519,
            bytes: signature.to_vec(),
        };
        assert!(
            verify(
                message,
                std::slice::from_ref(&signed),
                std::slice::from_ref(&key)
            )
            .is_ok()
        );
        assert!(verify(b"something else", &[signed], &[key]).is_err());
    }

    #[test]
    fn the_same_seed_is_the_same_key_and_a_short_seed_is_refused() {
        let a = Ed25519Signer::from_seed_bytes(&[42; 32]).unwrap();
        let b = Ed25519Signer::from_seed_bytes(&[42; 32]).unwrap();
        assert_eq!(a.public_key(), b.public_key());
        assert_eq!(
            crate::random::hex(&a.public_key()),
            "197f6b23e16c8532c6abc838facd5ea789be0c76b2920334039bfa8b3d368d61"
        );
        assert!(Ed25519Signer::from_seed_bytes(&[42; 31]).is_err());
        assert!(!format!("{a:?}").contains("2a2a"));
    }
}

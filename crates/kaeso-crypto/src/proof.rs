use std::time::Instant;

use argon2::{Algorithm, Argon2, Block, Params, Version};
use sha2::{Digest, Sha256};

// A server's challenge can't make a gateway spend more than this: a release server or a mirror
// that asked for more would turn every feedback into minutes of CPU and hundreds of MB.
pub const MAX_MEMORY_KIB: u32 = 65_536;
pub const MAX_PASSES: u32 = 3;
pub const MAX_BITS: u32 = 12;
pub const SALT_LEN: usize = 16;
const HASH_LEN: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub memory_kib: u32,
    pub passes: u32,
    pub bits: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProofError {
    #[error("the proof of work asks for more memory, passes or bits than a gateway spends")]
    TooHard,
    #[error("the proof of work's parameters are not valid")]
    Invalid,
    #[error("the proof of work wasn't found in time")]
    TimedOut,
}

impl Work {
    fn check(self, salt: &[u8]) -> Result<Argon2<'static>, ProofError> {
        if self.memory_kib > MAX_MEMORY_KIB || self.passes > MAX_PASSES || self.bits > MAX_BITS {
            return Err(ProofError::TooHard);
        }
        if salt.len() != SALT_LEN || self.passes == 0 {
            return Err(ProofError::Invalid);
        }
        let params = Params::new(self.memory_kib, self.passes, 1, Some(HASH_LEN))
            .map_err(|_| ProofError::Invalid)?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

// SHA-256 of the challenge and of the body, then the nonce big-endian: the proof is bound to this
// one challenge and this exact body, so it can't be reused for another message.
pub fn input(challenge: &str, body: &[u8], nonce: u64) -> [u8; 72] {
    let mut out = [0u8; 72];
    let (head, rest) = out.split_at_mut(32);
    let (middle, tail) = rest.split_at_mut(32);
    head.copy_from_slice(&Sha256::digest(challenge.as_bytes()));
    middle.copy_from_slice(&Sha256::digest(body));
    tail.copy_from_slice(&nonce.to_be_bytes());
    out
}

pub fn leading_zero_bits(hash: &[u8]) -> u32 {
    let mut bits = 0;
    for byte in hash {
        if *byte == 0 {
            bits += 8;
        } else {
            return bits + byte.leading_zeros();
        }
    }
    bits
}

pub fn hash(
    work: Work,
    salt: &[u8],
    challenge: &str,
    body: &[u8],
    nonce: u64,
) -> Result<[u8; HASH_LEN], ProofError> {
    let argon = work.check(salt)?;
    let mut out = [0u8; HASH_LEN];
    argon
        .hash_password_into(&input(challenge, body, nonce), salt, &mut out)
        .map_err(|_| ProofError::Invalid)?;
    Ok(out)
}

pub fn verify(work: Work, salt: &[u8], challenge: &str, body: &[u8], nonce: u64) -> bool {
    hash(work, salt, challenge, body, nonce).is_ok_and(|h| leading_zero_bits(&h) >= work.bits)
}

// Blocking: run it off the async runtime. The memory is allocated once and reused for every try.
pub fn solve(
    work: Work,
    salt: &[u8],
    challenge: &str,
    body: &[u8],
    deadline: Instant,
) -> Result<u64, ProofError> {
    let argon = work.check(salt)?;
    let mut blocks = vec![Block::default(); work.memory_kib as usize];
    let mut out = [0u8; HASH_LEN];
    let mut password = input(challenge, body, 0);
    for nonce in 0..u64::MAX {
        if Instant::now() >= deadline {
            return Err(ProofError::TimedOut);
        }
        password
            .split_at_mut(64)
            .1
            .copy_from_slice(&nonce.to_be_bytes());
        argon
            .hash_password_into_with_memory(&password, salt, &mut out, blocks.as_mut_slice())
            .map_err(|_| ProofError::Invalid)?;
        if leading_zero_bits(&out) >= work.bits {
            return Ok(nonce);
        }
    }
    Err(ProofError::TimedOut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    // The shared test vector of the receiver at update.kaeso.app: the same challenge, body and
    // salt give the same nonce and hash in Node.js's argon2id.
    const CHALLENGE: &str = "v1.eyJrIjoiZXhhbXBsZSJ9.AAAAAAAAAAAAAAAAAAAAAA";
    const BODY: &str = r#"{"schema":1,"kind":"problem","message":"The request log stays empty after I added a key.","reply_to":"owner@example.com","details":{"version":"0.7.5","deploy":"compose","browser":"Firefox 140","system":"macOS","page":"/orgs/$org/projects/$project/logs"}}"#;
    const WORK: Work = Work {
        memory_kib: 8192,
        passes: 1,
        bits: 7,
    };

    fn hex(bytes: &[u8]) -> String {
        crate::random::hex(bytes)
    }

    #[test]
    fn matches_the_receivers_vector() {
        let salt = [1u8; 16];
        let deadline = Instant::now() + Duration::from_secs(120);
        let nonce = solve(WORK, &salt, CHALLENGE, BODY.as_bytes(), deadline).unwrap();
        assert_eq!(nonce, 242);
        assert_eq!(
            hex(&hash(WORK, &salt, CHALLENGE, BODY.as_bytes(), nonce).unwrap()),
            "007513874535d4cda2c0cfa3c17bae3e09c5c38f8e9a5dcf606515448bce22a4"
        );
        assert!(verify(WORK, &salt, CHALLENGE, BODY.as_bytes(), 242));
        assert!(!verify(WORK, &salt, CHALLENGE, BODY.as_bytes(), 241));
        assert!(!verify(WORK, &salt, CHALLENGE, b"{}", 242));
        assert!(!verify(WORK, &salt, "v1.other", BODY.as_bytes(), 242));
    }

    #[test]
    fn counts_leading_zero_bits_from_the_first_bytes_high_bit() {
        assert_eq!(leading_zero_bits(&[0x00, 0x75]), 9);
        assert_eq!(leading_zero_bits(&[0x80]), 0);
        assert_eq!(leading_zero_bits(&[0x01]), 7);
        assert_eq!(leading_zero_bits(&[0, 0]), 16);
    }

    #[test]
    fn refuses_work_beyond_a_gateways_limits_and_gives_up_in_time() {
        let salt = [1u8; 16];
        let far = Instant::now() + Duration::from_secs(60);
        for hard in [
            Work {
                memory_kib: MAX_MEMORY_KIB + 1,
                ..WORK
            },
            Work {
                passes: MAX_PASSES + 1,
                ..WORK
            },
            Work {
                bits: MAX_BITS + 1,
                ..WORK
            },
        ] {
            assert_eq!(solve(hard, &salt, "c", b"b", far), Err(ProofError::TooHard));
        }
        assert_eq!(
            solve(WORK, &[1u8; 8], "c", b"b", far),
            Err(ProofError::Invalid)
        );
        let cheap = Work {
            memory_kib: 64,
            passes: 1,
            bits: MAX_BITS,
        };
        assert_eq!(
            solve(cheap, &salt, "c", b"b", Instant::now()),
            Err(ProofError::TimedOut)
        );
    }
}

// aws-lc picks the fastest SHA-256 the CPU runs, also with AVX2 alone where it has no SHA
// extensions; the hash is the same either way.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, data);
    let mut out = [0u8; 32];
    out.copy_from_slice(digest.as_ref());
    out
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    #[test]
    fn hashes_as_sha256_does_at_every_length() {
        let data: Vec<u8> = (0..=250u8).cycle().step_by(31).take(5000).collect();
        for len in [0, 1, 55, 56, 63, 64, 65, 511, 512, 4096, 5000] {
            let part = data.get(..len).unwrap_or_default();
            let expected: [u8; 32] = Sha256::digest(part).into();
            assert_eq!(sha256(part), expected, "{len}");
        }
        assert_eq!(
            sha256(b"abc").map(|b| format!("{b:02x}")).concat(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

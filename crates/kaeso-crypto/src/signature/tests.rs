#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _, ML_DSA_87_SIGNING, PqdsaKeyPair};

use super::*;

struct Signer {
    id: &'static str,
    ed: Ed25519KeyPair,
    pq: PqdsaKeyPair,
}

impl Signer {
    fn new(id: &'static str, seed: u8) -> Signer {
        Signer {
            id,
            ed: Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap(),
            pq: PqdsaKeyPair::from_seed(&ML_DSA_87_SIGNING, &[seed; 32]).unwrap(),
        }
    }

    fn ed_key(&self) -> String {
        format!(
            "{}:{}",
            self.id,
            STANDARD.encode(self.ed.public_key().as_ref())
        )
    }

    fn pq_key(&self) -> String {
        format!(
            "{}:ml-dsa-87:{}",
            self.id,
            STANDARD.encode(self.pq.public_key().as_ref())
        )
    }

    fn ed_sig(&self, msg: &[u8]) -> String {
        STANDARD.encode(self.ed.sign(msg).as_ref())
    }

    fn pq_sig(&self, msg: &[u8]) -> String {
        let mut sig = vec![0; 4627];
        let n = self.pq.sign(msg, &mut sig).unwrap();
        STANDARD.encode(&sig[..n])
    }

    // KPMR's header: the two parts gateways before ML-DSA-87 read, then the ML-DSA-87 one.
    fn kpmr_line(&self, msg: &[u8]) -> String {
        format!(
            "keyid={}, ed25519={}, ml-dsa-87={}:{}",
            self.id,
            self.ed_sig(msg),
            self.id,
            self.pq_sig(msg)
        )
    }
}

fn keys(entries: &[String]) -> Vec<PublicKey> {
    entries
        .iter()
        .map(|e| PublicKey::parse(e).unwrap())
        .collect()
}

fn check(msg: &[u8], line: &str, trusted: &[PublicKey]) -> Result<Verified, SignatureError> {
    verify(msg, &parse_line(line)?, trusted)
}

const MSG: &[u8] = b"{\"format\":1}";

#[test]
fn a_key_list_entry_is_ed25519_unless_it_names_its_algorithm() {
    let s = Signer::new("kpmr-2026-10", 1);
    let ed = PublicKey::parse(&s.ed_key()).unwrap();
    assert_eq!(
        (ed.id(), ed.algorithm()),
        ("kpmr-2026-10", Algorithm::Ed25519)
    );
    let pq = PublicKey::parse(&s.pq_key()).unwrap();
    assert_eq!(
        (pq.id(), pq.algorithm()),
        ("kpmr-2026-10", Algorithm::MlDsa87)
    );
    let named = format!("k:ed25519:{}", STANDARD.encode(s.ed.public_key().as_ref()));
    assert_eq!(
        PublicKey::parse(&named).unwrap().algorithm(),
        Algorithm::Ed25519
    );
    assert_eq!(format!("{pq:?}"), "PublicKey(kpmr-2026-10:ml-dsa-87)");
}

#[test]
fn malformed_key_list_entries_say_what_is_wrong() {
    assert_eq!(
        PublicKey::parse("no-colon").unwrap_err().to_string(),
        "`no-colon` is not `<key id>:<base64 Ed25519 public key>` or `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`"
    );
    assert_eq!(
        PublicKey::parse("k:rsa:AAAA").unwrap_err().to_string(),
        "the key `k` names the algorithm `rsa`; the algorithms are ed25519 and ml-dsa-87"
    );
    assert_eq!(
        PublicKey::parse("k:short").unwrap_err().to_string(),
        "the key `k` is not a base64 Ed25519 public key of 32 bytes"
    );
    let ed = STANDARD.encode([7; 32]);
    assert_eq!(
        PublicKey::parse(&format!("k:ml-dsa-87:{ed}"))
            .unwrap_err()
            .to_string(),
        "the key `k` is not a base64 ML-DSA-87 public key of 2592 bytes"
    );
    for id in ["", "a b", "a=b", "a,b"] {
        assert!(
            matches!(
                PublicKey::new(id, Algorithm::Ed25519, &ed),
                Err(KeyError::Form(_))
            ),
            "{id:?}"
        );
    }
}

#[test]
fn a_gateway_that_trusts_only_the_ed25519_key_verifies_a_hybrid_line_as_before() {
    let s = Signer::new("kpmr-2026-10", 1);
    let trusted = keys(&[s.ed_key()]);
    let verified = check(MSG, &s.kpmr_line(MSG), &trusted).unwrap();
    assert_eq!(verified.algorithms, [Algorithm::Ed25519]);
    let legacy = format!("keyid={}, ed25519={}", s.id, s.ed_sig(MSG));
    assert_eq!(
        check(MSG, &legacy, &trusted).unwrap().key_id,
        "kpmr-2026-10"
    );
}

#[test]
fn once_an_ml_dsa_key_joins_the_signer_both_signatures_must_verify() {
    let s = Signer::new("kpmr-2026-10", 1);
    let trusted = keys(&[s.ed_key(), s.pq_key()]);
    let verified = check(MSG, &s.kpmr_line(MSG), &trusted).unwrap();
    assert_eq!(
        verified.algorithms,
        [Algorithm::Ed25519, Algorithm::MlDsa87]
    );

    let stripped = format!("keyid={}, ed25519={}", s.id, s.ed_sig(MSG));
    assert_eq!(
        check(MSG, &stripped, &trusted),
        Err(SignatureError::Incomplete(
            "kpmr-2026-10".into(),
            Algorithm::MlDsa87
        ))
    );
    let only_pq = format!("ml-dsa-87={}:{}", s.id, s.pq_sig(MSG));
    assert_eq!(
        check(MSG, &only_pq, &trusted),
        Err(SignatureError::Incomplete(
            "kpmr-2026-10".into(),
            Algorithm::Ed25519
        ))
    );
    assert_eq!(
        SignatureError::Incomplete("kpmr-2026-10".into(), Algorithm::MlDsa87).to_string(),
        "it lacks the ML-DSA-87 signature of `kpmr-2026-10`, which this install requires"
    );
}

#[test]
fn a_changed_message_or_a_signature_from_another_key_fails_either_half() {
    let s = Signer::new("kpmr-2026-10", 1);
    let other = Signer::new("kpmr-2026-10", 2);
    let trusted = keys(&[s.ed_key(), s.pq_key()]);
    assert_eq!(
        check(b"{\"format\":2}", &s.kpmr_line(MSG), &trusted),
        Err(SignatureError::Mismatch(
            "kpmr-2026-10".into(),
            Algorithm::Ed25519
        ))
    );
    let forged_pq = format!(
        "keyid={}, ed25519={}, ml-dsa-87={}:{}",
        s.id,
        s.ed_sig(MSG),
        s.id,
        other.pq_sig(MSG)
    );
    assert_eq!(
        check(MSG, &forged_pq, &trusted),
        Err(SignatureError::Mismatch(
            "kpmr-2026-10".into(),
            Algorithm::MlDsa87
        ))
    );
    let forged_ed = format!(
        "keyid={}, ed25519={}, ml-dsa-87={}:{}",
        s.id,
        other.ed_sig(MSG),
        s.id,
        s.pq_sig(MSG)
    );
    assert_eq!(
        check(MSG, &forged_ed, &trusted),
        Err(SignatureError::Mismatch(
            "kpmr-2026-10".into(),
            Algorithm::Ed25519
        ))
    );
}

#[test]
fn signatures_of_keys_nobody_trusts_are_refused_and_other_algorithms_skipped() {
    let s = Signer::new("own-registry", 3);
    let kpmr = Signer::new("kpmr-2026-10", 1);
    let trusted = keys(&[kpmr.ed_key()]);
    assert_eq!(
        check(MSG, &s.kpmr_line(MSG), &trusted),
        Err(SignatureError::UnknownKey("own-registry".into()))
    );
    let future = format!(
        "{}, slh-dsa-shake-256f=kpmr-2026-10:AAAA",
        kpmr.kpmr_line(MSG)
    );
    assert!(check(MSG, &future, &trusted).is_ok());
    let both = format!(
        "{}, ed25519={}:{}",
        kpmr.kpmr_line(MSG),
        s.id,
        s.ed_sig(MSG)
    );
    assert_eq!(check(MSG, &both, &trusted).unwrap().key_id, "kpmr-2026-10");
}

#[test]
fn a_key_listed_twice_under_one_id_takes_a_signature_of_either() {
    let s = Signer::new("kpmr-2026-10", 1);
    let rotated = Signer::new("kpmr-2026-10", 4);
    let trusted = keys(&[s.ed_key(), rotated.ed_key()]);
    let line = format!("keyid={}, ed25519={}", s.id, rotated.ed_sig(MSG));
    assert!(check(MSG, &line, &trusted).is_ok());
}

#[test]
fn lines_that_are_not_signature_lines_are_malformed() {
    let s = Signer::new("k", 1);
    for line in [
        "",
        "keyid=k",
        &format!("ed25519={}", s.ed_sig(MSG)),
        "keyid=k, ed25519=not-base64!",
        "keyid=k, ed25519=AAAA",
        "ml-dsa-87=k:AAAA",
        &format!("ml-dsa-87=a b:{}", s.pq_sig(MSG)),
    ] {
        assert_eq!(parse_line(line), Err(SignatureError::Malformed), "{line:?}");
    }
    assert_eq!(
        verify(MSG, &[], &keys(&[s.ed_key()])),
        Err(SignatureError::Missing)
    );
}

#[test]
fn a_hybrid_signature_made_with_nodes_crypto_verifies() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("node.json")).unwrap();
    let message = fixture["message"].as_str().unwrap().as_bytes();
    let trusted: Vec<PublicKey> = fixture["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| PublicKey::parse(k.as_str().unwrap()).unwrap())
        .collect();
    let line = fixture["signature"].as_str().unwrap();
    let verified = check(message, line, &trusted).unwrap();
    assert_eq!(
        verified.algorithms,
        [Algorithm::Ed25519, Algorithm::MlDsa87]
    );
    let mut changed = message.to_vec();
    changed[2] ^= 1;
    assert!(check(&changed, line, &trusted).is_err());
}

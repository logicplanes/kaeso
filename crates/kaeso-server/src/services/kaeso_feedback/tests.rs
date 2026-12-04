#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;

// The receiver's shared vector (kaeso-update's tests check the same bytes): seed 42 × 32,
// 2026-12-04 12:00 UTC, nonce bytes 0 to 15.
const CREATED: i64 = 1_796_385_600;
const NONCE: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const CHALLENGE: &str = "v1.eyJrIjoiZXhhbXBsZSJ9.AAAAAAAAAAAAAAAAAAAAAA";
const KEYID: &str = "GX9rI-FshTLGq8g4-s1ep4m-DHaykgM0A5v6iz02jWE";

fn signer() -> Ed25519Signer {
    Ed25519Signer::from_seed_bytes(&[42; 32]).unwrap()
}

fn sample() -> Feedback {
    Feedback {
        schema: 1,
        kind: "problem".into(),
        message: "The request log stays empty after I added a key.".into(),
        reply_to: Some("owner@example.com".into()),
        details: Some(Details {
            version: "0.7.5".into(),
            deploy: "compose".into(),
            browser: Some("Firefox 140".into()),
            system: Some("macOS".into()),
            page: "/orgs/$org/projects/$project/logs".into(),
        }),
    }
}

fn header<'a>(headers: &'a [(&'static str, String)], name: &str) -> &'a str {
    headers.iter().find(|(n, _)| *n == name).unwrap().1.as_str()
}

#[test]
fn the_body_is_these_keys_in_this_order() {
    assert_eq!(
        String::from_utf8(sample().body().unwrap()).unwrap(),
        r#"{"schema":1,"kind":"problem","message":"The request log stays empty after I added a key.","reply_to":"owner@example.com","details":{"version":"0.7.5","deploy":"compose","browser":"Firefox 140","system":"macOS","page":"/orgs/$org/projects/$project/logs"}}"#
    );
    let bare = Feedback {
        reply_to: None,
        details: None,
        ..sample()
    };
    assert_eq!(
        String::from_utf8(bare.body().unwrap()).unwrap(),
        r#"{"schema":1,"kind":"problem","message":"The request log stays empty after I added a key.","reply_to":null,"details":null}"#
    );
}

#[test]
fn a_feedback_is_signed_as_the_receiver_checks_it() {
    let body = sample().body().unwrap();
    let headers = signature_headers(
        &signer(),
        &Request {
            path: FEEDBACK_PATH,
            body: &body,
            proof: Some((CHALLENGE, 242)),
            created: CREATED,
            nonce: NONCE,
        },
    )
    .unwrap();
    assert_eq!(
        header(&headers, "content-digest"),
        "sha-256=:bHC3q9/UTYuHktbK6aX94m61vcDtLFqTbx0M11awsbI=:"
    );
    assert_eq!(header(&headers, "kaeso-challenge"), CHALLENGE);
    assert_eq!(header(&headers, "kaeso-proof"), "242");
    assert_eq!(
        header(&headers, "signature-input"),
        format!(
            "kaeso=(\"@method\" \"@path\" \"content-digest\" \"kaeso-challenge\" \"kaeso-proof\");created={CREATED};nonce=\"AAECAwQFBgcICQoLDA0ODw\";keyid=\"{KEYID}\";alg=\"ed25519\";tag=\"kaeso-feedback\""
        )
    );
    assert_eq!(
        header(&headers, "signature"),
        "kaeso=:BlKskvP98RA2C8IGO5R1ppjjKLQJGgo0xRu3M/LsjUM+8gSX3zq/ggUB4/XmqfXicXGhe6qP4JrBYS1xj2bbDA==:"
    );
}

#[test]
fn a_registration_is_signed_by_the_key_it_registers() {
    let body = br#"{"schema":1}"#;
    let headers = signature_headers(
        &signer(),
        &Request {
            path: KEYS_PATH,
            body,
            proof: None,
            created: CREATED,
            nonce: NONCE,
        },
    )
    .unwrap();
    assert!(!headers.iter().any(|(n, _)| n.starts_with("kaeso-")));
    assert_eq!(
        header(&headers, "signature-input"),
        format!(
            "kaeso=(\"@method\" \"@path\" \"content-digest\");created={CREATED};nonce=\"AAECAwQFBgcICQoLDA0ODw\";keyid=\"{KEYID}\";alg=\"ed25519\";tag=\"kaeso-feedback\""
        )
    );
    assert_eq!(
        header(&headers, "signature"),
        "kaeso=:4Zvzh8wKfNZtI2CIDnqBcTFafryqgt8qvj1k/KBHGnAw99dOOtErvMrr/xuMMvfMBAL2zJN1SJ+MMvOljqesCQ==:"
    );
}

#[test]
fn the_key_is_known_by_its_id_and_a_short_fingerprint() {
    let public = signer().public_key();
    assert_eq!(keyid(&public), KEYID);
    assert_eq!(fingerprint(&public), "b600306cfa76723f");
}

fn refused(f: &Feedback) -> Option<&'static str> {
    f.check("0.7.5", "compose").err().map(|e| e.param)
}

#[test]
fn a_feedback_is_checked_field_by_field() {
    assert_eq!(refused(&sample()), None);
    let with = |change: &dyn Fn(&mut Feedback)| {
        let mut f = sample();
        change(&mut f);
        refused(&f)
    };
    assert_eq!(with(&|f| f.schema = 2), Some("schema"));
    assert_eq!(with(&|f| f.kind = "bug".into()), Some("kind"));
    assert_eq!(with(&|f| f.message = " \n\t ".into()), Some("message"));
    assert_eq!(with(&|f| f.message = "é".repeat(2000)), None);
    assert_eq!(with(&|f| f.message = "é".repeat(2001)), Some("message"));
    assert_eq!(with(&|f| f.message = "line\nnext\ttab".into()), None);
    for bad in ["a\u{0}b", "a\u{7}b", "a\rb", "a\u{1b}[31mb", "a\u{2028}b"] {
        assert_eq!(
            with(&|f| f.message = bad.into()),
            Some("message"),
            "{bad:?}"
        );
    }
    for bad in [
        "owner",
        "owner@example",
        "owner@@example.com",
        "two words@example.com",
        "<owner@example.com>",
        "owner@example.com.",
        "owner@.example.com",
    ] {
        assert_eq!(
            with(&|f| f.reply_to = Some(bad.into())),
            Some("reply_to"),
            "{bad}"
        );
    }
    let long = format!("{}@example.com", "a".repeat(250));
    assert_eq!(with(&|f| f.reply_to = Some(long.clone())), Some("reply_to"));
    assert_eq!(with(&|f| f.reply_to = None), None);
    assert_eq!(with(&|f| f.details = None), None);
}

#[test]
fn details_are_this_gateways_and_hold_no_names() {
    let with = |change: &dyn Fn(&mut Details)| {
        let mut f = sample();
        change(f.details.as_mut().unwrap());
        refused(&f)
    };
    assert_eq!(with(&|d| d.version = "0.7.4".into()), Some("details"));
    assert_eq!(with(&|d| d.deploy = "helm".into()), Some("details"));
    assert_eq!(with(&|d| d.browser = None), None);
    assert_eq!(with(&|d| d.system = None), None);
    assert_eq!(
        with(&|d| d.browser = Some("Samsung Internet 28".into())),
        None
    );
    for bad in [
        "Firefox",
        "Firefox 140.0.1",
        "Firefox 12345",
        "<b> 1",
        " Firefox 1",
    ] {
        assert_eq!(
            with(&|d| d.browser = Some(bad.into())),
            Some("details.browser"),
            "{bad}"
        );
    }
    assert_eq!(
        with(&|d| d.system = Some("Plan 9".into())),
        Some("details.system")
    );
    for good in [
        "/",
        "/orgs/$org",
        "/settings/account/profile",
        "/$",
        "/sign-in",
    ] {
        assert!(page(good), "{good}");
    }
    for bad in [
        "",
        "orgs",
        "/orgs/acme corp",
        "/orgs/$org?tab=keys",
        "/orgs/$org#keys",
        "/orgs/Acme",
        "/orgs/$org/",
        "//",
        "/orgs/$org_1",
        "/a/b/c/d/e/f/g/h/i/j/k/l/m",
    ] {
        assert!(!page(bad), "{bad}");
    }
    assert!(!page(&format!("/{}", "a".repeat(MAX_PAGE))));
}

#[test]
fn every_refusal_reads_as_one_sentence() {
    let cases = [
        Feedback {
            schema: 0,
            ..sample()
        },
        Feedback {
            kind: String::new(),
            ..sample()
        },
        Feedback {
            message: String::new(),
            ..sample()
        },
    ];
    for f in cases {
        let message = f.check("0.7.5", "compose").unwrap_err().message;
        assert!(message.ends_with('.'), "{message}");
        assert!(message.len() <= 90, "{message}");
    }
}

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::OnceLock;

use kaeso_testkit::saml::{
    Answer, Methods, PERSISTENT_FORMAT, Signed, Signer, TRANSIENT_FORMAT, sign_hmac,
};
use time::macros::datetime;
use xml_sec::xmldsig::{DigestAlgorithm, SignatureAlgorithm as Method};

use super::*;

const IDP: &str = "https://idp.example.com/saml/metadata";
const SP: &str = "https://kaeso.example.com/platform/v1/auth/saml/org_1/metadata";
const ACS: &str = "https://kaeso.example.com/platform/v1/auth/saml/org_1/acs";
const REQUEST: &str = "_request-1";
const NOW: OffsetDateTime = datetime!(2026-12-02 10:00 UTC);
const ADA: &str = "ada@acme.example";
const EVE: &str = "eve@acme.example";

fn signer() -> &'static Signer {
    static SIGNER: OnceLock<Signer> = OnceLock::new();
    SIGNER.get_or_init(Signer::rsa)
}

fn stranger() -> &'static Signer {
    static SIGNER: OnceLock<Signer> = OnceLock::new();
    SIGNER.get_or_init(Signer::rsa)
}

fn certificates(signers: &[&Signer]) -> Vec<Certificate> {
    signers
        .iter()
        .map(|s| Certificate::parse(s.certificate()).unwrap())
        .collect()
}

fn answer_for(email: &str) -> Answer {
    let mut answer = Answer::new(IDP, SP, ACS, email, NOW.unix_timestamp());
    answer.in_response_to = Some(REQUEST.to_owned());
    answer
}

fn answer() -> Answer {
    answer_for(ADA)
}

fn expected(certificates: &[Certificate]) -> Expected<'_> {
    Expected {
        idp_entity_id: IDP,
        sp_entity_id: SP,
        acs_url: ACS,
        certificates,
        request_id: Some(REQUEST),
        now: NOW,
    }
}

fn check(xml: &str) -> Result<Verified, SamlError> {
    verify(xml, &expected(&certificates(&[signer()])))
}

#[track_caller]
fn accepted(xml: &str) -> Verified {
    check(xml).unwrap_or_else(|e| panic!("refused: {e}\n{xml}"))
}

#[track_caller]
fn refused(xml: &str, why: &str) -> SamlError {
    match check(xml) {
        Ok(v) => panic!("{why}: accepted as {}\n{xml}", v.name_id),
        Err(e) => e,
    }
}

fn signed(answer: &Answer, how: Signed) -> String {
    answer.signed(signer(), how)
}

/// The `ds:Signature` element of `xml` and the document without it.
fn cut_signature(xml: &str) -> (String, String) {
    let start = xml.find("<ds:Signature").expect("a signature");
    let end = xml.find("</ds:Signature>").expect("its end") + "</ds:Signature>".len();
    (
        xml[start..end].to_owned(),
        format!("{}{}", &xml[..start], &xml[end..]),
    )
}

fn child_assertion<'a, 'i>(root: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    root.children().find(|n| is(*n, ASSERTION, "Assertion"))
}

/// What a naive service provider reads: the first Assertion under the Response.
#[track_caller]
fn library_refuses(xml: &str, why: &str) {
    let refused = signature_alone(xml, &certificates(&[signer()]), child_assertion);
    assert!(
        refused.is_err(),
        "{why}: the library alone accepted it\n{xml}"
    );
}

#[test]
fn a_signed_assertion_is_read() {
    let mut answer = answer();
    answer.attributes.push((
        "groups".to_owned(),
        vec!["admins".to_owned(), "staff".to_owned()],
    ));
    answer
        .attributes
        .push(("displayName".to_owned(), vec!["Ada Lovelace".to_owned()]));
    let verified = accepted(&signed(&answer, Signed::Assertion));
    assert_eq!(verified.assertion_id, answer.assertion_id);
    assert_eq!(verified.certificate, certificates(&[signer()])[0].sha256);
    assert_eq!(verified.name_id, ADA);
    assert_eq!(
        verified.name_id_format.as_deref(),
        Some(kaeso_testkit::saml::EMAIL_FORMAT)
    );
    assert_eq!(verified.email(None).unwrap(), ADA);
    assert_eq!(verified.email(Some("email")).unwrap(), ADA);
    assert_eq!(verified.attribute("displayName"), Some("Ada Lovelace"));
    assert_eq!(verified.attributes["groups"], ["admins", "staff"]);
    assert_eq!(verified.issued_at, Some(NOW));
    assert_eq!(verified.authenticated_at, Some(NOW));
    assert_eq!(verified.expires_at, NOW + MAX_AGE);
}

#[test]
fn a_signature_on_the_response_or_on_both_covers_the_assertion() {
    for how in [Signed::Response, Signed::Both] {
        assert_eq!(accepted(&signed(&answer(), how)).name_id, ADA, "{how:?}");
    }
}

#[test]
fn an_unprefixed_signature_verifies_like_a_prefixed_one() {
    let answer = answer();
    let assertion = signer().sign_with(
        &answer.assertion(),
        &answer.assertion_id,
        Methods {
            prefixed: false,
            ..Methods::default()
        },
    );
    assert!(assertion.contains("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">"));
    assert_eq!(accepted(&answer.response(&assertion)).name_id, ADA);
}

#[test]
fn ecdsa_signatures_verify() {
    let ecdsa = Signer::ecdsa();
    for how in [Signed::Assertion, Signed::Response] {
        let xml = answer().signed(&ecdsa, how);
        let verified = verify(&xml, &expected(&certificates(&[&ecdsa]))).unwrap();
        assert_eq!(verified.name_id, ADA);
    }
}

#[test]
fn a_persistent_name_id_takes_the_address_from_the_attribute() {
    let mut answer = answer();
    answer.name_id_format = Some(PERSISTENT_FORMAT.to_owned());
    answer.name_id = "00u1a2b3c4".to_owned();
    let verified = accepted(&signed(&answer, Signed::Assertion));
    assert_eq!(verified.name_id, "00u1a2b3c4");
    assert_eq!(verified.email(Some("email")).unwrap(), ADA);
    assert!(matches!(verified.email(None), Err(SamlError::NoEmail)));
    assert!(matches!(
        verified.email(Some("mail")),
        Err(SamlError::NoEmail)
    ));
}

#[test]
fn a_transient_or_structured_name_id_is_refused() {
    let mut transient = answer();
    transient.name_id_format = Some(TRANSIENT_FORMAT.to_owned());
    transient.name_id = "_9f8e7d".to_owned();
    refused(&signed(&transient, Signed::Assertion), "transient");

    let mut nested = answer();
    nested.name_id = format!("{ADA}<saml:Extra>x</saml:Extra>");
    refused(
        &signed(&nested, Signed::Assertion),
        "an element in the name id",
    );

    let mut empty = answer();
    empty.name_id = "  ".to_owned();
    refused(&signed(&empty, Signed::Assertion), "empty");
}

#[test]
fn an_unsigned_or_altered_answer_is_refused() {
    refused(&signed(&answer(), Signed::Nothing), "unsigned");
    for how in [Signed::Assertion, Signed::Response, Signed::Both] {
        let xml = signed(&answer(), how).replace(
            &format!(">{ADA}</saml:NameID>"),
            &format!(">{EVE}</saml:NameID>"),
        );
        assert!(
            matches!(refused(&xml, "altered"), SamlError::Signature(_)),
            "{how:?}"
        );
    }
}

#[test]
fn a_key_the_metadata_doesnt_list_is_refused() {
    let xml = answer().signed(stranger(), Signed::Assertion);
    assert!(matches!(refused(&xml, "stranger"), SamlError::Signature(_)));
    let none = verify(&signed(&answer(), Signed::Assertion), &expected(&[]));
    assert!(matches!(none, Err(SamlError::Signature(_))));
}

#[test]
fn either_of_two_certificates_verifies_while_the_provider_changes_it() {
    let both = certificates(&[stranger(), signer()]);
    for signing in [signer(), stranger()] {
        let xml = answer().signed(signing, Signed::Assertion);
        let verified = verify(&xml, &expected(&both)).unwrap();
        assert_eq!(verified.name_id, ADA);
        assert_eq!(verified.certificate, certificates(&[signing])[0].sha256);
    }
}

#[test]
fn a_signed_response_with_an_unsigned_answer_part_changed_is_refused_when_both_are_signed() {
    let xml = signed(&answer(), Signed::Both);
    let (response_signature, _) = cut_signature(&xml[xml.rfind("<ds:Signature").unwrap()..]);
    let broken = xml.replace(
        &response_signature,
        &response_signature.replacen("<ds:SignatureValue>", "<ds:SignatureValue>AAAA", 1),
    );
    assert!(matches!(
        refused(&broken, "one bad signature"),
        SamlError::Signature(_)
    ));
}

// Signature wrapping, the eight forms of Somorovsky et al., "On Breaking SAML" (USENIX Security
// 2012), as SAML Raider builds them. Each one is refused by the structure checks and, on its own,
// by the library's coverage check of the assertion a naive reader would take.

fn original() -> (Answer, String) {
    let answer = answer();
    let assertion = signer().sign(&answer.assertion(), &answer.assertion_id);
    (answer, assertion)
}

fn evil(id: &str) -> String {
    let mut forged = answer_for(EVE);
    forged.assertion_id = id.to_owned();
    forged.assertion()
}

#[test]
fn xsw1_and_xsw2_a_forged_response_around_the_signed_one_are_refused() {
    let answer = answer();
    let signed = signer().sign(&answer.response(&answer.assertion()), &answer.response_id);
    let (signature, unsigned) = cut_signature(&signed);
    let mut forged = answer_for(EVE);
    forged.response_id = "_forged".to_owned();
    let inside = signature.replace("</ds:Signature>", &format!("{unsigned}</ds:Signature>"));
    let xsw1 = forged.response(&format!("{}{inside}", evil("_forged-assertion")));
    refused(&xsw1, "XSW1");
    library_refuses(&xsw1, "XSW1");
    let xsw2 = forged.response(&format!(
        "{}{unsigned}{signature}",
        evil("_forged-assertion")
    ));
    refused(&xsw2, "XSW2");
    library_refuses(&xsw2, "XSW2");
}

#[test]
fn xsw3_and_xsw4_a_forged_assertion_before_or_around_the_signed_one_are_refused() {
    let (answer, assertion) = original();
    for id in [answer.assertion_id.clone(), "_forged".to_owned()] {
        let xsw3 = answer.response(&format!("{}{assertion}", evil(&id)));
        refused(&xsw3, "XSW3");
        library_refuses(&xsw3, "XSW3");
        let forged = evil(&id);
        let xsw4 = answer.response(&forged.replace(
            "</saml:Assertion>",
            &format!("{assertion}</saml:Assertion>"),
        ));
        refused(&xsw4, "XSW4");
        library_refuses(&xsw4, "XSW4");
    }
}

#[test]
fn xsw5_to_xsw8_a_signature_moved_onto_a_forged_assertion_is_refused() {
    let (answer, assertion) = original();
    let (signature, unsigned) = cut_signature(&assertion);
    let forged_with = |id: &str, signature: &str| {
        evil(id).replacen("</saml:Issuer>", &format!("</saml:Issuer>{signature}"), 1)
    };
    for id in [answer.assertion_id.clone(), "_forged".to_owned()] {
        let xsw5 = answer.response(&format!("{}{unsigned}", forged_with(&id, &signature)));
        refused(&xsw5, "XSW5");
        library_refuses(&xsw5, "XSW5");
        let in_signature =
            signature.replace("</ds:Signature>", &format!("{unsigned}</ds:Signature>"));
        let xsw6 = answer.response(&forged_with(&id, &in_signature));
        refused(&xsw6, "XSW6");
        library_refuses(&xsw6, "XSW6");
        let xsw7 = answer.response(&format!(
            "<samlp:Extensions>{assertion}</samlp:Extensions>{}",
            evil(&id)
        ));
        refused(&xsw7, "XSW7");
        library_refuses(&xsw7, "XSW7");
        let xsw8 = answer.response(&forged_with(
            &id,
            &signature.replace(
                "</ds:Signature>",
                &format!("<ds:Object>{unsigned}</ds:Object></ds:Signature>"),
            ),
        ));
        refused(&xsw8, "XSW8");
        library_refuses(&xsw8, "XSW8");
    }
}

#[test]
fn a_signature_that_covers_another_element_than_the_one_read_is_refused() {
    let (answer, assertion) = original();
    // The signed assertion is kept but hidden from a naive reader under an element of another
    // namespace; the forged one sits where the reader looks.
    let hidden = answer.response(&format!(
        "{}<other:Box xmlns:other=\"urn:example:other\">{assertion}</other:Box>",
        evil("_forged")
    ));
    refused(&hidden, "hidden in a foreign element");
    library_refuses(&hidden, "hidden in a foreign element");
    // Two elements with one ID: the reference must not resolve to either.
    let twins = answer.response(&format!(
        "{assertion}<saml:Advice ID=\"{}\"/>",
        answer.assertion_id
    ));
    refused(&twins, "duplicate ID");
    library_refuses(&twins, "duplicate ID");
    // The unsigned response takes the signed assertion's ID after signing, so the assertion's
    // digest still matches; the reference must still resolve to neither.
    let response_twin = answer.response(&assertion).replacen(
        &format!("ID=\"{}\"", answer.response_id),
        &format!("ID=\"{}\"", answer.assertion_id),
        1,
    );
    assert_eq!(
        response_twin
            .matches(&format!("ID=\"{}\"", answer.assertion_id))
            .count(),
        2
    );
    refused(&response_twin, "Response and Assertion share an ID");
    library_refuses(&response_twin, "Response and Assertion share an ID");
}

#[test]
fn a_signature_anywhere_else_is_refused() {
    let (answer, assertion) = original();
    let (signature, unsigned) = cut_signature(&assertion);
    let in_subject = unsigned.replacen("<saml:Subject>", &format!("<saml:Subject>{signature}"), 1);
    refused(
        &answer.response(&in_subject),
        "a signature inside the Subject",
    );
    let extra = answer.response(&format!(
        "{assertion}<samlp:Extensions>{signature}</samlp:Extensions>"
    ));
    refused(&extra, "a second, stray signature");
}

#[test]
fn a_second_assertion_anywhere_is_refused() {
    let (answer, assertion) = original();
    let second = answer.response(&format!("{assertion}{}", evil("_second")));
    refused(&second, "two assertions");
    let in_advice = answer.response(&assertion.replacen(
        "<saml:AttributeStatement>",
        &format!(
            "<saml:Advice>{}</saml:Advice><saml:AttributeStatement>",
            evil("_advice")
        ),
        1,
    ));
    refused(&in_advice, "an assertion in Advice");
    let encrypted = answer.response(&format!(
        "{assertion}<saml:EncryptedAssertion xmlns:saml=\"{ASSERTION}\"/>"
    ));
    refused(&encrypted, "an encrypted assertion");
}

#[test]
fn a_comment_inside_the_name_id_doesnt_cut_it_short() {
    let mut answer = answer();
    answer.name_id = "ada@acme.example.evil.example".to_owned();
    answer.attributes = vec![(
        "email".to_owned(),
        vec!["ada@acme.example.evil.example".to_owned()],
    )];
    let xml = signed(&answer, Signed::Assertion);
    // Exclusive canonicalization leaves comments out, so the signature still verifies; the
    // address must still be read whole.
    let injected = xml
        .replace(
            ">ada@acme.example.evil.example</saml:NameID>",
            ">ada@acme.example<!---->.evil.example</saml:NameID>",
        )
        .replace(
            ">ada@acme.example.evil.example</saml:AttributeValue>",
            ">ada@acme.example<!-- -->.evil.example</saml:AttributeValue>",
        );
    assert_ne!(injected, xml);
    let verified = accepted(&injected);
    assert_eq!(verified.name_id, "ada@acme.example.evil.example");
    assert_eq!(
        verified.email(None).unwrap(),
        "ada@acme.example.evil.example"
    );
    assert_eq!(
        verified.email(Some("email")).unwrap(),
        "ada@acme.example.evil.example"
    );
}

// A bare-name reference (`URI="#id"`) leaves comments out even under `WithComments` (XMLDSig 1.1
// §4.4.3.3), so a comment added later still verifies; what Kaeso reads must not change with it.
#[test]
fn a_comment_added_under_a_signature_with_comments_changes_nothing_read() {
    let answer = answer();
    let xml = answer.response(&signer().sign_with(
        &answer.assertion(),
        &answer.assertion_id,
        Methods {
            with_comments: true,
            ..Methods::default()
        },
    ));
    assert_eq!(accepted(&xml).name_id, ADA);
    let injected = xml.replace(
        &format!(">{ADA}</saml:NameID>"),
        ">ada@acme<!---->.example</saml:NameID>",
    );
    assert_ne!(injected, xml);
    assert_eq!(accepted(&injected).name_id, ADA);
}

#[test]
fn entities_and_doctypes_are_refused_before_parsing() {
    let xml = signed(&answer(), Signed::Assertion);
    for doctype in [
        "<!DOCTYPE samlp:Response>",
        "<!DOCTYPE r [<!ENTITY x SYSTEM \"file:///etc/passwd\">]>",
        "<!DOCTYPE r [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\"><!ENTITY c \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\">]>",
        "<!DOCTYPE r [<!ENTITY % p SYSTEM \"https://idp.example.com/x.dtd\"> %p;]>",
    ] {
        let attack = format!("<?xml version=\"1.0\"?>{doctype}{xml}");
        assert!(
            matches!(refused(&attack, doctype), SamlError::Answer(_)),
            "{doctype}"
        );
        let metadata =
            format!("{doctype}<md:EntityDescriptor xmlns:md=\"{METADATA}\" entityID=\"x\"/>");
        assert!(matches!(
            parse_idp_metadata(&metadata),
            Err(SamlError::Metadata(_))
        ));
    }
}

#[test]
fn the_library_refuses_a_doctype_on_its_own_too() {
    let xml = format!(
        "<!DOCTYPE r [<!ENTITY who \"{EVE}\">]>{}",
        signed(&answer(), Signed::Assertion)
    );
    let parsed = security(
        |security| {
            security
                .parse_document(xml.clone(), Operation::Verify)
                .map(|_| ())
                .map_err(|e| SamlError::Answer(e.to_string()))
        },
        SamlError::Answer,
    );
    assert!(parsed.is_err());
}

// Newer xml-sec releases can be told to accept RSA signatures without the DigestInfo's NULL
// parameters, references into external resources, an InclusiveNamespaces without a PrefixList and
// empty X509Data values; the profile Kaeso verifies with keeps refusing every one of them.
#[test]
fn the_verification_policy_keeps_refusing_what_the_library_can_be_told_to_accept() {
    use xml_sec::policy::{
        AbsentPrefixList, EmptyX509Values, ExternalResourceFragments, RsaPkcs1DigestInfo,
    };
    let compiled = policies(&RustCryptoProvider).unwrap();
    let v = compiled.verification().unwrap();
    assert_eq!(v.rsa_pkcs1_digest_info, RsaPkcs1DigestInfo::NullParameters);
    assert!(v.request_selections.rsa_pkcs1_digest_infos.is_empty());
    assert_eq!(
        v.transforms.external_resource_fragments,
        ExternalResourceFragments::Refuse
    );
    assert!(v.transforms.denied_algorithms.is_empty());
    assert_eq!(v.xml.absent_prefix_list, AbsentPrefixList::Refuse);
    assert_eq!(v.xml.empty_x509_values, EmptyX509Values::Refuse);
    assert!(!v.xml.allow_internal_dtd);
}

#[test]
fn sha1_and_hmac_signatures_are_refused() {
    let answer = answer();
    let assertion = answer.assertion();
    let with = |methods: Methods| {
        answer.response(&signer().sign_with(&assertion, &answer.assertion_id, methods))
    };
    let rsa_sha1 = with(Methods {
        signature: Some(Method::RsaSha1),
        digest: DigestAlgorithm::Sha1,
        ..Methods::default()
    });
    refused(&rsa_sha1, "RSA-SHA1");
    let sha1_digest = with(Methods {
        digest: DigestAlgorithm::Sha1,
        ..Methods::default()
    });
    refused(&sha1_digest, "a SHA-1 digest under RSA-SHA256");
    library_refuses(&sha1_digest, "a SHA-1 digest under RSA-SHA256");
    let sha1_signature = with(Methods {
        signature: Some(Method::RsaSha1),
        ..Methods::default()
    });
    refused(&sha1_signature, "RSA-SHA1 over a SHA-256 digest");
    // Key confusion: an HMAC whose secret is the provider's public key or certificate.
    for secret in [
        signer().public_key().to_vec(),
        STANDARD.decode(signer().certificate()).unwrap(),
    ] {
        let hmac = answer.response(&sign_hmac(&assertion, &answer.assertion_id, &secret));
        refused(&hmac, "HMAC with a public secret");
    }
    // The stronger SHA-2 methods are taken.
    for (signature, digest) in [
        (Method::RsaSha384, DigestAlgorithm::Sha384),
        (Method::RsaSha512, DigestAlgorithm::Sha512),
    ] {
        let xml = with(Methods {
            signature: Some(signature),
            digest,
            ..Methods::default()
        });
        assert_eq!(accepted(&xml).name_id, ADA, "{signature:?}");
    }
}

#[test]
fn audience_recipient_destination_and_issuer_must_be_present_and_right() {
    type Change = fn(&mut Answer);
    let cases: [(&str, Change); 10] = [
        ("no audience", |a| a.audience = None),
        ("another audience", |a| {
            a.audience = Some("https://other.example/sp".into())
        }),
        ("no recipient", |a| a.recipient = None),
        ("another recipient", |a| {
            a.recipient = Some("https://other.example/acs".into())
        }),
        ("no destination", |a| a.destination = None),
        ("another destination", |a| {
            a.destination = Some("https://other.example/acs".into())
        }),
        ("another issuer", |a| {
            a.issuer = "https://other-idp.example/metadata".into()
        }),
        ("another Response issuer", |a| {
            a.response_issuer = Some("https://other-idp.example/metadata".into());
        }),
        ("a failed status", |a| {
            a.status = "urn:oasis:names:tc:SAML:2.0:status:Requester".into();
        }),
        ("no confirmation deadline", |a| a.confirmation_until = None),
    ];
    for (why, change) in cases {
        for how in [Signed::Assertion, Signed::Response] {
            let mut answer = answer();
            change(&mut answer);
            refused(&signed(&answer, how), why);
        }
    }
    let mut no_response_issuer = answer();
    no_response_issuer.response_issuer = None;
    accepted(&signed(&no_response_issuer, Signed::Assertion));
}

#[test]
fn one_bearer_confirmation_that_passes_is_enough() {
    let answer = answer();
    let until = kaeso_testkit::saml::instant_of(NOW.unix_timestamp() + 300);
    let other = format!(
        "<saml:SubjectConfirmation Method=\"urn:oasis:names:tc:SAML:2.0:cm:bearer\">\
         <saml:SubjectConfirmationData NotOnOrAfter=\"{until}\" Recipient=\"https://other.example/acs\" \
         InResponseTo=\"{REQUEST}\"/></saml:SubjectConfirmation>"
    );
    let first = answer
        .assertion()
        .replacen("</saml:NameID>", &format!("</saml:NameID>{other}"), 1);
    let last =
        answer
            .assertion()
            .replacen("</saml:Subject>", &format!("{other}</saml:Subject>"), 1);
    for assertion in [first, last] {
        let xml = answer.response(&signer().sign(&assertion, &answer.assertion_id));
        assert_eq!(accepted(&xml).name_id, ADA);
    }
    let alone = answer.assertion().replacen(
        &format!("Recipient=\"{ACS}\""),
        "Recipient=\"https://other.example/acs\"",
        1,
    );
    let xml = answer.response(&signer().sign(&alone, &answer.assertion_id));
    refused(&xml, "no confirmation for this ACS");
}

#[test]
fn the_answer_must_answer_the_request_it_was_given() {
    let mut other = answer();
    other.in_response_to = Some("_another-request".into());
    refused(&signed(&other, Signed::Assertion), "another request");
    let mut none = answer();
    none.in_response_to = None;
    refused(&signed(&none, Signed::Assertion), "no request named");
    // A sign-in started at the provider answers no request, and must not claim one.
    let certificates = certificates(&[signer()]);
    let unsolicited = Expected {
        request_id: None,
        ..expected(&certificates)
    };
    assert!(verify(&signed(&none, Signed::Assertion), &unsolicited).is_ok());
    assert!(verify(&signed(&answer(), Signed::Assertion), &unsolicited).is_err());
}

#[test]
fn time_limits_allow_a_minute_of_clock_skew() {
    let at = |seconds: i64| NOW.unix_timestamp() + seconds;
    type Change = fn(&mut Answer, i64);
    let fine: [(&str, Change); 4] = [
        ("expired 30 s ago", |a, now| {
            a.confirmation_until = Some(now - 30)
        }),
        ("conditions expired 30 s ago", |a, now| {
            a.not_on_or_after = Some(now - 30)
        }),
        ("valid in 30 s", |a, now| a.not_before = Some(now + 30)),
        ("issued 5 min ago", |a, now| a.issued_at = Some(now - 300)),
    ];
    for (why, change) in fine {
        let mut answer = answer();
        change(&mut answer, at(0));
        assert!(check(&signed(&answer, Signed::Assertion)).is_ok(), "{why}");
    }
    let late: [(&str, Change); 6] = [
        ("expired 61 s ago", |a, now| {
            a.confirmation_until = Some(now - 61)
        }),
        ("conditions expired 61 s ago", |a, now| {
            a.not_on_or_after = Some(now - 61)
        }),
        ("valid in 2 min", |a, now| a.not_before = Some(now + 120)),
        ("issued 6 min 1 s ago", |a, now| {
            a.issued_at = Some(now - 361)
        }),
        ("issued in 2 min", |a, now| a.issued_at = Some(now + 120)),
        ("no IssueInstant", |a, _| a.issued_at = None),
    ];
    for (why, change) in late {
        let mut answer = answer();
        change(&mut answer, at(0));
        refused(&signed(&answer, Signed::Assertion), why);
    }
    let mut long_lived = answer();
    long_lived.not_on_or_after = Some(at(86_400));
    long_lived.confirmation_until = Some(at(86_400));
    let verified = accepted(&signed(&long_lived, Signed::Assertion));
    assert_eq!(
        verified.expires_at,
        NOW + MAX_AGE,
        "kept no longer than it is accepted"
    );
}

#[test]
fn only_saml_two_is_read() {
    let xml = signed(&answer(), Signed::Assertion);
    refused(
        &xml.replacen("Version=\"2.0\"", "Version=\"1.1\"", 1),
        "Response 1.1",
    );
    let assertion_version = xml.rfind("Version=\"2.0\"").unwrap();
    let mut older = xml.clone();
    older.replace_range(assertion_version..assertion_version + 13, "Version=\"1.1\"");
    refused(&older, "Assertion 1.1");
}

fn idp_metadata(keys: &str, extra: &str) -> String {
    format!(
        "<md:EntityDescriptor xmlns:md=\"{METADATA}\" xmlns:ds=\"{DSIG}\" entityID=\"{IDP}\">\
         <md:IDPSSODescriptor protocolSupportEnumeration=\"{PROTOCOL}\"{extra}>{keys}\
         <md:SingleSignOnService Binding=\"{POST_BINDING}\" Location=\"https://idp.example.com/post\"/>\
         <md:SingleSignOnService Binding=\"{REDIRECT_BINDING}\" Location=\" https://idp.example.com/sso \"/>\
         </md:IDPSSODescriptor></md:EntityDescriptor>"
    )
}

fn key(certificate: &str, usage: Option<&str>) -> String {
    let wrapped: Vec<&str> = certificate
        .as_bytes()
        .chunks(64)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    format!(
        "<md:KeyDescriptor{}><ds:KeyInfo><ds:X509Data><ds:X509Certificate>\n{}\n</ds:X509Certificate>\
         </ds:X509Data></ds:KeyInfo></md:KeyDescriptor>",
        usage.map(|u| format!(" use=\"{u}\"")).unwrap_or_default(),
        wrapped.join("\n")
    )
}

#[test]
fn metadata_gives_the_entity_id_the_redirect_address_and_the_signing_certificates() {
    let keys = format!(
        "{}{}{}",
        key(signer().certificate(), Some("signing")),
        key(stranger().certificate(), None),
        key(Signer::ecdsa().certificate(), Some("encryption")),
    );
    let metadata = parse_idp_metadata(&idp_metadata(&keys, "")).unwrap();
    assert_eq!(metadata.entity_id, IDP);
    assert_eq!(metadata.sso_url, "https://idp.example.com/sso");
    assert_eq!(metadata.certificates, certificates(&[signer(), stranger()]));
    let certificate = &metadata.certificates[0];
    assert_eq!(certificate.sha256.len(), 64);
    assert!(certificate.not_after.is_some_and(|at| at > NOW));

    let wrapped = format!(
        "<md:EntitiesDescriptor xmlns:md=\"{METADATA}\"><md:EntityDescriptor entityID=\"https://sp.example.com\">\
         <md:SPSSODescriptor protocolSupportEnumeration=\"{PROTOCOL}\"/></md:EntityDescriptor>{}</md:EntitiesDescriptor>",
        idp_metadata(&key(signer().certificate(), None), "")
    );
    assert_eq!(parse_idp_metadata(&wrapped).unwrap().entity_id, IDP);
}

#[test]
fn unusable_metadata_is_refused() {
    let one = key(signer().certificate(), None);
    let five: String = (0..5)
        .map(|_| key(Signer::ecdsa().certificate(), None))
        .collect();
    let cases = [
        ("no certificate", idp_metadata("", "")),
        (
            "only an encryption certificate",
            idp_metadata(&key(signer().certificate(), Some("encryption")), ""),
        ),
        ("five certificates", idp_metadata(&five, "")),
        (
            "not a certificate",
            idp_metadata(&key("bm90IGEgY2VydGlmaWNhdGU=", None), ""),
        ),
        ("not base64", idp_metadata(&key("***", None), "")),
        (
            "no redirect binding",
            idp_metadata(&one, "").replace(REDIRECT_BINDING, POST_BINDING),
        ),
        (
            "no entity id",
            idp_metadata(&one, "").replace(&format!(" entityID=\"{IDP}\""), ""),
        ),
        (
            "no identity provider",
            idp_metadata(&one, "").replace("IDPSSODescriptor", "SPSSODescriptor"),
        ),
        ("another root", "<html/>".to_owned()),
        (
            "two identity providers",
            format!(
                "<md:EntitiesDescriptor xmlns:md=\"{METADATA}\">{}{}</md:EntitiesDescriptor>",
                idp_metadata(&one, ""),
                idp_metadata(&one, "")
            ),
        ),
    ];
    for (why, xml) in cases {
        assert!(
            matches!(parse_idp_metadata(&xml), Err(SamlError::Metadata(_))),
            "{why}"
        );
    }
    assert!(matches!(
        parse_idp_metadata(&idp_metadata(&one, " WantAuthnRequestsSigned=\"true\"")),
        Err(SamlError::SignedRequests)
    ));
    assert!(parse_idp_metadata(&idp_metadata(&one, " WantAuthnRequestsSigned=\"false\"")).is_ok());
}

#[test]
fn the_request_is_deflated_and_names_what_kaeso_wants() {
    let request = Request {
        id: "_req&1",
        issued_at: NOW,
        sso_url: "https://idp.example.com/sso?tenant=a",
        acs_url: ACS,
        sp_entity_id: SP,
        name_id_format: NameIdFormat::Persistent,
        force_authn: true,
    };
    let url = request.redirect_url("relay/+=").unwrap();
    assert!(url.starts_with("https://idp.example.com/sso?tenant=a&SAMLRequest="));
    let asked = kaeso_testkit::saml::MockSamlIdp::asked(&url);
    assert_eq!(asked.request_id.as_deref(), Some("_req&1"));
    assert_eq!(asked.acs_url, ACS);
    assert_eq!(asked.audience, SP);
    assert_eq!(asked.relay_state.as_deref(), Some("relay/+="));
    assert!(asked.force_authn);
    assert_eq!(asked.name_id_format.as_deref(), Some(PERSISTENT_FORMAT));
    let plain = Request {
        force_authn: false,
        sso_url: "https://idp.example.com/sso",
        ..request
    };
    let asked = kaeso_testkit::saml::MockSamlIdp::asked(&plain.redirect_url("r").unwrap());
    assert!(!asked.force_authn);
    for format in NameIdFormat::ALL {
        assert_eq!(NameIdFormat::parse(format.as_str()), Some(format));
    }
    assert_eq!(NameIdFormat::parse("transient"), None);
}

#[test]
fn the_service_provider_metadata_escapes_its_addresses() {
    let xml = sp_metadata("https://kaeso.example.com/a?b=1&c=\"2\"", ACS);
    assert!(xml.contains("entityID=\"https://kaeso.example.com/a?b=1&amp;c=&quot;2&quot;\""));
    assert!(xml.contains(&format!("Location=\"{ACS}\"")));
    assert!(xml.contains("WantAssertionsSigned=\"true\""));
}

#[test]
fn every_error_has_a_short_message() {
    for e in [
        SamlError::Provider(String::new()),
        SamlError::Metadata(String::new()),
        SamlError::Answer(String::new()),
        SamlError::Signature(String::new()),
        SamlError::Refused(String::new()),
        SamlError::NoEmail,
        SamlError::SignedRequests,
    ] {
        let message = e.message();
        assert!(message.ends_with('.') && message.len() <= 90, "{message}");
    }
}

// Response, Assertion, AttributeStatement, Attribute and AttributeValue; nested elements in the
// value make up the rest.
const LEVELS_AROUND_THE_VALUE: usize = 5;

fn nested(depth: usize, how: Signed) -> String {
    let answer = answer();
    let inner = depth - LEVELS_AROUND_THE_VALUE;
    let value = format!(
        "{}x{}",
        "<n:e xmlns:n=\"urn:example:nested\">".repeat(inner),
        "</n:e>".repeat(inner)
    );
    let assertion = answer.assertion().replace(
        "<saml:AttributeStatement>",
        &format!(
            "<saml:AttributeStatement><saml:Attribute Name=\"nested\">\
             <saml:AttributeValue>{value}</saml:AttributeValue></saml:Attribute>"
        ),
    );
    let response = answer.response(&assertion);
    match how {
        Signed::Response => signer().sign(&response, &answer.response_id),
        Signed::Nothing => response,
        other => panic!("{other:?} isn't used here"),
    }
}

// The gateway's request handlers run on Tokio worker threads, which have 2 MiB of stack.
fn on_a_stack<T: Send + 'static>(bytes: usize, f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(bytes)
        .spawn(f)
        .expect("a thread")
        .join()
        .expect("the check returns")
}

#[test]
fn an_answer_as_deep_as_the_parser_allows_is_verified_on_a_worker_stack() {
    let signed = nested(256, Signed::Response);
    let unsigned = nested(256, Signed::Nothing);
    let (signed, unsigned) = on_a_stack(2 << 20, move || (check(&signed), check(&unsigned)));
    let verified = signed.unwrap_or_else(|e| panic!("refused: {e}"));
    assert_eq!(verified.name_id, ADA);
    match unsigned {
        Err(SamlError::Answer(why)) => assert!(why.contains("signed"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_answer_one_level_deeper_is_refused_before_its_signature_is_checked() {
    let deeper = nested(257, Signed::Nothing);
    let refused = on_a_stack(2 << 20, move || check(&deeper));
    match refused {
        Err(SamlError::Answer(why)) => assert!(why.contains("depth"), "{why}"),
        other => panic!("{other:?}"),
    }
}

/// What a signature may say about the key of `signer`: the certificate metadata lists, and less
/// usual ways.
fn key_hints(signer: &Signer) -> Vec<(&'static str, String)> {
    use base64::Engine as _;
    let base64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    // An RSA-2048 key ends in its modulus and the exponent 65537 as `02 03 01 00 01`.
    let spki = signer.public_key();
    let modulus = base64(&spki[spki.len() - 261..spki.len() - 5]);
    vec![
        ("a certificate", format!("<ds:X509Data><ds:X509Certificate>{}</ds:X509Certificate></ds:X509Data>", signer.certificate())),
        ("a key's name", "<ds:KeyName>idp</ds:KeyName>".to_owned()),
        ("an RSA key", format!("<ds:KeyValue><ds:RSAKeyValue><ds:Modulus>{modulus}</ds:Modulus><ds:Exponent>AQAB</ds:Exponent></ds:RSAKeyValue></ds:KeyValue>")),
        ("a key as DER", format!(r#"<k:DEREncodedKeyValue xmlns:k="http://www.w3.org/2009/xmldsig11#">{}</k:DEREncodedKeyValue>"#, base64(spki))),
        ("a certificate elsewhere", r##"<ds:RetrievalMethod URI="#key" Type="http://www.w3.org/2000/09/xmldsig#X509Data"/>"##.to_owned()),
        ("a certificate at an address", r#"<ds:RetrievalMethod URI="https://idp.example.com/cert" Type="http://www.w3.org/2000/09/xmldsig#rawX509Certificate"/>"#.to_owned()),
        ("a reference", r##"<k:KeyInfoReference xmlns:k="http://www.w3.org/2009/xmldsig11#" URI="#key"/>"##.to_owned()),
    ]
}

/// Identity providers may say more about their key than its certificate. Only the stored
/// certificates count, so nothing said gets an answer refused, or one signed by another key
/// accepted.
#[test]
fn what_a_signature_says_about_its_key_decides_nothing() {
    let hints = [signer(), stranger()].map(key_hints).concat();
    // Not `Both`: a hint placed in the inner signature changes what the outer one covers.
    for how in [Signed::Assertion, Signed::Response] {
        for (what, hint) in &hints {
            let with_hint = |by: &Signer| {
                let end = "</ds:SignatureValue>";
                let xml = answer()
                    .signed(by, how)
                    .replace(end, &format!("{end}<ds:KeyInfo>{hint}</ds:KeyInfo>"));
                assert!(xml.contains("<ds:KeyInfo>"), "{what}: not placed");
                xml
            };
            assert_eq!(accepted(&with_hint(signer())).name_id, ADA, "{what}");
            let error = refused(&with_hint(stranger()), what);
            assert!(matches!(error, SamlError::Signature(_)), "{what}: {error}");
        }
    }
}

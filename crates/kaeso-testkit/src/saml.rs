//! A mock SAML 2.0 identity provider: metadata, an HTTP-Redirect sign-in page that posts a signed
//! answer to the assertion consumer service, and answers built by hand for tests, among them the
//! ones a service provider must refuse. [`Signer`] and [`Answer`] are the parts, for tests that
//! build attacks on the XML themselves.

use std::collections::{BTreeSet, HashMap};
use std::io::Read as _;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Form, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use xml_sec::c14n::{C14nAlgorithm, C14nMode};
use xml_sec::policy::SigningPolicy;
use xml_sec::xmldsig::{
    DigestAlgorithm, EcdsaP256SigningKey, HmacSigningKey, ReferenceBuilder, RsaSigningKey,
    SignContext, SignatureAlgorithm, SignatureBuilder, SigningKey, Transform,
};

pub const PROTOCOL: &str = "urn:oasis:names:tc:SAML:2.0:protocol";
pub const ASSERTION: &str = "urn:oasis:names:tc:SAML:2.0:assertion";
pub const METADATA: &str = "urn:oasis:names:tc:SAML:2.0:metadata";
pub const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
pub const SUCCESS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
pub const EMAIL_FORMAT: &str = "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress";
pub const PERSISTENT_FORMAT: &str = "urn:oasis:names:tc:SAML:2.0:nameid-format:persistent";
pub const TRANSIENT_FORMAT: &str = "urn:oasis:names:tc:SAML:2.0:nameid-format:transient";
const BEARER: &str = "urn:oasis:names:tc:SAML:2.0:cm:bearer";

/// Which element carries the signature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Signed {
    #[default]
    Assertion,
    Response,
    Both,
    Nothing,
}

/// What is wrong with the next answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Tamper {
    #[default]
    None,
    WrongAudience,
    WrongRecipient,
    WrongDestination,
    WrongIssuer,
    OtherRequest,
    Expired,
    NotYetValid,
    StaleSignIn,
    /// Signed with a key the metadata doesn't list.
    UnknownKey,
    /// The address is changed after signing.
    Altered,
    Doctype,
    /// Signature wrapping: the signed assertion is moved into an extension and a forged, unsigned
    /// one for this address takes its place.
    Wrapped(String),
    /// The answer reports this status instead of success, without an assertion.
    Refused(String),
}

enum Key {
    Rsa(RsaSigningKey),
    P256(EcdsaP256SigningKey),
}

/// A signing key and its self-signed certificate, as an identity provider holds them.
pub struct Signer {
    key: Key,
    certificate: String,
    spki: Vec<u8>,
}

fn pem(der: &[u8]) -> String {
    let encoded = STANDARD.encode(der);
    let lines: Vec<&str> = encoded
        .as_bytes()
        .chunks(64)
        .filter_map(|c| std::str::from_utf8(c).ok())
        .collect();
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        lines.join("\n")
    )
}

/// What a [`Signer`] writes into a signature, beyond the key's own method.
#[derive(Clone, Copy, Debug)]
pub struct Methods {
    pub signature: Option<SignatureAlgorithm>,
    pub digest: DigestAlgorithm,
    pub with_comments: bool,
    /// The `ds:` prefix, as Okta writes it; `false` declares the namespace unprefixed, as
    /// Microsoft Entra ID does.
    pub prefixed: bool,
}

impl Default for Methods {
    fn default() -> Self {
        Methods {
            signature: None,
            digest: DigestAlgorithm::Sha256,
            with_comments: false,
            prefixed: true,
        }
    }
}

impl Signer {
    pub fn rsa() -> Signer {
        let pair =
            rcgen::KeyPair::generate_rsa_for(&rcgen::PKCS_RSA_SHA256, rcgen::RsaKeySize::_2048)
                .expect("RSA key");
        let signing = RsaSigningKey::from_pkcs8_pem(&pem(&pair.serialize_der())).expect("key");
        Signer::with_certificate(Key::Rsa(signing), &pair)
    }

    pub fn ecdsa() -> Signer {
        let pair = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("key");
        let signing = EcdsaP256SigningKey::from_pkcs8_der(&pair.serialize_der()).expect("key");
        Signer::with_certificate(Key::P256(signing), &pair)
    }

    fn with_certificate(key: Key, pair: &rcgen::KeyPair) -> Signer {
        let certificate = rcgen::CertificateParams::new(vec!["idp.example".to_owned()])
            .expect("certificate parameters")
            .self_signed(pair)
            .expect("certificate");
        Signer {
            key,
            certificate: STANDARD.encode(certificate.der()),
            spki: rcgen::PublicKeyData::subject_public_key_info(pair),
        }
    }

    /// The certificate, base64 DER, as metadata lists it.
    pub fn certificate(&self) -> &str {
        &self.certificate
    }

    /// The DER `SubjectPublicKeyInfo` of the certificate's key.
    pub fn public_key(&self) -> &[u8] {
        &self.spki
    }

    fn method(&self) -> SignatureAlgorithm {
        match self.key {
            Key::Rsa(_) => SignatureAlgorithm::RsaSha256,
            Key::P256(_) => SignatureAlgorithm::EcdsaSha256,
        }
    }

    fn signing_key(&self) -> &dyn SigningKey {
        match &self.key {
            Key::Rsa(key) => key,
            Key::P256(key) => key,
        }
    }

    /// Signs the root element of `xml`, whose `ID` is `id`, as SAML wants it: one enveloped
    /// reference with exclusive canonicalization, RSA or ECDSA with SHA-256.
    pub fn sign(&self, xml: &str, id: &str) -> String {
        self.sign_with(xml, id, Methods::default())
    }

    /// Signs like [`Signer::sign`] with other methods, also ones a service provider must refuse
    /// such as SHA-1.
    pub fn sign_with(&self, xml: &str, id: &str, methods: Methods) -> String {
        let method = methods.signature.unwrap_or_else(|| self.method());
        sign_template(self.signing_key(), xml, id, method, methods)
    }
}

/// Signs `xml` with HMAC-SHA256 under `secret`, the key-confusion attack on a verifier that
/// would take the provider's public key as an HMAC secret.
pub fn sign_hmac(xml: &str, id: &str, secret: &[u8]) -> String {
    let key = HmacSigningKey::new(secret.to_vec()).expect("HMAC key");
    sign_template(
        &key,
        xml,
        id,
        SignatureAlgorithm::HmacSha256,
        Methods::default(),
    )
}

fn sign_template(
    key: &dyn SigningKey,
    xml: &str,
    id: &str,
    method: SignatureAlgorithm,
    methods: Methods,
) -> String {
    let digest = methods.digest;
    let c14n = C14nAlgorithm::new(C14nMode::Exclusive1_0, methods.with_comments);
    let builder = SignatureBuilder::new(c14n.clone(), method);
    let builder = if methods.prefixed {
        builder.ns_prefix("ds")
    } else {
        builder
    };
    // An explicit allowlist, so tests can also make the signatures a verifier must refuse.
    let policy = SigningPolicy {
        signature_algorithms: Some(BTreeSet::from([method])),
        verify_only_signature_algorithms: BTreeSet::from([method]),
        digest_algorithms: Some(BTreeSet::from([digest])),
        ..SigningPolicy::default()
    };
    let template = builder
        .add_reference(
            ReferenceBuilder::new(digest)
                .uri(format!("#{id}"))
                .transform(Transform::Enveloped)
                .transform(Transform::C14n(c14n)),
        )
        .build_template_with_policy(&policy)
        .expect("signature template");
    SignContext::new(key)
        .policy(policy)
        .sign_template(
            &xml_sec::xmldsig::mutation::append_signature_to_root(xml, &template)
                .expect("signature placed"),
        )
        .expect("signed")
        .output
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A SAML instant, as answers write it.
pub fn instant_of(unix: i64) -> String {
    instant(unix)
}

fn instant(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .unwrap_or_default()
}

/// One answer's content, every part a test may change before it is written out. Times are Unix
/// seconds.
#[derive(Clone, Debug)]
pub struct Answer {
    pub response_id: String,
    pub assertion_id: String,
    pub issuer: String,
    /// The Response's own `Issuer`; `None` leaves it out.
    pub response_issuer: Option<String>,
    pub status: String,
    pub name_id: String,
    pub name_id_format: Option<String>,
    pub destination: Option<String>,
    pub recipient: Option<String>,
    pub audience: Option<String>,
    /// Written on the Response and on the subject confirmation.
    pub in_response_to: Option<String>,
    pub issued_at: Option<i64>,
    pub not_before: Option<i64>,
    pub not_on_or_after: Option<i64>,
    pub confirmation_until: Option<i64>,
    pub authn_instant: i64,
    pub attributes: Vec<(String, Vec<String>)>,
}

impl Answer {
    /// A valid answer for `email` to the service provider `sp_entity_id` at `acs_url`.
    pub fn new(
        idp_entity_id: &str,
        sp_entity_id: &str,
        acs_url: &str,
        email: &str,
        now: i64,
    ) -> Answer {
        let unique = uuid::Uuid::now_v7().simple().to_string();
        Answer {
            response_id: format!("_r{unique}"),
            assertion_id: format!("_a{unique}"),
            issuer: idp_entity_id.to_owned(),
            response_issuer: Some(idp_entity_id.to_owned()),
            status: SUCCESS.to_owned(),
            name_id: email.to_owned(),
            name_id_format: Some(EMAIL_FORMAT.to_owned()),
            destination: Some(acs_url.to_owned()),
            recipient: Some(acs_url.to_owned()),
            audience: Some(sp_entity_id.to_owned()),
            in_response_to: None,
            issued_at: Some(now),
            not_before: Some(now),
            not_on_or_after: Some(now + 300),
            confirmation_until: Some(now + 300),
            authn_instant: now,
            attributes: vec![("email".to_owned(), vec![email.to_owned()])],
        }
    }

    fn attribute(name: &str, value: Option<String>) -> String {
        value
            .map(|v| format!(" {name}=\"{}\"", escape(&v)))
            .unwrap_or_default()
    }

    /// The assertion, unsigned. The name id is written as given, unescaped, so a test can put
    /// markup into it.
    pub fn assertion(&self) -> String {
        let attributes: String = self
            .attributes
            .iter()
            .map(|(name, values)| {
                let values: String = values
                    .iter()
                    .map(|v| format!("<saml:AttributeValue>{}</saml:AttributeValue>", escape(v)))
                    .collect();
                format!(
                    "<saml:Attribute Name=\"{}\">{values}</saml:Attribute>",
                    escape(name)
                )
            })
            .collect();
        let audience = self
            .audience
            .as_deref()
            .map(|a| {
                format!(
                    "<saml:AudienceRestriction><saml:Audience>{}</saml:Audience></saml:AudienceRestriction>",
                    escape(a)
                )
            })
            .unwrap_or_default();
        format!(
            "<saml:Assertion xmlns:saml=\"{ASSERTION}\" ID=\"{id}\" Version=\"2.0\"{issued}>\
             <saml:Issuer>{issuer}</saml:Issuer><saml:Subject>\
             <saml:NameID{format}>{name_id}</saml:NameID>\
             <saml:SubjectConfirmation Method=\"{BEARER}\">\
             <saml:SubjectConfirmationData{until}{recipient}{request}/>\
             </saml:SubjectConfirmation></saml:Subject>\
             <saml:Conditions{from}{to}>{audience}</saml:Conditions>\
             <saml:AuthnStatement AuthnInstant=\"{signed_in}\"><saml:AuthnContext>\
             <saml:AuthnContextClassRef>urn:oasis:names:tc:SAML:2.0:ac:classes:PasswordProtectedTransport\
             </saml:AuthnContextClassRef></saml:AuthnContext></saml:AuthnStatement>\
             <saml:AttributeStatement>{attributes}</saml:AttributeStatement></saml:Assertion>",
            id = escape(&self.assertion_id),
            issued = Answer::attribute("IssueInstant", self.issued_at.map(instant)),
            issuer = escape(&self.issuer),
            format = Answer::attribute("Format", self.name_id_format.clone()),
            name_id = self.name_id,
            until = Answer::attribute("NotOnOrAfter", self.confirmation_until.map(instant)),
            recipient = Answer::attribute("Recipient", self.recipient.clone()),
            request = Answer::attribute("InResponseTo", self.in_response_to.clone()),
            from = Answer::attribute("NotBefore", self.not_before.map(instant)),
            to = Answer::attribute("NotOnOrAfter", self.not_on_or_after.map(instant)),
            signed_in = instant(self.authn_instant),
        )
    }

    /// The Response around `content` (usually an assertion, signed or not), unsigned.
    pub fn response(&self, content: &str) -> String {
        let issuer = self
            .response_issuer
            .as_deref()
            .map(|i| format!("<saml:Issuer>{}</saml:Issuer>", escape(i)))
            .unwrap_or_default();
        format!(
            "<samlp:Response xmlns:samlp=\"{PROTOCOL}\" xmlns:saml=\"{ASSERTION}\" \
             ID=\"{id}\" Version=\"2.0\" IssueInstant=\"{issued}\"{destination}{request}>\
             {issuer}<samlp:Status><samlp:StatusCode Value=\"{status}\"/>\
             </samlp:Status>{content}</samlp:Response>",
            id = escape(&self.response_id),
            issued = instant(self.issued_at.unwrap_or(self.authn_instant)),
            destination = Answer::attribute("Destination", self.destination.clone()),
            request = Answer::attribute("InResponseTo", self.in_response_to.clone()),
            status = escape(&self.status),
        )
    }

    /// The whole answer, signed where `signed` says.
    pub fn signed(&self, signer: &Signer, signed: Signed) -> String {
        let mut assertion = self.assertion();
        if matches!(signed, Signed::Assertion | Signed::Both) {
            assertion = signer.sign(&assertion, &self.assertion_id);
        }
        let response = self.response(&assertion);
        match signed {
            Signed::Response | Signed::Both => signer.sign(&response, &self.response_id),
            Signed::Assertion | Signed::Nothing => response,
        }
    }
}

/// The base64 form field a browser posts.
pub fn encode(xml: &str) -> String {
    STANDARD.encode(xml)
}

struct Inner {
    base: String,
    // The newest key signs; the metadata lists the last `listed` keys, as during a change.
    keys: Mutex<Vec<Arc<Signer>>>,
    listed: Mutex<usize>,
    stranger: Arc<Signer>,
    groups: Mutex<HashMap<String, Vec<String>>>,
    signed: Mutex<Signed>,
    tamper: Mutex<Tamper>,
    name_id: Mutex<Option<(String, String)>>,
    metadata_reads: Mutex<usize>,
}

pub struct MockSamlIdp {
    inner: Arc<Inner>,
}

/// An answer for the browser to post to the assertion consumer service.
#[derive(Debug, Clone)]
pub struct Posted {
    pub acs_url: String,
    pub response: String,
    pub relay_state: Option<String>,
}

impl Posted {
    /// The form body a browser sends.
    pub fn form(&self) -> String {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        form.append_pair("SAMLResponse", &self.response);
        if let Some(relay) = &self.relay_state {
            form.append_pair("RelayState", relay);
        }
        form.finish()
    }

    /// The answer's XML.
    pub fn xml(&self) -> String {
        String::from_utf8(STANDARD.decode(&self.response).expect("base64")).expect("UTF-8")
    }
}

/// What a sign-in request asked for.
#[derive(Debug, Clone)]
pub struct Asked {
    pub request_id: Option<String>,
    pub acs_url: String,
    pub audience: String,
    pub relay_state: Option<String>,
    pub force_authn: bool,
    pub name_id_format: Option<String>,
}

impl MockSamlIdp {
    pub async fn start() -> MockSamlIdp {
        Self::start_on("127.0.0.1:0").await
    }

    pub async fn start_on(addr: &str) -> MockSamlIdp {
        let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
        let addr: SocketAddr = listener.local_addr().expect("addr");
        Self::serve(listener, format!("http://{addr}"))
    }

    /// Serves under `base`, the address browsers and the gateway reach it at.
    pub fn serve(listener: tokio::net::TcpListener, base: String) -> MockSamlIdp {
        let inner = Arc::new(Inner {
            base,
            keys: Mutex::new(vec![Arc::new(Signer::rsa())]),
            listed: Mutex::new(2),
            stranger: Arc::new(Signer::rsa()),
            groups: Mutex::new(HashMap::new()),
            signed: Mutex::new(Signed::Assertion),
            tamper: Mutex::new(Tamper::None),
            name_id: Mutex::new(None),
            metadata_reads: Mutex::new(0),
        });
        let app = Router::new()
            .route("/saml/metadata", get(metadata))
            .route("/saml/sso", get(sign_in_form).post(sign_in))
            .with_state(inner.clone());
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        MockSamlIdp { inner }
    }

    pub fn entity_id(&self) -> String {
        self.inner.entity_id()
    }

    pub fn sso_url(&self) -> String {
        format!("{}/saml/sso", self.inner.base)
    }

    pub fn metadata_url(&self) -> String {
        format!("{}/saml/metadata", self.inner.base)
    }

    pub fn metadata_xml(&self) -> String {
        self.inner.metadata()
    }

    /// How often the metadata address was read.
    pub fn metadata_reads(&self) -> usize {
        self.inner.metadata_reads.lock().map(|n| *n).unwrap_or(0)
    }

    /// The certificates the metadata lists, base64 DER, oldest first.
    pub fn certificates(&self) -> Vec<String> {
        self.inner
            .listed()
            .iter()
            .map(|k| k.certificate.clone())
            .collect()
    }

    /// Changes the signing certificate: answers are signed with a new key from now on, and the
    /// metadata lists the previous certificate beside the new one.
    pub fn rotate(&self) {
        self.set_listed(2);
        if let Ok(mut keys) = self.inner.keys.lock() {
            keys.push(Arc::new(Signer::rsa()));
        }
    }

    /// Changes the signing certificate at once: the metadata lists only the new one.
    pub fn replace_key(&self) {
        self.set_listed(1);
        if let Ok(mut keys) = self.inner.keys.lock() {
            keys.push(Arc::new(Signer::rsa()));
        }
    }

    fn set_listed(&self, listed: usize) {
        if let Ok(mut n) = self.inner.listed.lock() {
            *n = listed;
        }
    }

    pub fn set_signed(&self, signed: Signed) {
        if let Ok(mut s) = self.inner.signed.lock() {
            *s = signed;
        }
    }

    pub fn set_tamper(&self, tamper: Tamper) {
        if let Ok(mut t) = self.inner.tamper.lock() {
            *t = tamper;
        }
    }

    /// The name id the answers carry from now on, as (format URN, value); `None` sends the
    /// address in the email format.
    pub fn set_name_id(&self, name_id: Option<(&str, &str)>) {
        if let Ok(mut n) = self.inner.name_id.lock() {
            *n = name_id.map(|(f, v)| (f.to_owned(), v.to_owned()));
        }
    }

    /// The `groups` attribute the answers for `email` carry from now on; `None` leaves it out.
    pub fn set_groups(&self, email: &str, groups: Option<&[&str]>) {
        if let Ok(mut all) = self.inner.groups.lock() {
            match groups {
                Some(groups) => all.insert(
                    email.to_owned(),
                    groups.iter().map(|g| (*g).to_owned()).collect(),
                ),
                None => all.remove(email),
            };
        }
    }

    /// What the request in `sign_in_url` asks for.
    pub fn asked(sign_in_url: &str) -> Asked {
        let url = url::Url::parse(sign_in_url).expect("sign-in URL");
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        asked(&query).expect("a valid AuthnRequest")
    }

    /// The answer to the request in `sign_in_url`, as issued at `now` (Unix seconds).
    pub fn answer(&self, sign_in_url: &str, email: &str, name: &str, now: i64) -> Posted {
        self.inner
            .answer(&MockSamlIdp::asked(sign_in_url), email, name, now)
    }

    /// An answer nobody asked for, as an identity provider's own app launcher sends.
    pub fn unsolicited(
        &self,
        acs_url: &str,
        audience: &str,
        email: &str,
        name: &str,
        now: i64,
    ) -> Posted {
        let asked = Asked {
            request_id: None,
            acs_url: acs_url.to_owned(),
            audience: audience.to_owned(),
            relay_state: None,
            force_authn: false,
            name_id_format: None,
        };
        self.inner.answer(&asked, email, name, now)
    }
}

fn attribute_of(xml: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = xml.get(start..)?;
    let value = rest.get(..rest.find('"')?)?;
    Some(
        value
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\""),
    )
}

fn asked(query: &HashMap<String, String>) -> Result<Asked, String> {
    let request = query.get("SAMLRequest").ok_or("missing SAMLRequest")?;
    let deflated = STANDARD
        .decode(request)
        .map_err(|e| format!("SAMLRequest: {e}"))?;
    let mut xml = String::new();
    flate2::read::DeflateDecoder::new(deflated.as_slice())
        .read_to_string(&mut xml)
        .map_err(|e| format!("SAMLRequest: {e}"))?;
    if !xml.contains("AuthnRequest") {
        return Err("not an AuthnRequest".into());
    }
    let issuer = xml
        .split_once("<saml:Issuer>")
        .and_then(|(_, rest)| rest.split_once("</saml:Issuer>"))
        .map(|(issuer, _)| issuer.replace("&amp;", "&"))
        .ok_or("missing Issuer")?;
    Ok(Asked {
        request_id: Some(attribute_of(&xml, "ID").ok_or("missing ID")?),
        acs_url: attribute_of(&xml, "AssertionConsumerServiceURL")
            .ok_or("missing AssertionConsumerServiceURL")?,
        audience: issuer,
        relay_state: query.get("RelayState").cloned(),
        force_authn: attribute_of(&xml, "ForceAuthn").as_deref() == Some("true"),
        name_id_format: attribute_of(&xml, "Format"),
    })
}

impl Inner {
    fn entity_id(&self) -> String {
        format!("{}/saml/metadata", self.base)
    }

    fn listed(&self) -> Vec<Arc<Signer>> {
        let keys = self.keys.lock().map(|k| k.clone()).unwrap_or_default();
        let listed = self.listed.lock().map(|n| *n).unwrap_or(2);
        keys.iter().rev().take(listed).rev().cloned().collect()
    }

    fn metadata(&self) -> String {
        let keys: String = self
            .listed()
            .iter()
            .map(|k| {
                format!(
                    "<md:KeyDescriptor use=\"signing\"><ds:KeyInfo xmlns:ds=\"{DSIG}\"><ds:X509Data>\
                     <ds:X509Certificate>{}</ds:X509Certificate></ds:X509Data></ds:KeyInfo>\
                     </md:KeyDescriptor>",
                    k.certificate
                )
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <md:EntityDescriptor xmlns:md=\"{METADATA}\" entityID=\"{}\">\
             <md:IDPSSODescriptor protocolSupportEnumeration=\"{PROTOCOL}\">{keys}\
             <md:NameIDFormat>{EMAIL_FORMAT}</md:NameIDFormat>\
             <md:SingleSignOnService \
             Binding=\"urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect\" \
             Location=\"{}/saml/sso\"/>\
             </md:IDPSSODescriptor></md:EntityDescriptor>",
            escape(&self.entity_id()),
            escape(&self.base),
        )
    }

    fn content(&self, asked: &Asked, email: &str, name: &str, now: i64, tamper: &Tamper) -> Answer {
        let mut answer = Answer::new(
            &self.entity_id(),
            &asked.audience,
            &asked.acs_url,
            email,
            now,
        );
        answer.in_response_to = asked.request_id.clone();
        answer
            .attributes
            .push(("displayName".to_owned(), vec![name.to_owned()]));
        if let Some(groups) = self.groups.lock().ok().and_then(|g| g.get(email).cloned()) {
            answer.attributes.push(("groups".to_owned(), groups));
        }
        if let Some((format, value)) = self.name_id.lock().ok().and_then(|n| n.clone()) {
            answer.name_id_format = Some(format);
            answer.name_id = escape(&value);
        } else {
            answer.name_id = escape(email);
        }
        match tamper {
            Tamper::WrongIssuer => answer.issuer = "https://other-idp.example/metadata".to_owned(),
            Tamper::WrongAudience => {
                answer.audience = Some("https://other-app.example/metadata".to_owned());
            }
            Tamper::WrongRecipient => {
                answer.recipient = Some("https://other-app.example/acs".to_owned());
            }
            Tamper::WrongDestination => {
                answer.destination = Some("https://other-app.example/acs".to_owned());
            }
            Tamper::OtherRequest => answer.in_response_to = Some("_another-request".to_owned()),
            Tamper::Expired => {
                answer.not_before = Some(now - 3600);
                answer.not_on_or_after = Some(now - 1800);
                answer.confirmation_until = Some(now - 1800);
            }
            Tamper::NotYetValid => {
                answer.not_before = Some(now + 1800);
                answer.not_on_or_after = Some(now + 3600);
                answer.confirmation_until = Some(now + 3600);
            }
            Tamper::StaleSignIn => answer.authn_instant = now - 3600,
            _ => {}
        }
        answer
    }

    fn answer(&self, asked: &Asked, email: &str, name: &str, now: i64) -> Posted {
        let tamper = self.tamper.lock().map(|t| t.clone()).unwrap_or_default();
        let signed = self.signed.lock().map(|s| *s).unwrap_or_default();
        let key = match tamper {
            Tamper::UnknownKey => self.stranger.clone(),
            _ => self
                .keys
                .lock()
                .ok()
                .and_then(|k| k.last().cloned())
                .unwrap_or_else(|| self.stranger.clone()),
        };
        let answer = self.content(asked, email, name, now, &tamper);
        let mut response = match &tamper {
            Tamper::Refused(status) => {
                let mut refused = answer.clone();
                refused.status.clone_from(status);
                refused.response("")
            }
            Tamper::Wrapped(forged_for) => {
                let original = key.sign(&answer.assertion(), &answer.assertion_id);
                let mut forged = self.content(asked, forged_for, name, now, &Tamper::None);
                forged.assertion_id = format!("_f{}", answer.assertion_id);
                answer.response(&format!(
                    "{}<samlp:Extensions>{original}</samlp:Extensions>",
                    forged.assertion()
                ))
            }
            _ => answer.signed(&key, signed),
        };
        match &tamper {
            Tamper::Altered => {
                response = response.replace(
                    &format!(">{}</saml:NameID>", escape(email)),
                    ">owner@acme.example</saml:NameID>",
                );
            }
            Tamper::Doctype => {
                response = format!(
                    "<!DOCTYPE samlp:Response [<!ENTITY who \"owner@acme.example\">]>{response}"
                );
            }
            _ => {}
        }
        Posted {
            acs_url: asked.acs_url.clone(),
            response: encode(&response),
            relay_state: asked.relay_state.clone(),
        }
    }
}

async fn metadata(State(inner): State<Arc<Inner>>) -> Response {
    if let Ok(mut n) = inner.metadata_reads.lock() {
        *n += 1;
    }
    (
        [(header::CONTENT_TYPE, "application/samlmetadata+xml")],
        inner.metadata(),
    )
        .into_response()
}

async fn sign_in_form(Query(query): Query<HashMap<String, String>>) -> Html<String> {
    let hidden: String = query
        .iter()
        .map(|(k, v)| {
            format!(
                r#"<input type="hidden" name="{}" value="{}">"#,
                escape(k),
                escape(v)
            )
        })
        .collect();
    Html(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Mock SAML identity provider</title></head>
<body><main><h1>Mock SAML identity provider</h1><form method="post" action="/saml/sso">{hidden}
<label>Email <input name="login_email" type="email" required></label>
<label>Name <input name="login_name" required></label>
<button type="submit">Sign in</button></form></main></body></html>"#
    ))
}

async fn sign_in(
    State(inner): State<Arc<Inner>>,
    Form(mut form): Form<HashMap<String, String>>,
) -> Response {
    let email = form.remove("login_email").unwrap_or_default();
    let name = form.remove("login_name").unwrap_or_default();
    let asked = match asked(&form) {
        Ok(asked) => asked,
        Err(e) => return (StatusCode::BAD_REQUEST, e).into_response(),
    };
    let posted = inner.answer(&asked, &email, &name, chrono::Utc::now().timestamp());
    let relay = posted
        .relay_state
        .as_deref()
        .map(|r| {
            format!(
                r#"<input type="hidden" name="RelayState" value="{}">"#,
                escape(r)
            )
        })
        .unwrap_or_default();
    Html(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Signing in</title></head>
<body onload="document.forms[0].submit()"><form method="post" action="{}">
<input type="hidden" name="SAMLResponse" value="{}">{relay}
<noscript><button type="submit">Continue</button></noscript></form></body></html>"#,
        escape(&posted.acs_url),
        escape(&posted.response)
    ))
    .into_response()
}

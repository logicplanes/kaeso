use std::collections::BTreeMap;
use std::io::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::Digest as _;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};
use x509_cert::der::{Decode as _, Encode as _};
use xml_sec::api::Operation;
use xml_sec::policy::{PolicyCompileContext, PolicyCompiler, PolicyProfile};
use xml_sec::provider::RustCryptoProvider;
use xml_sec::xmldsig::{SignatureAlgorithm, VerificationKey, VerificationRequest};
use xml_sec::{Node, XmlSecurity};

const PROTOCOL: &str = "urn:oasis:names:tc:SAML:2.0:protocol";
const ASSERTION: &str = "urn:oasis:names:tc:SAML:2.0:assertion";
const METADATA: &str = "urn:oasis:names:tc:SAML:2.0:metadata";
const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const SUCCESS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
const BEARER: &str = "urn:oasis:names:tc:SAML:2.0:cm:bearer";
const REDIRECT_BINDING: &str = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect";
const POST_BINDING: &str = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST";
const EMAIL_FORMAT: &str = "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress";
const PERSISTENT_FORMAT: &str = "urn:oasis:names:tc:SAML:2.0:nameid-format:persistent";
const UNSPECIFIED_FORMAT: &str = "urn:oasis:names:tc:SAML:1.1:nameid-format:unspecified";

pub const CLOCK_SKEW: Duration = Duration::minutes(1);
pub const MAX_CERTIFICATES: usize = 2;

const QUERY: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Debug, thiserror::Error)]
pub enum SamlError {
    #[error("the identity provider could not be reached: {0}")]
    Provider(String),
    #[error("the identity provider's metadata is unusable: {0}")]
    Metadata(String),
    #[error("the identity provider's answer could not be verified: {0}")]
    Answer(String),
    #[error("the identity provider refused the sign-in: {0}")]
    Refused(String),
    #[error("the answer leaves out the email address")]
    NoEmail,
}

impl SamlError {
    pub fn message(&self) -> &'static str {
        match self {
            SamlError::Provider(_) => "The identity provider could not be reached.",
            SamlError::Metadata(_) => "The identity provider's SAML metadata can't be used.",
            SamlError::Answer(_) => "The identity provider's answer could not be verified.",
            SamlError::Refused(_) => "The identity provider refused the sign-in.",
            SamlError::NoEmail => "The identity provider's answer is incomplete.",
        }
    }
}

fn answer(reason: impl Into<String>) -> SamlError {
    SamlError::Answer(reason.into())
}

fn metadata(reason: impl Into<String>) -> SamlError {
    SamlError::Metadata(reason.into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameIdFormat {
    Email,
    Persistent,
    Unspecified,
}

impl NameIdFormat {
    pub const ALL: [NameIdFormat; 3] = [
        NameIdFormat::Email,
        NameIdFormat::Persistent,
        NameIdFormat::Unspecified,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            NameIdFormat::Email => "email",
            NameIdFormat::Persistent => "persistent",
            NameIdFormat::Unspecified => "unspecified",
        }
    }

    pub fn parse(value: &str) -> Option<NameIdFormat> {
        NameIdFormat::ALL.into_iter().find(|f| f.as_str() == value)
    }

    pub fn urn(self) -> &'static str {
        match self {
            NameIdFormat::Email => EMAIL_FORMAT,
            NameIdFormat::Persistent => PERSISTENT_FORMAT,
            NameIdFormat::Unspecified => UNSPECIFIED_FORMAT,
        }
    }
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn instant(at: OffsetDateTime) -> String {
    at.replace_nanosecond(0)
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}

pub struct Request<'a> {
    pub id: &'a str,
    pub issued_at: OffsetDateTime,
    pub sso_url: &'a str,
    pub acs_url: &'a str,
    pub sp_entity_id: &'a str,
    pub name_id_format: NameIdFormat,
    pub force_authn: bool,
}

impl Request<'_> {
    fn xml(&self) -> String {
        let force = if self.force_authn {
            " ForceAuthn=\"true\""
        } else {
            ""
        };
        format!(
            "<samlp:AuthnRequest xmlns:samlp=\"{PROTOCOL}\" xmlns:saml=\"{ASSERTION}\" ID=\"{}\" \
             Version=\"2.0\" IssueInstant=\"{}\" Destination=\"{}\" \
             AssertionConsumerServiceURL=\"{}\" ProtocolBinding=\"{POST_BINDING}\"{force}>\
             <saml:Issuer>{}</saml:Issuer>\
             <samlp:NameIDPolicy Format=\"{}\" AllowCreate=\"true\"/>\
             </samlp:AuthnRequest>",
            escape(self.id),
            instant(self.issued_at),
            escape(self.sso_url),
            escape(self.acs_url),
            escape(self.sp_entity_id),
            self.name_id_format.urn(),
        )
    }

    // SAML bindings 3.4.4.1: the request is raw DEFLATE, then base64, then URL-encoded.
    pub fn redirect_url(&self, relay_state: &str) -> Result<String, SamlError> {
        let mut deflater =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        deflater
            .write_all(self.xml().as_bytes())
            .map_err(|e| SamlError::Provider(e.to_string()))?;
        let deflated = deflater
            .finish()
            .map_err(|e| SamlError::Provider(e.to_string()))?;
        let separator = if self.sso_url.contains('?') { '&' } else { '?' };
        Ok(format!(
            "{}{separator}SAMLRequest={}&RelayState={}",
            self.sso_url,
            percent_encoding::utf8_percent_encode(&STANDARD.encode(deflated), QUERY),
            percent_encoding::utf8_percent_encode(relay_state, QUERY),
        ))
    }
}

pub fn sp_metadata(entity_id: &str, acs_url: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <md:EntityDescriptor xmlns:md=\"{METADATA}\" entityID=\"{}\">\
         <md:SPSSODescriptor AuthnRequestsSigned=\"false\" WantAssertionsSigned=\"true\" \
         protocolSupportEnumeration=\"{PROTOCOL}\">\
         <md:NameIDFormat>{EMAIL_FORMAT}</md:NameIDFormat>\
         <md:NameIDFormat>{PERSISTENT_FORMAT}</md:NameIDFormat>\
         <md:NameIDFormat>{UNSPECIFIED_FORMAT}</md:NameIDFormat>\
         <md:AssertionConsumerService Binding=\"{POST_BINDING}\" Location=\"{}\" index=\"0\" \
         isDefault=\"true\"/>\
         </md:SPSSODescriptor>\
         </md:EntityDescriptor>",
        escape(entity_id),
        escape(acs_url),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    pub der_base64: String,
    pub sha256: String,
    pub not_after: Option<OffsetDateTime>,
    spki: Vec<u8>,
}

impl Certificate {
    pub fn parse(der_base64: &str) -> Result<Certificate, SamlError> {
        let compact: String = der_base64.chars().filter(|c| !c.is_whitespace()).collect();
        let der = STANDARD
            .decode(&compact)
            .map_err(|_| metadata("a signing certificate isn't base64"))?;
        let parsed =
            x509_cert::certificate::CertificateInner::<x509_cert::certificate::Raw>::from_der(&der)
                .map_err(|e| metadata(format!("a signing certificate isn't X.509: {e}")))?;
        let tbs = parsed.tbs_certificate();
        let spki = tbs
            .subject_public_key_info()
            .to_der()
            .map_err(|e| metadata(format!("a signing certificate has no usable key: {e}")))?;
        let not_after = OffsetDateTime::from_unix_timestamp(
            i64::try_from(tbs.validity().not_after.to_unix_duration().as_secs())
                .unwrap_or(i64::MAX),
        )
        .ok();
        Ok(Certificate {
            sha256: crate::cache::hex(&sha2::Sha256::digest(&der)),
            der_base64: compact,
            not_after,
            spki,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdpMetadata {
    pub entity_id: String,
    pub sso_url: String,
    pub certificates: Vec<Certificate>,
}

fn security<T>(
    run: impl FnOnce(&XmlSecurity<'_>) -> Result<T, SamlError>,
    wrap: fn(String) -> SamlError,
) -> Result<T, SamlError> {
    let provider = RustCryptoProvider;
    let policies = PolicyCompiler::new(PolicyProfile::SecureSaml, &provider, None)
        .map_err(|e| wrap(e.to_string()))?
        .compile(&PolicyCompileContext {
            external_resources: false,
            target_evidence: true,
        })
        .map_err(|e| wrap(e.to_string()))?;
    let security = XmlSecurity::new(&policies, &provider).map_err(|e| wrap(e.to_string()))?;
    run(&security)
}

// A DOCTYPE is how entity expansion and external entities get in; neither metadata nor an answer
// has a use for one, so it is refused before any parser sees the document.
fn refuse_doctype(xml: &str, wrap: fn(String) -> SamlError) -> Result<(), SamlError> {
    if xml.contains("<!DOCTYPE") || xml.contains("<!ENTITY") {
        return Err(wrap("the document has a DOCTYPE".into()));
    }
    Ok(())
}

fn is(node: Node<'_, '_>, namespace: &str, name: &str) -> bool {
    node.is_element()
        && node.tag_name().name() == name
        && node.tag_name().namespace() == Some(namespace)
}

fn child<'a, 'i>(node: Node<'a, 'i>, namespace: &str, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| is(*c, namespace, name))
}

fn text(node: Node<'_, '_>) -> String {
    node.children()
        .filter(|c| c.is_text())
        .filter_map(|c| c.text())
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn parse_idp_metadata(xml: &str) -> Result<IdpMetadata, SamlError> {
    refuse_doctype(xml, SamlError::Metadata)?;
    security(
        |security| {
            let document = security
                .parse_document(xml.to_owned(), Operation::Verify)
                .map_err(|e| metadata(e.to_string()))?;
            document.with_view(|view| {
                let root = view.document().root_element();
                let entity = if is(root, METADATA, "EntityDescriptor") {
                    root
                } else if is(root, METADATA, "EntitiesDescriptor") {
                    let mut providers = root.children().filter(|c| {
                        is(*c, METADATA, "EntityDescriptor")
                            && child(*c, METADATA, "IDPSSODescriptor").is_some()
                    });
                    match (providers.next(), providers.next()) {
                        (Some(one), None) => one,
                        _ => {
                            return Err(metadata("it must describe exactly one identity provider"));
                        }
                    }
                } else {
                    return Err(metadata("the root element isn't an EntityDescriptor"));
                };
                let entity_id = entity
                    .attribute("entityID")
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| metadata("the entityID is missing"))?
                    .to_owned();
                let idp = child(entity, METADATA, "IDPSSODescriptor")
                    .ok_or_else(|| metadata("it describes no identity provider"))?;
                let sso_url = idp
                    .children()
                    .filter(|c| is(*c, METADATA, "SingleSignOnService"))
                    .find(|c| c.attribute("Binding") == Some(REDIRECT_BINDING))
                    .and_then(|c| c.attribute("Location"))
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .ok_or_else(|| metadata("it names no HTTP-Redirect sign-in address"))?
                    .to_owned();
                let mut certificates: Vec<Certificate> = Vec::new();
                for key in idp
                    .children()
                    .filter(|c| is(*c, METADATA, "KeyDescriptor"))
                    .filter(|c| c.attribute("use") != Some("encryption"))
                {
                    for certificate in key
                        .descendants()
                        .filter(|c| is(*c, DSIG, "X509Certificate"))
                    {
                        let certificate = Certificate::parse(&text(certificate))?;
                        if !certificates.iter().any(|c| c.sha256 == certificate.sha256) {
                            certificates.push(certificate);
                        }
                    }
                }
                if certificates.is_empty() {
                    return Err(metadata("it has no signing certificate"));
                }
                if certificates.len() > MAX_CERTIFICATES {
                    return Err(metadata("it has more than two signing certificates"));
                }
                Ok(IdpMetadata {
                    entity_id,
                    sso_url,
                    certificates,
                })
            })
        },
        SamlError::Metadata,
    )
}

pub struct Expected<'a> {
    pub idp_entity_id: &'a str,
    pub sp_entity_id: &'a str,
    pub acs_url: &'a str,
    pub certificates: &'a [Certificate],
    /// The stored request's id; `None` for an answer nobody asked for (IdP-initiated).
    pub request_id: Option<&'a str>,
    pub now: OffsetDateTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    pub assertion_id: String,
    pub name_id: String,
    pub name_id_format: Option<String>,
    pub attributes: BTreeMap<String, Vec<String>>,
    pub issued_at: Option<OffsetDateTime>,
    pub authenticated_at: Option<OffsetDateTime>,
    pub expires_at: OffsetDateTime,
}

impl Verified {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .get(name)
            .and_then(|values| values.first())
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    pub fn email(&self, attribute: Option<&str>) -> Result<&str, SamlError> {
        match attribute {
            Some(name) => self.attribute(name).ok_or(SamlError::NoEmail),
            None if self.name_id.contains('@') => Ok(&self.name_id),
            None => Err(SamlError::NoEmail),
        }
    }
}

fn time_of(node: Node<'_, '_>, attribute: &str) -> Result<Option<OffsetDateTime>, SamlError> {
    node.attribute(attribute)
        .map(|v| {
            OffsetDateTime::parse(v.trim(), &Rfc3339)
                .map_err(|_| answer(format!("{attribute} isn't a time")))
        })
        .transpose()
}

const SIGNATURE_ALGORITHMS: [SignatureAlgorithm; 6] = [
    SignatureAlgorithm::RsaSha256,
    SignatureAlgorithm::RsaSha384,
    SignatureAlgorithm::RsaSha512,
    SignatureAlgorithm::EcdsaSha256,
    SignatureAlgorithm::EcdsaSha384,
    SignatureAlgorithm::EcdsaSha512,
];

fn signature_algorithm(signature: Node<'_, '_>) -> Result<SignatureAlgorithm, SamlError> {
    let uri = child(signature, DSIG, "SignedInfo")
        .and_then(|info| child(info, DSIG, "SignatureMethod"))
        .and_then(|method| method.attribute("Algorithm"))
        .ok_or_else(|| answer("a signature names no algorithm"))?;
    SignatureAlgorithm::from_uri(uri)
        .filter(|a| SIGNATURE_ALGORITHMS.contains(a))
        .ok_or_else(|| answer(format!("the signature algorithm {uri} isn't accepted")))
}

struct Read {
    verified: Verified,
    target: xml_sec::NodeIdentity,
    algorithm: SignatureAlgorithm,
}

fn read(view: xml_sec::DocumentView<'_>, expected: &Expected<'_>) -> Result<Read, SamlError> {
    let root = view.document().root_element();
    if !is(root, PROTOCOL, "Response") {
        return Err(answer("the root element isn't a Response"));
    }
    let status = child(root, PROTOCOL, "Status")
        .and_then(|s| child(s, PROTOCOL, "StatusCode"))
        .and_then(|c| c.attribute("Value"))
        .ok_or_else(|| answer("the status is missing"))?;
    if status != SUCCESS {
        return Err(SamlError::Refused(status.to_owned()));
    }
    if root.attribute("Destination") != Some(expected.acs_url) {
        return Err(answer("the Destination is another address"));
    }
    if let Some(issuer) = child(root, ASSERTION, "Issuer")
        && text(issuer) != expected.idp_entity_id
    {
        return Err(answer("the Response is from another issuer"));
    }
    if root.attribute("InResponseTo") != expected.request_id
        && (expected.request_id.is_none() || root.attribute("InResponseTo").is_some())
    {
        return Err(answer("the Response answers another request"));
    }
    if root
        .descendants()
        .any(|n| is(n, ASSERTION, "EncryptedAssertion"))
    {
        return Err(answer("the assertion is encrypted"));
    }
    // Signature wrapping moves the signed assertion somewhere a naive reader doesn't look and puts a
    // forged one where it does. Exactly one Assertion may exist anywhere, as a child of Response,
    // and the signature must cover that very node.
    let mut assertions = root
        .descendants()
        .filter(|n| is(*n, ASSERTION, "Assertion"));
    let assertion = match (assertions.next(), assertions.next()) {
        (Some(one), None) if one.parent() == Some(root) => one,
        (None, _) => return Err(answer("the Response has no assertion")),
        _ => return Err(answer("the Response has more than one assertion")),
    };
    let signatures: Vec<Node<'_, '_>> = [assertion, root]
        .into_iter()
        .filter_map(|n| child(n, DSIG, "Signature"))
        .collect();
    let Some(first) = signatures.first() else {
        return Err(answer("neither the assertion nor the Response is signed"));
    };
    let algorithm = signature_algorithm(*first)?;
    for other in signatures.iter().skip(1) {
        if signature_algorithm(*other)? != algorithm {
            return Err(answer("the signatures use different algorithms"));
        }
    }
    if root
        .descendants()
        .filter(|n| is(*n, DSIG, "Signature"))
        .count()
        != signatures.len()
    {
        return Err(answer("a signature sits where none belongs"));
    }

    let assertion_id = assertion
        .attribute("ID")
        .filter(|id| !id.is_empty())
        .ok_or_else(|| answer("the assertion has no ID"))?
        .to_owned();
    if child(assertion, ASSERTION, "Issuer").map(text).as_deref() != Some(expected.idp_entity_id) {
        return Err(answer("the assertion is from another issuer"));
    }
    let subject =
        child(assertion, ASSERTION, "Subject").ok_or_else(|| answer("the Subject is missing"))?;
    let name_id =
        child(subject, ASSERTION, "NameID").ok_or_else(|| answer("the NameID is missing"))?;
    let name_id_format = name_id.attribute("Format").map(str::to_owned);
    let name_id = text(name_id);
    if name_id.is_empty() {
        return Err(answer("the NameID is empty"));
    }
    let earliest = expected.now - CLOCK_SKEW;
    let latest = expected.now + CLOCK_SKEW;
    let mut expires_at = None;
    let mut confirmed = false;
    for confirmation in subject
        .children()
        .filter(|c| is(*c, ASSERTION, "SubjectConfirmation"))
        .filter(|c| c.attribute("Method") == Some(BEARER))
    {
        let Some(data) = child(confirmation, ASSERTION, "SubjectConfirmationData") else {
            continue;
        };
        if data.attribute("Recipient") != Some(expected.acs_url) {
            return Err(answer("the Recipient is another address"));
        }
        let until = time_of(data, "NotOnOrAfter")?
            .ok_or_else(|| answer("the subject confirmation never expires"))?;
        if until <= earliest {
            return Err(answer("the subject confirmation has expired"));
        }
        if time_of(data, "NotBefore")?.is_some_and(|from| from > latest) {
            return Err(answer("the subject confirmation isn't valid yet"));
        }
        if data.attribute("InResponseTo") != expected.request_id {
            return Err(answer("the assertion answers another request"));
        }
        expires_at = Some(expires_at.map_or(until, |e: OffsetDateTime| e.max(until)));
        confirmed = true;
    }
    if !confirmed {
        return Err(answer("the assertion has no bearer confirmation"));
    }
    let conditions = child(assertion, ASSERTION, "Conditions")
        .ok_or_else(|| answer("the Conditions are missing"))?;
    if time_of(conditions, "NotBefore")?.is_some_and(|from| from > latest) {
        return Err(answer("the assertion isn't valid yet"));
    }
    if let Some(until) = time_of(conditions, "NotOnOrAfter")? {
        if until <= earliest {
            return Err(answer("the assertion has expired"));
        }
        expires_at = Some(expires_at.map_or(until, |e| e.max(until)));
    }
    let mut restrictions = conditions
        .children()
        .filter(|c| is(*c, ASSERTION, "AudienceRestriction"))
        .peekable();
    if restrictions.peek().is_none() {
        return Err(answer("the assertion names no audience"));
    }
    for restriction in restrictions {
        if !restriction
            .children()
            .filter(|c| is(*c, ASSERTION, "Audience"))
            .any(|a| text(a) == expected.sp_entity_id)
        {
            return Err(answer("the assertion is for another audience"));
        }
    }
    let mut attributes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for statement in assertion
        .children()
        .filter(|c| is(*c, ASSERTION, "AttributeStatement"))
    {
        for attribute in statement
            .children()
            .filter(|c| is(*c, ASSERTION, "Attribute"))
        {
            let Some(name) = attribute.attribute("Name") else {
                continue;
            };
            attributes.entry(name.to_owned()).or_default().extend(
                attribute
                    .children()
                    .filter(|c| is(*c, ASSERTION, "AttributeValue"))
                    .map(text),
            );
        }
    }
    let authenticated_at = match child(assertion, ASSERTION, "AuthnStatement") {
        Some(statement) => time_of(statement, "AuthnInstant")?,
        None => None,
    };
    Ok(Read {
        verified: Verified {
            assertion_id,
            name_id,
            name_id_format,
            attributes,
            issued_at: time_of(assertion, "IssueInstant")?,
            authenticated_at,
            expires_at: expires_at.ok_or_else(|| answer("the assertion never expires"))?,
        },
        target: view
            .identity_of(assertion)
            .map_err(|e| answer(e.to_string()))?,
        algorithm,
    })
}

pub fn verify(xml: &str, expected: &Expected<'_>) -> Result<Verified, SamlError> {
    refuse_doctype(xml, SamlError::Answer)?;
    security(
        |security| {
            let document = security
                .parse_document(xml.to_owned(), Operation::Verify)
                .map_err(|e| answer(e.to_string()))?;
            let read = document.with_view(|view| read(view, expected))?;
            let mut last = String::from("no certificate is stored");
            for certificate in expected.certificates {
                let key = VerificationKey {
                    algorithm: read.algorithm,
                    public_key_bytes: certificate.spki.clone(),
                    certificate_der: None,
                    name: None,
                };
                let outcome = security
                    .verifier()
                    .map_err(|e| answer(e.to_string()))?
                    .key(&key)
                    .verify(
                        &document,
                        &VerificationRequest {
                            expected_targets: &[read.target],
                            ..Default::default()
                        },
                    )
                    .map_err(|e| e.to_string())
                    .and_then(|evidence| evidence.accepted(&document).map_err(|e| e.to_string()));
                match outcome {
                    Ok(true) => return Ok(read.verified),
                    Ok(false) => last = "the signature doesn't cover the assertion".into(),
                    Err(e) => last = e,
                }
            }
            Err(answer(last))
        },
        SamlError::Answer,
    )
}

pub async fn fetch_idp_metadata(allow_private: bool, url: &str) -> Result<IdpMetadata, SamlError> {
    let request = axum::http::Request::get(url)
        .header(
            axum::http::header::ACCEPT,
            "application/samlmetadata+xml, application/xml, text/xml",
        )
        .body(Vec::new())
        .map_err(|e| SamlError::Provider(e.to_string()))?;
    let response = super::oidc::fetch(allow_private, request)
        .await
        .map_err(|e| SamlError::Provider(e.to_string()))?;
    if !response.status().is_success() {
        return Err(SamlError::Provider(format!(
            "the metadata address answered {}",
            response.status()
        )));
    }
    let xml =
        std::str::from_utf8(response.body()).map_err(|_| metadata("the document isn't UTF-8"))?;
    parse_idp_metadata(xml)
}

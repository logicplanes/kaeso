//! A mock SAML 2.0 identity provider: metadata, an HTTP-Redirect sign-in page that posts a signed
//! answer to the assertion consumer service, and answers built by hand for tests, among them the
//! ones a service provider must refuse.

use std::collections::HashMap;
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
use xml_sec::xmldsig::{
    DigestAlgorithm, ReferenceBuilder, RsaSigningKey, SignContext, SignatureAlgorithm,
    SignatureBuilder, Transform,
};

const PROTOCOL: &str = "urn:oasis:names:tc:SAML:2.0:protocol";
const ASSERTION: &str = "urn:oasis:names:tc:SAML:2.0:assertion";
const METADATA: &str = "urn:oasis:names:tc:SAML:2.0:metadata";
const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const SUCCESS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
const EMAIL_FORMAT: &str = "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress";

/// Which element carries the signature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Signed {
    #[default]
    Assertion,
    Response,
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

struct Key {
    signing: RsaSigningKey,
    certificate: String,
}

fn new_key() -> Key {
    let pair = rcgen::KeyPair::generate_rsa_for(&rcgen::PKCS_RSA_SHA256, rcgen::RsaKeySize::_2048)
        .expect("RSA key");
    let certificate = rcgen::CertificateParams::new(vec!["idp.example".to_owned()])
        .expect("certificate parameters")
        .self_signed(&pair)
        .expect("certificate");
    let der = STANDARD.encode(pair.serialize_der());
    let lines: Vec<&str> = der
        .as_bytes()
        .chunks(64)
        .filter_map(|c| std::str::from_utf8(c).ok())
        .collect();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        lines.join("\n")
    );
    Key {
        signing: RsaSigningKey::from_pkcs8_pem(&pem).expect("signing key"),
        certificate: STANDARD.encode(certificate.der()),
    }
}

struct Inner {
    base: String,
    // The newest key signs; the metadata lists the last two, as during a certificate change.
    keys: Mutex<Vec<Arc<Key>>>,
    stranger: Arc<Key>,
    groups: Mutex<HashMap<String, Vec<String>>>,
    signed: Mutex<Signed>,
    tamper: Mutex<Tamper>,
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

struct Asked {
    request_id: Option<String>,
    acs_url: String,
    audience: String,
    relay_state: Option<String>,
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
            keys: Mutex::new(vec![Arc::new(new_key())]),
            stranger: Arc::new(new_key()),
            groups: Mutex::new(HashMap::new()),
            signed: Mutex::new(Signed::Assertion),
            tamper: Mutex::new(Tamper::None),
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
        if let Ok(mut keys) = self.inner.keys.lock() {
            keys.push(Arc::new(new_key()));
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

    /// The answer to the request in `sign_in_url`, as issued at `now` (Unix seconds).
    pub fn answer(&self, sign_in_url: &str, email: &str, name: &str, now: i64) -> Posted {
        let url = url::Url::parse(sign_in_url).expect("sign-in URL");
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let asked = asked(&query).expect("a valid AuthnRequest");
        self.inner.answer(&asked, email, name, now)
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
        };
        self.inner.answer(&asked, email, name, now)
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn instant(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .unwrap_or_default()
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
    })
}

fn sign(key: &Key, xml: &str, id: &str) -> String {
    let c14n = C14nAlgorithm::new(C14nMode::Exclusive1_0, false);
    let template = SignatureBuilder::new(c14n.clone(), SignatureAlgorithm::RsaSha256)
        .add_reference(
            ReferenceBuilder::new(DigestAlgorithm::Sha256)
                .uri(format!("#{id}"))
                .transform(Transform::Enveloped)
                .transform(Transform::C14n(c14n)),
        )
        .build_template()
        .expect("signature template");
    SignContext::new(&key.signing)
        .sign_template(
            &xml_sec::xmldsig::mutation::append_signature_to_root(xml, &template)
                .expect("signature placed"),
        )
        .expect("signed")
        .output
}

impl Inner {
    fn entity_id(&self) -> String {
        format!("{}/saml/metadata", self.base)
    }

    fn listed(&self) -> Vec<Arc<Key>> {
        let keys = self.keys.lock().map(|k| k.clone()).unwrap_or_default();
        keys.iter().rev().take(2).rev().cloned().collect()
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

    fn assertion(
        &self,
        id: &str,
        asked: &Asked,
        email: &str,
        name: &str,
        now: i64,
        tamper: &Tamper,
    ) -> String {
        let issuer = match tamper {
            Tamper::WrongIssuer => "https://other-idp.example/metadata".to_owned(),
            _ => self.entity_id(),
        };
        let audience = match tamper {
            Tamper::WrongAudience => "https://other-app.example/metadata",
            _ => &asked.audience,
        };
        let recipient = match tamper {
            Tamper::WrongRecipient => "https://other-app.example/acs",
            _ => &asked.acs_url,
        };
        let (from, until) = match tamper {
            Tamper::Expired => (now - 3600, now - 1800),
            Tamper::NotYetValid => (now + 1800, now + 3600),
            _ => (now, now + 300),
        };
        let signed_in = match tamper {
            Tamper::StaleSignIn => now - 3600,
            _ => now,
        };
        let request = match (tamper, &asked.request_id) {
            (Tamper::OtherRequest, _) => " InResponseTo=\"_another-request\"".to_owned(),
            (_, Some(id)) => format!(" InResponseTo=\"{}\"", escape(id)),
            (_, None) => String::new(),
        };
        let groups = self
            .groups
            .lock()
            .ok()
            .and_then(|g| g.get(email).cloned())
            .map(|groups| {
                let values: String = groups
                    .iter()
                    .map(|g| format!("<saml:AttributeValue>{}</saml:AttributeValue>", escape(g)))
                    .collect();
                format!("<saml:Attribute Name=\"groups\">{values}</saml:Attribute>")
            })
            .unwrap_or_default();
        format!(
            "<saml:Assertion xmlns:saml=\"{ASSERTION}\" ID=\"{id}\" Version=\"2.0\" \
             IssueInstant=\"{issued}\"><saml:Issuer>{issuer}</saml:Issuer><saml:Subject>\
             <saml:NameID Format=\"{EMAIL_FORMAT}\">{email}</saml:NameID>\
             <saml:SubjectConfirmation Method=\"urn:oasis:names:tc:SAML:2.0:cm:bearer\">\
             <saml:SubjectConfirmationData NotOnOrAfter=\"{until}\" Recipient=\"{recipient}\"{request}/>\
             </saml:SubjectConfirmation></saml:Subject>\
             <saml:Conditions NotBefore=\"{from}\" NotOnOrAfter=\"{until}\">\
             <saml:AudienceRestriction><saml:Audience>{audience}</saml:Audience>\
             </saml:AudienceRestriction></saml:Conditions>\
             <saml:AuthnStatement AuthnInstant=\"{signed_in}\"><saml:AuthnContext>\
             <saml:AuthnContextClassRef>urn:oasis:names:tc:SAML:2.0:ac:classes:PasswordProtectedTransport\
             </saml:AuthnContextClassRef></saml:AuthnContext></saml:AuthnStatement>\
             <saml:AttributeStatement>\
             <saml:Attribute Name=\"email\"><saml:AttributeValue>{email}</saml:AttributeValue></saml:Attribute>\
             <saml:Attribute Name=\"displayName\"><saml:AttributeValue>{name}</saml:AttributeValue></saml:Attribute>\
             {groups}</saml:AttributeStatement></saml:Assertion>",
            issued = instant(now),
            issuer = escape(&issuer),
            email = escape(email),
            name = escape(name),
            until = instant(until),
            from = instant(from),
            signed_in = instant(signed_in),
            recipient = escape(recipient),
            audience = escape(audience),
        )
    }

    fn answer(&self, asked: &Asked, email: &str, name: &str, now: i64) -> Posted {
        let tamper = self.tamper.lock().map(|t| t.clone()).unwrap_or_default();
        let signed = self.signed.lock().map(|s| *s).unwrap_or_default();
        let key = match tamper {
            Tamper::UnknownKey => self.stranger.clone(),
            _ => self
                .listed()
                .last()
                .cloned()
                .unwrap_or_else(|| self.stranger.clone()),
        };
        let unique = uuid::Uuid::now_v7().simple().to_string();
        let assertion_id = format!("_a{unique}");
        let response_id = format!("_r{unique}");
        let mut assertion = self.assertion(&assertion_id, asked, email, name, now, &tamper);
        if signed == Signed::Assertion {
            assertion = sign(&key, &assertion, &assertion_id);
        }
        let destination = match tamper {
            Tamper::WrongDestination => "https://other-app.example/acs",
            _ => &asked.acs_url,
        };
        let request = match (&tamper, &asked.request_id) {
            (Tamper::OtherRequest, _) => " InResponseTo=\"_another-request\"".to_owned(),
            (_, Some(id)) => format!(" InResponseTo=\"{}\"", escape(id)),
            (_, None) => String::new(),
        };
        let (status, content) = match &tamper {
            Tamper::Refused(status) => (status.as_str(), String::new()),
            Tamper::Wrapped(forged_for) => {
                let forged = self.assertion(
                    &format!("_f{unique}"),
                    asked,
                    forged_for,
                    name,
                    now,
                    &Tamper::None,
                );
                (
                    SUCCESS,
                    format!("{forged}<samlp:Extensions>{assertion}</samlp:Extensions>"),
                )
            }
            _ => (SUCCESS, assertion),
        };
        let mut response = format!(
            "<samlp:Response xmlns:samlp=\"{PROTOCOL}\" xmlns:saml=\"{ASSERTION}\" \
             ID=\"{response_id}\" Version=\"2.0\" IssueInstant=\"{}\" Destination=\"{}\"{request}>\
             <saml:Issuer>{}</saml:Issuer><samlp:Status><samlp:StatusCode Value=\"{}\"/>\
             </samlp:Status>{content}</samlp:Response>",
            instant(now),
            escape(destination),
            escape(&self.entity_id()),
            escape(status),
        );
        if signed == Signed::Response {
            response = sign(&key, &response, &response_id);
        }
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
            response: STANDARD.encode(response),
            relay_state: asked.relay_state.clone(),
        }
    }
}

async fn metadata(State(inner): State<Arc<Inner>>) -> Response {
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

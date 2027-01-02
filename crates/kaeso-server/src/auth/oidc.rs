use std::net::SocketAddr;
use std::time::Duration;

use kaeso_core::net::is_public;
use kaeso_upstream::guard::{self, Lookup, Reach};
use openidconnect::core::{
    CoreAuthDisplay, CoreAuthPrompt, CoreAuthenticationFlow, CoreClaimName, CoreClaimType,
    CoreClient, CoreClientAuthMethod, CoreGrantType, CoreJsonWebKey,
    CoreJweContentEncryptionAlgorithm, CoreJweKeyManagementAlgorithm, CoreResponseMode,
    CoreResponseType, CoreSubjectIdentifierType,
};
use openidconnect::{
    AdditionalProviderMetadata, AuthorizationCode, ClientId, ClientSecret, CsrfToken, HttpRequest,
    HttpResponse, IssuerUrl, LoginHint, Nonce, OAuth2TokenResponse, PkceCodeChallenge,
    PkceCodeVerifier, ProviderMetadata, RedirectUrl, Scope, TokenResponse,
};
use secrecy::SecretString;

use crate::state::AppState;

#[derive(Debug, thiserror::Error)]
pub enum OidcError {
    #[error("the identity provider could not be reached: {0}")]
    Provider(String),
    #[error(
        "the identity provider's address is on a private network, which this install does not allow"
    )]
    PrivateNetwork,
    #[error("the identity provider uses plain http on a public address")]
    PlainHttp,
    #[error("the identity provider's answer could not be verified: {0}")]
    Token(String),
    #[error("the SSO connection is misconfigured: {0}")]
    Config(String),
    #[error("the ID token doesn't mark the email address as verified")]
    UnverifiedEmail,
}

impl OidcError {
    pub fn message(&self) -> &'static str {
        match self {
            OidcError::Provider(_) | OidcError::PrivateNetwork | OidcError::PlainHttp => {
                "The identity provider could not be reached."
            }
            OidcError::Token(_) => "The identity provider's answer could not be verified.",
            OidcError::Config(_) => "The SSO connection doesn't work with this identity provider.",
            OidcError::UnverifiedEmail => {
                "The identity provider didn't confirm that the email address is verified."
            }
        }
    }
}

impl OidcError {
    pub fn code_of_message(message: &str) -> Option<&'static str> {
        [
            (OidcError::Provider(String::new()), "provider_unreachable"),
            (OidcError::Token(String::new()), "answer_unverified"),
            (OidcError::Config(String::new()), "provider_incompatible"),
            (OidcError::UnverifiedEmail, "email_unverified"),
        ]
        .into_iter()
        .find(|(e, _)| e.message() == message)
        .map(|(_, code)| code)
    }
}

fn chain(e: &dyn std::error::Error) -> String {
    let mut message = e.to_string();
    let mut source = e.source();
    while let Some(s) = source {
        let part = s.to_string();
        if !message.contains(&part) {
            message.push_str(": ");
            message.push_str(&part);
        }
        source = s.source();
    }
    message
}

fn provider_error(e: &dyn std::error::Error) -> OidcError {
    let cause = chain(e);
    if cause.contains(&OidcError::PrivateNetwork.to_string()) {
        OidcError::PrivateNetwork
    } else if cause.contains(&OidcError::PlainHttp.to_string()) {
        OidcError::PlainHttp
    } else {
        OidcError::Provider(cause)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct FetchError(String);

impl FetchError {
    pub fn new(message: impl Into<String>) -> FetchError {
        FetchError(message.into())
    }
}

const MAX_ANSWER: usize = 1 << 20;

pub async fn fetch(allow_private: bool, request: HttpRequest) -> Result<HttpResponse, FetchError> {
    let uri = request.uri().clone();
    let host = uri
        .host()
        .ok_or_else(|| FetchError("the URL has no host".into()))?
        .to_owned();
    let https = uri.scheme_str() == Some("https");
    let port = uri.port_u16().unwrap_or(if https { 443 } else { 80 });
    let addr: SocketAddr = guard::resolve(&host, port, &reach(allow_private), &Lookup::default())
        .await
        .map_err(|e| match e {
            guard::ResolveError::Refused(_) => FetchError(OidcError::PrivateNetwork.to_string()),
            lookup @ guard::ResolveError::Lookup { .. } => FetchError(lookup.to_string()),
        })?
        .into_iter()
        .next()
        .ok_or_else(|| FetchError(OidcError::PrivateNetwork.to_string()))?;
    if !https && is_public(addr.ip()) {
        return Err(FetchError(OidcError::PlainHttp.to_string()));
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .resolve(&host, addr)
        .build()
        .map_err(|e| FetchError(e.to_string()))?;
    let (parts, body) = request.into_parts();
    let response = client
        .request(parts.method, uri.to_string())
        .headers(parts.headers)
        .body(body)
        .send()
        .await
        .map_err(|e| FetchError(format!("request to {host} failed: {e}")))?;
    let status = response.status();
    let headers = response.headers().clone();
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| FetchError(e.to_string()))?
    {
        if bytes.len() + chunk.len() > MAX_ANSWER {
            return Err(FetchError(
                "the identity provider's answer is too large".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut out = HttpResponse::new(bytes);
    *out.status_mut() = status;
    *out.headers_mut() = headers;
    Ok(out)
}

fn email_verified(claim: Option<bool>, required: bool) -> bool {
    match claim {
        Some(verified) => verified,
        None => !required,
    }
}

fn reach(allow_private: bool) -> Reach {
    if allow_private {
        Reach::every_private_network()
    } else {
        Reach::public_only()
    }
}

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct ResponseIssuer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    authorization_response_iss_parameter_supported: Option<serde_json::Value>,
}

impl AdditionalProviderMetadata for ResponseIssuer {}

impl ResponseIssuer {
    fn promised(&self) -> bool {
        self.authorization_response_iss_parameter_supported == Some(serde_json::Value::Bool(true))
    }
}

pub type Metadata = ProviderMetadata<
    ResponseIssuer,
    CoreAuthDisplay,
    CoreClientAuthMethod,
    CoreClaimName,
    CoreClaimType,
    CoreGrantType,
    CoreJweContentEncryptionAlgorithm,
    CoreJweKeyManagementAlgorithm,
    CoreJsonWebKey,
    CoreResponseMode,
    CoreResponseType,
    CoreSubjectIdentifierType,
>;

// RFC 9207 §2.4: every organization's provider answers at one redirect address, so before a code
// goes to this provider's token endpoint, `iss` must be its issuer, compared as a plain string.
fn check_issuer(issuer: &str, promised: bool, iss: Option<&str>) -> Result<(), OidcError> {
    match iss {
        Some(iss) if iss == issuer => Ok(()),
        Some(iss) => Err(OidcError::Token(format!(
            "the answer names the issuer {}, not {issuer}",
            iss.chars().take(200).collect::<String>()
        ))),
        None if promised => Err(OidcError::Token(
            "the answer names no issuer, though the provider's metadata says it does".into(),
        )),
        None => Ok(()),
    }
}

pub struct Provider {
    metadata: Metadata,
    client_id: String,
    client_secret: ClientSecret,
    redirect: RedirectUrl,
    allow_private: bool,
}

pub fn redirect_url(state: &AppState) -> String {
    format!("{}platform/v1/auth/oidc/callback", state.config.public_url)
}

pub fn org_redirect_url(state: &AppState, org: kaeso_core::id::OrgId) -> String {
    format!(
        "{}platform/v1/auth/oidc/{org}/callback",
        state.config.public_url
    )
}

fn check_sign_in_page(issuer: &IssuerUrl, page: &url::Url) -> Result<(), OidcError> {
    match page.scheme() {
        "https" => Ok(()),
        "http" if issuer.url().scheme() == "http" => Ok(()),
        "http" => Err(OidcError::PlainHttp),
        other => Err(OidcError::Config(format!(
            "the authorization endpoint has the scheme {other}"
        ))),
    }
}

impl Provider {
    pub async fn discover(
        state: &AppState,
        issuer: &str,
        client_id: &str,
        client_secret: String,
        redirect: &str,
    ) -> Result<Provider, OidcError> {
        let allow_private = state.config.auth.oidc_allow_private_networks;
        let metadata = discover(issuer, allow_private).await?;
        Ok(Provider {
            metadata,
            client_id: client_id.to_owned(),
            client_secret: ClientSecret::new(client_secret),
            redirect: RedirectUrl::new(redirect.to_owned())
                .map_err(|e| OidcError::Config(e.to_string()))?,
            allow_private,
        })
    }

    fn client(
        &self,
    ) -> openidconnect::core::CoreClient<
        openidconnect::EndpointSet,
        openidconnect::EndpointNotSet,
        openidconnect::EndpointNotSet,
        openidconnect::EndpointNotSet,
        openidconnect::EndpointMaybeSet,
        openidconnect::EndpointMaybeSet,
    > {
        CoreClient::from_provider_metadata(
            self.metadata.clone(),
            ClientId::new(self.client_id.clone()),
            Some(self.client_secret.clone()),
        )
        .set_redirect_uri(self.redirect.clone())
    }

    pub fn start(&self, fresh: bool, address: Option<&str>, scopes: &[String]) -> Started {
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let client = self.client();
        let mut request = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("email".into()))
            .add_scope(Scope::new("profile".into()))
            .add_scopes(scopes.iter().map(|s| Scope::new(s.clone())))
            .set_pkce_challenge(challenge);
        if fresh {
            // OpenID Connect Core 1.0 §3.1.2.1: prompt=login and max_age=0 ask the
            // provider to authenticate the person again instead of reusing its session.
            request = request
                .add_prompt(CoreAuthPrompt::Login)
                .set_max_age(Duration::ZERO);
        }
        if let Some(address) = address {
            request = request.set_login_hint(LoginHint::new(address.to_owned()));
        }
        let (url, state, nonce) = request.url();
        Started {
            url: url.to_string(),
            state: state.secret().clone(),
            nonce: nonce.secret().clone(),
            pkce_verifier: verifier.secret().clone(),
        }
    }

    pub async fn finish(
        &self,
        code: &str,
        iss: Option<&str>,
        pkce_verifier: &str,
        nonce: &str,
        require_email_verified: bool,
    ) -> Result<Identity, OidcError> {
        check_issuer(
            self.metadata.issuer(),
            self.metadata.additional_metadata().promised(),
            iss,
        )?;
        let allow_private = self.allow_private;
        let http = move |req: HttpRequest| fetch(allow_private, req);
        let client = self.client();
        let response = client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .map_err(|e| OidcError::Config(e.to_string()))?
            .set_pkce_verifier(PkceCodeVerifier::new(pkce_verifier.to_owned()))
            .request_async(&http)
            .await
            .map_err(|e| provider_error(&e))?;
        let id_token = response
            .id_token()
            .ok_or_else(|| OidcError::Token("no ID token in the answer".into()))?;
        let claims = id_token
            .claims(&client.id_token_verifier(), &Nonce::new(nonce.to_owned()))
            .map_err(|e| OidcError::Token(e.to_string()))?;
        if !email_verified(claims.email_verified(), require_email_verified) {
            return Err(OidcError::UnverifiedEmail);
        }
        let email = claims
            .email()
            .map(|e| e.as_str().to_owned())
            .ok_or_else(|| {
                OidcError::Token(
                    "the ID token has no email address; grant the `email` scope".into(),
                )
            })?;
        let name = claims
            .name()
            .and_then(|n| n.get(None))
            .map(|n| n.as_str().to_owned());
        let instant = |t: i64| time::OffsetDateTime::from_unix_timestamp(t).ok();
        let auth_time = claims.auth_time().and_then(|t| instant(t.timestamp()));
        let issued_at = instant(claims.issue_time().timestamp());
        Ok(Identity {
            subject: claims.subject().as_str().to_owned(),
            email,
            name,
            auth_time,
            issued_at,
            claims: payload(&id_token.to_string()),
            access_token: SecretString::from(response.access_token().secret().clone()),
            signed_by: None,
        })
    }
}

pub async fn discover(issuer: &str, allow_private: bool) -> Result<Metadata, OidcError> {
    let issuer =
        IssuerUrl::new(issuer.to_owned()).map_err(|e| OidcError::Config(format!("issuer: {e}")))?;
    let http = move |req: HttpRequest| fetch(allow_private, req);
    let metadata = Metadata::discover_async(issuer.clone(), &http)
        .await
        .map_err(|e| provider_error(&e))?;
    check_sign_in_page(&issuer, metadata.authorization_endpoint().url())?;
    Ok(metadata)
}

pub struct Started {
    pub url: String,
    pub state: String,
    pub nonce: String,
    pub pkce_verifier: String,
}

impl std::fmt::Debug for Started {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Started").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct Identity {
    pub subject: String,
    pub email: String,
    pub name: Option<String>,
    pub auth_time: Option<time::OffsetDateTime>,
    pub issued_at: Option<time::OffsetDateTime>,
    /// Every claim of the ID token, once its signature, issuer, audience and nonce are checked.
    pub claims: serde_json::Value,
    pub access_token: SecretString,
    /// The SHA-256 fingerprint of the SAML certificate that verified the answer; `None` for
    /// OpenID Connect.
    pub signed_by: Option<String>,
}

/// What an ID token says about a groups claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claimed {
    /// A list of strings, or one string; an empty list is a list.
    Listed(Vec<String>),
    /// Too many values to fit: the token points elsewhere instead of listing them.
    TooMany,
    /// No such claim.
    Missing,
}

impl Identity {
    /// Whether the provider knows the person by this address: as their email address or as the
    /// name they sign in there with, which at some providers is another address.
    pub fn goes_by(&self, address: &str) -> bool {
        let claim = |name: &str| self.claims.get(name).and_then(serde_json::Value::as_str);
        [
            Some(self.email.as_str()),
            Some(self.subject.as_str()),
            claim("preferred_username"),
            claim("upn"),
        ]
        .into_iter()
        .flatten()
        .any(|known| kaeso_core::email::same_address(known, address))
    }

    pub fn groups(&self, claim: &str) -> Claimed {
        match self.claims.get(claim) {
            Some(serde_json::Value::Array(values)) => Claimed::Listed(
                values
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            ),
            Some(serde_json::Value::String(s)) => Claimed::Listed(vec![s.clone()]),
            Some(_) => Claimed::Missing,
            None if self.overage(claim) => Claimed::TooMany,
            None => Claimed::Missing,
        }
    }

    // A distributed claim (OpenID Connect Core 1.0 §5.6.2) names the claim in `_claim_names`;
    // Entra ID sends one for more than 200 groups, and `hasgroups` in the implicit flow:
    // https://learn.microsoft.com/en-us/security/zero-trust/develop/configure-tokens-group-claims-app-roles#group-overages
    fn overage(&self, claim: &str) -> bool {
        self.claims
            .get("_claim_names")
            .and_then(|names| names.get(claim))
            .is_some()
            || (claim == "groups"
                && self.claims.get("hasgroups") == Some(&serde_json::Value::Bool(true)))
    }
}

// The claims of a compact JWS: its middle part, base64url without padding. The token is checked
// before this reads it.
fn payload(token: &str) -> serde_json::Value {
    use base64::Engine;
    token
        .split('.')
        .nth(1)
        .and_then(|p| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(p)
                .ok()
        })
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(serde_json::Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(claims: serde_json::Value) -> Identity {
        Identity {
            subject: "sub".into(),
            email: "ada@acme.example".into(),
            name: None,
            auth_time: None,
            issued_at: None,
            claims,
            access_token: SecretString::from("token"),
            signed_by: None,
        }
    }

    #[test]
    fn a_reference_instead_of_the_list_is_an_overage_not_a_missing_claim() {
        let listed = with(serde_json::json!({ "groups": ["a", "b"], "roles": "Admin" }));
        assert_eq!(
            listed.groups("groups"),
            Claimed::Listed(vec!["a".into(), "b".into()])
        );
        assert_eq!(
            listed.groups("roles"),
            Claimed::Listed(vec!["Admin".into()])
        );
        assert_eq!(listed.groups("wids"), Claimed::Missing);
        assert_eq!(
            with(serde_json::json!({ "groups": [] })).groups("groups"),
            Claimed::Listed(Vec::new())
        );

        let overage = with(serde_json::json!({
            "_claim_names": { "groups": "src1" },
            "_claim_sources": { "src1": { "endpoint": "https://graph.windows.net/x/users/y/getMemberObjects" } },
        }));
        assert_eq!(overage.groups("groups"), Claimed::TooMany);
        assert_eq!(overage.groups("roles"), Claimed::Missing);
        assert_eq!(
            with(serde_json::json!({ "hasgroups": true })).groups("groups"),
            Claimed::TooMany
        );
        assert_eq!(
            with(serde_json::json!({ "groups": 3 })).groups("groups"),
            Claimed::Missing
        );
    }

    #[test]
    fn a_person_goes_by_their_address_and_the_name_they_sign_in_with() {
        let mut ada = with(serde_json::json!({
            "preferred_username": "ada.lovelace@acme.example",
            "upn": "al@acme.example",
            "manager": "grace@acme.example",
        }));
        for known in [
            "ada@acme.example",
            "Ada@ACME.example",
            "ada.lovelace@acme.example",
            "al@acme.example",
        ] {
            assert!(ada.goes_by(known), "{known}");
        }
        for other in ["grace@acme.example", "ada@other.example", "ada", ""] {
            assert!(!ada.goes_by(other), "{other}");
        }
        ada.subject = "a.lovelace@acme.example".into();
        assert!(ada.goes_by("a.lovelace@acme.example"), "a SAML name id");
    }

    fn check(issuer: &str, page: &str) -> Result<(), OidcError> {
        check_sign_in_page(
            &IssuerUrl::new(issuer.to_owned()).unwrap(),
            &url::Url::parse(page).unwrap(),
        )
    }

    #[test]
    fn the_sign_in_page_is_a_web_page_over_https() {
        assert!(check("https://login.example", "https://login.example/authorize").is_ok());
        assert!(check("http://idp:8080", "http://localhost:8080/authorize").is_ok());
        assert!(matches!(
            check("https://login.example", "http://login.example/authorize"),
            Err(OidcError::PlainHttp)
        ));
        for page in [
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
        ] {
            assert!(
                matches!(
                    check("https://login.example", page),
                    Err(OidcError::Config(_))
                ),
                "{page}"
            );
        }
    }

    #[test]
    fn an_answer_must_name_this_providers_issuer_exactly() {
        let issuer = "https://login.example/tenant";
        assert!(check_issuer(issuer, false, Some(issuer)).is_ok());
        assert!(check_issuer(issuer, true, Some(issuer)).is_ok());
        assert!(check_issuer(issuer, false, None).is_ok());
        for other in [
            "https://other.example/tenant",
            "https://login.example/tenant/",
            "https://LOGIN.example/tenant",
            " https://login.example/tenant",
            "",
        ] {
            assert!(
                matches!(
                    check_issuer(issuer, false, Some(other)),
                    Err(OidcError::Token(_))
                ),
                "{other:?}"
            );
        }
        assert!(matches!(
            check_issuer(issuer, true, None),
            Err(OidcError::Token(_))
        ));
    }

    #[test]
    fn only_a_literal_true_in_the_metadata_promises_an_issuer() {
        let read = |v: serde_json::Value| {
            serde_json::from_value::<ResponseIssuer>(v)
                .unwrap()
                .promised()
        };
        assert!(read(
            serde_json::json!({ "authorization_response_iss_parameter_supported": true })
        ));
        for v in [
            serde_json::json!({}),
            serde_json::json!({ "authorization_response_iss_parameter_supported": false }),
            serde_json::json!({ "authorization_response_iss_parameter_supported": "true" }),
            serde_json::json!({ "authorization_response_iss_parameter_supported": null }),
        ] {
            assert!(!read(v.clone()), "{v}");
        }
    }

    #[test]
    fn an_address_counts_as_verified_only_when_the_token_says_so() {
        assert!(email_verified(Some(true), true));
        assert!(!email_verified(Some(false), true));
        assert!(!email_verified(Some(false), false));
        assert!(!email_verified(None, true));
        assert!(email_verified(None, false));
    }

    #[test]
    fn link_local_and_metadata_addresses_stay_out_of_reach_even_on_private_networks() {
        for ip in [
            "169.254.169.254",
            "fe80::1",
            "fd00:ec2::254",
            "::ffff:169.254.169.254",
        ] {
            let ip = ip.parse().unwrap();
            assert!(!reach(true).permits(ip), "{ip}");
            assert!(!reach(false).permits(ip), "{ip}");
        }
        assert!(reach(true).permits("10.0.0.2".parse().unwrap()));
        assert!(!reach(false).permits("10.0.0.2".parse().unwrap()));
        assert!(reach(false).permits("1.1.1.1".parse().unwrap()));
    }

    #[tokio::test]
    async fn plain_http_reaches_only_private_addresses() {
        let mut request = HttpRequest::new(Vec::new());
        *request.uri_mut() = "http://1.1.1.1/.well-known/openid-configuration"
            .parse()
            .unwrap();
        let refused = fetch(true, request).await.unwrap_err();
        assert!(matches!(provider_error(&refused), OidcError::PlainHttp));
    }
}

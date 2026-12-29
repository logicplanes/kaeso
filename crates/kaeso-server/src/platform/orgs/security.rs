use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use kaeso_core::id::{OrgId, SessionId};
use kaeso_core::rights::OrgPreset;
use kaeso_crypto::{ExposeSecret, Sealed};
use kaeso_store::pg::{oidc, orgs, saml as saml_store, sso_identities};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::org::{OrgView, lock_changeable};
use crate::auth::oidc::Provider;
use crate::auth::saml::{NameIdFormat, SamlError};
use crate::auth::sessions;
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::auth::next;
use crate::platform::auth::oidc::{StartResponse, begin_own_redirect, secret_aad};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{RoleBook, RoleRef, check_org, org_to_store};
use crate::platform::json::Body;
use crate::platform::networks::{self, AllowedNetworks};
use crate::platform::pagination::List;
use crate::platform::params::Path;
use crate::services::dns;
use crate::state::AppState;

const STOP_REQUIRING_FIRST: &str = "SSO is required in this organization; stop requiring it first.";
const OWNERS_ADD_TRUST: &str =
    "Only owners can add a certificate or metadata address to a connected provider.";

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The SSO connection, without its secret.")]
pub struct SsoView {
    #[doc = "How the provider signs people in: `oidc` (OpenID Connect) or `saml` (SAML 2.0)."]
    #[schema(example = "oidc")]
    pub protocol: String,
    #[doc = "The issuer URL of the identity provider; for `saml`, its entity id."]
    #[schema(example = "https://login.acme.example")]
    pub issuer: String,
    #[doc = "The client id Kaeso uses; empty for `saml`."]
    pub client_id: String,
    #[doc = "The SAML settings; `null` for `oidc`."]
    pub saml: Option<SamlView>,
    #[doc = "The email domains that sign in through it, and whether each is\n\
        verified. Only a verified domain's addresses sign in or join through\n\
        the provider."]
    pub domains: Vec<SsoDomain>,
    #[doc = "The master key id that wraps the client secret; empty for `saml`."]
    pub key_id: String,
    #[doc = "Where the provider must send users back (register it there): the\n\
        OpenID Connect redirect URL, or for `saml` the assertion consumer service."]
    pub redirect_url: String,
    #[doc = "Whether `redirect_url` is the org's own address. `false` for an OpenID\n\
        Connect connection still on the redirect URL every organization shares, which\n\
        `POST …/security/sso/own-redirect` moves to `sso_redirect_url`; always `true`\n\
        for `saml`."]
    pub own_redirect: bool,
    #[doc = "The name on the sign-in button, such as `Acme ID`; `null`: the button\n\
        says SSO."]
    pub name: Option<String>,
    #[doc = "Start without a click: after the address, a sign-in page that offers\n\
        this provider alone goes on to it without showing the button."]
    pub auto_redirect: bool,
    #[doc = "Whether ID tokens must mark the address as verified with\n\
        `email_verified`."]
    pub require_email_verified: bool,
    #[doc = "Whether the provider confirms a recent sign-in: `true` once a\n\
        confirmation's ID token showed a fresh sign-in, `false` once one left out\n\
        `auth_time` or carried an older sign-in the provider reused, `null` while\n\
        unknown or after `issuer` or `client_id` changes. With `false`, it isn't\n\
        offered to confirm one, so members confirm with a password or a sign-in link."]
    pub confirms_sign_in: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The SAML 2.0 settings of an SSO connection.")]
pub struct SamlView {
    #[doc = "Where Kaeso sends the sign-in request (HTTP-Redirect)."]
    #[schema(example = "https://login.acme.example/saml/sso")]
    pub sso_url: String,
    #[doc = "The certificates the provider's signatures are checked against: one, or
        more while the provider changes its certificate (at most four)."]
    pub certificates: Vec<SamlCertificate>,
    #[doc = "Where the provider's metadata is read from; `null` when it was pasted. Kaeso
        reads it again every six hours, and when an answer's signature doesn't verify."]
    pub metadata_url: Option<String>,
    #[doc = "When the metadata was last read from `metadata_url`; `null` when it was pasted."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub metadata_read_at: Option<time::OffsetDateTime>,
    #[doc = "The name-id format Kaeso asks for: `email`, `persistent` or `unspecified`."]
    #[schema(example = "email")]
    pub name_id_format: String,
    #[doc = "The attribute with the email address; `null`: the name id is the address."]
    pub email_attribute: Option<String>,
    #[doc = "The attribute with the person's name; `null`: no name is read."]
    pub name_attribute: Option<String>,
    #[doc = "The attribute with the person's groups; `null`: the attribute named like
        the group settings' claim."]
    pub groups_attribute: Option<String>,
    #[doc = "Whether a sign-in started at the provider, without a request from Kaeso,
        is accepted."]
    pub idp_initiated: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A signing certificate of a SAML identity provider.")]
pub struct SamlCertificate {
    #[doc = "The SHA-256 fingerprint of the certificate, in hex."]
    pub sha256: String,
    #[doc = "When the certificate expires; `null` when it doesn't say."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub not_after: Option<time::OffsetDateTime>,
}

fn saml_view(settings: saml_store::Settings) -> ApiResult<SamlView> {
    Ok(SamlView {
        certificates: crate::platform::auth::saml::certificates(&settings)?
            .into_iter()
            .map(|c| SamlCertificate {
                sha256: c.sha256,
                not_after: c.not_after,
            })
            .collect(),
        sso_url: settings.sso_url,
        metadata_url: settings.metadata_url,
        metadata_read_at: settings.metadata_read_at,
        name_id_format: settings.name_id_format,
        email_attribute: settings.email_attribute,
        name_attribute: settings.name_attribute,
        groups_attribute: settings.groups_attribute,
        idp_initiated: settings.idp_initiated,
    })
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "An email domain of the SSO connection.")]
pub struct SsoDomain {
    #[doc = "The domain; internationalised domains in Unicode."]
    #[schema(example = "acme.example")]
    pub domain: String,
    #[doc = "Whether the domain is verified by its DNS TXT record."]
    pub verified: bool,
    #[doc = "When it was verified; `null` while it isn't."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub verified_at: Option<time::OffsetDateTime>,
    #[doc = "The DNS name of the TXT record that proves the org holds the domain."]
    #[schema(example = "_kaeso-verify.acme.example")]
    pub record_name: String,
    #[doc = "The TXT record's value, the same for every domain of the org."]
    #[schema(example = "kaeso-verify=Qm9ZtX3c8L1aV7pK2rN5wE0yH4uJ6sD9fG1bC3xT8eA")]
    pub record_value: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The org's security settings.")]
pub struct SecurityView {
    #[doc = "Whether members need two-factor authentication."]
    pub require_2fa: bool,
    #[doc = "Whether the accounts the org manages sign in only through its SSO,\n\
        everywhere on the install; guests keep their own sign-in."]
    pub require_sso: bool,
    #[doc = "The longest lifetime of new keys, in days; `null` for no limit."]
    pub max_key_lifetime_days: Option<i32>,
    #[doc = "The networks its API keys may be used from, in CIDR notation; empty for\n\
        every address."]
    pub allowed_networks: Vec<String>,
    #[doc = "Deprecated: the built-in org role of SSO users without an invite,\n\
        `custom` for a custom role; `null`: invite only. Removed in 0.13.0."]
    #[schema(deprecated)]
    pub sso_default_preset: Option<String>,
    #[doc = "The org role of SSO users without an invite; `null`: invite only."]
    pub sso_default_role: Option<RoleRef>,
    #[doc = "The SSO connection, if one is set up."]
    pub sso: Option<SsoView>,
    #[doc = "The org's own redirect URL: the one to register in an identity\n\
        provider's OpenID Connect app for a new connection, also before one exists, and\n\
        the one a connection on the shared address moves to."]
    pub sso_redirect_url: String,
    #[doc = "The SAML assertion consumer service: where an identity provider posts
        its answer, to register in its SAML app, also before a connection exists."]
    pub saml_acs_url: String,
    #[doc = "Kaeso's SAML entity id for this org, the audience to register at the
        identity provider; the address also serves the service provider metadata."]
    pub saml_entity_id: String,
    #[doc = "Who the organization's shared links may reach, and for how long."]
    pub shared_links: crate::platform::share::SharedLinksPolicy,
}

async fn view(state: &AppState, org: &orgs::Org) -> ApiResult<SecurityView> {
    let verified_at = oidc::verified_at(&state.pg, org.id).await?;
    let saml = match saml_store::get(&state.pg, org.id).await? {
        Some(settings) => Some(saml_view(settings)?),
        None => None,
    };
    let own_redirect = |c: &oidc::Connection| c.protocol == oidc::SAML || c.own_redirect;
    let redirect_url = |c: &oidc::Connection| {
        if c.protocol == oidc::SAML {
            crate::platform::auth::saml::acs_url(state, OrgId::from_uuid(org.id))
        } else if c.own_redirect {
            crate::auth::oidc::org_redirect_url(state, OrgId::from_uuid(org.id))
        } else {
            crate::auth::oidc::redirect_url(state)
        }
    };
    let sso = oidc::get(&state.pg, org.id).await?.map(|c| SsoView {
        saml: saml.filter(|_| c.protocol == oidc::SAML),
        redirect_url: redirect_url(&c),
        own_redirect: own_redirect(&c),
        protocol: c.protocol,
        domains: c
            .domains
            .iter()
            .map(|d| {
                let at = verified_at.iter().find(|(v, _)| v == d).map(|(_, at)| *at);
                SsoDomain {
                    domain: kaeso_core::email::display_domain(d),
                    verified: at.is_some(),
                    verified_at: at,
                    record_name: dns::record_name(d),
                    record_value: dns::record_value(&c.verification_token),
                }
            })
            .collect(),
        issuer: c.issuer,
        client_id: c.client_id,
        key_id: c.key_id,
        name: c.display_name,
        auto_redirect: c.auto_redirect,
        require_email_verified: c.require_email_verified,
        confirms_sign_in: c.confirms_sign_in,
    });
    let sso_default_role = match (org.sso_default_preset.as_deref(), org.sso_default_role_id) {
        (None, _) => None,
        (Some(_), Some(id)) => {
            let book = RoleBook::load(&state.pg, org.id).await?;
            Some(RoleRef::custom(
                Some(id),
                book.get(id).map(|r| r.name.as_str()),
            ))
        }
        (Some(p), None) => p.parse::<OrgPreset>().ok().map(RoleRef::org_builtin),
    };
    Ok(SecurityView {
        require_2fa: org.require_2fa,
        require_sso: org.require_sso,
        max_key_lifetime_days: org.max_key_lifetime_days,
        allowed_networks: networks::shown(&org.allowed_networks),
        sso_default_preset: org.sso_default_preset.clone(),
        sso_default_role,
        sso,
        sso_redirect_url: crate::auth::oidc::org_redirect_url(state, OrgId::from_uuid(org.id)),
        saml_acs_url: crate::platform::auth::saml::acs_url(state, OrgId::from_uuid(org.id)),
        saml_entity_id: crate::platform::auth::saml::entity_id(state, OrgId::from_uuid(org.id)),
        shared_links: crate::platform::share::SharedLinksPolicy::of(
            &kaeso_store::pg::shared_links::policy(&state.pg, org.id).await?,
        ),
    })
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/security",
    summary = "The org's security settings.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = SecurityView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<Json<SecurityView>> {
    Ok(Json(view(&state, &ctx.org()?.org).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "An SSO connection.")]
pub struct SsoRequest {
    #[doc = "How the provider signs people in: `oidc` (the default) or `saml`. An org
        has one connection, so sending the other protocol replaces it."]
    #[schema(example = "oidc")]
    pub protocol: Option<String>,
    #[doc = "For `oidc`, required: the issuer URL; Kaeso fetches
        `/.well-known/openid-configuration` from it. Not sent for `saml`."]
    #[schema(example = "https://login.acme.example")]
    pub issuer: Option<String>,
    #[doc = "For `oidc`, required: the client id registered at the provider."]
    pub client_id: Option<String>,
    #[doc = "For `saml`, required: the SAML settings."]
    pub saml: Option<SamlRequest>,
    #[doc = "The client secret. Required when creating or when `issuer` or\n\
        `client_id` changes; leave out otherwise to keep the stored one. Never\n\
        returned."]
    #[schema(value_type = Option<String>, write_only)]
    pub client_secret: Option<SecretString>,
    #[doc = "The email domains that sign in through this provider (at least one)."]
    #[schema(example = json!(["acme.example"]))]
    pub domains: Vec<String>,
    #[doc = "The org role of SSO users who arrive without an invite: a built-in\n\
        role other than `owner`, or a custom org role's id; `null` for invite\n\
        only. Only a role whose rights the caller holds can be chosen."]
    #[schema(example = "developer")]
    pub default_role: Option<String>,
    #[doc = "Deprecated: the built-in role; send `default_role` instead. Removed in 0.13.0."]
    #[schema(deprecated)]
    pub default_preset: Option<String>,
    #[doc = "The name on the sign-in button, 1 to 50 characters, such as `Acme ID`.\n\
        Leave out to keep the stored one; an empty string removes it."]
    #[schema(example = "Acme ID")]
    pub name: Option<String>,
    #[doc = "Send people on to the provider right after they enter their address,\n\
        when the sign-in page offers it alone, without showing its button.\n\
        Leave out to keep the stored choice; off for a new connection."]
    pub auto_redirect: Option<bool>,
    #[doc = "Refuse ID tokens that don't mark the address as verified with\n\
        `email_verified`. Turn off only for a provider that never sends the\n\
        claim and verifies every address itself; `email_verified: false` is\n\
        always refused. Leave out to keep the stored choice; on for a new\n\
        connection."]
    pub require_email_verified: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The SAML 2.0 settings of an SSO connection.")]
pub struct SamlRequest {
    #[doc = "The address of the provider's metadata; Kaeso reads its entity id,
        sign-in address and signing certificates from it now, and the address and
        certificates again every six hours. Send this or `metadata_xml`; leave both
        out to keep what is stored."]
    #[schema(example = "https://login.acme.example/saml/metadata")]
    pub metadata_url: Option<String>,
    #[doc = "The provider's metadata XML, pasted. It isn't read again, so paste it anew
        while the provider lists both its old and new certificate."]
    pub metadata_xml: Option<String>,
    #[doc = "The name-id format to ask for: `email` (the default), `persistent` or
        `unspecified`. Leave out to keep the stored one."]
    #[schema(example = "email")]
    pub name_id_format: Option<String>,
    #[doc = "The attribute with the email address. Leave out to keep the stored
        one; an empty string reads the address from the name id."]
    #[schema(example = "email")]
    pub email_attribute: Option<String>,
    #[doc = "The attribute with the person's name. Leave out to keep the stored
        one; an empty string reads no name."]
    #[schema(example = "displayName")]
    pub name_attribute: Option<String>,
    #[doc = "The attribute with the person's groups, read for the org's group
        rules. Leave out to keep the stored one; an empty string reads the
        attribute named like the group settings' claim."]
    #[schema(example = "groups")]
    pub groups_attribute: Option<String>,
    #[doc = "Accept a sign-in started at the provider, without a request from
        Kaeso. Leave out to keep the stored choice; off for a new connection."]
    pub idp_initiated: Option<bool>,
}

struct OidcTarget {
    issuer: String,
    client_id: String,
    sealed: Sealed,
}

async fn oidc_target(
    state: &AppState,
    org: OrgId,
    req: &SsoRequest,
    existing: Option<&oidc::Connection>,
) -> ApiResult<OidcTarget> {
    let issuer = url::Url::parse(req.issuer.as_deref().unwrap_or_default().trim())
        .map_err(|_| ApiError::invalid("issuer", "`issuer` must be a URL."))?;
    if !matches!(issuer.scheme(), "https" | "http") {
        return Err(ApiError::invalid(
            "issuer",
            "`issuer` must be an https URL.",
        ));
    }
    if issuer.query().is_some()
        || issuer.fragment().is_some()
        || !issuer.username().is_empty()
        || issuer.password().is_some()
    {
        return Err(ApiError::invalid(
            "issuer",
            "`issuer` takes no query, fragment or credentials.",
        ));
    }
    let issuer = issuer.as_str().trim_end_matches('/').to_owned();
    let client_id = req.client_id.as_deref().unwrap_or_default().trim();
    if client_id.is_empty() {
        return Err(ApiError::invalid("client_id", "`client_id` is required."));
    }
    let secret: String = match (&req.client_secret, existing) {
        (Some(s), _) => s.expose_secret().to_owned(),
        (None, Some(c)) if c.issuer != issuer || c.client_id != client_id => {
            return Err(ApiError::invalid(
                "client_secret",
                "Send `client_secret` again when you change `issuer` or `client_id`.",
            ));
        }
        (None, Some(c)) => {
            let sealed = Sealed {
                ciphertext: c.secret_ciphertext.clone(),
                nonce: c.secret_nonce.clone(),
                wrapped_key: c.wrapped_key.clone(),
                key_id: c.key_id.clone(),
            };
            let plain = kaeso_crypto::open(&state.keyring, &sealed, &secret_aad(org))
                .map_err(ApiError::internal)?;
            String::from_utf8(plain.expose_secret().clone()).map_err(ApiError::internal)?
        }
        (None, None) => {
            return Err(ApiError::invalid(
                "client_secret",
                "`client_secret` is required for a new connection.",
            ));
        }
    };
    let redirect = crate::auth::oidc::org_redirect_url(state, org);
    Provider::discover(state, &issuer, client_id, secret.clone(), &redirect)
        .await
        .map_err(|e| {
            tracing::info!(error = %e, "SSO connection unusable");
            ApiError::invalid("issuer", e.message())
        })?;
    let sealed = kaeso_crypto::seal(&state.keyring, secret.as_bytes(), &secret_aad(org))
        .map_err(ApiError::internal)?;
    Ok(OidcTarget {
        issuer,
        client_id: client_id.to_owned(),
        sealed,
    })
}

fn attribute(
    field: &str,
    sent: Option<&str>,
    stored: Option<&String>,
) -> ApiResult<Option<String>> {
    match sent.map(str::trim) {
        None => Ok(stored.cloned()),
        Some("") => Ok(None),
        Some(name) if name.chars().count() > 200 || name.chars().any(char::is_control) => Err(
            ApiError::invalid(field, format!("`{field}` is at most 200 characters.")),
        ),
        Some(name) => Ok(Some(name.to_owned())),
    }
}

/// Whether a SAML save keeps the stored metadata: it sends neither an address nor a document.
fn keeps_metadata(req: &SsoRequest) -> bool {
    req.saml.as_ref().is_some_and(|saml| {
        saml.metadata_url
            .as_deref()
            .is_none_or(|u| u.trim().is_empty())
            && saml
                .metadata_xml
                .as_deref()
                .is_none_or(|x| x.trim().is_empty())
    })
}

/// Whether the new settings trust nothing the stored ones don't: the same metadata address, which
/// the refresh reads certificates from too, or pasted metadata without a new certificate.
fn already_trusted(stored: &saml_store::Settings, new: &saml_store::Settings) -> bool {
    match &new.metadata_url {
        Some(url) => stored.metadata_url.as_ref() == Some(url),
        None => new
            .certificates
            .iter()
            .all(|c| stored.certificates.contains(c)),
    }
}

async fn saml_target(
    state: &AppState,
    org: OrgId,
    req: &SsoRequest,
    stored: Option<(&oidc::Connection, saml_store::Settings)>,
) -> ApiResult<(String, saml_store::Settings)> {
    let Some(saml) = &req.saml else {
        return Err(ApiError::invalid(
            "saml",
            "`saml` is required for a SAML connection.",
        ));
    };
    if req.issuer.is_some() || req.client_id.is_some() || req.client_secret.is_some() {
        return Err(ApiError::invalid(
            "protocol",
            "A SAML connection takes no `issuer`, `client_id` or `client_secret`.",
        ));
    }
    let unusable = |param: &str, e: SamlError| {
        tracing::info!(error = %e, "SAML metadata unusable");
        ApiError::invalid(param, e.message())
    };
    let metadata_url = saml
        .metadata_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty());
    let metadata_xml = saml
        .metadata_xml
        .as_deref()
        .filter(|x| !x.trim().is_empty());
    let (issuer, sso_url, certificates, metadata_url, (read_at, checked_at)) =
        match (metadata_url, metadata_xml, &stored) {
            (Some(_), Some(_), _) => {
                return Err(ApiError::invalid(
                    "saml.metadata_xml",
                    "Send either `metadata_url` or `metadata_xml`, not both.",
                ));
            }
            (Some(url), None, _) => {
                let parsed = url::Url::parse(url)
                    .ok()
                    .filter(|u| matches!(u.scheme(), "https" | "http"))
                    .ok_or_else(|| {
                        ApiError::invalid(
                            "saml.metadata_url",
                            "`metadata_url` must be an https URL.",
                        )
                    })?;
                let metadata = crate::auth::saml::fetch_idp_metadata(
                    state.config.auth.oidc_allow_private_networks,
                    parsed.as_str(),
                )
                .await
                .map_err(|e| unusable("saml.metadata_url", e))?;
                (
                    metadata.entity_id,
                    metadata.sso_url,
                    metadata.certificates,
                    Some(parsed.to_string()),
                    (Some(state.clock.now()), Some(state.clock.now())),
                )
            }
            (None, Some(xml), _) => {
                let metadata = crate::auth::saml::parse_idp_metadata(xml)
                    .map_err(|e| unusable("saml.metadata_xml", e))?;
                (
                    metadata.entity_id,
                    metadata.sso_url,
                    metadata.certificates,
                    None,
                    (None, None),
                )
            }
            (None, None, Some((connection, settings))) => (
                connection.issuer.clone(),
                settings.sso_url.clone(),
                crate::platform::auth::saml::certificates(settings)?,
                settings.metadata_url.clone(),
                (settings.metadata_read_at, settings.metadata_checked_at),
            ),
            (None, None, None) => {
                return Err(ApiError::invalid(
                    "saml.metadata_url",
                    "Send `metadata_url` or `metadata_xml` for a new SAML connection.",
                ));
            }
        };
    if !crate::services::saml_metadata::sign_in_page_allowed(
        state,
        metadata_url.as_deref(),
        &sso_url,
    ) {
        return Err(ApiError::invalid(
            "saml",
            "The identity provider's sign-in address must be an https URL.",
        ));
    }
    let stored = stored.as_ref().map(|(_, settings)| settings);
    let name_id_format = match saml.name_id_format.as_deref() {
        None => stored.map_or_else(
            || NameIdFormat::Email.as_str().to_owned(),
            |s| s.name_id_format.clone(),
        ),
        Some(format) => NameIdFormat::parse(format)
            .ok_or_else(|| {
                ApiError::invalid(
                    "saml.name_id_format",
                    "`name_id_format` is `email`, `persistent` or `unspecified`.",
                )
            })?
            .as_str()
            .to_owned(),
    };
    Ok((
        issuer,
        saml_store::Settings {
            org_id: org.uuid(),
            sso_url,
            certificates: certificates.into_iter().map(|c| c.der_base64).collect(),
            metadata_url,
            metadata_read_at: read_at,
            metadata_checked_at: checked_at,
            name_id_format,
            email_attribute: attribute(
                "saml.email_attribute",
                saml.email_attribute.as_deref(),
                stored.and_then(|s| s.email_attribute.as_ref()),
            )?,
            name_attribute: attribute(
                "saml.name_attribute",
                saml.name_attribute.as_deref(),
                stored.and_then(|s| s.name_attribute.as_ref()),
            )?,
            groups_attribute: attribute(
                "saml.groups_attribute",
                saml.groups_attribute.as_deref(),
                stored.and_then(|s| s.groups_attribute.as_ref()),
            )?,
            idp_initiated: saml
                .idp_initiated
                .unwrap_or_else(|| stored.is_some_and(|s| s.idp_initiated)),
        },
    ))
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/security/sso",
    summary = "Sets up or replaces the SSO connection. The provider's discovery\n\
    document or SAML metadata is read first, so a mistake shows now, not at sign-in.",
    description = "A new `protocol`, `issuer` (for SAML, entity id) or `client_id` ends every \
    session the previous provider signed in to the org, and the agents and portal grants \
    approved in them, since that provider no longer vouches for them. While SSO is required, a \
    new `protocol` or `issuer` is refused. A new provider or groups attribute needs every right \
    the group rules and the provider's groups give. Under the same entity id, only an owner adds \
    a signing certificate or another metadata address. When someone else connects a provider, \
    accounts waiting for their first single sign-on, and for SAML those linked to the same \
    entity id before, must be linked again.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = SsoRequest,
    responses((status = 200, body = SecurityView))
)]
pub async fn put_sso(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<SsoRequest>,
) -> ApiResult<Json<SecurityView>> {
    let scope = ctx.org()?;
    let org = scope.id();
    let protocol = match req.protocol.as_deref() {
        None | Some(oidc::OIDC) => oidc::OIDC,
        Some(oidc::SAML) => oidc::SAML,
        Some(_) => {
            return Err(ApiError::invalid(
                "protocol",
                "`protocol` is `oidc` or `saml`.",
            ));
        }
    };
    if protocol == oidc::OIDC && req.saml.is_some() {
        return Err(ApiError::invalid(
            "saml",
            "Send `saml` only with the protocol `saml`.",
        ));
    }
    let mut domains = Vec::new();
    for (i, d) in req.domains.iter().enumerate() {
        let domain = kaeso_core::email::normalize_domain(d.trim().trim_start_matches('@'))
            .ok_or_else(|| {
                ApiError::invalid(&format!("domains[{i}]"), format!("`{d}` is not a domain."))
            })?;
        if kaeso_core::email::is_public_mail(&domain) {
            return Err(ApiError::invalid(
                &format!("domains[{i}]"),
                format!("`{d}` is a public mail domain; name your organization's own domains."),
            ));
        }
        domains.push(domain);
    }
    domains.sort();
    domains.dedup();
    if domains.is_empty() {
        return Err(ApiError::invalid(
            "domains",
            "Name at least one email domain whose users sign in through this provider.",
        ));
    }
    let default_role = match req
        .default_role
        .as_deref()
        .or(req.default_preset.as_deref())
    {
        None => None,
        Some(r) => {
            let book = RoleBook::load(&state.pg, scope.org.id).await?;
            let (grant, _) = book.org_role(r, "default_role")?;
            if grant.is_owner() {
                return Err(ApiError::invalid(
                    "default_role",
                    "SSO can't make owners; choose another role.",
                ));
            }
            check_org(scope, None, &grant)?;
            Some(org_to_store(&grant))
        }
    };
    let existing = oidc::get(&state.pg, scope.org.id).await?;
    let display_name = match req.name.as_deref().map(str::trim) {
        None => existing.as_ref().and_then(|c| c.display_name.clone()),
        Some("") => None,
        Some(name) => Some(crate::platform::validate::validate_label("name", name, 50)?),
    };
    let auto_redirect = req
        .auto_redirect
        .unwrap_or_else(|| existing.as_ref().is_some_and(|c| c.auto_redirect));
    let require_email_verified = req
        .require_email_verified
        .unwrap_or_else(|| existing.as_ref().is_none_or(|c| c.require_email_verified));
    let (issuer, client_id, sealed, mut saml) = if protocol == oidc::SAML {
        let stored = match existing.as_ref().filter(|c| c.protocol == oidc::SAML) {
            Some(connection) => saml_store::get(&state.pg, scope.org.id)
                .await?
                .map(|settings| (connection, settings)),
            None => None,
        };
        let (issuer, settings) = saml_target(&state, org, &req, stored).await?;
        let unsealed = Sealed {
            ciphertext: Vec::new(),
            nonce: Vec::new(),
            wrapped_key: Vec::new(),
            key_id: String::new(),
        };
        (issuer, String::new(), unsealed, Some(settings))
    } else {
        let target = oidc_target(
            &state,
            org,
            &req,
            existing.as_ref().filter(|c| c.protocol == oidc::OIDC),
        )
        .await?;
        (target.issuer, target.client_id, target.sealed, None)
    };
    let mut tx = state.pg.begin().await?;
    let mut row = lock_changeable(&mut tx, &ctx).await?;
    let before = oidc::get(&mut *tx, scope.org.id).await?;
    let same_provider = before
        .as_ref()
        .is_some_and(|c| c.protocol == protocol && c.issuer == issuer);
    // Its sessions would end and its links no longer count, while no other sign-in is allowed.
    if row.require_sso && before.is_some() && !same_provider {
        return Err(ApiError::Conflict(STOP_REQUIRING_FIRST.into()));
    }
    let same_client = same_provider && before.as_ref().is_some_and(|c| c.client_id == client_id);
    let repointed = before.is_some() && !same_client;
    let stored = oidc::upsert(
        &mut tx,
        &oidc::Connection {
            org_id: scope.org.id,
            protocol: protocol.to_owned(),
            issuer: issuer.clone(),
            client_id: client_id.clone(),
            secret_ciphertext: sealed.ciphertext,
            secret_nonce: sealed.nonce,
            wrapped_key: sealed.wrapped_key,
            key_id: sealed.key_id,
            domains: domains.clone(),
            verified_domains: Vec::new(),
            verification_token: existing
                .as_ref()
                .map_or_else(kaeso_crypto::random_token, |c| c.verification_token.clone()),
            display_name: display_name.clone(),
            auto_redirect,
            require_email_verified,
            confirms_sign_in: None,
            own_redirect: true,
        },
    )
    .await?;
    if let oidc::Upserted::DomainTaken(domain) = stored {
        return Err(ApiError::Conflict(format!(
            "The domain {} is verified by another organization.",
            kaeso_core::email::display_domain(&domain)
        )));
    }
    let mut same_groups = same_client;
    if let Some(settings) = &mut saml {
        // Read under the locks the metadata refresh takes and in its order (the connection row,
        // then these settings), so a refresh that committed after the read above isn't undone by
        // the copy taken then.
        if same_provider && let Some(locked) = saml_store::lock(&mut *tx, scope.org.id).await? {
            same_groups &= settings.groups_attribute == locked.groups_attribute;
            if keeps_metadata(&req) {
                settings.sso_url = locked.sso_url;
                settings.certificates = locked.certificates;
                settings.metadata_url = locked.metadata_url;
                settings.metadata_read_at = locked.metadata_read_at;
                settings.metadata_checked_at = locked.metadata_checked_at;
            } else if !scope.is_owner() && !already_trusted(&locked, settings) {
                return Err(ApiError::PermissionDenied(OWNERS_ADD_TRUST.into()));
            }
        }
        saml_store::upsert(&mut *tx, settings).await?;
    }
    if !same_groups {
        super::sso_groups::check_given_by_provider(&mut tx, scope).await?;
    }
    // Links carry over to a provider an owner chose or one that proved to be the same: an OpenID
    // Connect issuer does by its address, while a SAML entity id is only a name.
    let unlinked = if same_provider || scope.is_owner() {
        0
    } else {
        let named = (protocol == oidc::SAML).then_some(issuer.as_str());
        sso_identities::forget_provider(&mut *tx, scope.org.id, named).await?
    };
    row.sso_default_preset = default_role.as_ref().map(|g| g.preset.clone());
    row.sso_default_role_id = default_role.and_then(|g| g.role_id);
    orgs::update(&mut *tx, &row).await?;
    // Only after the upsert has the connection row's lock: an SSO callback holds it until its
    // session is committed, so that session is ended here rather than outliving the change.
    let ended = if repointed {
        sessions::revoke_sso_in(&mut tx, scope.org.id, None, ctx.now).await?
    } else {
        sessions::Ended::default()
    };
    let mut after = serde_json::json!({ "protocol": protocol, "issuer": issuer, "client_id": client_id, "domains": domains, "default_preset": row.sso_default_preset, "default_role": row.sso_default_role_id.map(|r| kaeso_core::id::RoleId::from_uuid(r).to_string()), "secret_replaced": req.client_secret.is_some(), "name": display_name, "auto_redirect": auto_redirect, "require_email_verified": require_email_verified });
    if let Some(fields) = after.as_object_mut() {
        fields.extend(ended.counts());
        if unlinked > 0 {
            fields.insert("accounts_unlinked".into(), unlinked.into());
        }
        if let Some(settings) = &saml {
            let fingerprints: Vec<String> = crate::platform::auth::saml::certificates(settings)?
                .into_iter()
                .map(|c| c.sha256)
                .collect();
            fields.insert(
                "saml".into(),
                serde_json::json!({ "sso_url": settings.sso_url, "certificates": fingerprints, "metadata_url": settings.metadata_url, "name_id_format": settings.name_id_format, "email_attribute": settings.email_attribute, "name_attribute": settings.name_attribute, "groups_attribute": settings.groups_attribute, "idp_initiated": settings.idp_initiated }),
            );
        }
    }
    ctx.audit(Some(org), Action::SecuritySsoUpdate)
        .target("org", org)
        .after(after)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    ended.forget(&state).await;
    Ok(Json(view(&state, &row).await?))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/security/sso/verify",
    summary = "Verifies the SSO connection's email domains: looks up each unverified\n\
    domain's TXT record and marks the domains whose record holds the org's value.",
    description = "Each domain needs a TXT record named `_kaeso-verify.<domain>` with the value \
    in `record_value`. Domains whose record isn't found yet stay unverified; DNS changes can take \
    a while to show.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = SecurityView))
)]
pub async fn verify_domains(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<Json<SecurityView>> {
    let scope = ctx.org()?;
    let org = scope.id();
    let connection = oidc::get(&state.pg, scope.org.id)
        .await?
        .ok_or_else(|| ApiError::not_found("SSO connection"))?;
    let wanted = dns::record_value(&connection.verification_token);
    let mut proven = Vec::new();
    for domain in connection
        .domains
        .iter()
        .filter(|d| !connection.verified_domains.contains(d))
    {
        match state.dns.txt(&dns::record_name(domain)).await {
            Ok(values) if values.iter().any(|v| v.trim() == wanted) => proven.push(domain.clone()),
            Ok(_) => {}
            Err(e) => {
                tracing::info!(error = %e, domain = %domain, "SSO domain lookup failed");
                return Err(ApiError::Unavailable(
                    "The domain's DNS records couldn't be read; try again shortly.".into(),
                ));
            }
        }
    }
    let mut tx = state.pg.begin().await?;
    let row = lock_changeable(&mut tx, &ctx).await?;
    let mut ended_all = Vec::new();
    for domain in &proven {
        if oidc::verified_elsewhere(&mut *tx, row.id, domain).await? {
            return Err(ApiError::Conflict(format!(
                "The domain {} is verified by another organization.",
                kaeso_core::email::display_domain(domain)
            )));
        }
        if oidc::mark_verified(&mut *tx, row.id, domain, ctx.now).await? {
            let ended = if row.require_sso {
                end_other_sign_ins(&mut tx, &ctx, std::slice::from_ref(domain)).await?
            } else {
                sessions::Ended::default()
            };
            let mut after = serde_json::Map::new();
            after.insert("domain".into(), domain.as_str().into());
            after.extend(ended.counts());
            ctx.audit(Some(org), Action::SecuritySsoDomainVerify)
                .target("org", org)
                .after(after)
                .write(&mut tx)
                .await?;
            ended_all.push(ended);
        }
    }
    tx.commit().await?;
    for ended in &ended_all {
        ended.forget(&state).await;
    }
    Ok(Json(view(&state, &row).await?))
}

const ALREADY_OWN: &str = "This connection already uses the organization's own redirect URL.";

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Where to come back to from the identity provider.")]
pub struct OwnRedirectRequest {
    #[doc = "The console path to come back to, as in `POST auth/oidc/start`. Without\n\
        it, the console's start page."]
    #[schema(example = "/settings/orgs/org_acme/security")]
    pub next: Option<String>,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/security/sso/own-redirect",
    summary = "Starts moving an OpenID Connect connection from the redirect URL every\n\
    organization shares to the org's own (`sso_redirect_url`): answers with the provider's URL.",
    description = "Register the org's own redirect URL at the provider first. The browser signs \
    in there once, without signing anyone in to Kaeso; when the provider sends it back to the \
    new address, the connection uses that address from then on and the browser comes back to \
    `next` with `#sso_redirect=own`. Otherwise it comes back to `next` with an error code in \
    `#sso_error=`, as in `auth/oidc/callback`, and nothing changes. Sign-ins started before \
    finish at the address they started with. Needs a console session with a sign-in within \
    the last 15 minutes.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = OwnRedirectRequest,
    responses((status = 200, body = StartResponse))
)]
pub async fn own_redirect(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<OwnRedirectRequest>,
) -> ApiResult<Response> {
    let scope = ctx.org()?;
    let me = ctx.user_id()?;
    let session = kaeso_core::id::SessionId::from_uuid(ctx.session()?.id);
    let back = next::validate(&state.config.public_url, req.next.as_deref())?;
    let connection = oidc::get(&state.pg, scope.org.id)
        .await?
        .ok_or_else(|| ApiError::not_found("SSO connection"))?;
    if connection.protocol != oidc::OIDC || connection.own_redirect {
        return Err(ApiError::Conflict(ALREADY_OWN.into()));
    }
    let started = begin_own_redirect(&state, &ctx, scope.id(), me, session, back).await?;
    Ok((
        [(header::SET_COOKIE, started.cookie)],
        Json(StartResponse {
            authorization_url: started.authorization_url,
        }),
    )
        .into_response())
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/security/sso",
    summary = "Removes the SSO connection and ends every session it signed in. Refused\n\
    while SSO is required.",
    description = "The agents and portal grants approved in those sessions end with them.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 204, description = "Removed."))
)]
pub async fn delete_sso(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<StatusCode> {
    let scope = ctx.org()?;
    let mut tx = state.pg.begin().await?;
    let mut row = lock_changeable(&mut tx, &ctx).await?;
    if row.require_sso {
        return Err(ApiError::Conflict(STOP_REQUIRING_FIRST.into()));
    }
    if !oidc::delete(&mut *tx, row.id).await? {
        return Err(ApiError::not_found("SSO connection"));
    }
    row.sso_default_preset = None;
    row.sso_default_role_id = None;
    orgs::update(&mut *tx, &row).await?;
    // Only after the delete has the connection row's lock, as in `put_sso`.
    let ended = sessions::revoke_sso_in(&mut tx, row.id, None, ctx.now).await?;
    ctx.audit(Some(scope.id()), Action::SecuritySsoDelete)
        .target("org", scope.id())
        .after(ended.counts())
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    ended.forget(&state).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A switch.")]
pub struct Switch {
    #[doc = "On or off."]
    pub enabled: bool,
}

async fn set_flag(
    state: &AppState,
    ctx: &Ctx,
    action: Action,
    apply: impl FnOnce(&mut orgs::Org),
) -> ApiResult<Json<SecurityView>> {
    let scope = ctx.org()?;
    let mut tx = state.pg.begin().await?;
    let before = lock_changeable(&mut tx, ctx).await?;
    let mut row = before.clone();
    apply(&mut row);
    let mut ended = sessions::Ended::default();
    if row.require_sso && !before.require_sso {
        let connection = oidc::get(&mut *tx, row.id).await?.ok_or_else(|| {
            ApiError::Conflict("Set up an SSO connection before requiring SSO.".into())
        })?;
        ended = end_other_sign_ins(&mut tx, ctx, &connection.verified_domains).await?;
    }
    orgs::update(&mut *tx, &row).await?;
    let mut after = serde_json::to_value(OrgView::from_row(&row)).map_err(ApiError::internal)?;
    if let (false, Some(fields)) = (ended.is_empty(), after.as_object_mut()) {
        fields.extend(ended.counts());
    }
    ctx.audit(Some(scope.id()), action)
        .target("org", scope.id())
        .before(OrgView::from_row(&before))
        .after(after)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    ended.forget(state).await;
    Ok(Json(view(state, &row).await?))
}

// Requiring SSO covers the accounts the org manages everywhere, so their sessions, agents and
// portal grants from a password or a sign-in link end; the caller's session stays, and the org
// closes to it instead.
async fn end_other_sign_ins(
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    domains: &[String],
) -> ApiResult<sessions::Ended> {
    if domains.is_empty() {
        return Ok(sessions::Ended::default());
    }
    let keep = ctx.session().ok().map(|s| SessionId::from_uuid(s.id));
    Ok(sessions::revoke_other_sign_ins_in(&mut *tx, domains, keep, ctx.now).await?)
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/security/require-sso",
    summary = "Requires (or stops requiring) the accounts the org manages to sign in\n\
    only through its SSO. Needs an SSO connection.",
    description = "The accounts at the org's verified email domains then can't sign in with a \
    password or a sign-in link anywhere on the install, and their sessions from those end, with the \
    agents and portal grants approved in them, except the session making the request. Guests, \
    members at other domains, keep their own sign-in. A sign-in link from \
    `kaeso-instance user sign-in-link` still works.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = Switch,
    responses((status = 200, body = SecurityView))
)]
pub async fn require_sso(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<Switch>,
) -> ApiResult<Json<SecurityView>> {
    set_flag(&state, &ctx, Action::SecurityRequireSso, |o| {
        o.require_sso = req.enabled
    })
    .await
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/security/require-2fa",
    summary = "Requires (or stops requiring) two-factor authentication for members who\n\
    sign in with a password.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = Switch,
    responses((status = 200, body = SecurityView))
)]
pub async fn require_2fa(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<Switch>,
) -> ApiResult<Json<SecurityView>> {
    set_flag(&state, &ctx, Action::SecurityRequire2fa, |o| {
        o.require_2fa = req.enabled
    })
    .await
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A member whom requiring two-factor authentication would lock out.")]
pub struct MemberWithout2fa {
    #[doc = "The user."]
    pub id: kaeso_core::id::UserId,
    #[doc = "Their name."]
    pub name: String,
    #[doc = "Their address."]
    pub email: Option<String>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/security/members-without-2fa",
    summary = "The active members without an authenticator app, whom requiring two-factor\n\
    authentication locks out until they set one up.",
    description = "Accounts the org manages are left out while it requires single sign-on:\n\
    they always sign in through it. Sorted by name.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = List<MemberWithout2fa>))
)]
pub async fn members_without_2fa(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<Json<List<MemberWithout2fa>>> {
    let org = &ctx.org()?.org;
    let members: Vec<_> = kaeso_store::pg::members::all_org(&state.pg, org.id)
        .await?
        .into_iter()
        .filter(|m| m.user_state == "active")
        .collect();
    let ids: Vec<uuid::Uuid> = members.iter().map(|m| m.user_id).collect();
    let with_totp = kaeso_store::pg::totp::enabled_among(&state.pg, &ids).await?;
    let domains = super::members::domains(&state, org.id).await?;
    let mut left: Vec<MemberWithout2fa> = members
        .into_iter()
        .filter(|m| !with_totp.contains(&m.user_id))
        .filter(|m| {
            !(org.require_sso
                && domains
                    .manager(m.email.as_deref())
                    .is_some_and(|(manager, _)| manager == org.id))
        })
        .map(|m| MemberWithout2fa {
            id: kaeso_core::id::UserId::from_uuid(m.user_id),
            name: crate::platform::views::display_name(m.name.as_deref()),
            email: m.email,
        })
        .collect();
    left.sort_by_key(|m| m.name.to_lowercase());
    Ok(Json(List::complete(left)))
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/security/allowed-networks",
    summary = "Sets the networks the org's API keys may be used from; an empty list\n\
    allows every address. Only with a console session.",
    description = "Every API key and platform key of the organization works only from these \
    networks, and the lists of its projects and keys can only narrow them. Console sessions, \
    portal sign-ins and agents aren't checked, so the list can't lock a person out.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = AllowedNetworks,
    responses((status = 200, body = SecurityView))
)]
pub async fn allowed_networks(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<AllowedNetworks>,
) -> ApiResult<Json<SecurityView>> {
    let nets = networks::parse(&req.allowed_networks)?;
    let org = ctx.org()?.org.id;
    let view = set_flag(&state, &ctx, Action::SecurityAllowedNetworks, |o| {
        o.allowed_networks = nets
    })
    .await?;
    crate::services::keys::forget_org(&state, org).await;
    crate::portal::auth::forget_in(&state, org, None).await;
    Ok(view)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A key lifetime policy.")]
pub struct KeyPolicy {
    #[doc = "The longest lifetime of new keys in days (1 to 3650); `null` for no\n\
        limit. Existing keys keep their expiry."]
    #[schema(example = 90)]
    pub max_key_lifetime_days: Option<i32>,
}

pub(crate) fn validate_lifetime(days: Option<i32>) -> ApiResult<Option<i32>> {
    match days {
        Some(d) if !kaeso_core::keys::MAX_LIFETIME_DAYS.contains(&d) => Err(ApiError::invalid(
            "max_key_lifetime_days",
            "Use 1 to 3650 days, or null for no limit.",
        )),
        other => Ok(other),
    }
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/security/key-policy",
    summary = "Sets the org's maximum key lifetime.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = KeyPolicy,
    responses((status = 200, body = SecurityView))
)]
pub async fn key_policy(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<KeyPolicy>,
) -> ApiResult<Json<SecurityView>> {
    let days = validate_lifetime(req.max_key_lifetime_days)?;
    set_flag(&state, &ctx, Action::SecurityKeyPolicy, |o| {
        o.max_key_lifetime_days = days
    })
    .await
}

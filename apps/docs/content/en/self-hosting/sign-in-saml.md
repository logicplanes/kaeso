---
title: SAML single sign-on
nav: SAML
description: Connect an organization's identity provider over SAML 2.0, with steps for Okta, Microsoft Entra ID and Google Workspace.
order: 10
---

An organization's single sign-on connection speaks OpenID Connect or SAML 2.0. This page covers what is particular to SAML. Everything after the sign-in works the same for both: verified email domains, the role for new members, group rules, **Require single sign-on**, SCIM and managed accounts ([sign-in and single sign-on](sign-in.md)).

## What you register at the provider

The organization's **Security** page shows two addresses, also before you connect anything:

| In Kaeso | At the provider | Example |
| --- | --- | --- |
| **ACS URL** | Assertion consumer service, reply URL or single sign-on URL | `https://kaeso.example.com/platform/v1/auth/saml/org_…/acs` |
| **Entity id** | Audience, identifier or SP entity ID | `https://kaeso.example.com/platform/v1/auth/saml/org_…/metadata` |

The entity id address also serves Kaeso's own metadata, for providers that import it. Kaeso sends its sign-in requests unsigned by HTTP-Redirect and takes the answer by HTTP-POST. It asks for a signed assertion.

## Connect the provider

Under **Security**, choose **Connect** beside **Identity provider**, then **SAML 2.0**:

1. **Where is your identity provider?** Copy the **ACS URL** and the **Entity id** into your provider's app.
2. **Where is the provider's metadata?** Enter the app's metadata URL, or paste its metadata XML.
3. **Which values name the person?** Choose the name id format and the attributes, as below.
4. The email domains, the role for new members and the sign-in button, as for OpenID Connect ([single sign-on](../console/single-sign-on.md)).

Choose the same name id format at the provider as in Kaeso. Kaeso names its format in each request, and Okta and Google Workspace refuse a request whose format differs from the app's.

| Name id format | Choose it when |
| --- | --- |
| **Email address** | The name id is the person's address. This is the default. |
| **Persistent id** | The provider has an id that never changes. Name the email attribute too. |
| **Unspecified** | The provider sends another kind of name id. |

The attributes are optional. **Email attribute** names where the address comes from; left empty, the name id is the address. **Name attribute** gives a new account its display name. **Groups attribute** feeds the [group rules](../console/single-sign-on.md#roles-and-projects-from-your-providers-groups); left empty, Kaeso reads the attribute named like the rules' claim.

Kaeso links an account to the provider's entity id and the person's name id, not to the address. A transient name id changes at every sign-in, so Kaeso refuses it. Changing the format later changes everyone's name id, so members link their accounts again. Switching between OpenID Connect and SAML, or to another entity id, does the same and ends the sessions the old connection signed in.

## Certificates and metadata

Kaeso reads the sign-in address and the signing certificates from the provider's metadata. Where they come from decides how a certificate change reaches Kaeso:

- **From an address**, Kaeso reads the metadata when you save, every six hours, and as soon as an answer's signature doesn't verify, at most every five minutes. A new certificate therefore works without you. The audit log records each change as `security.sso_update` with `"by": "metadata"`.
- **Pasted metadata** never changes by itself. An owner pastes the new metadata while the provider lists both the old and the new certificate, before it signs with the new one.

The certificates decide whose sign-ins count, so only owners add a certificate or another metadata address to a connected provider; changes read from the stored address need nobody. When an admin who isn't an owner connects a SAML provider, members link their accounts again, even under an entity id the organization used before.

Metadata that names another entity id is another provider, so Kaeso doesn't take it from an address; save the connection again. A connection keeps up to four signing certificates. The **Security** page shows each one's SHA-256 fingerprint and expiry date. Kaeso checks the signature against the key, not the expiry, as SAML providers often sign with self-signed certificates.

Kaeso refuses metadata that asks for signed requests (`WantAuthnRequestsSigned="true"`), since it doesn't sign its own. Reading metadata from a private network address needs [`auth.oidc_allow_private_networks`](configuration.md#sign-in), as for OpenID Connect discovery.

## What Kaeso checks

Every answer passes all of these, or the sign-in page shows `answer_unverified`:

- The assertion, or the response around it, is signed with one of the connection's certificates: RSA or ECDSA with SHA-256, SHA-384 or SHA-512, one enveloped reference, exclusive canonicalization. Kaeso refuses SHA-1, HMAC signatures and any other transform. Every signature in the answer must verify.
- The answer holds exactly one assertion and no other signature. A `DOCTYPE`, which carries entities, and an encrypted assertion are refused.
- `Destination` and `Recipient` are the **ACS URL**, the audience is the **Entity id**, and the issuer is the provider's entity id.
- `InResponseTo` names the request Kaeso sent from this browser. An answer to no request needs the switch below.
- The assertion is valid now, with one minute of clock skew, and was issued in the last five minutes.
- Each assertion signs someone in once. Kaeso remembers its id until it expires, across all of an install's gateways.

Kaeso reads the name id and attribute values as their whole text, so a comment inside a value can't cut an address short.

## Sign-in started at the provider

A provider's app launcher, such as the Okta dashboard or Google's app grid, sends an answer that no Kaeso request asked for. Kaeso refuses it unless the connection has **Allow sign-in from the provider's app launcher** on. Such an answer works in any browser it is posted from. Someone who holds one can post it into another person's browser and sign them in as the holder. Turn the switch on only when people need the launcher tile.

Kaeso sets the session one step later, on a request from its own site in the same browser. So an answer posted from another site never replaces a session the browser has for another account; the sign-in page says `signed_in_as_other` instead.

## Recent sign-ins

For an action that needs a recent sign-in, Kaeso asks the provider to sign the person in again (`ForceAuthn="true"`). The answer counts only when its `AuthnInstant` is at most 11 minutes before its `IssueInstant`, both on the provider's clock. A provider that reuses an older sign-in can't confirm, as with OpenID Connect ([recent sign-ins](sign-in.md#recent-sign-ins)).

Kaeso also sends `ForceAuthn` for the first sign-in [after signing out](sign-in.md#after-signing-out). A sign-in started at the provider then goes back there once, to sign the person in again. Google Workspace reuses its own sign-in all the same, so people there enter their address on Kaeso's sign-in page after signing out.

## Okta

1. In the Admin Console, go to **Applications** › **Applications** and choose **Create App Integration**. Choose **SAML 2.0**.
2. Enter the **ACS URL** as **Single sign-on URL**, and the **Entity id** as **Audience URI (SP Entity ID)**. Keep **Use this for Recipient URL and Destination URL**.
3. Set **Name ID format** to `EmailAddress` and **Application username** to `Email`, with **Email address** in Kaeso.
4. Add the attribute statements `email` (`user.email`) and `displayName` (`user.displayName`). For group rules, add a group attribute statement `groups` with a filter.
5. On the app's **Sign On** tab, copy the **Metadata URL** into Kaeso, and assign people on the **Assignments** tab.

## Microsoft Entra ID

1. In the Microsoft Entra admin center, go to **Enterprise applications** › **New application** › **Create your own application**. Choose **Integrate any other application you don't find in the gallery (Non-gallery)**.
2. Open **Single sign-on**, choose **SAML** and edit **Basic SAML Configuration**. Enter the **Entity id** as **Identifier (Entity ID)** and the **ACS URL** as **Reply URL (Assertion Consumer Service URL)**.
3. Under **Attributes & Claims**, the name id is the user principal name by default, which isn't always the address. Enter `http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress` as **Email attribute** in Kaeso.
4. For the name, enter `http://schemas.microsoft.com/identity/claims/displayname` as **Name attribute**. For group rules, add a group claim and enter `http://schemas.microsoft.com/ws/2008/06/identity/claims/groups` as **Groups attribute**. Entra sends group object ids, so write the rules with those.
5. Under **SAML Certificates**, copy the **App Federation Metadata Url** into Kaeso, and assign people under **Users and groups**.

## Google Workspace

1. In the Google Admin console, go to **Apps** › **Web and mobile apps** › **Add app** › **Add custom SAML app**.
2. On **Google Identity Provider details**, download the metadata. Google offers no metadata address, so paste the file's XML into Kaeso.
3. On **Service provider details**, enter the **ACS URL** and the **Entity id**. Set **Name ID format** to `EMAIL` and **Name ID** to **Basic Information** › **Primary email**.
4. Under **Attribute mapping**, map **Primary email** to `email`. For group rules, choose groups under **Group membership** and name the app attribute `groups`.
5. Under **User access**, turn the app on for the people who sign in to Kaeso.

Google sends only the groups you choose in step 4. To change its certificate, add the new one in the app's settings, then have an owner paste the metadata again.

## Next steps

- [Sign-in and single sign-on](sign-in.md): Who signs in through a provider and what their sign-in opens.
- [Organizations and projects](../console/organizations-and-projects.md): Verify your email domains and set up group rules.
- [SCIM provisioning](../api/scim.md): Let the provider add and remove the accounts it manages.

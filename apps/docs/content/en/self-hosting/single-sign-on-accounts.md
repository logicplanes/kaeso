---
title: Single sign-on accounts
nav: SSO accounts
description: Who signs in through an organization's identity provider, which accounts it manages, and how single sign-on is required.
order: 9
---

When an organization connects its identity provider, Kaeso decides at every sign-in who may use it and what it opens. This page has the rules for operators and security reviews: who signs in through single sign-on, which accounts the organization manages, how it requires single sign-on, and how instance admins sign in through it. Connecting a provider is in [Single sign-on](../console/single-sign-on.md).

## Who signs in through single sign-on

- Only addresses at the connection's verified email domains ([verify your email domains](../console/single-sign-on.md#verify-your-email-domains)). One organization on an install verifies each domain.
- Over OpenID Connect, only addresses the provider marks as verified with `email_verified`. For a provider that never sends the claim, a connection can turn off **Require verified addresses**; an address marked unverified is still refused.
- Someone new to Kaeso joins the organization with an invitation to their address, or with the connection's role for people without one. Without either, they get no access. Kaeso creates their account even where the [account creation setting](../console/instance-administration.md#change-install-settings) allows no sign-ups, because the organization's provider vouches for them.
- Kaeso links each account to its identity at the provider: the issuer and subject, or over SAML the entity id and name id. Later sign-ins follow that link, not the email address.
- An existing account signs in through single sign-on only where it is a member, and only once its owner links it. The owner links it from **Settings** › **Account** › **Security** after signing in another way ([link single sign-on](../console/account.md#link-single-sign-on)). To accept an invitation, the account signs in another way first.
- An address at another domain, such as a public mail provider's, can't sign in through the organization's provider, not even with an invitation.

What a sign-in through a provider opens depends on whether its organization manages the account ([managed accounts](#managed-accounts)).

A connection can't list a public mail provider's domain, such as `gmail.com`: every address there would sign in through one organization's provider.

## Managed accounts

An organization with single sign-on manages the accounts at its verified email domains. Kaeso works this out from the account's address on every request, so a new address, a domain that loses its verification or a removed connection changes it at once. One organization verifies each domain, so at most one organization manages an account. The organization's other members are guests: they belong to it, but their address is at another domain.

A managed account's sign-in through its organization's provider is a full sign-in, as when a work account belongs to one company. It opens every organization the person belongs to, each with its own requirements, and changes to the account. A sign-in through the provider of an organization that doesn't manage the account opens only that organization. That happens when the address is at another domain, such as after it changed, or when the domain is no longer verified.

| | Managed account, through its organization's provider | Through another organization's provider | Password or sign-in link |
| --- | --- | --- | --- |
| Organizations | Every one the person belongs to | Only the provider's organization | Every one, except one that manages the account and requires single sign-on |
| An organization's two-factor requirement | Met by the provider | Met in the provider's organization | Needs a code |
| Account changes | Allowed, with a recent sign-in | Need a password or a sign-in link | Allowed, with a recent sign-in |
| Instance administration | Only through the organization chosen for instance admins | Needs a password or a sign-in link | Allowed for instance admins |

The provider owns a managed account's address. `POST me/email` refuses it with `Your organization manages this address; change it at its identity provider.`, and a link to confirm an earlier change no longer works.

When a sign-in through the provider brings another address at one of the organization's verified domains, Kaeso changes the account's address to it. Kaeso can do this because the issuer and subject link the account, not the address. The organization's audit log records the change as `user.email_change`. Sign-in and password reset links sent to the earlier address stop working.

Kaeso never takes an address that another account holds, and the provider of an organization that doesn't manage the account never changes it.

The name follows the same rule when the provider or the directory supplies one. The directory's name, sent over SCIM, goes before the name a sign-in brings. Each push and each sign-in sets it again, over a name the person chose earlier. `PATCH me` refuses another name with `Your organization manages this name; change it at its identity provider.`, and `name_managed` in `GET me` says so beforehand.

When the provider sends no name, or the address in its place, the person chooses the name. Where several people in a list have the same name, Analytics, the API keys and the audit log show the address beside it.

**Settings** › **Account** › **Profile** shows **Managed by** and the organization's name, and an organization's **Members** page marks guests ([after signing in through single sign-on](../console/account.md#after-signing-in-through-single-sign-on)).

The organization's identity provider can also add and remove the accounts it manages through SCIM, so a leaver's membership and keys end when the provider deactivates them. SCIM never touches a guest ([SCIM provisioning](../api/scim.md)).

An organization can also set the role and project memberships of the accounts it manages from its provider's groups, at each sign-in through it ([roles and projects from your provider's groups](../console/single-sign-on.md#roles-and-projects-from-your-providers-groups)). Guests never sign in through it, so rules never change them.

### Require single sign-on

With **Require single sign-on** on, the accounts an organization manages sign in only through its provider, anywhere on the install. The sign-in page offers them the provider alone. Kaeso refuses a password, a sign-in link, a sign-up or an invitation without an account with `Your organization requires single sign-on; continue with its identity provider.`

Turning the requirement on ends their sessions from a password or a sign-in link, and the agents and portal clients approved in them, except the session that turns it on. Verifying another domain while it is on does the same.

Guests keep their own sign-in and open the organization with it, under its two-factor requirement. A sign-in link from the server still signs a managed account in ([get back in](sign-in.md#get-back-in)).

### Instance admins

No organization's identity provider administers the instance by default, so an organization's provider admin can't make themselves the instance's admin. To let one, choose the organization under **Settings** › **Instance** › **General** › **Single sign-on for instance admins** ([change install settings](../console/instance-administration.md#change-install-settings)). An instance admin's sign-in through that organization's provider then administers the instance, while the organization manages their account.

Choosing it needs an instance admin's recent sign-in with a password or a sign-in link, never one through single sign-on. The instance's audit log records the choice as `instance.admin_sso_update`. You can choose only an organization with a connection. If it later loses its connection, the setting has no effect, and **General** says so.

When no instance admin can sign in that way, an operator chooses the organization on the server instead, by its id. The same rules and the same audit entry apply, and `none` chooses none:

```bash
docker compose exec gateway kaeso-instance sso instance-admins org_…
```

## Next steps

- [Single sign-on](../console/single-sign-on.md): Connect an organization's identity provider and verify its email domains.
- [SAML single sign-on](sign-in-saml.md): Connect Okta, Entra ID or Google Workspace over SAML 2.0.
- [SCIM provisioning](../api/scim.md): Let the identity provider add and remove the accounts it manages.
- [Sign-in and single sign-on](sign-in.md): See what the sign-in page offers, and get back in when nothing works.

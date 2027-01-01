---
title: Single sign-on
description: Let members sign in through your identity provider over OpenID Connect or SAML, and require single sign-on.
order: 21
---

Let your members sign in through your organization's identity provider instead of a password, provision them from it, and require single sign-on or two-factor authentication. [SAML single sign-on](../self-hosting/sign-in-saml.md) has the steps for Okta, Entra ID and Google Workspace.

## Connect an identity provider

Single sign-on lets members sign in through your identity provider, over OpenID Connect or SAML 2.0. First create an app for Kaeso at your provider. Then, under **Settings** › your organization › **Security**, choose **Connect** beside **Identity provider** and answer five steps. The first step chooses the protocol; this list follows OpenID Connect, and [SAML single sign-on](../self-hosting/sign-in-saml.md) has SAML's steps:

1. **Where is your identity provider?** The step shows the **Redirect URL** to register in the app as its sign-in callback. Enter the app's issuer URL, such as `https://login.example.com`.
2. **Which app signs people in?** Enter its client id and client secret.
3. **Which email domains sign in with it?** The sign-in page sends people with an address at these domains to your provider. Internationalized domains work in either form, `bücher.example` or `xn--bcher-kva.example`.
4. **Can people join without an invitation?** Choose **Invite only**, or the role that people new to Kaeso join with. That role can't be Owner.
5. **How does the sign-in page offer it?** Enter the **Name on the button**, such as `Acme ID` for "Continue with Acme ID". Left empty, the button says "Continue with SSO". With **Start without a click**, the sign-in page goes on to your provider without showing its button. It does so when someone enters an address at your verified domains and the provider is their only way in. **Require verified addresses** refuses tokens that don't mark the address as verified; turn it off only for a provider that never sends `email_verified`.

Once you connect, the page shows the **Redirect URL**: register it at your provider as the sign-in callback. Over SAML it shows the **ACS URL** and the **Entity id** instead, with the provider's signing certificates. To send members to single sign-on from your intranet or a bookmark, link to your install's sign-in page, such as `https://kaeso.example.com/sign-in`. It asks for their address first ([the sign-in page](../self-hosting/sign-in.md#the-sign-in-page)).

### Your own redirect URL

Each organization's OpenID Connect connection has a redirect URL of its own, `https://kaeso.example.com/platform/v1/auth/oidc/<organization id>/callback`, and Kaeso takes an answer there only for a sign-in that organization started. Connections made before Kaeso gave each organization its own address still use the one every organization shares, `https://kaeso.example.com/platform/v1/auth/oidc/callback`, and keep working; **Security** shows **Your own redirect URL** under it. To move such a connection:

1. Add **Your own redirect URL** to the app at your provider, beside the shared one.
2. Choose **Switch** and sign in at the provider once. This signs nobody in to Kaeso.
3. Once the provider sends you back to the new address, the connection uses it, and the page says so. After a few minutes, once sign-ins started before have finished, remove the shared address from the app at your provider.

If the provider refuses the new address, nothing changes and the page shows why. Sign-ins started before the switch finish at the address they started with. Switching needs **Manage SSO** and a recent sign-in. Saving the connection with another issuer or client id, or replacing SAML with OpenID Connect, moves it to its own address as well; register that one at the provider.

### Verify your email domains

Single sign-on signs in and admits only addresses at verified domains, so no organization can claim a domain it doesn't hold. For each domain, **Security** shows whether it is **Verified** or **Unverified**, and the TXT record an unverified one needs. Add it at your DNS provider, then choose **Verify** next to the domain:

```text
_kaeso-verify.acme.example  TXT  "kaeso-verify=Qm9ZtX3c8L1aV7pK2rN5wE0yH4uJ6sD9fG1bC3xT8eA"
```

DNS changes can take a while to show; choose **Verify** again later. Public mail domains, such as `gmail.com`, can't be added, and neither can a domain another organization verified. For a domain that public DNS doesn't answer for, an operator verifies it on the server with `kaeso-instance sso verify-domain acme.example`.

**Edit single sign-on** changes the connection. An empty client secret keeps the stored one while the issuer and client id stay the same. A new issuer or client id ends the sessions the previous provider signed in, and the agents and portal clients approved in them. While **Require single sign-on** is on, Kaeso refuses a new protocol or issuer, as the accounts it manages couldn't sign in any more; stop requiring it first. **Disconnect** removes it and ends the sessions it signed in, with their agents and portal clients, and members sign in with a password or a sign-in link again. It is blocked while **Require single sign-on** is on.

Single sign-on signs in an existing Kaeso account only once its owner links it to your provider, under **Settings** › **Account** › **Security** ([link single sign-on](account.md#link-single-sign-on)). The account must also belong to the organization: invite the person, and they accept by signing in another way. Changing single sign-on needs a console session with a recent sign-in; platform keys can't. [Sign-in and single sign-on](../self-hosting/sign-in.md) has every rule, and how to run an install on single sign-on alone.

Members confirm a recent sign-in with a password or a sign-in link. Single sign-on confirms only for accounts with no other way, such as the ones the organization manages while **Require single sign-on** is on. That works only if your provider signs people in afresh when asked and sends `auth_time` in its ID tokens.

When a confirmation comes back without a fresh sign-in, **Security** shows **Recent sign-in**, and the provider isn't offered for confirming again. With **Require single sign-on** on, the accounts it manages then can't confirm at all ([recent sign-ins](../self-hosting/sign-in.md#recent-sign-ins)).

Once connected, the organization manages the accounts at its verified domains: a sign-in through its provider opens everything those accounts can open, except instance administration ([managed accounts](../self-hosting/single-sign-on-accounts.md#managed-accounts)).

### Provision members from your identity provider

Under **Security** › **Provisioning**, **Create token** lets your identity provider add and remove members through SCIM: Okta, Microsoft Entra ID and other providers that speak SCIM 2.0. A member the provider deactivates leaves the organization and its projects, and their keys in it are archived, as with **Remove from organization**. The section shows the base URL, when the provider last called, how many members it keeps active and the last error ([SCIM provisioning](../api/scim.md)).

### Roles and projects from your provider's groups

Under **Security** › **Single sign-on** › **Groups**, rules give the people who sign in through your provider an organization role and project memberships from their groups. This needs the **Manage SSO** right and a console session with a recent sign-in.

- **Groups claim** names the ID token claim that lists the person's groups, `groups` by default. **Extra scopes** are scopes Kaeso asks for besides `openid email profile`, such as `groups` for providers that send the claim only on request.
- Each rule names a group's value, compared exactly, with an optional organization role and projects with a role each. Up to 200 rules. The first matching rule sets the organization role; without a match the role people join with applies. Every matching rule adds its projects. A project whose custom role was deleted since gives nothing until you change the rule.
- A rule can't make anyone an owner, and an owner is never changed by one. A rule gives only roles whose rights you hold. Connecting another provider, another claim and a new SCIM token need every right that your rules and the provider's groups give, since they decide who is in those groups.
- **Add only** never takes anything away. **Keep in sync** also takes away what a rule gave once no rule gives it: the role goes back to the one people join with, and a project membership ends, with the person's keys in that project archived. What an admin gave by hand always stays.

The claim's values are also the organization's [groups](groups.md): each sign-in sets the person's groups to what the claim lists. The rules apply at each sign-in through your provider, so a change in a group applies at the person's next sign-in. A token without the claim changes nothing, and **Security** shows when that last happened, so a claim broken at the provider can't take access away. **Groups in your last sign-in** lists the values your own token carried, to copy the exact strings into rules.

Okta sends groups once the app has a groups claim with a filter, such as **Matches regex** `.*`. Microsoft Entra ID sends group object ids, not names. For a person in more than 200 groups, it sends a reference instead of the list. Kaeso then reads the person's groups from Microsoft Graph with the sign-in's access token. That needs the delegated `User.Read` permission and no scope of another API under **Extra scopes**; if Graph refuses, the sign-in changes nothing. To map app roles instead of groups, set **Groups claim** to `roles`, and rules match your app roles' values.

Graph lists every group and directory role the person is in, nested ones included. With **Security groups**, the token leaves out distribution lists and Microsoft 365 groups, but with `User.Read` Kaeso can't tell them apart in Graph. A rule on one of them would apply only to people in more than 200 groups, so name security groups and directory roles in rules.

## Require single sign-on or two-factor authentication

Under **Security**, you can tighten how members get into the organization:

- **Require single sign-on.** Accounts at its verified domains sign in only through SSO; guests keep their own sign-in. The accounts it manages can't sign in with a password or a sign-in link anywhere on the install, and their other sessions end, with the agents and portal clients approved in them. It needs a connected provider.
- **Require two-factor authentication.** Members need a sign-in with a code from their authenticator, with a password or a sign-in link. A sign-in through single sign-on is enough too, from the organization's own provider or the one that manages the member's account.
- **Maximum key lifetime.** The longest a new key may live, in days, or **Unlimited key lifetime**. Existing keys keep their expiry, and a project can set a shorter limit.

Turning on **Require two-factor authentication** asks first and names the active members without an authenticator app whom it would lock out, leaving out accounts the organization manages while it requires single sign-on.

Turning on a requirement you don't meet yourself closes the organization to you too, until you sign in through the provider or set up two-factor authentication. The console asks before it saves. Requiring single sign-on keeps your own session, so a [sign-in link from the server](../self-hosting/sign-in.md#get-back-in) is never your only way back. To disconnect the identity provider, turn off **Require single sign-on** first.

Kaeso emails the members a new requirement affects, unless they turned off **A sign-in rule affects you**: for two-factor authentication, the active members without an authenticator app, apart from the accounts the organization manages while it requires single sign-on; for single sign-on, the accounts it manages, and those not linked to its provider yet are told to ask an admin for help.

## Next steps

- [Members and roles](members-and-roles.md): Invite people and give them roles in the organization and its projects.
- [SAML single sign-on](../self-hosting/sign-in-saml.md): Connect Okta, Entra ID or Google Workspace over SAML 2.0.
- [Sign-in and single sign-on](../self-hosting/sign-in.md): See what the sign-in page offers, and get back in when nothing works.

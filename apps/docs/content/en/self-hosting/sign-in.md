---
title: Sign-in and single sign-on
nav: Sign-in and SSO
description: Choose how people sign in, run an install without passwords, and get back in when nothing else works.
order: 8
---

People sign in to the console with a password, with a sign-in link sent by email, or through their organization's identity provider over OpenID Connect or SAML 2.0 ([SAML single sign-on](sign-in-saml.md)). Two [sign-in settings](configuration.md#sign-in) turn passwords and sign-in links on or off for the whole install. Single sign-on is per organization, not for the install: any organization's admin can connect its identity provider on the organization's **Security** page ([organizations and projects](../console/organizations-and-projects.md)).

## The sign-in page

The sign-in page always asks for the email address first. It then offers what works for that address: a password, a sign-in link, and single sign-on. Single sign-on works for an address at a verified email domain of an organization with an identity provider ([verify your email domains](../console/single-sign-on.md#verify-your-email-domains)). The page never offers single sign-on to an address at any other domain, or at a domain its organization hasn't verified yet.

The button says **Continue with** and the name the admin gave the provider, or **Continue with SSO** without one. If single sign-on is the address's only way in and the connection has **Start without a click** on, the page skips the button. It goes on to the provider right after the address. After someone signs out, or when the provider refused a sign-in, the page asks for the address again and shows the reason.

The page offers single sign-on only after the address, and no link starts it for an organization. So a link on another site can't send a browser through an identity provider into someone else's account. For a bookmark or an intranet page, link to the sign-in page, such as `https://kaeso.example.com/sign-in`. With **Start without a click** on, members go on to the provider as soon as they enter their address.

Single sign-on never replaces another account's session either. When the provider answers with another account while the browser is signed in, the browser stays signed in and the page says `signed_in_as_other`. To switch accounts, [sign out](#after-signing-out) first.

Kaeso takes an OpenID Connect answer only from the provider of the organization whose sign-in it finishes. An organization's own redirect URL takes only the sign-ins that organization started ([your own redirect URL](../console/single-sign-on.md#your-own-redirect-url)). When the answer names its issuer (`iss`, [RFC 9207](https://www.rfc-editor.org/rfc/rfc9207)), that must be the provider's issuer exactly. A provider whose discovery document says it sends `iss` must send it every time. Otherwise the sign-in page shows `answer_unverified`, and Kaeso never sends the answer's code to a provider. Keycloak says it sends `iss`, so leave **Exclude Issuer From Authentication Response** off for Kaeso's client there.

After signing in, people return to the console page they first opened, through the identity provider too.

## After signing out

Signing out ends Kaeso's session, not the one the identity provider keeps in that browser. So the next single sign-on there asks the provider to sign the person in again, whoever it is. Over OpenID Connect, Kaeso sends `prompt=login` and `max_age=0`, over SAML `ForceAuthn`. The same happens after a session ended in another way, such as from another browser or with its account.

Some providers, Google among them, don't sign a person in again when asked, and some leave out when the person signed in (`auth_time`). Kaeso then goes by the address entered and signs in only that person. Somebody who enters the address of the person before still gets in there, so on a shared computer sign out at the provider as well.

Keycloak takes no second person while the first is signed in there and says so on its own page; sign the first out there.

Kaeso compares the address entered with the account the provider answers for, without a sign-out too. When they differ, nobody is signed in, and Kaeso asks the provider once more to sign the person in again. Whoever signs in there is signed in to their own account, so an alias of an address works too. When the provider answers for the other address again without a new sign-in, the page shows `other_address`; sign out there, or enter that address. An answer matches by its email address, `preferred_username`, `upn` or SAML name ID, or by the address of the account it is linked to.

A sign-in started at the provider names no address. After a sign-out it counts only with a new sign-in there; otherwise the page shows `not_asked_again`. Enter your address on Kaeso's sign-in page, or sign out at the provider first.

## Recent sign-ins

When an action needs a recent sign-in, the console asks the provider to sign the person in again (`prompt=login`, `max_age=0`), as OpenID Connect specifies. Over SAML it sends `ForceAuthn` ([recent sign-ins over SAML](sign-in-saml.md#recent-sign-ins)). Only an answer that says the person signed in during the confirmation counts, so a confirmation always means a fresh sign-in.

A provider can also sign someone in with a session of its own from earlier, without asking. So a session from single sign-on dates from the provider's `auth_time`, not from when it came back to Kaeso. It counts as a recent sign-in only while that time is within 15 minutes.

Kaeso measures it against the token's issue time `iat`, on the provider's clock, so the two servers' clocks needn't agree. Without `auth_time`, the session counts as older than 15 minutes from the start.

Some providers can't confirm a recent sign-in: they leave `auth_time` out, or ignore `max_age=0` and answer with an earlier sign-in of their own. OpenID Connect requires a fresh sign-in and `auth_time` once `max_age` is sent, but Kaeso can't tell a provider that ignores this apart until a confirmation fails. So the console offers single sign-on to confirm only when the account has no other way: no password, no sign-in link and no link to set a password.

Kaeso refuses a confirmation without a fresh sign-in with `cannot_confirm`, and notes on the connection that the provider can't confirm. The console then stops offering it, and the organization's **Security** page shows **Recent sign-in**. For an account whose organization requires single sign-on ([managed accounts](single-sign-on-accounts.md#managed-accounts)), nothing else confirms, so it can't take actions that need a recent sign-in. Kaeso forgets the note when the issuer or client id changes; other sign-ins note nothing, since without `max_age` a provider may reuse its sign-in.

## The Kaeso apps

Kaeso's apps sign in through the person's browser, not inside a window of their own. There, single sign-on, the identity provider's passkeys, saved passwords and password managers work as they do on the web.

The app opens the install's `/sign-in/app` page with a PKCE challenge ([RFC 7636](https://www.rfc-editor.org/rfc/rfc7636), `S256`). A signed-out browser signs in first, the usual way. The page then asks whether to open the app as that account.

```mermaid
sequenceDiagram
  accTitle: Signing in a Kaeso app
  accDescr: The app opens the install's sign-in page in the browser with a PKCE challenge. Once the person confirms, the console asks the gateway for a one-time code and hands it to the app, which trades it with its verifier for a session of its own.
  participant App as Kaeso app
  participant Browser
  participant Gateway
  App->>Browser: Open /sign-in/app with a challenge
  Browser->>Gateway: Sign in as usual
  Browser->>Gateway: POST /platform/v1/auth/app-handoff
  Gateway-->>Browser: One-time code
  Browser->>App: kaeso://sign-in with the code
  App->>Gateway: POST /platform/v1/auth/app-handoff/exchange<br>code and verifier
  Gateway-->>App: A session of the app's own
```

The code works once, within 60 seconds, and only with the verifier the app kept, so another app that catches the `kaeso://` link can't use it. A wrong verifier uses the code up. Kaeso stores only a hash of the code. Only a console session that opens the person's account can ask for one, and an account gets 10 codes in 15 minutes.

The app's session carries the browser's sign-in: how the person signed in, whether two-factor authentication confirmed it, the organization whose identity provider signed them in, and when. So an organization that requires single sign-on stays open to the app. The app's session ends no later than the browser's, and **Sessions** lists it beside the browser's ([sign out other browsers](../console/account.md#sign-out-other-browsers)). Signing out of the browser afterwards leaves the app signed in.

Confirming a [recent sign-in](#recent-sign-ins) in the app goes through the browser too; inside the app's own window, a password is the only other way. When the browser's sign-in is older than 15 minutes, the browser asks for a fresh one first. The app then swaps its session for one that carries the fresh sign-in, and the action continues on the same page. A code confirmed in a browser signed in to another account is used up, and the app stays signed in as before.

Nothing needs turning on: the app asks `GET /platform/v1/auth/methods` and signs in through the browser when it answers `app_handoff: true`. A read-only demo answers `false`, and an older gateway leaves the field out. There, the app signs in inside its own window.

## Who signs in through single sign-on

Only addresses at an organization's verified email domains sign in through its identity provider, and the organization manages those accounts. Their sign-in through its provider opens every organization they belong to, the provider owns their address, and the organization can require single sign-on. [Single sign-on accounts](single-sign-on-accounts.md) has the rules, what each way of signing in opens, and how instance admins sign in through single sign-on.

## Run without passwords or sign-in links

To sign in only through organizations' identity providers, turn passwords and sign-in links off before the first start:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_AUTH_PASSWORD: "false"
      KAESO_AUTH_MAGIC_LINK: "false"
```

1. Give the first admin an address at a domain the identity provider will cover, so they can sign in through it later.
2. Open the setup link. The setup page asks for no password, and then opens the organization's **Security** page.
3. Connect the identity provider in the same session.
4. Under **Settings** › **Account** › **Security**, choose **Link** next to the organization, and sign in at the provider. That links your account and checks the connection works.

The sign-in page still asks for the email address first and offers the provider of its organization. An address at no organization's verified domain has no way in, and the page says so.

A sign-in through single sign-on administers the instance only once an instance admin chooses the organization for it ([instance admins](single-sign-on-accounts.md#instance-admins)). Until then, sign in for instance administration with a [one-time sign-in link](#get-back-in) from the server.

> [!IMPORTANT]
> Leave **Require single sign-on** off until the connection works. On an install without passwords it adds nothing. It also closes the organization to every session of the accounts it manages that didn't come from its provider, including one from an operator's sign-in link.

## Get back in

When no way in works, print a one-time sign-in link for an existing account on the server. This helps when the identity provider is down or misconfigured, or the setup session ended before single sign-on worked. To find the address of an instance admin, list them first; `kaeso-instance user list` without `--instance-admins` lists every account, and `--search` narrows it by address or name. Each line gives the address, name, state, whether the account is an instance admin and uses two-factor authentication, and when it was created:

```bash
docker compose exec gateway kaeso-instance user list --instance-admins
docker compose exec gateway kaeso-instance user sign-in-link owner@example.com
```

The link works once, within 15 minutes, even while sign-in links by email are off, so you never need to turn passwords back on. Anyone who has the link can sign in as that person. Kaeso only prints it in your terminal and never logs or sends it. The audit log records it as `user.sign_in_link`.

The link signs in, but changing the password still asks for the current one. For someone who forgot theirs, print a link to set a new one with `kaeso-instance user password-link` ([print a link instead of an email](email.md#print-a-link-instead-of-an-email)).

A deactivated account gets no link until you reactivate it. With two-factor authentication on, the link also asks for a code. When the person has lost their authenticator, remove it first with `kaeso-instance user reset-2fa`.

The link signs in a managed account even while its organization requires single sign-on. That session opens the person's account, their other organizations and, for an instance admin, instance administration; the organization that requires single sign-on stays closed to it.

## Next steps

- [Single sign-on accounts](single-sign-on-accounts.md): See who signs in through an organization's provider, and which accounts it manages.
- [Instance administration](../console/instance-administration.md): Manage users, organizations and the instance's settings.
- [Troubleshooting](troubleshooting.md): Fix common problems with an install.

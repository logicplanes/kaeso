---
title: Account and language
description: Keep your account secure, sign out other browsers, and choose your theme and language.
order: 24
---

Your account comes first in **Settings**, under **Account**: open **Settings** in the sidebar, or on a phone in the menu. It has these pages:

| Page | What it holds |
| --- | --- |
| Profile | Picture, name, email address and account id, the organization that manages the account, and deleting the account |
| Security | Password, two-factor authentication, recovery codes and links to single sign-on |
| Sessions | The browsers and apps you are signed in with |
| Agents | The agents you connected through the [MCP server](../api/mcp.md), with their rights and activity |
| API keys | Your own keys in every project ([API keys](api-keys.md)) |
| Memberships | Your organizations and their projects, with your roles, and leaving an organization |
| Connections | Your own accounts at MCP servers that each person signs in to, and when each was last used ([MCP portal](../concepts/mcp-portal.md#connections)) |
| Notifications | Which emails you receive, and when |
| Appearance | Theme and language, and the sidebar of the Kaeso app for Mac |
| Desktop | Only in the Kaeso apps: the app's version, checking for updates and how updates install |

## Change your email address

Under **Profile**, choose **Change** beside **Email** and enter the new address, and with two-factor authentication on, a code from your authenticator app or a recovery code. Kaeso sends a confirmation link to the new address, and a link to cancel the change to the old one. The change takes effect when you open the confirmation link. Signing out the browser that asked for the change, signing out everywhere or resetting your password cancels it too.

Confirming the change signs out every other session of your account. The browser that opens the link stays signed in; when you open it where you aren't signed in, the browser that asked for the change stays.

When an organization manages your account, its identity provider owns your address, and **Profile** shows no **Change** beside it. When the provider changes your address within the organization's verified domains, your next sign-in through it changes it in Kaeso too ([managed accounts](../self-hosting/single-sign-on-accounts.md#managed-accounts)). Your name follows it in the same way when the provider supplies one.

## Change your password

Under **Security**, **Change** beside **Password** sets a new password and signs out your other sessions. If you sign in only with links or single sign-on, you have no password, and **Set** adds one.

Your agents keep working after either. Tick **Also disconnect my agents** when someone else may have connected one to your account, such as when you change the password because it leaked; Kaeso then revokes every agent you authorized, and you connect yours again.

## Turn on two-factor authentication

Two-factor authentication asks for a code from an authenticator app at every password sign-in and every sign-in link. Single sign-on doesn't ask for one; your identity provider checks you instead. An organization that requires two-factor authentication accepts a sign-in with a code. It also accepts a sign-in through its own identity provider, or through the provider of the organization that manages your account.

A sign-in link first shows the account it signs in to. Choose **Sign in** only if you asked for the link yourself. If this browser is signed in to another account, signing in replaces that session here.

1. Under **Security**, choose **Set up** beside **Two-factor authentication**.
2. Scan the QR code with your authenticator app, or enter the setup key.
3. Enter the 6-digit code the app shows, and choose **Turn on**.
4. Store the 10 recovery codes the console shows once: copy them or choose **Download .txt**. Each code signs you in once instead of an app code.

Setting it up needs a sign-in from the last 15 minutes. **Regenerate** replaces the recovery codes, and **Turn off** removes two-factor authentication; both ask for a current code or a recovery code first. If you lose both your authenticator and your recovery codes, an instance admin can reset two-factor authentication for you.

A sign-in takes up to three codes; after three wrong ones, start again with your password or a sign-in link. Codes from the app stop working after 10 wrong codes in a row, at sign-in or when you confirm a change in your account. Kaeso then emails you, and again after every 10 more. A recovery code still signs you in and unlocks the app's codes, and so does resetting your password by email.

## Link single sign-on

An organization's identity provider signs you in only once your account is linked to it. An account that the organization's single sign-on created is linked from the start. **Single sign-on**, under **Security**, lists your organizations with an identity provider.

1. Sign in with your password or a sign-in link.
2. Choose **Link** next to the organization.
3. Sign in at the identity provider, which asks you again even if you're signed in there. Some providers, Google among them, don't; to link an address other than your account's, sign out there first. You come back to **Security**, signed in as before.

**Unlink** stops the provider from signing you in and ends the sessions it signed you in to, with the agents and portal clients you approved in them; like other security changes, it needs a recent sign-in. The organization's audit log records both, as `user.sso_link` and `user.sso_unlink`.

## Sign out other browsers

**Sessions** lists every browser and every Kaeso app where you are signed in, and how you signed in. **End session** signs one out, and **Sign out all** beside **Other sessions** signs out all but this one. The instance's audit log records both as `user.sessions_revoke`, with how many sessions ended.

A session ends after 7 days without use, and after 30 days at most.

## Manage your agents

At the top, **Agents** shows the MCP server's address with a button for each of Claude, Grok Build (formerly Cursor) and GitHub Copilot; each opens how to add the server to that client. For Claude, **Add to Claude** adds it as a custom connector to claude.ai, the desktop and mobile apps and Cowork, and a command adds it to Claude Code. Below, it lists every agent you authorized: its name and model family, a summary of its rights, the organizations it can reach, and when it was created and last used. Choose an agent to open its page, where you can:

- rename it;
- change its rights in the same editor as the consent page, then choose **Save rights**;
- **Revoke** it, which signs it out at once;
- read its **Activity**: every tool call of the last 90 days, with the tool, the organization and project it acted in, its target, the result, the time and the IP address.

An agent keeps working until you revoke it, until it goes 90 days unused, or until all your sessions end, such as when you reset your password. It also ends when the sign-in you approved it from stops counting: a single sign-on whose provider the organization replaces or disconnects, or that you unlink, and a password or sign-in link once the organization that manages your account requires single sign-on. Changing your password ends it only when you choose **Also disconnect my agents**. When it needs a right it lacks, it gives you a link to its page here, with that right ready to approve ([missing rights](../api/mcp.md#missing-rights)).

## Confirm a sensitive action

Some actions need a sign-in from the last 15 minutes. If yours is older, the console asks you to sign in again before it carries them out. A sign-in through single sign-on dates from when your identity provider last checked you, which can be long before it sent you back to Kaeso.

- In your account: changing your email address, setting a password when you have none, and deleting the account. Setting up or turning off two-factor authentication, regenerating recovery codes, and **Link** and **Unlink** under **Single sign-on** need one too.
- In an organization: the actions whose right needs a recent sign-in in [rights](../concepts/rights.md), such as adding provider keys, creating platform keys or deleting logs.
- For your agents: giving one a right marked ⚠, which is sensitive ([agents](../concepts/rights.md#sensitive-rights)).
- As an instance admin: making someone an instance admin or removing it, deleting a user, resetting a user's two-factor authentication and appointing an organization's owner. Scheduling an organization for deletion, **Delete now**, **Update now**, choosing **Automatically** for updates or changing the releases, update window or time zone while **Automatically** is on, and changing account creation, organization creation or the allowed domains need one too. **Single sign-on for instance admins** needs one with a password or a sign-in link.

The console asks for your password, or sends a sign-in link or a link to set a password. Only when your account has none of these, such as when the organization that manages it requires single sign-on, does it confirm through your identity provider.

Through single sign-on, the console opens your identity provider in a small window and asks you to sign in there again. The page and what you entered stay as they are, and the action continues once you have. Only your own linked identity confirms, from a fresh sign-in, and a refusal says why.

When the browser blocks the window, the console goes to the provider in this tab and brings you back to the page. A confirmation through an organization's provider makes the session one from that organization's single sign-on.

A provider that once answered without a fresh sign-in isn't offered again ([recent sign-ins](../self-hosting/sign-in.md#recent-sign-ins)).

## After signing in through single sign-on

When your address is at a verified email domain of an organization with single sign-on, that organization manages your account, and **Profile** shows **Managed by** with its name. A sign-in through its identity provider is a full sign-in: it opens every organization you belong to, each with its own requirements. It also lets you make changes to your account, which still need a recent sign-in. Instance administration needs another sign-in, unless an instance admin chose the organization for it.

A sign-in through the provider of an organization that doesn't manage your account opens only that organization, and lets you read your account. That happens when your address is at another domain. **API keys** and **Connections** then list only your keys and connections in that organization. Everything else needs another sign-in, and the console asks for your password or sends a sign-in link:

- changing your email address or password, or two-factor authentication;
- creating an organization, leaving another one, or deleting the account;
- opening another organization, or instance administration.

When the organization that manages your account requires single sign-on, you sign in only through its provider, and it confirms recent sign-ins too ([managed accounts](../self-hosting/single-sign-on-accounts.md#managed-accounts)).

Without a password, choose **Email me a link** under **Settings** › **Account** › **Security**, or **Forgot your password?** on the sign-in page, and set one from the email. The console offers the same link when an action needs another sign-in and nothing else works.

## Choose your emails

Kaeso emails you about what your rights make you responsible for, in the instance, your organizations, your projects and their portals. **Notifications** lists only the emails you can receive, in the areas **Security**, **Personal**, **Project**, **Tools**, **Organization** and **Instance**. For each one, choose when it goes out:

| Choice | What happens |
| --- | --- |
| Now | Kaeso sends it at once |
| Daily | It goes into one digest at 8:31 in the morning, in the install's time zone, sent only when something happened |
| Off | Kaeso doesn't send it |

The weekly summary and the monthly cost report go out on their own schedule, so they are only on or off. Security emails, such as one about a changed password or a new app that can act as you, have no choice: Kaeso always sends them at once. Kaeso never emails you about something you did yourself, sends at most one email about the same thing a day, and moves emails past 20 in an hour into the digest.

| Area | Email | Who can get it | Default |
| --- | --- | --- | --- |
| Security | Account security, A new app can act as you | You | Always |
| Personal | Export finished | Whoever started the export (`logs.export`, `audit_log.export`) | Now |
| Personal | Weekly summary | `usage.view`; a project's cost only with `costs.view` or `costs.org.view` | Off |
| Project | Your access changed | You | Now |
| Project | Budget alerts, Limit reached | `limits.manage`, or the owner of a key with a limit | Now, Daily |
| Project | Agent sessions | `limits.manage` | Now |
| Project | Usage spikes | `limits.manage` in the project, `org.limits.manage` for the organization's, or the owner of a key that spiked | Now |
| Project | Your key expires, Your key changed | The key's owner | Now |
| Project | Model deprecated | `models.view` in a project that uses the model | Daily |
| Project | Model shuts down soon | `models.view` in a project that still calls the model | Now |
| Project | Model line moves | `models.manage` in a project with the line | Now |
| Project | Content logging changed | Every member of the project | Daily |
| Tools | MCP servers need attention | `mcp_servers.manage` | Now |
| Tools | Your connection expired | You, for a server you connected your own account to | Now |
| Tools | New client on a portal | `tools.manage` | Daily |
| Organization | Security settings changed, and new shared links | `security.sso.manage` or `platform_keys.view`; `usage.share.manage` for shared links | Now |
| Organization | Ownership and deletion | Owners | Always |
| Organization | Member changes | `members.invite` | Daily |
| Organization | Your invitation was accepted | Whoever sent it | Now |
| Organization | Webhooks need attention | `webhooks.manage` | Now |
| Organization | A sign-in rule affects you | You, when an organization starts requiring two-factor authentication or single sign-on of you | Now |
| Organization | Provider keys need attention | `provider_credentials.replace` | Now |
| Organization | A platform key expires | `platform_keys.create`, and the key's creator while a member | Now |
| Organization | Model changes | `models.manage` in a project that uses the model | Daily |
| Organization | Monthly cost report | `costs.org.view` | On |
| Instance | Updates, Instance settings changed | Instance admins | Now |
| Instance | New organizations and people | Instance admins | Daily |

An organization's [webhooks](webhooks.md) get its notices too, whatever anyone chooses here.

When the install sends no email, the page says so and offers no choices. To check that mail goes out, an instance admin sends a test email under **Settings** › **Instance** › **System** ([send a test email](../self-hosting/email.md#send-a-test-email)).

To stop every email about one organization except security emails, turn off **Email me about this organization** for it under **Memberships**. The switch stays as it is while the organization is scheduled for deletion, and needs a sign-in that meets the organization's requirements.

Every email except security emails ends with a link that turns off that one kind, without signing in. Mail apps that show their own unsubscribe button use the same link. Turn the email back on under **Notifications**.

## Choose a theme and language

Under **Appearance**:

- **Theme** is **System**, **Light** or **Dark**. This browser keeps it.
- **Language** is automatic, English, Deutsch or 简体中文. Automatic follows your browser's language, or English when the console doesn't have it. Kaeso saves the choice to your account, so it follows you to other browsers, and emails from Kaeso use it too.

Product names and model ids stay as they are in every language.

In the Kaeso app for Mac, **Appearance** also chooses how the app's sidebar looks ([choose how the sidebar looks](desktop-app.md#choose-how-the-sidebar-looks)). In the Kaeso apps for Mac, Windows and Linux, **Desktop** shows the app's version, checks for updates and chooses whether the app installs them by itself or asks first ([app for Mac](desktop-app.md#choose-how-the-app-updates), [app for Windows and Linux](desktop-app-windows-linux.md#how-the-app-updates)).

## Send feedback

**Send feedback**, in the same menu, tells Kaeso's maintainers about a problem or an idea. Choose **Problem**, **Idea** or **Something else**, write up to 2,000 characters, and decide whether they may answer you by email and whether to attach technical details: the version, how Kaeso runs, your browser and system, and the page without ids. **What's sent** shows the exact text before you send it. It goes through your install to `update.kaeso.app` and takes about a second; the dialog then shows its reference. Instance admins can turn it off ([feedback from the console](../self-hosting/feedback.md)).

## Leave an organization or delete your account

**Leave organization**, under **Memberships**, takes you out of the organization and its projects and archives your keys there. Its only owner can't leave until someone else is an owner too.

**Delete account**, under **Profile**, takes you out of every organization and archives all your keys. History shows you as a deleted user. Type your email address to confirm.

Neither works while you are an organization's last owner. Make someone else an owner first.

## Next steps

- [Organizations and projects](organizations-and-projects.md): Require two-factor authentication or single sign-on for an organization.
- [API keys](api-keys.md): Create keys for your apps and scripts.
- [MCP server](../api/mcp.md): Connect a coding agent and choose what it may do.
- [Sign-in and single sign-on](../self-hosting/sign-in.md): See how the sign-in page works, and how to get back in.

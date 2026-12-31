---
title: Instance administration
description: Manage the users, organizations, settings and updates of the whole install.
order: 25
---

Instance admins run the install. The first user, created with the setup link, is one, and can make others instance admins. Being an instance admin gives no rights inside organizations: you see their metadata, never their keys, logs or content.

The pages are in **Settings**, under **Instance**: open **Settings** in the sidebar, or in the menu on a phone.

## Manage users

**Users** lists every account on the install: active, deactivated or deleted. **Invite user** invites someone to the install without an organization. They join one when an organization invites them. **Last sign-in** shows when each user last signed in, by any method; turning on two-factor authentication doesn't count as one. It shows **Never** for someone who hasn't signed in since the install began recording it.

**Two-factor** shows who uses an authenticator app. Instance admins carry an **Instance admin** badge, and **Managed by** names the organization that manages an account ([managed accounts](../self-hosting/single-sign-on-accounts.md#managed-accounts)). Choose a user to open their sheet, which lists the organizations they belong to, with their role in each, and has these actions:

| Action | What it does |
| --- | --- |
| Instance admin | Makes the user an instance admin, or no longer one |
| Deactivate, Reactivate | Blocks sign-in, ends their sessions and disables their keys, or allows them again |
| End sessions | Signs the user out everywhere and revokes their agents |
| Reset two-factor | Removes their authenticator app and recovery codes, for someone who lost both; also ends their sessions and agents |
| Delete user | Removes their name and email address and archives their keys. History shows a deleted user |

Kaeso emails the user when you end their sessions or reset their two-factor authentication.

**Invitations**, next to **Users**, lists the invitations to the install that are still pending, with who sent each and when it expires, and **All** adds the accepted, revoked and expired ones. **Resend** sends an invitation again with a new link that works for 21 days, even after it expired, and the old link stops working. **Revoke** takes one back. Both need **Manage users** and show in the audit log.

## Manage organizations

**Organizations** lists every organization with its members, projects and state. **Create organization** creates one with the owner you choose, or with you as its owner when you choose none. **Sign-in** says whether each requires single sign-on, two-factor authentication or both, and **Single sign-on** filters the list to the organizations with or without an SSO connection.

An organization's page shows its metadata, owners, members and projects. It also shows its requests, tokens, cost and stored logs for the last 30 days. On it, you can rename, delete and restore the organization.

To get into an organization, choose **Add owner** and pick any active user, or **Add me** for yourself. The organization's audit log records it. For an organization scheduled for deletion, **Delete now** deletes it at once instead of after its grace period.

## Change install settings

Under **General**:

| Setting | Choices |
| --- | --- |
| Account creation | **Invitation only**, **Allowed email domains** or **Anyone**. Invited people can always create their account |
| Organization creation | **Instance admins only**, **Users on allowed domains** or **Any signed-in user** |
| Allowed domains | The domains for the two settings above. `*.example.com` covers subdomains |
| Single sign-on for instance admins | **None**, or an organization with single sign-on whose provider may sign its managed instance admins in to administer the instance ([instance admins](../self-hosting/single-sign-on-accounts.md#instance-admins)) |
| Time zone | The install's time zone. Every time in the console shows in it, for everyone, Overview and Analytics count by its days, the request log and audit log filter by its days, and the update window follows it. **Use this zone** switches to your browser's |
| Fetch exchange rates | Whether the install fetches the ECB's reference rates each working day, the day of the latest and why the last fetch failed. Off keeps the rates it has ([currencies](../concepts/currencies.md)) |
| Shared links | **Allow shared links** lets organizations [share usage](share-usage.md); off, every link stops working. **Made with Kaeso** shows a small mark at the foot of shared pages |
| Deleting organizations | Whether organizations can be deleted at all, and the grace period, 1 to 90 days |

Under **Logging**, **Request log retention** sets the defaults for new organizations, and the longest an organization may choose. Lowering the longest brings every organization above it down to it, and their older entries are deleted at once, as when an organization shortens its retention.

Changing account creation, organization creation or the allowed domains needs a recent sign-in. Changing single sign-on for instance admins needs one with a password or a sign-in link; without one, an operator changes it on the server with `kaeso-instance sso instance-admins` ([run Kaeso's commands](../self-hosting/installation.md#run-kaesos-commands)). The setup page starts the time zone at the first user's, and usage charts keep counting by UTC day.

Passwords, sign-in links and email are set in the gateway's [configuration](../self-hosting/configuration.md). **General** shows whether passwords and sign-in links are on and **System** shows email, both read-only. Single sign-on is set up per organization, on its **Security** page. **Send test email** on **System** checks that the gateway can send mail.

## Let agents in

Agents, such as Claude Code or Codex, act for their user through the [MCP server](../api/mcp.md). Under **General**, **Agents** holds the instance's agent policy:

| Setting | What it does |
| --- | --- |
| Allow agents | On by default. Turned off, no agent can sign in, and every agent gets 403 at its next request |
| Most on the instance | **None**, **Read**, **Configure** or **Admin**, for the instance rights an instance admin can give their agents. **Configure** is the default |

Only an instance admin's console session changes the policy; no agent can. An agent never makes someone an instance admin, changes single sign-on for instance admins, or deletes a user or an organization at once. [Instance rights](../concepts/rights.md#instance-rights) lists what each right allows.

## Check the system

**System** shows the gateway's version and state, and whether PostgreSQL, ClickHouse and Valkey are up. ClickHouse shows as off when the install keeps no request logs. It also shows the request log buffer, the storage and how the gateway sends email. The page refreshes every 10 seconds.

When something is wrong with the gateway's server or stores, or a setting is likely a mistake, the page starts with **What to check** and says what to do. With several gateways, it names what the one that answers has found. The gateway logs the same as a warning, `a setting to check`: at its start, for the clock as soon as it finds it wrong, for a proxy with the first request that comes through it, and for the connections again a few minutes later, once it has counted every gateway.

| Setting | When Kaeso names it |
| --- | --- |
| Server clock | The server's clock is more than a minute off, compared with the servers Kaeso asks for model data and releases. Codes from authenticator apps and single sign-on can then fail, and times in logs and usage are wrong. Turn on the server's time synchronization (NTP) |
| PostgreSQL | PostgreSQL's disk was full within the last 10 minutes, so new entries can't be saved. Make room or enlarge the disk |
| Valkey | At least 95% of Valkey's `maxmemory` is in use. When it is full, Kaeso refuses requests under a hard budget, and other limits don't hold ([databases](../self-hosting/configuration.md#databases)). Give it more memory; in the Compose package, raise `VALKEY_MAXMEMORY` |
| ClickHouse | ClickHouse's disk is full, so request logs wait in the gateway's memory. Make room or enlarge the disk |
| `KAESO_CLICKHOUSE_URL` | ClickHouse refuses the user or the password, so no request logs are written |
| `KAESO_TRUSTED_PROXIES` | An address on a private network passes requests on for others and isn't listed, so [allowed networks](api-keys.md#allowed-networks) and limits per address see it instead of the caller. If it is your proxy, add its exact address ([your own reverse proxy](../self-hosting/domains-and-tls.md#use-your-own-reverse-proxy)); if not, leave the list as it is. Or the list holds every address, so a caller can choose the address Kaeso sees |
| `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`, `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`, `KAESO_WEBHOOKS_ALLOWED_NETWORKS`, `KAESO_GUARDRAILS_ALLOWED_NETWORKS` | The list holds every address, `0.0.0.0/0` or `::/0` |
| `KAESO_VALKEY_URL` | Valkey has a `maxmemory` and may evict keys, limit counters among them; it needs `maxmemory-policy noeviction` |
| `KAESO_POSTGRES_POOL_SIZE` | All gateways together may open more connections than PostgreSQL's `max_connections`. Behind a pooler such as PgBouncer, which shares the server's connections, that is fine |
| `KAESO_SMTP_FROM` | Emails are sent from an address at `localhost` |
| `KAESO_SMTP_TLS` | The SMTP password goes unencrypted to a server outside this network |
| `KAESO_MAIL_TRANSPORT` | Passwords are off and the install sends no sign-in links |

**Model data** shows the data from [KPMR](../kpmr/index.md) in use: its source, when it was fetched, how many models it holds, whether it syncs automatically, and the last sync and its error, if any. The gateway keeps the data current by itself; only the [configuration](../self-hosting/configuration.md#kpmr) changes how. **Sync now** fetches it at once and says how many prices changed; it needs automatic sync on. If KPMR can't be reached, the current data stays in use.

## Update Kaeso

With the [updater](../self-hosting/upgrades.md#the-updater), which the installer turns on, Kaeso installs new releases by itself in the update window, or when you press **Update now**. **Updates** leads with the version the install runs and whether it is up to date. When a release is out, it shows the step from your version to that one, what it brings and when it installs; **Release notes** opens the notes of every release since. The gateway looks for releases every 5 minutes. The page says when it last looked and when a check failed, and **Check now** looks at once.

- **Pre-releases too** also offers release candidates. Only the gateway's [configuration](../self-hosting/configuration.md) turns the check off, for installs without internet access.
- **How updates install** chooses **Automatically**, the default, or **Manually**. Automatically, new releases install in the update window; manually, nothing installs until you press **Update now**. Choosing **Automatically** needs a recent sign-in.
- **Update window** sets when releases install automatically: **Every day** or on one day of the week, at an hour in the install's time zone. It starts as every day at 03:00. Changing it while updates install automatically needs a recent sign-in.
- **Update now** installs the newest release after you confirm, in either mode. It asks you to sign in again when your last sign-in isn't recent. The page then follows each step until Kaeso is back; you can leave it meanwhile.
- Every release waits for you while updates are manual, and a new major version, or a release with steps by hand, in either mode. A **New** mark beside **Updates** in the settings sidebar says so. For a release the updater can't install, the page shows the commands and the upgrade guide: the installer's, or on an install from the [Helm chart](../self-hosting/platforms/kubernetes.md), `helm upgrade`. Without the updater, every release waits this way.
- When an update doesn't finish, the page says first which version runs now, then why the update ended and what to do. While updates install automatically, the update window skips that release and installs the next one; with manual updates, **Try again** starts it once more.

**Updates so far** lists every update with who started it, or **Automatically**, and says what went wrong where something did. Each opens its release's notes: in the console for the running version and newer ones, on GitHub for older ones.

At the end of the page, **For Kaeso's maintainers** has two switches. **Anonymous usage report** turns the report on or off that the gateway sends `update.kaeso.app` once a day. **See what it says** shows it exactly as it would go out next, and when it last did. Nothing is sent until an instance admin agrees: the first time one opens the console after the report arrives, a dialog shows the report and asks, with two equal answers, whether to send it. The switch changes the answer any time, and the audit log records each one ([what Kaeso sends home](../self-hosting/usage-report.md)).

**Feedback from the console** says whether people can send feedback from the account menu, and turned off, it hides **Send feedback** for everyone. **See how it's sent** shows the fingerprint of the key the install signs it with, and when feedback last went out ([feedback from the console](../self-hosting/feedback.md)).

**Announcements from Kaeso**, under **How and when**, says whether people see what Kaeso's maintainers announce: a window with a picture and a short text, once to each person, when they open the console. Turned off, the gateway fetches none ([announcements from Kaeso](../self-hosting/announcements.md)).

After an update, everyone who opens the console sees **What's new in Kaeso** once. It shows the new version on its own artwork, which never changes, with its improvements, and **Next** leads through every release they missed, pre-releases only if the install takes them. **Continue**, Escape or a click outside closes it. **Release notes** on **Updates**, and the version on **About** at the end of the settings, show the running version's notes again, and **What's new** in them opens this window.

## Read the audit log

The instance's **Audit log** records changes to users, organizations and the install's settings, with who made each change and when. It marks changes by agents as an organization's audit log does, and the **Agents** filter shows only those ([read the audit log](organizations-and-projects.md#read-the-audit-log)). **Export JSON Lines** downloads the events the filters show, one per line, newest first, and the log records the export. The Platform API's `instance/audit-log/export` does the same with the right `instance.audit_log.export`.

A user's sheet under **Users** opens it at their changes with **Their changes**, and at the changes made to them with **Changes to them**.

## Next steps

- [Configuration](../self-hosting/configuration.md): Set the sign-in methods, email and other settings of the gateway.
- [Upgrades](../self-hosting/upgrades.md): Move the install to a new release, with or without the updater.
- [Sign-in and single sign-on](../self-hosting/sign-in.md): Get back in when nobody can sign in.

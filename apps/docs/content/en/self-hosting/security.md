---
title: Secure your install
description: Keep the master keys, sign-in, the network and request content of an install you run safe, one check at a time.
nav: Security
order: 13
---

Run Kaeso so that only the people and apps you choose reach it, its secrets stay encrypted, and you can see what changed. Each section is one thing to check, with the page that has the details.

## Keep the master keys apart

The master keys encrypt the secrets Kaeso stores, such as provider keys. A database backup can't decrypt them without the master keys, so keep a copy in a password manager or a secrets store, never next to the database dumps ([keep the master keys safe](backups.md#keep-the-master-keys-safe)).

Rotate the master key when someone who could read it leaves ([rotate the master key](backups.md#rotate-the-master-key)).

## Serve only HTTPS

Caddy gets a certificate for your domain and serves the console, the APIs and the MCP server over HTTPS ([get a certificate](domains-and-tls.md#get-a-certificate)). The gateway accepts only an `https` public URL, except `http` on a loopback address for development ([listening](configuration.md#listening)).

Behind a proxy of your own, let it terminate TLS, and publish the gateway and the console on the loopback address only ([use your own reverse proxy](domains-and-tls.md#use-your-own-reverse-proxy)).

## Keep internal ports private

- **Metrics.** The gateway serves Prometheus metrics on port 9100. Never route that port publicly ([metrics](monitoring.md#metrics)).
- **Client addresses.** `KAESO_TRUSTED_PROXIES` lists the proxies whose `X-Forwarded-For` the gateway believes. Client addresses in the logs, sign-in throttling and the API key throttle all depend on it, so list only your own proxy ([listening](configuration.md#listening)).

## Choose how people sign in

- **Per organization.** An organization can require single sign-on or two-factor authentication of its members ([require single sign-on or two-factor authentication](../console/single-sign-on.md#require-single-sign-on-or-two-factor-authentication)).
- **For the whole install.** To sign in only through identity providers, turn passwords and sign-in links off ([run without passwords or sign-in links](sign-in.md#run-without-passwords-or-sign-in-links)).
- **For yourself.** Turn on two-factor authentication for your own account ([account](../console/account.md#turn-on-two-factor-authentication)).
- **When nothing works.** A one-time sign-in link printed on the server gets an admin back in, and the audit log records it ([get back in](sign-in.md#get-back-in)).

## Give keys only what they need

Give each app its own [API key](../console/api-keys.md), with an expiry, the models it needs and limits of its own. The default expiry is 90 days, and an organization or a project can set a maximum key lifetime.

[Allowed networks](../console/api-keys.md#allowed-networks) limit where keys work from, for the organization, a project or a single key.

## Control what the gateway may reach

Organization admins choose the addresses of custom providers, MCP servers, webhooks and guardrail services. The gateway checks every connection to them after DNS resolution and refuses private, loopback, link-local and cloud metadata addresses, unless a setting allows a network:

- [Custom providers](configuration.md#custom-providers)
- [MCP servers](configuration.md#mcp-servers)
- [Webhooks](configuration.md#webhooks)
- [Guardrails](configuration.md#guardrails)

Allow a network only where every organization admin may reach the servers in it through the gateway.

## Keep request content only as needed

Each organization chooses whether its request logs keep the bodies of requests and replies, and for how long. By default it keeps them for 30 days and the rest of each entry for 90 ([retention](../console/log-retention.md#retention)). The install sets the defaults for new organizations and the longest retention one may choose. Prompts, replies and client addresses in the logs are often personal data ([personal data in logs](../console/log-retention.md#personal-data-in-logs)).

## Tell people they are talking to AI

Kaeso passes requests to models that providers offer and is not itself an AI model. Article 50 of the EU AI Act (Regulation (EU) 2024/1689) asks that people learn when they deal with an AI system, and that generated content is marked. These duties fall on whoever provides or deploys the AI system people use, such as an app you build on Kaeso. Kaeso adds no such notice or marking to the replies it passes on, so your apps have to.

## Stay current and watch

- **Updates.** Security fixes ship only in the latest release ([security policy](https://github.com/logicplanes/kaeso/security/policy)). The updater installs new releases in your update window, or when you press **Update now** ([the updater](upgrades.md#the-updater)).
- **Audit log.** The instance's audit log records changes to users, organizations and the install's settings, with who made each one ([read the audit log](../console/instance-administration.md#read-the-audit-log)).
- **Guessed keys.** The gateway blocks a client address after too many failed key lookups ([API key throttling](configuration.md#api-key-throttling)).
- **Quantum computers.** [Post-quantum cryptography](post-quantum.md) explains what protects an install against them, and what depends on others.

## Report a vulnerability

Don't open a public issue for a security problem. Report it privately through [GitHub's private vulnerability reporting](https://github.com/logicplanes/kaeso/security/advisories/new).

## Next steps

- [Backups and master keys](backups.md): Back up the databases and master keys, and rotate the master key.
- [Sign-in and single sign-on](sign-in.md): Choose how people sign in, and get back in when nothing works.
- [Health and metrics](monitoring.md): Check health, scrape Prometheus metrics and read the logs.

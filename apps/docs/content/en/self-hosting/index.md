---
title: Operations
description: Deploy Kaeso on your own server, then configure, upgrade, back up, monitor and scale it.
order: 6
---

Kaeso runs on your server as one Docker Compose project. The [quick start](../get-started/quick-start.md) installs it; these pages cover everything after that, from planning the server to running several gateways.

## Next steps

- [Requirements](requirements.md): Size the server, open the network and plan disk for request logs.
- [How an install works](how-it-works.md): See which services run, what each one keeps and how they are isolated.
- [Installation](installation.md): See what the installer does, install a particular release, try Kaeso on your computer and run its commands.
- [Managed platforms](platforms/index.md): Run Kaeso on Render, Railway, DigitalOcean, Fly.io, AWS, Azure, Google Cloud, Coolify, Dokploy or CapRover from the repository's templates.
- [Domains and TLS](domains-and-tls.md): Serve Kaeso on your domain, or behind a proxy you already run.
- [Configuration](configuration.md): Look up every setting and where it goes.
- [Email](email.md): Connect an SMTP server and see which emails Kaeso sends.
- [Sign-in and single sign-on](sign-in.md): Choose how people sign in, and get back in when nothing works.
- [Single sign-on accounts](single-sign-on-accounts.md): See who signs in through an organization's identity provider, and which accounts it manages.
- [SAML single sign-on](sign-in-saml.md): Connect an identity provider over SAML 2.0, with steps for Okta, Entra ID and Google Workspace.
- [Upgrades](upgrades.md): Choose whether new releases install by themselves or when you say, and update by hand when one waits for you.
- [Backups and master keys](backups.md): Back up the databases and master keys, and rotate the master key.
- [Secure your install](security.md): Keep the master keys, sign-in, the network and request content safe, one check at a time.
- [Health and metrics](monitoring.md): Check health, scrape Prometheus metrics and read the logs.
- [Troubleshooting](troubleshooting.md): Find the fix for a problem you see.
- [Several gateways](scaling.md): Run more than one gateway behind Caddy or a load balancer, and know what they share.
- [Performance](performance.md): See how much time, CPU and memory Kaeso adds next to other gateways on BerriAI's benchmark.
- [Post-quantum cryptography](post-quantum.md): See what protects an install against a quantum computer, and how to check it.
- [What Kaeso sends home](usage-report.md): See the anonymous daily usage report field by field, how an install agrees to it, and how to turn it off.
- [Feedback from the console](feedback.md): See what Send feedback sends, how the gateway signs it, and turn it off.
- [Announcements from Kaeso](announcements.md): See what Kaeso's maintainers show people in the console, how the gateway checks it, and turn it off.

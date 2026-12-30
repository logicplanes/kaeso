# Security policy

## Supported versions

| Version                                                                    | Security fixes                      |
| -------------------------------------------------------------------------- | ----------------------------------- |
| The [latest release](https://github.com/logicplanes/kaeso/releases/latest) | Yes                                 |
| A pre-release of the next version, such as an `-rc`                        | Yes, until that version is released |
| Every older release                                                        | No; update to the latest release    |

Fixes ship in a new release: a patch release of the latest version, or, for a pre-release, the next pre-release or the release itself. An advisory names the release that fixes the problem. The console's **Updates** page and the updater show and install new releases ([upgrades](https://docs.kaeso.app/self-hosting/upgrades)). Please make sure the problem still occurs with the latest release, or on `dev`, before reporting it.

## Reporting a vulnerability

Do not open a public issue for a security problem. Report it privately through GitHub's private vulnerability reporting:

https://github.com/logicplanes/kaeso/security/advisories/new

If you can't use GitHub, write to [mail@logicplanes.com](mailto:mail@logicplanes.com), Kaeso's security contact.

Please include:

- a description of the problem and its impact;
- the affected version or commit, and how Kaeso was deployed;
- the steps, the smallest request or input, or a failing test that reproduces it;
- any suggestion for a fix you may have.

## What to expect

- An acknowledgement within three working days.
- An assessment and, if the report is confirmed, a plan for the fix within ten working days.
- A fix in a new release. A problem that [meets the bar for an advisory](#when-we-publish-an-advisory) gets one, published once the fix is out, on a date we agree on with you; any other is named in the changelog. We credit you either way, unless you prefer otherwise.

## When we publish an advisory

We publish a security advisory when a released version lets someone get what they shouldn't: another's data, a right or a sign-in they don't hold, spending past a hard budget on purpose, or an outage they cause for others. A small problem of that kind counts too.

Everything else is fixed as security hardening and named in the changelog: for example a problem that was never in a release, a second safeguard behind one that holds, or something only an install's own admins can see.

- One advisory covers one root cause, even when it shows in several places.
- Each one names the affected versions and the version that fixes it, and has a CVSS score, which gives its level.
- We publish what we find ourselves, too. Most advisories so far come from our own reviews, so their number says how closely we look, not how many reports came in from outside.

## Scope

Kaeso holds provider keys, API keys, sessions and request logs, and it decodes untrusted input from apps and providers. In scope, for example:

- reading or using another organization's or project's data, keys, provider keys or logs;
- authentication or authorization bypasses on the model API or the Platform API: missing right checks, CSRF, session fixation, key confusion, a forged or replayed SAML answer, a key that works from outside its allowed networks;
- secrets (provider keys, master keys, API key secrets, session ids, sign-in tokens, TOTP secrets, passwords) appearing in logs, metrics, error messages, API responses, ClickHouse, the browser's storage or history, or a referrer;
- spending past a hard budget, or calling a model outside a key's access;
- server-side request forgery through OIDC discovery, SAML metadata or provider base URLs;
- a KPMR catalogue or a release accepted without a signature a trusted key requires, or a connection Kaeso opens that settles on a classical key exchange while its peer offers ML-KEM;
- input that makes the gateway or a KPP codec panic, use unbounded memory or time, carry data from one format to another against KPP's rules, or leak data from one request into another;
- cross-site scripting or markup injection through anything the console, the UI library or the documentation site renders, such as Markdown, code blocks, model output or a page's content;
- weaknesses of the container images, the Compose package, the Helm chart or the console's Caddy configuration.

Never put keys, tokens or personal data in a report, an issue, a fixture or a test. Use placeholders such as `sk-kso-…`, `kaeso.example.com` and `owner@example.com`.

## Fixing a problem

A fix starts with a failing test and is described by what Kaeso now does, without the steps of an attack, until the advisory is published. [Security in AGENTS.md](AGENTS.md#security) has the checks every change answers.

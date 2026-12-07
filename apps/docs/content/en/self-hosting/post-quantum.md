---
title: Post-quantum cryptography
description: What protects an install against a quantum computer, what depends on others, and how to check it.
order: 18
---

A quantum computer large enough to break RSA and elliptic-curve cryptography would break two things on today's internet. Traffic recorded now could be decrypted then, since its key exchange used X25519 or another curve: "harvest now, decrypt later". And signatures made with RSA, ECDSA or Ed25519 could be forged, so a forged update or model catalogue would look genuine.

Kaeso uses the post-quantum algorithms of FIPS 203 and FIPS 204 wherever it makes the cryptographic choice, always beside the classical algorithm, so a weakness found in either one alone breaks nothing. No install is immune on its own: certificates, identity providers, model providers and GitHub sign with classical keys today. This page lists what Kaeso protects, what depends on others, and how to check both.

## What Kaeso protects

| What | Protected with |
| --- | --- |
| Connections the gateway and the updater open: providers, KPMR, update checks, webhooks, MCP servers, identity providers, PostgreSQL, ClickHouse, Valkey and mail | Key exchange `X25519MLKEM768` (ML-KEM-768 with X25519) first, then `SecP256r1MLKEM768`; `x25519`, `secp256r1` and `secp384r1` for a peer without ML-KEM. TLS 1.3 prefers AES-256-GCM |
| The Compose package's Caddy, for a domain it serves with TLS | `x25519mlkem768` first, then `x25519`, `secp256r1` and `secp384r1` ([key exchange](domains-and-tls.md#key-exchange)) |
| The AWS template's load balancer | `ELBSecurityPolicy-TLS13-1-2-PQ-2025-09`: `X25519MLKEM768`, `SecP256r1MLKEM768` and `SecP384r1MLKEM1024` |
| The Google Cloud template's load balancer | `X25519MLKEM768`, which Google Cloud load balancers negotiate by default |
| The KPMR catalogue | Ed25519, and ML-DSA-87 once KPMR signs with it and the gateway trusts its key ([signatures and trusted keys](../kpmr/sync.md#signatures-and-trusted-keys)) |
| Release manifests | GitHub's build attestations, and Ed25519 with ML-DSA-87 in `release.json.sig` once Kaeso's release keys are built into the updater ([what the updater checks](../development/architecture/updates.md#what-the-updater-checks)) |
| Provider keys and other secrets in PostgreSQL | AES-256-GCM with 256-bit data keys, wrapped by 256-bit master keys |
| Sessions, API keys, sign-in links and the response cache | Random 256-bit tokens kept as SHA-256 hashes, HMAC-SHA-256 under 256-bit keys |
| Passwords | Argon2 |

A quantum computer gives no practical attack on AES-256, HMAC-SHA-256 or SHA-256 of 256-bit random tokens, so the data Kaeso stores needs no new format: there is no public-key cryptography at rest. `kaeso_tls_key_exchanges_total` counts the key exchange of every connection the gateway opens through its own TLS settings ([metrics](monitoring.md#metrics)); PostgreSQL and ClickHouse connections offer the same groups but aren't counted.

## What depends on others

A hybrid key exchange needs both sides. When a peer has no ML-KEM, the connection falls back to a classical group, and the parts below stay classical until the party that runs them changes:

- **Certificates.** Every public certificate authority, Let's Encrypt included, issues RSA and ECDSA certificates. They prove a server's name at the moment of the connection, so they matter only once a quantum computer exists; then they could be forged in real time. Kaeso offers no ML-DSA certificates until authorities and browsers take them.
- **Model providers and services.** Most large providers already negotiate `X25519MLKEM768`; check yours with the command below. A self-hosted model server or a custom provider behind an older TLS stack falls back to `x25519`.
- **Your load balancer or ingress.** Behind Helm, an ingress controller, Traefik, nginx or a platform's edge, that proxy holds the connection with apps and browsers. nginx needs OpenSSL 3.5 or later and `ssl_ecdh_curve X25519MLKEM768:X25519:prime256v1:secp384r1;`. Traefik and Caddy built with Go 1.24 or later offer `X25519MLKEM768` unless their curve list leaves it out. The Fly.io, Render, Railway and DigitalOcean edges are their platforms' choice.
- **PostgreSQL, ClickHouse and Valkey servers.** The gateway offers ML-KEM to each, but a managed database answers with its own TLS settings, and PostgreSQL 18 accepts only `X25519:prime256v1` unless `ssl_groups` lists `X25519MLKEM768`. In the Compose package they talk to the gateway on internal networks without TLS.
- **Identity providers.** OpenID Connect ID tokens and SAML answers are signed by the identity provider with RSA or ECDSA, and Kaeso verifies what they sign. The Google service account keys Kaeso signs token requests with are RSA keys Google issues.
- **GitHub.** `github.com`, its API and `ghcr.io`, where the updater fetches releases, attestations and images, negotiate classical key exchange today, and the build attestations are signed with ECDSA P-256 certificates. `release.json.sig` is the part of a release that stays verifiable with ML-DSA-87 regardless.
- **Apps and browsers.** An app's TLS library decides what it offers: Chrome, Edge, Firefox and Safari offer `X25519MLKEM768`, as do Go 1.24, OpenSSL 3.5, rustls and Node.js 24. Older ones connect with a classical group.

## Check an install

`kaeso-instance tls check` connects to addresses with the gateway's own TLS settings and prints what each one settled on. Without addresses, it checks every TLS address the settings name. Run it in the gateway container, with your domain and any provider:

```bash
docker compose exec gateway kaeso-instance tls check https://kaeso.example.com https://api.openai.com
```

```text
ADDRESS	TLS	KEY EXCHANGE	POST-QUANTUM	CERTIFICATE
kaeso.example.com:443	TLS 1.3	X25519MLKEM768	yes	ECDSA P-256
api.openai.com:443	TLS 1.3	X25519MLKEM768	yes	ECDSA P-256
2 of 2 addresses settled on a post-quantum key exchange.
```

`--require-post-quantum` makes it exit with 1 unless every address settled on a post-quantum key exchange, for a scheduled check. With OpenSSL 3.5 or later, `openssl s_client -connect kaeso.example.com:443 -groups X25519MLKEM768` prints `Negotiated TLS1.3 group: X25519MLKEM768`, and `-starttls postgres` or `-starttls smtp` checks a database or a mail server the same way.

To require ML-DSA-87 on the KPMR catalogue now, add KPMR's ML-DSA-87 key under its key id, `kpmr-2026-10:ml-dsa-87:<base64 key>`, to `KAESO_KPMR_PUBLIC_KEYS` ([configuration](configuration.md#kpmr)); the key is listed with its algorithm in `https://kpmr.kaeso.app/v1/keys.json`. A catalogue without a valid ML-DSA-87 signature is then refused and the gateway keeps the data it has.

# Kaeso security model

This is the threat model of Kaeso: its components, trust boundaries, assets, the attackers that matter and the invariants code must keep. It builds on [`SECURITY.md`](SECURITY.md) and [`.oss-scanner/threat_model.md`](.oss-scanner/threat_model.md); where they differ, those files win. It covers the gateway, KPP, the console, the UI library, the updater, the Compose package and the Helm chart.

## System overview and trust boundaries

Kaeso is a self-hosted, multi-tenant AI gateway (Rust, Tokio, Axum). Apps send model requests with OpenAI / Anthropic / Google / ElevenLabs SDKs and a Kaeso API key (`sk-kso-…`); Kaeso checks the key, rights and limits, picks a provider key and calls the provider. A React console on the same origin manages everything through the Platform API. One install serves many organizations (projects, members, roles, API keys, provider keys, budgets, request logs, MCP portal).

Boundaries:

- Internet → gateway public paths (`/v1`, `/v1beta`, `/v2`, `/platform/v1` incl. unauthenticated `auth/*`, `/mcp`, `/mcp/<project id>`, `/oauth/*`, `/ingest/*` with a source key `sk-kso-src-…`, health).
- Organization ↔ organization, project ↔ project, instance admin ↔ organizations.
- Gateway → outbound URLs, through the SSRF guard: chosen by admins (custom provider base URLs, MCP servers, OIDC issuers), by providers (result links), or by any MCP client before sign-in (a CIMD `client_id` URL, `mcp/oauth.rs`).
- Gateway → updater (bearer token, internal network) → Docker socket proxy.
- Trusted: operator (master keys, `.env`, DB passwords), PostgreSQL, ClickHouse, Valkey, Docker host, GitHub attestations / `update.kaeso.app` as far as the updater's checks allow.

## Components

| Name               | Covers                                                                                                                                                                   |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Model API**      | `crates/kaeso-server/src/model_api`, pipeline, `services/limits.rs`, `services/response_cache.rs`, `ingest`                                                              |
| **Platform API**   | `crates/kaeso-server/src/platform` (incl. `auth/*`, `access.rs`, `grants.rs`, `rights.rs`), `src/auth`, `src/scim`, `crates/kaeso-core/src/rights`, `crates/kaeso-store` |
| **MCP**            | `crates/kaeso-server/src/mcp` (OAuth, CIMD), `src/portal`, `services/mcp_*`, `crates/kaeso-mcp`, `crates/kaeso-upstream/src/mcp.rs`                                      |
| **KPP codecs**     | `crates/kaeso-kpp`, `crates/kaeso-codecs`                                                                                                                                |
| **Outbound guard** | `crates/kaeso-upstream` (`guard.rs`, provider clients), `crates/kaeso-core/src/net.rs`                                                                                   |
| **Console**        | `apps/console`, `apps/mcp-views`, `packages/ui`, `deploy/console` (Caddy)                                                                                                |
| **Updater**        | `crates/kaeso-updater`, `crates/kaeso-update`, `crates/kaeso-server/src/services/updates.rs`                                                                             |
| **Crypto & mail**  | `crates/kaeso-crypto`, `crates/kaeso-mail`                                                                                                                               |
| **Deployment**     | `deploy/compose.yaml`, `deploy/*.Dockerfile`, `deploy/helm`                                                                                                              |

## Entry points and who can reach them

| Attacker                                       | Reaches                                                                                                                                                                                                               |
| ---------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Anyone on the internet                         | All public paths above, incl. sign-in, sign-up, invitations, reset, first-run setup link, OIDC callbacks, `/mcp` OAuth                                                                                                |
| API key holder                                 | Model requests and MCP portal calls within the key's models, tools and limits                                                                                                                                         |
| Organization member                            | Console session (`__Host-kaeso_session`) with org/project/custom-role rights                                                                                                                                          |
| Org admin / owner                              | Their own organization only                                                                                                                                                                                           |
| Instance admin                                 | Instance settings, users, updates; in organizations only listing, creating, renaming and deleting them, listing their projects, usage and members, and appointing owners (`platform/instance`) — no organization role |
| Model provider / custom provider server        | Every byte of replies, streams, headers, error bodies, result links, usage                                                                                                                                            |
| MCP server an org added                        | Tool definitions, tool answers, OAuth metadata, token responses                                                                                                                                                       |
| SSO identity provider                          | Discovery and token responses for its own organization                                                                                                                                                                |
| Author of prompts / output the console renders | Markdown, code blocks, links, images, file names                                                                                                                                                                      |

Who can get an account depends on the install: it may enable public sign-up and the read-only demo (`auth.demo_user`), so every attacker in the table is assumed.

## Assets and sensitivity

- **Critical:** provider keys and provider account sign-ins (sealed with the master key), master keys, API key secrets, session ids, sign-in / magic-link / invitation / reset / setup tokens, TOTP secrets, passwords; the updater's ability to run containers.
- **High:** prompts and outputs (request logs, `log_media`, stored responses), audit logs, budgets and spend counters, MCP connections (per-person tokens).
- **Low:** names, ids, counts, timestamps.

## Existing controls

- One right per `orgs/{org}` operation: routes register through `Secure::route(Access::…)` in `platform/access.rs`, rights from `kaeso-core/src/rights/catalogue.rs`; grant rules in `platform/grants.rs` / `rights.rs`.
- Origin-match CSRF check for cookie-authenticated state changes in `platform/access.rs` (one documented exception: RFC 8058 one-click unsubscribe, authorised by a signed token).
- Sessions: `__Host-` cookie (`platform/cookies.rs`), recent-sign-in gate `require_recent_sign_in` (15 min).
- Passwords: Argon2 (`kaeso-crypto/src/password.rs`); tokens from `random_token`; HMAC with key-ring rotation and constant-time verify (`kaeso-crypto/src/mac.rs`); AES-256-GCM envelope sealing (`envelope.rs`, `keyring.rs`); secrets held in `secrecy` types.
- SSRF guard (`kaeso-upstream/src/guard.rs`): `Reach` policy, `GuardedResolver` checks every resolved address per connection, `check_literal` for IP literals, link-local/metadata refused even with an allowlist, no proxy.
- Shared configuration cache entries in Valkey are MAC-signed with the master key (`cache.rs`) and reloaded from PostgreSQL when the tag fails; response cache entries are sealed with the master key (`services/response_cache.rs`), and one that cannot be opened is a miss: the request goes to the provider, or is refused when it asks `only-if-cached`.
- Signed KPMR catalogue: ed25519 `kpmr-signature` verification (`kaeso-core/src/kpmr.rs`).
- Updater: release and images verified against GitHub build attestations by sha256 digest (`kaeso-updater/src/verify.rs`), pinned by digest; Docker reached only through `wollomatic/socket-proxy` with a read-only socket mount.
- Body size limits (`http/body.rs`), decompression limits (`http/decompress.rs`), body timeouts.
- Console: Caddy sets a strict CSP (`script-src 'self'`, `require-trusted-types-for 'script'`, `frame-ancestors 'none'`), `X-Frame-Options DENY`, `Referrer-Policy no-referrer`; Markdown rendered by `packages/ui/src/components/markdown/markdown.tsx` with `marked`'s lexer, raw HTML tokens disabled, links/images passed through `safeHref`.
- Helm: `runAsNonRoot`, `readOnlyRootFilesystem`, `automountServiceAccountToken: false`.
- No `unsafe`, no panics in library code (workspace lints, `#![forbid(unsafe_code)]`); fuzz targets for every KPP decoder.

## Security Invariants

**Authorization / tenant isolation (CWE-639, CWE-862, CWE-269).** Every `orgs/{org}` and project route is registered through `Secure::route` with exactly one `Access` right; handlers read the organization and project only from `Ctx::org()` / `Ctx::project()`, never from a path or body id alone. Every `kaeso-store` PostgreSQL query and every ClickHouse query (`clickhouse/logs.rs`) filters by the authenticated org id. Grants follow `grants.rs`: give only held rights, act only on peers, only owners manage owners. SCIM (`scim/mod.rs`) authorizes by its bearer token, whose organization must equal the one in the path. Instance-admin routes (`platform/instance`) reach only an organization's record, its projects, usage totals, member list and owner appointment, never its keys, prompts, outputs or settings. Anti-pattern: a handler that loads a row by id and checks membership afterwards, or a store function without an `org_id` predicate.

**Authentication and sessions (CWE-287, CWE-384, CWE-640, CWE-307).** Sign-in, magic link, invitation, reset and setup tokens come from `random_token`, are single-use and are compared through `MacKey::verify`; sessions use the `__Host-kaeso_session` cookie and are rotated at sign-in. `kaeso-server/src/auth/throttle.rs` covers every credential-guessing path; TOTP and required SSO cannot be skipped by alternative sign-in methods; "recent sign-in" actions call `require_recent_sign_in`. The demo user (`auth/demo.rs`) can change nothing.

**CSRF (CWE-352).** Cookie-authenticated, state-changing requests must carry an `Origin` equal to the public URL (`platform/access.rs`). The only exception is one-click unsubscribe with its signed token. API-key and bearer-token requests carry no ambient credentials.

**Injection (CWE-89, CWE-93).** PostgreSQL goes through sqlx macros with bound parameters (offline data in `.sqlx/`). ClickHouse SQL is built by string in `kaeso-store/src/clickhouse/logs.rs`: only fixed column names from an internal enum may be interpolated (e.g. `{key}` in top-N queries); values are bound with `?`. Email headers in `kaeso-mail` take user-chosen names (org, inviter) only through lettre's typed headers; HTML bodies escape them.

**SSRF and egress (CWE-918).** Every admin-chosen URL (custom provider base URL, MCP server URL, OIDC issuer, CIMD URL, provider result link, webhooks in `orgs/webhooks.rs`) is fetched with a client built on `GuardedResolver` and a `Reach` policy; redirects re-resolve through the guard; IPv4-mapped IPv6 forms are normalised before `permits`. Escape hatch: any `reqwest::Client` built outside `kaeso-upstream`, or an allowlist (`Reach::networks`) widened to private ranges.

**XSS and markup injection (CWE-79).** Untrusted content (model output, prompts, tool arguments/answers, MCP tool descriptions, member-chosen names, file names) is rendered as React text or through the `Markdown` component (raw HTML off, `safeHref` on links and images) and `shiki` code blocks. Escape hatches: `dangerouslySetInnerHTML` outside the code-block highlighter, `apps/mcp-views` rendering tool UIs, SVG/HTML served from `log_media` with an executable content type. The Caddy CSP is defence in depth, not the control.

**Secrets (CWE-532, CWE-200, CWE-312).** Provider keys, master keys, API key secrets, session ids, tokens, TOTP secrets and passwords stay in `secrecy` / redacting types; they never reach `tracing`, metrics, error messages, audit events, ClickHouse rows or API responses (`tests/server/logged_secrets.rs` guards it). Provider credentials are stored sealed (`envelope.rs`) and only unsealed in the upstream call.

**Cryptography (CWE-327, CWE-208).** AES-256-GCM with fresh nonces from the OS RNG; HMAC-SHA256 tags compared in constant time; new data is sealed and tagged with the active master key; the key ring keeps older keys to open envelopes sealed with them until they are rewrapped, and to verify tags made with them, such as unsubscribe links already sent, which rewrapping does not replace. KPMR catalogues are accepted only with a valid ed25519 signature from a pinned key.

**Untrusted decoding / resource exhaustion (CWE-400, CWE-770, CWE-248).** KPP decoders and the SSE / MCP JSON-RPC parsers never panic and bound memory on both client requests and provider replies; request bodies go through `http/body.rs` limits and `decompress.rs` caps. Every field ends in a typed field, an `Extras` entry, `Unknown` or `Unsupported`; nothing from one dialect is carried into another against the cross-format allowlist.

**Budgets and access (business logic).** The pipeline reserves the maximum possible cost before calling a provider and refuses a request that could overrun a hard budget or token rate; a key can only call its allowed models and tools. Documented exception: a request with no output limit to a model with neither an output limit nor a context window.

**Cache and cross-request isolation (CWE-524).** Response cache, kept reasoning and stored responses are keyed by org, project and key scope; Valkey entries are MAC-verified on load.

**MCP OAuth and portal (CWE-601, CWE-863).** `/mcp` OAuth enforces exact redirect URI match (only the port of an `http` loopback redirect may differ, RFC 8252 section 7.3), PKCE, single-use codes, token audience and scope, and consent; CIMD fetches go through the guard. The portal (`portal/auth.rs`, `portal/call.rs`) only calls tools that are on, approved, not held after a definition change, inside the caller's tool access with `tools.use` (and the Tools ability for keys); per-person connections serve only their owner.

**Updater and supply chain (CWE-494, CWE-829).** The updater accepts requests only with the gateway's bearer token, applies only `release.json` and images whose attestations come from Kaeso's Release workflow, pins by digest and writes only the services, mounts and commands the release names. The socket proxy limits Docker API calls; the socket mount is read-only and never a bind of an arbitrary path.

**Deployment (IaC).** Compose and Helm keep PostgreSQL, ClickHouse and Valkey on internal networks only; every container drops all capabilities and adds back only the few named in its `cap_add` (the init containers and the bundled databases in Compose and Helm); the gateway, console, Caddy, updater and Valkey run as non-root, and the gateway, console, Caddy, updater and socket proxy have read-only root file systems (the init containers and the socket proxy run as root; PostgreSQL and ClickHouse keep writable root file systems); generated secrets (`helm/templates/generated-secret.yaml`) are random and never defaulted.

## Out of scope / accepted risk

- Owners and admins seeing and changing everything in their own organization (except rules that hold even for owners: instance isolation, updater checks, provider-key secrecy toward the API). Auditors reading prompts/outputs **is** in scope.
- An operator with DB, Valkey, master-key or Docker-host access.
- Harmful or wrong model output content; prompt injection through MCP tool answers (a changed definition getting past `hold` is in scope).
- The documentation site is out of scope except for markup injection through what it renders, which `SECURITY.md` keeps in scope.
- Self-XSS needing the victim to paste into their own console.
- DoS needing a flood from a valid key within its own limits; spending one's own budget.
- Rates and soft budgets passing while Valkey is unreachable (hard budgets refuse).
- Findings only in tests, mocks, benchmarks, fixtures, build scripts or CI.
- Missing rate limits on session-only endpoints affecting only the caller's account.
- Dependency advisories already tracked by `cargo deny` / Dependabot unless reachable from untrusted input.
- Paths: `crates/kaeso-testkit`, `crates/kaeso-bench`, `crates/kpp-conformance`, `crates/xtask`, `e2e/`, `fuzz/`, `scripts/`, `.github/`, `apps/showcase`, `deploy/` cloud templates (aws, azure, gcp, fly, coolify, dokploy, caprover, `.do`, `.railway`, `render.yaml`).

## Severity

Use the "How we rate severity" table in `.oss-scanner/threat_model.md` as written. A finding needing a non-default setting is rated with that setting on.

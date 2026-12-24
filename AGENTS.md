# AGENTS.md

Guide for coding agents and people working in the Kaeso repository. Commands run from the repository root. The nested `AGENTS.md` of the area you change adds its own rules; read it before you start.

## What this repository is

Kaeso, the open-source, self-hosted AI gateway ([kaeso.app](https://kaeso.app)): the gateway, KPP, the console, the UI library, the documentation and the self-hosting package, released together under one version.

- **Is:** a Cargo workspace (`crates/`, `fuzz/` on its own) and a pnpm workspace (`apps/`, `packages/`), the Compose package and container images (`deploy/`), and the SDK suites (`e2e/`).
- **Is not:** a place for documentation outside `apps/docs/content`. Guides and references for people who use, run, integrate or contribute to Kaeso are pages at [docs.kaeso.app](https://docs.kaeso.app); READMEs stay short and link there.
- **Is not:** a place for plans. Roadmaps, to-do lists, handover notes and open questions go into issues.

## Layout

| Path                         | Holds                                                                                                                                                                                                                                                           | Agent file                                                                     |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `crates/`                    | The gateway (`kaeso-instance`, `kaeso-server`, `kaeso-core`, …), the `kaeso` command (`kaeso-cli`) and the instance list it shares with the apps (`kaeso-instances`), the updater (`kaeso-update`, `kaeso-updater`), KPP (`kaeso-kpp`, `kaeso-codecs`), `xtask` | [`crates/AGENTS.md`](crates/AGENTS.md)                                         |
| `apps/console`               | The web console                                                                                                                                                                                                                                                 | [`apps/console/AGENTS.md`](apps/console/AGENTS.md)                             |
| `apps/desktop`               | The Kaeso app for Mac, a native window around the console (Swift, AppKit, SwiftUI, XcodeGen)                                                                                                                                                                    | [`apps/desktop/AGENTS.md`](apps/desktop/AGENTS.md)                             |
| `apps/desktop-windows-linux` | The Kaeso app for Windows and Linux, a native window around the console (Tauri, Rust, React)                                                                                                                                                                    | [`apps/desktop-windows-linux/AGENTS.md`](apps/desktop-windows-linux/AGENTS.md) |
| `apps/docs`                  | The documentation site and its pages in `apps/docs/content`                                                                                                                                                                                                     | [`apps/docs/AGENTS.md`](apps/docs/AGENTS.md)                                   |
| `apps/showcase`              | The UI library's showcase at [ui.kaeso.app](https://ui.kaeso.app)                                                                                                                                                                                               | [`apps/showcase/AGENTS.md`](apps/showcase/AGENTS.md)                           |
| `plugins/`                   | The Claude Code and Grok Build plugins for the MCP server, listed by `.claude-plugin/marketplace.json` and `.cursor-plugin/marketplace.json` at the root                                                                                                        |                                                                                |
| `packages/`                  | `@logicplanes/kaeso-tokens` and `@logicplanes/kaeso-ui`                                                                                                                                                                                                         | [`packages/AGENTS.md`](packages/AGENTS.md)                                     |
| `packages/ui`                | The rules for interfaces built with the library, shipped in the npm package                                                                                                                                                                                     | [`packages/ui/AGENTS.md`](packages/ui/AGENTS.md)                               |
| `deploy/`                    | `compose.yaml` (the self-hosting package), `compose.dev.yaml` (the one development stack), the gateway, console and updater Dockerfiles                                                                                                                         |                                                                                |
| `e2e/`                       | The official OpenAI, Anthropic and MCP Python SDKs against KPP, the gateway, its MCP portal and a fresh install                                                                                                                                                 |                                                                                |
| `fuzz/`                      | cargo-fuzz targets for every KPP decoder                                                                                                                                                                                                                        |                                                                                |
| `openapi.json`               | The Platform API document, generated from the gateway's code                                                                                                                                                                                                    |                                                                                |
| `scripts/`                   | The package, licence, site and agent-file checks, and the release's steps: version, changelog, release notes, `release.json` and the `kaeso` command's downloads                                                                                                |                                                                                |
| `.github/`                   | The CI, App for Mac, CLI, Arm Macs, Release, Labels, Audits, Fuzz, Gateway trial, Scorecard, Unstarted jobs and Claude Security workflows, the labeler's rules, Dependabot, CODEOWNERS, and the issue, discussion and pull request templates                    |                                                                                |

## Setup

Node.js 24 (`.node-version`), pnpm 11 (pinned in `package.json`, `corepack enable`), rustup (the toolchain in `rust-toolchain.toml` installs itself), a Docker engine with Compose, and Python 3.13; `actionlint` and `zizmor` for workflow changes, and the GitHub CLI with the `github/gh-stack` extension for stacked pull requests.

```sh
pnpm install
pnpm --filter kaeso-console exec playwright install chromium webkit
pnpm --filter kaeso-showcase exec playwright install webkit
cargo install cargo-deny cargo-llvm-cov cargo-nextest sqlx-cli --locked
docker compose -f deploy/compose.dev.yaml up -d --wait
python3 -m venv e2e/.venv && e2e/.venv/bin/pip install -r e2e/requirements.txt
```

`pnpm bootstrap --check` checks every prerequisite, the free disk and the ports, with the fix for each; `pnpm bootstrap --all` runs these steps and also starts the console's stack with sample data. The development stack runs PostgreSQL, ClickHouse, Valkey and Mailpit for the Rust tests; `pnpm stack:up` adds the gateway built from the checkout, the mock provider and the mock identity provider for the console. [Local setup](https://docs.kaeso.app/development/local-setup) has every step.

## Definition of done

Every command passes, with the development stack running, before a change is complete:

```sh
pnpm lint
pnpm format:check
pnpm typecheck
pnpm test
pnpm i18n
pnpm knip
pnpm build
pnpm licenses:check
pnpm release:check
pnpm e2e
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo coverage-kpp
cargo coverage-gateway
cargo test -p xtask -p kpp-conformance
cargo deny check
cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check
cargo sqlx prepare --workspace --check
cargo run -q -p kaeso-instance -- openapi | diff - openapi.json
```

Then, for the parts you changed:

| Changed                                                  | Also run                                                                                                                                                                                                                                                                                 |
| -------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| KPP (`crates/kaeso-kpp`, `crates/kaeso-codecs`, `fuzz/`) | `e2e/.venv/bin/pytest -q e2e/conformance`, `cargo test --doc -p kaeso-kpp -p kaeso-codecs`, `cargo fmt --all --check --manifest-path fuzz/Cargo.toml`, `cargo clippy --manifest-path fuzz/Cargo.toml --all-targets -- -D warnings`, `cargo check --manifest-path fuzz/Cargo.toml --bins` |
| The gateway                                              | `e2e/.venv/bin/pytest -q e2e/sdk`, `e2e/.venv/bin/pytest -q e2e/mcp`                                                                                                                                                                                                                     |
| `deploy/`, a Dockerfile, packaging                       | `e2e/.venv/bin/pytest -q e2e/install`, `docker build -f deploy/console.Dockerfile .`                                                                                                                                                                                                     |
| The app for Mac (`apps/desktop`)                         | `xcodegen generate` and `xcodebuild test -project Kaeso.xcodeproj -scheme Kaeso -destination "platform=macOS" CODE_SIGN_IDENTITY=-` in `apps/desktop`                                                                                                                                    |
| `.github/workflows`                                      | `actionlint`, `zizmor .github/workflows`                                                                                                                                                                                                                                                 |
| An interface                                             | Look at every screen you changed in light and dark, at desktop and phone widths, in English, German and Chinese, and take [pictures](#pictures) before and after                                                                                                                         |
| An agent file or the pull request template               | `node scripts/agent-files.mjs`                                                                                                                                                                                                                                                           |

CI runs these checks in parallel jobs, the longest suites split into shards, for every area a pull request changes, and all of them on `dev` and releases; the one required check is **CI**. [Testing](https://docs.kaeso.app/development/testing) explains every suite.

## Before you push

A change is done when it is verified, not when it compiles:

1. **Run what you touched, then the thing itself**: call the route against the running stack, open the page, run the command. The pull request says what ran, and what couldn't run and why.
2. **Watch the new test fail.** Undo the fix, or the check, once and see the test fail for the reason it names; a test that passes either way never reached the code. Set up what the path needs, such as content logging off for a stream the gateway passes through.
3. **Read your own diff as a reviewer would**, top to bottom (`git diff origin/dev...HEAD`): leftovers and debug output, changes the pull request doesn't need, names that no longer fit, comments that describe instead of explain, hints and placeholders that promise what the code doesn't do, words missing in German or Chinese, and every question under [security](#security).
4. **One independent review for a large or sensitive diff**: more than about 400 changed lines outside generated files, lockfiles and snapshots, or any change to sign-in, sessions, keys, rights, the outbound guard, sealing, the updater, the apps' bridge or a workflow. The reviewer gets the pull request, its diff and these files, not your conclusions. Fix what it finds, and say in the pull request that a review ran.
5. **Numbers for a hot path.** A change to the request pipeline, the codecs and streams, the limits, the store queries every request makes, or the console's first load gives measurements before and after: same machine, same method, the median of at least three runs ([benchmark](https://docs.kaeso.app/development/benchmark)). A faster path keeps every result of the slower one: test the two against each other, with escaped input, `null` beside an absent field, numbers out of range, lone surrogates, and empty and very large input.

## Security

Kaeso holds provider keys, API keys, sessions and other people's prompts, for many organizations on one install. [`SECURITY_MODEL.md`](SECURITY_MODEL.md) lists the invariants and where the code enforces them; every change keeps them. Answer these for your diff, in one or two lines under **Security** in the pull request:

- Who can call this, and with whose authority?
- What input crosses a trust boundary, and where is it checked?
- Can one organization, project or person reach another's data?
- Does anything new reach the network?
- Do secrets stay out of logs, errors, URLs, telemetry and API answers?
- What bounds size, time and count?

Always:

- **A failing test first** for every bug and every refusal, through what people and apps use: the route, the page, the command.
- **Never weaken a check to make a test pass**: no wider allowlist, skipped assertion, raised limit, `#[ignore]`, `#[allow]` or policy exception. Fix the code or the test's setup.
- **Fail closed.** A check that can't decide, because a store is down, a value doesn't parse or a lookup times out, refuses, unless `SECURITY_MODEL.md` names the exception.
- **Security fixes read neutrally** in titles, bodies, commits, comments and test names: say what Kaeso now does ("refuses …", "checks …"), never "vulnerability", "exploit", the id of an advisory about Kaeso or the steps of an attack. A problem in a released version is reported privately ([`SECURITY.md`](SECURITY.md)), never in an issue.

By area, the check and what proves it:

- **Platform API routes.** Register with `Secure::route` and exactly one `Access` (`crates/kaeso-server/src/platform/access.rs`); take the organization and project from `Ctx::org()` and `Ctx::project()`, never from a path or body id alone. `route_access.rs` and, in `route_rights.rs`, `every_org_and_project_route_refuses_a_member_without_its_right`, `every_org_and_project_route_hides_other_organizations` and `routes_refuse_another_organizations_objects_named_by_id` cover every route in `openapi.json`; a new kind of object needs a line in `objects()` there, or its routes go unchecked. Routes keys and agents must not reach are in `session_routes.rs`.
- **Sign-in and sessions.** Tokens come from `random_token`, are stored only as `kaeso_core::secret::hash` and compared with `hashes_equal`; a state-changing request with a cookie passes `check_origin`; a sensitive action calls `require_recent_sign_in`; guesses are throttled in `crates/kaeso-server/src/auth/throttle.rs`, where `Outage` decides what a Valkey outage does. A check that someone belongs to an organization accepts only that organization's credentials and applies its sign-in rules, two-factor and required single sign-on. Tests: `auth.rs`, `account_hardening.rs`, `oidc.rs`, `saml.rs`, `key_failures.rs`.
- **Keys and secrets.** Secrets stay in `secrecy` types, are sealed bound to their row (`kaeso_crypto::seal`), and an answer shows at most a prefix and the last four characters. A secret can hide in a value that isn't called one, such as a key in an address's path or query: answers and the audit log show such a value masked, as `masked_url` does for webhooks. Every new secret, token or credential gets a case in `logged_secrets.rs`, which searches the log, the audit trail and ClickHouse for it; a key's networks are checked in `ip_allowlists.rs`.
- **Outbound requests.** Every address an admin, a provider or an outside client chooses goes through `crates/kaeso-upstream/src/guard.rs` (`GuardedResolver`, `check_literal`, `Reach::permits`), and redirects aren't followed. A new outbound feature gets tests like `custom_providers.rs`'s for names that resolve to private addresses, private IPv4 written as IPv6, and an address the instance stops allowing.
- **Untrusted input.** Bodies have size limits, read timeouts and capped decompression (`crates/kaeso-server/src/http/`). A new parser bounds depth, length and count, and never reserves memory for a count it was sent; a new decoder gets a fuzz target in `fuzz/` and a property test. Tests: `request_size.rs`, `compression.rs`, the codecs' `proptest`s.
- **Stores.** sqlx macros with bound parameters; a query that loads tenant data by a request's id names the organization or project in the same statement, such as `pg::credentials::get(org_id, id)`; ClickHouse binds values with `?` and writes only identifiers from Kaeso's own enums.
- **Console, UI library, docs.** Untrusted text renders as React text, Markdown only through the library's `Markdown` with links through `safeHref`, never `dangerouslySetInnerHTML` or `innerHTML`; tokens in links travel in the fragment; browser storage holds only what [console rule 3](apps/console/AGENTS.md#rules) lists. The console's content security policy is in `deploy/console/Caddyfile`, the sites' from `scripts/csp.mjs`.
- **Apps.** A bridge message that steers the app needs the instance's own origin in the main frame (`ShellMessage.needsInstanceOrigin`, `ShellMessage::needs_instance_origin`); what the app hands a page, such as its version, the update choice or a sign-in code, goes only to the instance's own origin; navigation is decided in one place (`NavigationPolicy`, `policy.rs`). Tests: `ShellMessageTests` and `policy.rs`'s own.
- **The `kaeso` command.** Sign-ins live in the system's credential store (`crates/kaeso-cli/src/credentials.rs`), never in `instances.json` or output; a download goes over `https` only, checks every redirect, caps what it reads, and runs only once its SHA-256 and signature check (`crates/kaeso-cli/src/upgrade.rs`).
- **Images and deployment.** Containers keep INV-17 of `SECURITY_MODEL.md`: not root, a read-only root file system, every capability dropped, stores only on internal networks, with only the exceptions it names. A new service or setting in `deploy/` keeps that, in Compose and the Helm chart alike, and the [install and Kubernetes tests](https://docs.kaeso.app/development/testing#install-test) cover it.
- **Workflows.** `permissions` at the top grant nothing (`{}`), and each job asks only for what it needs, with the reason beside every grant beyond `contents: read`; actions pinned by commit SHA; `persist-credentials: false` except in the release jobs that push; event values reach `run:` only through `env:`; no `pull_request_target`. `actionlint` and `zizmor .github/workflows` pass.
- **Dependencies.** Exact versions (rule 2), a one-line reason (rule 5) and an MIT-compatible license (rule 7). Install scripts run only for packages under `allowBuilds` in `pnpm-workspace.yaml`. An override or an ignored advisory says why and when it goes, beside it in `pnpm-workspace.yaml`, `deny.toml` or `osv-scanner.toml`; an ignored advisory's reason ends with `Look again by YYYY-MM-DD.`, and `deny.toml`, `osv-scanner.toml` and `.cargo/audit.toml` ignore the same advisories (`scripts/advisories.test.mjs`).

## Rules

1. **Comments only where the code can't say why.** Names, types, small functions and tests explain what code does, and the documentation explains how to use it. Write a comment only when a careful reader would otherwise get the code wrong, and give the reason, not a description:
   - a workaround for a bug in a dependency, a browser or a provider, with a link to the issue or the provider's documentation;
   - a security or safety invariant that the types can't hold, such as why a value must be checked before a lock is taken;
   - a non-obvious order, limit or constant and where it comes from: a specification, an RFC section or a provider's documented limit;
   - why the obvious alternative is wrong, when someone would otherwise "simplify" it back.

   Keep it to one or two lines next to the code it explains, and delete it when the reason goes away. Never comment what the next line does or restate a name, and never commit commented-out code, `TODO`/`FIXME`/`XXX`/`HACK` notes (open an issue instead), change history, authorship or section banners. Doc comments (`///`, `//!`, JSDoc) belong on the public API of the published crates `kaeso-kpp` and `kaeso-codecs` and the packages `@logicplanes/kaeso-ui` and `@logicplanes/kaeso-tokens`, where they become the reference people read; everywhere else the rule above applies. Configuration files follow the same rule: a `#` line for a pinned version, a permission or a value whose reason isn't visible. Code blocks in Markdown pages never contain comments; explain a command in the sentence before it. Review decides whether a comment is needed; the **Repository checks** CI job refuses `TODO`, `FIXME`, `XXX` and `HACK` notes and comments in Markdown code blocks.

2. **pnpm only** for JavaScript: never npm, npx or yarn; `pnpm dlx` runs a one-off tool. Add a dependency at an exact version with `pnpm --filter <package> add --save-exact <name>`. **Cargo** for Rust. Lockfiles change only through their tool.
3. **Every visible word in English, German and Simplified Chinese**: interfaces, emails, error messages and documentation pages. [Translations](https://docs.kaeso.app/development/translations) has the rules and the glossary.
4. **Tests for every change**, asserting on what a person or an app sees, deterministic (injectable clocks, no sleeps). Coverage gates in `.cargo/config.toml` and every `vitest.config.ts` are never lowered; raise them when coverage rises.
5. **Change everything a change touches, in the same pull request**: the console with the Platform API and `openapi.json`, `packages/ui` when an app needs a component, the pages in `apps/docs/content` when people will notice. A new dependency needs an MIT-compatible license and a one-line reason in the pull request's description ([add a dependency](https://docs.kaeso.app/development/contributing#add-a-dependency)).
6. **Documentation lives only in `apps/docs/content`**, in all three languages. No `docs/` folders elsewhere. Every diagram of a system, an architecture, a request or data flow, a sequence, a state or a lifecycle is a Mermaid block that the docs build draws; never ASCII or box-drawing art, never a screenshot or an image of a diagram. The content check fails on a code block that draws one.
7. **MIT-compatible dependencies only**, checked by `cargo deny` and `pnpm licenses:check`.
8. **Never commit secrets or personal data.** Kaeso itself is `kaeso.example.com`, its keys `sk-kso-…` and the reader or owner `owner@example.com`; anything else, such as an identity provider, an SMTP server or the showcase's teams, takes another name under the reserved `example.com` or `.example` domains (RFC 2606), never a real host, key or person.
   The same holds for pull requests, issues, comments, review replies and commit messages: they never name or describe the installs, servers, addresses or paths a change was tested on, the provider accounts behind it (their keys, plans, credits or quotas) or usage numbers from them. Write "a live install" or "a test server" and describe what the provider does, not what an account has.
9. **No leftovers when something changes.** Rename or remove a name, page, heading, route, setting, field or message everywhere in the same change: code, tests, translations and every page in all three languages. Never keep the old name, an anchor, an alias, a redirect or a compatibility path for it; the docs and the interface always describe Kaeso as it is now.
10. **Other products by the name they have now.** When a product Kaeso works with is renamed, every word people read uses the new name, with the old one beside it at its first mention on a page and in titles and descriptions: Cursor is "Grok Build (formerly Cursor)", „Grok Build (früher Cursor)“, “Grok Build（原 Cursor）”, and after that Grok Build; its terminal app is the Grok Build TUI. Identifiers the product still uses keep the old word (`cursor://` links, `.cursor/mcp.json`, `.cursor-plugin/`, `plugins/kaeso-cursor`), and so do Kaeso's stored values, API fields and the source kind `grok`. Released changelog entries stay as written. `scripts/product-names.test.mjs` fails on a sentence that names the old product alone; [renamed products](https://docs.kaeso.app/development/translations#renamed-products) lists each rename.
11. **The smallest change that fully solves the problem.** Fix the cause, and the same mistake wherever else it occurs; no unrelated refactors, speculative options, dead code or unused exports (`pnpm knip`).
12. **Errors say what to do next**, in the reader's language: the gateway's [error copy](crates/AGENTS.md#error-copy), the library's [writing rules](packages/ui/foundations/writing.md). A hint, a placeholder or a description promises only what the code does.

## Pull requests

- **The title is the changelog's line**: one sentence that says what changed for people who use, run or build on Kaeso, such as "Keep dialogs centered and resize them smoothly when their content changes".
- **The body follows the template** (`.github/pull_request_template.md`): **What people notice** first, then why; **Security**, the answers above; **Testing**, the commands that ran and what they showed, what couldn't run and why, and the numbers for a hot path; **Pictures**.
- **A breaking change says so.** A change that makes people change their configuration, requests, code or upgrade steps (an API or configuration contract, a command's flag, a migration that can't be undone, a default that behaves differently) starts **What people notice** with "Breaking:" and what people must do, and gets the `breaking` label. Prefer an additive change.
- **Nothing internal and no other products.** Rule 8 holds for every word of a pull request. Name another product only where Kaeso integrates it: a provider, an app or an SDK it works with. No lines or trailers that credit a tool.

### Pictures

Every pull request that changes what people see, in the console, the UI library, the docs site, the apps or emails, carries a table of pictures before and after:

- light and dark;
- phone (390 × 844) and desktop (1440 × 900), and 1024 × 768, where the sidebar appears, when the layout changes there;
- English, and German and Simplified Chinese wherever words change or length matters;
- WebKit, the engine of the app for Mac, and Chromium too where layout or motion differs.

For the console, `pnpm shots` takes the whole set from the seeded stack (`pnpm stack:up`, `pnpm seed`) in one go. It builds the console from where the branch leaves `origin/dev` and from the checkout, shows both with the same data at `https://kaeso.example.com`, and writes the pictures with their table, `pictures.md`, to its output folder; it warns about pages wider than the window and errors the browser reports:

```sh
pnpm shots /orgs/{org}/projects/{project}/keys --languages en,de,zh-CN --browsers webkit,chromium
```

`--plan` takes a module that lists pages with a `prepare(page)` step, such as opening a dialog; `pnpm shots --help` lists the rest. A changed component's forced states are on the showcase's `/components/<slug>/states` page; an email's HTML is in its snapshot in `crates/kaeso-mail/src/snapshots/`, to open in a browser.

Look at every picture at full size before you push: alignment to the pixel, truncation and wrapping, focus rings, hover and pressed states, the empty, loading and error states, and the library's [design rules](packages/AGENTS.md#design-rules). Fix what looks off, then take the pictures again. Pictures show sample data only (rule 8). Put them where the pull request can show them, and pass that address as `--assets` so the table links them.

## Git and releases

- Branch from `dev` and open pull requests into `dev`, one change each; `dev` takes changes only through pull requests. A change that builds on an unmerged pull request goes on top of it as a stack with `gh stack` ([stacked pull requests](https://docs.kaeso.app/development/contributing#stack-dependent-pull-requests)). Never push to `prod`: the maintainer pushes `dev` there to make a release.
- Never create tags or releases and never publish crates, npm packages, images or sites: the maintainer runs the Release workflow and deploys the sites.
- Never edit `CHANGELOG.md` in a pull request: the Release workflow writes it, and the release notes, from the merged pull requests, their titles becoming its lines. The Labels workflow sets the `area: …` labels and `internal` from the changed files; a type label such as `added` or `fixed` chooses the section ([labels](https://docs.kaeso.app/development/releasing#labels)).
- Leave `apps/docs/lastmod.json`, `apps/showcase/lastmod.json` and `crates/kaeso-server/assets/mcp-stats.html` as they are on `dev`: only a release writes them ([the MCP view](https://docs.kaeso.app/development/releasing#the-mcp-view)), and CI refuses a pull request that does.
- Never write the current version by hand. Only a release changes it, with `node scripts/version.mjs set`; pages write `{{version}}`, code reads `package.json` or `env!("CARGO_PKG_VERSION")`. `node scripts/version.mjs check`, part of `pnpm test`, fails on a version anywhere else and names the file and line.
- Commit messages say what changed and why.

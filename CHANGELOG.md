# Changelog

All notable changes to Kaeso are documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.12.10] - 2027-01-02

Local installs gain opt-in access to model servers on your computer through the CLI and desktop apps; access stays off until you allow it. The gateway does less work on requests, replies, cache lookups and logging while keeping provider input, reply content and costs unchanged. Desktop service sign-ins use the default browser with updated apps and installs, and new request logs that omit media also remove files inside twice-encoded JSON strings.

**Contributors:** @dvnold

**Full changes:** [v0.12.9...v0.12.10](https://github.com/logicplanes/kaeso/compare/v0.12.9...v0.12.10)

### Added

- Desktop setup and existing-install menus offer opt-in access to this computer's servers, off for new setups; the confirmation warns that admins can reach every server there, including loopback-only listeners, which remain unreachable with Docker Engine on Linux. The choice is unavailable with a hand-edited `compose.override.yaml` or an older CLI lacking `local_servers`. With rootless Docker, the CLI verifies reachability first: a failed check changes nothing for an existing install or lets setup continue without access. The apps omit the setup switch there, and the install menu says Docker's own settings must allow access first. ([#2560](https://github.com/logicplanes/kaeso/pull/2560))

### Changed

- General interface components now come from Taso, pinned to 0.1.1; `@logicplanes/kaeso-ui` and `@logicplanes/kaeso-tokens` keep every existing name, and Overview's two small dials no longer briefly appear too small. Variant constants such as `KAESO_BUTTON_VARIANTS` are deprecated in favor of names such as `TASO_BUTTON_VARIANTS` in `@logicplanes/taso/button`, with the old names due to go in the next minor release; no app changes are known to be needed now. The public Kaeso UI site closes, Taso documents the general components, Kaeso-specific components are described in the package registry, and the guide to 0.12.0 moves to `packages/ui/MOVING.md`. ([#2554](https://github.com/logicplanes/kaeso/pull/2554))
- Dependencies move to react-query 5.108.10, Vite 8.4.6 with rolldown 1.6.0, and Vite's React plugin 6.4.0. Base UI and react-virtual stay on the versions Taso brings to avoid loading a second version, which put the documentation over its size limit; Dependabot leaves both alone. ([#2561](https://github.com/logicplanes/kaeso/pull/2561))
- Long conversations take less work because each provider try shares the decoded request and copies it only when a model-specific change is needed. Requests that need a change still copy once per try, and what providers receive stays unchanged, including across alias steps. Requests still count for the same amount of the memory limit; counting tokens for a stream without usage can still make a copy. ([#2573](https://github.com/logicplanes/kaeso/pull/2573))
- The gateway program is 6.3 MB smaller because it holds the bundled model catalogue once instead of twice. The catalogue's content and everything that reads it stay unchanged. The image build checks that the program contains exactly one copy. ([#2574](https://github.com/logicplanes/kaeso/pull/2574))
- Each thread reuses cache entries it has read within the last second for keys, models, limits and settings; the first lookup per entry per second remains full, so low-traffic gateways gain little. Expiry and invalidation still end reuse, key checks still run for every request, and existing revocation timings stay unchanged. Values read from Valkey or PostgreSQL before a concurrent change are no longer retained after it, and organization, project or server invalidation also drops provider keys, MCP connections and guardrails loaded during that change instead of letting them remain for up to 30 seconds. ([#2576](https://github.com/logicplanes/kaeso/pull/2576))

#### Gateway

- The gateway moves to mimalloc 3.7.3, which takes up to 3% fewer instructions per request, no more system calls and fewer page faults on large requests than 0.1.52. It asks the allocator once a minute to return memory that has been free for a few seconds. An idle gateway returns to its previous memory level within about three minutes of starting; until the first round, it holds about 38 MB more than before. ([#2537](https://github.com/logicplanes/kaeso/pull/2537))
- The gateway calculates a whole reply's price twice instead of four times, or five with request logs: once for the app and once from final usage for charges, logs and traces. Costs in replies, headers, logs, traces and budgets stay unchanged, and charges never come from the cost shown in the reply. Streams still calculate it twice without request logs and now twice instead of three times with them. ([#2563](https://github.com/logicplanes/kaeso/pull/2563))
- The gateway keeps metrics series for up to 2,048 combinations of route, status, provider and model instead of looking them up for every request. Further combinations still use their own labels through the previous lookup path. `/metrics` and log content stay unchanged, and the request ID is written as text once for both the log and the `kaeso-request-id` header. ([#2564](https://github.com/logicplanes/kaeso/pull/2564))
- Request logging skips the full media search when a preliminary check establishes that no string could contain a file, and writes a small request's reply from the original instead of a copy. Log content and masking stay unchanged; anything the preliminary check cannot rule out still gets the full search. ([#2566](https://github.com/logicplanes/kaeso/pull/2566))
- Writing request logs to ClickHouse takes less work by reading a table's column types once rather than looking them up for every value; stored content and value checks stay unchanged. If a column's type changes while Kaeso runs and ClickHouse refuses rows, Kaeso reads the columns again and writes waiting rows on the next try if the new type fits, instead of waiting for a restart. Rows that do not fit remain refused and waiting. ([#2567](https://github.com/logicplanes/kaeso/pull/2567))
- The gateway makes about a tenth fewer system calls for requests answered whole by handling one connection wake-up in the same turn rather than waking another thread. A second consecutive wake-up goes back to the runtime as before; streamed replies use as many system calls as before, within variation between rounds. App and provider content, limits, timeouts and request logs stay unchanged. ([#2577](https://github.com/logicplanes/kaeso/pull/2577))

#### KPP

- Messages and Chat Completions replies take less work to read and write by avoiding intermediate copies of their parts. Replies stay byte-for-byte unchanged. Every provider reply is still read whole and checked before it is passed on, and invalid replies get the same error. ([#2565](https://github.com/logicplanes/kaeso/pull/2565))

### Fixed

- The CLI adds opt-in access to this computer's servers for custom providers and MCP servers only, off by default; `kaeso local servers on` and `off` change it and restart a running gateway, while a hand-edited `compose.override.yaml` is left alone. Recognized local addresses get install-specific refusal guidance for custom providers, MCP servers, webhook guardrails and webhooks, and the console can apply a suggested provider address and detect settings again where offered. Outgoing-address checks and other refusal messages stay unchanged. ([#2557](https://github.com/logicplanes/kaeso/pull/2557))
- With updated apps, console and gateway, ChatGPT and MCP sign-ins open in the default browser, where passkeys and saved passwords work; ChatGPT still ends on a page that cannot load, whose address you paste into the dialog. MCP sign-in can finish after the browser signs in to the right Kaeso account, including by email link; only the person who started it can finish it. Grok, signing in to Kaeso itself and the browser console stay unchanged; older apps keep their in-app windows, while updated apps with older installs send external sign-ins to the browser but keep install-local sign-ins in the app. ([#2558](https://github.com/logicplanes/kaeso/pull/2558))

#### Gateway

- When ClickHouse is not reachable at startup, the gateway retries after 0.25 seconds and doubles the wait up to 5 seconds, so request logs begin sooner once ClickHouse answers. Warnings appear when the reason changes or a minute passes, with intervening attempts at `debug`. Migration failures for other reasons still log an error on every attempt and retry after 5 seconds. ([#2559](https://github.com/logicplanes/kaeso/pull/2559))
- Request logs configured to omit media now replace files inside twice-encoded JSON strings with their media type and size, rather than retaining them whole or in part. This applies only to new requests; existing logs stay unchanged until their retention ends. Log access does not change, and no new data is stored. ([#2570](https://github.com/logicplanes/kaeso/pull/2570))

#### Console

- The organization and account menus in the sidebar open on the first press, including immediately after the console appears while their code is still loading. Keyboard presses and mouse clicks are kept until the menus are ready instead of sometimes being lost. ([#2569](https://github.com/logicplanes/kaeso/pull/2569))

## [0.12.9] - 2027-01-02

Single sign-on asks for a fresh sign-in after sign-out and rejects an answer for someone other than the address entered; on shared computers, sign out at the provider too when it never asks again, as with Google. Names supplied by an organization's identity provider or directory cannot be changed in Kaeso and are taken over at every single sign-on and every SCIM change. Members with own-key permissions gain access to their project's API keys page, while people with View all keys keep the same page. The console keeps a page-shaped loading outline across phone, tablet and desktop screens.

**Contributors:** @dvnold, @river-bank (first contribution)

**Full changes:** [v0.12.8...v0.12.9](https://github.com/logicplanes/kaeso/compare/v0.12.8...v0.12.9)

### Changed

- The console keeps one outline in the shape of the coming page from the first moment until it is ready, on phones, tablets and desktops in light and dark; a person who isn't signed in doesn't see a page's outline before sign-in is known. Code for menus, search and other later interactions waits until the first page is ready, five seconds pass or someone interacts. Models rows still come 40 px lower than outlined when narrow filters wrap to two lines, and a release banner still moves the board down the first time it appears. ([#2519](https://github.com/logicplanes/kaeso/pull/2519))

#### Documentation

- The `README.md` shows routes, current Analytics and the Kaeso app, and presents ways to start on a server, a platform or your own computer. It removes the chart of Kaeso's own versions; those runs remain on the benchmarks page. ([#2556](https://github.com/logicplanes/kaeso/pull/2556))

### Fixed

- Members with Create own keys or Manage own keys can open the project's API keys page and see their own keys in that project. Without View all keys, the list is headed Your keys and omits the owner column, owner filter and identity provider tokens; the gateway still refuses the project's full key list. The page is unchanged for people with View all keys, and gateway routes, rights and checks are unchanged. ([#2555](https://github.com/logicplanes/kaeso/pull/2555))

### Security

- After a sign-out, single sign-on asks the identity provider to sign the person in again, with `prompt=login` and `max_age=0` over OpenID Connect and `ForceAuthn` over SAML, and an answer for another person than the address entered signs nobody in. Before, the next person at a shared computer could be signed in to the previous person's account through the provider's continuing session; some providers, Google among them, never ask again, so there only the address entered is signed in and you should sign out at the provider too on a shared computer. Linking an account asks for a new sign-in as well. ([GHSA-f23h-fwfp-x2j3](https://github.com/logicplanes/kaeso/security/advisories/GHSA-f23h-fwfp-x2j3))
- A name that an organization's identity provider or directory supplies for an account it manages can't be changed in Kaeso, and is taken over at every single sign-on and every change over SCIM. `GET /platform/v1/me` says so in `name_managed`, and `PATCH /platform/v1/me` refuses another name with `permission_denied`. People with the same name have their address beside it in Analytics, the list of API keys and the audit log. One migration adds two columns.

## [0.12.8] - 2027-01-01

Analytics lists and exports name every group within response limits, and filters offer every value for the selected period. Grok 5 requests covered by the output limit reserve the requested amount for budgets and token rates, while requests with provider-run tools, files or provider-kept conversations retain the model limit. The Kaeso app's console gains update controls for local installs without an updater; existing installs need one update through the app's instance list or `kaeso update` first.

**Contributors:** @dvnold

**Full changes:** [v0.12.7...v0.12.8](https://github.com/logicplanes/kaeso/compare/v0.12.7...v0.12.8)

### Changed

- Analytics lists, opened groups and exports, including exports from tiles, name every group, while tiles still keep small groups together; filters offer every value for the period with search, and cost and Change columns no longer cut off text. `usage/split` accepts `top` and `then_top` up to 500 instead of 20 and 12; `also` includes a named group, however small, as one of `top`. `other` remains beyond 500 groups or the 50,000 steps per answer (500 groups over 100 days, or 125 over 400 days), and access stays limited to the caller's organization or project. ([#2549](https://github.com/logicplanes/kaeso/pull/2549))
- Announcements stay open and unseen until Close, Next or Escape, rather than closing when you press outside or follow their button. The button opens its page in a separate tab, leaving the announcement open when you return. Closing the tab instead still shows the announcement next time, and What's new in Kaeso closes as before. ([#2551](https://github.com/logicplanes/kaeso/pull/2551))
- Six Rust packages move to newer versions: `tokio` 1.55.1, `uuid` 1.30.1, `thiserror` 2.0.30, `rustix` 1.1.7, `zip` 9.10.1 and `keyring-core` 1.1.1. There is no user-visible change. ([#2536](https://github.com/logicplanes/kaeso/pull/2536))
- Evaluations check answers against schemas with `jsonschema` 0.67.0 instead of 0.66.1. Patterns containing an escaped surrogate in a character class no longer match the wrong characters; the usual case is unchanged. ([#2538](https://github.com/logicplanes/kaeso/pull/2538))
- Fourteen JavaScript packages move to newer minor or patch versions, with no user-visible or security change. Vite, `@vitejs/plugin-react`, `@base-ui/react` and `shiki` stay at their existing versions. ([#2539](https://github.com/logicplanes/kaeso/pull/2539))

#### Documentation

- The `README.md` and Performance page show the 1 January 2027 benchmark of Kaeso 0.12.7 beside seven other gateways, listing every measure where others lead in every round. Agentgateway 1.9.0 leads at full load with 8,841 requests per second to Kaeso's 8,407 on two cores. The 0.12.2 results remain available, and benchmark and release guidance now says a stable release can be measured against its predecessor, rather than that every one is. ([#2552](https://github.com/logicplanes/kaeso/pull/2552))

#### Self-hosting

- New installs and updates run the newest patch of the ClickHouse long-term version Kaeso uses across the Compose package, Helm chart and Coolify, Dokploy and CapRover templates. Updating restarts ClickHouse once; its data stays unchanged. ([#2535](https://github.com/logicplanes/kaeso/pull/2535))
- Gateway and updater builds use a refreshed Rust 1.100.1 build image with Debian updates. Rust stays at 1.100.1, and the image the finished programs run in is unchanged. ([#2542](https://github.com/logicplanes/kaeso/pull/2542))

### Fixed

- Budgets and token rates reserve the requested output limit for Grok 5, which counts reasoning in that limit, instead of reserving 128,000 tokens for every request. Requests with a tool SpaceX runs or a file, and conversations SpaceX keeps, still reserve the model's own limit because the request limit does not apply; older Grok models and every other provider are unchanged. ([#2550](https://github.com/logicplanes/kaeso/pull/2550))
- For an install running on this computer without an updater, the Kaeso app's Updates page offers Update now and automatic or manual updates, keeping the choice in sync with the app's instance list; in a browser, it points to `kaeso update` and omits the update window and history. Installs from before this release need one update through the app's instance list or `kaeso update` before their console knows; Linux installs with an updater keep it, its window and its history. `GET /platform/v1/instance/updates` reports `local` in `installed_with` for such local installs, and `KAESO_UPDATES_INSTALLED_WITH` accepts `local`. ([#2553](https://github.com/logicplanes/kaeso/pull/2553))

#### Console

- Pressing the account picture or organization while the console's menu code is still loading opens the menu once the code is ready and the press has ended, instead of closing it again on release. A press that leaves the button before it ends opens nothing. ([#2548](https://github.com/logicplanes/kaeso/pull/2548))

## [0.12.7] - 2027-01-01

Usage journal batching now counts time spent waiting behind a previous write, and operators can track successful sync latency. ChatGPT limit errors say the plan has reached a usage limit or Kaeso has used up its share, and a Business member limit is no longer treated as a rate limit that passes within minutes. An earlier provider sign-in no longer closes the key form after you switch methods, and table checkboxes select the right row after a removal.

**Contributors:** @dvnold

**Full changes:** [v0.12.6...v0.12.7](https://github.com/logicplanes/kaeso/compare/v0.12.6...v0.12.7)

### Changed

- What adds requests to a dataset now shows the dataset icon in the bar of Request logs, in that page's menu on a phone, and on the button at the top of a request. New datasets and items keep the plus icon, and uploads keep the arrow. ([#2517](https://github.com/logicplanes/kaeso/pull/2517))
- Builds now use the published `openidconnect` 4.1.1 release instead of a Git patch, removing its source exception. Providers and the sign-in flow stay unchanged, and the dependency still uses `rsa` 0.10. ([#2523](https://github.com/logicplanes/kaeso/pull/2523))

#### Console

- The console ships smaller route preload lists in its entry script. File names, fallback stylesheets and stylesheet order stay unchanged. ([#2524](https://github.com/logicplanes/kaeso/pull/2524))

### Fixed

- Usage journal batching now counts time spent waiting behind the previous write toward the batching interval, so usage already waiting does not add another 50 ms delay. Operators can track successful sync latency with `kaeso_usage_journal_sync_seconds`, and the configuration, architecture, Kubernetes, upgrade and monitoring guides in all three languages explain what can be recovered after an abrupt stop; a slow disk or an unavailable database can extend the time at risk. The journal format, locks, sync calls, replay and transaction IDs stay unchanged. ([#2525](https://github.com/logicplanes/kaeso/pull/2525))
- ChatGPT limit errors now say the plan has reached a usage limit or Kaeso has used up its share, and point to ChatGPT's usage settings to check the reset or change the share. For limits Kaeso already knew, only the words change: status, error code, `Retry-After` and the wait in alias routes stay as they are; as before, requests move to the project's next key at either limit, and a request log written before the update keeps the old sentence, which the console shows in English. A ChatGPT Business member limit set by a workspace admin, which Kaeso took for a rate limit that passes within minutes, now gets the same message, tells apps not to retry, and treats the account like any other at its plan's limit. ([#2533](https://github.com/logicplanes/kaeso/pull/2533))

#### Console

- Switching to an API key while a device check is in flight keeps the form and its current inputs open when the old check succeeds; closing the dialog while a browser sign-in starts also closes its blank tab, which a late reply cannot navigate. Only the active attempt can advance this dialog: a declined code stays ended when an overlapping check reports an outage, and completing a previous ChatGPT save no longer closes a second sign-in. A completed credential still refreshes the list, and closing a form does not revoke a credential already saved on the server. ([#2526](https://github.com/logicplanes/kaeso/pull/2526))
- The console uses precise Platform API error types to keep messages for recent sign-in, a different sign-in method, an organization scheduled for deletion and a session the gateway cannot stop translated when English wording changes. Older responses and errors with several meanings still use the existing translation rules; English and the original diagnostic message stay unchanged. ([#2527](https://github.com/logicplanes/kaeso/pull/2527))

#### UI library

- Table checkboxes select the right row after a row is removed from a table with positional IDs, and update their disabled state when a row's eligibility changes. When a page clears the selection, Shift and the arrows start at the focused row; passing back an equal selection as a new object still lets a range shrink. Selection still respects the table's row predicate, and the public component API is unchanged. ([#2529](https://github.com/logicplanes/kaeso/pull/2529))

## [0.12.6] - 2027-01-01

### Changed

- An empty list shows its page's icon, what is missing and the button that adds the first, without faint rows ([#2512](https://github.com/logicplanes/kaeso/pull/2512))
- Dependencies updated ([#2520](https://github.com/logicplanes/kaeso/pull/2520))

#### Gateway

- A stream's first bytes no longer wait for a second task to start ([#2463](https://github.com/logicplanes/kaeso/pull/2463))

#### UI library

- The request log and the Playground have their former icons back ([#2516](https://github.com/logicplanes/kaeso/pull/2516))

### Fixed

- Encrypted reasoning goes back only to the provider it came from ([#2508](https://github.com/logicplanes/kaeso/pull/2508))
- Settings of Codex that a model can't take no longer stop the request ([#2515](https://github.com/logicplanes/kaeso/pull/2515))
- While single sign-on is required, disconnecting the identity provider says to turn that off first ([#2518](https://github.com/logicplanes/kaeso/pull/2518))

## [0.12.5] - 2026-12-31

### Added

- The gateway reads what Kaeso's maintainers announce, checks both signatures itself and keeps it for each person once; a switch turns it off ([#2483](https://github.com/logicplanes/kaeso/pull/2483))
- News from Kaeso's maintainers shows once to each person, as a window when they open the console or an app, and one switch turns it off for everyone ([#2500](https://github.com/logicplanes/kaeso/pull/2500))
- One request to the Platform API says how the day is going in every organization you belong to ([#2505](https://github.com/logicplanes/kaeso/pull/2505))

### Changed

- A new crate, kaeso-file, reads and checks one file with everything a gateway serves ([#2495](https://github.com/logicplanes/kaeso/pull/2495))
- A gateway with little to do keeps about four PostgreSQL connections open instead of up to twenty and more ([#2497](https://github.com/logicplanes/kaeso/pull/2497))
- Sessions and the audit log name the device an app runs on, and a sign-in from an app starts with the email address typed there ([#2506](https://github.com/logicplanes/kaeso/pull/2506))
- The request log and the Playground have icons of their own shape, so they are told apart at a glance ([#2511](https://github.com/logicplanes/kaeso/pull/2511))

#### Gateway

- In the gateway's code, what a request reads of keys, models and settings goes through one trait, Reads ([#2503](https://github.com/logicplanes/kaeso/pull/2503))

#### Documentation

- The docs say what an announcement from Kaeso is, how the gateway checks it and how to turn it off ([#2502](https://github.com/logicplanes/kaeso/pull/2502))

### Fixed

- A Codex thread also goes on with any other model after a compaction, a tool search, a generated image or an encrypted message between agents ([#2491](https://github.com/logicplanes/kaeso/pull/2491))
- Thousands of apps can connect to a gateway at the same moment and none waits seconds for its turn: 4,096 connections may wait instead of 128 ([#2493](https://github.com/logicplanes/kaeso/pull/2493))
- An app that doesn't stream gets the reply OpenAI ends its stream with, on a key that is a ChatGPT account ([#2496](https://github.com/logicplanes/kaeso/pull/2496))
- Kaeso passes on what OpenAI needs to find a Codex conversation in a ChatGPT account's prompt cache ([#2499](https://github.com/logicplanes/kaeso/pull/2499))
- A Codex that knows Kaeso under the name OpenAI goes on with every model ([#2507](https://github.com/logicplanes/kaeso/pull/2507))
- The README's logo, charts and buttons follow the theme GitHub shows, not only the device's ([#2513](https://github.com/logicplanes/kaeso/pull/2513))
- Codex's persistent mode works with every model of the catalogue ([#2514](https://github.com/logicplanes/kaeso/pull/2514))

#### Gateway

- After PostgreSQL's server vanished, requests for a key or project it was just loading answer again after a few seconds instead of waiting for good ([#2494](https://github.com/logicplanes/kaeso/pull/2494))

#### Console

- On a slow computer or connection, the page you leave stays until the next one or its outline is there, and no empty page stands between them ([#2510](https://github.com/logicplanes/kaeso/pull/2510))

## [0.12.4] - 2026-12-31

### Changed

- A release opens its console's pages with the gateways of the last three releases, as an update shows them, and names those that break ([#2488](https://github.com/logicplanes/kaeso/pull/2488))

#### Gateway

- An install in a time zone of its own no longer reads all its usage by day each minute ([#2489](https://github.com/logicplanes/kaeso/pull/2489))

#### Documentation

- The documentation says how a coding agent with a terminal can use the kaeso command, and what to keep in your own hands ([#2481](https://github.com/logicplanes/kaeso/pull/2481))

### Fixed

- A SpaceX account out of credit is told apart from a missing permission, and Codex shows a refused provider key at once instead of reconnecting five times ([#2478](https://github.com/logicplanes/kaeso/pull/2478))
- Codex's subagents work on a ChatGPT account, and a session with them no longer ends in an empty answer on Kimi ([#2479](https://github.com/logicplanes/kaeso/pull/2479))
- A key's own limits go when the key is archived, by hand or with its project, service account or member ([#2486](https://github.com/logicplanes/kaeso/pull/2486))
- In time zones half an hour or a quarter off, such as India's and Nepal's, the request log's bars count each request on its own day and in its own hour ([#2490](https://github.com/logicplanes/kaeso/pull/2490))
- A Codex conversation that began on a GPT model goes on with any other model ([#2492](https://github.com/logicplanes/kaeso/pull/2492))

#### Console

- The search opens for a press made while an older request for its code still fails, after a lost connection came back ([#2480](https://github.com/logicplanes/kaeso/pull/2480))
- Overview, Analytics and printed shared pages open in a browser that doesn't know the install's time zone yet ([#2484](https://github.com/logicplanes/kaeso/pull/2484))
- Overview left open into the day the clocks go back draws every hour of its dial without a reload ([#2485](https://github.com/logicplanes/kaeso/pull/2485))

#### CLI

- With an instance of 0.12.2 or older, the kaeso command makes keys that end on a date again, and says that the day is one of UTC there ([#2482](https://github.com/logicplanes/kaeso/pull/2482))

## [0.12.3] - 2026-12-31

This release makes many self-hosted updates non-disruptive: eligible gateways hand over to a healthy replacement, and unchanged Caddy containers stay running. Recent usage reporting across the console and `kaeso` command now follows the install's time zone, while PostgreSQL outages produce consistent retry guidance, buffer request logs and avoid inviting duplicate paid jobs. Codex receives stream failures it can display, and the gateway also reduces per-request and journaling work.

**Contributors:** @dvnold

**Full changes:** [v0.12.2...v0.12.3](https://github.com/logicplanes/kaeso/compare/v0.12.2...v0.12.3)

### Changed

#### Gateway

- Analytics, Overview's month and shared pages now count hours, days, weeks and months in the install's time zone, including 23- and 25-hour days; provider-key failures, source activity, retiring-model usage and the MCP usage tool follow the same days. Days older than three months remain UTC, and after an update or zone change all pages keep showing UTC days until background recounting finishes, with progress on Instance › System. An install in UTC stores nothing extra, and `usage_daily` remains unchanged. ([#2458](https://github.com/logicplanes/kaeso/pull/2458))
- Streams prepare the app channel, log assembly, format encoder and response headers as soon as the provider accepts a request, rather than after its first event, so the first token can arrive sooner. `message_start` still waits for the first output so retries and fallbacks remain invisible, and `Server-Timing` values keep their previous meaning. ([#2462](https://github.com/logicplanes/kaeso/pull/2462))
- A busy gateway now combines usage for the same key and model and writes one journal line every 50 milliseconds instead of one line per request. Write and split-part ids stay stable across 0.12.2 and this version, and the journal format, crash recovery and 50-millisecond loss bound are unchanged. ([#2464](https://github.com/logicplanes/kaeso/pull/2464))
- Per-request gateway work is lower: five route layers are now one, in the same order, and the request-log media scan avoids repeated string and base64 work. Security and response headers, web-app rules, body time limits, and exactly what media is omitted or retained in logs are unchanged. ([#2466](https://github.com/logicplanes/kaeso/pull/2466), [#2472](https://github.com/logicplanes/kaeso/pull/2472))

#### Console

- The account menu no longer duplicates Settings; the sidebar gear, search and `g s` still open it, while Send feedback, Switch and Sign out remain. Screen readers now describe the menu button as "Sign out and more". ([#2443](https://github.com/logicplanes/kaeso/pull/2443))
- Settings › Agents now links to the installation documentation beneath the `kaeso login` line, so people without the command can find how to get it. ([#2445](https://github.com/logicplanes/kaeso/pull/2445))
- Settings › About is now a single page that fits the window, with the version and release notes, license, documentation and source links. Report a problem shows the version, installation method for instance admins and browser before opening a prefilled report or copying the details; release changes and update status remain on Updates. ([#2446](https://github.com/logicplanes/kaeso/pull/2446))

#### CLI

- In the `kaeso` command, `today`, `yesterday` and explicit dates now follow the install's time zone for usage, request and audit time ranges, and key expiry, including days with skipped midnight or 23 hours. With earlier instance versions, usage and key expiry keep UTC days, and an instance on UTC is queried as before. ([#2459](https://github.com/logicplanes/kaeso/pull/2459))

#### Documentation

- The `README` recording now tours the whole console at a steadier pace with larger text and provider logos, in light and dark versions; older `README` files that reference the same assets show it too. Contributor tooling can regenerate both recordings from the sample stack. ([#2439](https://github.com/logicplanes/kaeso/pull/2439))
- The `README` and Performance page now publish the 0.12.2 benchmark against seven other gateways, including Agentgateway and GoModel, with settings and earlier runs linked. They report Kaeso level with Agentgateway at full load and explicitly cover where other gateways deliver first tokens sooner or use less memory, plus comparisons with 0.10.7 and 0.8.0. ([#2448](https://github.com/logicplanes/kaeso/pull/2448))
- The Platform API reference and Overview MCP tool now describe `month` as days in the instance's time zone rather than UTC. The Chinese shared-usage wording and the account term in the Chinese problem-report dialog were also corrected; no behavior changes. ([#2468](https://github.com/logicplanes/kaeso/pull/2468))

#### Self-hosting

- A stop now gives Realtime sessions the same `KAESO_SHUTDOWN_GRACE` period as open requests instead of ending them with the last HTTP request. A gateway sent `SIGUSR1` stops taking new connections and lets open requests, streams and Realtime sessions finish for up to 10 minutes; the updater sends it once a new gateway beside the old one is healthy, and `SIGTERM` still starts the usual shutdown. ([#2453](https://github.com/logicplanes/kaeso/pull/2453))
- Updates that change neither the databases nor `compose.yaml` now start the new gateway beside the old one, which finishes open requests, streams and Realtime sessions for up to 10 minutes once the new gateway is healthy. Database migrations can use the same path when the signed `runs_beside` result covers the running version; otherwise, and for published ports or fixed addresses, the old gateway still stops first. The console remains briefly unavailable, and the new behavior takes effect from the second update with this updater. ([#2454](https://github.com/logicplanes/kaeso/pull/2454), [#2455](https://github.com/logicplanes/kaeso/pull/2455))

### Fixed

#### Gateway

- During a PostgreSQL outage, OpenAI, Gemini, Cohere and ElevenLabs formats now return 503 with `Retry-After: 5`, while Anthropic and System One return 529 with the same header, across request-related reads. If a provider has already started a video, image or batch that Kaeso cannot record, the response now carries `x-should-retry: false` and warns that retrying starts and costs another job; completed images and batches are still returned and recorded at the next look. No previously refused request is admitted. ([#2449](https://github.com/logicplanes/kaeso/pull/2449))
- A request-log row for a request that ends while PostgreSQL is unavailable now waits and is written after it returns, rather than being dropped immediately. Rows wait within the existing `KAESO_LOGS_BUFFER_SIZE` memory buffer while project logging settings are re-read every 2 seconds, so content is never written under guessed settings; when the buffer is full, these waiting rows are dropped first, and shutdown writes what it can. ([#2450](https://github.com/logicplanes/kaeso/pull/2450))
- Instance › System and the gateway startup log now warn when Valkey has a memory limit and uses at least 95% of it, explaining that a full Valkey makes hard-budget requests fail with 503, or 529 in the Anthropic format, and other limits stop holding. `/readyz` deliberately remains unchanged so a load balancer does not remove every gateway sharing that Valkey; an evicting policy is still named first. ([#2451](https://github.com/logicplanes/kaeso/pull/2451))
- Overview's today, key end dates, whole-day log deletion and `kaeso usage today` now follow the install's time zone, including 23- and 25-hour days, and budget emails use the budget's own zone. Provider-key webhook timestamps are now true instants rather than zone-local times marked as UTC. The Platform API adds zone and day bounds to `overview`, `time_zone` to shared-page responses, and optional `time_zone` to new-key `expires_on`, whose default remains UTC. ([#2456](https://github.com/logicplanes/kaeso/pull/2456))
- A usage journal whose last line was truncated by a kill or power loss now loses only that unconfirmed line, rather than up to ten seconds of safely written usage. A failed append caused by a full disk is rolled back so the next line cannot begin inside it; a damaged line with later lines after it still leaves the file preserved and reported as damaged. ([#2461](https://github.com/logicplanes/kaeso/pull/2461))

#### KPP

- When a provider refuses an OpenAI Responses request after its stream begins, Kaeso now inspects up to 4 MiB before the first output, up from 64 KiB, and follows `error` with `response.failed`, so Codex can show the failure instead of sending five more requests. Codex terminal and desktop user agents are recognized for limit responses and request-log sessions; retryable overloads and broken connections can still reconnect. Chat Completions, Anthropic and Gemini streams are unchanged; healthy Responses streams start as before, except that pre-output events over 64 KiB now send `response.created` with the first output. ([#2477](https://github.com/logicplanes/kaeso/pull/2477))

#### Console

- Back in Analytics now closes the open tile, held day or list change before leaving the page, and changing the measure immediately after opening a project no longer closes it. First-day charts scale to small usage, empty days have no misleading line, and empty Overview and Analytics states give accurate guidance; requests that no key paid for are labelled "No provider key". Updates also names the install's time zone when it differs from the reader's, and the phone layout keeps navigation at the page edge. ([#2437](https://github.com/logicplanes/kaeso/pull/2437), [#2457](https://github.com/logicplanes/kaeso/pull/2457))
- Settings pages now share a consistent first line, card spacing and meaningful headings, with section actions aligned on computers and still wrapping on phones. Empty pages use one card that explains what belongs there and supplies the add action, filters use a consistent layout, and Security and project Settings no longer flash blank while loading. "Checked" timestamps on Updates and About no longer appear in the future when the server clock is ahead. ([#2447](https://github.com/logicplanes/kaeso/pull/2447))
- Analytics now holds a pressed hour in zones offset by 30 or 45 minutes. Where clocks skip midnight, the affected day begins at its actual first moment rather than 23:00 the previous day, correcting the request log, day-based prices, key expiry and log deletion there; every other zone and day stays as before. ([#2470](https://github.com/logicplanes/kaeso/pull/2470))
- On phones, Overview's "more projects" or "more models" link is now 44 px high instead of 36 px, making it finger-sized like the equivalent Analytics link. Desktop remains 36 px. ([#2474](https://github.com/logicplanes/kaeso/pull/2474))

#### UI library

- Leaving an organization is now a clearly labelled final row on its Memberships card, explaining what leaving means or, for the only owner, why it is not yet possible; confirmation and the endpoint are unchanged. In the shared section header, actions are now vertically centered beside a heading and description, including Edit rules, Change price and Edit overrides, while narrow phone layouts still place them below. ([#2444](https://github.com/logicplanes/kaeso/pull/2444))
- Table rows, sorting headings and selection checkboxes now keep their elements when a table redraws, so a press still counts if new data arrives between button-down and button-up. Columns that provide their own components behave as before. ([#2471](https://github.com/logicplanes/kaeso/pull/2471))

#### Self-hosting

- An update that changes neither Caddy nor `compose.yaml` now leaves Caddy running after "Updated", keeping Kaeso reachable and open streams intact. A missing or different `app.kaeso.caddy` label, or an unhealthy Caddy, still replaces it; the first update to a release with this change also replaces it because the running container has no label. ([#2442](https://github.com/logicplanes/kaeso/pull/2442))
- Release tooling only: the arm64 build used to record the gateway profile links again by placing linker stubs more frequently, and builds now report how much of the architecture's branch range the code uses. Released gateway flags, linker and runtime behavior are unchanged. ([#2467](https://github.com/logicplanes/kaeso/pull/2467))

### Security

- The test tools now use `ws` 8.23.4, closing two advisories involving fragmented messages that block the event loop and compressed messages that continue decompressing beyond the size limit. It is only a development dependency of the test browser and sample-data tooling, never ships with Kaeso, and changes nothing in use. ([#2476](https://github.com/logicplanes/kaeso/pull/2476))

## [0.12.2] - 2026-12-30

### Changed

- The security policy says when Kaeso publishes a security advisory, and what happens with every other problem ([#2433](https://github.com/logicplanes/kaeso/pull/2433))
- Dependencies updated ([#2423](https://github.com/logicplanes/kaeso/pull/2423), [#2431](https://github.com/logicplanes/kaeso/pull/2431), [#2438](https://github.com/logicplanes/kaeso/pull/2438))

#### Documentation

- The README and the documentation say how to install the kaeso command alone, with Homebrew too, and how to remove it again ([#2440](https://github.com/logicplanes/kaeso/pull/2440))

### Fixed

- Links that are too long for their column or table cell are cut off there again instead of running over what stands beside them ([#2434](https://github.com/logicplanes/kaeso/pull/2434))
- A name or hint no longer pops up by itself after a menu, a list or a window closes: it comes when you point at something or walk to it with the keyboard ([#2435](https://github.com/logicplanes/kaeso/pull/2435))
- Analytics as a list keeps each row once and its figures under their heads, however quickly you switch ([#2436](https://github.com/logicplanes/kaeso/pull/2436))
- Recordings and pictures sent as uploads are accepted again: 0.12.1 refused many of them with "The body nests more than 127 levels deep" ([#2441](https://github.com/logicplanes/kaeso/pull/2441))

#### Desktop

- After a sign-in the app for Mac takes the address off the title bar for good, where it sometimes stayed, invisible, until the page's next change ([#2432](https://github.com/logicplanes/kaeso/pull/2432))

## [0.12.1] - 2026-12-29

Kaeso 0.12.1 lets one custom provider serve several API formats and adds OrcaRouter as a built-in provider. New Platform API answers support rebuilt Overview and Analytics pages, and shared usage pages gain selectable breakdowns. Long coding-agent conversations and small requests need less gateway work, and the console loads sooner. Going back to 0.12.0 after this update needs the PostgreSQL backup from before it, and ClickHouse set back as the upgrade guide describes.

**Contributors:** @dvnold

**Full changes:** [v0.12.0...v0.12.1](https://github.com/logicplanes/kaeso/compare/v0.12.0...v0.12.1)

### Added

- One custom provider can answer in several API formats, with one address and one key: tick the others under `Other API formats`, or let `Detect settings` find them, and each model names its own under `Sends as`. Choosing another main format takes its models along, in every project. Going back to 0.12.0 after this update needs the PostgreSQL backup from before it, and ClickHouse set back as the upgrade guide describes. ([#2400](https://github.com/logicplanes/kaeso/pull/2400))
- OrcaRouter is a built-in provider: one key serves its supported models from any app format, but its image, speech, video and decision models are not included yet. For `orcarouter/auto` and OpenRouter routers, the request log names the selected model, with `chosen_model` in the API and export; Kaeso records OrcaRouter's stated charge on Chat Completions and Messages and otherwise uses catalogue pricing, including when an attached own provider key makes the stated amount only a fee. Free models are marked for every provider, and an alias route now falls through when a listed model is refused to the account, while a 404 for something the request names still refuses that request alone. ([#2379](https://github.com/logicplanes/kaeso/pull/2379))
- New Platform API `overview` answers for organizations and projects combine today's activity against a usual day, the month's course and budget, and a rights-aware list of what needs attention. `usage/split` compares the largest groups with the previous period and keeps the remainder in `other`; the CLI exposes both as `kaeso usage today` and `kaeso usage split --by project`, and agents can use them through the `logs` MCP toolset without changing the default tool list. `usage`, `usage/span` and `usage/timeline` are unchanged. ([#2382](https://github.com/logicplanes/kaeso/pull/2382))
- `usage/split` also returns `cost_usd`, `unpriced` request counts and `media` for its total, groups, parts and `other`, without changing earlier answers. By hour, `unpriced` and `media` are `null`; `media` is also `null` for groups known only from the request log, and `cost_usd` is `null` without the right to costs. ([#2387](https://github.com/logicplanes/kaeso/pull/2387))
- Adding a custom provider's model now fills its output limit and token, cache and long-prompt prices from the provider's own model list, labels their source and leaves every value editable until the model is saved. Kaeso accepts only the documented dollar-per-token text form and discards prices whose unit or scale is doubtful, warns about charges it cannot count, and does not reuse one model's values for the next. ([#2398](https://github.com/logicplanes/kaeso/pull/2398))
- Custom model and project price forms now take a price per web search, and `kaeso price set` accepts `--search`, so requests with hosted searches can have a known cost instead of an unknown one. Provider lists can supply `pricing.web_search`, logs explain a missing search price and link authorized users to the price dialog, and a spend-budget refusal says where to set it. Project search prices no longer switch off KPMR's other unit prices, or vice versa, while earlier requests whose cost was unknown keep that cost. ([#2418](https://github.com/logicplanes/kaeso/pull/2418))

### Changed

- Request logs filters read as sentences, display options become a remembered list of columns and density, and media previews match the Playground; session breakdowns keep their bars and time zones readable. Across the console, usage trends count empty days as zero and end with a dashed today, roles and disabled checkboxes explain restrictions, phone navigation shows whole page names, and expired QR codes offer replacement. The library adds related options and deprecates `Thumbnail` in favour of `MediaView`, without removing existing APIs. ([#2370](https://github.com/logicplanes/kaeso/pull/2370))
- A project's Tools page now groups one-line tool summaries under their servers, with seven-day calls, state, search, folding and bulk switches with Undo, while each tool's sheet explains parameters and server claims in plain language. Server-provided text stays plain, specified invisible characters are written out, reviews highlight new addresses and approve the definition shown, and a signed-out or failed server is identified where it can be fixed. ([#2374](https://github.com/logicplanes/kaeso/pull/2374))
- An organization's Providers page now puts keys needing replacement or sign-in first, then lists one line per key with 30-day cost and last use, grouped by provider, and moves projects and sign-in details into a linkable sheet. The list waits at most 2.5 seconds for costs before standing by name, read-only users see whom to ask, and custom providers get the same treatment. An expired Azure service-principal secret asks for a new secret rather than another sign-in. ([#2375](https://github.com/logicplanes/kaeso/pull/2375))
- Settings pages now show only their own title, while the browser tab, history and Recent still name the account, organization or instance that owns the page. In the UI library, `AppFrame.Settings`' `place` is deprecated but still works; the next minor release removes it. ([#2376](https://github.com/logicplanes/kaeso/pull/2376))
- Settings › Updates now leads with the running version, the next release and what happens if nobody acts, runs updates in a five-step panel, and explains failures with the fact that the old version keeps running before the remedy. Settings › About fits the version and release details on one screen, both link to the running release's notes, and usage-report and feedback settings keep their switches and explanations. ([#2378](https://github.com/logicplanes/kaeso/pull/2378))
- Sign-in and two-factor codes now use one paste-friendly field that reports refusal inline and checks one code at a time, reducing accidental extra codes. Confirmation dialogs ignore a held Enter key, normalize keyboard-only differences in typed names and make leaving without saving consistent; tables gain their lines in Safari, and waiting pages share an accessible loading mark. The library adds related options and deprecates `Spinner`'s `label` and the `xl` size of both `Spinner` and `Loader`, without removing exports. ([#2381](https://github.com/logicplanes/kaeso/pull/2381))
- A coding agent's long conversations reach the provider sooner: Kaeso's own time on one of 3 MB falls by a quarter to two fifths. The provider receives the same request to the byte, and small messages take as long as before. ([#2385](https://github.com/logicplanes/kaeso/pull/2385), [#2389](https://github.com/logicplanes/kaeso/pull/2389), [#2401](https://github.com/logicplanes/kaeso/pull/2401))
- The console image now serves precompressed Brotli and gzip assets, starts eligible same-origin data requests before page code arrives, and caches the theme script by content, reducing first-content waits on slow connections. Analytics and a project's Overview also request their figures as soon as the caller's rights are known, while early answers remain memory-only, short-lived and discarded on session changes. The image grows by about 5 MB; proxies and browsers without Brotli are served as before. ([#2388](https://github.com/logicplanes/kaeso/pull/2388), [#2412](https://github.com/logicplanes/kaeso/pull/2412))
- Small requests now cost the gateway a fifth to a quarter fewer processor instructions, and streamed Responses requests 8% fewer, because per-request records and completion tasks are built where they run instead of repeatedly copied. Long agent turns are roughly unchanged, and requests, responses, logs, limits and usage stay the same. ([#2396](https://github.com/logicplanes/kaeso/pull/2396))
- Kaeso still caches everything used within the last hour, and now also keeps the 64 most recently used entries from the last day for request keys, project models, limits, settings and provider keys, avoiding database waits when someone returns later. Entries refresh at least every 30 seconds and changes still invalidate them immediately, but recently used projects now incur periodic refresh queries while idle. Unsealed provider keys can likewise remain in gateway memory for up to a day after last use instead of an hour. ([#2397](https://github.com/logicplanes/kaeso/pull/2397))
- Request logs, Playground and Providers defer dialogs, menus, editors and exports until the page is ready or interaction approaches, prefetch likely next pages only when conditions allow, and ship Inter and Geist Mono only in weights 400–700. Request logs keeps existing rows until replacements arrive and shows placeholder bars only when an answer takes longer than 0.3 seconds. Gateway error text loads after the table and applies only to failed requests, with phones not loading that text at all. ([#2399](https://github.com/logicplanes/kaeso/pull/2399), [#2402](https://github.com/logicplanes/kaeso/pull/2402))
- OVHcloud's logo is now included with the owner's permission, unchanged in appearance. `NOTICE.md`, the npm package notices and the supported-providers documentation state that the name and logo are outside Kaeso's licence and may be passed on only unchanged as part of unmodified copies of Kaeso. ([#2404](https://github.com/logicplanes/kaeso/pull/2404))
- Analytics is now a single tile board for organizations and projects, split by projects, models, members, providers and other dimensions, measured by requests, cost, tokens or failures, with previous-period figures where the earlier period has counts. Tiles can be opened into their components or inspected as a full table, filters, export, sharing and old addresses still lead to the same view, and request-log-based figures and dimensions remain limited to 90 days. Tool-call totals leave Analytics in favour of the project's Tools page, and export is not offered on phones. ([#2405](https://github.com/logicplanes/kaeso/pull/2405))
- Overview now answers how today compares with a usual day, what needs attention and where the month's cost is heading, with a quarter-hour dial, an urgency-ordered action list, a budget forecast and per-project or per-model hourly rows. It respects usage and cost rights and offers setup guidance before the first request; recent changes, member and key lists, limits and latest requests remain on their own pages. The title line no longer repeats the date and time. ([#2406](https://github.com/logicplanes/kaeso/pull/2406), [#2416](https://github.com/logicplanes/kaeso/pull/2416))
- Shared usage pages now use the Analytics tile board to show cost by project, model, member, key, provider or app, with daily detail, previous-period comparisons, tables, CSV and printable rows. People sharing can tick which parts are included, omitted parts never enter the public answer, and pre-existing links do not reveal which project uses which model, or the days on which a member or key was used, until changed or renewed. Hidden names and costs stay out of answers, preview images, exports and print output. ([#2411](https://github.com/logicplanes/kaeso/pull/2411))
- The documentation's screenshots and the two `README` recordings now show Kaeso 0.12.1 in English, German and Chinese, light and dark, including the new Overview, Analytics, shared pages and Mac app. The sample data is updated to fill those pages with quarter-hour usage, budgets, a refused provider key and per-request provider-key attribution. ([#2420](https://github.com/logicplanes/kaeso/pull/2420))

#### Console

- Overview and Analytics now keep even spacing in the Mac app, and Overview's dials remain centred and stable as figures and hours change. Overview retains its multi-tile layout down to narrower windows before stacking on phones, while Analytics and shared pages keep their largest tiles side by side as long as names fit, moving sums below names when needed. ([#2417](https://github.com/logicplanes/kaeso/pull/2417), [#2419](https://github.com/logicplanes/kaeso/pull/2419))

#### Desktop

- In the Mac app, sign-in, recovery and other pages without a console sidebar now use the full window instead of leaving an empty strip. Opening or leaving the console glides the card and sidebar between those layouts, with interruption and Reduce Motion handled, while known consoles at startup, resizing, zoom and full-screen transitions do not trigger the glide. ([#2415](https://github.com/logicplanes/kaeso/pull/2415))

### Fixed

- Back and Forward now restore the reader's place in lists even when the previous page was left immediately, navigation happened during loading, or a third page was visited. In small windows, a sidebar opened with its button no longer closes when the pointer leaves the button, and fixed-width sidebars also close on Escape, outside presses and navigation. ([#2362](https://github.com/logicplanes/kaeso/pull/2362))
- Ranking rows now glide from their current positions without jumping when a sort is changed repeatedly or rows have grown, and reduced motion still disables the animation. Read-only demos can render the Share window's page preview without storing, emailing or auditing anything, while Copy link, Email and all create, copy, change, renew and revoke actions remain unavailable. ([#2365](https://github.com/logicplanes/kaeso/pull/2365))
- Printed console, documentation, library and shared pages now use light colors, include meaningful fills without requiring background graphics, print every loaded list row and keep dialogs or sheets in place. Dark-theme marks and diagrams load their light versions for printing, while neutral bars, selected-tab underlines and some wide code or tabs retain the documented print limitations. ([#2366](https://github.com/logicplanes/kaeso/pull/2366))
- Dialogs, stepped forms and confirmation windows on computers and tablets now stay vertically centred as their content grows, animate height and position together, and keep pressed controls under the pointer. Popovers follow their fields and phones keep their bottom-sheet behavior. ([#2371](https://github.com/logicplanes/kaeso/pull/2371))
- Custom-provider refusals now distinguish key, permission and account or billing problems instead of blaming the project key for an empty account. For those refusals the provider's own text stays out of the app and goes to the request log, or the gateway log for a refused model listing, while rate-limit and invalid-request text still passes through. Billing refusals no longer pause all-zero-priced models, an exhausted free model waits alone without pausing other models or the key, and Detect settings chooses Chat Completions only when the server's own model listing supports that choice and the path answers. ([#2372](https://github.com/logicplanes/kaeso/pull/2372))
- Archived projects no longer count as using a provider key in the API, CLI or deletion warnings, and shared links now show an archived project's name instead of an ellipsis. Client-supplied names on authorization and agent pages expose invisible characters and cannot reverse surrounding text, with the same protection in dialogs and the audit log; the gateway strips additional invisible characters at registration. ([#2377](https://github.com/logicplanes/kaeso/pull/2377))
- Unreadable custom dates, fractional alert percentages and changed model-review values now produce visible validation or a confirmation instead of silently discarding input, and models ticked in Add models survive adding another model. Files dropped anywhere on the Playground page attach to the prompt through the existing type and size checks, and signed-in MCP server fields explain why they are disabled. ([#2380](https://github.com/logicplanes/kaeso/pull/2380))
- Only owners can add a certificate or metadata address to a connected SAML provider, and non-owner connections require affected linked accounts to be linked again while owner connections keep prior behavior. While single sign-on is required, Kaeso refuses protocol or issuer changes instead of locking managed accounts out, and custom roles changing another provider, client id, group claim, SAML groups attribute or SCIM token need every right conferred by the affected groups. Admins still change other connection settings, automatic certificate updates from a stored metadata address continue, and new client ids or secrets save as before. ([#2383](https://github.com/logicplanes/kaeso/pull/2383))
- Further models named by gateway fallbacks, Claude `fallbacks`, provider-run tools or realtime transcription now follow the requesting model's project, key, member, service-account and budget rules, and the request counts and costs as the model that answered. With a model list every further name must be listed and provider-chosen sets get 400; without one, a name unknown to both project and KPMR still passes, except that a spend budget gives 403 when nobody has a price. Streams naming further models omit reply cost unless the provider identifies the answering model beforehand, but the request log retains it and distinguishes Model from Requested as, and already-uploaded batch files are checked when their batch starts. ([#2384](https://github.com/logicplanes/kaeso/pull/2384))
- Deleting an account now reliably finishes and removes the person's SCIM directory and group entries, personal limits, notification state and unclaimed provisioned keys, while ending sessions, agents and portal clients in the same step. Organization projects, logs, usage, roles, service accounts, shared links and authorship history remain, and archived API keys stay archived. A migration applies the same cleanup only to accounts deleted earlier. ([#2386](https://github.com/logicplanes/kaeso/pull/2386))
- Transcripts from ElevenLabs, SpaceX, Cartesia and AssemblyAI now build timed segments and sentence subtitles from word timings, with ElevenLabs speaker labels and `verbose_json` `segments`; word-only timestamp requests still return no segments. ElevenLabs transcription also sends every `keyterms` entry plus `entity_detection`, `entity_redaction` and `secondary_language_codes`, rejects duplicate single-value fields with 400, and accepts integral seed spellings such as `7.0` while rejecting values that are not whole numbers. ([#2390](https://github.com/logicplanes/kaeso/pull/2390), [#2391](https://github.com/logicplanes/kaeso/pull/2391))
- Several console dialogs no longer lose or misuse input: guardrail choices cannot be saved before the organization's list loads, switching providers clears pasted credentials, and model ticks persist across providers. It also corrects step counts, model price display, reversed log dates, touch-row menus, phone dialog spacing and other labels and layouts, and `GET /platform/v1/instance/users/{user}/orgs` now includes each organization's `avatar_url` without removing or renaming fields. ([#2394](https://github.com/logicplanes/kaeso/pull/2394))

#### Gateway

- Batch, video and `flows.image` results now finish charging and logging even if the requesting app disconnects, and a batch whose provider startup outlives the connection is still tracked and billed. OpenAI batches that cannot be recorded are cancelled at the provider with their budget reservations returned, each result is still charged at most once, and batch lines name the provider key that paid. ([#2392](https://github.com/logicplanes/kaeso/pull/2392))
- Password changes or resets and termination of other sessions now commit together, two-factor activation commits with its recovery codes, and emails about deactivated accounts or reset second factors go out only after their changes are saved. Sign-in links refused because an account is deactivated or its organization requires single sign-on, and refused second sign-in steps, are no longer consumed, and settings transactions avoid taking a second database connection while holding their first. ([#2393](https://github.com/logicplanes/kaeso/pull/2393))

#### Console

- Settings › Updates no longer moves the anonymous usage report while update history loads: content appears from top to bottom after each preceding section has its height. If the history cannot load, the usage report appears with the history's error instead of jumping into place. ([#2368](https://github.com/logicplanes/kaeso/pull/2368))
- The sidebar account menu is now one evenly spaced list on desktop as on phones, without unexplained gaps before Sign out or legal links. `Menu.Separator` remains in the UI library for other menus. ([#2373](https://github.com/logicplanes/kaeso/pull/2373))
- On slow connections the console sidebar now appears once sign-in is known and the page has waited one second, instead of waiting for the whole page. Navigation and shell notices therefore remain available even when a page's answer hangs, while pages that load sooner look unchanged. ([#2413](https://github.com/logicplanes/kaeso/pull/2413))

## [0.12.0] - 2026-12-28

Kaeso 0.12.0 lets the apps for Mac, Windows and Linux set up and run Kaeso on your own computer, and `kaeso up`, `kaeso restart` and `kaeso update` start Docker when it isn't running. Shared links can be copied again and changed, account, organization and instance settings are one list behind one Settings button, and guardrails read more of a conversation. Two changes need action when you upgrade: scripts that reach an install by an instance's name with `--events` or `kaeso local remove --yes`, and code that uses UI library parts that were removed.

- **Breaking:** With `--events`, and for `kaeso local remove --yes`, the name of an instance in your list no longer stands for the install at its address. A script that deletes by the instance's name must use the install's name, which `kaeso local list` shows; with the question, the instance's name keeps working. ([#2350](https://github.com/logicplanes/kaeso/pull/2350))
- **Breaking:** `@logicplanes/kaeso-ui` and `@logicplanes/kaeso-tokens` drop components, props, helpers and tokens that doubled another part or had no user. TypeScript names every place that still uses one, and the Moving up page on the library's site lists what to write instead. ([#2353](https://github.com/logicplanes/kaeso/pull/2353))

**Contributors:** @dvnold

**Full changes:** [v0.11.9...v0.12.0](https://github.com/logicplanes/kaeso/compare/v0.11.9...v0.12.0)

### Added

- `kaeso up`, `kaeso restart` and `kaeso update` start Docker when it isn't running: the Docker the current context names, otherwise OrbStack, Colima or Docker Desktop, and on Linux your own services first, then Docker Engine. It never installs Docker and never uses sudo. On a terminal the download shows numbers such as `312 MB of 447 MB`, `kaeso local check` says which Docker is on the machine and whether Kaeso can run in it, and `kaeso --json --events` prints one JSON line per step of `up`, `down`, `restart`, `update` and `local remove` for programs such as the desktop apps. ([#2344](https://github.com/logicplanes/kaeso/pull/2344))
- The app for Windows and Linux sets up Kaeso on the person's own computer without a terminal, with Run Kaeso on this PC (this computer on Linux) beside connecting to a Kaeso that already runs. Each step shows with the bytes downloaded and the time left, and Kaeso can be started, stopped, restarted, updated, shown in logs in a window of their own, or deleted with all data after typing its name; when Docker is missing the app names the ways to get it, and it never asks for administrator rights. It runs the `kaeso` command of its own release, so the terminal and the app show the same installs, and packages grow by about 6 MB. ([#2348](https://github.com/logicplanes/kaeso/pull/2348))
- The app for Mac sets up and runs a Kaeso on this Mac in Docker, without a terminal: Run Kaeso on this Mac, Set Up, and the page for the first account. It starts Docker if it isn't running and shows each step and how long the download still takes; start, stop, restart, update, logs and delete are in the selector's menu and the Instance menu. Updates by themselves are a choice, off at first, and never install a release that asks for steps by hand; the app runs the `kaeso` command this release publishes, so an install made here is one `kaeso` knows, and the other way round. ([#2349](https://github.com/logicplanes/kaeso/pull/2349))

#### UI library

- The UI library's site has a page for the icons at `/icons`, in English, German and Chinese. A field finds an icon by what it means, not only by its name, and a chosen icon shows its name, JSX and SVG to copy. Deprecated icons and provider logos are not listed. ([#2342](https://github.com/logicplanes/kaeso/pull/2342))

### Changed

- The security policy names an email address for people who can't report a security problem through GitHub. Private vulnerability reporting on GitHub stays the first way to report. ([#2339](https://github.com/logicplanes/kaeso/pull/2339))
- On a phone, the console's menu is there in the frame of the tap and gone in the frame after a press (the cross, a page, Escape or Back), without sliding, and the page behind it no longer moves or darkens. A swipe still takes the menu away, following the finger, and the sidebar on a computer, sheets, windows and the other menus keep their motion. `--k-duration-screen` and `--k-duration-close-screen` have no user left and are deprecated. ([#2340](https://github.com/logicplanes/kaeso/pull/2340))
- On a phone, the UI library's site and the documentation site open one menu that fills the screen instead of the computer's 248px sidebar, with a field that finds a page by its name, the few pages first and the families folded. A tablet and a small computer window keep the sidebar, which now stands beside the page from 768px instead of 1024px. In the UI library a sidebar without a rail follows the same 768px and its tablet rows are 36px high instead of 44px, `breakpoint.sidebar` says 768 while `lg:` stays at 1024px, a frame with `fill="parent"` keeps 1024px, `AppSidebar` stays as it was, and `SiteNav` is new; nobody has to change code for this. ([#2341](https://github.com/logicplanes/kaeso/pull/2341))
- The Platform API now says Removed in 0.13.0 on the deprecated fields that 0.13.0 removes; nothing works differently in this release. Use `role` for `preset` (grants, invitations and their projects, memberships and the member filter), `default_role` and `sso_default_role` for `default_preset` and `sso_default_preset`, `auto_approve_tool_changes` for `change_policy`, and `auto_approved` for `accepted` in the answer to refreshing an MCP server's tools. An agent's `preset` is something else and stays. ([#2347](https://github.com/logicplanes/kaeso/pull/2347))
- Where nobody is asked, `kaeso` reaches an install only by its own name: with `--events`, and for `kaeso local remove --yes`, the name of an instance in your list no longer stands for the install at its address. A script that deletes by the instance's name must use the install's name, which `kaeso local list` shows; with the question, the instance's name keeps working. `kaeso logs` now ends Docker's command with it, on SIGTERM, on SIGINT and as soon as nobody reads its output, and the first instance of an empty list becomes the current one, also with `--no-use`. ([#2350](https://github.com/logicplanes/kaeso/pull/2350))
- `@logicplanes/kaeso-ui` and `@logicplanes/kaeso-tokens` drop what they had in two ways or nobody uses, such as `Attachments`, `Autocomplete`, `ButtonGroup`, `ContextMenu`, `Pagination`, `Stat` and `ThemeMenu`, along with props, helpers and tokens. TypeScript names every place that still uses one, and the Moving up page on the library's site lists the replacements. Kaeso itself works as before; in the app for Windows and Linux the address field and the main button of each page are now 36px high instead of 40, and on the library's site an icon's details fill a phone's screen. ([#2353](https://github.com/logicplanes/kaeso/pull/2353))
- Sharing a page takes one press: the Share window draws the page the other person gets, and one press makes the link and copies it. A link's address can be copied again, and its title, names, costs, days, audience and end can be changed without a new address, while one that reached the wrong person gets a new address; a link that expired or was revoked now says so to whoever has its address, where before both answered like an address that never existed. A link can leave out the organization's name and picture, and all gateways of an install should be on the new version before somebody uses that, because while an update runs an older gateway still shows the name. ([#2354](https://github.com/logicplanes/kaeso/pull/2354))
- Account, organization and instance settings are one list behind one Settings button: the menu of one's picture has a single Settings entry, and the gear in the sidebar, `g` `s`, the shortcut sheet and the search window lead to the same list. People see only the groups that hold a page for them, a settings page says beside its title whose it is, and on a phone the menu has one Settings button with the same groups. Addresses didn't change, so links and the desktop apps' Settings… open what they did, and in the library `AppFrame.Settings` shows its `place` beside the title. ([#2356](https://github.com/logicplanes/kaeso/pull/2356))
- Forms, tables, dashboards, dialogs and navigation in the console, the documentation and the UI library's site are reworked on 49 components for keyboard, touch and screen reader use. Prices and budgets take both ways of writing, where a comma typed in the English console made a number ten times as large (2,5 became 25), and a price pasted from a page in another language stays that price. A refused form shows its wrong field and puts the cursor there, the tabs in every console page header work by keyboard again, 7:45 no longer becomes 23:05, and a list whose models have all left the catalogue says No model where saving it unchanged gave every model. ([#2357](https://github.com/logicplanes/kaeso/pull/2357))
- The pictures in the documentation and the two recordings in the README show Kaeso 0.12.0 as it is now, in English, German and Chinese, light and dark. The sample data uses the newest models, and the pictures of the app for Mac show the one Settings list. ([#2359](https://github.com/logicplanes/kaeso/pull/2359))

#### Console

- In the Share window, choosing Anyone with the link opens Title, names and more, so whoever makes a page public sees at once which names it gives away: the organization's, projects', members' and keys'. A link for anyone that is changed opens it too, with the names first. Closing the part keeps it closed, nothing is hidden by itself, and the defaults stay the same. ([#2361](https://github.com/logicplanes/kaeso/pull/2361))

#### Desktop

- The app for Linux is built with field-offset 0.3.8, which GTK's bindings use, since versions 0.3.2 to 0.3.7 were withdrawn. Nothing changes in use. ([#2351](https://github.com/logicplanes/kaeso/pull/2351))

#### UI library

- `Donut`, `Heatmap` and `Sankey` stay in the UI library; the mark that they would leave with the next minor release is gone, so an editor no longer strikes them through. Their pages return to the family Charts and numbers on the library's site, and their old addresses no longer lead to `ShareBar`, `BarChart` and `Dashboard`. How the three charts look and behave doesn't change. ([#2337](https://github.com/logicplanes/kaeso/pull/2337))
- The UI library's site opens with what the library is, a small place of Kaeso built from the components, a row of icons and the grid of components. Long pages show their contents beside them, every heading of a guide and of a component's page is a link, and the search also finds an icon by what it means and a guide heading by the text and code under it. The installation guide shows its command for npm, pnpm, yarn and bun, and the copy button on code is always there under a finger. ([#2343](https://github.com/logicplanes/kaeso/pull/2343))

### Fixed

- On the UI library's site and the documentation site, the list of pages stays where it is when one of its rows is pressed; browsers that can't move a part of the page whole, Safari among them, threw the library's list back to its top. The page one is on has its row in sight from the first frame when opened by address, reload, link, search or going back, a closed group stays closed on the next page and after a reload unless one comes to one of its pages from elsewhere, and going back leads to where one had been reading. Focus rings at the edge of parts that open, such as the headings of a page, are whole. ([#2335](https://github.com/logicplanes/kaeso/pull/2335))
- Codex 0.180 writes text it doesn't trust, such as a thread's goal, as a `function_call_output` without a `call_id`; OpenAI takes it, but SpaceX answered 422 and Claude, Chat Completions, Gemini and Bedrock models answered 400, so the conversation was stuck. Kaeso now sends the item to every other provider as a user message that keeps the text marked as coming from outside, and sends OpenAI the item unchanged, byte for byte. Encrypted output from a session hook can still be read only at OpenAI, so another provider's request is refused before it is sent, and the Decisions API still refuses such an item. ([#2346](https://github.com/logicplanes/kaeso/pull/2346))
- Guardrails, built-in rules and a service of your own, now read everything a conversation says in every chat format, including parts Kaeso has no form for and passes on as written, such as Codex patches, goals, messages between agents and shell commands, and from any app search results, citations, code a provider runs and fields Kaeso doesn't know, in requests and replies. Only the text changes; every other byte of such a part stays as sent. A guardrail service gets each of these texts as a `text` part where it got `other` or nothing before, and a rewritten reply goes out without `logprobs`. ([#2355](https://github.com/logicplanes/kaeso/pull/2355))

#### Desktop

- The apps for Windows and Linux open an address a page asks to open in another app only when Open is pressed. Escape, the dialog's close button and Cancel all leave it closed. ([#2352](https://github.com/logicplanes/kaeso/pull/2352))
- In the app for Mac the fine line between the list and the page stays when another area opens; before, it went away with Settings… from the overview, with a click on another area and while the pointer rested on one, and came back once the page was loaded again. ([#2358](https://github.com/logicplanes/kaeso/pull/2358))

#### UI library

- SpaceX is shown with its website's icon again; the symbol that stood there is 2.6 times as wide as high, so in a square tile it was a thin line. ([#2336](https://github.com/logicplanes/kaeso/pull/2336))
- Going back on the UI library's site leads to the last place somebody had read to; before, what was scrolled in the last moment before the page changed was lost, and so was everything scrolled after going back while the next page was still on its way. ([#2360](https://github.com/logicplanes/kaeso/pull/2360))

### Security

- On Linux the `kaeso` command reaches the Secret Service through zbus 6.9.0, which closes `RUSTSEC-2026-0724`: a D-Bus message with a header field or flag zbus doesn't know made zbus stop reading, so later calls on that connection went unanswered. Nothing changes in use: sign-ins stay in the same Secret Service items and items stored by earlier releases are still read. The app for Windows and Linux keeps zbus 5.19.0 beside 6.9.0 because two Tauri plugins need zbus 5; it names the advisory as an exception, since both plugins use zbus on the session bus of the person signed in, where only that person's own programs can send such a message. ([#2338](https://github.com/logicplanes/kaeso/pull/2338))

## [0.11.9] - 2026-12-27

Kaeso 0.11.9 stops a gateway's memory from growing when nothing reads `/metrics`, shows a refused provider key in its row, and no longer reads OpenAI's missing-permission answer as a wrong key. Two metrics now label an organization's own provider as `custom`, which matters to charts or alerts that named its id. The console, the app for Mac and the UI library get visual and first-setup refinements. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.8...v0.11.9](https://github.com/logicplanes/kaeso/compare/v0.11.8...v0.11.9)

### Added

- A provider key that its provider calls wrong or revoked shows Refused in its row, in the Provider keys card on the overview and in the mark on Providers in the sidebar. People who may replace provider keys also see Replace it and since when; the others see the word. It goes when the key is replaced or passes Test key, otherwise with the first request that succeeds, a minute after the refusal at the earliest; a failed Test key sets it. A missing right, a used-up balance, a rate limit or a proxy's 403 doesn't count. A provider key has the new API field `refused_at`, `null` while the provider takes the key. The migration adds one nullable column, `provider_credentials.refused_at`, and the release before runs on the same database. ([#2331](https://github.com/logicplanes/kaeso/pull/2331))

### Changed

- Bars over a list, section headings, cards and empty lists follow one set of rules in the console, the documentation and the UI library. Filters, search fields and sort controls carry a button's thin ring, while form fields keep their strong one; a section heading is 15px without a line under it; an empty page shows four faint rows instead of ten. In `@logicplanes/kaeso-ui` no class, property or token is gone, `Section` no longer draws a line by default and `rule` still draws one, and `styles.css` is 1.3 kB smaller. ([#2317](https://github.com/logicplanes/kaeso/pull/2317))
- A new project's overview shows its first request as a command to copy, with the install's address and the project's first model that answers in text; the playground stays as the second way. "Add the first models" stays until a request went through, and a project that only counts requests from a source keeps its chart. A refused provider key shows Provider key: Replace it in the request log, which opens the key the request was sent with, and the playground links to the provider keys; only people who may replace provider keys see either. A key typed for another provider is noticed while it is typed but is still taken. `/orgs/<org>/providers?replace=<key>` opens the replacement of one key, and `StepDialog` has `counted`. ([#2322](https://github.com/logicplanes/kaeso/pull/2322))
- Account › Appearance › Sidebar in the app for Mac offers Translucent and Solid; Liquid Glass is gone. Whoever had chosen Liquid Glass gets Translucent with the same transparency the next time the app starts. In an app from before this change, the console no longer offers the look either and asks the app once per page load to use Translucent. Translucent and Solid look as before, Reduce Transparency still draws both solid, and the find bar and instance selector keep the system's Liquid Glass on macOS 26 and later. ([#2324](https://github.com/logicplanes/kaeso/pull/2324))
- A new install asks about the usage report only after its first request went through, and only when an instance admin next opens or reloads the console; closing it still sends nothing and asks again another time. "Running now" shows on the overview only after an update, while "New release" stays as it is. The open invitations have their number on the tab in an organization's members and the instance's users. On a phone, notices wait while a menu, select or popover is open. `GET /platform/v1/me/whats-new` has a new field `updated`: `true` when the install was updated to the running version, `false` when it was set up with it, `null` while the gateway doesn't know the release. `usage_report_notice` in `GET /platform/v1/auth/session` stays `false` until a first request went through. ([#2326](https://github.com/logicplanes/kaeso/pull/2326))
- In the sidebar's rail, Search stands right under the organization's picture, above Home, as in 0.11.8. A move under Home that no release contained is reverted, so nothing changes compared with 0.11.8. ([#2334](https://github.com/logicplanes/kaeso/pull/2334))

#### KPP

- The gateway reads embeddings replies from providers with OpenAI's format once instead of twice; reading a reply of 100 embeddings takes 4.7 ms instead of 10.8 ms. What an app gets is the same, byte for byte, and a reply with anything unusual in it, such as a repeated key, a number out of range or a list that isn't numbers, is still read embedding by embedding with the same error messages. ([#2319](https://github.com/logicplanes/kaeso/pull/2319))

#### UI library

- The UI library's site lists components in 13 families, such as Fields, Layers and Messages, and component pages follow one form; Segmented is the first page with all of it and the others follow. 25 pages about parts nobody has to choose have left the menu; their addresses still work, each saying in one sentence what became of it, and the search finds the old name where it leads. On a phone, the menu and the search open also when tapped while the page is still loading its code. `ShareBar` has a page of its own, and the theming guide shows how to build the theme switch from `Segmented`. ([#2318](https://github.com/logicplanes/kaeso/pull/2318))

#### Documentation

- The release benchmark times new streams while all are open: single short streams open beside them, one every 20 ms, and the report compares their median as Added time to first byte p50, all open. A regression is marked only when the medians are more than 10 % worse in every run and lie further apart than either release's own runs; the table shows the lowest and highest run. Published reports stay as they are, and the new way applies after 0.11.8. Nothing changes in Kaeso itself. ([#2330](https://github.com/logicplanes/kaeso/pull/2330))

### Fixed

- OpenAI answers a restricted API key that lacks a permission with 401, as it does a wrong key, and Kaeso read both as a refused key. It now tells them apart by the code `missing_scope` or `insufficient_permissions` and, only where a 401 comes without a code, by OpenAI's fixed opening of the message. Apps get 502 saying the provider doesn't allow this request with the project's key, as for a provider's 403; the request log and metrics show `permission_denied` without Replace it; the playground says an org admin can check the key, now for every provider's 403 too. The next key or alias target is still tried. Test key and Check availability still say refused for a key that may not list models, because some providers answer a wrong key with 403. ([#2328](https://github.com/logicplanes/kaeso/pull/2328))
- 17 logos stand as their owners made them: Kaeso's tile cut their corners or drew a thin line over them, and two discs stood small inside a tile. An icon with its own background now stands alone, whole and as large as a tile. OpenAI, ChatGPT and PixVerse show their free symbol, OpenAI's black in light and white in dark, and SpaceX shows the symbol of its own download. ChatGPT's logo in a round button is as large as the others, and there is a little more space beside a provider's logo in the list of provider keys. Taking a logo out with `scripts/brand-assets.mjs --take-out` no longer ends with an error when older local builds are there; it names the builds to make again. ([#2329](https://github.com/logicplanes/kaeso/pull/2329))
- `kaeso_alias_fallbacks_total` and `kaeso_upstream_retries_total` no longer name an organization's own provider by its id; both say `custom`, as every other metric does. A query for an own provider's id in these two finds nothing new after the update; `provider="custom"` counts all own providers of the install together. Built-in providers keep their ids, and in the fallbacks, skipped steps now stand in one series with the failed ones already counted under `custom`. ([#2333](https://github.com/logicplanes/kaeso/pull/2333))

#### Gateway

- A gateway whose metrics nothing reads keeps the memory it needs instead of growing with every request until it is restarted. It kept every request duration in memory until something read `/metrics`; now it counts them into the histograms and lets them go every 5 seconds, and `/metrics` shows the same as before. This affects installs where nothing reads the metrics, such as Compose installs without monitoring of their own, since Compose doesn't publish the metrics' port. ([#2332](https://github.com/logicplanes/kaeso/pull/2332))

#### Console

- On a phone, the menu's search works again once a lost connection is back. In 0.11.8, in Chrome and other browsers built on Chromium, when the connection was lost in the first seconds of a page, before the search's code was in, the first letter showed a notice and the next one took down the whole console with "Kaeso isn't answering" until it was loaded anew. Versions before 0.11.8 don't have this fault. ([#2316](https://github.com/logicplanes/kaeso/pull/2316))

#### Desktop

- The chosen tab on the title bar of the app for Mac, such as Overview on the Analytics page, has its fine edge and shadow all the way round instead of being cut off at the top and the bottom. The tabs, the title, the actions and the line stay where they were. On screens with one pixel to a point the edge is one whole pixel instead of half a one, in the light theme, and the chosen area in the sidebar's rail has the same edge; on Retina screens the edge is as fine as before, and the dark theme doesn't change. ([#2325](https://github.com/logicplanes/kaeso/pull/2325))

#### UI library

- After a click, moving on with Option+Tab shows the focus ring again, as Safari reaches buttons and links unless its settings say otherwise, in the console, the documentation, the UI library's site and apps built with `@logicplanes/kaeso-ui`. Shortcuts still leave the ring away: a letter with Alt, Ctrl or Cmd, and Ctrl+Tab. ([#2321](https://github.com/logicplanes/kaeso/pull/2321))

## [0.11.8] - 2026-12-26

Kaeso 0.11.8 lets a project use its keys of one provider in a fixed order, adds an optional edge Service to the Helm chart, and makes a stopping gateway answer the requests that already reached it. Installs without a mail server now say that no email goes out and can print invitation and password links on the server, and updates that change `compose.yaml` keep the running Caddy answering. The console gets a new search window, centered dialogs, redesigned collapsible parts and owners' own logos. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.7...v0.11.8](https://github.com/logicplanes/kaeso/compare/v0.11.7...v0.11.8)

### Added

- A project can use its keys of one provider in a fixed order. Each key has a priority from 1 to 100 beside its weight; every API key, service account and member starts with the keys of the lowest number and the next ones answer when those can't, while weights still share callers among keys of the same priority. Every key starts at 1, so existing projects keep their draw. `PUT /orgs/{org}/credentials/{credential}/projects` takes `priorities` beside `weights`, and a project left out keeps its priority. A ChatGPT plan that reached its usage limit now gives way to another key of the project instead of answering 429, and a ChatGPT account passes on embeddings, token counts and reranking instead of refusing them. ([#2264](https://github.com/logicplanes/kaeso/pull/2264))
- The Helm chart can run an edge: `edge.enabled: true` adds one Service, named after the release with `-edge`, for a Cloudflare Tunnel or a load balancer that can't split paths between the gateway and the console. It is off by default, and then nothing in the rendered chart changes. With nothing set the edge believes no client-address header; a header counts only from a network in `edge.trustedProxies`, and only the one in `edge.clientIpHeaders`. The documentation covers it in three languages. ([#2291](https://github.com/logicplanes/kaeso/pull/2291))
- Providers, model makers, clients and sources show their owner's own logo wherever Kaeso names them; 128 logos of 121 owners come with this release, and where Kaeso shows no logo the tile keeps Kaeso's icon. On Account, Agents, the buttons that add Kaeso to Claude, Grok Build and GitHub Copilot show each app's logo while all three have one. In the UI library, `ProviderBadge`, `SourceBadge` and `ClientButton` keep their props, `ClientButton` is deprecated, and `MarkGlyph`, `SOURCE_MARKS`, `CLIENT_MARKS` and the owners' drawings in `PROVIDER_MARKS` still work but are deprecated until the next minor release. An app that wants no logos wraps itself in `ProviderMarksProvider` with a `markOf` that returns null. ([#2309](https://github.com/logicplanes/kaeso/pull/2309))

### Changed

- Every part of the console that opens and closes, such as More options, is redesigned: closed it is one quiet line with an arrow, open it is one soft surface under its title and content. The whole 44 px line is the button, a missing or wrong field in a closed part opens it and takes the focus, and the browser's own search finds and opens it where the browser supports that. In the UI library, `Collapsible` gains `flush` and `keepMounted={false}`; without the latter, closed content is now in the page but hidden, where earlier it was left out. No prop is gone. ([#2294](https://github.com/logicplanes/kaeso/pull/2294))
- The search window (⌘K or Ctrl+K) is new in the console, the documentation, the UI library and its site. It stands in the middle of the window with one height, starts with what you used last, finds mistyped words, other words for a page and first letters, and offers a row that searches the documentation for the same words. In the UI library, everything `CommandPalette` took before still works; it gains `elsewhere`, `leading` and `action` on an item, `findCommands` and `CommandPalettePending`, and by default `keyHints` is now on and `counts` off. ([#2297](https://github.com/logicplanes/kaeso/pull/2297))
- Every dialog opens in the middle of the window, in the browser and in the app for Mac, instead of with its head a sixth down the window. Its head stays where it is while its content grows; only when its foot is 24 px from the edge does it rise, as far as it has to, and then its body scrolls. On a phone nothing changes: windows still come from the foot of the screen. In the UI library, `Dialog` and `LayerDialog` open with `anchor="center"` by default, and `anchor="top"` still works. ([#2298](https://github.com/logicplanes/kaeso/pull/2298))
- On an install without an SMTP server, the console says that no email goes out instead of offering Resend, a sign-in link by email or a reset email; invitations are created rather than sent. `auth/methods` and invitations gain `sends_email`, and on such an install the email endpoints answer `permission_denied` with the reason instead of `email_sent`. New `kaeso-instance user invite-link` and `kaeso-instance user password-link` print a single-use link on the server, an invitation link lasting 21 days and a password link 15 minutes; both work with an SMTP server set, too. ([#2303](https://github.com/logicplanes/kaeso/pull/2303))
- A new install leads from the setup link to the first request. An install without a user sends sign-in and sign-up to Set up Kaeso, the organization overview says Create the first project once a provider key exists, and Kaeso asks the provider right after a key is added or replaced and says when the provider refuses it or can't be reached. The curl command shown with a new key now sets the key first, and after a copy without HTTPS the focus goes back to where it was. ([#2306](https://github.com/logicplanes/kaeso/pull/2306))

### Fixed

- The console's notes on the device are also cleared when a session ends with a second tab open: what that tab still writes afterwards is cleared before the next sign-in shows a page. A code entered to sign in a device that was never used is cleared with the rest. ([#2311](https://github.com/logicplanes/kaeso/pull/2311))
- Updating by hand with `docker compose up -d` while a request runs for longer than about half a minute no longer ends with `dependency docker-proxy failed to start`. `docker-proxy` now depends on `docker-filter` with `restart: true`, so Compose restarts it around the replacement; Compose has this since 2.17 and Kaeso asks for 2.24. The built-in updater, the installer, `kaeso update` and the Helm chart were not affected. ([#2299](https://github.com/logicplanes/kaeso/pull/2299))
- The request log, running requests, sessions, analytics and shared pages name the client behind a request in more cases: 96 clients instead of 12, including Grok Build and Codex. A client Kaeso doesn't list shows the name and version its user agent begins with, and requests Kaeso sends itself, such as an eval's, are named Kaeso. The Client filter offers the period's clients first, and the API gains `ClientApp` values, `client_name`, `client_version` and `other_clients`. No name shown before changes. ([#2300](https://github.com/logicplanes/kaeso/pull/2300))
- Gemini requests with `serviceTier` priority or flex are costed at the tier Google says it served, which Google AI Studio bills at 1.8 times and half the standard price, in the request log, analytics and budgets; requests already logged keep their cost. Claude's `wait` tool for async tools no longer makes a request fail with 403 once a spend budget applies; a conversation with a running tool sent to a model of another format is still refused. ([#2301](https://github.com/logicplanes/kaeso/pull/2301))
- When an update changes `compose.yaml`, the updater, the installer and `kaeso update` replace Caddy after the other services, so the running one answers meanwhile. An update runs with the installed updater, so the updater helps from the update after this release on, and the installer at once. When `EDGE_SUBNET` changes, the installer and `kaeso update` replace the gateway, console and Caddy containers together instead of leaving every page at 503; the updater still may not change networks. A full Docker disk is named with how to make room, a cut-off installer download is tried once more, and a reached registry download limit is named. ([#2302](https://github.com/logicplanes/kaeso/pull/2302))
- A gateway that stops now answers the requests that have already reached it, which with several gateways could be lost when one was stopped or restarted. It takes the connections that wait, and a connection without a request stays open for up to 100 ms and answers with `connection: close`. A stop takes no longer when nobody is connected and at most a tenth of a second longer with unused connections. A request on a connection whose handshake is under way as the listener closes can still be lost. ([#2312](https://github.com/logicplanes/kaeso/pull/2312))

#### Console

- A session that ends now clears the console's own notes on this device every time and at once, whichever page opens next. Theme, language, sidebar width and request log columns stay, as do pinned projects and the overview's choices, which are kept for each account, and what a sign-in under way needs. When the gateway only can't be reached, nothing is cleared. ([#2296](https://github.com/logicplanes/kaeso/pull/2296))

#### UI library

- In a list whose rows have a menu, the badges stay readable when the mouse is over the row or the row has the focus, instead of being replaced by the menu. The menu has a place of its own beside them, equally wide in every row. This holds for aliases, keys, limits, guardrails, webhooks, invitations, shared links, MCP servers and providers. ([#2292](https://github.com/logicplanes/kaeso/pull/2292))
- Switching the language tab of a `CodeBlock` shows its code in colour in the frame after the press once the page has been idle for a moment, and the page below stays in place. Languages load when the page is idle or the pointer or focus reaches the tabs, highlighting works in short tasks, and tabs of similar length share one height. On a slow machine the largest grammars still take a moment. ([#2293](https://github.com/logicplanes/kaeso/pull/2293))

## [0.11.7] - 2026-12-26

Kaeso 0.11.7 fixes two multi-gateway problems: a rebuilt budget counter no longer misses what other gateways used, and stopping or restarting a gateway behind the Compose package's Caddy no longer loses a request. The console now asks before any window with fields closes on input, and the read-only demo shows a limit's usage preview. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.6...v0.11.7](https://github.com/logicplanes/kaeso/compare/v0.11.6...v0.11.7)

### Changed

- 26 windows that closed on a press outside or Escape whatever was in them, such as Change email, Change password, Rename, Create project, Invite user and Upload items, now ask "Close without saving?" like all others; Cancel still closes at once. Rotate key, Rotate platform key, Share and Export now close with a press outside and ask once something was changed, while a new key or link shown once stays. With only a question on the page, such as "End this session?", Back in the browser answers it with Cancel and the next Back leaves the page; it never confirms anything. The AlertDialog documentation now says a question ignores a press outside and that Escape and Back answer it with Cancel. ([#2287](https://github.com/logicplanes/kaeso/pull/2287))

### Fixed

- With two or more gateways, a budget's counter rebuilt after Valkey lost its data now includes what the other gateways used in the last 10 seconds; before, that stayed missing until the budget's period ended and the budget could let more through than it allows. Requests that find a counter missing wait for it, usually 15 to 30 ms more and up to about a second when another gateway doesn't answer, including each budget's first request of a new day, week or month. Usage and cost were right all along, and an install with one gateway sees no difference. ([#2278](https://github.com/logicplanes/kaeso/pull/2278))
- With several gateways behind the Compose package's Caddy, stopping or restarting one no longer loses a request: Caddy tries another gateway, which takes about a quarter of a second longer for that request. Caddy tries again only while it has no connection, so a request that may have reached a gateway isn't sent again. With a single gateway, a request that finds it away waits up to 1.3 seconds for it to come back and then gets the same answer as before. ([#2290](https://github.com/logicplanes/kaeso/pull/2290))
- In the read-only demo, typing a limit's amount shows what the limit would have used so far instead of "This demo is read-only", which on a phone covered Cancel and Add limit. Adding the limit is still refused. On every install, a limit preview that fails is left out and no notice covers the form; the same goes for an eval's cost estimate, where what is wrong with the eval is still said where the estimate stands. ([#2289](https://github.com/logicplanes/kaeso/pull/2289))
- The sidebar no longer goes bare for a moment when a project opens or another area is chosen: the next pages now fade in over the ones before, and a row both have, such as Overview and Analytics, stands still. The project switcher keeps its order while it fades out, so a chosen project no longer jumps to the top until the next time the list opens. With reduced motion the pages change at once, as before. ([#2286](https://github.com/logicplanes/kaeso/pull/2286))
- A limit's form says what was used "in this period" instead of "in this window", matching the field called Period, in English, German and Chinese. The arrow of a section that opens, such as More options, now ends where the fields end instead of sticking out by 1 px closed and 3 px open; the same arrow is used for rights, a key's options, a log's parts, a page's table of contents and the sidebar's groups. ([#2288](https://github.com/logicplanes/kaeso/pull/2288))

## [0.11.6] - 2026-12-26

Kaeso 0.11.6 makes the gateway renew a ChatGPT or Grok account's token once when the provider refuses it before its noted date, instead of failing every request with that account. The console turns several multi-step dialogs into single forms, closes one-form windows on a press outside and on Back, and in a browser new to the console waits for the account's language before drawing the first page. The UI library gains `PhoneMarkup` for pages drawn on a server and a `note` on `List` items. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.5...v0.11.6](https://github.com/logicplanes/kaeso/compare/v0.11.5...v0.11.6)

### Changed

- Invite members, Add limit (in a project and in the organization), Add webhook, Delete request logs, Delete organization and the instance's two deletions each ask everything in one window instead of two or three steps. In Create prompt the model and its settings, and in Add item the system message and variables, start closed, and whatever is wrong or was refused opens by itself. On a phone no field takes the focus by itself when a window opens; on a computer the first field still has it. No setting and no right disappeared. ([#2276](https://github.com/logicplanes/kaeso/pull/2276))
- A window with one form closes with a press outside and asks "Close without saving?" once something was entered, where some used to ignore the press. Windows with real steps, a deletion and a key that is shown once still stay. On a computer the browser's Back closes the window, asking first when something was entered, and only the next Back leaves the page; this needs a page reached inside the console, and on the first page of a visit Back still leaves it. Invite members now says when the roles or projects couldn't load and offers to try again, and the gap between fields is 16 px in every form. In the UI library, `unsaved` of a `Dialog` and a `StepDialog` also takes `null`, meaning nothing would be lost. ([#2281](https://github.com/logicplanes/kaeso/pull/2281))
- In a project's list of keys, a key that can do more than call models says so in words under its name: "Platform API" or "Models and Platform API". A badge used to say it and stepped aside in windows such as 1280 and 1440px with the sidebar open. Key names keep their room in smaller windows, and in the UI library a `List` item takes a `note`, a quiet line under its title, in a row no taller for it; a phone's row leaves it out. ([#2274](https://github.com/logicplanes/kaeso/pull/2274))

#### Console

- On a slow connection the sign-in page opens up to a second sooner: its field stands after 2.6 seconds instead of 3.6, in the median of nine loads on a 1.6 Mbit/s connection 300 ms away. Every other page opens as fast as before. ([#2284](https://github.com/logicplanes/kaeso/pull/2284))

### Fixed

- When the provider refuses the token of a ChatGPT or Grok account with a 401 before the date noted for it, Kaeso renews the token once and sends the same request again, where every request used to fail until that date came or someone signed the account in again. If the provider has ended the account's session as well, the account shows Signed out and the app is told that someone has to sign in again. API keys, cloud credentials and custom providers behave as before, and an account whose new token is refused as well isn't renewed for a refusal again for 10 minutes on that gateway. ([#2279](https://github.com/logicplanes/kaeso/pull/2279))
- For an account set to German or Chinese, in a browser set to another language that hadn't shown the console yet, the first page now waits for the account's language and comes once, instead of appearing in the browser's language and then being built anew with its data asked for a second time. A browser that already knows the language behaves as before, and where the language's texts can't be loaded the page comes in English, as before. ([#2277](https://github.com/logicplanes/kaeso/pull/2277))
- A button's tooltip, with its name or the reason it is off, now opens for someone who was already on the button, by pointer or keyboard, while the page still loaded, and closes when they leave. It stays closed after a press, for a finger, for a focus the console sets itself, and where the tooltip is off. Apps that use `@logicplanes/kaeso-ui` get this too, with no API changes. ([#2280](https://github.com/logicplanes/kaeso/pull/2280))
- Durations that stand under each other can be compared at a glance: under a minute they always have one decimal, such as 9.0 s under 9.2 s. This applies in the request log, tool calls, sessions, the overview's last requests and the evals, and to `col.duration` and the times beside a `Waterfall`'s bars in the UI library. A limit you choose, such as "slower than 5 s", stays a round number. In a member's sheet "Every right" begins where the rows above it begin, and in Chinese an identity provider is called 身份提供商 everywhere. ([#2283](https://github.com/logicplanes/kaeso/pull/2283))

#### UI library

- For apps that render on a server, a `List` was always drawn for a wide window, so on a phone its names were cut off and every row jumped from one line to two when the page began to run. A page that knows its markup is for a phone can now wrap it in `PhoneMarkup`, and `List`, `Toolbar`, `FilterRow`, the charts and anything else that asks `usePhone` or `useCompact` then have a phone's form from the start and keep it when the page takes over. Without `PhoneMarkup` nothing changes, and in a browser the window decides as before; the console renders in the browser only and isn't affected. ([#2285](https://github.com/logicplanes/kaeso/pull/2285))

## [0.11.5] - 2026-12-26

Kaeso 0.11.5 gives Analytics one table with the same columns wherever usage is listed, each with a CSV download, and replaces an organization's Breakdown with a Provider keys tab. After going back to an earlier release, an alias that only a newer Kaeso can read can now be found and deleted. Key access is named Models, Tools and Platform API in the console and documentation, and two Safari and Analytics loading problems are fixed. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.4...v0.11.5](https://github.com/logicplanes/kaeso/compare/v0.11.4...v0.11.5)

### Changed

- Analytics has one table wherever usage is listed: Models, Keys, Members, Projects and every breakdown share the same columns in the same order, and every table can be downloaded as CSV, where only the breakdowns could be before. In the CSV the count is headed "Failed" and the rate "Error rate", where the breakdowns called the count "Errors"; the columns it had keep their place and new ones follow. Short of room, whole columns leave, the least asked for first and media first, and sorting also works by change, share and name. ([#2265](https://github.com/logicplanes/kaeso/pull/2265))
- A project's Analytics Breakdown keeps what has no tab: by day, route, client, repository, branch and source. An organization has the tab Provider keys in place of Breakdown, showing its usage by the provider key each request was last sent with. The old `analytics/breakdown` addresses for model, key, member and project lead to their tabs, and an organization's leads to Provider keys. In the CSV of an organization's models and service accounts, the first column is the name the tab shows, with the id in the second column as before. ([#2273](https://github.com/logicplanes/kaeso/pull/2273))
- On a phone, the dangerous button in "Edit item" and "Edit limit" has the last row to itself, under Cancel and Save, and full-width buttons in a dialog or sheet are 48px high. Create eval lines up its fields. A key's details and its badge in the lists now say Models, Tools and Platform API, as the Create key form does, and so does the documentation in three languages. `KeyDisplay` keeps its properties and the value `inference` in the API stays. In Chinese, a provider is 服务商 everywhere. ([#2268](https://github.com/logicplanes/kaeso/pull/2268))
- The gateway's 403 for a key that can't call models now says "This API key can't call models. Create one that can.", and starting an eval with such a key says "This key can't call models; use one that can to run evals." Status, error type, code and the `inference` value of a key's `access` are the same. The console shows both in German and Chinese and still recognizes the old sentences, so it can talk to an older gateway. ([#2269](https://github.com/logicplanes/kaeso/pull/2269))
- Windows, sheets and menus get several fixes. In Safari's engine a window no longer seems to jump as it opens, a question or window over a sheet dims it once, and a sheet in the page's card has the card's corners. On a phone with a home bar, windows stand above it. A key's sheet keeps the previous key until the new one is fully loaded. The library's `formatDuration` takes `decimals` and `List` takes `keepSubtitle`. ([#2272](https://github.com/logicplanes/kaeso/pull/2272))

### Fixed

- After going back to an earlier release, an alias whose route has a rule or a step that release doesn't know refuses requests, and used to be in no list and couldn't be deleted. The console now lists it as "Needs a newer Kaeso" with its models and can delete it, and `kaeso alias delete` finds it by name. `GET` on the aliases list answers with one more field, `unreadable`, holding id, name and models. Removing or moving a model it uses is still refused, and the message now also says that deleting the alias is a way. ([#2266](https://github.com/logicplanes/kaeso/pull/2266))
- In Safari, pressing a download or another link that leads nowhere while a page still loads no longer leaves the overview without its banner or the console without its shortcuts. For the banner, the console also no longer says that a part couldn't load. Parts that load after their page are asked for once more when they fail; code that is gone, as after an update, fails both times and the console says so as before. ([#2271](https://github.com/logicplanes/kaeso/pull/2271))

#### Console

- Analytics no longer asks without end for an organization's list of projects that couldn't be loaded, for example while the gateway limits requests. Overview, Projects and Cost and efficiency now ask once, keep their rows and name the projects by their ids. ([#2267](https://github.com/logicplanes/kaeso/pull/2267))

## [0.11.4] - 2026-12-25

Kaeso 0.11.4 lets the console and the Platform API read long lists of keys, members, service accounts and projects in one answer of up to 1,000 rows. Dialogs ask everything in one window and say what a deletion takes with it, and everything that opens over a page shares one look. In Safari, a link pressed while the console is still loading now leads to its page. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.3...v0.11.4](https://github.com/logicplanes/kaeso/compare/v0.11.3...v0.11.4)

### Changed

- The console reads lists of keys, members, service accounts and projects in one answer of up to 1,000 rows instead of a hundred rows at a time. In the Platform API, `limit` goes up to 1,000 for an organization's projects and members and for a project's members, service accounts and keys; the default stays 20 and every other list stays at 100. A value above a list's limit is refused. MCP tools stay at 100 for these lists, and the command line still reads a hundred rows at a time. If a new console reaches a gateway that isn't updated yet, the list goes on a hundred rows at a time without an error. ([#2254](https://github.com/logicplanes/kaeso/pull/2254))
- Dialogs ask everything in one window: creating a key took four steps and is now one window, with models and limits closed under one line that says what they hold. Rotating a key, platform keys, service accounts and sharing a link are one window each. Questions before a deletion name the act and the item and give a number where the console knows one, such as how many people leave a group. Several dialog texts are reworded, and in German and Chinese the texts of four windows that open late load with the first of them, 1.9 kB less before the first paint. No setting and no right disappeared. ([#2261](https://github.com/logicplanes/kaeso/pull/2261))
- Dialogs, questions, sheets, menus, selects, pickers, popovers, date pickers, tooltips, toasts and the search share one look and one way of coming and going. The dim behind a dialog is lighter, the new step of a dialog is there in the first frame, and on a phone every layer floats at the foot. In the UI library nothing is removed, but some things look different: `Dialog`, `LayerDialog` and `AlertDialog` stand lower in the window, and `anchor="center"` keeps the old place of the first two. Some tokens have new values, and `Popover` with `padding="form"` has 16px instead of 12. `Popover.Content` takes a `footer`, `AlertDialog` the tone `leave` and `Kbd` the tone `plain`. ([#2259](https://github.com/logicplanes/kaeso/pull/2259))
- Analytics' Reliability and Cost tabs say how failed requests and cost changed, and what they come to, such as a share of requests or a cost per request, as the Overview tab does. Failed requests are drawn as a curve with that of the days before behind it, and lists no longer keep room for rows they don't have. The small curve of a rate starts at zero, and a sign such as `$` or an arrow stays still while its number rolls. The UI library gains `CellHeader` and `Sparkline`'s `fromZero`. ([#2257](https://github.com/logicplanes/kaeso/pull/2257))
- On Organization settings, Members, Invites, the rows no longer begin with a column kept for a checkbox. Each invitation has a round picture with the first letter of its address, and the checkbox takes its place under the pointer, with the keyboard and on every row once something is selected. A phone stays as it is, with its checkbox always showing. In the UI library `List` has a new prop `selectOnLeading`; without it nothing changes. ([#2252](https://github.com/logicplanes/kaeso/pull/2252))

#### Console

- German and Chinese questions before a deletion use the same words everywhere: "Das ist endgültig" in all German questions of that kind, and "Revoke access" on an agent's page. In German, removing a member from a project now says that their keys are archived too. Chinese uses 服务商 for a provider's key and a custom provider, and spacing in Chinese archive questions is fixed. Nothing works differently. ([#2263](https://github.com/logicplanes/kaeso/pull/2263))

### Fixed

- In Safari, a link pressed, Back or a typed address while the console is still loading now leads to its page instead of the console loading itself again. A page file that couldn't be loaded is asked for once more, and the console reloads at once if the file is gone or the browser is offline; if the file is there, the reload waits five seconds. After an update, Safari reloads once for each update, where before it did so once until the tab was closed. ([#2258](https://github.com/logicplanes/kaeso/pull/2258))

#### Console

- The Project tile in the console's rail opens the project used last, on the page where you left it, also after a reload on an organization's own page or after a visit to another organization. Before, it opened the first project of the list. A project that is no longer in the organization's list is still not offered. ([#2250](https://github.com/logicplanes/kaeso/pull/2250))
- A key, a member or a request that is opened and closed again at once is listed under Recent in the command palette and the sidebar. Since the details of these sheets load with the first press, the listing had moved with them; now the sheet itself lists it as soon as it shows the name. Nothing loads earlier or more than before. ([#2253](https://github.com/logicplanes/kaeso/pull/2253))

## [0.11.3] - 2026-12-25

Kaeso 0.11.3 redesigns the console around a two-part sidebar, new overviews and settings pages, with a phone layout and a rail that stays in small desktop windows. The app for Mac follows with one title line and no tabs. Large organizations load faster because the console asks for fewer things, and budgets now count requests that were missed after an update from 0.7.4 or older, a PostgreSQL outage, a counter rebuild or a server clock that ran ahead. A gateway also keeps working with settings a newer release stored. Nothing in this release is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.11.2...v0.11.3](https://github.com/logicplanes/kaeso/compare/v0.11.2...v0.11.3)

### Added

- Kaeso shows the logos of Cartesia, Docker, KoboldCpp, SiliconFlow, Standard Compute and Xinference left of their names, with their permission; every other provider keeps the provider icon. Docker's symbol appears only on the card about the server, and lists keep the provider icon. Adding or editing a model server names the software beside its logo and links the name to its site, and the docs link each model server the same way. `ProviderBadge` has a new size `page` and `MODEL_SERVER_SITES` is new in the UI library. ([#2193](https://github.com/logicplanes/kaeso/pull/2193))

### Changed

- The app for Mac has no tabs any more: the tab row and the recent-pages clock are gone, ⌘W closes the window again, ⌘1 to ⌘9 open an instance, and a link opened with ⌘ or the middle button opens in the browser. The tabs earlier versions kept are deleted when the app starts. An app that hasn't updated yet shows no tabs with this console either. In a browser nothing changes. ([#2181](https://github.com/logicplanes/kaeso/pull/2181))
- In the app for Mac, the window buttons, the page's title and its actions share one line across the window, over a rail 52 pixels wide (98 before) and one card that holds the panel and the page. The rail stays under the window buttons at every width, and under 960 pixels the panel comes over the page, brought and put away by the window's sidebar button, `[` or View › Show Sidebar. The panel now slides, and a settings page has its title on the line. With a console from before the rail, 0.11.2 included, the window looks as it did. ([#2218](https://github.com/logicplanes/kaeso/pull/2218), [#2233](https://github.com/logicplanes/kaeso/pull/2233))
- The app for Mac ships Sparkle 2.11.0 instead of 2.10.1 for its updates. Its installer now refuses to replace anything but the app it belongs to, and a link in the release notes opens only when someone clicks it. Checking, asking and installing work as before, on macOS 14 and later. The other updated tools are the ones that build, test and release Kaeso. ([#2190](https://github.com/logicplanes/kaeso/pull/2190))
- Settings pages read from top to bottom: headings stand above their rows on one column of 760px, related settings share a section (a project's settings have 6 sections instead of 12), and Save shows only with a change, beside its field. Some switches have shorter names: Response cache, Stored responses and Unlimited key lifetime, and the gateway's error for stored responses names the switch as it is now. Text no longer moves when the Inter font arrives. In the UI library the width tokens `settingsWide` and `settingsSplit`, their container variables and the `section-beside` utility stay, deprecated, until the next minor release. ([#2186](https://github.com/logicplanes/kaeso/pull/2186))
- Settings pages of the account, an organization and the instance begin with their content 32 px below the title; the sentence under the title is gone. The button that adds something stands with its list, at the right end of the row above it or on the section's title line, and on a phone stays the round button in the bar. Sessions are split into this device and the others, with Sign out all beside the others; it was called Sign out everywhere, though this browser stays signed in. ([#2235](https://github.com/logicplanes/kaeso/pull/2235))
- The project and organization overviews lead with requests, tokens, cost and error rate side by side, each with its change, over one period of 7, 14 or 30 days that counts for the figures, the chart and the rankings. The period and the chosen figure stand in the address, and the device remembers each person's last choice. A change is not shown against days with fewer than 100 requests, where there is ten times as much now, or for a project younger than the days it would be held against, which says “Too new to compare”. In the UI library, `MetricTabs` takes `figures` and changes take `unit="points"`. ([#2206](https://github.com/logicplanes/kaeso/pull/2206))
- On an overview, the chosen figure stands over a line in its curve's colour, as wide as its column and right above the chart, instead of on a grey plate, and the figures share the chart's edges. The line slides to the next figure and takes its colour on the way; where the figures stand two by two it fades instead, and with reduced motion it changes at once. This is `MetricTabs` with `figures`; the pills of `MetricTabs` without figures are as they were. ([#2238](https://github.com/logicplanes/kaeso/pull/2238))
- On a phone the console has one bar of 48 px with the menu button, the page's name and at most two controls, and pages begin about 50 px higher. Menus, selects, pickers and forms come from the bottom of the screen, Back closes what is open one layer at a time before it leaves the page, and a list keeps its place when you come back to it. A key is made from the first step with Create now, offered only for the usual key. A project's key gets the shorter of the organization's longest lifetime and the project's as its proposal, and Models opens without waiting for the list of retiring models. ([#2207](https://github.com/logicplanes/kaeso/pull/2207))
- The console's sidebar has two parts: a narrow rail that always stays, with the organization, search, Home, Project, Settings, the documentation and your picture, and beside it the pages of the area you are in. Hiding the sidebar hides only its pages: press the area you are in, or `[`; Alt+1 to Alt+3 open the areas. A mark beside a page says what needs you, such as a budget over 90% used or a key about to expire. A phone has a menu that fills the screen, and Settings filter their pages by a word. In the UI library `AppSidebar` and `PhoneNav` are new. ([#2208](https://github.com/logicplanes/kaeso/pull/2208))
- Every window on a desktop keeps the console's sidebar rail at every width, with the ordinary header; only a phone, which is a finger and a screen narrower than 640 or lower than 480 pixels, has the menu that fills the screen. Under 960 pixels the pages of an area open over the page, with the button before the page's name, `[` or a press on the area you are in. A tablet has the rail too. The installed desktop apps show and hide the sidebar in small windows with the button they have, for Mac as well as for Windows and Linux. ([#2229](https://github.com/logicplanes/kaeso/pull/2229))
- On slow 4G with a phone's processor, a first visit to a page of a project shows its content 0.3 to 0.7 seconds sooner, for example request logs in 6.5 s instead of 7.2 s. No page in a project waits for the list of all projects any more, the model picker loads alone instead of with the whole Playground, and the overviews ask only for what they show. An organization's own two pages stay about as they were. ([#2214](https://github.com/logicplanes/kaeso/pull/2214))
- Members, API keys and Models open up to a second sooner on a slow connection, because dialogs, the details beside a list and tabs that aren't open load after the page, quietly once it stands or when the pointer, finger or focus reaches what opens them. When that code can't be fetched, for example after an update while the tab was open, the console says so and offers to reload, and the next press tries again. On a device that saves data it is loaded only when reached for. ([#2236](https://github.com/logicplanes/kaeso/pull/2236))
- The sidebar's first line in the UI library sets its own height and side room, now that the app for Mac no longer sets them. Nothing people see changes. ([#2244](https://github.com/logicplanes/kaeso/pull/2244))
- Updates `@tanstack/react-query` to 5.108.8 and `@modelcontextprotocol/client` to 2.6.0 in the console and the MCP views, and `@playwright/test` to 1.66.1. ([#2192](https://github.com/logicplanes/kaeso/pull/2192), [#2222](https://github.com/logicplanes/kaeso/pull/2222))
- The documentation's 72 console pictures, in English, German and Chinese, light and dark, and the README's two recordings show the console as it is in this release. The pictures are 1088 pixels wide instead of 1040. ([#2247](https://github.com/logicplanes/kaeso/pull/2247))

#### Gateway

- Long agent sessions take the gateway about 7% less processor time when their content is logged. An agent sends its whole conversation again with every turn; the request log now remembers which parts it has read, by hash, and reads only what is new. What is stored, left out and shown stays byte for byte as it was, and the peak memory stays the same. ([#2199](https://github.com/logicplanes/kaeso/pull/2199))

#### Console

- Lists keep their columns beside the sidebar: Providers shows “Last used” at 1280 px again and “Added” at 1536, the request log in Chinese shows the cost at 1280 and the key at 1728, and a provider's long name breaks into two lines instead of being cut. On a phone Providers reads like API keys and Models, with the keys under their provider. A transcription's length says it is audio, such as “4.2 s audio”, and the overview's period menu closes when a period is chosen. ([#2217](https://github.com/logicplanes/kaeso/pull/2217))

#### Documentation

- Diagrams in the documentation are drawn by Mermaid 13, with straighter lines, arrows that arrive upright, centred names in sequence diagrams and narrower top-to-bottom diagrams. The look stays Kaeso's. Three diagrams were rearranged: how the parts fit, how an update ends (two steps instead of five) and the updater's map. Pages with a diagram get lighter, by 2.5 kB compressed on average. ([#2201](https://github.com/logicplanes/kaeso/pull/2201))
- Four pictures on the documentation's page about the app for Mac show the app as it is now, in English, German and Chinese, light and dark: the console, the instance selector, Appearance and the sign-in page. ([#2246](https://github.com/logicplanes/kaeso/pull/2246))

### Fixed

- The console asks for the names it shows instead of whole lists. In an organization with 300 projects, 500 members, 700 keys in one project and three million requests, Models opens in about 2.5 seconds instead of 17, and request logs, analytics and the audit log ask for the names on screen in one request each. In the API, a project's `keys`, `members` and `service-accounts` and an organization's `members` take `ids`, 1 to 100 ids separated by commas. New `GET /platform/v1/orgs/{org}/service-accounts?ids=…` finds service accounts in any project of the organization. Ids that aren't there or aren't the caller's are left out without an error. ([#2197](https://github.com/logicplanes/kaeso/pull/2197))
- After an update from 0.7.4 or older, daily and monthly budgets keep what was used that day. Outside UTC, a daily budget started again at 0 when the new release ran, and a monthly one left out that day until the month ended, so more could be spent than the budget allows. Usage and cost totals were always right. West of UTC, a daily budget still counts only from the hour of the update on that one day. The upgrade guide says an install that must be updated by hand for 0.9.0 can go straight to a newer release. ([#2203](https://github.com/logicplanes/kaeso/pull/2203))
- Search (Ctrl+K) finds every key of a large project: it found only the first 100 and now asks the server where there are more, and keys, models and members each get their place among the 20 matches. With more than 20 projects, an organization's sidebar lists the five opened last in this browser and a link to all of them. In the API, a project's `keys` take `search`, part of the name or of the start and last four characters a key shows. Error messages the gateway stores now have Kaeso's own access and refresh tokens (`kso_…`) redacted as well. ([#2205](https://github.com/logicplanes/kaeso/pull/2205))
- A gateway goes on working with settings a newer release stored. After going back to an earlier release, or while two run side by side in a rolling update, a project keeps its models; a field the older gateway doesn't know, such as 0.11.2's “Audio cache read price”, used to keep it from loading any of them and is now left out. An alias with a route rule or step the gateway doesn't know refuses requests with 503 (529 in Anthropic's format). A guardrail with an unknown detector or action still refuses the project's requests. The API still refuses a field it doesn't know, and the upgrade guide says what to do before going back to 0.11.1 or older. ([#2213](https://github.com/logicplanes/kaeso/pull/2213))
- A switch moves when pressed and says on or off only once the change is saved: until then its thumb stands where pressed and its track is grey, with a spinner after 0.3 s, and a screen reader hears the old state. A refused change takes the switch back with the server's reason, and what the page says beside it changes with it. On a phone every field in a settings row, also a select, stands under its text. In the UI library `Switch` takes `saving`. ([#2215](https://github.com/logicplanes/kaeso/pull/2215))
- Choosing another period on a slow connection no longer draws days that aren't there yet as zero under the old period's figures: the page stays as it was, then all of the new period is there or placeholders of the same size stand in. The curve is drawn once, waiting at most 2 seconds for the days before. “3 API keys” counts the active keys that the page behind it opens on; switched-off and expired keys counted too. Analytics' figures get their change and the count of failed requests, and say “Previous 30 days” where they said “vs. prior 30 days”. ([#2216](https://github.com/logicplanes/kaeso/pull/2216))
- Choosing another period in Analytics, for a project and for an organization, no longer puts the new period's name over the old period's figures, or draws days that weren't there yet as zero and counts them in “per day on average”. The page stays as it was for 300 ms at most, a quick answer changes it at once, and what isn't in yet has placeholders of the same size. Sharing takes the period chosen. `UsageBreakdown` in the UI library has `loading`. ([#2242](https://github.com/logicplanes/kaeso/pull/2242))
- Switching project, its name in the sidebar and the page beside it now change together; on a slow connection the sidebar named the next project for up to a second while the page, its buttons and any open sheet were still the last project's. Choosing a project in the sidebar's menu moves at once, and its row loads the page ahead while the pointer rests on it. Where a person may not open the same page of the next project, the console goes on to the first page they may open and says which right is missing. Hiding the sidebar with `[` no longer covers the search with a tooltip. ([#2225](https://github.com/logicplanes/kaeso/pull/2225), [#2239](https://github.com/logicplanes/kaeso/pull/2239))
- A sidebar panel that lies over the page, on a tablet or in any window whose sidebar is hidden, goes when the page changes, in the same frame, instead of staying over the new page's title: a page of the panel, another project, the menus, the plus, search or going back. Escape and a press beside a list close only the list. A panel that stands beside the page never closes by itself. `AppSidebar` takes `page` in the UI library. ([#2245](https://github.com/logicplanes/kaeso/pull/2245))
- A console left open during an update keeps its page. A part loaded on demand that can't load, such as search, the shortcuts or a link's dialog, no longer turns the console into “Kaeso isn't answering” or “This page couldn't load”: the part leaves only its own place and a notice offers to reload. Where the part is the whole view, as in a breakdown, the message stands on the page. In the settings, the list of pages beside the page asks again with every change of area and says when it can't load. ([#2227](https://github.com/logicplanes/kaeso/pull/2227))
- With the console in German or Chinese, a page no longer stays in English beside a translated sidebar. This happened when a page was opened while the language was still loading, and after one failed request for a page's texts, which was never repeated. The opened page's texts are now part of the switch and the console asks once more; if the texts still can't load, the whole console stands in English rather than in two languages. ([#2230](https://github.com/logicplanes/kaeso/pull/2230))
- A budget counts every request, also one that ends while PostgreSQL is away or usage is being written. Requests that ended after PostgreSQL was unreachable for more than about 30 seconds were missing in their budgets for good. After Kaeso rebuilt a budget's counter, up to 10 seconds of usage could be missing until the period ended, and a budget shared by a group missed what its other members had used in those 10 seconds. Usage and cost were right all along. With several gateways, a rebuilt counter can still miss what the others used in the last 10 seconds. ([#2234](https://github.com/logicplanes/kaeso/pull/2234))
- A server's clock that ran ahead no longer uses up later budgets: usage recorded with a date to come no longer counts in budgets rebuilt until that day. While the clock is more than a day off, deleting organizations, sessions and rolling-budget quarter hours, giving up on videos and images, moving projects off models and key-expiry warnings wait, and the log says so. Request logs are the exception: ClickHouse deletes them by its own server's clock, and one ahead by more than the retention still deletes them too early. An install that reaches neither KPMR nor the releases, with PostgreSQL on the same server, still can't notice a wrong clock. ([#2241](https://github.com/logicplanes/kaeso/pull/2241))

#### Gateway

- The Models page of a project with hundreds of models no longer waits many seconds for its retiring models: Kaeso asks PostgreSQL once and ClickHouse once, side by side, instead of five times per model, so a project with 387 models, 87 retiring, goes from 14.3 seconds to 0.17. An organization's list of projects with retiring models asks once per hundred projects. The numbers are the same. If ClickHouse can't answer, the client apps are missing for all retiring models of that answer; before, only for those whose question failed. ([#2200](https://github.com/logicplanes/kaeso/pull/2200))
- `GET /platform/v1/orgs/{org}/limits/models` reads project catalogues a hundred projects at a time instead of one by one, so the models to choose from for an organization's limit come after 0.08 seconds instead of 1.6 in an organization with 300 projects. The answer is the same: the same models, once each, with the same names and marks for retiring ones. Called again, it takes 56 ms from the database instead of 27 ms from the cache. ([#2212](https://github.com/logicplanes/kaeso/pull/2212))

#### Console

- Pressing Escape right after copying a key closes its dialog instead of asking “Did you copy the key?” over a button that already said “Key copied”. This holds for everything Kaeso shows once: API keys, organization keys, keys of sources, webhook and guardrail secrets, provisioning tokens and share links. A secret that wasn't copied still asks before it leaves the screen. ([#2204](https://github.com/logicplanes/kaeso/pull/2204))
- On a slow connection the console no longer goes empty for a moment after a press: the page's name and loading bars stand there. Beside the sidebar the next page's name and bars come after 0.45 seconds instead of a second; in a small window they stay as they were, the name after 0.15 seconds and the bars after 0.3. A page that is there sooner simply takes the place of the last one. ([#2219](https://github.com/logicplanes/kaeso/pull/2219))
- On a phone, Back closes the open menu, picker or dialog also when the page changes in that moment on the first page of a visit; before, it sometimes did nothing and the next Back was taken wrongly. The fault came with this release's phone layout, which is in no earlier release. ([#2220](https://github.com/logicplanes/kaeso/pull/2220))
- Analytics shows one change for one number: the figures leave today out of a running period, and the rankings, “Changed the most” and the tables now compare whole days too. A change shows only with at least 100 requests in the days before, less than ten times as many now, and never one that rounds to nothing; failed requests change by points of the error rate, and a project whose first requests fall in the days before is “Too new to compare”. A day without requests has no error rate and no cache hit, so their curves no longer fall to 0% and tables show a dash. ([#2231](https://github.com/logicplanes/kaeso/pull/2231))

#### UI library

- Tables show names as soon as they have loaded, and sort by them. A table kept each value it had read from a row until the rows were new, so on a slow connection the log of tool calls could name its callers by ids for as long as the page stayed open. New columns now count as new rows, which holds for every table whose cells look up something that loads after the rows. ([#2198](https://github.com/logicplanes/kaeso/pull/2198))

#### Documentation

- The documentation's search finds pages by the words people type, such as “migrate from litellm” or “forgot password”. It knows other words for the same thing in English, German and Chinese, shows pages with the typed word first and the others in a group called Related, finds headings, and puts guides before pages for contributors. Lists of link cards such as “Next steps” are no longer results. The upgrade guide's Downgrade says which settings go first when going from 0.11.2 to 0.11.1: `idle_timeout` in the configuration file and every Audio cache read price a project has set. ([#2189](https://github.com/logicplanes/kaeso/pull/2189))
- The documentation says where Instance, Settings and Account are on a phone, in English, German and Chinese: Instance is under Settings in the menu, Organization settings is called Settings there, and Account is at the foot of the menu. The quick start opens Providers in the sidebar, or in the menu on a phone, and the console page explains that a page's main button is round on a phone and several others stand behind … ([#2237](https://github.com/logicplanes/kaeso/pull/2237))

## [0.11.2] - 2026-12-24

Version 0.11.2 changes how request costs are counted so they follow what providers bill, including early-ended streams, Claude compaction, realtime sessions and withheld videos. The gateway keeps idle connections longer, which avoids 502 answers behind load balancers, and a longer Kubernetes grace period now lets streams run on. Instance › System reports more causes of trouble, and replies that are cut off, blocked or refused reach apps in their own format. Nothing here requires a change when upgrading.

**Contributors:** @dvnold

**Full changes:** [v0.11.1...v0.11.2](https://github.com/logicplanes/kaeso/compare/v0.11.1...v0.11.2)

### Changed

#### Gateway

- The log, `Instance › System` and the last-error fields show the address of a mirror only up to the first path part that looks like a key or token, followed by an ellipsis. This applies to mirrors of the KPMR catalogue and of the exchange rates. The user name, password and query were left out already, and lines already in the log stay. ([#2180](https://github.com/logicplanes/kaeso/pull/2180))

#### Documentation

- Troubleshooting has three new entries, in English, German and Chinese: a full disk, a wrong server clock, and an updater that is gone because `.env` lost its updater profile line, with how the installer puts it back. ([#2187](https://github.com/logicplanes/kaeso/pull/2187))

### Fixed

- Raising `gateway.terminationGracePeriodSeconds` now gives streams that time; the gateway used to end them 30 seconds after the signal whatever the value. The chart passes the time on through `KAESO_SHUTDOWN_GRACE`, and with the defaults nothing changes. A `KAESO_SHUTDOWN_GRACE` or `shutdown_grace` of your own goes first, and with `gateway.extraEnvFrom` the chart sets none. The Kubernetes page now also covers restarting gateways after a Secret changes and finishing an upgrade that broke off. ([#2167](https://github.com/logicplanes/kaeso/pull/2167))
- Analytics lists models, keys, members and projects that had requests in the period before and none now under "Changed the most", with "↓100%". On a phone, a breakdown ranked by Tokens or Error rate shows that column, names and reasons take a second line before being cut, and a failed request says why right after its status. Nothing changes on a desktop. The Windows and Linux app says so when the demo can't be reached. ([#2172](https://github.com/logicplanes/kaeso/pull/2172))
- The gateway keeps an idle connection for 620 seconds instead of closing it after 30, which avoids 502 answers when a load balancer reuses a connection just as the gateway closes it. The new `KAESO_SERVER_IDLE_TIMEOUT` changes that. Once more than half of `KAESO_SERVER_MAX_CONNECTIONS` are taken, connections idle longer than `KAESO_SERVER_HEADER_READ_TIMEOUT` (30 seconds as before) are closed within 5 seconds. An install that has `KAESO_SERVER_HEADER_READ_TIMEOUT` set keeps ending idle connections after that value, as before, unless `KAESO_SERVER_IDLE_TIMEOUT` is set too. The console image's server also keeps idle connections for 620 seconds instead of 310. ([#2174](https://github.com/logicplanes/kaeso/pull/2174))
- When an app speaks one format and the provider another, the app now learns in its own format that a reply was cut off, blocked or refused. A stream survives a strict tool call that Claude breaks off, which used to end every app's stream with an error. Forced tool calls run in apps built on Anthropic's SDK when a Chat Completions provider answers, and an OpenAI refusal is a refusal in Anthropic and Gemini apps. The Gemini 4 effort `xhigh` is no longer lowered to `high`, and a Gemini stream that brings nothing is an error. A reply that stays in its format reaches the app as the provider wrote it. ([#2175](https://github.com/logicplanes/kaeso/pull/2175))
- What's new shows a pre-release only on installs whose Releases setting is Stable and pre-releases; the release an install runs always shows. A pre-release whose name ends in "(withdrawn)" is left out like a draft on installs that read their releases from GitHub or a copy of its list, so automatic updates on the pre-release channel can no longer pick it. ([#2176](https://github.com/logicplanes/kaeso/pull/2176))
- When ClickHouse is away and the request log buffer is full beyond `KAESO_LOGS_BUFFER_SIZE`, the gateway's log now says how many rows it dropped, at most once a minute. The Health and metrics page gains a table of what happens while PostgreSQL, Valkey or ClickHouse is away, and Requirements says how much disk PostgreSQL needs. ([#2177](https://github.com/logicplanes/kaeso/pull/2177))
- `Instance › System` now starts with "What to check" and flags a server clock more than a minute off, a full PostgreSQL disk, a full ClickHouse disk and a ClickHouse that refuses its password. A refused authenticator code now says the server's clock is wrong instead of the device's, a full PostgreSQL disk gives 503 instead of 500, and the gateway's log says why PostgreSQL can't be reached. ([#2179](https://github.com/logicplanes/kaeso/pull/2179))
- A request costs what its provider bills in more cases. A stream that ends early costs what the provider had written by then, and a non-streaming request that ends without an answer costs its input counted from text, pictures and pages rather than body size. A blocked reply costs what the provider billed, Claude's compaction counts, Claude's fast mode costs twice the price and its US-only inference 1.1 times, and OpenAI's flex costs half. A reply OpenAI bills at a tier KPMR lists no price for, such as `fast` or `priority`, shows its cost as unknown. Web searches in a Message Batch cost the full price. Amounts already recorded stay as they are. ([#2184](https://github.com/logicplanes/kaeso/pull/2184))
- A realtime session that ends mid-reply costs what OpenAI made of it: Kaeso cancels the reply, waits up to 3 seconds for OpenAI's count, and otherwise estimates it and marks the usage as estimated. Transcripts count at KPMR's price for the transcription model, and cached audio can have its own price, which a project can set as "Audio cache read price". A video SpaceX withheld under its usage guidelines costs what a finished one does and still ends as failed with `moderation_blocked`. A fresh install starts with KPMR's model data as of 24 December 2026, 4,584 models. Amounts already recorded stay. ([#2195](https://github.com/logicplanes/kaeso/pull/2195))

#### UI library

- The examples on the UI library's showcase site now compile as they are when copied, with imports, data and parts included; 84 of 116 did not before. Three import lines naming parts the package doesn't export are gone, the installation page is corrected for Next.js and most routers, and search leads with a component's own name. German and Chinese pages load much less text up front. The pages look as before. ([#2185](https://github.com/logicplanes/kaeso/pull/2185))

## [0.11.1] - 2026-12-24

Version 0.11.1 fixes two problems. A Helm upgrade that is stopped midway no longer loses the generated master keys, and an upgrade now stops instead of creating new keys if the Secret is gone. The console no longer stays empty now and then when a project's page is opened for the first time over the network.

**Contributors:** @dvnold

**Full changes:** [v0.11.0...v0.11.1](https://github.com/logicplanes/kaeso/compare/v0.11.0...v0.11.1)

### Fixed

- `helm upgrade` leaves the Secret with the generated master keys alone. Before, every upgrade deleted it and made it again, so an upgrade stopped midway, such as with Ctrl+C or by a cancelled pipeline, left no Secret and the next one made new master keys; the provider keys and other secrets Kaeso had stored could then only be read with a copy of the old ones. If the Secret is gone, an upgrade now stops and says so instead of making new keys. An upgrade that bundles a further store first makes `<release>-generated-copy`, which holds the same secrets in the same namespace and stays only if Helm is stopped in between. Installs with `masterKeys.existingSecret` were never affected, and the Kubernetes page says how to save the whole Secret and put it back. ([#2165](https://github.com/logicplanes/kaeso/pull/2165))

#### Console

- A project's page no longer stays completely empty until it is reloaded the first time a browser opens the console or after an update. It happened in about 1 of 17 first loads of Limits and Request logs over a line with 40 ms and 20 Mbit/s, and never with the server on the same machine. The release before 0.11.0 doesn't have it. The console now shows "Opening Kaeso…" when there is no page yet. ([#2166](https://github.com/logicplanes/kaeso/pull/2166))

## [0.11.0] - 2026-12-24

This release adds Hetzner Inference as a built-in provider and `KAESO_API_URL`, which gives the model API its own hostname. The console's overview, analytics, settings and list pages are redesigned, with Kaeso's own icons throughout. Built-in guardrail masking is faster and keeps found values out of whole log entries, and the gateway's log no longer holds mirror credentials or long provider error text. One change is breaking, for code that imports single icons from the UI library's `octicons` entry.

- **Breaking:** Only for code that uses Kaeso's UI library: `@logicplanes/kaeso-ui/octicons` is gone, and single icons come from `@logicplanes/kaeso-ui/drawings`, 39 of them by a new name, which the pull request lists. A filled icon of your own needs `fill: "currentColor"` and `stroke: "none"` on its shape, or it is drawn as an outline. Every name in `icons` keeps working. ([#2128](https://github.com/logicplanes/kaeso/pull/2128), [#2163](https://github.com/logicplanes/kaeso/pull/2163))

**Contributors:** @dvnold

**Full changes:** [v0.10.7...v0.11.0](https://github.com/logicplanes/kaeso/compare/v0.10.7...v0.11.0)

### Added

- Hetzner Inference is a built-in provider (`hetzner`). An organization adds a Hetzner inference token under Providers, and its projects call Hetzner's open models from any app format: Chat Completions by default, Anthropic Messages sent as they came, Responses apps through Chat Completions unless a model's Sends as value chooses Hetzner's Responses API, and embeddings with `BAAI/bge-m3`. Hetzner's plain-text errors reach apps as what they are, and fields Hetzner takes without acting on, such as `store`, `metadata` or `service_tier`, are refused before sending. ([#2113](https://github.com/logicplanes/kaeso/pull/2113))
- `KAESO_API_URL` gives the model API a hostname of its own: it serves `/v1`, `/v1beta` and `/v2` and answers 404 to everything else, so the console can sit behind a sign-in proxy that apps never meet. The bundled Caddy and the Helm chart (`apiUrl`) support it, and console snippets and `kaeso setup` use the new address. `KAESO_PUBLIC_URL_SERVES_API` set to `false` takes the model API off the console's hostname, and an app still using it gets status 421 with the address to use; the default is `true`. Without `KAESO_API_URL` nothing changes. ([#2131](https://github.com/logicplanes/kaeso/pull/2131))

### Changed

- Every icon in Kaeso is its own drawing, with one thin line, and the selected page's icon is filled. ([#2128](https://github.com/logicplanes/kaeso/pull/2128))
- The overview, Analytics, Reliability and Cost pages lead with one large chart and rankings instead of grids of figure boxes. On the overview, requests, tokens, cost and error rate are tabs over one figure and a daily chart that compares the period with the one before. Charts run the full width with the period before dotted, the current page in the sidebar is a raised plate, the release banner is one slim row, and the project list shows each project's 14-day trend and 30-day cost where the person may see them. ([#2120](https://github.com/logicplanes/kaeso/pull/2120))
- The app for Mac opens its instance selector with a welcome on first start, and the selector is wider with 56px rows that show each instance's initial and its name over its address. Connection problems get a larger title and message, and a port web pages can't use, such as 9, now says so instead of leaving a blank window. Loading follows the Mac's light or dark setting when it changed since the last launch. The title bar and the menus are unchanged. ([#2122](https://github.com/logicplanes/kaeso/pull/2122))
- The app for Windows and Linux opens with a welcome on first start and lists instances with the name over the address in rows at least 56px high, with a Back button that does what Esc does. A connection problem stays on screen while the app tries again, instead of flipping to Connecting every five seconds, and Connecting can be left with Switch instance. Every fixed menu item has an access key in English, German and Chinese, the window narrows to 360px, and on Windows the menu bar follows a switch between light and dark while the instance list is open. ([#2126](https://github.com/logicplanes/kaeso/pull/2126))
- Settings pages for organization, project, account and instance are wider, with each section's heading beside its rows on a wide window, and on a phone a page's action stands beside its title. Members, groups, invitations and roles have taller rows. On a phone, the audit log is grouped by day and each row says what happened, who did it, to what and when, and MCP servers show their address, connection and tool count. Tools › Connect lists the portal address, each client and the API key as rows with their own buttons. ([#2129](https://github.com/logicplanes/kaeso/pull/2129))
- The Analytics Breakdown pages, for an organization and a project, open with the chosen metric: a chart by day, week or month against the period before, or for any other grouping a ranking of the five largest rows with value, share and change. The table stays below with every row, and the CSV download follows the table. The logs a row opens now cover the same UTC days the row counts. ([#2130](https://github.com/logicplanes/kaeso/pull/2130))
- The app for Mac draws only Kaeso's own icons, the ones the console uses, with no SF Symbol left in the instance selector, connection problems, title bar or find bar. Menus keep to words, and the docs' pictures of the app are retaken. macOS's window buttons and dialogs are unchanged. ([#2134](https://github.com/logicplanes/kaeso/pull/2134))
- The console image is about 25 MB to download instead of 45, and the Caddy that serves the console and answers every request of a Compose install goes from 2.11.7 to 2.11.9 and is checked for known problems every hour. A request whose `Host` is not a host name, such as `..`, gets 400 before any route runs; everything else answers as before. The updater's `sigstore` moves to 0.16, and the Valkey image to 9.2.2. ([#2135](https://github.com/logicplanes/kaeso/pull/2135))
- Request logs show a chart above the list of when requests came and how many failed, and on a phone each request takes two lines with its model, status, start, duration, cost and tokens. API keys and Models rows show requests and cost of the last 30 days from 1280px, with a 14-day line from 1440px, and each provider key shows its cost of the last 30 days. Limits get a wider meter with the share used beside it. Models' rows no longer carry the API format tag; the model's sheet still has it. ([#2142](https://github.com/logicplanes/kaeso/pull/2142))
- API keys and Models show each row's cost of the last 30 days in windows from 640 to 1279 px too; without the right to see costs, the column shows requests instead. In Models the cost takes the place of the release month, which stays when the list is sorted by newest release. Tables on a phone drop the resize lines in their headings, and groups on a phone show the group's name across the whole row. ([#2160](https://github.com/logicplanes/kaeso/pull/2160))
- In German and Chinese the console opens sooner, above all on a slow connection: the sign-in page's JavaScript drops from about 207 kB to about 175 kB compressed, and the first page after it by about 33 kB. The translations of the gateway's error messages now load with the first error that needs them. English pages load what they did before, and errors still read in the console's language; a page that couldn't fetch the translations shows the gateway's English. ([#2154](https://github.com/logicplanes/kaeso/pull/2154))
- The console no longer stalls while a reply with a very long run of joined words, such as `snake_case_name_` repeated without a space, streams in: ten streamed pieces at 20,000 characters took 1.7 seconds and now take 48 ms, because `marked` moves to 18.4.2. Kaeso also builds with newer releases of dependencies such as `xml-sec` 0.10.1, `jsonschema` 0.66.1, `maud` 0.28 and `react-day-picker` 10.0.3. SAML answers are accepted and refused as before, and everything else looks and works as before. ([#2161](https://github.com/logicplanes/kaeso/pull/2161))
- Updates the Python packages in the end-to-end test requirements: `anthropic` to 2.22.0, `elevenlabs` to 2.84.0, `google-genai` to 3.11.1, `openai` to 3.72.0 and `pyyaml` to 6.0.5. ([#2153](https://github.com/logicplanes/kaeso/pull/2153))

#### UI library

- The `@logicplanes/kaeso-ui/octicons` entry is removed, and single icons are imported from `@logicplanes/kaeso-ui/drawings`, 39 of the 101 names under a new one. Every name in `icons` keeps working. ([#2163](https://github.com/logicplanes/kaeso/pull/2163))

#### Documentation

- The Performance page and the README show the 0.10.7 benchmark over 20 paired rounds against 0.10.6 and 0.8.0. With request logs off, 0.10.7 serves 7,957 requests a second against 5,004 for 0.10.6 (+59.0%) and uses 37% less CPU per request; with request logs on, 6,904 against 4,187 (+64.9%), a setup that missed one of the room checks set before the run, which the page says. The numbers are not comparable with earlier runs, because the load had more CPUs. ([#2136](https://github.com/logicplanes/kaeso/pull/2136))

#### Self-hosting

- Updates the Go modules `x/crypto` to 0.62.0 and `x/oauth2` to 0.38.0 in the console's bundled Caddy. ([#2148](https://github.com/logicplanes/kaeso/pull/2148))

### Fixed

- An update that GitHub's request limit stops now says so, with the time GitHub answers again, instead of saying the release's signatures didn't check out; nothing is installed, as before, and Update now or the next update window tries again. The Platform API gives the reason `rate_limited` with the time in `detail`. When GitHub or the image registry doesn't answer, the update says the files or images couldn't be downloaded; a missing or wrong signature still says so. An install whose firewall blocks the new host that holds the attestations keeps updating, because the updater then asks once more with the older GitHub API version. ([#2118](https://github.com/logicplanes/kaeso/pull/2118))
- The console shows a page's frame and placeholders at once while its data loads, also on setup, sign-in and sign-up, instead of a white page or the last page. A filter or another period keeps the page and the focus while its rows load. Add models shows whole model names, API keys keeps its title on a narrow window, an alias with a long name keeps its Audit log tab, and the project's audit log names prompts, prices, shared links and the project instead of ids. ([#2123](https://github.com/logicplanes/kaeso/pull/2123))
- `kaeso audit list` and `kaeso audit show` name the member who acted by email address, and `kaeso system audit` every user, instead of an id; `--json` is unchanged, and someone who has left the organization keeps the id. `--actor` takes a member's email address and the id of an API key or platform key, and the Platform API's `actor` filter takes these ids too. `kaeso key create` and `kaeso key rotate` take `--expires` with 1, 7, 30 or 90 days, a date or `never`; `--expires-in-days` and `--expires-on` stay. ([#2137](https://github.com/logicplanes/kaeso/pull/2137))
- Deleting a Message Batch while Kaeso is still recording its results answers 409 with the error type `conflict_error`, as Anthropic documents it, instead of 400 `invalid_request_error`, so the Anthropic SDKs try again. The same holds in every format where Kaeso meant 409: a file, a batch, a video, an image generation or a stored response whose provider key was replaced since; there trying again doesn't help, so these carry `x-should-retry: false`. A provider's own 409 reaches apps as before. ([#2138](https://github.com/logicplanes/kaeso/pull/2138))
- The console asks before unsaved changes or a secret shown once are lost. Escape, the close button and a press outside ask Close without saving? as soon as a form was changed, such as a role's rights, a group, a budget, a webhook, a guardrail or a key's models. A source's key, a webhook's signing secret, the provisioning (SCIM) token and a shared link not yet copied now ask Close without copying or Go back until the secret is copied. On a phone the top bar names the project, and the audit log shows the whole action and what it was done to. ([#2139](https://github.com/logicplanes/kaeso/pull/2139))
- A replaced gateway now has time to record the usage of requests still running. The Railway and Render templates ask for the 75 seconds the Compose package gives, and on Google Cloud Run, where 10 seconds is fixed, the gateway ends open requests after 5 so it can record them. On AWS (managed) the gateway and console keep idle connections for 310 seconds, and the Helm chart with ingress-nginx uses 75 instead of 30 seconds unless `KAESO_SERVER_HEADER_READ_TIMEOUT` is set. Dokploy container logs are limited to five files of 10 MB each. An existing project takes the change by applying the release's template again. ([#2140](https://github.com/logicplanes/kaeso/pull/2140))
- Under heavy load the request log keeps the entries of long agent sessions: an entry now counts what it holds in the `logs.buffer_size` buffer instead of the full conversation, so the oldest entries are no longer dropped while ClickHouse takes every write. Requests that name the same history share one copy while they wait; with 64 clients and 300 kB conversations with content logged, peak memory fell from a median of 983 MB to 482 MB. A stored history part whose checksum ends in a zero byte no longer shows as a placeholder. ([#2147](https://github.com/logicplanes/kaeso/pull/2147))
- Rankings show the ring around the keyboard's current row, also on the first row. When usage can't load, the overviews, Reliability and Cost and efficiency show a dash instead of $0.00 or 0, and rankings say so with Try again. On a phone rankings give names more room, shares below half a percent read less than 1%, and in the app for Windows and Linux a mistyped address can be corrected in the field, which keeps the focus after a wrong address. ([#2158](https://github.com/logicplanes/kaeso/pull/2158))

#### Gateway

- The first reply after a pause of more than 30 seconds no longer waits for PostgreSQL, and a busy gateway no longer stalls when many finished requests ask at once whether the organization has a source. The answer is kept and loaded ahead of time, and a new, changed or archived source counts at once on every gateway instead of up to 30 seconds later. A whole request after 34 seconds without one takes a median of 1.4 ms instead of 20.3 ms with PostgreSQL 5 ms away. ([#2145](https://github.com/logicplanes/kaeso/pull/2145))
- Apps connected to a project's MCP portal, such as Claude, stay signed in instead of being signed out about a day after they first registered. The hourly cleanup removed apps that registered and were never used, counted only Kaeso's own MCP server as use, and took the portal sign-ins with the app. An app that never signed in, or whose sign-ins have all ended, still goes after a day. Portal codes and access tokens that ended more than a day ago are now deleted too, 5,000 at a time on the first cleanup after the update. ([#2149](https://github.com/logicplanes/kaeso/pull/2149))

#### Console

- In the app for Mac, console pages in German and Chinese are fully in the chosen language, no longer partly in English. A window with tabs asked which pages to translate before the tabs were known, so the pages never got their texts; it now asks once the tabs are known. ([#2132](https://github.com/logicplanes/kaeso/pull/2132))
- The project list leaves a cost blank when usage couldn't load, instead of showing $0.00. Analytics over one or two days shows days instead of hours once the request log no longer holds a day that had requests, and leaves out the line of the period before if only it has expired. A period without requests still draws the period before. ([#2146](https://github.com/logicplanes/kaeso/pull/2146))

#### Documentation

- The steps for restoring PostgreSQL and for going back to an older release restore the backup into an empty database that is swapped in once the whole dump is in, instead of a clean restore over the database in use, which after an update that migrated it left tables of both releases and made the install impossible to update again. A dump that can't be read changes nothing. The docs also cover setting ClickHouse back, PostgreSQL you run yourself and Kubernetes, and say that restoring the same dump again with the new steps makes an install restored the old way updatable again. ([#2144](https://github.com/logicplanes/kaeso/pull/2144))

### Security

- Built-in guardrail rules mask a request with many different values in time that grows with their number: 100,000 took almost two minutes, in which other requests had to wait, and take a quarter of a second. Where such a rule masks, a request with more than 250,000 different values is refused. Rules that mask, or that have Mask in the request log on, now mask every part of a log entry, also where the model repeats a value in its reasoning, a refusal or a citation, where a provider quotes it in an error, and where values overlap. Entries already in the log, and exports and datasets made from them, stay as stored; the guardrails page says how to delete them. ([#2124](https://github.com/logicplanes/kaeso/pull/2124), [GHSA-qrf2-9qmq-26f5](https://github.com/logicplanes/kaeso/security/advisories/GHSA-qrf2-9qmq-26f5), [GHSA-9qh2-4h4w-qq76](https://github.com/logicplanes/kaeso/security/advisories/GHSA-9qh2-4h4w-qq76))
- The user name, password or token in the address of a mirror stays out of the gateway's log, the console and the API, a secret of the wrong type in the TOML file is no longer quoted at start, and of a provider's error message, which can quote part of a prompt, the gateway's log keeps at most 300 bytes, without anything that looks like a key. Lines already in the log stay. Instance › System also lists settings that are valid but likely a mistake, such as a proxy that isn't trusted or a Valkey that drops limit counters, with what to do. ([#2143](https://github.com/logicplanes/kaeso/pull/2143), [GHSA-r654-296x-pcfx](https://github.com/logicplanes/kaeso/security/advisories/GHSA-r654-296x-pcfx))

## [0.10.7] - 2026-12-23

0\.10.7 makes the released gateway images use less CPU in the release's benchmark, through a recorded profile built into each release and two smaller gateway changes. Updates and starts are more dependable: an update survives Docker Compose run by hand, a gateway told to stop while it starts now stops, and `kaeso up` and the installer say what is true. The Helm chart gains settings for the migration Job in a service mesh. No change is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.10.6...v0.10.7](https://github.com/logicplanes/kaeso/compare/v0.10.6...v0.10.7)

### Changed

- Each release now builds the `kaeso-gateway` images with a recorded profile (profile-guided optimization). In the release's benchmark against a mock provider, a small non-streamed request takes 30 to 43% less CPU, and the images shrink from 149 to 138 MB on amd64 and from 148 to 140 MB on arm64. The gain depends on the machine and is smaller in real use, where most of a request's time is the model's. A build from a checkout and development builds need no profile and are unchanged. ([#2103](https://github.com/logicplanes/kaeso/pull/2103))
- A small model request takes the gateway 1 to 3% less CPU, because the released build no longer copies 64 KB of its own state for each request. What the gateway does with a request doesn't change, and peak memory shows no difference. In the benchmark against a mock provider this is a little more room on the same machine; the pull request says nobody will notice it in real use. ([#2111](https://github.com/logicplanes/kaeso/pull/2111))
- Long requests, such as a coding agent's turn with its whole conversation, take the gateway less CPU, because the conversation is read once less for the log and, when the body has no whitespace to count, only skipped over for the limits. Measured on arm64 with request logs on: about 4% less for a 57 KB agent turn. With logs off, and for a 300 KB session, repeated measurements show no certain difference. Replies, logs and peak memory are unchanged. The same limits refuse the same requests, but two kinds of unreadable body can get the other of two messages that both answer 400. ([#2112](https://github.com/logicplanes/kaeso/pull/2112))

#### Documentation

- The Performance page no longer presents small differences between versions from three rounds as findings and reports a paired test of 20 rounds instead. It says that at full load 0.10.6 is slower than 0.8.0, serving 7.1% fewer requests a second with request logs on and 5.6% fewer with them off, and using more CPU and memory. Available in English, German and Simplified Chinese. ([#2101](https://github.com/logicplanes/kaeso/pull/2101))

### Fixed

- `kaeso up`, `kaeso restart` and the installer no longer say an older release can't take over its data when no migration lies between it and the newer gateway: they ask the databases and start the older release only when no migration lies between and the databases agree. When that can't be told they go on with the newer release and say so; going back over a migration stays refused. On a real domain the installer now tells apart Kaeso not answering (exit code 1) from Kaeso answering while the domain doesn't reach it yet (exit code 0, with the reason). `--no-updater` is now kept in `.env`, and the new `--updater` turns the updater on. ([#2104](https://github.com/logicplanes/kaeso/pull/2104))
- A fresh Helm install can finish its migration, also in a service mesh. When something between Kaeso and ClickHouse answers in its place, `kaeso-instance migrate` and the gateway log name it with its status, `server` header and first words, and `/readyz` adds `clickhouse_reason` with the status alone. The migration waits up to a minute for ClickHouse. The chart adds `migrations.serviceAccount`, `migrations.podLabels` and `migrations.podAnnotations`, and the bundled stores' Services name their protocol with `appProtocol`. ([#2105](https://github.com/logicplanes/kaeso/pull/2105))
- An update survives Docker Compose being run by hand in the install's folder while the updater installs a release: the updater reads the containers right before it stops them and puts back a new container Compose removed. After the update has ended it keeps watching for 60 seconds longer than the stop timeout and puts back a service whose new container Docker killed or removed. `kaeso up` now says what it waits for, when that changes and once a minute with the time so far. It and the installer also go on with the release the data belongs to when an update was cut short at an early step after its gateway had migrated the database, instead of starting the older one. ([#2109](https://github.com/logicplanes/kaeso/pull/2109))
- A gateway told to stop while it starts now stops instead of running on until Docker or Kubernetes kills it, because it listens for SIGTERM and Ctrl-C before it reads its settings. It stops at once while it waits for PostgreSQL or for another gateway's migrations; while it runs PostgreSQL migrations itself, it finishes them and then stops. It exits with 0. Outside a container, the signal now also lets a starting gateway finish its migrations, and a second Ctrl-C doesn't end it sooner. ClickHouse migrations, which run beside the serving gateway, still end on a stop as before. ([#2115](https://github.com/logicplanes/kaeso/pull/2115))

### Security

- The showcase's SVG optimizer now goes through `domutils` 4.1.2, which closes five advisories in the earlier `domutils`, among them quadratic time on deeply nested documents. The package runs only while the showcase is built, on the repository's own SVGs, and the advisories weren't reachable with untrusted input. Nothing changes for people who use Kaeso. ([#2100](https://github.com/logicplanes/kaeso/pull/2100))

#### KPP

- Requests and answers with thousands of fields in one object are read in time that grows with their size. The check that no field appears twice now uses a set past a small number of fields. Small objects are read as before, and the result is the same for every request. ([#2107](https://github.com/logicplanes/kaeso/pull/2107), [GHSA-wc6x-627m-wjr8](https://github.com/logicplanes/kaeso/security/advisories/GHSA-wc6x-627m-wjr8))
- Decision requests are answered when an asset has a short or common name, such as `image`, while the state holds an image part; Kaeso finds the name it gives that image in a single look at the text. Where even the second form of names can't be told apart from the app's own, for example assets called `a` and `A`, the request is refused with a 400 on `assets` that asks for longer names. ([#2106](https://github.com/logicplanes/kaeso/pull/2106), [GHSA-4p5g-rpgm-5fvj](https://github.com/logicplanes/kaeso/security/advisories/GHSA-4p5g-rpgm-5fvj))

#### CLI

- The command line shows control characters in names and messages, such as a key's name or the model an app asked for, as `�`, and the terminal no longer acts on them. Line breaks, tabs, letters of every language, emoji and the command line's own colours stay as they are. A raw answer written to a file or another program stays byte for byte, and `--json` holds the same values with control characters written as JSON escapes. ([#2108](https://github.com/logicplanes/kaeso/pull/2108), [GHSA-p82c-v5jr-9232](https://github.com/logicplanes/kaeso/security/advisories/GHSA-p82c-v5jr-9232))

## [0.10.6] - 2026-12-22

0\.10.6 is mostly about updating a self-hosted install safely. `kaeso` commands and the installer now coordinate with the updater, repair installs an update left halfway, and report success only when Kaeso answers. Refusals for rights that agents never get now name a way that works, and `kaeso logs` explains a stopped install. No change is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.10.5...v0.10.6](https://github.com/logicplanes/kaeso/compare/v0.10.5...v0.10.6)

### Changed

#### Documentation

- The README and the Performance page show the Kaeso 0.10.5 run of ai-gateway-bench instead of the 0.10.4 run, in English, German and Simplified Chinese. The page compares 0.10.5 with 0.10.4, 0.10.3 and 0.8.0 on one machine and says where other gateways are ahead. ([#2096](https://github.com/logicplanes/kaeso/pull/2096))

### Fixed

- `kaeso webhook create`, `update`, `test`, `secret` and `delete` need `webhooks.manage`, which an instance never gives to an agent, so a `kaeso login` sign-in can't run them. They now refuse at once, without asking the instance, and name the console or a platform key with `--org`; the exit code stays 5, and with a platform key they work as before. `provider-key create --auth-method aws_role` is no longer offered. Help and reference examples now name only existing values and paths, such as `key.create`, `instance.settings_update`, `me` and `me/keys`, and the webhook help lists all 14 events. ([#2088](https://github.com/logicplanes/kaeso/pull/2088))
- Agents get no MCP tools for what no agent may do: adding, changing, testing and deleting webhooks, replacing their secret, transferring ownership and calling a project's tools through the Platform API. A call by name is answered like any unknown tool, and `get_org_webhooks` and the other reads stay. Refusals for `webhooks.manage`, `org.ownership.transfer` and `tools.use` no longer say the user can grant the right. The OpenAPI document no longer lists `agent` for these operations, and the console drops five agent-only error texts in German and Chinese. ([#2090](https://github.com/logicplanes/kaeso/pull/2090))
- `kaeso update`, `up`, `down`, `restart` and `local remove` wait and show progress while the updater installs a release, and keep the updater still while they work. They no longer recreate containers the updater is switching, which could leave Kaeso down. `kaeso up`, `restart` and `update` clear away containers an update that broke off left behind, and `kaeso status` fails when an install isn't healthy. An update is set aside when its updater can't be started, isn't healthy within two minutes or stays in one step for an hour and a half. ([#2091](https://github.com/logicplanes/kaeso/pull/2091))
- The installer, run with `--update` or again in an existing install, waits for an update the updater is installing and keeps the updater still while it works. Run again, it repairs an install an update left halfway by clearing away the interim and `-previous` containers of the install's own Compose project and stopping an unhealthy `docker-proxy`. No volume is touched. The page on updating by hand says to check first that no update runs. ([#2092](https://github.com/logicplanes/kaeso/pull/2092))
- `kaeso logs` of a stopped install says that it isn't running and how to start it with `kaeso up`, and exits with 1 instead of printing nothing and exiting with 0. Logs go with the containers when `kaeso down` removes them; an install whose containers only stopped still shows its logs. ([#2093](https://github.com/logicplanes/kaeso/pull/2093))
- `kaeso update` ends well only when the release runs and answers, and starts what isn't running; an install stopped with `kaeso down` stays stopped. `kaeso up`, `kaeso restart` and the installer run again no longer go back behind a release that changed the database; they go on with the newer release, or start nothing and name `kaeso update` when that can't be told. After starting, both check that Kaeso answers for up to a minute, and the update page goes away once no update runs. `kaeso version` works for an account without a home folder. ([#2097](https://github.com/logicplanes/kaeso/pull/2097))

## [0.10.5] - 2026-12-22

0\.10.5 follows up on the coding agent controls of 0.10.4. Stopping an agent session is more dependable and is logged consistently, `kaeso setup` copes with broken settings files and repeated runs, and the CLI gets better output and help. Several gateway changes bring request overhead back down after 0.10.4. No change is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.10.4...v0.10.5](https://github.com/logicplanes/kaeso/compare/v0.10.4...v0.10.5)

### Changed

- The README's speed chart and number strip show the Kaeso 0.10.4 run of ai-gateway-bench. ([#2064](https://github.com/logicplanes/kaeso/pull/2064))
- `kaeso setup` keeps a tool's key when it is the signed-in person's own active key of the chosen project, doesn't expire within a week and can call every model the settings would list; the line then says nothing changed. After setting a tool up it checks the key with one real request in the tool's own format, and a failed check is a note, not a failure. It names settings in the repository, the administrator's settings and shell variables that would win over the setup, updates a Codex or OpenCode provider that already points at the same instance instead of adding a `kaeso` one, and on a terminal asks which tools to set up. `--yes` asks nothing. ([#2069](https://github.com/logicplanes/kaeso/pull/2069))

#### CLI

- `--help` of `kaeso login`, `key create`, `key archive`, `limit create`, `request list`, `request follow`, `usage show`, `session stop`, `price set` and `api` ends with examples to copy. The heading is translated and the commands are the same in every language. ([#2078](https://github.com/logicplanes/kaeso/pull/2078))

#### Documentation

- The Performance page shows the Kaeso 0.10.4 run of ai-gateway-bench beside 0.10.3 and 0.8.0 on one machine, in English, German and Simplified Chinese. The run used a different CPU model than the 0.10.3 run, so absolute numbers moved for every gateway. ([#2067](https://github.com/logicplanes/kaeso/pull/2067))

### Fixed

- A session whose requests a source only reports, such as Claude Code calling Anthropic itself, can't be stopped by Kaeso. The console no longer offers Stop session for it and says why, and `POST /orgs/{org}/projects/{project}/sessions/{session}/stop` refuses it with 409 and the error type `session_not_carried`, storing no hold. A session with requests of both kinds can still be stopped. `GET …/logs/sessions` gains `observed` per entry, and `kaeso session stop` shows the API's message. ([#2066](https://github.com/logicplanes/kaeso/pull/2066))
- `kaeso setup` no longer stops at the first tool whose settings it can't change. Each tool gets its own outcome, the others are set up anyway, and no key is made for a failed one. JSON settings are edited in place, keeping comments, trailing commas, indentation, line endings and a byte order mark, so OpenCode's `opencode.jsonc` and a commented Gemini CLI `settings.json` are now changed instead of refused. A setting of an unexpected type, an unreadable file and similar cases leave the file as it was and are named with line and column. If a write fails halfway, that tool's files are restored. `by_hand` in `--dry-run --json` is gone. ([#2068](https://github.com/logicplanes/kaeso/pull/2068))
- In the request inspector, Add to a dataset is disabled for a request whose content wasn't logged, and Open in Playground is disabled when the person can't use the request's model in the Playground. Each shows its reason, instead of copying nothing or opening the Playground with the model dropped. Nothing changes for requests these buttons can open. ([#2070](https://github.com/logicplanes/kaeso/pull/2070))
- Requests refused because their agent session is stopped are logged as Session stopped (`session_stopped`) like the ones a stop ends, not as Rate limited, so the Error kind filter and Most common errors count them correctly. The reply to the app is unchanged: 429 with the same message. Requests a limit refuses keep `rate_limited`, and a slowed-down session is unchanged. ([#2071](https://github.com/logicplanes/kaeso/pull/2071))
- The budget in Claude Code's status line and `kaeso setup status` counts a group's limit only when the person is in that group, and leaves every group's limit out when their groups can't be read. The organization's own limits count as before. `kaeso setup --no-web-search` and the Codex docs now say that a spend budget caps Codex's web searches at the project's setting instead of refusing them. ([#2072](https://github.com/logicplanes/kaeso/pull/2072))
- `kaeso` says what it waits for when the system credential store asks, such as the macOS Keychain after an update, and stops with exit code 1 after two minutes instead of hanging. In the `auto` credential store mode, reading from a store that doesn't answer is now an error, while a renewed sign-in or a tool's key the store doesn't take in time is written to the file. ([#2073](https://github.com/logicplanes/kaeso/pull/2073))
- A sign-in that sees no organization now says how to go on: sign in again with `kaeso login` and allow an organization, or ask to be invited. `--from` and `--to` of `usage show` take a day, `today` or `yesterday` (UTC), other time options also take a day, and a typo is a usage error with exit 2 before anything is sent. A command whose fields come only from `--body` stops with exit 2 without it. A call that takes more than three seconds says once, on a terminal, which instance it waits for. ([#2075](https://github.com/logicplanes/kaeso/pull/2075))
- `kaeso limit list`, `show`, `create` and `update` name the group a limit applies to, and say "each member of" when every member counts on their own. A sign-in without `members.view` sees the group's id instead of its name. `--json` is unchanged and makes no extra call. ([#2082](https://github.com/logicplanes/kaeso/pull/2082))
- Ctrl+C during `kaeso setup` archives the key being made, leaves the tool's files untouched and says which tools it didn't get to. A second Ctrl+C stops at once and names a key that may be left. A key is also named when it can't be archived, when the answer to creating it never arrives, or when a replaced key can't be archived. `kaeso setup --undo` finishes the tool it is at on Ctrl+C. `kaeso key archive` takes `--mine` for a key of your own. The exit code stays 11. ([#2084](https://github.com/logicplanes/kaeso/pull/2084))

#### Gateway

- The first request after a pause is as fast again as in 0.10.3. In 0.10.4, after 30 seconds without traffic, requests loaded the project's agent protection again, and at times the member's groups, on their way to the provider. Both are now kept warm in the background, and the request log reads a member's groups from the cache group limits already use. ([#2065](https://github.com/logicplanes/kaeso/pull/2065))
- Requests spend less time in Kaeso before they reach the provider. Agent protection is read only for requests in a session, and the member's groups for the request log are read after the reply. Group limits still read the groups beforehand when the organization has a group's limit, and a request in a session sees the same protection as before. ([#2077](https://github.com/logicplanes/kaeso/pull/2077))
- Each request's state is built in its box again, without a 17 KB copy per request. Nothing changes in what requests do. ([#2080](https://github.com/logicplanes/kaeso/pull/2080))
- A stopped agent session stays stopped when Valkey answers late: a gateway that gets no answer keeps the stop it knows and reads again after a second, and a read that began before a stop can no longer overwrite it. A request a stop ended keeps that stop even if it was lifted or ran out meanwhile, so the app gets 429 "Session stopped: …" in its format, and the log says `session_stopped` instead of a 503 restart message. ([#2085](https://github.com/logicplanes/kaeso/pull/2085))

#### CLI

- Tables and help fit the terminal. On a terminal narrower than a table, names, display names, descriptions and titles are cut with an ellipsis, then a key's redacted form in its middle, while ids, model names, aliases, addresses, emails and dates stay whole. A pipe or file gets every value whole, and `--help` wraps at the terminal's width, or at 100 columns when sent to a pipe or file. ([#2074](https://github.com/logicplanes/kaeso/pull/2074))
- `kaeso request follow` shows the end of requests that started and ended between two events, and Ctrl+C ends it with exit code 0. `kaeso model check` lists what is available, unavailable, undecided and not checked, and `kaeso provider-key check` no longer prints a lone check mark above a refused key. `kaeso eval show`, `export` and `cancel` take the eval's name. An unreadable `--secret-file` or `--body @FILE` exits with 2 instead of 1, and `kaeso login` on a read-only demo says so. `kaeso usage show --by model` shows `-` for requests that never reached a model, and the hints of `model add`, `service-account create` and `role create --help` are corrected. ([#2083](https://github.com/logicplanes/kaeso/pull/2083))

## [0.10.4] - 2026-12-21

This release adds controls for coding agents: limits that count each agent session, agent protection rules, stopping a session, usage spike alerts, and `kaeso setup` to connect coding tools. Organizations can keep identity provider groups in Kaeso and use them for roles, model lists, limits and request log filtering. Projects can set their own model prices, and identity provider tokens now work on the model APIs a project key calls. No change is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.10.3...v0.10.4](https://github.com/logicplanes/kaeso/compare/v0.10.3...v0.10.4)

### Added

- Coding tools see Kaeso's limits in the rate limit headers they already read: Anthropic Messages answers carry `anthropic-ratelimit-*` headers, OpenAI answers carry `x-ratelimit-*`, and OpenAI Responses answers also carry Codex's `x-codex-primary-*` and `x-codex-secondary-*` usage headers. Values come from the limit with the fewest left and follow the existing `limits.view` right, with spend only for `costs.view`. A budget refusal of Kaeso's own reaches Codex as `usage_limit_reached` with the code `spend_limit_reached`, so Codex shows Kaeso's message; other apps keep `insufficient_quota` and `rate_limit_exceeded` as before. ([#2043](https://github.com/logicplanes/kaeso/pull/2043))
- A limit with `period: "session"` gives each agent session of an organization, project, member or key its own budget for spend, tokens and requests, plus two kinds only a session has: `tool_call_budget` and `duration` (minutes from the session's first request). A session is the id the client names in its request headers, counted together with the request's key and member. Only chat requests count; a request without a session is never counted. A key and member have at most 2,000 sessions a UTC day that count on their own; later new ones share one overflow session's counters. ([#2044](https://github.com/logicplanes/kaeso/pull/2044))
- The request log's sessions cover OpenCode, Codex and any other harness, not only Claude Code, and name the coding tool of each session. OpenCode is recognised from its user agent and joins sessions by `x-opencode-session-id`; Codex joins by `session-id` from its own user agent, with subagent threads shown as agents. Other harnesses can send `kaeso-session-id`, `kaeso-prompt-id`, `kaeso-agent-id`, `kaeso-parent-agent-id`, `kaeso-agent-type` and `kaeso-request-class`. None of these headers is forwarded to a provider, and requests without them are unchanged. ([#2045](https://github.com/logicplanes/kaeso/pull/2045))
- Organizations keep their identity provider's groups in Kaeso. Organization settings, Members, Groups lists each group with where it comes from, how many people are in it and when it last synced. Groups come from SCIM `/Groups`, from the groups claim named under Single sign-on (OIDC or SAML), or are made by hand in Kaeso. This change grants no access through groups by itself. ([#2046](https://github.com/logicplanes/kaeso/pull/2046))
- Groups give their members an organization role and project roles, whether the group comes from SCIM, sign-in claims or was made in Kaeso. `PUT /v1/orgs/{org}/groups/{group}/grants` sets a group's organization role (built-in or custom, never Owner) and its project roles, and a member holds the union of their own roles and their groups'. A project membership that only groups give ends, and the person's keys in that project are archived, when no group gives it any more. Changing a group's grants or members, or deleting it, needs every right the group gives. ([#2052](https://github.com/logicplanes/kaeso/pull/2052))
- A group can limit the models its members use in each project it gives a role in: `PUT /orgs/{org}/groups/{group}/grants` takes `models` per project (at most 1000 catalogue model ids; `null` or left out means every model). It narrows only people the group alone makes members of the project. Lists of several groups add up, a role of the person's own reaches every model, and the member's own model list narrows the result further. ([#2060](https://github.com/logicplanes/kaeso/pull/2060))
- Limits can count a group. `POST /orgs/{org}/limits` takes `group` and `each_member`: without `each_member` the group's members count together against the amount, with it each member has the amount for themselves. A member's requests count against the limits of every group they are in, and the first one used up refuses. A group's limit stays within the organization's limits that count its projects. `kaeso limit create` takes `--group` and `--each-member`. ([#2058](https://github.com/logicplanes/kaeso/pull/2058))
- The request log records the groups of the person who sent each request. `GET …/logs` takes a `group` filter, entries and exports carry `groups`, and `usage/timeline` takes `group_by=group`. The console's request log has a Group filter. `kaeso group` commands and the `members` MCP toolset cover groups. ([#2061](https://github.com/logicplanes/kaeso/pull/2061))
- The request log records the repository and branch a coding tool works in, from the headers `kaeso-repository` and `kaeso-branch` or from Codex's turn metadata (repository only; Codex sends no branch). A repository is kept as host and path without credentials, and a local path is cut to its last folder. The log has Repository and Branch filters, Analytics gains By repository and By branch for periods up to 62 days, and the API, exports and sessions carry both. Neither header is sent on to a provider. ([#2048](https://github.com/logicplanes/kaeso/pull/2048))
- A project can slow down or stop coding agent sessions that loop, keep failing, stall or burst. Agent protection on the Limits page has four rules, each off by default, Alert, Slow down or Stop: repeated steps, repeated errors, replies that add nothing, and bursts. A stopped session is refused with 429 in the caller's format, and every trip is a request log event, an alert and an `agent_session.tripped` webhook. `PATCH /orgs/{org}/projects/{project}/agent-protection` and `kaeso agent-protection` change the rules. ([#2050](https://github.com/logicplanes/kaeso/pull/2050))
- People with the new project right `sessions.stop` can stop one agent session at once from the console, the Platform API, the management MCP server or `kaeso session`, for a chosen time or until someone resumes it (at most 7 days). Its running requests end at once, later requests are refused with 429, and resuming lifts the stop and any hold from agent protection. A project holds at most 1,000 stopped sessions at once. ([#2053](https://github.com/logicplanes/kaeso/pull/2053))
- `kaeso setup` connects Claude Code, Codex, OpenCode and Gemini CLI to a project with a key of its own for each tool, expiring after 90 days by default, and writes each tool's own settings. It signs in through the browser when the machine isn't signed in yet. Claude Code and Codex get the key through a command, while OpenCode and Gemini CLI get a file only the person can read. Claude Code also gets a status line showing Kaeso's budget, and `kaeso setup --undo` restores the files from the backup taken before the first setup. ([#2051](https://github.com/logicplanes/kaeso/pull/2051))
- An identity provider access token now works on the model APIs a project API key calls, including Anthropic Messages, Gemini, Responses with `store`, files, batches, OpenAI Realtime, audio, images, embeddings and rerank. It is read from `Authorization: Bearer`, `x-api-key` or `x-goog-api-key`, checked like a key's, and the request counts as the member's. `x-kaeso-project` names the project; without it the token uses the one project that takes it, and the request is refused when several do. ElevenLabs' sockets and the Platform API stay key-only. ([#2054](https://github.com/logicplanes/kaeso/pull/2054))
- Projects can pay their own prices for models, per model or as a percentage of the catalogue price for one model or every model of a provider, each from a start time and with a note. Requests are costed at the price in force when they are admitted, and the request log records `price_source`, `price_id` and the prices applied. Prices are set under Models, Prices in the console with CSV import and export, through the Platform API, or with `kaeso price`. The migration copies the price fields of each model's overrides into a price version. ([#2055](https://github.com/logicplanes/kaeso/pull/2055), [#2059](https://github.com/logicplanes/kaeso/pull/2059))
- Kaeso alerts once per spike when an organization, project, member or key uses far more in an hour than it usually does. A spike is at least 3 times the usual hour and above a floor for spend, tokens, requests or failed requests. The notice goes to those who manage limits where it happened and to the owner of a key that spiked, the webhook event is `usage.spike`, and `kaeso_spikes_total` counts them. ([#2056](https://github.com/logicplanes/kaeso/pull/2056))
- The docs get a Coding agents section with a page for each tool: an overview, Claude Code, Codex, OpenCode, Gemini CLI, Grok Build, other tools and Open WebUI. The Coding tools page stays as a short page that leads to them, keeping its headings so existing links still arrive. ([#2063](https://github.com/logicplanes/kaeso/pull/2063))

#### Console

- The limit editor sets budgets, tool call budgets and durations for each agent session with an Each agent session on its own switch. The lists show a session limit's amount per session in place of a meter. ([#2049](https://github.com/logicplanes/kaeso/pull/2049))

#### Documentation

- The documentation covers the limits of each agent session on the limits page, and gives agent protection, stopping a session and usage spikes a page of their own, in English, German and Chinese. ([#2057](https://github.com/logicplanes/kaeso/pull/2057))

### Changed

- The lockfile takes the newest releases the declared ranges allow for the indirect npm packages of the console, docs and UI library, and eslint, openai and astro get minor and patch updates. For the indirect packages, nothing people see changes. ([#2034](https://github.com/logicplanes/kaeso/pull/2034), [#2039](https://github.com/logicplanes/kaeso/pull/2039))
- The README's speed chart and numbers show the Kaeso 0.10.3 run and link the release benchmarks, and the number strip counts 51 providers. ([#2040](https://github.com/logicplanes/kaeso/pull/2040))

#### Documentation

- The Performance page shows the Kaeso 0.10.3 run of ai-gateway-bench beside 0.10.2 and 0.8.0 on one machine, in English, German and Simplified Chinese. ([#2041](https://github.com/logicplanes/kaeso/pull/2041))
- The Gateway benchmark and Releases pages no longer say a controller benchmarks every release. Each stable release is still benchmarked against the one before it, but a run is now started after the release instead of by a watcher. ([#2042](https://github.com/logicplanes/kaeso/pull/2042))

### Fixed

- Model lists (`GET /v1/models` in OpenAI and Anthropic formats, and the Gemini list) leave out a model whose shutdown day has passed, unless the project answers its requests with the replacement and the caller may use that replacement. `GET /v1/models/{model}` answers like a request does, with 410 for a retired model nothing answers in its place. ([#2047](https://github.com/logicplanes/kaeso/pull/2047))
- Codex behind Kaeso can search the web under a spend budget. When a spend budget applies and a web search lacks only its cap, Kaeso sets the cap itself at the project's `search_cap` setting (5 by default, 0 to 50, 0 refuses as before) instead of refusing with 403. A cap the app sent stays as sent, requests without a spend budget go as sent, and formats without a cap field keep the refusal. ([#2062](https://github.com/logicplanes/kaeso/pull/2062))

## [0.10.3] - 2026-12-19

Kaeso 0.10.3 adds DigitalOcean Inference as a built-in provider. It fixes a stream whose app stops reading from taking the memory other requests share, a credential revoked while a gateway loaded it that could keep working for up to 30 seconds, and eval JSON Schema scorers that could overflow the gateway's stack. The gateway also uses less CPU and memory: an idle gateway, Responses API traffic and open streams all cost less. No change is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.10.2...v0.10.3](https://github.com/logicplanes/kaeso/compare/v0.10.2...v0.10.3)

### Added

- DigitalOcean Inference is a built-in provider (`digitalocean`). Add a DigitalOcean model access key under Providers and call its serverless models by DigitalOcean's ids, such as `digitalocean/glm-5.3`. Chat models work from any app format, and an Anthropic app's request goes as it came to DigitalOcean's Messages API for its Claude models. Embeddings, image generations (generations only) and Jev's decisions through System One (text only) are also supported. `dimensions` on embeddings and fal's image models are refused before sending, and speech and video are listed as not yet supported. Cache reads and writes in DigitalOcean's Chat usage are billed at their own prices. ([#2005](https://github.com/logicplanes/kaeso/pull/2005))

### Changed

- The same Kaeso wordmark outlines now appear on sign-in screens, the sidebar, the startup page, shared previews and email. The navigation slot stays 60 by 12 pixels with the same accessible name, and the app icon, body type and user-facing copy stay as they were. ([#2006](https://github.com/logicplanes/kaeso/pull/2006))
- The console, docs, showcase, UI library, MCP view and the app for Windows and Linux build with the newest patch and minor releases of 20 packages. `shiki` stays at 4.6.0 because 4.6.1 no longer colours C++ namespace names in the UI library's code blocks, and the MCP usage view still offers no tools. Nothing people see changes. ([#2018](https://github.com/logicplanes/kaeso/pull/2018))
- An open stream takes about 15 % less of the gateway's memory: about 72 KiB instead of 84 KiB with 1,000 or 5,000 streams open, and the peak with 5,000 streams falls from 570 MiB to 508 MiB. Events, log rows, usage, costs, limits and errors are unchanged. ([#2022](https://github.com/logicplanes/kaeso/pull/2022))
- Late turns of coding agents cost the gateway less CPU: a Codex-format request (OpenAI Responses) is read in one pass less, and with request logs on, an agent turn's history is split for the log with one read of the body instead of two. Replies, errors, logged requests and their parts stay as they were. ([#2024](https://github.com/logicplanes/kaeso/pull/2024))
- Every `Cargo.lock` takes the newest releases its declared ranges allow, among them tokio 1.54.2, aws-lc-rs 1.20.0 and, for the app for Windows and Linux, Tauri 2.13.1. `hyper-util` stays pinned in the workspace lockfile. Nothing people see changes. ([#2027](https://github.com/logicplanes/kaeso/pull/2027))
- An idle gateway uses about 30 % less CPU in the benchmark's mostly idle agent session (1.46 to 1.02 s over two minutes). Background jobs reuse their database lock connection instead of opening and signing in a new one for every lock, so PostgreSQL sees far fewer new connections. A lock still has a connection of its own while it is held, and jobs keep up to two of their connections open between runs. ([#2035](https://github.com/logicplanes/kaeso/pull/2035))

#### Gateway

- The gateway builds with hyper 1.13.1, redis 1.8.5 and chrono 0.4.46, plus patch releases of rand and memchr. `hyper-util` stays at 0.1.21 because 0.1.22 answers `400 Bad Request` to a client whose HTTP/2 preface arrives split across two TCP reads. Nothing people see changes. ([#2014](https://github.com/logicplanes/kaeso/pull/2014))
- SAML sign-in verifies answers with xml-sec 0.9.0, which accepts and refuses exactly what 0.7.0 did. Kaeso's verification policy keeps the refusing defaults for every new option, and a new test keeps those values. ([#2015](https://github.com/logicplanes/kaeso/pull/2015))
- The gateway builds with rustls 0.23.49 and socket2 0.6.7, and provider calls offer the same TLS key exchange groups as before. On a later connection to a provider it has a TLS session for, the client sends only the key share of the group that session used. ([#2021](https://github.com/logicplanes/kaeso/pull/2021))
- Opening a request or a tool call in the logs, exporting logs or tool calls with their content, and adding logged requests to a dataset read content rows by their start time instead of searching every part of the project, so they stay fast as a project logs more. What people get back is unchanged. ([#2026](https://github.com/logicplanes/kaeso/pull/2026))
- The workspace `regex` dependency now names `std`, `perf` and `unicode` itself, so rule patterns keep the regex crate's fast engines even if another dependency stops enabling them. The gateway builds with the same features as before, and a test fails if `perf` goes missing. ([#2033](https://github.com/logicplanes/kaeso/pull/2033))

#### KPP

- Requests that reach OpenAI through its Responses API cost the gateway less CPU because their JSON is read in fewer passes. Streams to it whose request is logged cost far less CPU per token because text and tool-argument deltas are read in one pass. Replies, events, errors, logged rows, usage and cost stay as they were. ([#2020](https://github.com/logicplanes/kaeso/pull/2020), [#2032](https://github.com/logicplanes/kaeso/pull/2032))

#### Documentation

- The Performance page shows the Kaeso 0.10.2 run of ai-gateway-bench instead of the 0.7.5 run, in English, German and Simplified Chinese. It also compares every release since 0.8.0, measured on one machine. ([#2010](https://github.com/logicplanes/kaeso/pull/2010))

#### Self-hosting

- Installs run the newest patch of ClickHouse on the same 26.3 LTS line and the newest PostgreSQL 18.7 build, both still pinned by digest, and Kaeso's images build on the newest patch of their base images. ([#2028](https://github.com/logicplanes/kaeso/pull/2028))

### Fixed

#### Console

- On a phone, the request logs page no longer jumps while its font loads: Export and Add to dataset are icon buttons named by their labels, with the label as tooltip, so the header stays one row. Desktop and tablet widths are unchanged. ([#2037](https://github.com/logicplanes/kaeso/pull/2037))

#### Desktop

- CI's App for Linux start check no longer fails after the window shows: the script starts the app in a session of its own and stops that whole session before removing its temporary home. This is a CI change only; the app is unchanged. ([#2036](https://github.com/logicplanes/kaeso/pull/2036))

### Security

#### Gateway

- Eval runs check JSON Schema scorers with jsonschema 0.65.0, so a scorer schema with long or repeated `$ref` chains can no longer overflow the gateway's stack or take exponential time. ([#2016](https://github.com/logicplanes/kaeso/pull/2016), [GHSA-xgf4-mp88-pgx4](https://github.com/logicplanes/kaeso/security/advisories/GHSA-xgf4-mp88-pgx4))
- A credential revoked while a gateway is loading it into its cache stops working at once. Before, that gateway could keep accepting the revoked API key, console session or MCP portal sign-in for up to 30 seconds. The first request after a pause of half a minute or more also no longer waits for the database to load the project's guardrails. ([#2023](https://github.com/logicplanes/kaeso/pull/2023), [GHSA-7jp3-mmg7-q4v4](https://github.com/logicplanes/kaeso/security/advisories/GHSA-7jp3-mmg7-q4v4))
- A stream whose app stops reading no longer takes the memory that providers' answers share. Before, such streams could fill it, so streams beside them ended at the stream limit and other requests got 503 until the stalled streams timed out. A stream now reads its provider only about 64 KiB ahead of what the app's connection has taken. ([#2007](https://github.com/logicplanes/kaeso/pull/2007), [GHSA-pvv5-6f8w-xq49](https://github.com/logicplanes/kaeso/security/advisories/GHSA-pvv5-6f8w-xq49))

#### Desktop

- Every ignored advisory in the repository's scanner configuration now says when to look at it again, and `cargo audit` ignores the same five advisories as `cargo deny`. No dependency or code changes, and nothing people see changes. ([#2030](https://github.com/logicplanes/kaeso/pull/2030))

#### Self-hosting

- The Compose package and every deploy template that bundles Valkey run Valkey 9.2.2, which fixes eight security issues. ([#2012](https://github.com/logicplanes/kaeso/pull/2012))

## [0.10.2] - 2026-12-16

Kaeso 0.10.2 adds tabs to the app for Mac and lets the Helm chart bundle PostgreSQL, ClickHouse and Valkey one at a time, with optional NetworkPolicies for bundled stores. The gateway now sends security headers on every answer, masks MCP server and guardrail addresses for people who can't change them, and opens members-only shared links only for a member's console session that meets the organization's sign-in rules. The console opens pages you have seen without a skeleton, and several lookups and formatters are faster. No change is labelled breaking.

**Contributors:** @dvnold

**Full changes:** [v0.10.1...v0.10.2](https://github.com/logicplanes/kaeso/compare/v0.10.1...v0.10.2)

### Added

- The Helm chart can bundle PostgreSQL, ClickHouse and Valkey one at a time, beside stores of your own, with `bundled.postgres.enabled`, `bundled.clickhouse.enabled` and `bundled.valkey.enabled` (`null` by default). Unset, a store follows `bundled.enabled`, so `bundled.enabled: true` still means all three. The bundled PostgreSQL and ClickHouse each need a Pod Security exception, the bundled Valkey needs none, and a store that is both bundled and given `<store>.existingSecret` fails the install with a message naming both settings. ([#1976](https://github.com/logicplanes/kaeso/pull/1976))
- The app for Mac shows an instance's pages in tabs on its title bar. Switching shows the other tab's page at once, as it was left, and the sidebar doesn't render again. Each tab has its own back and forward, and the pages of the eight tabs looked at last stay rendered while the page of a ninth tab leaves the DOM, keeping its address, title, icon and scroll. ([#1980](https://github.com/logicplanes/kaeso/pull/1980))
- With `networkPolicy.enabled: true`, the Helm chart gives each bundled store a NetworkPolicy. PostgreSQL and ClickHouse take connections only from the gateway's pods and the migration Job's, Valkey only from the gateway's, and `networkPolicy.storeClients` lists further peers, such as a backup job. It is off by default because it needs a network plugin that enforces it; stores you bring yourself are left as they are. ([#1996](https://github.com/logicplanes/kaeso/pull/1996))

### Changed

- The console no longer shows the Kaeso wordmark in its phone bar and sidebar; it stays on the sign-in pages, the About page and the documentation and showcase sites. `AppFrame` and `Sidebar.Brand` take `wordmark={false}`, and the wordmark stays on by default for other apps built with the library. ([#1977](https://github.com/logicplanes/kaeso/pull/1977))
- The console opens pages you have seen with their data at once, without a skeleton or a reload, and a skeleton stays unseen for the first 150 ms of a load. Usage, logs, keys and other data that moves is fresh for a minute, and members, settings and other data that changes only when someone changes it is fresh for five minutes, up from 10 seconds. The same walk through the console sends about 40% fewer API requests. ([#1978](https://github.com/logicplanes/kaeso/pull/1978))
- The console's content security policy now also says `trusted-types 'none'`, so no script can create a Trusted Types policy. The console makes no policy of its own, so nothing changes for people. ([#1985](https://github.com/logicplanes/kaeso/pull/1985))
- `formatNumber`, `formatPercent`, `formatTokens`, the currency formatting and the time zone checks reuse their `Intl` formatters instead of building one per value. Every output stays as it was. ([#1993](https://github.com/logicplanes/kaeso/pull/1993))
- A download in the installers that starts over a secure connection stays on one: a redirect to an unencrypted connection fails the download, and with wget the file is deleted. The default download sources are all secure, so a normal install only sees such a downgrade refused. ([#1998](https://github.com/logicplanes/kaeso/pull/1998))
- On a phone, the console's top bar shows the organization you are in, with its picture, name and chevron, and tapping it opens the organization menu. Settings pages show Back to app there, and outside every organization the left stays empty. `AppFrame` gets `phoneLead`, which takes over from the wordmark when both are given. ([#2000](https://github.com/logicplanes/kaeso/pull/2000))
- The contributor and agent guides ask every change for security answers, pictures before and after and proof it was verified. A script takes the console's before and after pictures from the seeded stack, and a check on every pull request fails when an agent file links a missing file or heading, names a missing path or runs a script that isn't there. ([#1991](https://github.com/logicplanes/kaeso/pull/1991))
- Releases build the app for Windows and Linux without restoring any cache another run wrote: it no longer restores the pnpm store or the built UI library, so it builds the library itself. A test now walks every release job for the same rule. ([#2001](https://github.com/logicplanes/kaeso/pull/2001))
- CI builds and tests only from the committed lockfiles: ten cargo commands now pass `--locked`, and a test checks the cargo, pnpm and pip commands of every workflow and Dockerfile. Node.js moves to 24.24.0 in `.node-version`, the console image's build stage and the development stack. ([#2002](https://github.com/logicplanes/kaeso/pull/2002))

#### Gateway

- The MCP server's reader for the first event of an event stream searches only the new bytes of each chunk instead of its whole buffer again. Behaviour is unchanged, including the 4 MiB limit without a blank line. ([#1970](https://github.com/logicplanes/kaeso/pull/1970))
- Every answer of the gateway now carries its security headers, not only the Platform API's: the model API, MCP, OAuth, ingest, SCIM, `/healthz`, `/readyz`, `robots.txt` and unknown paths. `Strict-Transport-Security` is sent on an install whose public URL is https, a header a route sets itself is kept, and the metrics listener stays as it is. API clients don't read these headers, so nothing changes for apps. ([#1983](https://github.com/logicplanes/kaeso/pull/1983))
- Requests under limits and through alias routes cost Valkey fewer commands: the admission script reads a limit's summary with one `HMGET` instead of five `HGET`s and writes only what changed, and an alias step whose cooldown read found no record sends no `DEL`. What the script stores is unchanged, so a gateway of the previous release sees the same values during a rolling update. ([#1995](https://github.com/logicplanes/kaeso/pull/1995))
- Opening a request in the request log, and the feedback endpoints that look a request up, first look within a day either side of the request id's time. A row written further from it, or an id of another version, is still found by the old lookup when the bounded one finds nothing. ([#2003](https://github.com/logicplanes/kaeso/pull/2003))

#### Console

- The request log translates error messages faster: each rule keeps the words before its first placeholder and after its last, and a message that doesn't start and end with them skips the rule. Every message is translated exactly as before. ([#1994](https://github.com/logicplanes/kaeso/pull/1994))

#### CLI

- `kaeso up` and `kaeso update` download releases only over https, on the first request and after every redirect (at most 8), with plain http only from this machine. `KAESO_RELEASES_URL` set to anything else is refused. They also have a 15-second connect timeout and stop reading an answer at its size limit. ([#1992](https://github.com/logicplanes/kaeso/pull/1992))

#### Desktop

- The app for Mac tells only the instance's own pages its version and update choice, and hands the sign-in code only to a page whose `window.location.origin` is the instance's. The user agent now names Safari and `Kaeso` without the app's version. ([#1988](https://github.com/logicplanes/kaeso/pull/1988))
- The app for Windows and Linux checks `window.location.origin` in the page before the `sign-in-code` and `updates` events do anything, because a navigation can commit between its earlier check and the script running. ([#1989](https://github.com/logicplanes/kaeso/pull/1989))

### Fixed

- The window buttons of the app for Mac sit where macOS puts them. The window now has a unified toolbar with a transparent title bar, so AppKit places the buttons and keeps them there, and the app no longer moves them itself. ([#1975](https://github.com/logicplanes/kaeso/pull/1975))

#### Desktop

- The app for Windows and Linux works with an instance at an IPv6 address, where its pages couldn't reach the app before. The capability pattern for the instance's pages now escapes the host's special characters, so it parses and still matches only the instance's origin. ([#1997](https://github.com/logicplanes/kaeso/pull/1997))

#### UI library

- The UI showcase shows its button to open the sidebar again after collapsing it on every page, including the home and not-found pages, where another bar had covered it. ([#1974](https://github.com/logicplanes/kaeso/pull/1974))
- Command lists keep each row on the option it shows when more matches arrive above it while searching, so a click chooses the option under the pointer. Rows are keyed by their option's value. ([#1990](https://github.com/logicplanes/kaeso/pull/1990))

### Security

- Members-only shared links open only in a console session of one of the organization's members that meets the organization's sign-in rules. API keys, even one made for another organization, no longer count as a member; agents were already refused, and links for anyone work as before. The console shows the gateway's message with Sign in again on a 403 instead of saying the link is gone. ([#1982](https://github.com/logicplanes/kaeso/pull/1982), [GHSA-9j99-p5cg-x63m](https://github.com/logicplanes/kaeso/security/advisories/GHSA-9j99-p5cg-x63m))
- MCP server and guardrail addresses show only their origin, followed by `/…` when the address has a path or query, to people who can't change them. Only holders of `mcp_servers.manage` or `guardrails.manage` see the whole address. Audit snapshots of `webhook.*`, `mcp_server.*` and `guardrail.*` entries keep only the origin when written, and older entries are masked when read. ([#1999](https://github.com/logicplanes/kaeso/pull/1999), [GHSA-m7vr-m22q-jv6w](https://github.com/logicplanes/kaeso/security/advisories/GHSA-m7vr-m22q-jv6w))
- The transitive `semver` in the lockfile moves from 6.3.1 to 6.3.2, which closes a range-parsing ReDoS reached only through Babel in the console's and docs' build and lint tooling. ([#1979](https://github.com/logicplanes/kaeso/pull/1979))

## [0.10.1] - 2026-12-15

Kaeso 0.10.1 changes how single sign-on over OpenID Connect handles redirect URLs: a new connection uses the organization's own redirect URL, and an existing connection keeps the shared one until an admin switches or its provider, client id or protocol changes. It also fixes `kaeso request follow` so it reads the live-requests stream in linear time and stops at an event larger than 16 MiB.

**Contributors:** @dvnold

**Full changes:** [v0.10.0...v0.10.1](https://github.com/logicplanes/kaeso/compare/v0.10.0...v0.10.1)

### Fixed

#### CLI

- `kaeso request follow` reads the live-requests stream as bytes, searching each byte once and keeping only the unfinished event, so one long event or many events in one chunk no longer make the command slow and large. A character split between two chunks no longer comes out as `�`. An unfinished event over 16 MiB ends the command with exit code 10 (`instance_error`) and a message in English, German and Chinese. ([#1965](https://github.com/logicplanes/kaeso/pull/1965))

### Security

- Single sign-on over OpenID Connect takes an answer only at the redirect URL its sign-in was started with, and a new connection uses the organization's own redirect URL. An existing connection keeps the redirect URL every organization shares until an admin registers its own at the provider and chooses Switch under Settings, Security, or until its provider, client id or protocol changes. An answer's `iss`, when the provider sends it or its discovery document promises it, must name the organization's issuer before the code is redeemed. Reported by Ivole32, who also wrote the issuer check. ([#1967](https://github.com/logicplanes/kaeso/pull/1967), [GHSA-fgxg-mwvj-258w](https://github.com/logicplanes/kaeso/security/advisories/GHSA-fgxg-mwvj-258w))

## [0.10.0] - 2026-12-14

Kaeso 0.10.0 lets project admins create API keys for other members, adds a View as preview to the console, and lets identity provider token entries be limited to client apps and networks. Outbound address checks refuse more private addresses, and the desktop apps ask before a page opens another app's address. Several streamed and embeddings replies take less work in the gateway, log exports finish sooner, and the bundled KPMR model data is refreshed.

**Contributors:** @dvnold, @Ivole32

**Full changes:** [v0.9.0...v0.10.0](https://github.com/logicplanes/kaeso/compare/v0.9.0...v0.10.0)

### Added

- The console lets an admin open a member's or an organization role's sheet and choose View as, to see the sidebar, pages and actions that member or role has rights for. It is a preview only: the admin's own session makes every request, and requests that change something are refused until the preview stops. An action a person lacks the right for is now left out instead of shown disabled, and the organization sidebar gets an Administration group linking Members, Limits, Audit log and Settings, each only with the right to see it. ([#1915](https://github.com/logicplanes/kaeso/pull/1915))
- Project admins with the new `keys.all.create` right can create an API key for another member, either shown once to the admin or left as a provision the member claims and sees once. The key is a normal user key of the member, with `created_by` recording the admin, and it calls models only. A provision lasts 7 days and can be revoked. ([#1928](https://github.com/logicplanes/kaeso/pull/1928))
- The documentation's console pages show the screens they describe in screenshots, in each page's language and in light and dark. The app for Mac and CLI pages show native captures too, and `Figure` in the UI library gains `fit="shrink"` for screenshots. ([#1929](https://github.com/logicplanes/kaeso/pull/1929))
- An identity provider token entry can hold `clients`, up to 20 client IDs, so that only tokens naming a listed app are accepted, and `allowed_networks`, up to 50 networks inside the project's and the organization's lists. Generic audiences, namely Keycloak's `account`, Okta's default authorization server audience and the issuer's own URL, are refused unless the entry lists client apps. Entries created before keep working, and the check runs only when the audience or the client apps change. ([#1934](https://github.com/logicplanes/kaeso/pull/1934))

#### Console

- The command palette's Help group opens the documentation in a new tab and offers Send feedback, which opens the feedback dialog and is listed only when the instance has feedback switched on. ([#1923](https://github.com/logicplanes/kaeso/pull/1923))

#### Documentation

- Your address, beside Copy page on pages whose examples name the placeholder address, takes the reader's address once. Code blocks and inline code then show it in all three languages until Use the example is chosen. The address stays in the browser, and Copy page and the `.md` files keep the placeholder. ([#1925](https://github.com/logicplanes/kaeso/pull/1925))

### Changed

- When a CLI or management MCP agent can't grant `tools.use`, the `permission_denied` error now points to the console instead of implying the signed-in person lacks the right. Authorization checks are unchanged, and other missing-rights errors keep their wording. ([#1911](https://github.com/logicplanes/kaeso/pull/1911))
- Account → Agents shows the sign-in command for the current instance with a copy button, and omits model names that were not reported instead of showing an unknown model. A renamed CLI sign-in stays visible as the registered client when no model is known. OAuth grants and API contracts are unchanged. ([#1912](https://github.com/logicplanes/kaeso/pull/1912))
- The frame and sidebar of the UI library are redrawn: from 1024px up the sidebar sits on the frame's quiet ground and the content on a panel beside it, while phones and the floating sidebar are unchanged. The console's sidebar is always headed by the organization switcher, with All projects leading back from a project, and the project switcher is removed. The palette's Switch project keeps the current page, and Recent lists what was last opened in the organization. ([#1919](https://github.com/logicplanes/kaeso/pull/1919))
- A fresh install starts with KPMR's model data as of 14 December 2026, 14:13 UTC, 4224 models and 465 more than the previous data, with no model removed. 23 models whose shutdown day has passed stay as `retired`, and Kaeso refuses a retired model with 410 and names its replacement. Image-only models carry their image output price as `output` again. ([#1932](https://github.com/logicplanes/kaeso/pull/1932))
- Streamed Responses replies from a Responses provider, where the app leaves `store` on and Kaeso keeps the reasoning for the next step, take about 60% less work in the gateway. The stream is passed through and a second decoder reads only the reasoning. Requests with `store: false` and those with request content logged are unchanged by this. ([#1943](https://github.com/logicplanes/kaeso/pull/1943))
- NOTICE.md credits the Apple, Mac, macOS, Windows, Linux, Docker and Helm marks that Kaeso names when it says what it runs on. ([#1958](https://github.com/logicplanes/kaeso/pull/1958))

#### Gateway

- Log exports of large projects finish in about half the time, because ClickHouse is read 10,000 rows at a time. Rows, order and format are unchanged, and rows are still written out in chunks of at most 1,000. ([#1944](https://github.com/logicplanes/kaeso/pull/1944))

#### KPP

- The gateway decodes streamed Anthropic Messages replies with about a quarter less work. This applies where it decodes them: with request content logged, which is the default, and always when the app speaks another format. The KPP events are the same. ([#1940](https://github.com/logicplanes/kaeso/pull/1940))
- The gateway decodes streamed Chat Completions replies with about a fifth less work when request content is logged. Chunks that don't fit the one-pass reading take the full reading as before, and the KPP events are the same. ([#1951](https://github.com/logicplanes/kaeso/pull/1951))
- OpenAI-format embeddings replies take about a third less work in the gateway, which reads each embedding's numbers in one pass. Malformed embeddings get the same error messages as before. ([#1941](https://github.com/logicplanes/kaeso/pull/1941))
- Streamed replies take less work in the gateway, which finds the end of each event line eight bytes at a time: about 6 to 11% less in the measured cases. Lines, frames and events are the same. ([#1942](https://github.com/logicplanes/kaeso/pull/1942))

#### CLI

- When an argument gets a value that is none of those it takes and nothing close to suggest, the `kaeso` command lists the allowed values, in English, German and Chinese. A close value still gets the Did you mean suggestion. ([#1916](https://github.com/logicplanes/kaeso/pull/1916))

#### Documentation

- The quick start and local setup pages number their steps, in English, German and Simplified Chinese. ([#1926](https://github.com/logicplanes/kaeso/pull/1926))
- The get started, CLI, sources and console overview, API keys, members and read a request pages keep to sentences of at most 30 words and paragraphs of at most four sentences. Only where sentences and paragraphs end changes, apart from one clarification that `measured` means Kaeso read the length from the file's header. ([#1930](https://github.com/logicplanes/kaeso/pull/1930), [#1931](https://github.com/logicplanes/kaeso/pull/1931))
- The app for Mac page shows the app with the redrawn sidebar, in English, German and Simplified Chinese, light and dark. ([#1933](https://github.com/logicplanes/kaeso/pull/1933))
- The app for Mac page says the app is signed with a Developer ID and notarized, so macOS opens it like any app from an identified developer. ([#1957](https://github.com/logicplanes/kaeso/pull/1957))
- Keep, export and delete logs gets a Personal data in logs section. It says which parts of a log entry are personal data, that the logs stay in the install's own databases, and how to keep less of it or answer a person about their data. ([#1959](https://github.com/logicplanes/kaeso/pull/1959))

### Fixed

- In Safari and the app for Mac, a switch that is on no longer slides its thumb back and forward when the pointer moves onto it. Colours, timing and the press and loading states are unchanged. ([#1913](https://github.com/logicplanes/kaeso/pull/1913))
- In the app for Windows and Linux, reloading a page on an install that doesn't answer shows the app's problem screen when the check finds a problem with no page to show, instead of the web view's own error. The console comes back by itself once the install answers. ([#1921](https://github.com/logicplanes/kaeso/pull/1921))
- F5 reloads the page in the app for Windows and Linux. On Linux, Ctrl with the plus key, including Ctrl+Shift+= on an American layout, zooms in, and Ctrl with the number pad's plus, minus and 0 zooms, and Ctrl with number pad 1 to 9 opens an instance. Shift+F5 and Ctrl+F5 stay unbound. ([#1922](https://github.com/logicplanes/kaeso/pull/1922))
- Cloudflare's `@cf/google/embeddinggemma-2` is no longer offered, because the embeddings route Kaeso calls refuses it with 400. An upgraded gateway stops offering it at once, and a project that added it sees it delisted at its next sync, with the usual audit entry and webhook. ([#1945](https://github.com/logicplanes/kaeso/pull/1945))
- The desktop apps and the `kaeso` command wait their turn for the instance list instead of giving up as busy while another one keeps writing it. The 10 second limit and the busy error stay. ([#1953](https://github.com/logicplanes/kaeso/pull/1953))
- A streamed reply keeps at most 16 MiB of reasoning and text for the next step. Past that, the gateway keeps nothing for that reply and logs a warning, and the next step goes as when nothing was kept: a reference to reasoning Kaeso didn't keep is refused, and a provider that wants its reasoning back during tool use, Anthropic for one, may refuse the next request. ([#1956](https://github.com/logicplanes/kaeso/pull/1956))
- Every release file carries the licences of the third-party code it is built from: the gateway, updater and console images, the `kaeso` command archives and packages, and the apps for Windows, Linux and Mac. ([#1960](https://github.com/logicplanes/kaeso/pull/1960))

#### KPP

- An Images API reply from `/v1/images/generations` or `/v1/images/edits` whose `usage` has no `output_tokens_details` counts its output tokens as image tokens, priced at the model's image output price, so its cost is known again. A model priced only with a text output price is unchanged. ([#1939](https://github.com/logicplanes/kaeso/pull/1939))
- A provider's event stream that starts with a second byte order mark is refused with a provider error instead of passed through, and the passthrough also refuses any later frame that starts with one. A single byte order mark at the start of the stream is still dropped. ([#1952](https://github.com/logicplanes/kaeso/pull/1952))
- An ElevenLabs timed-speech line longer than 16 MiB ends the stream with a provider error, and the bytes kept for it are let go. ([#1955](https://github.com/logicplanes/kaeso/pull/1955))

#### Desktop

- The app for Mac shows its Can't reach screen with Try Again and Switch Instance when an install's address doesn't answer, instead of quitting. ([#1917](https://github.com/logicplanes/kaeso/pull/1917))
- The instance selector in the app for Mac keeps its search field in view when it is opened again after an instance is added. ([#1918](https://github.com/logicplanes/kaeso/pull/1918))
- Settings (⌘,) in the app for Mac reopens a closed window on the appearance settings. Reload, Find, Zoom and the rest stay off without a window, and Settings stays off while the instance selector is open. ([#1920](https://github.com/logicplanes/kaeso/pull/1920))

#### UI library

- A shell command that wraps on a phone keeps its closing backslash at the end of the line, joined with the word before it. The code, the copied text and the highlighting are unchanged. ([#1927](https://github.com/logicplanes/kaeso/pull/1927))
- A `List` of more than 100 rows keeps its rows drawn after a group is collapsed and expanded while the list is scrolled down in its own panel. Before, the list could go blank when scrolled up. ([#1962](https://github.com/logicplanes/kaeso/pull/1962))

#### Documentation

- Requirements and Models and aliases now say an install asks KPMR about every minute instead of every hour. The Security page gets a section on the EU AI Act, saying Kaeso adds no notice or marking to replies, so an app has to meet such duties itself if they apply to it. ([#1963](https://github.com/logicplanes/kaeso/pull/1963))

### Security

- The apps ask before a page opens another app's address, such as a file, a network share or an editor, with a native dialog that shows the address and opens nothing unless Open is chosen. Mail links and the app's own sign-in open at once, and web pages are unchanged. Before, such addresses were opened by themselves. ([#1937](https://github.com/logicplanes/kaeso/pull/1937))
- Form field names in multipart uploads nest at most 32 levels. A deeper name is refused with 400 `invalid_request` before anything is sent to the provider. Before, one upload whose field name nested thousands of levels deep ended the gateway process. ([#1950](https://github.com/logicplanes/kaeso/pull/1950), [GHSA-9xv8-xwqq-mfj6](https://github.com/logicplanes/kaeso/security/advisories/GHSA-9xv8-xwqq-mfj6))

#### Gateway

- Outbound address checks for custom providers, MCP servers, webhooks, guardrails, OIDC discovery and SAML metadata now refuse private addresses written as IPv4-translated IPv6. An IPv6 address counts as public only inside `2000::/3`, minus the blocks IANA marks not globally reachable, and local-use NAT64 and Teredo addresses are read as the private IPv4 addresses they can carry. OIDC discovery's plain-http rule now also accepts the newly non-public addresses where private networks are allowed. ([#1935](https://github.com/logicplanes/kaeso/pull/1935), [#1936](https://github.com/logicplanes/kaeso/pull/1936))

#### KPP

- A provider that sends one long streamed event in small pieces no longer costs the gateway seconds of CPU when the stream is passed through. A frame near the 16 MiB limit took about 3.7 s in 16 KiB pieces and 15 s in 4 KiB pieces, and now takes about 18 ms. Frames, errors and limits are unchanged. ([#1948](https://github.com/logicplanes/kaeso/pull/1948))

## [0.9.0] - 2026-12-12

Kaeso 0.9.0 puts a new `docker-filter` service between the updater and Docker; with the updater on, install this release once with the installer. KPMR handling is more careful: models with unknown modalities or capabilities reach the provider, and a failed sync retries when KPMR says so. Billing follows rerank queries, video tokens and provider-reported costs from OpenRouter and some video providers.

- **Breaking:** With the updater on, install 0.9.0 once with the installer in the install's folder, because the updater never recreates the new `docker-filter`; a service of your own in `compose.override.yaml` that needs more than the filter allows also needs the installer from now on. ([#1907](https://github.com/logicplanes/kaeso/pull/1907))

**Contributors:** @dvnold

**Full changes:** [v0.8.1...v0.9.0](https://github.com/logicplanes/kaeso/compare/v0.8.1...v0.9.0)

### Changed

- The KPMR sync downloads the catalogue compressed (`Accept-Encoding: br, gzip`), about 160 KB with Brotli instead of about 4.7 MB, and the 64 MiB limit holds for the unpacked body. A `503` or `429` with `Retry-After` in seconds makes the job run again after that long, between 10 seconds and an hour. A failed fetch names KPMR's reason, and when KPMR refuses the provider filter with `400` naming `providers`, the gateway asks once more without it. ([#1881](https://github.com/logicplanes/kaeso/pull/1881))
- A KPMR catalogue may be signed with several keys: `kpmr-signature` can repeat its `keyid`/`ed25519` pair, and the catalogue passes when a key this install trusts signed it. A signature of a trusted key that doesn't match still refuses the catalogue, so KPMR can change its key without stopping syncs. ([#1884](https://github.com/logicplanes/kaeso/pull/1884))
- A gateway on `auto` asks KPMR a minute after its last attempt when KPMR says `refresh_seconds: 60`, so a new model arrives about a minute after KPMR lists it. The `kpmr_sync` job runs every minute instead of every 5. An explicit `KAESO_KPMR_INTERVAL` keeps its 5-minute minimum. ([#1902](https://github.com/logicplanes/kaeso/pull/1902))
- This week's dependency updates land together: `metrics` 0.25 with its Prometheus exporter 0.19, `tailwind-merge` 3.7.3, Mermaid 12.4.1 (every docs diagram is drawn again) and Rust 1.100.1 images. ClickHouse is pinned to the same image in the CapRover, Coolify and Dokploy templates and the Helm chart values. The npm, Python, Cargo, Docker and Actions groups are updated too. ([#1898](https://github.com/logicplanes/kaeso/pull/1898))
- On the supported providers page, each provider's name links to its page in KPMR, in the reader's language. ([#1905](https://github.com/logicplanes/kaeso/pull/1905))
- The README links to KPMR, the registry every gateway reads for models, prices and limits. ([#1906](https://github.com/logicplanes/kaeso/pull/1906))

### Fixed

- A model whose input or output types KPMR doesn't know, written as an empty list, takes requests instead of being refused with "does not produce text". An empty list reads as unknown, except an empty `output` on a model of kind `decision`, which makes nothing. An input the catalogue doesn't know goes through to the provider. ([#1878](https://github.com/logicplanes/kaeso/pull/1878))
- Tool calls, JSON schemas and reasoning are refused only where the model's flag is `false`; with `null` (unknown) the request goes to the provider. A schema becomes a JSON-mode instruction only for a model whose entry says `false`; with `null` it goes as sent. ([#1879](https://github.com/logicplanes/kaeso/pull/1879))
- A spend budget admits a model KPMR prices at zero, as it does one an admin made free; only a missing price leaves a model unpriced. KPMR lists Azure's `model-router` with an output price of `"0"`, so under a spend budget that model is admitted with its output counted at 0 until KPMR expresses the routed price. ([#1880](https://github.com/logicplanes/kaeso/pull/1880))
- A model KPMR lists in a form the gateway can't read keeps the entry the gateway holds, instead of being delisted in every project with an audit event and `model.delisted` webhooks. Only a model absent from the catalogue is delisted. ([#1883](https://github.com/logicplanes/kaeso/pull/1883))
- Four KPMR values are no longer dropped or misread. A `YYYY-MM` release date dates the model from the first of that month in the listing's `created`. A budget's worst case holds a prompt to the model's input limit where it is below the context window. Groq's `default` effort is kept, so efforts no longer turn reasoning off. A price per megapixel of input is billed from the uploaded images' headers; a linked image's pixels are unknown, so a spend budget can't bound that request. ([#1885](https://github.com/logicplanes/kaeso/pull/1885))
- Rerank requests are billed per query, so budgets, limits and cost reports include them. `query` is a known unit of the `input`, Cohere's reported search units are used, and where a reply reports none Kaeso counts queries by the provider's published rule. Token prices still apply, and a query price alone counts as priced. The console shows a price per rerank query and the request log shows the queries billed. ([#1886](https://github.com/logicplanes/kaeso/pull/1886))
- A finished video job bills its video tokens once: where a price per million video tokens applies, they are taken out of the output before token prices apply. For Gemini Omni, video tokens are the output minus the reported reasoning tokens, and the thinking is billed at the output price. A budget reserves a token-priced video's output limit at the dearer of the video-token price and the output price. ([#1896](https://github.com/logicplanes/kaeso/pull/1896), [#1897](https://github.com/logicplanes/kaeso/pull/1897))
- A finished video the catalogue can't price is billed at the cost its provider reports: OpenRouter's `usage.cost`, Together AI's `outputs.cost` and SpaceX's `usage.cost_in_usd_ticks`. A catalogue price that matches still wins. The log inspector says "As the provider reported it; Kaeso has no price that matches" for such a request. ([#1899](https://github.com/logicplanes/kaeso/pull/1899))
- OpenRouter requests are billed at the charge OpenRouter reports in `usage.cost`, not at the catalogue price, which is its cheapest endpoint's. With a bring-your-own key, `cost_details.upstream_inference_cost` is added. This reaches the request log, budgets, usage totals, the `kaeso-cost` header and the reply's `cost`. A reply without a cost and counts Kaeso estimated keep the catalogue price, and a response cache hit still costs 0. ([#1900](https://github.com/logicplanes/kaeso/pull/1900))
- With Answer retired models with the replacement on, a retired model is answered by the end of its provider's replacement chain, the first model that isn't retired, instead of being refused when its first replacement is retired too. Where that model isn't in the project's catalogue or the caller may not use it, the request gets the 410, which names it or says the provider names no replacement still served. Deprecation `Link` headers, the console's lifecycle view, Move to replacement and the lifecycle job's notices name the chain's end too. ([#1901](https://github.com/logicplanes/kaeso/pull/1901))
- On Windows, `kaeso upgrade` waits for a file another program holds for a moment, such as a virus scanner, retrying for about 2 seconds, and the error names the file it couldn't use. A failed swap still leaves the old command in place. Nothing changes on macOS and Linux. ([#1904](https://github.com/logicplanes/kaeso/pull/1904))
- A badge with a long label, such as a project's name or a custom role, gives way in its list row and ends in an ellipsis with its full text in the tooltip, so invitations and members keep their address readable. `Badge` gets a `shrink` option for this; rows without such a badge lay out as before. ([#1910](https://github.com/logicplanes/kaeso/pull/1910))

#### Desktop

- A page the app for Mac closed no longer starts retrying when a load it began earlier fails. Before, a page evicted while its retry was still loading could go on retrying in the background. ([#1903](https://github.com/logicplanes/kaeso/pull/1903))

### Security

- The updater reaches Docker only through `docker-filter`, a new service without a network that checks what every call asks for, so code running in the updater or its compose runner can no longer start a privileged container, mount the host's files, pull an image not pinned by digest or act on another stack's containers. ([#1907](https://github.com/logicplanes/kaeso/pull/1907), [GHSA-gpv9-35vr-7x7h](https://github.com/logicplanes/kaeso/security/advisories/GHSA-gpv9-35vr-7x7h))

## [0.8.1] - 2026-12-11

Kaeso 0.8.1 lets members who sign in through OIDC call models from Open WebUI with their own access token, and adds a `classify` step to alias routes. It fixes a Claude 400 for Anthropic-format apps that shorten earlier tool results, and closes two gateway security issues and several dependency advisories. Fresh installs start with a model catalog of 3,759 models. Nothing in this release is breaking.

**Contributors:** @dvnold

**Full changes:** [v0.8.0...v0.8.1](https://github.com/logicplanes/kaeso/compare/v0.8.0...v0.8.1)

### Added

- Members of an organization that signs in through OIDC can call models from Open WebUI with their own access token, so every request is logged, limited and billed as theirs. A token entry in a project's API keys names the audience the identity provider puts in access tokens. Kaeso checks the signature, issuer, audience, `exp`/`nbf` and that it is an access token, never an ID token, and the person needs Call models in the project. A token no key of the provider signed counts toward `KAESO_KEY_FAILURES_PER_ADDRESS`. ([#1851](https://github.com/logicplanes/kaeso/pull/1851))
- Alias routes get a fifth kind of step, `classify`, which asks a decision model which of 2 to 8 labels fits a request best, and the request takes that label's branch. When no label fits surely enough or the model can't answer in time, it takes `else`, so a route never fails because of a classify step. A request with the same text, at a step with the same model, question and labels, reuses the earlier label from Valkey; `KAESO_ROUTES_CLASSIFY_CACHE_TTL` sets how long (default `1h`, `0s` off). ([#1865](https://github.com/logicplanes/kaeso/pull/1865))

### Changed

- Provider logos are held back while Kaeso clarifies their use with each provider; more information follows soon. Until then the console, the UI library, the docs and the README name each provider, model maker and source in words. ([#1867](https://github.com/logicplanes/kaeso/pull/1867), [#1874](https://github.com/logicplanes/kaeso/pull/1874), [#1877](https://github.com/logicplanes/kaeso/pull/1877))
- The README goes from 447 to about 120 lines: a strip of key numbers, the console recording, one-click deploys, a benchmark chart and short sections that link into the docs. The Railway deploy button is left out until its hosted template deploys the current release. ([#1857](https://github.com/logicplanes/kaeso/pull/1857))
- The docs and UI library sitemaps list a `lastmod` date for every page, taken from a committed `lastmod.json` manifest of each page's content hash, so search engines learn when a page changed. The date is that of the first release after the one a page last changed in; until that release exists, a page keeps the day it was dated. ([#1863](https://github.com/logicplanes/kaeso/pull/1863))
- A fresh or air-gapped install starts with KPMR model data as of 10 December 2026, 20:22 UTC: 3,759 models from the 50 providers Kaeso calls, up from 3,168, with no provider or model removed. Cohere's Embed 4 (`embed-v4.0`) is in the catalog now. Running gateways already have this data from their hourly sync. ([#1873](https://github.com/logicplanes/kaeso/pull/1873))

#### Documentation

- Docs pages now arrive with their text in the HTML, in all three languages, so search engines and link previews read every page without running its script. The site is still static files. Browser state such as the sidebar's collapsed state or a chosen code tab starts at the default and changes once after the script runs. ([#1861](https://github.com/logicplanes/kaeso/pull/1861))
- Audits run every hour instead of weekly: `cargo deny check` as before, plus an OSV-Scanner scan of every lockfile in the repository in place of `pnpm audit`. A new Advisories job runs the same scan when a pull request changes a `Cargo.lock`, `pnpm-lock.yaml`, `requirements.txt` or `osv-scanner.toml`, and on every push to `dev`. ([#1864](https://github.com/logicplanes/kaeso/pull/1864))

### Fixed

- The release now sets the Windows and Linux app's `Cargo.lock` to the release's version and checks it, so the app builds with `--locked` again. The app's CI jobs had failed since 0.8.0 because the lockfile was left at 0.7.9. ([#1860](https://github.com/logicplanes/kaeso/pull/1860))
- When Claude refuses an Anthropic Messages app's own request as "bound to a different conversation" and the app left `block_binding` unset, Kaeso sends it once more with `drop_block`, or without the thinking blocks where `drop_block` can't go. This fixes sessions of apps like Grok Build that shorten earlier tool results. The reply carries `kaeso-adapted: thinking`. An app that set `block_binding` itself still gets Claude's 400, as does a refusal Kaeso can't fix this way. ([#1868](https://github.com/logicplanes/kaeso/pull/1868))
- How the last update ended, and the Updates page, name the update window only where releases install by themselves, and say that Update now tries again only where an admin can start an update. When the installer is run again on an install without the updater, it now says "Turning on the updater, so Kaeso can install new releases". ([#1871](https://github.com/logicplanes/kaeso/pull/1871))
- A code block's chosen tab scrolls fully into view when it was cut off at the start of the tab bar. The bar now measures each tab from its own edge instead of from the code block's box. ([#1872](https://github.com/logicplanes/kaeso/pull/1872))

#### Desktop

- An instance's page in the app for Linux fills the window even when it opens while the window resizes or maximizes. Windows is unchanged. ([#1869](https://github.com/logicplanes/kaeso/pull/1869))
- The app for Mac keeps a narrow window's sidebar sheet, sheets such as the request inspector, and tall dialogs clear of the window buttons. In a wide window, sheets still float at the right as before. ([#1870](https://github.com/logicplanes/kaeso/pull/1870))

### Security

- The OpenAI Chat Completions stream decoder holds a tool call that has no `id` yet for at most 1,024 events or 1 MiB, then passes it on with a generated id, so a provider's reply can no longer make the gateway hold several GiB of memory for one stream. Reported and fixed by Ivole32. ([GHSA-7pp9-858x-v2fq](https://github.com/logicplanes/kaeso/security/advisories/GHSA-7pp9-858x-v2fq))
- A project API key with Platform access calls tools and starts evals with its own tool access, inference access, model list, limits and budgets, not with all of its owner's, and an eval started with a key ends once the key is disabled, archived or expires. Reported and fixed by Ivole32. ([GHSA-c8r7-cj8p-29w9](https://github.com/logicplanes/kaeso/security/advisories/GHSA-c8r7-cj8p-29w9))
- `p521` 0.14.1 and `ecdsa` 0.17.1 close RUSTSEC-2026-0662, where `p521` 0.14.0 can leak private keys used with its digest and prehash signing APIs. Both reach Kaeso through the SAML stack, and only `Cargo.lock` changes. ([#1858](https://github.com/logicplanes/kaeso/pull/1858))
- `css-what` is lifted to 8.1.0 by a pnpm override for the showcase's SVG optimizer, closing three advisories: deeply nested selectors overflowing the call stack in `parse()`, serializing deeply nested selector ASTs overflowing the call stack in `stringify()`, and raw CSS structural delimiters being accepted and re-emitted. ([#1862](https://github.com/logicplanes/kaeso/pull/1862))
- Emails go through `lettre` 0.11.26, which closes five advisories, among them SMTP command injection through line breaks in command arguments, header injection through CR and LF in custom header names, and denial of service through quadratic conversion of line endings. Two of the five concern the file transport and wasm builds, which Kaeso doesn't use. ([#1866](https://github.com/logicplanes/kaeso/pull/1866))

#### Gateway

- Single sign-on takes `openidconnect` from upstream's merged commit of the rsa 0.10 change, the one that fixes the Marvin attack (RUSTSEC-2023-0071), instead of the Logicplanes fork, which is retired. Every resolved package, version and checksum stays the same. ([#1856](https://github.com/logicplanes/kaeso/pull/1856))

## [0.8.0] - 2026-12-08

Kaeso 0.8.0 introduces the `kaeso` client command, a Kaeso app for Windows and Linux, and a choice of how updates install in the gateway and in the apps. The gateway's command is renamed `kaeso-instance`, and the former MCP tool names are removed, so own scripts, health checks and client allowlists may need changes. The release also refreshes the bundled model catalog and moves the Windows and Linux app to Tauri 2.13.

- **Breaking:** The gateway's command is now `kaeso-instance`, and `kaeso-gateway` and `kaeso` are gone from the image. Own scripts, cron jobs and runbooks that run `kaeso-gateway` or `kaeso` in the gateway's container must change to `kaeso-instance`, as must an own health check or entrypoint naming `/usr/local/bin/kaeso-gateway` or `/usr/local/bin/kaeso` (or remove it). `instance admin-sso` becomes `sso instance-admins`. Kaeso's own `compose.yaml`, Helm chart, platform templates and updater need no change. ([#1830](https://github.com/logicplanes/kaeso/pull/1830))
- **Breaking:** The former MCP tool names are removed: MCP calls and tool discovery accept the names the server lists. Scripts and client allowlists that use the former names must be updated; the upgrade notes show how. ([#1845](https://github.com/logicplanes/kaeso/pull/1845))

**Contributors:** @dvnold

**Full changes:** [v0.7.9...v0.8.0](https://github.com/logicplanes/kaeso/compare/v0.7.9...v0.8.0)

### Added

- Docs quick starts can number their steps with `steps: true` in the frontmatter, long examples fold with `collapsed` on a fence, and a fence in a code group takes `title=` to name its tab's file. In the UI library, CodeBlock tab labels no longer wrap and the tab bar scrolls sideways, and a wrapped word wider than its line breaks after a separator or between camel-case parts before it breaks anywhere. Copying still gives the code as written. ([#1820](https://github.com/logicplanes/kaeso/pull/1820))
- The new `kaeso` command manages many instances from a terminal: `kaeso instance` adds, lists, switches, renames and removes instances, and `kaeso login` signs in through the browser, or with `--device` for machines without a browser. The gateway gains the device authorization grant, and the console a `/device` page where a signed-in person enters the code. ([#1832](https://github.com/logicplanes/kaeso/pull/1832))
- The `kaeso` command has downloads for macOS, Linux and Windows, installers that compare the download's SHA-256 with `kaeso-checksums.txt`, `kaeso upgrade`, `kaeso version` and `kaeso man`. `kaeso upgrade` refuses a command that Homebrew, Scoop, winget, Nix, a deb or an rpm installed and names that manager's update. ([#1836](https://github.com/logicplanes/kaeso/pull/1836))
- `kaeso up [name]` installs and starts a local Kaeso with Docker, and `kaeso down`, `restart`, `status`, `logs`, `update`, `admin`, `local list` and `local remove` manage it afterwards. Several installs run side by side, each in its own folder and Compose project, on a free local port picked from 8080. `kaeso local remove` deletes an install with its data after the name is typed, or with `--yes`. ([#1837](https://github.com/logicplanes/kaeso/pull/1837))
- The `kaeso` command manages organizations, projects, members, keys, providers, models, aliases, limits, usage, request logs, audit and more of the Platform API, with `--json` on every command and `--yes` to skip the question before a removal. `kaeso api <method> <path>` covers everything else. What an instance refuses to an agent, such as creating a platform key, is left to the console. ([#1838](https://github.com/logicplanes/kaeso/pull/1838))
- Kaeso has an app for Windows and Linux with a native window around the console of every instance you add, an instance selector, cookies and storage isolated per instance, browser sign-in and downloads to the Downloads folder. It ships as an NSIS installer for Windows and as deb, rpm and AppImage packages for Linux, with signed self-updates for the installer and the AppImage. The Windows installer is not code-signed, so SmartScreen may warn. ([#1833](https://github.com/logicplanes/kaeso/pull/1833))
- The app for Mac has Check for Updates… again, below About, in builds that update themselves, and a switch for how updates install. On, the default, a downloaded update installs when the app quits or with a quiet relaunch while nobody uses the Mac; off, Sparkle's window shows the release notes with Install Update, Remind Me Later and Skip This Version, and nothing downloads before that. ([#1839](https://github.com/logicplanes/kaeso/pull/1839))
- The app for Windows and Linux lets people choose on Account › Desktop whether updates install by themselves (the default: checked at launch and once a day, installed when the app quits) or the app asks first with what's new. The NSIS installer and the AppImage update themselves; a deb or rpm copy belongs to the package manager, so the Desktop page says it doesn't update itself and the app says once when a new version is out, with Open Release Page. ([#1844](https://github.com/logicplanes/kaeso/pull/1844))

### Changed

- The gateway's command is now `kaeso-instance`, the only name: `kaeso-gateway` and `kaeso` are gone from the image, and `instance admin-sso` is now `sso instance-admins`. The image keeps its name, `ghcr.io/logicplanes/kaeso-gateway`. Own scripts, cron jobs, runbooks, health checks or entrypoints that name the old commands or their paths in `/usr/local/bin` must change. `--help` now groups the commands, and `healthcheck` and `openapi` are no longer hidden. ([#1830](https://github.com/logicplanes/kaeso/pull/1830))
- Amazon Bedrock, fal and Baidu Qianfan get distinct provider icons in provider pickers, lists and model badges. Amazon and Baidu models show the corresponding icon on other hosts too, and the provider names remain accessible. ([#1831](https://github.com/logicplanes/kaeso/pull/1831))
- The Kaeso app for Windows and Linux and the `kaeso` command share one instance list: an instance added, renamed or removed in one shows in the other within a second. The file format is unchanged. Removing an instance in the app also deletes the command's stored sign-in for it, and an older app list is merged into the shared one once. Opening or switching in the app never changes the command's current instance; the app sets it only when adding an instance while none is current, and clears it when removing the one it names. ([#1835](https://github.com/logicplanes/kaeso/pull/1835))
- Instance admins choose again how releases install: Automatically, in the update window and still the default for new installs, or Manually, where nothing installs until an admin presses Update now, which installs in both modes. `updates.mode` and `KAESO_UPDATES_MODE` take `automatic` or `manual` again, and `PATCH instance/updates/settings` accepts `manual`. Existing installs stay automatic; an admin who wants them to wait chooses Manually after the upgrade. ([#1840](https://github.com/logicplanes/kaeso/pull/1840))
- The Kaeso apps get an Account › Desktop page, shown only inside a Kaeso app, with the app's running version, a Check for updates button and the switch for installing updates automatically. Appearance keeps only the look. In a browser there is no tab, and the page address leads to Account. A copy of the app that can't update itself shows its name and a note, with no button or switch. ([#1841](https://github.com/logicplanes/kaeso/pull/1841))
- The bundled model catalog is refreshed and holds 3,168 models. Amazon's Ergo model IDs are recognized on Hugging Face and Ollama, and Subquadratic models use their hosting provider's icon. ([#1847](https://github.com/logicplanes/kaeso/pull/1847))

#### Desktop

- The dependency checks (`cargo deny`) now report every unmaintained crate, and the root and the Windows and Linux app configurations ignore the zbus 5 advisories RUSTSEC-2026-0370, -0371 and -0372, with the reason they stay: the newest `keyring` Linux store and two Tauri plugins still need zbus 5. ([#1843](https://github.com/logicplanes/kaeso/pull/1843))

### Removed

- The former MCP tool names are removed: MCP calls and tool discovery accept the names the server lists. A separate lookup keeps redaction working for tool calls from earlier versions that are still in the activity log. The upgrade notes show how to update scripts and client allowlists. ([#1845](https://github.com/logicplanes/kaeso/pull/1845))

### Fixed

- `Button` now adds the hidden text "(opens in a new tab)", as `Link` does, whenever it opens a new tab: an external `href` without a `target`, or `target="_blank"`. Before, screen-reader users heard only "link". `target="_self"` and internal addresses are unchanged, and an icon-only button keeps its `aria-label` as its name. ([#1821](https://github.com/logicplanes/kaeso/pull/1821))
- Project settings sit in one 760px column centred beside the sidebar, title included, like the organization, account and instance settings. Below 1024px the column fills the panel. Lists, tables, logs and dashboards still fill the panel. ([#1823](https://github.com/logicplanes/kaeso/pull/1823))
- While the sidebar's list scrolls, its line is now drawn under Search, where the list goes under, instead of along the Search button's top edge. With nothing between the head and the list, as in the docs and the showcase, it stays at the head's foot. ([#1826](https://github.com/logicplanes/kaeso/pull/1826))
- Pill tabs keep their 44px hit area under a coarse pointer, through a new `tap-room` utility; before, their sideways-scrolling row cut it back to 32px. The underline row is unchanged. ([#1827](https://github.com/logicplanes/kaeso/pull/1827))
- The app for Mac's find in page keeps the current match readable in light mode, where it was a dark block with black text. While the find bar is open, and after it closes until the selection leaves the match, the selection takes the find highlight's colors. Only the current match is marked, as before. ([#1829](https://github.com/logicplanes/kaeso/pull/1829))
- The Kaeso app for Windows gets its menu shortcuts, Alt menu keys, dark title bar, browser sign-in and external links, which WebView2 had kept from it. The bridge with the console never started because WebView2 runs `shell.js` before the document has its root element, and menu keys pressed while a page had the focus never reached the window's menu. ([#1834](https://github.com/logicplanes/kaeso/pull/1834))

#### CLI

- The CLI installer now requires a nonempty output file as well as a successful downloader exit, so it keeps its missing-release message when the downloader succeeds without leaving a checksum file. ([#1849](https://github.com/logicplanes/kaeso/pull/1849))

#### Desktop

- The app for Mac's titlebar sidebar, back and forward buttons look off when there is nowhere to go and dim while the window is in the background, as macOS's own toolbar buttons do. In light mode every button used to come out opaque black whatever its state. ([#1828](https://github.com/logicplanes/kaeso/pull/1828))

### Security

- The app for Windows and Linux runs on Tauri 2.13 with glib 0.22, which removes glib 0.18 from its lockfile and closes RUSTSEC-2024-0429, an unsound `VariantStrIter` in glib below 0.20. No crate in the app's tree called `VariantStrIter`, so the bug wasn't reachable. Two Linux layout problems that came with the version bump, a second instance staying on top and pages a menu bar too tall, are fixed in the same change. ([#1842](https://github.com/logicplanes/kaeso/pull/1842))

## [0.7.9] - 2026-12-07

Kaeso 0.7.9 fixes the crash that stopped the Kaeso app for Mac 0.7.8 from opening; an installed 0.7.8 has to be replaced with the disk image from this release. Most of the rest is documentation: ranked search, Copy page, a Secure your install page, a sidebar that opens only your section, and long pages split into pages of their own. The Tabs component also no longer scrolls the page to itself.

**Contributors:** @dvnold

**Full changes:** [v0.7.8...v0.7.9](https://github.com/logicplanes/kaeso/compare/v0.7.8...v0.7.9)

### Added

- The docs search ranks results in three groups: pages whose title holds every word, then headings, then sections whose text holds them. Each result shows a line of the matching text with the searched words in semibold, a plural finds its singular, and when nothing is found a longer word may have one typo. The index loads only when someone points at or focuses the search button or opens the search. In the UI library, `CommandItem` gains `description` and `highlight`, and `CommandPalette` accepts `filter={false}` to show items as given. ([#1805](https://github.com/logicplanes/kaeso/pull/1805))

#### Documentation

- Copy page under every docs page's description puts the page's Markdown on the clipboard. Its menu has View as Markdown, Open in ChatGPT and Open in Claude, and the last two open a new chat that asks the assistant to read the page's Markdown, in the page's language. ([#1816](https://github.com/logicplanes/kaeso/pull/1816))
- Operations gains Secure your install, one page of checks that harden an install, each with a pointer to the page that has the details. The upgrades page now leads with the updater before updating by hand, and the Operations sidebar follows the order of its overview. ([#1803](https://github.com/logicplanes/kaeso/pull/1803))

### Changed

- The docs sidebar opens only the group you're in, folds sub-pages under their page unless you're on it or one of them, and scrolls the current page into view. On this page scrolls by itself when taller than the window, and below 1280 px it folds under the page's description on pages with three or more headings. In the UI library, `Sidebar.Group` gains `current` and `TableOfContents` gains `collapsible`. ([#1812](https://github.com/logicplanes/kaeso/pull/1812))

#### Documentation

- Every one of the 101 settings on the configuration page is an entry with its own anchor named for its variable, such as `#kaeso_listen`, with its TOML key, type, secret and default. The 50 provider base URL rows become one table. A test reads the gateway's settings snapshot and fails when an entry is missing or duplicated, or its key, type, secret or default differs from the gateway's. ([#1802](https://github.com/logicplanes/kaeso/pull/1802))
- Long prose tables in the docs become entries and lists with their wording kept: the model API's response headers, the Platform API paths, the metrics, a model's values, the Concepts terms, error causes per status with an anchor such as `#429`, and the commands on the installation page. Tables of short facts stay tables. ([#1804](https://github.com/logicplanes/kaeso/pull/1804), [#1817](https://github.com/logicplanes/kaeso/pull/1817))
- Long console guides are split into pages of their own: reading a request and keeping, exporting and deleting logs leave request logs, aliases and model names leave models and aliases, single sign-on leaves organizations and projects, and self-hosted model servers leave custom providers. Reading usage moves to a page now titled Read and share usage. The existing page addresses stay. ([#1806](https://github.com/logicplanes/kaeso/pull/1806), [#1809](https://github.com/logicplanes/kaeso/pull/1809), [#1810](https://github.com/logicplanes/kaeso/pull/1810), [#1811](https://github.com/logicplanes/kaeso/pull/1811))
- The model API reference moves realtime sessions and replies' costs, headers and feedback to their own pages, the MCP server reference moves its protocol, tokens and policies to one, and the sign-in guide moves the rules for single sign-on accounts to one. The API pages now take their sidebar order from the API overview's list. ([#1808](https://github.com/logicplanes/kaeso/pull/1808), [#1813](https://github.com/logicplanes/kaeso/pull/1813), [#1814](https://github.com/logicplanes/kaeso/pull/1814))
- A second German pass on the rewritten docs pages changes wording only: sentence splits, word order, the provider names in the configuration base URL table (the Groq and OpenRouter rows said Azure), and the usage page's title. No heading, link, anchor, code block or command changes. ([#1807](https://github.com/logicplanes/kaeso/pull/1807), [#1818](https://github.com/logicplanes/kaeso/pull/1818))
- Every docs page loads about 10 kB less: each language's site module now holds only the sidebar, page addresses and titles, and loaders, and a page's description and file travel with its own chunk. On this page is built from the page's headings when it loads. Nothing changes on screen. ([#1819](https://github.com/logicplanes/kaeso/pull/1819))

### Fixed

#### Desktop

- The Kaeso app for Mac opens again. 0.7.8 crashed every time it started, before it could look for updates, so an installed 0.7.8 can't update itself: download `Kaeso-0.7.9.dmg` from this release and drag Kaeso into Applications to replace it. ([#1822](https://github.com/logicplanes/kaeso/pull/1822))

#### UI library

- `Tabs.List` keeps the selected tab in view by scrolling its own row instead of calling `scrollIntoView`, so a page whose tabs sit below the first screen no longer scrolls down to them by itself after it loads or when the row resizes. It does nothing when the row doesn't overflow. ([#1815](https://github.com/logicplanes/kaeso/pull/1815))

## [0.7.8] - 2026-12-06

Kaeso 0.7.8 adds a native app for Mac that signs in through your browser, and Kaeso and that app now install updates by themselves where they can, with no update button. Installs set to manual updates move to automatic, while major versions and releases with steps by hand still wait for an instance admin. The gateway does less work per model request, starts with about 30% less peak memory, and spends less on request logging for long agent conversations. The request log's session summary also becomes a waterfall of prompts and agents.

**Contributors:** @dvnold

**Full changes:** [v0.7.7...v0.7.8](https://github.com/logicplanes/kaeso/compare/v0.7.7...v0.7.8)

### Added

- Kaeso has an app for Mac (macOS 14 or later) that holds the console of every install you use in one window, with its own sidebar, menus and shortcuts, browser sign-in and updates through Sparkle. An instance selector adds an install by its address and checks that Kaeso answers there, and each instance keeps its own cookies, storage and cache. The Release workflow builds, signs and notarizes the app; without the `release-macos` environment's secrets, a release ships without it. ([#1796](https://github.com/logicplanes/kaeso/pull/1796))
- The Mac app signs in, and confirms it's you before a sensitive action, through the default browser, where single sign-on, passkeys and password managers work. `POST auth/app-handoff` makes a one-time code for a PKCE (S256) challenge from a full console session and `POST auth/app-handoff/exchange` trades the code and its verifier for a new session cookie; each code works once within 60 seconds. With `recent`, the browser's own sign-in must be from the last 15 minutes or the gateway answers `recent_sign_in_required`, and `auth/methods` answers `app_handoff`, which is false on a read-only demo. ([#1797](https://github.com/logicplanes/kaeso/pull/1797))

#### UI library

- When an organization or project name in the sidebar's head is cut off, hovering it shows both names in full in a tooltip. Under a project, the organization's line is dimmed so the two names read apart when they wrap, and a name that fits shows no tooltip. ([#1792](https://github.com/logicplanes/kaeso/pull/1792))

#### Documentation

- The documentation build also writes every page as Markdown at its address with `.md`, an `llms.txt` for each of the three languages, and a Markdown alternate link in each page's head. Links to images and other files stay relative in the Markdown, so they do not resolve on the site, and the host has to serve `.md` and `llms.txt` files as text. ([#1799](https://github.com/logicplanes/kaeso/pull/1799))

### Changed

- A visitor to a read-only demo (`auth.demo_user`) is signed in as soon as the sign-in page learns it is a demo, and the Explore the demo click is gone from the first visit. Someone who just signed out stays on the page, which still offers Explore the demo. The notice banner above every page is removed, and the account menu links the installation guide on a demo. ([#1766](https://github.com/logicplanes/kaeso/pull/1766))
- The request log's session summary opens with four numbers (cost, requests, tokens and time) and draws prompts and agents as bars on one time axis, with subagents nested under the agent that started them. Entries of `GET …/logs/sessions` carry `ended_at`, when the last of their requests to finish ended. The UI library gains a `Waterfall` component, and the request logs page of the documentation describes the new view. ([#1768](https://github.com/logicplanes/kaeso/pull/1768))
- The gateway sets `x-robots-tag` with a header layer instead of a middleware on every response, so it no longer boxes the rest of the stack and the middleware's own future for every request. The header stays `noindex, nofollow`. ([#1784](https://github.com/logicplanes/kaeso/pull/1784))
- Project tiles carry their project's first letter, with a letter colour per swatch for contrast. All projects and Back to app are full rows in the sidebar, the settings search sits in the search row with a clear button, and the line above your account goes away when the list is short. A menu opened from a sidebar row is at least as wide as the row. ([#1785](https://github.com/logicplanes/kaeso/pull/1785))
- Kaeso installs every release its updater can install by itself in the update window, and the Kaeso app for Mac installs its updates by itself too, and no interface has an update button any more. Installs set to manual move to automatic and start at the next window; `updates.mode` and `KAESO_UPDATES_MODE` are skipped with a warning to remove them, and `PATCH instance/updates/settings` with `mode: manual` answers 400. A new major version, a release with steps by hand and a release whose last update rolled back still wait for an instance admin; an install with `updates.check = false` still contacts no release server, and a Helm install or one without the updater updates by hand as before. ([#1801](https://github.com/logicplanes/kaeso/pull/1801))

#### Gateway

- The gateway does less work per model request: about 15% less because it builds a request's work in place instead of copying it to the heap, about 3% less because a finished request's record moves as a pointer, and about 3% less because it reads a project's settings once and skips admission when no limit counts the request. A limit that counts the request is applied exactly as before. ([#1769](https://github.com/logicplanes/kaeso/pull/1769), [#1770](https://github.com/logicplanes/kaeso/pull/1770), [#1771](https://github.com/logicplanes/kaeso/pull/1771))
- The gateway does about 2% less work per model request each because pricing borrows the recorded usage and because it writes the `Server-Timing` header and key hashes directly, and about 1% less each because provider metrics keep their series and a provider's path is joined to the parsed base URL. With JSON logs it does about 2% less because recording a span's field appends it instead of rewriting all of them. Prices, costs, the header, the hashes and log lines read the same. ([#1772](https://github.com/logicplanes/kaeso/pull/1772), [#1773](https://github.com/logicplanes/kaeso/pull/1773), [#1774](https://github.com/logicplanes/kaeso/pull/1774), [#1775](https://github.com/logicplanes/kaeso/pull/1775), [#1776](https://github.com/logicplanes/kaeso/pull/1776))
- The gateway no longer copies a request to a model, rather than an alias, before its first try. This saves about 3% of the work on a long agent conversation. ([#1781](https://github.com/logicplanes/kaeso/pull/1781))
- The gateway starts with about 30% less peak memory because it parses and writes KPMR data off the request threads and keeps the data it already holds. What is stored and served doesn't change. ([#1780](https://github.com/logicplanes/kaeso/pull/1780))
- Agent requests answer sooner under load with request logs on: for a request of 16 KB or more, the log's reading yields once first, so the sources note and the reply's last write go before it. With one client the other worker is free, so a single agent sees no change. What the log keeps doesn't change. ([#1788](https://github.com/logicplanes/kaeso/pull/1788))
- With request logs on, the gateway scans a request for media a block at a time instead of a byte at a time, which cuts the logging work on a long agent conversation by about a fifth. It also hashes a conversation with aws-lc, which is faster on CPUs without SHA extensions and cuts that work by another eighth. The hash is the same, so parts written before are found again. ([#1789](https://github.com/logicplanes/kaeso/pull/1789), [#1790](https://github.com/logicplanes/kaeso/pull/1790))

#### KPP

- Encoders with 32 extra keys or fewer track the keys they have written in a list instead of a hash set, which saves about 1% of the work per model request; larger objects still use the set. Checking a request for its provider writes a path only when a check fails, which saves about 4% on a long agent conversation, and an Anthropic request body is written into a buffer sized for it, which saves about 3% there. What is written and the errors reported stay the same. ([#1777](https://github.com/logicplanes/kaeso/pull/1777), [#1782](https://github.com/logicplanes/kaeso/pull/1782), [#1783](https://github.com/logicplanes/kaeso/pull/1783))

#### Console

- The sample data from `pnpm seed` uses current models only, so the seeded organization's overview no longer opens with a warning that projects use retiring models. The two speech requests that used `tts-1` are gone, since OpenAI has no current speech model. ([#1767](https://github.com/logicplanes/kaeso/pull/1767))

#### Documentation

- The Release workflow puts the disk image and `appcast.xml` for the app for Mac on the release before publishing it, since a published release takes no more files. A new job records the disk image's build provenance. If the app fails to build or isn't notarized, nothing is published. ([#1800](https://github.com/logicplanes/kaeso/pull/1800))

### Fixed

- The console's pages line up on laptops and phones: limits filter and sort from a toolbar under the header, and in list rows with more than one line the icon and avatar sit on the title's line while one-line rows stay centred. A sheet's subtitle, such as a request id, wraps between words, and when a tab row is cut the selected tab scrolls in whole. Slowest hours and playground recording names go through the console's date formatter, so they read day first on a 24-hour clock like other dates. ([#1787](https://github.com/logicplanes/kaeso/pull/1787))
- The console sizes the audit log's time column from the widest time a row can show, and project settings, memberships and a member's sheet show a project's colour and letter instead of grey initials. A limit's period and scope end in an ellipsis instead of being clipped mid-letter, and a list subtitle with under 4rem of room hides its words. A toast no longer offers Try again for a refusal such as the read-only demo's or a missing right, while a conflict, a rate limit or an unreachable or failing gateway still does. ([#1793](https://github.com/logicplanes/kaeso/pull/1793))
- Dashboards lay out their columns by their own width: two columns from 768px, three from 960px and four from 1024px, so they fit beside the sidebar and in a narrow window. A cell's title too long for its cell wraps instead of ending in an ellipsis. ([#1794](https://github.com/logicplanes/kaeso/pull/1794))

#### UI library

- The settings sidebar's Back to app link fills its row and truncates a long label, so it lines up with the rows under it in the settings sidebar and in the project sidebar. ([#1779](https://github.com/logicplanes/kaeso/pull/1779))

## [0.7.7] - 2026-12-05

Kaeso 0.7.7 groups Claude Code requests by session, user prompt and agent in the request log, the Platform API and the console. It fixes a case where writes could still fail after a PostgreSQL failover, and the gateway does about 5% less work per model request. Dependency updates fix a timing leak in the RSA library that single sign-on uses to check ID tokens and a low-severity issue in the lint tools, which never ships.

**Contributors:** @dvnold

**Full changes:** [v0.7.6...v0.7.7](https://github.com/logicplanes/kaeso/compare/v0.7.6...v0.7.7)

### Added

- The request log groups Claude Code's requests by session, user prompt and agent, with their tokens and cost. Kaeso keeps the session, prompt, agent, parent agent, agent type and request kind named by the `x-claude-code-*` request headers in six new request log columns (ClickHouse migration 0028). A value outside its length or character limits is dropped and the request still goes through; without a valid session id, nothing is kept. The log, its export and the running requests take `client_session`, `client_prompt`, `client_agent` and `client_request_class` filters, the new `GET …/logs/sessions` endpoint sums requests per session, and the console and the MCP server gain matching views and a `get_project_logs_sessions` tool. ([#1762](https://github.com/logicplanes/kaeso/pull/1762))

#### Documentation

- The repository gains a workflow that scans each pull request's change with the Claude Security plugin and posts one comment review. It is skipped until a maintainer sets the repository variable `CLAUDE_SECURITY` to `on`, and a scan needs the secret `ANTHROPIC_API_KEY`. Drafts, Dependabot's pull requests and pull requests from forks pass without a scan. This concerns the repository's checks only. ([#1616](https://github.com/logicplanes/kaeso/pull/1616))

### Changed

#### Gateway

- The gateway does about 5% less work per model request, because pricing a request no longer copies the model's whole price list. Prices and costs don't change. ([#1764](https://github.com/logicplanes/kaeso/pull/1764))

### Fixed

- After a PostgreSQL failover, the next writes land even when the first write timed out on new connections to the standby. A server found read-only is now recorded as a refused statement is, so pooled connections opened before it are checked at their next use, and only those that reach a read-only server are closed. ([#1765](https://github.com/logicplanes/kaeso/pull/1765))

#### Console

- The request inspector's header fits a phone: the status code stays on one line, and below the phone breakpoint Open in Playground shows only its icon. Its name stays the button's accessible name and tooltip, and desktop and tablet keep the label. ([#1763](https://github.com/logicplanes/kaeso/pull/1763))

### Security

- Single sign-on checks ID tokens with openidconnect 4.1 on rsa 0.10, which fixes the timing leak about private-key operations in rsa before 0.10.0 (RUSTSEC-2023-0071, medium). openidconnect is taken from a fork commit pinned in the workspace until a release includes the change, and the exceptions for this advisory and two others leave `deny.toml` and `osv-scanner.toml`. ([#1761](https://github.com/logicplanes/kaeso/pull/1761))
- The lint tools use minimatch 11.0.10, which fixes a low-severity issue where an options object with a `__proto__` key poisons the shared matcher cache in 11.0.6 through 11.0.9. minimatch 11 comes in only through ESLint and typescript-eslint, so it runs in lint and never ships. ([#1760](https://github.com/logicplanes/kaeso/pull/1760))

## [0.7.6] - 2026-12-05

Kaeso 0.7.6 fixes the gateway count in the anonymous usage report after a restart, and makes Kilo Code, OpenCode and Claude Code work better with models in other formats. The docs gain integration guides, guides for moving from LiteLLM or Helicone, and a reorganised set of entry pages. The docs build moves to a DOMPurify release that fixes a high-severity bypass. Nothing in this release requires changes when you upgrade.

**Contributors:** @dvnold

**Full changes:** [v0.7.5...v0.7.6](https://github.com/logicplanes/kaeso/compare/v0.7.5...v0.7.6)

### Added

#### Documentation

- A new Integrations section has guides for OpenClaw, LibreChat, Pydantic AI, Mastra and Promptfoo. Two further guides cover moving from LiteLLM or Helicone, with tables that map their settings and headers to Kaeso's. The Get started index and the front page link the new pages. ([#1759](https://github.com/logicplanes/kaeso/pull/1759))

### Changed

- The reason given for an advisory ignore in `deny.toml` and `osv-scanner.toml` now says crypto-bigint 0.7, so the repository's version check no longer reads it as a Kaeso version. This concerns the repository's checks only; no ignore changed. ([#1746](https://github.com/logicplanes/kaeso/pull/1746))
- The UI library's `ThemeProvider` leaves the page root alone on mount when its `data-theme` is already the one it would set, which removes a redundant restyle of the whole page on each load. Transitions are still held when the theme really changes: a switch in the theme menu, a system change, or a mount where the page's theme differs from the stored one. ([#1749](https://github.com/logicplanes/kaeso/pull/1749))

#### Documentation

- The performance page shows the newest benchmark run, with Kaeso 0.7.0 to 0.7.5 each run as its own gateway next to LiteLLM Rust, LiteLLM Python, Bifrost and Portkey. It reports 4% fewer requests a second for 0.7.5 than 0.7.4 on that machine (7% with request logs) and says what is known about the cause. ([#1750](https://github.com/logicplanes/kaeso/pull/1750))
- The documentation writing guide says what every page does, limits tables to short facts, and adds parameter entries for settings, request fields, commands and errors that each need a description. It also sets the tool tabs for coding-tool setups. ([#1752](https://github.com/logicplanes/kaeso/pull/1752))
- Docs tables whose rows carry prose are drawn as entries, a name with its facts and description, instead of squeezed columns. A `####` heading that is one code span starts a parameter entry drawn the same way, and the site frame is about 2 kB gzipped smaller per language. ([#1753](https://github.com/logicplanes/kaeso/pull/1753))
- The docs open with a path for every reader, and the quick start ends with a step that connects a coding tool. The installer's details move to a new section on the installation page, the coding tools page gets a short section per tool, and the sidebar groups follow the reader's path; no page address changes. ([#1754](https://github.com/logicplanes/kaeso/pull/1754))
- The core guides open with what you achieve. The deep reference on what a running request holds against a budget moves to a new page, How limits work, and the provider keys guide groups providers by what a key needs. ([#1755](https://github.com/logicplanes/kaeso/pull/1755))

### Fixed

- A usage report sent soon after a restart counts only the gateways that run, not the one the restart replaced. A gateway now sends the report only after running for 15 minutes, counts only from its own start, and removes its row from `gateway_replicas` when it shuts down. Before, turning the report on and restarting could report `"replicas": "2-3"` for a single gateway. A gateway that crashes while others keep running still counts for up to 15 minutes in their reports. ([#1748](https://github.com/logicplanes/kaeso/pull/1748))

#### KPP

- Kilo Code and OpenCode now work with Claude models through the OpenAI-compatible provider. The `cache_control` they put on a message, a replayed tool call or a `tool` message becomes a cache breakpoint instead of being refused with `Unsupported`. It may be dropped for other formats when it parses as a hint (`type: ephemeral`, optional `ttl` of `5m` or `1h`), any other value is still refused, and Chat providers get every key as written. ([#1756](https://github.com/logicplanes/kaeso/pull/1756))
- Claude Code recovers by itself when a model in another format can't take context editing or a task budget. When the request's `anthropic-beta` header carries the field's beta value, Kaeso's refusal ends with `capability_rejected: beta_header:<value>`, and Claude Code retries without it. Without the header the message is unchanged, and the existing hint about disabling Claude Code's experimental betas stays for clients that don't read the token. ([#1758](https://github.com/logicplanes/kaeso/pull/1758))

### Security

- The docs build uses DOMPurify 3.5.1, which fixes a high-severity `SAFE_FOR_TEMPLATES` bypass in versions before 3.5.0. DOMPurify comes in only through `mermaid`, which the docs build runs in its own scripts to draw diagrams, so it never ships in a page. ([#1745](https://github.com/logicplanes/kaeso/pull/1745))

## [0.7.5] - 2026-12-04

Kaeso 0.7.5 adds a prompt library, datasets and evals, organization-level limits and budgets, SAML 2.0 sign-in, and support for OpenAI's Realtime API and Anthropic's Message Batches API. Guardrails now check every request that carries text, every TLS connection prefers hybrid post-quantum key exchange, and MCP agents start with a lean tool list. Many fixes make coding tools such as Codex, Gemini CLI and the Grok Build TUI work with more models, and several fixes address failures of ClickHouse and PostgreSQL. Two changes need a look before upgrading: apps that pass `lucide` icons to the UI library's `Icon`, and installs with allowed networks, which now also hold agents and MCP portal sign-ins.

- **Breaking:** Apps that import icons from `lucide` to pass to the UI library's `Icon` must take them from `@logicplanes/kaeso-ui/octicons` or the icon vocabulary instead; apps that use the vocabulary change nothing. ([#1557](https://github.com/logicplanes/kaeso/pull/1557))
- **Breaking:** Allowed networks now also hold agents (Kaeso's MCP server) and MCP portal sign-ins, so a client outside the lists that are set is refused with 403; check your lists before upgrading, in particular for clients that reach Kaeso from their maker's servers, such as Claude on the web. ([#1722](https://github.com/logicplanes/kaeso/pull/1722))

**Contributors:** @dvnold

**Full changes:** [v0.7.4...v0.7.5](https://github.com/logicplanes/kaeso/compare/v0.7.4...v0.7.5)

### Added

- Release artwork has a new `glow` style: the release's name in white on a near-black ground, lit by one bloom of light. The gateway accepts `glow` in the feed's `art` and keeps it, and stored specs of earlier releases still draw their flat style as before. ([#1519](https://github.com/logicplanes/kaeso/pull/1519))
- Stop sequences, `seed` and output limits below 16 tokens now work for requests from another format to Grok and other models served through OpenAI Responses. Kaeso ends the reply itself at a stop sequence or at the app's limit (sending 16 for a limit below 16) and names those fields in `kaeso-adapted`; it leaves out `seed` and names it in `kaeso-left-out`. A Responses app's own limit below 16 is still refused. ([#1556](https://github.com/logicplanes/kaeso/pull/1556))
- OpenAI-format model lists describe each model in the fields of OpenRouter's model list: `name`, `context_length`, `top_provider`, `architecture`, `pricing` and `supported_parameters`. The data comes from the project's catalogue, overrides included, and prices are the base prices requests are costed at, in USD per token. ([#1562](https://github.com/logicplanes/kaeso/pull/1562))
- The new setting `search_engines` (`KAESO_SEARCH_ENGINES`, default `false`) decides whether search engines and AI crawlers may index an install. Off, the console and the gateway answer `/robots.txt` with `Disallow: /` and send `X-Robots-Tag: noindex, nofollow`; on, the console's `robots.txt` allows the sign-in page and the files that draw it, and the gateway stays `noindex`. ([#1576](https://github.com/logicplanes/kaeso/pull/1576))
- JSON mode now works with Claude and Amazon Bedrock, which have none: Kaeso asks for one JSON object in a sentence at the end of the system prompt and names the app's field in `kaeso-adapted`. The reply is passed through as it is with no retry, so a reply cut at the output limit isn't JSON. ([#1589](https://github.com/logicplanes/kaeso/pull/1589))
- A JSON schema for a model without structured output, such as DeepSeek, whose provider has a JSON mode now goes as that JSON mode plus the schema in the system prompt, and the app's field is named in `kaeso-adapted`. Only a schema with an object root goes this way, and the schema is instructed, not enforced. Where the provider has no JSON mode, including DeepSeek's Anthropic-format endpoint, the schema is still refused. ([#1598](https://github.com/logicplanes/kaeso/pull/1598))
- A limit's scope is now a set of any number of catalogue models and providers. A request counts, and a hard limit refuses it, when its model is in the set or the provider that serves it is. The migration moves each existing single-model scope into the new set; a refusal by a limit that names the serving provider ends `for Anthropic` (for example), while one that matched by model keeps `for this model`. ([#1615](https://github.com/logicplanes/kaeso/pull/1615))
- Organizations can have limits and budgets of their own, counting every project's requests together or only the projects the limit names, with the same kinds, periods, hard or soft behaviour, alerts and provider or model scopes as a project's. New rights `org.limits.view` and `org.limits.manage` control them, and alerts go to the organization's owners and admins. Settings › Limits manages them, and each project's Limits page shows them read-only. Batches now keep the model id their entry called (`called_model`), so they are checked, charged and recorded under it. ([#1624](https://github.com/logicplanes/kaeso/pull/1624))
- Budgets gain `hour` and `week` windows besides `day`, `month` and `total`. Calendar windows start in the organization's time zone (`limits_time_zone`), and a limit can reset at a chosen hour, weekday or day of the month; `rolling` counts the last N hours (up to 720) or days (up to 90) of an hourly or daily budget. Token limits take a `measure` of `all`, `input`, `output` or `cached`, and a new `request_budget` kind caps successful requests. Changing the time zone moves every window and drops the organization's counters, which rebuild. ([#1626](https://github.com/logicplanes/kaeso/pull/1626))
- Apps that send a model's display name, such as Grok Build (formerly Cursor) sending `Opus 5.5`, reach the alias it spells, `opus-5.5`, when no alias name, `provider/model` or model id matches first and exactly one alias has that spelling. Creating or renaming an alias is now refused with 400 `invalid_request` when another alias of the project differs from the name only in case, `_` or `-`; existing pairs keep working by their exact names, their shared spelling gets the unknown-model 404, and the console marks them Name clash. ([#1631](https://github.com/logicplanes/kaeso/pull/1631))
- Apps send a score for a request to `POST /v1/feedback`, naming it by its `kaeso-request-id`, and members score requests in the console's request inspector. The request log shows the scores, filters by them (`feedback`, `min_score`, `max_score`) and exports them. Scoring needs the new right `logs.feedback.manage`. ([#1633](https://github.com/logicplanes/kaeso/pull/1633))
- Organizations can sign people in with SAML 2.0 as an alternative to OpenID Connect; an organization has one connection of either protocol, and everything after the identity is known follows the OpenID Connect path unchanged. `PUT /orgs/{org}/security/sso` takes `protocol` and a `saml` object, and Kaeso serves its own service provider metadata. Going back to a previous release needs SAML connections removed first, because an older gateway reads one as an OpenID Connect connection without a key and refuses to start. ([#1634](https://github.com/logicplanes/kaeso/pull/1634))
- Web searches with a cap on their searches (`max_uses` on Anthropic's tool, `max_tool_calls` on an OpenAI Responses request) and Anthropic's long-context beta now work under spend budgets instead of being refused, when the model has the price. For the beta, the model's listed window must already be 1,000,000 tokens, or the model must have `price_tiers`. Budgets count each search, but the tokens a search adds can still take a hard token budget past its amount. Features without a price or a count are still refused, and so is every batch line. A web search without its cap is told which field to send. ([#1635](https://github.com/logicplanes/kaeso/pull/1635))
- Request-phase guardrails now check every request that carries text, not only chat: embeddings, reranking, decisions, image and video prompts, speech, sound effects, music, token counts and batch files. The guardrail contract's `Asked` gains `endpoint` and `source` gains `batch`, so services written for chat keep working. A blocked request is a 400 in the app's format, 498 in Cohere's rerank format, and 400 instead of 500 in ElevenLabs' and Deepgram's. Realtime sessions, transcriptions, audio translations and voice changes are still unchecked. ([#1636](https://github.com/logicplanes/kaeso/pull/1636))
- An alias route can choose the cheapest, fastest or least busy model with a `best` step, which ranks 2 to 8 branches by `cost`, `latency`, `throughput` or `least_busy`. It tries the best branch first, then the next best, then its `fallback`. Latency and throughput come from recent requests, so at a few requests a minute a step mostly keeps the route's order, and `least_busy` counts are not shared between gateways. ([#1639](https://github.com/logicplanes/kaeso/pull/1639))
- An organization, a project, an API key and an org platform key can each hold up to 50 IPv4 or IPv6 networks (`allowed_networks`); a request passes only when the caller's address is inside every list that is set. A project's list must lie inside the organization's, and a key's inside the organization's and the project's. Refusals are 403 in the app's own format. Console sessions, source ingest keys and SCIM tokens are not checked, and `X-Forwarded-For` counts only when the peer is in `KAESO_TRUSTED_PROXIES`. ([#1640](https://github.com/logicplanes/kaeso/pull/1640))
- Kaeso serves Anthropic's Message Batches API under `/v1/messages/batches` for Anthropic models, in Anthropic's format and at half the live price, so `client.messages.batches.create(...)` from the Anthropic SDK no longer answers 404. Create, list, get, cancel, delete and results are supported, and each result is recorded in the request log. ([#1641](https://github.com/logicplanes/kaeso/pull/1641))
- Kaeso serves OpenAI's Realtime API over WebSocket on `/v1/realtime` for OpenAI's realtime models, so the SDKs' realtime clients connect through it. A session counts as one request, its usage is added to budgets after every response and every 30 seconds, and a used-up hard spend budget ends it with an `insufficient_quota` error event. Each session is one `realtime` entry in the request log. ([#1642](https://github.com/logicplanes/kaeso/pull/1642))
- A reply's usage object says what the request cost: `usage.cost` in USD in Chat Completions, Responses, Anthropic `usage` and Gemini `usageMetadata`, streamed or not, only in the last usage. The playground and keys whose owner holds `costs.view` see it; projects can turn it off with the `usage_cost` setting (on by default), and the `kaeso-cost` header and the request log stay. Embeddings, images, audio, rerank and decisions keep their cost in the header only. ([#1643](https://github.com/logicplanes/kaeso/pull/1643))
- Settings end with an About page for everyone: the running version, What's new in Kaeso, and the details a bug report asks for, ready to copy. Instance admins also see the update state and a link to Instance › Updates. ([#1660](https://github.com/logicplanes/kaeso/pull/1660))
- In Live mode the request log shows the requests running now as rows, with what each is doing (such as Starting, Streaming, Thinking or Falling back), a duration that counts up and, for streams, the output tokens counting up. When a request ends, its row takes its log entry in the same place, and a running row can be opened in the inspector. ([#1679](https://github.com/logicplanes/kaeso/pull/1679))
- Each project can keep a library of prompts with numbered versions that never change and labels such as `production` that point at one version. Model requests name a prompt with the `kaeso-prompt` header (and `kaeso-prompt-variables`) or, in OpenAI Responses, the `prompt` field. The request log names the prompt and version, and each version shows its usage, cost and feedback scores. Two new rights control viewing and managing prompts. ([#1681](https://github.com/logicplanes/kaeso/pull/1681))
- Projects can keep datasets of test requests with what a good reply holds, added by hand, uploaded as JSON Lines or copied from the request log, one request or every request a log filter keeps. Datasets can be exported as JSON Lines. Three new rights control viewing, managing and adding from the request log, and the console gets a Datasets page. ([#1688](https://github.com/logicplanes/kaeso/pull/1688))
- Evals send each item of a dataset to up to 8 candidates, each a model with an optional prompt version, as the member who started it, and score the replies with scorers such as `exact_match`, `contains`, `regex`, `valid_json`, `json_schema` and `judge`. The console shows per candidate the pass rate and mean of each scorer, cost, tokens and time, and every candidate's reply per item. A run is estimated before it starts and can be cancelled; the request log records these calls with source `eval`. Two new rights control viewing and running evals. ([#1689](https://github.com/logicplanes/kaeso/pull/1689))
- A project's MCP portal offers the project's prompts to connected clients such as Claude Code: each prompt with a `production` label is listed, its arguments are the production version's variables, and `prompts/get` fills them in as `kaeso-prompt-variables` does. Only callers with `prompts.view` in the project see them; for anyone else the list is empty. A version's system messages come as user messages, and its model and settings stay out. A key with tool access now reaches the portal's tools as soon as it is created. ([#1703](https://github.com/logicplanes/kaeso/pull/1703))
- A project's MCP portal also passes on its servers' own prompts and resources, besides their tools, to callers who may call one of that server's tools that is on in the project. A server's prompts are named like its tools (server `x`'s `draft_post` is `x__draft_post`), and a resource's URI gets the server's handle after its scheme. Lists leave out a server that fails or doesn't answer within 10 seconds. Prompts and resources are not in the request log or the review of changed tools. ([#1723](https://github.com/logicplanes/kaeso/pull/1723))
- Installs can send Kaeso a short anonymous usage report, at most once a day: version, channel, deploy kind, architecture, and gateway and request counts as ranges, with no install id, names, addresses or content. It is off until an instance admin agrees in the console or the `usage_report` setting (`KAESO_USAGE_REPORT`) is `on`; `off` never sends and never asks. Admins see the exact JSON, and Instance › Updates turns it off. Turning off the release check stops it too. ([#1709](https://github.com/logicplanes/kaeso/pull/1709), [#1731](https://github.com/logicplanes/kaeso/pull/1731))
- Anyone signed in to the console finds Send feedback in the account menu when the install offers it: a problem, an idea or something else, in up to 2,000 characters, with an optional reply email and optional technical details, and the dialog shows exactly what goes out. The gateway signs the feedback with a key of its own and forwards it to the release server; the browser never contacts it. Instance admins can turn it off under Instance › Updates. ([#1720](https://github.com/logicplanes/kaeso/pull/1720))

#### Documentation

- A new Post-quantum cryptography page says what Kaeso protects against a quantum computer, what depends on other parties such as certificates, providers and load balancers, and how to check an install. ([#1687](https://github.com/logicplanes/kaeso/pull/1687))

### Changed

- The console sidebar shows the organization switcher in an organization and the project switcher in a project where the wordmark stood. Analytics is split into views (Overview, Reliability, Cost and efficiency, the dimensions and Breakdown), each a route that keeps the period, with Spend folded into Cost and efficiency. Code blocks, diffs and Markdown draw highlighted from the first frame once a language's grammar is loaded; the first block of a language still loads. ([#1520](https://github.com/logicplanes/kaeso/pull/1520))
- The sidebar's collapse button moves from the foot to the head: beside the organization or project switcher in the console, and beside Back to app in settings. The foot holds only the account, and the settings sidebar has no foot any more. ([#1522](https://github.com/logicplanes/kaeso/pull/1522))
- The release banner on the organization's home lays its artwork behind the words and can be closed with a button. The console remembers the closed release's version in `localStorage` (`kaeso:release-dismissed`), and a newer release brings the banner back. In the UI library, `Announcement` gains `scheme` and `onDismiss`, and `ReleaseArt` gains a `strip` shape. ([#1524](https://github.com/logicplanes/kaeso/pull/1524))
- The console sidebar shows a project's full name: the switcher no longer draws up-down arrows. Search becomes a lone icon button at the foot beside the account, with its name and shortcut in the tooltip, as the new `Sidebar.Action`. ([#1549](https://github.com/logicplanes/kaeso/pull/1549))
- Every icon in the console, the docs and the UI library is now drawn with Octicons instead of Lucide. The icon vocabulary keeps every name, the drawings are exported as `@logicplanes/kaeso-ui/octicons`, and `Icon` draws a 16px grid filled in `currentColor`. Apps that passed `lucide` icons to `Icon` take them from `@logicplanes/kaeso-ui/octicons` or the vocabulary. ([#1557](https://github.com/logicplanes/kaeso/pull/1557))
- Token counts for models whose provider can't count, such as DeepSeek, Mistral and Grok, now get Kaeso's own estimate in the app's format instead of a 400, marked with `kaeso-adapted: count_estimated`. Nothing is sent to the provider. A request with audio or video is still refused, models whose provider counts are asked as before, and ChatGPT plans still refuse counts. ([#1563](https://github.com/logicplanes/kaeso/pull/1563))
- A fresh or air-gapped install starts with newer KPMR model data: the data of 28 November 2026 had 3,081 models from the 50 providers Kaeso calls (up from 2,936), and that of 1 December 2026 has 3,123, with no provider or model removed. 96 models that had no price now have one, so a fresh install can bill them and a hard spend budget no longer refuses them, and limits of 0 in KPMR are read as unknown (434 fields). Running gateways already have the data from their hourly sync, and a project that follows a model line KPMR no longer lists keeps its current model. ([#1605](https://github.com/logicplanes/kaeso/pull/1605), [#1628](https://github.com/logicplanes/kaeso/pull/1628))
- Media models whose unit prices depend on a video mode, an image style, voice control, an input video, the pixel count or a clip's length, or that bill video tokens or a realtime session's length, are billed at their real prices. KPMR publishes these prices in a new list that older gateways never read, so they keep those models unpriced. The model sheet in the console names the new conditions and units. ([#1674](https://github.com/logicplanes/kaeso/pull/1674))
- The project sidebar groups its pages under Gateway (API keys, Models, Tools, Sources, Limits) and Administration (Members, Service accounts, Audit log, Settings), with Overview, Analytics, Request logs and Playground ungrouped. On the project overview only a whole-project monthly spend budget whose window starts on the 1st at 00:00 UTC sits beside the month's spend; other budgets stay under Limits. Each project's requests on the organization overview cover the 14 days its trend draws. ([#1619](https://github.com/logicplanes/kaeso/pull/1619))
- Empty, loading, error and no-access states share one design across the console: one primary action per empty list, errors that give the reason with Try again, and skeletons shaped like the page. The UI library's `Empty` gains an `sm` size, an `icon` and `tone="error"`, and `Skeleton` gains `shape="fields"` and `announce`. ([#1620](https://github.com/logicplanes/kaeso/pull/1620))
- All 51 emails share one redesigned layout: a centered 560px column directly on the mail app's light or dark background, opening with a glow cover or band image, with figures, facts and lists in outlined boxes. Security, organization and alert emails carry a kind chip. Wording and the plain-text parts are unchanged apart from three new chip labels. ([#1621](https://github.com/logicplanes/kaeso/pull/1621))
- The console and documentation call Cursor by its new name, Grok Build: the console offers Add to Grok Build, and the source kind `grok` is labelled Grok Build TUI. Identifiers Grok Build still uses, such as `.cursor/mcp.json` and the source kind `grok`, stay as they are. The source guide now says how `price_guessed` counts third-party models. ([#1632](https://github.com/logicplanes/kaeso/pull/1632))
- The gateway's command is now `kaeso-gateway`. The image keeps `/usr/local/bin/kaeso` as the old name: it still works, writes one note to standard error asking you to switch, and leaves standard output and the exit code unchanged. The old name stays at least through the 0.8 releases, and the upgrades page has a section on the change. ([#1637](https://github.com/logicplanes/kaeso/pull/1637))
- The overview's release banner follows light and dark mode in each release's own colour, and a pre-release shows as one slim row. Search sits under the organization, and every project keeps one colour in the sidebar and every chart, from ten swatches given out in creation order. ([#1638](https://github.com/logicplanes/kaeso/pull/1638))
- Empty lists and tables in the console show faint rows of their own shape, other empty states sit centred, and every search or filter that matches nothing offers Clear filters or Clear search. In the UI library, `List` and `DataTable` given an `empty` draw still, faint rows around it (`List` gains a `ghost` shape), and `RankList` draws its rows faintly. Texts are added in German and Chinese. ([#1691](https://github.com/logicplanes/kaeso/pull/1691))
- The documentation describes 0.7.5 throughout: an Upgrading to 0.7.5 section in English, German and Chinese, Grok Build desktop app setup, current README images, and Chinese pages that no longer show literal `**` around bold labels. The Anthropic Messages page's Models section moves to a new page, Anthropic model listings, and the content check now fails the build on bold that would show its asterisks. ([#1692](https://github.com/logicplanes/kaeso/pull/1692))
- The email about a new or installed version opens with that release's own glow, the artwork the release feed gave it, instead of one fixed cover. A release with no stored glow keeps the fixed cover. ([#1705](https://github.com/logicplanes/kaeso/pull/1705))
- The repository gets a stability suite that runs the gateway's long-running and cross-gateway features under ClickHouse, PostgreSQL, Valkey, provider and gateway failures, with a nightly Stability workflow for the slow scenarios. It is test tooling, and it found several of the fixes in this release. ([#1715](https://github.com/logicplanes/kaeso/pull/1715))
- German and Chinese consoles load each page's texts with the page instead of the whole catalog at sign-in. The first load of the sign-in page shrinks by about 28% in both languages and that of the overviews by about 21%; an English console runs as before, and a route whose texts can't be fetched stays in English. ([#1716](https://github.com/logicplanes/kaeso/pull/1716))
- A `best` route step reads its measurements once per half second per gateway and writes samples in batches, instead of one Valkey script call per request. Old and new gateways keep adding to the same records during a rolling update, and a choice trails another gateway's newest requests by at most a second. When Valkey gives no answer once the snapshot is older than its refresh, the step keeps the route's order as before. ([#1717](https://github.com/logicplanes/kaeso/pull/1717))
- The Live request log stays light on slow computers: the page redraws only the table for running requests, new rows fade on the compositor, and rows off screen don't count. With 50 streams running at 4x CPU throttling the main thread was busy 28% of the time instead of 73%. With reduced motion, running rows show a dash for duration and output until they end. ([#1719](https://github.com/logicplanes/kaeso/pull/1719))
- MCP tools are named after their method and route in at most 48 characters (for example `get_project_prompt_version`), so clients such as Gemini CLI no longer shorten them. Names from earlier releases still work in `tools/call`, but lists show only the new names, and client settings that allow tools by name, such as Claude Code's `permissions.allow`, need the new names. Tool schemas give every field one `type`, with nullable fields as `anyOf`. ([#1721](https://github.com/logicplanes/kaeso/pull/1721))
- Allowed networks now also apply to agents (Kaeso's MCP server) and MCP portal sign-ins: agents meet the organization's list, and the project's for a call in a project, and portal sign-ins meet the project's and the organization's lists. Outside, the call gets 403 `permission_denied`. Console sessions, the OAuth sign-in steps, source keys and SCIM tokens are not checked. A client that reaches Kaeso from its maker's servers, such as Claude on the web, stops working where a list doesn't hold those addresses. ([#1722](https://github.com/logicplanes/kaeso/pull/1722))
- MCP agents start with a lean list of core tools plus the meta tools `search_tools`, `describe_tools`, `call_tool` and `enable_toolsets`, and reach the rest through 14 named toolsets. In one measurement a Codex call's input fell from 199,619 to 33,817 tokens and a Gemini CLI call's from 296,031 to 38,402. `?toolsets=` on the server's address lists more from the start, `?toolsets=all` everything as before, and a tool that isn't listed can still be called by name. ([#1724](https://github.com/logicplanes/kaeso/pull/1724))
- In protocol 2026-07-28, every result of the MCP server and the project portals names the server in `_meta`, and a destructive tool first asks the user through the client when the client declares elicitation. Destructive tools now include actions that archive, rotate, revoke, disable or replace something. For older protocol versions `destructiveHint` and the client's own approval stay. Tools whose route answers with one JSON object declare an `outputSchema`, and a result over the 48,000-byte limit now comes as an error for such a tool. ([#1725](https://github.com/logicplanes/kaeso/pull/1725))
- Requests a gateway sends to Kaeso's own services, the release server and KPMR, carry `User-Agent: kaeso-gateway` without the version. Requests to providers, webhooks, the OTLP collector, exchange rates and the local updater keep the version in their User-Agent. ([#1741](https://github.com/logicplanes/kaeso/pull/1741))
- Rust dependencies are updated: `bytes`, `sqlx`, `redis`, `clap`, `rand`, `zeroize`, `uuid`, `prost` and `regex` to their next patch or minor releases, `tower-http` from 0.6 to 0.7, and a later group of `hyper` 1.13.0, `hickory-resolver`, `clap`, `toml`, `sigstore` and `anyhow` updates. ([#1582](https://github.com/logicplanes/kaeso/pull/1582), [#1584](https://github.com/logicplanes/kaeso/pull/1584), [#1737](https://github.com/logicplanes/kaeso/pull/1737))
- JavaScript dependencies are updated: `@testing-library/jest-dom` to 8.0.0, a group of 18 minor and patch updates including `@anthropic-ai/sdk`, `openai`, `astro`, `eslint` and `vitest`, and a later group of 15 including `vite` 8.4.0, `vitest` 5.1.2 and `marked` 18.3.0. ([#1588](https://github.com/logicplanes/kaeso/pull/1588), [#1602](https://github.com/logicplanes/kaeso/pull/1602), [#1738](https://github.com/logicplanes/kaeso/pull/1738))

#### Gateway

- The `jiff` dependency moves to its 1.0 release. ([#1583](https://github.com/logicplanes/kaeso/pull/1583))
- The Kaeso skill that the Claude Code and Grok Build (formerly Cursor) plugins ship now covers running requests, feedback scores, prompts, datasets and evals, so an agent with Kaeso's MCP tools uses them without guessing. It says to confirm with the user before moving `production`, and to start an eval only after the user agreed to its estimate. ([#1699](https://github.com/logicplanes/kaeso/pull/1699))
- Alias routes count a request's input tokens only for a `best` step that compares by cost, so large requests through an alias no longer pay 1-2 ms per MB. Every other route uses the size-based figure it already had. ([#1704](https://github.com/logicplanes/kaeso/pull/1704))

#### Console

- The console's German copy is polished. ([#1706](https://github.com/logicplanes/kaeso/pull/1706))

#### Documentation

- The performance page shows the newest benchmark run, with Kaeso 0.7.0 to 0.7.4 each run as its own gateway next to LiteLLM Rust, LiteLLM Python, Bifrost and Portkey, and a per-version table of capacity, added latency, CPU and peak memory. It states that 0.7.4 dropped a wait at the end of each reply, which cost 13% fewer requests a second and 14% more CPU per request than 0.7.3, and that the next release restores it. ([#1523](https://github.com/logicplanes/kaeso/pull/1523))
- KPP and concepts docs get pages of their own: Responses providers for the providers that speak OpenAI Responses, hosted web search across formats (moved word for word out of the crossing-formats page), and Provider notes (moved word for word out of Supported providers). ([#1555](https://github.com/logicplanes/kaeso/pull/1555), [#1600](https://github.com/logicplanes/kaeso/pull/1600), [#1700](https://github.com/logicplanes/kaeso/pull/1700))
- The coding tools page sets up Gemini CLI, Qwen Code, OpenCode chat models, Crush, Goose, Aider, Continue and Open WebUI, and the Grok Build TUI, GitHub Copilot CLI, Cline and Kilo Code. It notes that Claude Code's own `/cost` uses its Claude price table, that Goose needs `--provider` and `--model` on a resumed session to switch models, and that Aider's chat should be cleared with `/clear` before switching it to Claude. Calling models gains a Use frameworks section for LangChain, LlamaIndex and LiteLLM. ([#1566](https://github.com/logicplanes/kaeso/pull/1566), [#1648](https://github.com/logicplanes/kaeso/pull/1648))
- The model API documentation says that a Realtime session's cost shows in its request log entry, since its events carry no cost. ([#1668](https://github.com/logicplanes/kaeso/pull/1668))

#### Self-hosting

- The Compose package moves to newer ClickHouse and Mailpit patch or minor releases, to Valkey 9.2.0 and then 9.2.1, and to PostgreSQL 18.7 and `socket-proxy` 1.14.0; the other deploy templates that pin them follow. ([#1578](https://github.com/logicplanes/kaeso/pull/1578), [#1734](https://github.com/logicplanes/kaeso/pull/1734))
- The Go image in the console's Dockerfile moves to a newer patch release, and the distroless base image of the gateway and updater Dockerfiles moves to a newer digest. ([#1580](https://github.com/logicplanes/kaeso/pull/1580), [#1581](https://github.com/logicplanes/kaeso/pull/1581))
- The OpenTofu lock files for the Google Cloud managed and quick-server deployments move the Google provider to its next minor release. ([#1585](https://github.com/logicplanes/kaeso/pull/1585))

### Deprecated

- The former MCP tool names, which `tools/call` still accepts, are deprecated and go in the next minor release. `get_project_logs_running` is now a core tool, so agents list the requests running now from the start, and `search_tools` matches whole words and ignores a short list of question words. The meta tools take an optional `agent_model`. ([#1740](https://github.com/logicplanes/kaeso/pull/1740))

### Fixed

- Chat apps that send OpenAI's default values on every request, such as `presence_penalty: 0`, `frequency_penalty: 0`, `logprobs: false` or `store: false`, now work with Claude, Grok and other models. Kaeso leaves out a value equal to the field's documented default where the target format or the provider's profile would refuse the field, and names it in `kaeso-left-out`; any other value is refused as before, so `presence_penalty: 0.5` to Claude is still a 400. ([#1550](https://github.com/logicplanes/kaeso/pull/1550))
- Errors a retry can't fix now carry `x-should-retry: false` in every format, so Claude Code, Codex and the SDKs stop at once. A budget used up until it resets sends `Retry-After` with the seconds until the period resets, and OpenAI formats answer it as 429 `insufficient_quota`; Anthropic apps keep 429 `rate_limit_error`. Rate limits, overloads, timeouts and provider errors get no header unless the error itself says a retry is futile. ([#1551](https://github.com/logicplanes/kaeso/pull/1551))
- Multi-agent apps such as AutoGen and CrewAI now work with Claude, Grok and other models. Kaeso leaves out a Chat message's participant `name` where the target format or the provider's profile can't take it, and names it in `kaeso-left-out` by the app's message, such as `messages[1].name`. Chat providers that take names get them as before, and other unknown message fields are still refused. ([#1552](https://github.com/logicplanes/kaeso/pull/1552))
- Forcing a tool on DeepSeek's reasoning models now works in every format. Kaeso sends the request with thinking off, which DeepSeek needs, and names the app's reasoning field in `kaeso-adapted`. A Chat request that carries DeepSeek's own `thinking` field goes as written. ([#1553](https://github.com/logicplanes/kaeso/pull/1553))
- Anthropic apps that write `type: custom` on their tools, such as LiteLLM, now work with DeepSeek, whose Anthropic endpoint answered with a raw 422. Kaeso sends the tools without `type`. Server tools keep their `type`, and Moonshot's profile is unchanged. ([#1554](https://github.com/logicplanes/kaeso/pull/1554))
- Gemini CLI now works with every model. Kaeso leaves out `topK` for targets without top-k sampling (Chat Completions, Responses, Bedrock Converse, and Anthropic-format providers that ignore `top_k`) and names it in `kaeso-left-out`. Anthropic and Gemini still get it. ([#1558](https://github.com/logicplanes/kaeso/pull/1558))
- A chat, Responses, Messages or Gemini request without audio to a transcription model, such as `grok-voice-transcribe-2.0`, is refused before anything is sent, with a message pointing to `/v1/audio/transcriptions`. It no longer marks the model Unavailable for the project. A request with audio goes to the provider when the app and Kaeso both use Chat Completions or Gemini; elsewhere it gets the same refusal. Transcriptions and translations are unchanged. ([#1559](https://github.com/logicplanes/kaeso/pull/1559))
- Tool loops of Responses apps that point to earlier reasoning by id, such as the Vercel AI SDK's, now work with reasoning models. Kaeso gives back the reasoning it returned, kept encrypted for `continuity.reasoning_ttl` and readable only with the API key that made the request. A reference whose reasoning is no longer kept is refused with a 400 and `param: input`. ([#1560](https://github.com/logicplanes/kaeso/pull/1560))
- The Anthropic SDKs' tool runner now works through Kaeso. A request with `thread` is refused with Anthropic's own `thread_unsupported_request` rejection, so the runner, with `unsupported_request_behavior` set to `continue_unthreaded`, sends the whole conversation instead. `thread: null` is left out for every provider and named in `kaeso-left-out`. ([#1561](https://github.com/logicplanes/kaeso/pull/1561))
- JSON-schema output now works with Claude for schemas from other formats. Kaeso closes every object with `additionalProperties: false`, turns `oneOf` into `anyOf`, moves keywords Claude refuses, such as `minimum`, `maxItems` or `multipleOf`, into the schema's description, and serves `strict: false` and a schema `description`. Each change is named in `kaeso-adapted`, and Anthropic apps' own schemas are sent as written. ([#1564](https://github.com/logicplanes/kaeso/pull/1564))
- Gemini apps that describe tools and output with Gemini's own `Schema` (`OBJECT`, `STRING`, `nullable`), as the Google GenAI SDKs do, now work with every model. Kaeso writes it as JSON Schema for every target except Gemini, which still gets the schema as written. ([#1565](https://github.com/logicplanes/kaeso/pull/1565))
- The project overview's latest requests name the source that reported a request, such as `Claude Code (source)`, instead of calling it Playground, which now marks only the Playground's own requests. The request inspector says Reported by for an observed request without a known source. ([#1567](https://github.com/logicplanes/kaeso/pull/1567))
- Analytics name every model KPMR knows, including ones only a source reported. A source's model id that ends in a setting, such as `claude-opus-4-6-thinking`, counts as the model only when the model takes that setting. Usage with `group_by=model` gains a `name` on each row; rows logged earlier are not rewritten. ([#1568](https://github.com/logicplanes/kaeso/pull/1568))
- Tool turns of DeepSeek and other Chat providers that send empty content beside tool calls now reach Responses, Messages and Gemini apps without an empty message, text block or part, so the Vercel AI SDK's tool loop works with them. Chat apps still get the empty content back, and an empty reply without tool calls is unchanged. ([#1569](https://github.com/logicplanes/kaeso/pull/1569))
- A Chat request with `n` above 1, or a Gemini request with `candidateCount` above 1, is refused with a message that says Kaeso returns one choice or candidate per request, instead of blaming the app's own format. The error kind and `param` stay the same. A provider reply with several choices or candidates becomes a provider error that a retry can't help. ([#1570](https://github.com/logicplanes/kaeso/pull/1570))
- Tools from Chat, Anthropic and Gemini apps that don't set `strict` now go to Grok and other models served through OpenAI Responses with `strict: false`, so optional arguments stay optional. A tool that sets `strict` and a Responses app's own tools go as written. ([#1571](https://github.com/logicplanes/kaeso/pull/1571))
- Streamed Chat Completions and Responses replies now work with older openai-go readers such as mods. A keepalive is the comment line `: keepalive` alone, without a blank line, and an event the app's format leaves out, such as Claude's `ping`, no longer earns one right away. A large hidden event still does. ([#1572](https://github.com/logicplanes/kaeso/pull/1572))
- google-genai's automatic function calling now works with every model. Kaeso leaves a Gemini function's return schema (`response` and `responseJsonSchema`) out for other formats and names it in `kaeso-left-out`. A declaration key such as `behavior` is still refused. ([#1573](https://github.com/logicplanes/kaeso/pull/1573))
- Chat Completions streams with `include_usage` now carry the usage once, in a last chunk of their own with `choices: []`, for every provider, as OpenAI sends them. Chunks with a choice go with `usage: null`, so clients that add up usage, such as LangChain, count it once. Running usage an app asked for with `continuous_usage_stats` still goes as sent. ([#1574](https://github.com/logicplanes/kaeso/pull/1574), [#1599](https://github.com/logicplanes/kaeso/pull/1599))
- A Platform API body with a field of the wrong type now names the field and what it takes, instead of answering that the body is not valid JSON, which is kept for JSON that doesn't parse. A custom provider's embeddings model needs no output limit, and its outputs may be `embedding`. ([#1575](https://github.com/logicplanes/kaeso/pull/1575))
- Replies Kaeso ends itself for Grok keep to their own request: the response cache key covers where Kaeso ends the reply, usage counts all output read from the provider, and a delta goes out only as far as a small limit reaches. DeepSeek keeps thinking with a server tool such as `deepseek_web_search`. Claude output schemas with `allOf` are joined, and an open object without keys, such as a dictionary, is refused with its path instead of closed to `{}`. ([#1596](https://github.com/logicplanes/kaeso/pull/1596))
- The Vercel AI SDK's tool loops now work with models that write text before a tool call: Kaeso keeps that text like the reasoning before it and gives it back where an `item_reference` to a message points. This applies only to Responses apps that leave `store` on, in projects that allow responses stored at the provider, which is off by default; otherwise such requests get a 400 with `param: input`. References to other assistant messages stay refused. ([#1597](https://github.com/logicplanes/kaeso/pull/1597))
- A Cloudflare AI Gateway stream of a Workers AI model (ids starting with `@cf/`) that ends before its last chunk now logs and bills every token Cloudflare counted, not only the last chunk's, because Kaeso adds up the per-chunk counts. An app that asks for `include_usage` gets the summed usage once, in the final `choices: []` chunk. Other models through the gateway and other providers are read as before. ([#1606](https://github.com/logicplanes/kaeso/pull/1606))
- Chat completions to a transcription model priced by the second, minute or hour of input audio, such as QwenCloud's `qwen3-asr-flash`, are now priced by the audio they send, so the request log shows a cost and spend budgets no longer refuse the request. Audio sent as a link, a file id or a part Kaeso can't read leaves the length unknown. An uncompressed WAV is now billed by its stated `data` size when whole metadata chunks such as `LIST` fill the rest of the file, for `/v1/audio/transcriptions` and the voice changer too. ([#1607](https://github.com/logicplanes/kaeso/pull/1607))
- Agents and service accounts no longer show GitHub Copilot's and Dependabot's marks: `icons.agent` and `icons.serviceAccount` now draw neutral Octicons drawings, and `icons.arrowRight` draws an arrow. `Copilot` and `Dependabot` are no longer exported from `@logicplanes/kaeso-ui/octicons`. The client marks in Connect a client are unchanged. ([#1610](https://github.com/logicplanes/kaeso/pull/1610))
- The sidebar collapses and expands by changing the layout once, and a second toggle mid-slide reverses smoothly. Popups grow from 0.95 at their trigger; popups opened from the keyboard or closed with Escape appear and go at once, as do dialogs, sheets and backdrops while the last input was a key. The command palette has no animation, the phone navigation closes with a swipe, and the motion tokens get new `move` and `drawer` curves and adjusted durations, all under 300 ms; no token is removed or renamed. ([#1612](https://github.com/logicplanes/kaeso/pull/1612))
- Cursor and other Chat apps that send each earlier assistant tool call back with its stream `index` work with Claude, Gemini, Amazon Bedrock and OpenAI Responses models, instead of being refused. A non-negative integer `index` is kept, so Chat providers still get it back as sent. An `index` that is not a non-negative integer (a string, a negative number, a fraction) is still refused. ([#1614](https://github.com/logicplanes/kaeso/pull/1614))
- Controls keep their open, pressed, checked or invalid look under the pointer, because hover no longer outranks a control's state. A tooltip no longer turns its trigger button to a pressed or hover look when it appears. ([#1618](https://github.com/logicplanes/kaeso/pull/1618))
- The Claude plugin's skill no longer walks you through connecting Kaeso, which Claude's plugin directory refuses. The plugin declares no server and asks for no settings. The connection steps stay in the console's Add to Claude dialog and on the MCP server documentation page. ([#1622](https://github.com/logicplanes/kaeso/pull/1622))
- Grok Build (formerly Cursor) works with every model: tool turns it replays with `content: []` and images it attaches are no longer refused, and Gemini and Amazon Bedrock models no longer get empty text they refuse. An empty array on an assistant message with nothing else is still refused, as `null` is. ([#1630](https://github.com/logicplanes/kaeso/pull/1630))
- The installer and the documented setup commands keep secrets out of Docker's container logs: `master-key generate` runs with logging off and writes into a file only the installing user can read, and setup and sign-in links come from the running gateway. The AWS, Azure and GCP quick-server templates make the installer name the setup link command instead of printing the link into the boot log; until a stable release carries that option, the boot log behaves as before. ([#1647](https://github.com/logicplanes/kaeso/pull/1647))
- When Claude refuses a request, Codex and other OpenAI Responses apps get an incomplete response with the reason `content_filter` instead of an empty completed one. Chat Completions and Gemini already reported such a refusal this way. ([#1650](https://github.com/logicplanes/kaeso/pull/1650))
- Codex's freeform tools such as `apply_patch` work with Claude, Grok, DeepSeek, Mistral and other models: they arrive as function tools with one string argument `input`, and their calls come back to a Responses app as custom tool calls. OpenAI keeps freeform tools as they are. A `custom` tool with keys other than `type`, `name`, `description` and `format` is refused. ([#1651](https://github.com/logicplanes/kaeso/pull/1651))
- Console pages hold still while they load on a slow connection: warnings, tab counts, filters, header buttons, analytics table columns and settings sections are in place from the first frame instead of pushing the page or the controls under them. ([#1652](https://github.com/logicplanes/kaeso/pull/1652), [#1661](https://github.com/logicplanes/kaeso/pull/1661))
- Grok Build TUI sources count each request's reasoning once, so observed costs are right and the TUI's copies of gateway requests are matched instead of counted twice. Reasoning is added only when the reported output count is smaller than it; a Chat Completions reply whose visible output is longer than its reasoning is still counted without the reasoning. ([#1653](https://github.com/logicplanes/kaeso/pull/1653))
- A conversation that switches to Claude from Grok, DeepSeek or another model, by a model switch or an alias fallback, no longer fails with `Invalid signature in thinking block`. Another model's reasoning goes only to its own provider, and thinking Claude would refuse is left out for a Claude model. A raw signature from elsewhere still goes as received, and a refused request is not retried. ([#1654](https://github.com/logicplanes/kaeso/pull/1654))
- The gateway builds with `pin-project-lite` 0.2.19, since crates.io yanked the 0.2.17 the lockfile resolved, which made the dependency check fail. ([#1656](https://github.com/logicplanes/kaeso/pull/1656))
- Chat Completions and Responses apps get Claude's tool call arguments as Claude writes them, instead of each argument in one piece once it is complete. Function tools of a streamed request from another format now carry `eager_input_streaming: true` on Anthropic, Amazon Bedrock and Gemini Enterprise Agent Platform. An Anthropic Messages app's own tools, requests that don't stream and token counts are unchanged. ([#1663](https://github.com/logicplanes/kaeso/pull/1663))
- Chat Completions apps that send a `reasoning_effort` other than `none`, such as the Grok Build TUI, see Claude's thinking as `reasoning_content` while it thinks, instead of minutes of nothing. Requests with OpenRouter's `reasoning` object still get `reasoning`, and requests without reasoning settings are unchanged. ([#1664](https://github.com/logicplanes/kaeso/pull/1664))
- Grok Build (formerly Cursor) requests for Claude models that carry Anthropic's `tool_choice`, `output_config` effort or `cache_control` in Chat Completions work instead of being refused. Other `output_config` keys and an effort that differs from `reasoning_effort` are still refused with a 400 naming the field. `cache_control` values other than `ephemeral` are still refused for other formats, and for Claude a `1h` breakpoint after a `5m` one is refused. ([#1665](https://github.com/logicplanes/kaeso/pull/1665))
- Creating, rotating and limiting the networks of platform keys are disabled, with the reason, for members who lack every right of the Admin role, instead of failing after the dialog is filled in. `auth/session` now answers `can_mint_platform_keys` on every membership, and tooltips show above sheets and dialogs instead of behind them. ([#1666](https://github.com/logicplanes/kaeso/pull/1666))
- A request cancelled before its provider reports usage is charged the prompt it repeats at the cache-read price, up to the input of the caller's last answered request for that model within five minutes. A model without a cache-read price still prices it at its input price, and usage the provider did report is never changed. ([#1667](https://github.com/logicplanes/kaeso/pull/1667))
- The console stack's mock identity provider answers a bad SAML request with its own message and an unexpected error with a bare 500, never an internal error's message. It only runs in development and tests, so no release was exposed. ([#1669](https://github.com/logicplanes/kaeso/pull/1669))
- Batches in OpenAI's format (`/v1/files` and `/v1/batches`) record each line exactly once, even when settling stops halfway or gateways of two releases run side by side. Outputs larger than `body_limits.provider_response` can now be settled and downloaded. A project with a reply-phase guardrail can no longer upload a batch file or create a batch, and a batch takes a file only while every request guardrail the project uses has checked it; otherwise creating it fails with `param: input_file_id`, which includes files uploaded by earlier releases. ([#1672](https://github.com/logicplanes/kaeso/pull/1672))
- Usage a gateway cannot write to PostgreSQL while it stops is retried for up to 10 seconds, then kept in the usage spool in `usage.spool_dir` (`KAESO_USAGE_SPOOL_DIR`, default `/var/lib/kaeso/spool`, or `off`) and counted once when the next gateway starts. The Compose, Coolify, Dokploy and CapRover templates get a spool volume, Helm an `emptyDir` by default, and ECS Fargate, Cloud Run, Fly, Render, Railway and DigitalOcean App Platform have the spool off. New counters are `kaeso_usage_rows_spooled_total` and `kaeso_usage_rows_replayed_total`. ([#1673](https://github.com/logicplanes/kaeso/pull/1673))
- Chat requests that send audio as a data URL in `input_audio`, as QwenCloud's ASR models take it, are read as audio, so they are priced by their length and held to spend budgets. A link in `data` and a data URL of something other than audio stay unknown parts. ([#1677](https://github.com/logicplanes/kaeso/pull/1677))
- A Chat Completions stream that breaks before it finishes is logged with the token counts its provider sent so far, as the app's usage chunk shows them, instead of an estimate. Gemini apps get such a usage without a cost. ([#1678](https://github.com/logicplanes/kaeso/pull/1678))
- Buttons at the foot of a dialog stay where they are while the dialog grows or shrinks, so a click on one during the resize is no longer lost. ([#1684](https://github.com/logicplanes/kaeso/pull/1684))
- Codex keeps working on Grok and other Responses providers without freeform tools after an `apply_patch` call, instead of every later request getting a 422. Their history items `custom_tool_call` and `custom_tool_call_output` are sent as `function_call` and `function_call_output`; OpenAI still gets the items as sent. ([#1686](https://github.com/logicplanes/kaeso/pull/1686))
- Gateways of an earlier release keep serving projects with limits during a rolling update after the new release migrated the database, instead of refusing their requests. A migration adds back the `catalogue_model_id` column for earlier gateways only: a limit with no scope or one catalogue model counts as before, and any other scope leaves the limit unchecked on an earlier gateway. ([#1693](https://github.com/logicplanes/kaeso/pull/1693))
- DeepSeek takes tool turns another model wrote, so an alias that falls back in the middle of a tool loop and returns to DeepSeek keeps working. An assistant tool-call turn without reasoning DeepSeek takes back now gets an empty `reasoning_content` in Chat Completions, or an empty `thinking` block first in its Messages API, where DeepSeek used to refuse the thinking request with a 400. Reasoning a turn has, DeepSeek's own included, goes as before. ([#1695](https://github.com/logicplanes/kaeso/pull/1695))
- Grok and other Responses providers whose reasoning Kaeso seals no longer get a raw `encrypted_content` an app sends in its own history, such as a Claude thinking signature the Grok Build TUI moves into reasoning after a switch from Claude to Grok, which xAI refused with a 400. Kaeso leaves out such a reasoning item. OpenAI, models of an unknown family and sealed reasoning going back to the provider that wrote it are unchanged. ([#1696](https://github.com/logicplanes/kaeso/pull/1696))
- After an update, a gateway reads the release list whole once instead of asking with its stored ETag, so every release keeps the artwork the release feed gave it that an earlier version couldn't read. Later checks are conditional again. ([#1698](https://github.com/logicplanes/kaeso/pull/1698))
- Page titles stay whole beside their tabs in the UI library's page header, which cut the Analytics title at 1280px and hid it at 1024px. Media models such as tts-1, whisper-1 and gpt-image-2 show their own API in the model list instead of the provider's text format, unless the model's entry names a format itself, and realtime models keep the Responses format. Chinese text in the console uses full-width punctuation around values. ([#1701](https://github.com/logicplanes/kaeso/pull/1701))
- MCP clients get the running requests at once: a tool whose route answers with an event stream now answers with the data of the stream's first event instead of holding the call open for two minutes. Tool results are compact JSON, cut at 48,000 bytes instead of 200 KB, and tool titles are the summary's first sentence, at most 95 characters. The portal answers an unknown resource with `-32602` in protocol 2026-07-28. ([#1702](https://github.com/logicplanes/kaeso/pull/1702))
- Request log and analytics reads wait at most `clickhouse.read_timeout` (`KAESO_CLICKHOUSE_READ_TIMEOUT`, default `120s`, 1s to 1h) when ClickHouse stops answering without closing its connections, then fail as unavailable, which the console shows as Request logs are unavailable right now. Before, such reads had no timeout. A score written through the feedback API is bounded the same way. ([#1713](https://github.com/logicplanes/kaeso/pull/1713))
- Claude no longer refuses with a 400 an Anthropic-format app that sends its conversation again without the tools it called, as the Grok Build TUI's summary request does. For a model with `thinking_binding`, when a `tool_use` block names a tool that neither `tools` nor a `tool_addition` block declares, adaptive or enabled thinking gets `block_binding.prefix_mismatch_behavior: drop_block` with its beta; no thinking becomes adaptive with the binding, sent without `temperature`, `top_p` and `top_k`; and `disabled` or `between_tools` thinking, or none beside a forced tool, has its signed and redacted thinking blocks left out, named in `kaeso-left-out`. An app's own `block_binding` is kept, and every other request goes as written. ([#1718](https://github.com/logicplanes/kaeso/pull/1718))
- A cancelled eval stops its calls within seconds on every gateway instead of showing Running for minutes: each call runs on its own task, a cancel ends the eval at once, and the results it didn't finish are `skipped`. Leases are 60 seconds and renewed while a call runs. Candidates gain `running` and `skipped` counts; the console shows Cancelling, the running calls and the skipped items, reads an estimate of $0 with every price known as Free, and asks once more before an eval of 1,000 calls or more. ([#1727](https://github.com/logicplanes/kaeso/pull/1727))
- A killed gateway no longer loses the usage of its last 10 seconds: every gateway journals the usage it counts to the usage spool, and the next gateway that starts writes it once, using the existing write ids. When the spool is `off`, as in the AWS, Google Cloud, Fly, Render, Railway and DigitalOcean templates, a killed gateway still loses up to its last 10 seconds. New metric `kaeso_usage_journal_failures_total`. ([#1728](https://github.com/logicplanes/kaeso/pull/1728))
- Videos and ElevenLabs image generations that haven't ended a day after they started end as failed and let go of their budget hold, instead of keeping their last status for good. Kaeso asks the provider one last time: an ended job is billed as usual, a still running one fails with no cost, and one that can't be asked fails with its cost unknown. The end is logged as `videos/expired` or `flows/image/expired` with status 504, and jobs earlier releases gave up on end on the first run after the upgrade. ([#1729](https://github.com/logicplanes/kaeso/pull/1729))
- After a PostgreSQL failover that leaves old connections hanging, console requests no longer fail on pooled connections to the old server: the gateway pings each pooled connection for at most 2 seconds before use and replaces the ones the failover left, with a 30-minute maximum lifetime. The session lookup and the access-context read run once more on another connection when the first loses its connection. A write whose answer was lost is not sent again and fails as before. ([#1730](https://github.com/logicplanes/kaeso/pull/1730))
- The gateway refuses new PostgreSQL connections to a server in read-only mode. When a write fails with SQLSTATE 25006 on an old primary that came back as a standby, it answers 503 instead of a 500 and replaces the pooled connections opened before it once one confirms its server no longer takes writes. TCP keepalive and a user timeout that end a statement whose server vanished are `postgres.tcp_keepalive` and `postgres.tcp_user_timeout`, off by default (`0`), so the gateway connects to PostgreSQL directly as before; either setting, such as `10s` and `30s` where PostgreSQL fails over to another host, makes it dial PostgreSQL itself on Linux, which costs about 75-160 µs per sequential round trip in a micro-benchmark. ([#1742](https://github.com/logicplanes/kaeso/pull/1742), [#1743](https://github.com/logicplanes/kaeso/pull/1743))

#### Gateway

- A reply waits for its sources note again, which reverts the 0.7.4 change that removed this wait. In the benchmark at capacity (64 closed-loop clients, gateway on 2 pinned cores), CPU per request is 210 µs, against 229-236 µs in 0.7.4 and 211-214 µs in 0.7.3; at one client the median is about 50 µs higher than 0.7.4's, which is 0.7.3's latency again. ([#1521](https://github.com/logicplanes/kaeso/pull/1521))
- The MCP `show_usage_stats` tool names the sources that reported requests in its breakdown by key, as the console does (`Claude Code (source)`, or `A source` for one the user can't see), instead of a raw `source:` id, in the view and in the text summary. ([#1590](https://github.com/logicplanes/kaeso/pull/1590))
- Project routes meant for console sessions only, such as the Playground's, now refuse API keys and agents in the access check, as organization routes already do. A project key with platform access, an org platform key or an agent gets 403 `permission_denied` with the message that only a console session can do this; console sessions are unaffected. ([#1649](https://github.com/logicplanes/kaeso/pull/1649))
- A gateway that stops right after a request still writes that request's log. The last flush now waits, within its existing 10 seconds, for a write already under way, and a write still stuck at the end is counted as left in the shutdown error instead of being reported as written. ([#1658](https://github.com/logicplanes/kaeso/pull/1658))
- `POST /v1/feedback`, and reading, setting or removing a score in the console, no longer answer 404 for a request that has finished while the gateway is still writing its log entry. ([#1671](https://github.com/logicplanes/kaeso/pull/1671))
- The release email's What changed list no longer shows the release notes' bold titles or stray commas between pull request links. A bold lead that ends in a full stop is left out, and so is the separator before a pull request link that is left out. An email is written by the gateway that sends it, so this applies to emails from gateways with this change. ([#1697](https://github.com/logicplanes/kaeso/pull/1697))
- A request is logged and counted once when ClickHouse stored a log write whose answer was lost. Rows put back after a failed or timed-out write are marked, and before the next insert the writer leaves out the ones ClickHouse already holds; an insert still running inside ClickHouse when the retry looks (the deadline case) can still land after the lookup. Usage and budgets in PostgreSQL were not affected. ([#1710](https://github.com/logicplanes/kaeso/pull/1710))
- Logs deleted while their rows still waited to be written stay deleted instead of coming back. Before each write the writer reads the deletions asked for since the oldest row of its batch started and leaves out the rows a deletion covers; if PostgreSQL can't answer, the rows are written as before. ([#1711](https://github.com/logicplanes/kaeso/pull/1711))
- A usage write whose PostgreSQL answer never comes gives up after 15 seconds and counts as PostgreSQL being unavailable, instead of holding every later usage write on that gateway for about 15 minutes. Its rows wait under their write id and the next flush tries again, so a commit that had reached PostgreSQL adds nothing twice. ([#1712](https://github.com/logicplanes/kaeso/pull/1712))
- A result of an eval that the provider refused for its rate limit 20 times fails with the provider's message, so its run ends, instead of retrying without limit and keeping the run `running`. Kaeso's own rate limits are left as they were: a result keeps waiting for them. ([#1714](https://github.com/logicplanes/kaeso/pull/1714))

#### Console

- The console translates the refusal of a token count for a transcription model into German and Chinese instead of showing it in English. ([#1604](https://github.com/logicplanes/kaeso/pull/1604))
- The organization overview no longer shows an empty 48px band between the header and Activity when neither the release banner nor the retiring-models banner is shown. ([#1611](https://github.com/logicplanes/kaeso/pull/1611))

#### Self-hosting

- The Coolify, Dokploy, CapRover and Helm templates, and the other self-hosting templates that pin them, now run the same ClickHouse and Valkey releases as the Compose package. ([#1603](https://github.com/logicplanes/kaeso/pull/1603))

### Security

- Kaeso's own Ed25519 signature checks use curve25519-dalek 5.1.0, which fixes RUSTSEC-2026-0620, a scalar multiplication bug in the AVX-512 backend affecting versions 1.1.0 to 5.0.0. Version 4.1.3 remains through `openidconnect` and `sigstore`, and no fixed 4.x release exists; the advisory is ignored for it because the 4.x line selects that backend only with a nightly compiler and Kaeso builds on the stable toolchain. ([#1613](https://github.com/logicplanes/kaeso/pull/1613))
- The lockfile moves `cross-spawn` to 7.1.2, which fixes a critical command injection on Windows when it spawns batch files, so the dependency audit passes again. It reaches the workspace through `@modelcontextprotocol/client` (mcp-views) and eslint. ([#1625](https://github.com/logicplanes/kaeso/pull/1625))
- The test and development tools use `ws` 8.23.1, which fixes a high-severity memory exhaustion advisory in versions before 8.23.0. It reaches the workspace only through development dependencies and no shipped package or image contains it, so installs were never exposed. ([#1629](https://github.com/logicplanes/kaeso/pull/1629))
- Every TLS connection Kaeso opens prefers hybrid post-quantum key exchange (`X25519MLKEM768`), with classical groups as fallback. The Compose front door also accepts clients that offer only P-384, and the AWS template's load balancer uses the `ELBSecurityPolicy-TLS13-1-2-PQ-2025-09` policy. `kaeso-gateway tls check` shows what an address settles on, and `kaeso_tls_key_exchanges_total` counts the groups used. ([#1675](https://github.com/logicplanes/kaeso/pull/1675))
- The KPMR catalogue and release manifests can carry ML-DSA-87 signatures beside Ed25519. An install that trusts an ML-DSA-87 key requires its signature, while an install that trusts only the Ed25519 key reads the catalogue as before. `KAESO_KPMR_PUBLIC_KEYS` accepts keys that name their algorithm, and the built-in release key list is empty for now, so the updater's checks are unchanged. ([#1683](https://github.com/logicplanes/kaeso/pull/1683))
- The docs site uses DOMPurify 3.4.18, which fixes a `SAFE_FOR_TEMPLATES` bypass in earlier versions (medium severity). Kaeso pulls DOMPurify in only through `mermaid`, which only the docs site uses. ([#1690](https://github.com/logicplanes/kaeso/pull/1690))

## [0.7.4] - 2026-11-25

Kaeso 0.7.4 closes a CPU exhaustion problem in the merge of a tool schema's root union: each definition is now expanded once, and a merge stops after 4096 schemas. It also removes a wait that every reply had in organizations without a source since the previous release. The performance page now shows the 0.7.3 benchmark run. No change is marked as breaking.

**Contributors:** @dvnold

**Full changes:** [v0.7.3...v0.7.4](https://github.com/logicplanes/kaeso/compare/v0.7.3...v0.7.4)

### Changed

#### Documentation

- The performance page shows the benchmark run of Kaeso 0.7.3 in English, German and Simplified Chinese. The section on changes since 0.7.0 is replaced by one on changes since 0.7.2, and the page says how the run was made and how to run it yourself. ([#1516](https://github.com/logicplanes/kaeso/pull/1516))

### Fixed

#### Gateway

- A reply no longer waits for a background task when its organization has no source. Since the previous release every reply waited for that task, which only read a cached `false` in such organizations; a request of an organization known to have no source, or a successful one without usage, now starts no task. Organizations with sources, or not known yet, behave as before. ([#1517](https://github.com/logicplanes/kaeso/pull/1517))

### Security

#### KPP

- Merging a tool schema's root union into one object expands each definition a `$ref` reaches once, where it was expanded again at every reference and took exponential time for a valid API key's schema before any provider call. A merge may now expand at most 4096 schemas, counting every reference it follows. Past that, the tool is refused as `Unsupported` in the app's format, before anything is sent. The cross-format page lists the new refusal. ([#1515](https://github.com/logicplanes/kaeso/pull/1515))

## [0.7.3] - 2026-11-25

Kaeso 0.7.3 sends an Anthropic app's request to a provider's own Messages API without translating it, when the provider lists it for the model and the model's catalogue entry names no egress dialect. It also ends a ChatGPT plan's reply at the app's output limit and holds an account at its plan's usage limit for longer between retries. When Kaeso can't check a project's hard budgets or load its limits, it refuses the request as Kaeso being busy, and a request sent through the gateway and also reported to a source counts once across an organization's projects. No change is marked as breaking.

**Full changes:** [v0.7.2...v0.7.3](https://github.com/logicplanes/kaeso/compare/v0.7.2...v0.7.3)

### Changed

- An Anthropic app's request goes as it came to a provider's own Messages API instead of being translated into Chat Completions and back, when the provider lists it for the model and the model's catalogue entry names no egress dialect. This covers DeepSeek, Moonshot (K3 models), QwenCloud (Qwen models), Baidu Qianfan, DeepInfra, OpenRouter, Hugging Face, Ollama Cloud, Tencent TokenHub, Fireworks AI, SambaNova and Vercel. KPMR's or the organization's Sends as setting always wins, so sending a model as Chat Completions keeps the translation; the Anthropic stream decoder also reads DeepSeek's timeout frame as DeepSeek's error with its message, where the stream failed with "ended before `message_stop`" before. ([#1506](https://github.com/logicplanes/kaeso/pull/1506))
- A request after a pause no longer waits for its project's settings to load one after another: every entry that ran out, such as limits, log settings or the response cache, now loads in parallel with the others. Entries stay warm for an hour after their last use instead of 15 minutes. `stream_processing` now adds up only the decoding, translating and encoding of each batch, no longer the time spent waiting. The warm path is unchanged. ([#1511](https://github.com/logicplanes/kaeso/pull/1511))

#### Documentation

- The performance page shows the benchmark run of Kaeso 0.7.2 and a new section on what changed since 0.7.0, in English, German and Simplified Chinese. Peak memory at full load with request logs on fell from 450 to 212 MB, which fits 0.7.2 bounding the rows that wait for ClickHouse by `logs.buffer_size`. The median at 16 clients and the databases' peak memory rose, and the page says the runs can't tell whether 0.7.2 or the machine caused that. ([#1508](https://github.com/logicplanes/kaeso/pull/1508))

### Fixed

- A ChatGPT plan's reply now stops at the app's output limit. The plan's Responses route refuses `max_output_tokens`, so Kaeso remembers the app's limit and ends the reply itself with the stop reason of the app's format: `max_tokens` for Anthropic, `length` for Chat Completions, `incomplete` with `max_output_tokens` for Responses. Usage is logged as an estimate. Tool call arguments from another format now stream to Anthropic apps as they arrive instead of as one `input_json_delta` when the block ends; only leading blank text waits, and the arguments the app accumulates are unchanged. ([#1505](https://github.com/logicplanes/kaeso/pull/1505))
- An account at its plan's usage limit, such as a ChatGPT plan, is held longer with each limit in a row instead of being tried again every 5 minutes. Without a stated wait the hold is 5, 15 and 45 minutes, then 2 hours at most. A stated `Retry-After` holds the account that long, at least 5 minutes and now up to a week (it was capped at an hour). Any answer from the account starts the backoff over at 5 minutes. ([#1507](https://github.com/logicplanes/kaeso/pull/1507))
- When Kaeso can't check a project's hard budgets because its limit counters are unreachable, or can't load the project's limits, it refuses the request before any provider is called as Kaeso being busy: 503 for OpenAI formats and Gemini, 529 for Anthropic apps, with `Retry-After: 5`. The request log shows `overloaded` instead of `provider_error` against a provider that was never called, and OpenAI Chat Completions and Responses apps get 503 instead of 500. An alias route still stops at this refusal. ([#1509](https://github.com/logicplanes/kaeso/pull/1509))
- A request that a client sends through the gateway and also reports to a source (Claude Code, Codex, Gemini CLI, Antigravity or LiteLLM, for example) now counts once across an organization's projects, where matching was per project. The gateway notes its requests before the reply ends, and failed gateway requests are noted too. Models named with an effort level log as one model, and the request log keeps each request's reasoning effort. A provider a client only derives from its own setup is priced like the source kind's usual provider first, and the model's maker when that provider doesn't sell the model. ([#1510](https://github.com/logicplanes/kaeso/pull/1510))
- QwenCloud's Messages API errors now reach apps with QwenCloud's message and kind. The Messages error decoder reads DashScope's error body by its code, as it does for Chat Completions, and takes the data of an error body sent as an SSE `event:error` frame with a non-2xx status. A refusal for a spent free quota is now a billing refusal with QwenCloud's message; before, apps got `permission_denied` and a message that the provider returned an HTTP 403 with a body that is not an Anthropic error. ([#1514](https://github.com/logicplanes/kaeso/pull/1514))

#### KPP

- The validation error for a tool call or result in the wrong message now names that message's role, such as "message 2 has the role `assistant`", instead of "message 2 is a assistant message". ([#1512](https://github.com/logicplanes/kaeso/pull/1512))

## [0.7.2] - 2026-11-25

Kaeso 0.7.2 is mostly about console speed, lower gateway memory and a long list of fixes. Console pages prefetch their data, large tables and the model picker do less work, and the Platform API gzip-compresses text answers to reads under set conditions. Open streams and the request log buffer hold less memory, and several security fixes tighten guardrails, limits, sign-in and the updater's release check. No change is marked as breaking.

**Contributors:** @dvnold

**Full changes:** [v0.7.1...v0.7.2](https://github.com/logicplanes/kaeso/compare/v0.7.1...v0.7.2)

### Changed

#### Gateway

- The Platform API gzip-compresses text answers (JSON, JSON lines and CSV downloads) to reads (`GET`, `HEAD`) from clients that send `accept-encoding: gzip`. A request with a cookie is compressed only when the browser marks it `same-origin`, as the console's own requests are; a request without a cookie, such as a platform key's, always is, and answers to changes never are. Server-sent events, media, files, ranges, bodies under 32 bytes and anything already encoded go out as they are, and the model API, MCP and the portal are unchanged. An install that serves the console from another origin than the gateway gets no compression for the console. ([#1470](https://github.com/logicplanes/kaeso/pull/1470))
- An open stream takes about a third less of the gateway's memory: the state of the work that ends a stream is now allocated only when the stream ends. In the pull request's measurements on a development machine, memory per open stream fell from about 151 KiB to about 105 KiB at 5,000 streams, and time to first byte and chunk gap stayed within the spread between runs. The same code runs in the same order. ([#1500](https://github.com/logicplanes/kaeso/pull/1500))

#### Console

- Console pages start loading their data when you point at, focus or touch a link to them, so most open without a skeleton. This covers project tools and settings, organization analytics, MCP servers, providers and projects, and the account, organization and instance settings pages, and the request log's loader now also covers tool calls. The prefetch checks your rights the way the page does and nothing is awaited, so navigation is never held up. `/settings/account` now opens Profile, as the other settings areas do. ([#1501](https://github.com/logicplanes/kaeso/pull/1501))
- Tables in request logs, tool calls and analytics mount, resize and scroll faster. Cell text no longer measures itself while drawing, and text that fits no longer mounts a tooltip. Cut text is still a tab stop and shows its full text on hover and keyboard focus, and text that fits gets no tooltip and no tab stop. ([#1471](https://github.com/logicplanes/kaeso/pull/1471))
- The project overview's Latest requests cell asks every five seconds for the 7 requests it shows instead of 100. In a measurement on a seeded install, one poll drops from 114.4 KB to 7.7 KB. Live in the request logs is unchanged. ([#1472](https://github.com/logicplanes/kaeso/pull/1472))

#### UI library

- `DataTable` now draws only the rows in view above 50 rows by default, down from 100, so request logs, tool calls and analytics breakdowns open faster. `virtualizeAbove` still overrides the default, and tables of up to 50 rows render as before. In tables of 51 to 100 rows, find-in-page and printing see only the rows drawn, and analytics breakdowns and tool calls keep their CSV export. ([#1468](https://github.com/logicplanes/kaeso/pull/1468))

### Fixed

- Two MCP servers of an organization can no longer expose a tool under the same name in the portal. A server handle that ends in a hyphen or holds two in a row now keeps its hyphens in the tool names, for example `a-__x` instead of `a___x`. Every other handle is unchanged, and only servers created through the API with such a handle see their tools renamed, since the console already refuses them. ([#1480](https://github.com/logicplanes/kaeso/pull/1480))
- A single sign-on group rule that gives a since-deleted custom role in a project no longer makes the sign-ins it matches fail. The rule gives nothing in that project and the sign-in goes on with everything else the rules give. Saving group rules still refuses a rule that names a deleted role. ([#1486](https://github.com/logicplanes/kaeso/pull/1486))
- An OpenAI Responses request or reply with a field name that is empty, contains a dot or starts with `header:`, `@` or `~` keeps that field and its other unknown fields, such as `store` and `prompt_cache_key`. Before, one such key removed itself and every other unknown field of its object. The key is still never sent as a header, and other dialects still refuse it as an extras field. ([#1493](https://github.com/logicplanes/kaeso/pull/1493))
- An OpenAI Chat Completions tool call whose `type` is neither `function` nor `custom` stays in `tool_calls`: a reply no longer loses it while `finish_reason` stays `tool_calls`, and a request no longer sends it inside the assistant message's `content`. The stream codec was not affected. ([#1497](https://github.com/logicplanes/kaeso/pull/1497))

#### Gateway

- An amount too large to convert between currencies, such as a spend budget near the largest decimal value in an organization that counts in euros, is refused with the limit's normal message instead of aborting the request. ([#1475](https://github.com/logicplanes/kaeso/pull/1475))
- The top-level object of a body sent to `POST /mcp` or `POST /mcp/{project}`, and of a message an upstream MCP server answers with, is read in time linear in its member count. A body within the default 1 MiB limit with about 100,000 distinct member names took about 8 seconds of CPU in a release build before. Duplicate member names are refused as before. ([#1477](https://github.com/logicplanes/kaeso/pull/1477))
- Guardrails find a card number followed by its security code, a card after a digit, and an IBAN followed by a word in capitals; before, such values were neither masked, blocked nor counted. Still not found, as before: an IBAN directly followed by a group of digits, a 13-digit card printed in groups next to other digits, and the second of two grouped cards in a row. ([#1479](https://github.com/logicplanes/kaeso/pull/1479))
- The `batches` and `webhooks` background jobs no longer share one lock, so a running `batches` job no longer makes every `webhooks` run (every 5 seconds) skip, and a `batches` run is no longer skipped when it meets a `webhooks` run. During a rolling upgrade, an instance on the old release and one on this release can run `batches` at the same moment; the pull request did not check whether that is safe. ([#1485](https://github.com/logicplanes/kaeso/pull/1485))
- A realtime session whose app or provider stops reading its socket now ends as idle after the idle timeout and is written to the request log and billed. Before, a blocked write could keep the session open, hold its limit reservation and leave it unlogged. Closing messages get five seconds. ([#1496](https://github.com/logicplanes/kaeso/pull/1496))
- Request log rows that wait for ClickHouse hold no more memory than `logs.buffer_size` allows. In the pull request's test, a full 1 MiB buffer held 3,831,344 bytes before and about 1.07 to 1.08 million bytes after. The buffer now drops its oldest rows at the memory `logs.buffer_size` names instead of far beyond it. ([#1503](https://github.com/logicplanes/kaeso/pull/1503))

#### KPP

- A Gemini request with many function calls is decoded in time linear in its size. A 9 MB body with 80,000 calls took about 14 s of CPU before and about 0.35 s now. The order in which responses are matched to calls is unchanged. ([#1484](https://github.com/logicplanes/kaeso/pull/1484))
- A Bedrock `ConverseStream` reply keeps the events that arrived before a damaged message, however the transport split the bytes, and the error follows them. Before, a chunk holding complete messages and then a malformed one returned only the error. A 3.5 MB chunk of small messages is also read in about 16 ms instead of about 1.4 s. ([#1488](https://github.com/logicplanes/kaeso/pull/1488))
- ElevenLabs' streamed speech with timestamps is read in time linear in its size. One 32 MiB line in 16 KiB chunks took 12.3 s before and takes 21 ms now. The events are the same as before. ([#1494](https://github.com/logicplanes/kaeso/pull/1494))
- A streamed OpenAI Chat Completions tool call keeps its `index` when it follows a tool call of an unknown type or one at a higher index, so two calls are no longer written at the same index and merged into one slot by clients. ([#1499](https://github.com/logicplanes/kaeso/pull/1499))

#### Console

- Opening a request or a tool call in the log no longer draws every row of the table again. In a measurement on a seeded install at 1440 px, a row click to the sheet showing went from 442 ms to 181 ms. ([#1469](https://github.com/logicplanes/kaeso/pull/1469))
- The model picker and the request log's Model filter open with far less delay and filter without freezing, also with thousands of models. Lists draw only the rows in view above 40 rows, the picker builds its items once per opening, and the request log builds the model choices only once the Model filter is added. ([#1473](https://github.com/logicplanes/kaeso/pull/1473))
- The organization and project overviews and Analytics jump less while they load: the release banner, trend lines, the Tool calls tab, metric tab notes and header buttons keep their place. The retiring-models warning, the month's cost split and the spend limit can still move the content below them when their data arrives after the first frame. ([#1474](https://github.com/logicplanes/kaeso/pull/1474))
- The console shows exchange-rate days and model release dates as the gateway sent them, instead of the day before for people whose time zone is west of UTC. This covers the rates note under converted costs, the exchange-rate hint under a model price, the instance's exchange-rate settings and "Released" on new-model cards and the overview's list of more models. ([#1487](https://github.com/logicplanes/kaeso/pull/1487))
- The playground's Markdown export writes where a box answer is in German and Simplified Chinese too, not only in English. ([#1498](https://github.com/logicplanes/kaeso/pull/1498))

### Security

- A guardrail rule that blocks or masks a value still acts when a longer value of another rule overlaps it, such as a secret followed by `@host` that an email rule also finds. A blocking find always counts, and a masking find is added when it overlaps no kept masking or blocking find. Finds that were kept before stay as they were, and the built-in rules guide says so. ([#1478](https://github.com/logicplanes/kaeso/pull/1478))
- Sign-in and password reset links sent to an address stop working once the identity provider of the managing organization moves the account to another address; before, they worked until they expired 15 minutes after being sent. ([#1492](https://github.com/logicplanes/kaeso/pull/1492))

#### Gateway

- A video's file link sends the provider's key only when the link's scheme, host and port match the provider's base URL. A link that differs, such as `http` for an `https` provider, is fetched without the key and with a guard that refuses plain HTTP to public addresses. A provider reached over plain `http` on an allowed network still gets its key for `http` links on its own host and port. ([#1481](https://github.com/logicplanes/kaeso/pull/1481))
- The error for a wrongly written `otel.headers` pair names the pair by its position and no longer quotes it, so a token in a pair written with a colon is not repeated in the startup error or the logs. ([#1482](https://github.com/logicplanes/kaeso/pull/1482))
- An agent that creates a shared link can share only the usage, costs and member names its own grant lets it see; before, the content was decided from the rights of the person behind the agent. Names the grant hides are stored as `hide_members` and `hide_keys` on the link. Links made in a console session are unchanged. ([#1483](https://github.com/logicplanes/kaeso/pull/1483))
- Requiring single sign-on now also refuses, for the accounts the organization manages, a password or sign-in link sign-in that waits for its TOTP code and a signup link sent before, answering that the organization requires single sign-on. The challenge of a link from `kaeso user sign-in-link` keeps working, as that link itself does. ([#1489](https://github.com/logicplanes/kaeso/pull/1489))
- Rate, token and spend limits count a request that moved on from a plan to an API key of the same pool, such as a ChatGPT plan that gives way for a media request. Before, that request counted against no limit. ([#1495](https://github.com/logicplanes/kaeso/pull/1495))

#### Self-hosting

- The updater refuses a release whose transparency log entry names a time or body the log didn't sign, when a bundle carries a field under both its camelCase and snake_case names. All checks now run on the bundle as it was parsed. The pull request states that forging a release still needs a leaked signing key and that no release is known to be affected. ([#1476](https://github.com/logicplanes/kaeso/pull/1476))

## [0.7.1] - 2026-11-24

Kaeso 0.7.1 adds sources, keys that let clients report the calls they make straight to their provider so Kaeso can log and count them as observed requests. MCP servers, existing ones included, now auto-approve detected tool changes by default, and streaming latency and per-chunk CPU are cut; apps written for 0.7.0 can still set and read an MCP server's `change_policy`. The release also carries security fixes and fixes for Gemini apps on Google's Go SDK, OpenRouter-style `reasoning` requests and the installer's settings check, and no change in it is marked as breaking.

**Contributors:** @dvnold

**Full changes:** [v0.7.0...v0.7.1](https://github.com/logicplanes/kaeso/compare/v0.7.0...v0.7.1)

### Added

- Projects can add sources: keys that let clients such as Claude Code, Codex, Gemini CLI and Antigravity, other gateways and scripts report the calls they make straight to their provider. Kaeso logs and counts them as observed requests but is not in their path and cannot refuse them. Each source has its own `sk-kso-src-…` key, which never works as an API key, managed through Platform API endpoints under `/orgs/{org}/projects/{project}/sources` and the rights `sources.view` and `sources.manage`; observed requests count toward project, member and budget limits. ([#1438](https://github.com/logicplanes/kaeso/pull/1438))
- Sources report over `/ingest/otlp/v1/logs`, `/traces` and `/metrics` (OTLP/HTTP, protobuf or JSON), `/ingest/v1/events`, `/ingest/v1/litellm` and `/ingest/v1/antigravity`, with the source key in `Authorization: Bearer` or `x-kaeso-source-key`. No or an unknown key gets 401, a disabled or archived source or project 403, an oversized body 413 and too many batches 429 with `Retry-After`. Compose, Helm and the AWS, GCP and DigitalOcean templates route `/ingest/*` to the gateway. ([#1441](https://github.com/logicplanes/kaeso/pull/1441))
- Usage and the timeline group by `source` and filter by `source`, where the key `gateway` stands for the gateway's own requests; request and tool-call logs carry `source_id` and filter by it. A spend or token limit shows `observed`, the part of its use that sources reported, and it is `null` for rate limits. `gemini-cli`, `antigravity` and `litellm` user agents name the client app. ([#1443](https://github.com/logicplanes/kaeso/pull/1443))
- The console has a Sources page in the project sidebar, shown with `sources.view`, with a list, Active, Archived and All tabs, and a sheet for each source. Add source (`sources.manage`) picks the client, shows the key once with the setup for that client and polls until the first event arrives. The UI library gains `SourceBadge`. ([#1446](https://github.com/logicplanes/kaeso/pull/1446))
- A source's batch is read within bounded memory: a batch holds at most 1,000 records (was 5,000), and a source may send 6,000 records a minute and 200,000 a day besides its 600 batches a minute, past which it gets 429 with `Retry-After`. The events, LiteLLM and Antigravity endpoints answer too many records with 413 before reading them; JSON may be 8 MiB once unzipped, and protobuf stays at 16 MiB. A prompt that Claude Code or Gemini CLI reports once for a turn is kept with the first request it led to, not copied onto every request of a tool loop. ([#1454](https://github.com/logicplanes/kaeso/pull/1454))
- A source counts only while its own member or service account does: once the member can no longer see the project, or the service account is archived, every record is refused as `inactive`. Matching members by email is opt-in, with `match_members` defaulting to `false` in the API and the Add source dialog, and a record is capped at 10 million of each token count (was 100 million) and $100 of reported cost (was $10,000). ([#1455](https://github.com/logicplanes/kaeso/pull/1455))
- Grok Build can be added as a source, with its own kind `grok`, setup lines in the Add source dialog, xAI's provider mark on the source badge and a guide in the docs. A migration adds `grok` to the allowed source kinds, and its usual provider is xAI. ([#1459](https://github.com/logicplanes/kaeso/pull/1459))
- MCP servers get an `auto_approve_tool_changes` setting, on by default for new servers and, through a migration, for existing ones. When on, detected tool changes apply right away, are recorded in the server's tool-change history (`GET /platform/v1/orgs/{org}/mcp-servers/{server}/tool-changes`) and audit-logged as `tool.auto_approve`, without review notifications; it never turns a tool on in a project that has it off. When off, changed tools are held for review and reported to MCP server managers, as before; switching it on approves the changes that are waiting. ([#1450](https://github.com/logicplanes/kaeso/pull/1450))

#### Console

- Observed requests show in the request log with an Observed tag, a Reported by filter and an optional Source column, in analytics under By source for people with `sources.view`, and in the tool-call log. Limits with an observed part note the amount sources reported, which Kaeso counts but cannot stop. ([#1447](https://github.com/logicplanes/kaeso/pull/1447))

#### Documentation

- A Performance page in the self-hosting docs compares Kaeso 0.7.0 with LiteLLM, Bifrost and Portkey on BerriAI's ai-gateway-bench. With 64 clients, a zero-delay mock and two dedicated cores per gateway, Kaeso serves 6,338 requests a second and LiteLLM Rust 3,211; the page says the run was single-host and run by Kaeso's author. ([#1432](https://github.com/logicplanes/kaeso/pull/1432))
- A KPMR section in the docs explains the registry, how the gateway syncs it, the catalogue format, the public API, and retirements and model lines, in English, German and Chinese. It replaces the former `concepts/kpmr` page, and links to it now point into the section. ([#1434](https://github.com/logicplanes/kaeso/pull/1434))
- A Sources concept page and a Sources section explain observed requests, whose requests they are, limits and refusals, with a setup guide for Claude Code, Codex, Gemini CLI, Antigravity, LiteLLM, OpenRouter, OpenTelemetry and HTTP, in English, German and Chinese. ([#1449](https://github.com/logicplanes/kaeso/pull/1449))

### Changed

- The Helm chart, the gateway image's description and the security policy describe Kaeso as it is in 0.7. The chart gains a description, icon, keywords, Artifact Hub fields and a README, the image label names Gemini and ElevenLabs as well as alias routes, budgets, guardrails, request logs and the MCP portal, and `SECURITY.md` lists the supported versions. ([#1431](https://github.com/logicplanes/kaeso/pull/1431))
- Account › Notifications no longer has a Send a test email button; instance admins test mail under Instance › Settings › Email or with `kaeso mail test`, both unchanged. The `POST /platform/v1/me/notifications/test` endpoint is removed. ([#1440](https://github.com/logicplanes/kaeso/pull/1440))
- Background jobs log runs that found nothing to do at `debug` instead of `info`, while runs that did work or hit failures stay at `info` and job errors at `error`. A quiet live install had produced about 1,070 lines an hour; the filter `info,kaeso_server::jobs=debug` shows idle runs. ([#1444](https://github.com/logicplanes/kaeso/pull/1444))
- Streaming latency and per-chunk CPU are cut. Same-dialect SSE streams of OpenAI Chat Completions, OpenAI Responses and Anthropic Messages are forwarded byte for byte when content logging, reply guardrails, reasoning continuity and built-in unmasking are inactive. An OpenAI Responses stream translated to another format skips the wire-override diffing that foreign encoders ignore, and ready chunks after the first byte are written together. ([#1453](https://github.com/logicplanes/kaeso/pull/1453))

#### Gateway

- A fresh install starts with KPMR's model data as of 21 November 2026, 02:59 UTC: 2,936 models from the 50 providers Kaeso calls, up from 2,934, with no model removed, none newly deprecated and no status changed. `minimax-latest` gives way to `minimax-m-latest` and `minimax-m-flash-latest` at 14 providers; a project that follows `minimax-latest` keeps its current model, and the line shows that KPMR no longer lists it. ([#1465](https://github.com/logicplanes/kaeso/pull/1465))

### Fixed

- The installer checks the install's settings before every start of an existing install, not only right after it writes a new `compose.yaml`; a fresh install still skips the check. When the gateway container still runs the release `compose.yaml.previous` names while `compose.yaml` names a newer one, the run counts as an update from that release, and if the new release refuses the settings the installer puts `compose.yaml` back, removes `compose.yaml.previous` and the old release keeps running. A re-run that is not an update stops before starting and changes no files. ([#1426](https://github.com/logicplanes/kaeso/pull/1426))
- Versions and names with a hyphen, such as 0.7.0-rc.1 in the update history, read as written instead of spaced out. Text with a hyphen next to a letter keeps proportional figures in charts and UI library components, while dates, times and numbers keep tabular ones, and time zone offsets west of Greenwich are written with a minus sign. ([#1427](https://github.com/logicplanes/kaeso/pull/1427))
- After Load more, focus moves to the first new row and a polite status announces how many rows came. A page that arrives while the button only has focus, without being pressed, keeps the button in view instead, and focus that has moved on is left alone. In the request logs, the near-end loader waits while Load more has focus and loads again once focus leaves it. ([#1433](https://github.com/logicplanes/kaeso/pull/1433))
- Gemini apps using Google's Go SDK stream and return tool results cleanly: the SSE keepalive frame is two newlines instead of one, which had broken Go clients with an invalid stream chunk error. A Gemini content whose parts are all `functionResponse` without a `thoughtSignature` decodes as a user turn whatever its wire `role`, as upstreams such as Anthropic Messages require, and the original role is kept so same-dialect Gemini round trips stay exact. ([#1436](https://github.com/logicplanes/kaeso/pull/1436))
- OpenRouter-compatible apps can send the `reasoning` object (`effort`, `max_tokens`, `enabled`, `exclude`) across Claude, Gemini and OpenAI models; it was refused whenever a request crossed to Anthropic Messages, Gemini or OpenAI Responses. OpenRouter, Vercel and Ollama Cloud keep the object, other Chat Completions providers receive `reasoning_effort` or their thinking switch, and unknown `reasoning.*` keys are still refused for providers that don't take the object and across formats. `exclude: true` hides reasoning from replies and streams, and on Chat Completions usage still reports the reasoning tokens. ([#1442](https://github.com/logicplanes/kaeso/pull/1442))
- Apps written for 0.7.0 can still set and read an MCP server's `change_policy`, which now stands for `auto_approve_tool_changes`: `POST` and `PATCH` accept it again, where `hold` means `false` and `accept` means `true`, and sent together with `auto_approve_tool_changes` they must agree, else 400 with `param: change_policy`. The server view shows `change_policy` again, and `POST …/refresh` answers with `accepted` beside `auto_approved`. Their descriptions in `openapi.json` call them deprecated, and switching to `accept` behaves as switching auto-approve on, which approves the changes held for review. ([#1456](https://github.com/logicplanes/kaeso/pull/1456))
- No provider or model tile shows a letter any more; Amazon Bedrock models no longer show a grey letter. Rows about one model show the mark of the company that made it, read from the model id, on the new-models card, the request log's model column, the route editor's model tree and the model picker; a model under a namespace no maker owns shows the host's mark. Amazon Bedrock, fal and Baidu Qianfan, whose owners' terms don't allow their logos, show the provider icon, as do Amazon's and Baidu's own models, and KoboldCpp and TabbyAPI get marks. ([#1445](https://github.com/logicplanes/kaeso/pull/1445))
- SGLang and MLX LM show the provider icon: SGLang's logo is licensed CC BY-NC-ND 4.0, so a redrawn copy can't ship under MIT, and MLX LM showed Apple's logo, which Apple's guidelines reserve. DeepSeek keeps its published blue on the dark theme too, and SpaceX shows xAI's square mark again. Source badges and client buttons for Claude Code, Gemini CLI, Antigravity and OpenTelemetry, and Claude's connect button, show their marks in their makers' colours, while Codex, OpenRouter, Cursor, GitHub Copilot and ChatGPT stay black and white. ([#1451](https://github.com/logicplanes/kaeso/pull/1451), [#1457](https://github.com/logicplanes/kaeso/pull/1457))
- Sources count each request once: a request a client sends through the gateway and also reports to a source is matched to the gateway's request and counted as a duplicate, and a GenAI call exported as a span and as a log event counts once. A prompt, Codex's request start and Codex's conversation provider that arrive one export before the request are kept for it across export batches. Requests are priced at the provider they used, not a hard-coded one, and a LiteLLM `response_cost` of 0 with `response_cost_failure_debug_info` is an unknown cost, not $0. MCP tool calls a source reports now count in Analytics' daily tool-call counts. ([#1458](https://github.com/logicplanes/kaeso/pull/1458))
- A link in a section's actions keeps its words on one line, so "On GitHub" beside a release on Instance › Updates no longer wraps its last word. The Updates history columns are resized so the When column shows the whole time in English, German and Chinese. ([#1460](https://github.com/logicplanes/kaeso/pull/1460))
- A status keeps a Chinese or Japanese word whole in a narrow row; on a phone in Chinese, source statuses such as connected and waiting no longer split across two lines. A status with several Latin words can still wrap between them. ([#1464](https://github.com/logicplanes/kaeso/pull/1464))
- The Claude plugin declares no MCP server again and asks for no address, because the plugin directory refuses a server whose address is a setting; its skill connects your install in Claude Code with a command and everywhere else with the custom connector link, and the console and documentation no longer mention `/plugin configure`.

#### Gateway

- A video whose API key is gone before it ends is still logged as the app's video, with that key, its tags and its client, instead of as a Playground video. Videos and image generations keep the id of the key that started them; videos that had already lost their key id can't be told apart from Playground videos, and the migration leaves them as they are. ([#1429](https://github.com/logicplanes/kaeso/pull/1429))
- Webhook signing secrets are re-wrapped by `kaeso master-key rewrap` during master key rotation, and startup checks catch an unconfigured master key that still wraps webhook secrets. Token prefixes are also redacted in OpenTelemetry span error messages and in fallback and tool-call log error messages. ([#1437](https://github.com/logicplanes/kaeso/pull/1437))

#### Console

- Buttons on the sign-in, sign-up, invitation, setup, password reset and agent authorization pages, the recent sign-in dialog and the sidebar's Create organization now say what they still need. They stay focusable, show the reason on hover and focus, and screen readers hear it; Authorize asks for a name in Customize, and Enter in a field doesn't send a form whose button is waiting. ([#1448](https://github.com/logicplanes/kaeso/pull/1448))
- The audit log names an approved or auto-approved MCP tool instead of showing its id for `tool.approve` and `tool.auto_approve` entries. A `tool.reject` entry keeps only the hash and still shows the id. ([#1462](https://github.com/logicplanes/kaeso/pull/1462))
- Table headers leave room for the sort arrow, so a header that fills its column, such as "Änderung" in German analytics breakdowns and "缓存命中" in Chinese project analytics tables, isn't cut. A header that already had room is unchanged. ([#1463](https://github.com/logicplanes/kaeso/pull/1463))

#### UI library

- The UI showcase's View source and its `llms.txt` source link open the commit the site was built from instead of a release tag, which returned a 404 for a pre-release build. Its search finds components by their parts, props, description and examples and shows why each result matched, in English, German and Chinese. ([#1430](https://github.com/logicplanes/kaeso/pull/1430))
- View source on the showcase opens the file each component is written in; 45 of 113 component pages have no folder of their own because their component is written beside others, so the old link answered 404. The build now stops when a page's source isn't in the checkout. ([#1461](https://github.com/logicplanes/kaeso/pull/1461))

### Security

- `url` is updated to 2.5.9, which fixes RUSTSEC-2026-0592: `Url::origin()` recursed once per nested `blob:` prefix and could overflow the stack. Kaeso calls `origin()` on URLs from configuration, update feeds, sign-in issuers and MCP server addresses, none of which is a `blob:` URL in practice, so nothing changes for them. ([#1435](https://github.com/logicplanes/kaeso/pull/1435))
- A started video or image generation holds its highest possible cost against hard budgets until it is billed, and a video nobody asks about again is billed when it ends, so jobs started one after another no longer run past a hard budget. ([GHSA-7vfp-ggg2-hhwm](https://github.com/logicplanes/kaeso/security/advisories/GHSA-7vfp-ggg2-hhwm))
- Transcriptions, translations and voice changes hold the longest their uploaded audio can last against hard budgets while they run, so uploads sent side by side no longer run past a hard budget. ([GHSA-g48f-v4f7-4m95](https://github.com/logicplanes/kaeso/security/advisories/GHSA-g48f-v4f7-4m95))
- Batches check and hold hard token and spend budgets before they start, and refuse features that have no price. ([GHSA-5hx3-cg7v-33c7](https://github.com/logicplanes/kaeso/security/advisories/GHSA-5hx3-cg7v-33c7))
- kaeso-edge takes the client address from the nearest untrusted hop of `X-Forwarded-For`, and on Railway from `X-Real-IP`. ([GHSA-rwrp-468m-3jv3](https://github.com/logicplanes/kaeso/security/advisories/GHSA-rwrp-468m-3jv3))
- Replacing or removing an organization's single sign-on connection, unlinking an account from it, requiring single sign-on or removing a member through SCIM also ends the agents and portal clients approved in the sessions that end. ([GHSA-v89c-fm8p-fh9j](https://github.com/logicplanes/kaeso/security/advisories/GHSA-v89c-fm8p-fh9j))
- Account › Agents and agent grants follow the session's open organizations and sign-in rules. ([GHSA-qgxw-mmg2-92qp](https://github.com/logicplanes/kaeso/security/advisories/GHSA-qgxw-mmg2-92qp))
- Account › Connections and muting an organization's emails follow the organization's sign-in rules, and an MCP sign-in finishes only while the person still belongs to the organization. ([GHSA-gwf4-xf89-jr57](https://github.com/logicplanes/kaeso/security/advisories/GHSA-gwf4-xf89-jr57))
- MCP server sign-ins accept only `https` sign-in addresses, or `http` ones for an `http` server, and the console opens only web pages for them. ([GHSA-25wg-9wmh-9rcg](https://github.com/logicplanes/kaeso/security/advisories/GHSA-25wg-9wmh-9rcg))
- Turning automatic updates on, or changing their channel, window or time zone while they are on, needs `instance.updates.apply` and a recent sign-in. ([GHSA-c92c-rh4f-h5hm](https://github.com/logicplanes/kaeso/security/advisories/GHSA-c92c-rh4f-h5hm))
- Members with `webhooks.view` alone see only each webhook address's origin, and the audit log masks webhook addresses. ([GHSA-rw8m-ggwj-8mmc](https://github.com/logicplanes/kaeso/security/advisories/GHSA-rw8m-ggwj-8mmc))
- The weekly summary email shows a project's cost only to members who may see costs. ([GHSA-3mc2-72rx-4792](https://github.com/logicplanes/kaeso/security/advisories/GHSA-3mc2-72rx-4792))
- Provider errors on batches, media jobs and realtime sockets no longer carry key or account tokens. ([GHSA-wx5j-mvf7-crwx](https://github.com/logicplanes/kaeso/security/advisories/GHSA-wx5j-mvf7-crwx))
- Responses requests refuse `item_reference` items, send `store: false` when Kaeso keeps no stored responses, and batch lines are checked the same way. ([GHSA-2x35-h4qp-x2r3](https://github.com/logicplanes/kaeso/security/advisories/GHSA-2x35-h4qp-x2r3))
- Batch uploads hold the translation memory budget, and request bodies are checked for depth before their fields are read. ([GHSA-469r-9qrh-476q](https://github.com/logicplanes/kaeso/security/advisories/GHSA-469r-9qrh-476q))
- Realtime speech-to-text checks `audio_format` before it connects, defaults to `pcm_16000`, and bills the audio by that format. ([GHSA-w6r4-vxjx-5g7r](https://github.com/logicplanes/kaeso/security/advisories/GHSA-w6r4-vxjx-5g7r))
- The AWS managed stack passes the PostgreSQL and Valkey addresses to ECS through Secrets Manager instead of the task definition's environment. ([GHSA-x9fh-c3x2-88fh](https://github.com/logicplanes/kaeso/security/advisories/GHSA-x9fh-c3x2-88fh))

## [0.7.0] - 2026-11-21

Kaeso 0.7.0 adds decision models in three API formats, a rerank endpoint, guardrails, webhooks, SCIM 2.0 provisioning, key pools, batches and a Helm chart, new built-in providers from Amazon Bedrock and Azure to TypeSafe, and brings the console, documentation and UI library into the Kaeso Vanguard design. Updates from the console or the installer now check the install's settings before switching anything and stop before changing files when the new gateway would refuse one. Three settings that 0.6.0 accepted are refused at startup, so check `kpmr.interval`, `mcp_servers.sync_interval` and `smtp.user` before you upgrade.

- **Breaking:** The gateway stops at startup when `kpmr.interval` is below 5 minutes, which 0.6.0 accepted; set it to `5m` or longer, or remove it for `auto`. ([#1120](https://github.com/logicplanes/kaeso/pull/1120), [#1407](https://github.com/logicplanes/kaeso/pull/1407))
- **Breaking:** The gateway stops at startup when `mcp_servers.sync_interval` is below a minute, which 0.6.0 raised to a minute; set it to `1m` or longer, or remove it. ([#1120](https://github.com/logicplanes/kaeso/pull/1120), [#1407](https://github.com/logicplanes/kaeso/pull/1407))
- **Breaking:** The gateway stops at startup when `smtp.user` is set without `smtp.password`, where 0.6.0 sent email without authentication; add the password, or remove the user for a server without authentication. ([#1121](https://github.com/logicplanes/kaeso/pull/1121), [#1407](https://github.com/logicplanes/kaeso/pull/1407))

**Contributors:** @dvnold

**Full changes:** [v0.6.0...v0.7.0](https://github.com/logicplanes/kaeso/compare/v0.6.0...v0.7.0)

### Added

- Asking Kaeso about usage in a client that supports MCP Apps opens an interactive view with the period's totals, a chart and the top models, providers or keys, through the new `show_usage_stats` tool; clients without MCP Apps get a one-line summary plus the same data as `structuredContent`. ([#909](https://github.com/logicplanes/kaeso/pull/909))
- MCP servers that ship MCP Apps views show them when a client reaches them through a project's MCP portal: the portal answers `resources/list`, `resources/templates/list` and `resources/read`, and reading a view needs the same right as calling a tool that names it. ([#910](https://github.com/logicplanes/kaeso/pull/910))
- An identity provider can add and remove an organization's members through SCIM 2.0 at `/platform/v1/orgs/{org}/scim/v2`, with its own bearer token per organization created under Security › Provisioning; removing a member at the identity provider removes them as an admin would, and only accounts at the organization's verified domains are touched. ([#1244](https://github.com/logicplanes/kaeso/pull/1244))
- Single sign-on sets members' roles and projects from the identity provider's groups, mapped to an organization role and project memberships in Add only or Keep in sync mode, and for Microsoft Entra ID users in more than 200 groups Kaeso reads their groups from Microsoft Graph. ([#1245](https://github.com/logicplanes/kaeso/pull/1245), [#1340](https://github.com/logicplanes/kaeso/pull/1340))
- Prices can be entered and spend read in other currencies at the ECB's daily reference rates; an organization sets the currency Kaeso shows all its money in, while everything is still stored and costed in US dollars. ([#1328](https://github.com/logicplanes/kaeso/pull/1328), [#1376](https://github.com/logicplanes/kaeso/pull/1376))
- Projects see when their models shut down, who still calls them and what replaces them: replies from models with announced dates carry `Deprecation`, `Sunset` and `Link` headers, a request naming a retired model fails with 410, and aliases can move to the replacement in one click or on the shutdown day, both off by default. ([#1331](https://github.com/logicplanes/kaeso/pull/1331))
- A project can add model lines such as `claude-opus-latest` that follow the provider's newest stable model with a policy of `follow` (the default), `ask`, `delay` or `pin`; a move never happens when the project has no key for the provider or when a caller that may use the line may not call the new target. ([#1353](https://github.com/logicplanes/kaeso/pull/1353))
- Usage, a member's stats, a project's budgets and its summary can be shared through read-only links that people without a Kaeso account can open; each link is live or a snapshot, can hide costs and member, key and project names, expires after 1, 7, 30 or 90 days or never, and is checked against its maker's current rights each time it is opened, while request logs are never shareable; the rights `usage.share` and `usage.share.manage` govern them. ([#1347](https://github.com/logicplanes/kaeso/pull/1347))
- Requiring two-factor authentication first names the members it would lock out, and members hear what to do when an organization starts requiring two-factor authentication or single sign-on of them, through the new notification kind A sign-in rule affects you. ([#1355](https://github.com/logicplanes/kaeso/pull/1355), [#1360](https://github.com/logicplanes/kaeso/pull/1360))
- Kaeso emails 7 days and 1 day before an organization's platform key expires, to members who hold `platform_keys.create` and to the key's creator while they are still a member. ([#1349](https://github.com/logicplanes/kaeso/pull/1349))
- Test key on Providers asks the provider whether it takes a key by reading its model listing, without billing a request; `POST /orgs/{org}/credentials/{credential}/check` answers `ok`, `refused`, `unreachable` or `unknown`. ([#1350](https://github.com/logicplanes/kaeso/pull/1350))
- Instance admins can list, resend and revoke invitations to the install from Users, and see when each user last signed in on the Users list and in the user sheet. ([#1342](https://github.com/logicplanes/kaeso/pull/1342), [#1351](https://github.com/logicplanes/kaeso/pull/1351))
- Analytics breakdown tables sort by any number and download as CSV, and a project's rows open the requests they count; project and account API keys can be searched and sorted, project members searched and filtered by role, and an organization's projects sorted by their requests or cost in the last 30 days. ([#1233](https://github.com/logicplanes/kaeso/pull/1233), [#1329](https://github.com/logicplanes/kaeso/pull/1329), [#1341](https://github.com/logicplanes/kaeso/pull/1341))
- The model catalogue filters by status, an alias can be duplicated into a new one with the same route, and the route editor shows an alias's unsaved changes as a diff before saving. ([#1309](https://github.com/logicplanes/kaeso/pull/1309), [#1314](https://github.com/logicplanes/kaeso/pull/1314), [#1327](https://github.com/logicplanes/kaeso/pull/1327))
- A member's or key's limit can be copied to someone else with Copy to…, and limits sort by how much is used. ([#1317](https://github.com/logicplanes/kaeso/pull/1317))
- A platform key opens its details with who created it, when and the keys a rotation linked it to, and API keys can be renamed while the secret keeps working. ([#1321](https://github.com/logicplanes/kaeso/pull/1321), [#1326](https://github.com/logicplanes/kaeso/pull/1326))
- Instance admins export the instance audit log as JSON Lines; the project audit log names the keys, models, aliases, service accounts and limits it lists and opens each, and member and user sheets open the audit log at their changes or the changes made to them. ([#1315](https://github.com/logicplanes/kaeso/pull/1315), [#1332](https://github.com/logicplanes/kaeso/pull/1332), [#1337](https://github.com/logicplanes/kaeso/pull/1337))
- The command palette opens a pasted request id in the project's request log, and the shortcut sheet lists every keyboard shortcut that works where you are, with a go-to key for every project page. ([#1320](https://github.com/logicplanes/kaeso/pull/1320), [#1335](https://github.com/logicplanes/kaeso/pull/1335))
- Every finished Playground reply links to its request in the request log, a conversation exports as Markdown or JSON, and the last prompt can be edited and sent again to every model. ([#1322](https://github.com/logicplanes/kaeso/pull/1322), [#1323](https://github.com/logicplanes/kaeso/pull/1323), [#1324](https://github.com/logicplanes/kaeso/pull/1324))
- Expired invitations can be resent and revoked ones sent again, pending invitations can be revoked several at a time, the instance's Users list shows who has two-factor, and Organizations shows each one's sign-in requirements and filters by single sign-on. ([#1333](https://github.com/logicplanes/kaeso/pull/1333), [#1334](https://github.com/logicplanes/kaeso/pull/1334))
- Account › Connections says when each MCP connection was last used and shows when you signed in and when it renews, and an agent's Activity names the organization and project each call acted in. ([#1336](https://github.com/logicplanes/kaeso/pull/1336), [#1348](https://github.com/logicplanes/kaeso/pull/1348))

#### Gateway

- Apps make decisions through Kaeso at `/v1/decisions`, `/v1/systemone` and `/v1beta/decisions` on OpenAI, Google, OpenRouter, Vercel, Baseten, Fireworks and Perplexity models, with Kaeso's keys, limits, budgets, logs, costs, alias routes and response cache; a new setting `body_limits.decisions` (default 64 MiB) bounds their bodies, and chat, token counts and embeddings on a decision-only model are refused with a message that names the decision endpoints. ([#969](https://github.com/logicplanes/kaeso/pull/969))
- TypeSafe is a built-in provider: add its key and call Jev from any decision format, with images and box questions, which are refused before sending on Jev 1.13, and Cloudflare's Clef decision models (`@cf/cloudflare/clef`, `clef-flash` and `clef-omni`) answer decisions in any decision format through the Cloudflare provider with the same key it uses for chat. ([#970](https://github.com/logicplanes/kaeso/pull/970), [#974](https://github.com/logicplanes/kaeso/pull/974))
- Custom providers serve decisions in System One's or OpenAI's format once an org admin turns them on, with the path and, for System One, the image placement their server takes (`assets`, `state`, `root` or `none`); detection never turns decisions on, and a decision model can be added only while its decisions are on. ([#972](https://github.com/logicplanes/kaeso/pull/972))
- Standard Compute and Perplexity are built-in providers: Standard Compute calls its smart routing or a pinned model from any app format, with routers listed first and marked Router in Add models, and Perplexity calls its Sonar models, with search fields such as `search_mode` passing for Chat Completions apps only. ([#959](https://github.com/logicplanes/kaeso/pull/959), [#966](https://github.com/logicplanes/kaeso/pull/966))
- DeepInfra, Upstage, IONOS AI Model Hub, Novita AI, OVHcloud AI Endpoints, Tencent TokenHub and Venice are built-in providers: add a key and call their models and embeddings from any app format, and TokenHub's other regions work as base URL overrides. ([#1105](https://github.com/logicplanes/kaeso/pull/1105), [#1107](https://github.com/logicplanes/kaeso/pull/1107), [#1109](https://github.com/logicplanes/kaeso/pull/1109), [#1110](https://github.com/logicplanes/kaeso/pull/1110), [#1111](https://github.com/logicplanes/kaeso/pull/1111), [#1117](https://github.com/logicplanes/kaeso/pull/1117), [#1118](https://github.com/logicplanes/kaeso/pull/1118))
- Volcengine Ark, StepFun and Baidu Qianfan are built-in providers, with a new provider-level API root so Ark's `/api/v3` and Qianfan's `/v2` work like every other provider, Qianfan's embeddings, and StepFun's China service, Qianfan's international service and BytePlus ModelArk as base URL overrides. ([#1108](https://github.com/logicplanes/kaeso/pull/1108), [#1116](https://github.com/logicplanes/kaeso/pull/1116), [#1363](https://github.com/logicplanes/kaeso/pull/1363))
- Amazon Bedrock is a built-in provider: a Bedrock API key with its AWS region calls Claude models through the Messages route and other models through Chat Completions, requests can be signed with AWS Signature Version 4 from an access key or the gateway's own AWS role via `aws.ambient_credentials` (instance admins only), and models that answer only Converse, such as Amazon Nova and Meta Llama, are reached through it. ([#1174](https://github.com/logicplanes/kaeso/pull/1174), [#1246](https://github.com/logicplanes/kaeso/pull/1246), [#1247](https://github.com/logicplanes/kaeso/pull/1247))
- Azure is a built-in provider: add the key of an Azure OpenAI or Microsoft Foundry resource with its endpoint and call the resource's deployments from any app format, a key can instead be a Microsoft Entra ID service principal for resources that turn key access off, and a per-model Provider model ID sets the id Kaeso sends to the provider. ([#1187](https://github.com/logicplanes/kaeso/pull/1187), [#1254](https://github.com/logicplanes/kaeso/pull/1254))
- Cloudflare AI Gateway is a built-in provider: a key calls one Cloudflare account through one of its AI Gateways, with Workers AI, routed models, custom models and dynamic routes, and a key without a gateway calls Workers AI directly, including its embedding models. ([#962](https://github.com/logicplanes/kaeso/pull/962), [#1106](https://github.com/logicplanes/kaeso/pull/1106))
- Apps rerank at `/v1/rerank` and `/v2/rerank` in Cohere's rerank format, which Cohere's Rerank 5 models answer, and Voyage AI and Jina AI are built-in providers for embeddings from any app format and rerankers through the same endpoint. ([#1211](https://github.com/logicplanes/kaeso/pull/1211), [#1212](https://github.com/logicplanes/kaeso/pull/1212), [#1213](https://github.com/logicplanes/kaeso/pull/1213))
- fal and Replicate are built-in providers for media: add a key (a token for Replicate) and make images with FLUX and Seedream and videos with Veo 3.1 and Kling from OpenAI's image and video formats, with fal also mapping Wan 3.0 and Replicate Nano Banana Pro; only the models they map by hand are accepted, and other models are refused with the list. ([#1356](https://github.com/logicplanes/kaeso/pull/1356), [#1357](https://github.com/logicplanes/kaeso/pull/1357))
- Deepgram, Cartesia and AssemblyAI are built-in providers for speech from OpenAI's audio format: Deepgram transcribes with Nova-3 and Whisper and speaks with Aura voices, Cartesia speaks with Sonic and transcribes with Ink Whisper, and AssemblyAI transcribes with Universal-3.6 Pro through its Sync API; fields a provider has no place for are refused before sending. ([#1361](https://github.com/logicplanes/kaeso/pull/1361), [#1362](https://github.com/logicplanes/kaeso/pull/1362), [#1366](https://github.com/logicplanes/kaeso/pull/1366))
- The docs, the UI library's site and the console link a legal notice and a privacy policy set with `legal.imprint_url` and `legal.privacy_url`, each an `https` address; the gateway refuses to start with anything else, and an install that sets neither shows no legal links. ([#961](https://github.com/logicplanes/kaeso/pull/961))
- Kaeso reads request bodies sent with `Content-Encoding: gzip`, `x-gzip` or `zstd`, as TypeSafe's SDKs send them, on `/v1`, `/v1beta` and `/v2`; other encodings such as `br` or `deflate`, and stacked ones, get 415 in the app's format, a body that decodes past the route's body limit gets 413, and a corrupt one 400. ([#963](https://github.com/logicplanes/kaeso/pull/963))
- Model API replies carry the provider's request id in `kaeso-upstream-request-id`, non-streamed replies carry what they cost in `kaeso-cost` when the key's owner holds `costs.view`, and every answer, streams included, carries `kaeso-limits`, an RFC 9651 list of what is left of the key's rate limits and hard budgets, when the key's owner may see the project's limits. ([#1188](https://github.com/logicplanes/kaeso/pull/1188), [#1189](https://github.com/logicplanes/kaeso/pull/1189), [#1318](https://github.com/logicplanes/kaeso/pull/1318))
- A request can shorten how long Kaeso waits for each provider with `kaeso-timeout` (1 to 3600 seconds, never raising a wait), keep its content out of the request log with `kaeso-log-content: off`, and tag itself with up to 10 `kaeso-tags` that the request log filters by; browser apps may send all three, and another value answers 400. ([#1215](https://github.com/logicplanes/kaeso/pull/1215), [#1218](https://github.com/logicplanes/kaeso/pull/1218), [#1230](https://github.com/logicplanes/kaeso/pull/1230))
- `cors.allowed_headers` lists header names that preflights from listed origins also allow, so a browser app can send a header an alias route splits on, and `server-timing` is exposed to browser apps; `*`, `cookie`, `forwarded`, `x-forwarded-…` and names that aren't header names stop the gateway at startup. ([#1220](https://github.com/logicplanes/kaeso/pull/1220))
- The response cache honours `Cache-Control: max-age`, taking a stored reply only when it is at most that many seconds old, and `only-if-cached`, which answers from the cache or with 504 without calling the provider. ([#1308](https://github.com/logicplanes/kaeso/pull/1308))
- `/metrics` gains `kaeso_update_available`, the KPMR fetch and attempt timestamps including `kaeso_kpmr_last_attempt_failed`, `kaeso_connections_open`, `kaeso_connections_max`, `kaeso_model_requests_in_flight`, and `kaeso_tool_calls_total` with `kaeso_tool_call_duration_seconds` for MCP portal tool calls. ([#1207](https://github.com/logicplanes/kaeso/pull/1207), [#1208](https://github.com/logicplanes/kaeso/pull/1208), [#1209](https://github.com/logicplanes/kaeso/pull/1209), [#1210](https://github.com/logicplanes/kaeso/pull/1210))
- With `otel.endpoint` set, each model request is exported as an OpenTelemetry trace over OTLP/HTTP JSON: a `kaeso.request` server span that continues the app's `traceparent`, a client span per route step that called a provider, and MCP portal tool calls as `execute_tool` spans; `otel.content` adds the prompt and reply where the request log keeps content, and spans never delay or fail a request. ([#1235](https://github.com/logicplanes/kaeso/pull/1235))
- The request log stores each long message an agent conversation repeats once per project (ClickHouse migration `0017_content_parts`), so a session's stored content grows with its turns instead of their square, and every reader gets the body back byte for byte. ([#1248](https://github.com/logicplanes/kaeso/pull/1248))
- A route step tries its model again after a dropped connection, a 5xx or an overloaded provider, never after a timeout, a rate limit or a refused request; steps take `retries` from 0 to 3 and projects a Retries setting, the request log lists each try made again as retried, and `kaeso-route` adds `tries=N`. ([#1236](https://github.com/logicplanes/kaeso/pull/1236))
- Organizations send operational notices, such as budget alerts, limits reached, expiring keys and MCP server changes, to up to 10 webhooks signed as Standard Webhooks specifies, as Kaeso's JSON event or a Slack line; deliveries are at least once and tried again after 1, 5, 15 and 60 minutes, a receiver that fails 20 times in a row is turned off, and the rights `webhooks.view` and `webhooks.manage` govern them. ([#1237](https://github.com/logicplanes/kaeso/pull/1237))
- Organizations register guardrails, HTTP services of their own that Kaeso asks before a request goes to a model and, if chosen, before the reply goes back; a guardrail can allow, block or replace messages, requests are signed like Standard Webhooks, a block answers `content_filtered` with status 400 in the app's format, and only chat requests are checked. ([#1238](https://github.com/logicplanes/kaeso/pull/1238))
- Built-in guardrail rules find secrets and personal data inside Kaeso, such as provider keys, tokens, email addresses, IBANs and card numbers, plus up to 20 custom patterns, and mask them, block the request or only count them; Mask in the request log keeps the values out of the log, and Restore in the reply puts masked values back in the model's answer. ([#1240](https://github.com/logicplanes/kaeso/pull/1240))
- A project can spread its requests over several keys of one provider: assigning a key adds it to the project's pool with a weight from 1 to 100, a caller stays on one key, and a key gives way to the next when the failure is the key's own, such as a refused key, billing or a rate limit; video jobs, image generations, speech, realtime and ElevenLabs still use the primary key. ([#1241](https://github.com/logicplanes/kaeso/pull/1241))
- Responses apps can store and continue responses at OpenAI where the organization and project allow it; `store: true` and `previous_response_id` are refused everywhere else with a message that says why, `conversation` and `background: true` stay refused, and `GET` and `DELETE /v1/responses/{response_id}` work for stored responses. ([#1242](https://github.com/logicplanes/kaeso/pull/1242))
- Apps can run OpenAI-format batches through Kaeso at providers whose batch API takes them as they are, today OpenAI; `/v1/files` and `/v1/batches` check each line against the key and model access before anything reaches the provider, a finished batch is charged at the batch price, 50 percent for OpenAI, with one usage and request log row per line. ([#1243](https://github.com/logicplanes/kaeso/pull/1243))

#### KPP

- KPP reads and writes decision requests, typed questions about an input answered with probabilities, in TypeSafe's System One API, OpenAI's Decisions API and Gemini's Decisions API; requests and replies cross between all three, and what a format cannot express is refused before sending. ([#964](https://github.com/logicplanes/kaeso/pull/964), [#967](https://github.com/logicplanes/kaeso/pull/967), [#968](https://github.com/logicplanes/kaeso/pull/968))

#### Console

- The Playground asks decision models typed questions and shows every answer with its probabilities beside chat models in the same comparison, and the Platform API gains `POST …/playground/decisions` and a `decision` mode in `playground/models`. ([#965](https://github.com/logicplanes/kaeso/pull/965), [#973](https://github.com/logicplanes/kaeso/pull/973))
- The request log filters by alias, fallback, endpoint, minimum cost, the model or alias name the app sent (`requested_model`), outcome, response cache, duration and error message; `GET …/logs/errors` lists the most common failures, which the console shows above the list when Failed is on, and an hour under Slowest hours opens the slow requests. ([#1222](https://github.com/logicplanes/kaeso/pull/1222), [#1224](https://github.com/logicplanes/kaeso/pull/1224), [#1225](https://github.com/logicplanes/kaeso/pull/1225), [#1231](https://github.com/logicplanes/kaeso/pull/1231))
- The request log offers client IP, alias, formats, response cache, fallbacks and upstream request columns, hidden at first, and the request inspector can copy a JSON request whose content and media were kept whole as a command that sends it again. ([#1226](https://github.com/logicplanes/kaeso/pull/1226), [#1311](https://github.com/logicplanes/kaeso/pull/1311))
- The request log's `cost_basis` says `none` for requests no provider billed and `estimated` when Kaeso estimated the tokens; entries logged before still say `reported`. ([#1312](https://github.com/logicplanes/kaeso/pull/1312))
- The request log names each request's client app from its user agent and filters by it, the usage timeline groups by `client`, and both also group by `alias`, `endpoint`, `status` and `response_cache`. ([#1234](https://github.com/logicplanes/kaeso/pull/1234), [#1344](https://github.com/logicplanes/kaeso/pull/1344))
- The log inspector links to the model, alias, key and sender it names and filters the list by each; a logged request in the Anthropic, Chat Completions, Responses or Gemini format opens in the Playground with its settings and last message, a catalogue model opens there from its sheet, and key, member, service account and model sheets open their requests and audit history. ([#1227](https://github.com/logicplanes/kaeso/pull/1227), [#1228](https://github.com/logicplanes/kaeso/pull/1228), [#1229](https://github.com/logicplanes/kaeso/pull/1229))
- The Kaeso plugin asks for the install's MCP address when it is installed in Claude Code, and for Claude on the web, desktop and mobile and for Cowork, Account › Agents has an Add to Claude button, and the plugin's skill a link, that opens Claude's custom connector form with the install's MCP address filled in. ([#1006](https://github.com/logicplanes/kaeso/pull/1006))
- Decision answers line their bars up under each question without repeating the answer, and the request log lists each question with what its answers mean. ([#1004](https://github.com/logicplanes/kaeso/pull/1004))

#### UI library

- The UI library gains `ProbabilityBar`, `DecisionResponse` and `QuestionEditor`. ([#976](https://github.com/logicplanes/kaeso/pull/976))

#### Self-hosting

- Kaeso installs on Kubernetes with a Helm chart that each release publishes; it runs the gateway and console hardened as Compose does, migrates once in a Helm hook, and offers an Ingress or HTTPRoute, a PodDisruptionBudget, an optional ServiceMonitor and bundled single stores for trying it out, and the new setting `updates.installed_with` makes the console's Updates page show the Helm update command on such an install. ([#1232](https://github.com/logicplanes/kaeso/pull/1232))
- `kaeso healthcheck --ready` asks `/readyz` from inside the gateway's container, prints its answer and exits 0 only on a 200, for platforms whose readiness check runs a command; plain `healthcheck` stays on `/healthz`. ([#1205](https://github.com/logicplanes/kaeso/pull/1205))
- Operators can print the accounts with `kaeso user list`, check the settings with `kaeso config check`, send a test email with `kaeso mail test` and fetch model data with `kaeso kpmr sync`; Sync now on the System page does the same through `POST /instance/kpmr/sync`. ([#1310](https://github.com/logicplanes/kaeso/pull/1310), [#1319](https://github.com/logicplanes/kaeso/pull/1319))

### Changed

- An install takes less memory, CPU and disk: ClickHouse writes only the diagnostics an operator reads, request bodies are compressed in 16–32 MiB blocks so agent sessions are stored several times smaller, and the gateway allocates with mimalloc without transparent huge pages. ([#1217](https://github.com/logicplanes/kaeso/pull/1217))
- Kaeso Vanguard brings the console, docs, UI library and KPMR into the design of the redesigned kaeso.app, with cut plates, hairline structure and flat surfaces; no prop, export or variant key was removed or renamed. ([#1252](https://github.com/logicplanes/kaeso/pull/1252))
- Rust dependencies are updated, among them `toml` 1.2.0, `sigstore` 0.15.0, `resvg` 0.50.0, `redis`, `jiff`, `flate2`, `uuid` and `rustls-pki-types`. ([#926](https://github.com/logicplanes/kaeso/pull/926), [#927](https://github.com/logicplanes/kaeso/pull/927), [#987](https://github.com/logicplanes/kaeso/pull/987), [#988](https://github.com/logicplanes/kaeso/pull/988), [#1002](https://github.com/logicplanes/kaeso/pull/1002), [#1399](https://github.com/logicplanes/kaeso/pull/1399), [#1400](https://github.com/logicplanes/kaeso/pull/1400))
- JavaScript dependencies are updated across the console, the documentation, the UI library and the MCP view packages. ([#929](https://github.com/logicplanes/kaeso/pull/929), [#1007](https://github.com/logicplanes/kaeso/pull/1007), [#1345](https://github.com/logicplanes/kaeso/pull/1345), [#1398](https://github.com/logicplanes/kaeso/pull/1398))

#### Gateway

- The gateway stops at startup when `kpmr.interval` is below 5 minutes, when `mcp_servers.sync_interval` is below a minute, or when `smtp.user` is set without `smtp.password`, where 0.6.0 accepted the first two and sent email without authentication; an empty password counts as unset, and an empty `KAESO_CONFIG` now counts as unset instead of stopping the gateway. ([#1120](https://github.com/logicplanes/kaeso/pull/1120), [#1121](https://github.com/logicplanes/kaeso/pull/1121))
- A request after a pause no longer waits for the database or an account renewal: caches stay warm while they are used, ChatGPT and Grok accounts are renewed ahead of time by a new `account_renewal` job, bodies are checked and decoded in fewer passes, and a fallback's `overhead_us` now leaves out the failed steps' wait for their providers. ([#1216](https://github.com/logicplanes/kaeso/pull/1216))
- `@modelcontextprotocol/ext-apps` is updated from 1.7.5 to 2.0.4 for the usage view the gateway serves. ([#930](https://github.com/logicplanes/kaeso/pull/930))
- A fresh install starts with KPMR's model data as of 20 November 2026, 08:44 UTC: 2,934 models from the 50 providers Kaeso calls, with no model removed or newly deprecated. ([#1393](https://github.com/logicplanes/kaeso/pull/1393))

#### KPP

- Large OpenAI Responses requests, such as a coding agent's resent conversation, decode in about three quarters of the time; a 3 MB body decoded in 10.2–10.7 ms against 13.2–14.2 ms before. ([#1249](https://github.com/logicplanes/kaeso/pull/1249))

#### UI library

- `astro` is updated to 7.4.7. ([#991](https://github.com/logicplanes/kaeso/pull/991))

#### Self-hosting

- Docker image tags are updated across the base images and deployment files, and the `hashicorp/google` OpenTofu provider of the GCP templates moves from 6.50.0 to 8.11.0. ([#923](https://github.com/logicplanes/kaeso/pull/923), [#985](https://github.com/logicplanes/kaeso/pull/985), [#986](https://github.com/logicplanes/kaeso/pull/986), [#1301](https://github.com/logicplanes/kaeso/pull/1301), [#1302](https://github.com/logicplanes/kaeso/pull/1302), [#1354](https://github.com/logicplanes/kaeso/pull/1354), [#1395](https://github.com/logicplanes/kaeso/pull/1395), [#1396](https://github.com/logicplanes/kaeso/pull/1396))
- An update from the console or the update window that changes `compose.yaml`, as every update from 0.6.0 does, first checks that the new gateway takes the install's settings; when it would refuse one at startup, the update stops before switching anything, the running release keeps serving, `compose.yaml` is put back and the update's detail names the setting, and the installer's `--update` does the same check. ([#1407](https://github.com/logicplanes/kaeso/pull/1407))

### Fixed

- Pages that render Kaeso UI on a server hydrate without an error when a table shows dates or relative times, a chart highlights a day, or a list starts long or with rows selected. ([#931](https://github.com/logicplanes/kaeso/pull/931))
- UI library formatters follow each page's language on a server through new `useFormatters()` and `createFormatters`; `StatusCode` shows a focus ring, wrapped `CodeBlock` lines break only at spaces, and dark-theme provider marks stay legible. ([#960](https://github.com/logicplanes/kaeso/pull/960))
- TypeSafe's image refusals (wrong format, too small, too large) are one sentence each, so the Playground shows their reason. ([#978](https://github.com/logicplanes/kaeso/pull/978))
- A lazily loaded component asks for its code only at a fresh address after a download fails in Safari or Firefox. ([#1010](https://github.com/logicplanes/kaeso/pull/1010))
- Lowering the install's maximum log retention brings organizations above it down to it, and entries logged before a retention was shortened expire by the shorter retention. ([#1268](https://github.com/logicplanes/kaeso/pull/1268), [#1286](https://github.com/logicplanes/kaeso/pull/1286))
- Emails work in more cases: a failed run of the monthly cost report or weekly summary is retried a minute later instead of skipping the month or week, with several gateways every emailed setup link works until setup is done, budgets with the period `total` send their alert emails, and unsubscribe links in emails sent before a master-key rotation keep working while the old key is configured. ([#1282](https://github.com/logicplanes/kaeso/pull/1282), [#1283](https://github.com/logicplanes/kaeso/pull/1283), [#1289](https://github.com/logicplanes/kaeso/pull/1289), [#1296](https://github.com/logicplanes/kaeso/pull/1296))
- Reading one of your own keys needs only `account.keys.view`, as listing them does. ([#1278](https://github.com/logicplanes/kaeso/pull/1278))
- SSO group rules match Microsoft Entra ID directory roles for users whose groups are read from Microsoft Graph. ([#1343](https://github.com/logicplanes/kaeso/pull/1343))
- A finished video or image generation shows the tags, client app, alias, model line and paying key of the request that started it in the request log and usage, so filtering by them counts its cost. ([#1421](https://github.com/logicplanes/kaeso/pull/1421))

#### Gateway

- Gemini apps reach Kaeso under `/v1` as well as `/v1beta`, so google-genai 3 works with its defaults, and `GET /v1/models`, `GET /v1/models/{model}` and `POST /v1/decisions` answer in Gemini's format when the request carries `x-goog-api-key` or `?key=` and no `Authorization` header. ([#971](https://github.com/logicplanes/kaeso/pull/971))
- Browser apps can send `Cache-Control` to the response cache; CORS preflights allow it. ([#1113](https://github.com/logicplanes/kaeso/pull/1113))
- Web searches that Anthropic and OpenAI bill per call are part of a request's cost from a `search` unit price in the catalogue; searches without a price log the cost as partly unknown. ([#1206](https://github.com/logicplanes/kaeso/pull/1206))
- Kaeso's own MCP server speaks protocol 2026-07-28, so newer clients connect without a failed first request: `/mcp` answers `server/discover`, `resources/read` carries `ttlMs` and `cacheScope`, an unknown resource answers `-32602`, and MCP Apps is declared as an extension. ([#1239](https://github.com/logicplanes/kaeso/pull/1239), [#1250](https://github.com/logicplanes/kaeso/pull/1250))
- A budget counter rebuilt while a request finishes counts that request exactly once. ([#1251](https://github.com/logicplanes/kaeso/pull/1251))
- Costs are billed more exactly: cached tokens of a model without a cache price cost its input price instead of nothing, OpenAI's 12-hour prompt-cache writes cost their 12-hour rate, and reasoning tokens cost the catalogue's reasoning price when it lists one. ([#1253](https://github.com/logicplanes/kaeso/pull/1253), [#1276](https://github.com/logicplanes/kaeso/pull/1276), [#1281](https://github.com/logicplanes/kaeso/pull/1281))
- Thinking and sampling settings match what models accept: DeepSeek models turn thinking off when an app turns it off, Claude Opus 4.7 and later leave out `top_p` and `top_k` as they do a temperature, and a thinking budget reaches Claude models that refuse budgets as adaptive thinking, each change named in `kaeso-adapted` or `kaeso-left-out`. ([#1258](https://github.com/logicplanes/kaeso/pull/1258), [#1383](https://github.com/logicplanes/kaeso/pull/1383), [#1385](https://github.com/logicplanes/kaeso/pull/1385))
- Gemini and OpenAI Images no longer count cached image and audio tokens again as uncached input. ([#1261](https://github.com/logicplanes/kaeso/pull/1261), [#1277](https://github.com/logicplanes/kaeso/pull/1277))
- Google's 403 for a file the request names reaches the app as Google's answer instead of a refused key, and Google's 402 that prepaid credits are depleted reaches apps as a billing refusal instead of a rate limit to retry. ([#1262](https://github.com/logicplanes/kaeso/pull/1262), [#1388](https://github.com/logicplanes/kaeso/pull/1388))
- Gemini apps get an object in `functionCall.args` when another format's model writes other tool arguments, and a streamed Gemini reply whose prompt Google blocks ends with a content-filter stop instead of a server error. ([#1263](https://github.com/logicplanes/kaeso/pull/1263), [#1264](https://github.com/logicplanes/kaeso/pull/1264))
- Request logs are written again after a ClickHouse migration instead of failing until the gateway restarts, and `/readyz` reports degraded while writes fail. ([#1267](https://github.com/logicplanes/kaeso/pull/1267))
- The MCP server no longer lists the Playground's tools, which always refused agents, the MCP usage view says 1 request for a row with one request, and agents that follow OAuth 2.1 finish signing in without sending `redirect_uri` to the token endpoint. ([#1269](https://github.com/logicplanes/kaeso/pull/1269), [#1270](https://github.com/logicplanes/kaeso/pull/1270), [#1275](https://github.com/logicplanes/kaeso/pull/1275))
- A model request for a provider with no key in the project answers 502 like a refused key, not 400, and a provider's 404 about a file the request names no longer holds an alias route's model for 5 minutes. ([#1272](https://github.com/logicplanes/kaeso/pull/1272), [#1273](https://github.com/logicplanes/kaeso/pull/1273))
- Audit log, member, user and usage filters with a NUL character answer 400 naming the filter instead of 500 or 503. ([#1274](https://github.com/logicplanes/kaeso/pull/1274))
- A streamed reply that fails before any output falls back to the alias's next step, and a direct request answers with the error's status instead of a 200 stream with an error event, including an OpenAI Responses stream that sends a bare `error` event and ends. ([#1279](https://github.com/logicplanes/kaeso/pull/1279), [#1378](https://github.com/logicplanes/kaeso/pull/1378))
- A ChatGPT account at its plan's usage limit keeps every model of the account out of routes for at least 5 minutes, or as long as the provider says, up to an hour. ([#1280](https://github.com/logicplanes/kaeso/pull/1280))
- The usage timeline counts a finished video or ElevenLabs image once and without a 0 ms request. ([#1288](https://github.com/logicplanes/kaeso/pull/1288))
- Groq json and text transcriptions are priced by Groq's own length, and audio sent as a link shows an unknown cost instead of $0. ([#1291](https://github.com/logicplanes/kaeso/pull/1291))
- A request body over the size limit gets Kaeso's 413 in the app's format behind a proxy such as Traefik instead of the proxy's 502, and so does an answer Kaeso sends before it has read a large body, such as for an invalid key, a wrong method or a body over the MCP limit; HTTP/2 is left alone, and a client that sends the body without waiting for `100 Continue` can still get the proxy's 502. ([#1387](https://github.com/logicplanes/kaeso/pull/1387), [#1409](https://github.com/logicplanes/kaeso/pull/1409))
- The request log shows logged JSON with its keys in the order the app sent them, so a decision's answers sit under their own questions and options. ([#1000](https://github.com/logicplanes/kaeso/pull/1000))
- The README names every built-in provider, and a test keeps the list in step. ([#1122](https://github.com/logicplanes/kaeso/pull/1122))
- `kaeso instance admin-sso` and `kaeso sso verify-domain` send the email the same change sends from the console. ([#1257](https://github.com/logicplanes/kaeso/pull/1257))

#### KPP

- Gemini no longer bills cached image and audio tokens again as uncached input. ([#994](https://github.com/logicplanes/kaeso/pull/994))
- A Gemini token count with a field another format lacks is refused under the name the app sent. ([#1112](https://github.com/logicplanes/kaeso/pull/1112))
- OpenAI Videos' checked decoder refuses the request kinds its plain decoder refuses. ([#1123](https://github.com/logicplanes/kaeso/pull/1123))
- A DashScope or Gemini Interactions video job with an out-of-range time reads it as no time instead of panicking. ([#1298](https://github.com/logicplanes/kaeso/pull/1298))
- An image's `detail` reaches the other OpenAI format: Chat's `image_url.detail` becomes Responses' `detail` and back. ([#1265](https://github.com/logicplanes/kaeso/pull/1265))
- System One refuses a score level of null as it comes in instead of accepting a request it can't send, and OpenAI's Decisions API confidence follows TypeSafe's choice and score formulas. ([#1287](https://github.com/logicplanes/kaeso/pull/1287))

#### Console

- The request log's format filters list every format Kaeso logs, from the list they accept. ([#1221](https://github.com/logicplanes/kaeso/pull/1221))
- The Playground keeps models whose id starts with `~` or `@`, such as OpenRouter's `~…-latest` and Cloudflare's `@cf/…` models. ([#1114](https://github.com/logicplanes/kaeso/pull/1114))
- Clearing a project's response cache shows its success message instead of reporting an empty answer. ([#1256](https://github.com/logicplanes/kaeso/pull/1256))
- The month forecast takes the last seven days' pace in the month's first week too. ([#1271](https://github.com/logicplanes/kaeso/pull/1271))
- Analytics' links to the request log open the UTC days Analytics counted. ([#1299](https://github.com/logicplanes/kaeso/pull/1299))
- Updating to a release that is no longer the newest shows the newer one on Instance › Updates instead of asking for a check the console can't do. ([#1297](https://github.com/logicplanes/kaeso/pull/1297))
- The key expiry picker offers no day whose start in UTC has passed, and a refused date names `expires_on`. ([#1259](https://github.com/logicplanes/kaeso/pull/1259))
- Guardrails has its own icon in the settings navigation instead of Security's. ([#1367](https://github.com/logicplanes/kaeso/pull/1367))
- Organization pages and settings fit their content at every width and language: the SCIM address shows once, the agent preset fits a phone, webhook URLs and MCP handles end in an ellipsis, and role descriptions get a text area. ([#1368](https://github.com/logicplanes/kaeso/pull/1368))
- Owners and admins who reach a project through their organization role, not as members, can choose which models their keys may call from a key's sheet, project pages name people from the organization who aren't members of the project instead of showing their user id, and a tool's sheet no longer sets its MCP server's name in a code font. ([#1413](https://github.com/logicplanes/kaeso/pull/1413), [#1415](https://github.com/logicplanes/kaeso/pull/1415), [#1417](https://github.com/logicplanes/kaeso/pull/1417))
- Project pages fit and line up at every width and language: the alias editor keeps Save on a phone, header actions wrap, tables, dialogs and sheets fit phones and tablets, values end on their column's edge, and touch targets are finger-sized. ([#1373](https://github.com/logicplanes/kaeso/pull/1373), [#1386](https://github.com/logicplanes/kaeso/pull/1386), [#1397](https://github.com/logicplanes/kaeso/pull/1397))
- Analytics fits phones and tablets: charts answer a tap, grouping is a menu on a phone, Requests stays beside the cost, and the custom period's dates show whole. ([#1401](https://github.com/logicplanes/kaeso/pull/1401))
- Organization, account and instance settings fit phones and tablets and line up at every width and language: Providers no longer scrolls sideways, sheet actions stay in reach, popups, filters and tables stay on screen, and switches and section actions keep their place. ([#1375](https://github.com/logicplanes/kaeso/pull/1375), [#1382](https://github.com/logicplanes/kaeso/pull/1382), [#1384](https://github.com/logicplanes/kaeso/pull/1384), [#1402](https://github.com/logicplanes/kaeso/pull/1402), [#1414](https://github.com/logicplanes/kaeso/pull/1414))
- Sign-in, invitations, shared links and the shell fit long addresses and names on a phone: the console no longer scrolls sideways, phone navigation gives way to dialogs, and the links under sign-in forms are big enough to tap. ([#1374](https://github.com/logicplanes/kaeso/pull/1374), [#1391](https://github.com/logicplanes/kaeso/pull/1391), [#1403](https://github.com/logicplanes/kaeso/pull/1403))
- Empty states line up with the page and take a smaller title, limits with large amounts fit their row, and the guardrail rules' sample text is a full text area again. ([#1369](https://github.com/logicplanes/kaeso/pull/1369), [#1370](https://github.com/logicplanes/kaeso/pull/1370), [#1371](https://github.com/logicplanes/kaeso/pull/1371))
- In the request logs, Tab always reaches the filters after the Models and Tools switch, and switching with the arrow keys keeps the focus on the switch. ([#1410](https://github.com/logicplanes/kaeso/pull/1410))
- Bar charts and chart tooltips set names such as `gpt-5-mini` in proportional figures, page header tabs stay whole beside a long title, and a word alone on a line of wrapped code stays whole. ([#1418](https://github.com/logicplanes/kaeso/pull/1418), [#1419](https://github.com/logicplanes/kaeso/pull/1419), [#1422](https://github.com/logicplanes/kaeso/pull/1422))

#### UI library

- Stat tiles that load their numbers show them at full size on phones instead of the smallest size. ([#1406](https://github.com/logicplanes/kaeso/pull/1406))
- Tables whose rows have a right-click menu take one Tab stop instead of one per row, and screen readers no longer meet focus stops between the rows. ([#1408](https://github.com/logicplanes/kaeso/pull/1408))
- On touch screens, the model and provider pickers answer a finger-sized tap around them, like every select. ([#1412](https://github.com/logicplanes/kaeso/pull/1412))
- Long tables and lists such as the request logs stay where you scrolled when the next page of rows loads, instead of jumping back near the top. ([#1416](https://github.com/logicplanes/kaeso/pull/1416))

#### Documentation

- The Platform API page and the tool-call route no longer say the Playground runs tools, the refusal for a caller without a person says who may call tools, and the configuration page says `updates.check` is read on every check and that background jobs can hold up to 11 connections outside the pool. ([#1115](https://github.com/logicplanes/kaeso/pull/1115), [#1119](https://github.com/logicplanes/kaeso/pull/1119))
- The documentation describes what is new in 0.7.0 and what to check before upgrading to it, and its tables fit a phone. ([#1392](https://github.com/logicplanes/kaeso/pull/1392))
- The KPP docs record that OpenAI's Decisions API confidence follows TypeSafe's choice and score formulas. ([#1338](https://github.com/logicplanes/kaeso/pull/1338))
- Supported providers names the regional endpoints of QwenCloud, xAI and ElevenLabs, and the configuration page says a provider pointed at another region keeps its default region's prices. ([#1358](https://github.com/logicplanes/kaeso/pull/1358), [#1359](https://github.com/logicplanes/kaeso/pull/1359))

#### Self-hosting

- With `--domain :80` the installer writes `KAESO_PUBLIC_URL` and `KAESO_SMTP_FROM` for a port, from the new `--public-url` or, without it, a local address with the port, so the install it writes starts, and it repairs an install it wrote before. ([#1266](https://github.com/logicplanes/kaeso/pull/1266))
- An installer update that the new release refuses leaves `compose.yaml.previous` as it was, instead of a copy of the running `compose.yaml`. ([#1420](https://github.com/logicplanes/kaeso/pull/1420))

### Security

- A key with platform access can no longer widen its own model list, Tools list or limits, or leave another key looser than itself; such changes are refused with 403 `permission_denied` and need a console session. ([#920](https://github.com/logicplanes/kaeso/pull/920))

#### Gateway

- Email goes out through lettre 0.11.24, which fixes six SMTP advisories, RUSTSEC-2026-0560 to RUSTSEC-2026-0565, among them replies a man-in-the-middle could inject after STARTTLS. ([#1346](https://github.com/logicplanes/kaeso/pull/1346))

## [0.6.0] - 2026-11-10

This release makes Kaeso one gateway for every kind of model, not only chat: images, video, speech, transcripts, music and sound effects, Gemini-format apps, thirteen new built-in providers, alias routes with fallbacks and splits, and an MCP portal per project. The updater now installs releases that change `compose.yaml`. These notes cover everything since the last stable release, the release candidates included. Read the breaking changes before you upgrade: installs that update from the console need a one-time installer run, and installs behind their own reverse proxy need new routes.

- **Breaking:** An install of any earlier release, the release candidates included, has an updater that speaks protocol 1, so Instance › Updates calls it outdated: run the installer once with `--update` in the install's folder, and Update in the console works again from then on. The installer replaces `compose.yaml` only when its hash matches the release's, keeps the old file and turns the updater on if it was off; the Upgrades page of the documentation has the command. ([#769](https://github.com/logicplanes/kaeso/pull/769), [#780](https://github.com/logicplanes/kaeso/pull/780))
- **Breaking:** A reverse proxy of your own in front of Kaeso must also send `/v1beta/` (the Gemini API, with response buffering off) and `/v2/` (ElevenLabs' voice listing) to the gateway, and pass WebSocket upgrades on for ElevenLabs' realtime sessions. The bundled Caddy and the platform templates already do; the Domains and TLS page lists every path. ([#829](https://github.com/logicplanes/kaeso/pull/829), [#834](https://github.com/logicplanes/kaeso/pull/834))
- **Breaking:** Projects in an organization are all alike: there is no default project, Kaeso opens on the organization's overview, and new members join only the projects their invitation names. ([#647](https://github.com/logicplanes/kaeso/pull/647))
- **Breaking:** Kaeso no longer reads the `models_dev` settings: rename a `[models_dev]` section to `[kpmr]` and `KAESO_MODELS_DEV_SYNC` to `KAESO_KPMR_SYNC` before you upgrade, because a leftover `[models_dev]` section stops the gateway. ([#710](https://github.com/logicplanes/kaeso/pull/710))
- **Breaking:** The request log keeps short timings in microseconds, so the Platform API and the CSV export rename `request_upload_ms`, `overhead_ms` and `stream_progress.processing_ms` to `request_upload_us`, `overhead_us` and `stream_progress.processing_us`, and the CSV's `stream_processing_ms` to `stream_processing_us`, with no alias for the old names. Code that reads them divides by 1,000 for milliseconds; `duration_ms`, `ttfb_ms` and `stream_progress.first_byte_ms` stay in milliseconds. ([#868](https://github.com/logicplanes/kaeso/pull/868))
- **Breaking:** The UI library exports only its documented components and folds many of them into variants: aliases and internal parts are no longer public, StatusDot is now Status, and IconButton, SearchInput, SensitiveInput, FilterToggle, Gauge, ParameterPopover, DeleteResource, PromptSuggestions and the components that only wrapped another one are removed; ResponseMetrics no longer takes `reasoning`. ([#664](https://github.com/logicplanes/kaeso/pull/664), [#665](https://github.com/logicplanes/kaeso/pull/665), [#666](https://github.com/logicplanes/kaeso/pull/666), [#667](https://github.com/logicplanes/kaeso/pull/667), [#668](https://github.com/logicplanes/kaeso/pull/668), [#669](https://github.com/logicplanes/kaeso/pull/669), [#672](https://github.com/logicplanes/kaeso/pull/672), [#760](https://github.com/logicplanes/kaeso/pull/760), [#893](https://github.com/logicplanes/kaeso/pull/893))
- **Breaking:** In `kaeso-kpp`, `Base64Source::data` holds the decoded bytes as `bytes::Bytes` instead of base64 text, so code that builds or reads media sources changes; KPP's JSON form is unchanged. ([#849](https://github.com/logicplanes/kaeso/pull/849))

**Contributors:** @dvnold

**Full changes:** [v0.5.6...v0.6.0](https://github.com/logicplanes/kaeso/compare/v0.5.6...v0.6.0)

### Added

- Aliases route requests: fallbacks, conditions and weighted splits by request, caller or header, built in a full-page route editor with templates and a Test tab that sends a request through the draft and colors each step by its answer. A request's trace shows the path it took, and the `kaeso-route` header names every step it tried. ([#649](https://github.com/logicplanes/kaeso/pull/649), [#650](https://github.com/logicplanes/kaeso/pull/650))
- Every project has an MCP portal at `/mcp/{project}` that serves its enabled tools to MCP clients, through an API key with the `tools` ability or a client that signs in with a Client ID Metadata Document and the person's consent. Portal tokens work only at their own portal, disconnecting a client revokes its tokens at once, and held, switched-off or denied tools are refused. ([#690](https://github.com/logicplanes/kaeso/pull/690), [#691](https://github.com/logicplanes/kaeso/pull/691))
- Organizations connect remote MCP servers over Streamable HTTP, signed in with a sealed secret header or OAuth with PKCE, and Kaeso reads and writes MCP messages of every protocol version from `2025-03-26` to `2026-07-28`. Private networks are reached only when `mcp_servers.allowed_networks` lists them, and secrets and tokens are sealed by the master key. ([#682](https://github.com/logicplanes/kaeso/pull/682), [#683](https://github.com/logicplanes/kaeso/pull/683), [#686](https://github.com/logicplanes/kaeso/pull/686), [#687](https://github.com/logicplanes/kaeso/pull/687))
- Kaeso keeps each MCP tool's definition and syncs it on `mcp_servers.sync_interval`; with the default `hold` policy a changed tool is hidden and refused until someone approves the new definition, `accept` approves changes on its own, and rejecting a tool switches it off in every project. ([#688](https://github.com/logicplanes/kaeso/pull/688))
- New `mcp_servers.*` and `tools.*` rights, in every role and agent preset, govern server management, tool review, access and use. The Platform API manages MCP servers, project tools, per-principal access and connected portal clients, with an audit entry for every change, and its Playground routes call a project's tool with `POST …/tools/{tool}/call` under the portal's approval, access and rate rules. ([#685](https://github.com/logicplanes/kaeso/pull/685), [#689](https://github.com/logicplanes/kaeso/pull/689), [#696](https://github.com/logicplanes/kaeso/pull/696))
- Organization › MCP servers adds servers, probes their address, signs in and reviews definition changes with a diff. Project › Tools turns servers and tools on, one by one or a whole server at once, sets who may call them, connects or disconnects clients and sorts servers by name, calls, last use or tools on, and the consent page sums up a client's tools per server. ([#693](https://github.com/logicplanes/kaeso/pull/693), [#694](https://github.com/logicplanes/kaeso/pull/694), [#738](https://github.com/logicplanes/kaeso/pull/738), [#745](https://github.com/logicplanes/kaeso/pull/745))
- Servers that need a personal account work through Account › Connections: each person connects their own, the server's sync uses the latest working connection, and leaving an organization removes that person's connections and portal grants. ([#695](https://github.com/logicplanes/kaeso/pull/695))
- Tool calls appear in the request logs, usage and the project overview, and a `tool_call_rate` limit caps them per sliding minute for a project, member or key. The Tools tab of the request logs has live updates, every filter the Models tab has and an export to CSV or JSON Lines with each call's arguments and results. ([#692](https://github.com/logicplanes/kaeso/pull/692), [#844](https://github.com/logicplanes/kaeso/pull/844), [#870](https://github.com/logicplanes/kaeso/pull/870))
- Kaeso emails the people responsible when something changes in an instance, organization, project or portal. Account › Notifications offers now, daily or off for each email a person's rights allow, a switch for the weekly summary and the monthly cost report, a mute per organization, a test email and a signed unsubscribe link, while security emails stay on. ([#699](https://github.com/logicplanes/kaeso/pull/699), [#700](https://github.com/logicplanes/kaeso/pull/700), [#746](https://github.com/logicplanes/kaeso/pull/746))
- Every email names its organization and project, alerts name the provider, key, budget and answer behind them, announcements open with a cover and reports with their figures and tables, and the footer names the right a person holds as the console does. ([#756](https://github.com/logicplanes/kaeso/pull/756), [#761](https://github.com/logicplanes/kaeso/pull/761), [#764](https://github.com/logicplanes/kaeso/pull/764))
- An install can run as a public, read-only demo: `KAESO_AUTH_DEMO_USER`, under the gateway's environment in `compose.override.yaml`, signs every visitor in as one user and refuses every change. Every console page then says it is read-only with sample data, each visitor sees only their own session, and `models/offered` is refused before any provider is asked. ([#670](https://github.com/logicplanes/kaeso/pull/670), [#718](https://github.com/logicplanes/kaeso/pull/718), [#719](https://github.com/logicplanes/kaeso/pull/719))
- Star on GitHub links to Kaeso's repository from the documentation's sidebar and from Instance › Updates, with the star count once it reaches 100. ([#675](https://github.com/logicplanes/kaeso/pull/675))

#### Gateway

- Apps generate and edit images through OpenAI's Images API, with uploads and streamed partial images, on OpenAI, SpaceX, Google, OpenRouter, Vercel, Together AI, QwenCloud, Zhipu AI, MiniMax and ElevenLabs models, including QwenCloud's Wan and Z-Image models and ElevenLabs' GPT Image, Gemini and Seedream models. Keys, aliases, limits, budgets, logs and costs work as for every other model request. ([#799](https://github.com/logicplanes/kaeso/pull/799), [#801](https://github.com/logicplanes/kaeso/pull/801), [#835](https://github.com/logicplanes/kaeso/pull/835), [#859](https://github.com/logicplanes/kaeso/pull/859))
- Apps make speech and transcribe or translate audio through OpenAI's Audio API on every built-in provider that offers it, with speech streamed as events when asked, and sound effects reach QwenCloud's Qwen-Audio-TTS-Next. ([#806](https://github.com/logicplanes/kaeso/pull/806), [#807](https://github.com/logicplanes/kaeso/pull/807), [#857](https://github.com/logicplanes/kaeso/pull/857))
- Apps make videos through OpenAI's Videos API on SpaceX, Google AI Studio, Gemini Enterprise Agent Platform, MiniMax, Zhipu AI, OpenRouter, Together AI, QwenCloud and ElevenLabs. Kaeso keeps each job under an id of its own, asks the provider while it runs, streams the finished file and bills the job once, when it ends. ([#815](https://github.com/logicplanes/kaeso/pull/815), [#816](https://github.com/logicplanes/kaeso/pull/816), [#818](https://github.com/logicplanes/kaeso/pull/818), [#822](https://github.com/logicplanes/kaeso/pull/822))
- QwenCloud's image, speech, transcription and video models that answer only on DashScope are reached in DashScope's own API, with images and audio fetched from its result links. ([#820](https://github.com/logicplanes/kaeso/pull/820), [#821](https://github.com/logicplanes/kaeso/pull/821))
- Apps send audio and video to every provider that takes them, from any API format, Chat and Gemini apps get audio replies from each other's models, and images that Gemini models make reach Gemini apps. A format or provider with no place for them refuses before anything is sent. ([#791](https://github.com/logicplanes/kaeso/pull/791), [#794](https://github.com/logicplanes/kaeso/pull/794))
- Gemini-format apps, such as the google-genai SDKs or plain Gemini REST calls, use Kaeso as their base URL under `/v1beta/` and call any model of the project, with streams, thinking, tool calls, token counts, embeddings and model listings. ([#783](https://github.com/logicplanes/kaeso/pull/783), [#787](https://github.com/logicplanes/kaeso/pull/787))
- Zhipu AI's GLM platform (`zai`) and MiniMax are built-in providers: add a key and call GLM and MiniMax-M3 models from any app format. Fields MiniMax documents but ignores are refused before sending instead of dropped silently. ([#781](https://github.com/logicplanes/kaeso/pull/781), [#782](https://github.com/logicplanes/kaeso/pull/782))
- Google AI Studio and Gemini Enterprise Agent Platform are built-in providers. AI Studio takes an API key; Agent Platform takes an express mode API key or a service account key, which also reaches its Claude, partner and open models. Kaeso calls Gemini in its own format, so thought signatures survive tool loops in every app format. ([#786](https://github.com/logicplanes/kaeso/pull/786), [#789](https://github.com/logicplanes/kaeso/pull/789), [#790](https://github.com/logicplanes/kaeso/pull/790))
- ElevenLabs is a built-in provider. OpenAI-format apps reach its text to speech and Scribe through the Audio API, and apps built with the official ElevenLabs SDKs call its speech, voice changer, sound effects, music, transcription and image endpoints with a Kaeso key and open its realtime speech and transcription sessions, with Kaeso's limits, logs and costs. ([#808](https://github.com/logicplanes/kaeso/pull/808), [#837](https://github.com/logicplanes/kaeso/pull/837), [#901](https://github.com/logicplanes/kaeso/pull/901))
- Fireworks AI, Nebius Token Factory, SambaNova and Scaleway are built-in providers: add a key and call their models from any app format, with embeddings where they offer them and Scaleway's transcriptions. ([#871](https://github.com/logicplanes/kaeso/pull/871), [#872](https://github.com/logicplanes/kaeso/pull/872), [#873](https://github.com/logicplanes/kaeso/pull/873), [#874](https://github.com/logicplanes/kaeso/pull/874))
- Hugging Face Inference Providers, NVIDIA's hosted NIM API, Baseten and SiliconFlow are built-in providers: add a key and call their models from every app format, with NVIDIA's and SiliconFlow's embeddings and SiliconFlow's speech and transcriptions. ([#896](https://github.com/logicplanes/kaeso/pull/896), [#897](https://github.com/logicplanes/kaeso/pull/897), [#898](https://github.com/logicplanes/kaeso/pull/898), [#899](https://github.com/logicplanes/kaeso/pull/899))
- Custom providers name the server software they run, one of fifteen such as vLLM, SGLang, Ollama, LM Studio, llama.cpp, LocalAI, Text Generation Inference, NVIDIA NIM or Docker Model Runner, so Kaeso sends each one what it expects. Models added from such a provider start with the context window the server lists and prices of 0; a provider with no named server software still gets no prices. ([#804](https://github.com/logicplanes/kaeso/pull/804), [#812](https://github.com/logicplanes/kaeso/pull/812))
- Custom providers serve OpenAI's images, speech, transcription and videos APIs once an admin turns each one on; a new provider for LocalAI, Xinference or vLLM starts with the APIs that software documents, and an API that is off is refused before sending. ([#838](https://github.com/logicplanes/kaeso/pull/838))
- Organizations and projects can keep the images, audio and files of logged requests, up to 10 MiB per request, with Keep media beside content logging, and the request inspector shows, plays and downloads them. It is off by default, and the organization's setting is the ceiling for its projects. ([#883](https://github.com/logicplanes/kaeso/pull/883))
- Usage and its timeline filter by model, provider, key, member, route and project, the timeline groups by them and reports latency, and the request log finds slow requests, so agents connected over MCP can analyse usage in depth. ([#763](https://github.com/logicplanes/kaeso/pull/763))
- Long prompts are billed at the model's long-context prices from KPMR, and a price override that sets a token price without its own tiers keeps one flat price for every prompt length. ([#798](https://github.com/logicplanes/kaeso/pull/798))

#### Console

- Overview pages become homes, with the release the install runs, activity, spend, projects, members, keys, MCP servers and recent changes, and a new Analytics page shows usage by the minute and hour, per project, model, key and member. It leads with the period's totals and one readable chart, then what drives usage, reliability, efficiency and spend. ([#762](https://github.com/logicplanes/kaeso/pull/762), [#886](https://github.com/logicplanes/kaeso/pull/886))
- The Playground tries every kind of model, side by side from one prompt: chat, images, speech, sound effects, music, transcription with recorded or attached audio, and video with progress and Cancel. Chat takes images and PDFs by attaching, dropping or pasting them, and the Platform API sends each of these requests for a member. ([#877](https://github.com/logicplanes/kaeso/pull/877), [#878](https://github.com/logicplanes/kaeso/pull/878), [#879](https://github.com/logicplanes/kaeso/pull/879))
- The console shows what media requests made, such as images, characters spoken and audio or video length, and calls a cost without a price Unknown instead of $0. ([#842](https://github.com/logicplanes/kaeso/pull/842), [#863](https://github.com/logicplanes/kaeso/pull/863))

#### UI library

- FlowCanvas and FlowWorkspace draw and edit routes as trees, with fallback chains, traced paths, badges and the answer of each tried step. ([#648](https://github.com/logicplanes/kaeso/pull/648))
- Custom providers that run vLLM, Ollama, LM Studio, llama.cpp, Text Generation Inference, NVIDIA NIM, Docker Model Runner, Xinference, SGLang, LMDeploy, LocalAI, MLX LM or Jan show that software's logo, and the server picker shows every name in full. ([#811](https://github.com/logicplanes/kaeso/pull/811), [#869](https://github.com/logicplanes/kaeso/pull/869))

#### Documentation

- A new APIs by provider page shows which model APIs reach each of the built-in providers, from chat and embeddings to images, speech, transcription, video, music and sound effects, and says why where one is refused. ([#840](https://github.com/logicplanes/kaeso/pull/840))
- The MCP portal has its own concept page, guides for servers, tools and client sign-in and a portal API reference, in English, German and Chinese. ([#697](https://github.com/logicplanes/kaeso/pull/697))
- The `bootstrap` script takes a fresh clone to a seeded development stack in one command and says how to fix what's missing, and the seed reads like a real organization's history. ([#720](https://github.com/logicplanes/kaeso/pull/720), [#768](https://github.com/logicplanes/kaeso/pull/768))

#### Self-hosting

- Kaeso installs with one installer command that downloads the newest release, writes its settings and master key and starts it. The installer starts a stopped Docker, checks the domain's DNS record and certificate, opens the setup link in your browser and turns the updater on, so Update in the console works from the first start. ([#662](https://github.com/logicplanes/kaeso/pull/662), [#765](https://github.com/logicplanes/kaeso/pull/765), [#767](https://github.com/logicplanes/kaeso/pull/767))
- The updater installs releases that change `compose.yaml` and then replaces itself and Caddy, so Update and automatic updates install every release but a new major version or one that changes `docker-proxy`; for those, the console shows the one installer command with `--update` that does it. ([#769](https://github.com/logicplanes/kaeso/pull/769), [#780](https://github.com/logicplanes/kaeso/pull/780), [#793](https://github.com/logicplanes/kaeso/pull/793))
- `GATEWAY_REPLICAS` runs several gateways behind Caddy in the Compose package, the updater replaces every replica, and a page says what gateways share. ([#727](https://github.com/logicplanes/kaeso/pull/727))
- The gateway connects to Valkey over TLS, with `KAESO_VALKEY_CA` for a server whose authority is private. ([#740](https://github.com/logicplanes/kaeso/pull/740))
- `KAESO_SETUP_EMAIL` emails a one-time setup link at every start until the first user exists, for installs without a shell; it needs SMTP and never writes the link to the logs. ([#723](https://github.com/logicplanes/kaeso/pull/723))
- The console image carries `kaeso-edge`, a public edge for platforms that terminate TLS themselves and run the gateway and console as private services. ([#724](https://github.com/logicplanes/kaeso/pull/724))
- Kaeso deploys from buttons in the README to Render, Railway, DigitalOcean, AWS, Google Cloud and Azure, and has templates and guides for Fly, Coolify, Dokploy and CapRover. Every template pins Kaeso's images to its release, the AWS templates are published with every release, the AWS quick server keeps its master key readable, and each guide says which paths were tested live. ([#725](https://github.com/logicplanes/kaeso/pull/725), [#741](https://github.com/logicplanes/kaeso/pull/741), [#751](https://github.com/logicplanes/kaeso/pull/751), [#752](https://github.com/logicplanes/kaeso/pull/752), [#754](https://github.com/logicplanes/kaeso/pull/754), [#814](https://github.com/logicplanes/kaeso/pull/814), [#819](https://github.com/logicplanes/kaeso/pull/819), [#885](https://github.com/logicplanes/kaeso/pull/885))

### Changed

- The Claude Code plugin adds only Kaeso's skill, which connects your install's MCP server when it isn't connected yet, so the plugin no longer asks for your install's address; the Cursor plugin keeps its MCP configuration in a folder of its own. ([#903](https://github.com/logicplanes/kaeso/pull/903))
- Dependencies are updated, among them `resvg` 0.49.0 and `ed25519-dalek` 3.0.0, with minor and patch updates of the Rust crates, the console, the documentation and the UI packages, and newer ClickHouse, Valkey, socket-proxy and distroless base images; the OSV scanner no longer ignores an advisory that matches nothing. ([#701](https://github.com/logicplanes/kaeso/pull/701), [#702](https://github.com/logicplanes/kaeso/pull/702), [#705](https://github.com/logicplanes/kaeso/pull/705), [#706](https://github.com/logicplanes/kaeso/pull/706), [#707](https://github.com/logicplanes/kaeso/pull/707), [#708](https://github.com/logicplanes/kaeso/pull/708), [#729](https://github.com/logicplanes/kaeso/pull/729))

#### Gateway

- Alias routes hold a step after a lasting failure, such as a refused key, an empty balance or a rate limit, and skip it while a later step is ready when the step's `fall_back_on` includes the reason; every gateway of the install shares which steps are held. A route with a single step no longer asks Valkey, and skipped steps show in routes, logs, exports and metrics. ([#717](https://github.com/logicplanes/kaeso/pull/717), [#722](https://github.com/logicplanes/kaeso/pull/722), [#890](https://github.com/logicplanes/kaeso/pull/890))
- Kaeso adapts what a model can't take instead of refusing the request: turning thinking off on a model that always reasons sends its lowest effort, an effort the model doesn't list becomes the nearest one it does, adaptive thinking becomes a thinking budget on Claude models without it, and a temperature a model can't take is left out, each named in `kaeso-adapted` or `kaeso-left-out`. An effort Kaeso doesn't know is still refused. ([#712](https://github.com/logicplanes/kaeso/pull/712), [#759](https://github.com/logicplanes/kaeso/pull/759))
- When a provider answers 403, apps hear that the provider key may not make this request, for example for this model, plan or region, instead of that the key was refused; a 401 keeps the refused-key message. Apps in another format get 404 not found for a model the provider retired with a 410, where Anthropic- and Gemini-format apps got a server error; the provider's own format still gets its 410, and the model turns Unavailable in the catalogue when the provider no longer lists it. ([#828](https://github.com/logicplanes/kaeso/pull/828), [#847](https://github.com/logicplanes/kaeso/pull/847))
- Request logs no longer keep the images, audio and files inside chat requests, replies and tool calls, and show each as its type and size instead; Keep media keeps them where an organization wants them. ([#882](https://github.com/logicplanes/kaeso/pull/882))
- Requests no longer queue on shared locks for request-log flushes, usage rows or request ids, carry a 12 KB future instead of 33.5 KB, load a cold project's settings, models and limits at the same time while the body arrives, and never wait for the database for provider credentials, which refresh in the background. ([#770](https://github.com/logicplanes/kaeso/pull/770), [#771](https://github.com/logicplanes/kaeso/pull/771), [#772](https://github.com/logicplanes/kaeso/pull/772), [#775](https://github.com/logicplanes/kaeso/pull/775), [#891](https://github.com/logicplanes/kaeso/pull/891), [#892](https://github.com/logicplanes/kaeso/pull/892))
- Media uploads are held once in memory, so a 25 MiB transcription upload raises the gateway's peak memory by twice its size instead of six times, and a chat request with a large inline image takes about 1.75 times its size instead of up to 7.8 times. ([#849](https://github.com/logicplanes/kaeso/pull/849), [#895](https://github.com/logicplanes/kaeso/pull/895))
- A fresh install starts with a newer KPMR snapshot of more than 1,400 models, including Claude Fable 5.2, Liquid LFM 3, long-context price tiers and the image, speech, transcription and video models of the providers Kaeso calls. ([#652](https://github.com/logicplanes/kaeso/pull/652), [#657](https://github.com/logicplanes/kaeso/pull/657), [#674](https://github.com/logicplanes/kaeso/pull/674), [#709](https://github.com/logicplanes/kaeso/pull/709), [#737](https://github.com/logicplanes/kaeso/pull/737), [#748](https://github.com/logicplanes/kaeso/pull/748), [#755](https://github.com/logicplanes/kaeso/pull/755), [#800](https://github.com/logicplanes/kaeso/pull/800), [#825](https://github.com/logicplanes/kaeso/pull/825), [#858](https://github.com/logicplanes/kaeso/pull/858), [#900](https://github.com/logicplanes/kaeso/pull/900))

#### KPP

- Kaeso checks and decodes large agent requests much faster, about 35% and then another 26%, so a 200 KB Claude Code request takes under a millisecond, and checks them 25% faster before decoding. ([#777](https://github.com/logicplanes/kaeso/pull/777), [#778](https://github.com/logicplanes/kaeso/pull/778), [#779](https://github.com/logicplanes/kaeso/pull/779))
- Kaeso decodes OpenAI Responses replies about 18% faster and encodes them about 12% faster, translates their streams about 6% faster per event, and adapts Codex requests with MCP tools about 30% faster and those with union schemas a little faster. ([#774](https://github.com/logicplanes/kaeso/pull/774), [#776](https://github.com/logicplanes/kaeso/pull/776), [#784](https://github.com/logicplanes/kaeso/pull/784), [#785](https://github.com/logicplanes/kaeso/pull/785), [#796](https://github.com/logicplanes/kaeso/pull/796))

#### Console

- The Playground is a calm chat, with a compact model picker, a modern composer, messages in bubbles and metrics that show only what is known, and it no longer draws a caret before the first token; it doesn't offer tools, which are called through the MCP portal. ([#760](https://github.com/logicplanes/kaeso/pull/760), [#864](https://github.com/logicplanes/kaeso/pull/864), [#893](https://github.com/logicplanes/kaeso/pull/893))
- The request log shows Kaeso's overhead, request upload and stream processing under 1 ms in microseconds. ([#868](https://github.com/logicplanes/kaeso/pull/868))
- Creating a key offers Inference, Platform and Tools as three checkboxes in one box and needs at least one API. ([#735](https://github.com/logicplanes/kaeso/pull/735), [#739](https://github.com/logicplanes/kaeso/pull/739))
- The route canvas hangs a model's fallbacks under it, so a route fits beside the inspector, and the route editor's Audit log tab replaces Versions. ([#653](https://github.com/logicplanes/kaeso/pull/653), [#654](https://github.com/logicplanes/kaeso/pull/654))
- The docs and console name KPMR as the source of Kaeso's model data. ([#881](https://github.com/logicplanes/kaeso/pull/881))

#### UI library

- Buttons press to 0.96, icons draw a 1.5px stroke and cross-fade when they change, and pictures get a translucent edge in their own shape. ([#660](https://github.com/logicplanes/kaeso/pull/660))
- Many UI library components take variants: Tabs, RadioGroup, Section, Skeleton and Kbd replace PillTabs, RadioCards, SettingsSection, SkeletonLine and KbdSequence; Stat, StatGroup, CopyButton and Avatar replace StatTile, StatGrid, MetricRow, ClipboardText, InlineCopyText, AgentAvatar, AgentAttribution and AvatarGroup; Button takes `pressed`, Meter a gauge shape and ParameterPanel a trigger; an icon-only button is a Button with an icon that shows its name as a tooltip; and search, password and secret fields are types of Input. Aliases are gone, internal parts are no longer public, and StatusDot is now Status. ([#664](https://github.com/logicplanes/kaeso/pull/664), [#665](https://github.com/logicplanes/kaeso/pull/665), [#666](https://github.com/logicplanes/kaeso/pull/666), [#667](https://github.com/logicplanes/kaeso/pull/667), [#668](https://github.com/logicplanes/kaeso/pull/668), [#669](https://github.com/logicplanes/kaeso/pull/669))
- Code blocks highlight 41 languages, loaded as they are needed, with a syntax palette that reads well in light and dark. ([#773](https://github.com/logicplanes/kaeso/pull/773))

#### Documentation

- The README shows how to install Kaeso in one command and send a first request, how it compares with LiteLLM, Bifrost and Portkey, the console's pages in a theme-aware grid, the live demo, the OpenSSF Best Practices badge, one set of deploy buttons with the platforms' logos, and every built-in provider, with screenshots of the console as it is now. ([#673](https://github.com/logicplanes/kaeso/pull/673), [#679](https://github.com/logicplanes/kaeso/pull/679), [#730](https://github.com/logicplanes/kaeso/pull/730), [#734](https://github.com/logicplanes/kaeso/pull/734), [#749](https://github.com/logicplanes/kaeso/pull/749), [#757](https://github.com/logicplanes/kaeso/pull/757), [#797](https://github.com/logicplanes/kaeso/pull/797), [#906](https://github.com/logicplanes/kaeso/pull/906))
- The scaling page shows what one, two and three gateways serve for streamed and non-streamed requests, and the benchmark reports CPU time per request, the latency Kaeso adds and an agent session's streams through an alias. ([#744](https://github.com/logicplanes/kaeso/pull/744), [#766](https://github.com/logicplanes/kaeso/pull/766), [#792](https://github.com/logicplanes/kaeso/pull/792), [#889](https://github.com/logicplanes/kaeso/pull/889))
- The docs describe the Gemini and ElevenLabs paths behind your own proxy, the one-time installer step for older installs and the Platform API's newer routes, and the Images API page reads in shorter paragraphs. ([#805](https://github.com/logicplanes/kaeso/pull/805), [#834](https://github.com/logicplanes/kaeso/pull/834))
- The Images, Audio and Videos API pages name every newer provider, and the documentation's home page lists media, alias routes, the Playground and the MCP portal. ([#904](https://github.com/logicplanes/kaeso/pull/904))
- The READMEs of the UI library, the tokens, the codecs, the Claude Code plugin and the console describe what each one holds now, such as one import per UI library component. ([#905](https://github.com/logicplanes/kaeso/pull/905))
- GitHub release notes lead with two or three highlights, a small release goes out every week, and the releasing page names the secrets the notes step reads. ([#671](https://github.com/logicplanes/kaeso/pull/671), [#856](https://github.com/logicplanes/kaeso/pull/856))
- The development pages describe a faster CI, which runs the gateway tests in four shards and each app's own suite only when it changed, and ask contributors to keep details of their own installs and provider accounts out of pull requests, issues and commits, as fixture notes and provider pages now do. ([#824](https://github.com/logicplanes/kaeso/pull/824), [#827](https://github.com/logicplanes/kaeso/pull/827), [#831](https://github.com/logicplanes/kaeso/pull/831), [#836](https://github.com/logicplanes/kaeso/pull/836), [#855](https://github.com/logicplanes/kaeso/pull/855), [#862](https://github.com/logicplanes/kaeso/pull/862))

#### Self-hosting

- The Compose package gives the gateway time to drain on stop and room for connections, keeps steady connections from Caddy and sizes PostgreSQL from its container's memory. ([#714](https://github.com/logicplanes/kaeso/pull/714))

### Removed

#### Gateway

- Kaeso no longer reads the `models_dev` settings; a `[models_dev]` section stops the gateway until it is renamed to `[kpmr]`, and the old environment variables are reported as unknown. ([#710](https://github.com/logicplanes/kaeso/pull/710))

#### Console

- Projects in an organization are all alike: there is no default project, Kaeso opens on the organization's overview, and new members join only the projects their invitation names. ([#647](https://github.com/logicplanes/kaeso/pull/647))

#### UI library

- The UI library drops the components that only wrapped another one: Menubar, Accordion, HoverCard, ProviderCard, EnvironmentSnippet, Grid, Stack, Inline, ThemeSelect, the page blocks and ResourceList. ([#672](https://github.com/logicplanes/kaeso/pull/672))

### Fixed

#### Gateway

- Claude Code sessions that connect an MCP server mid-session reach models in other formats, because Kaeso applies its inline tool changes to their tool list, and DeepSeek gets tool patterns it can compile. ([#753](https://github.com/logicplanes/kaeso/pull/753))
- Requests that Kaeso or the provider refused cost nothing, free models are logged at a known cost of $0, and transcripts and the ElevenLabs voice changer are billed by the length their file states when the provider reports none. ([#848](https://github.com/logicplanes/kaeso/pull/848), [#852](https://github.com/logicplanes/kaeso/pull/852), [#854](https://github.com/logicplanes/kaeso/pull/854))
- Speech that fails before its first byte answers with an error in the app's format instead of an empty 200, and audio that breaks off ends in an error. ([#851](https://github.com/logicplanes/kaeso/pull/851))
- An image, speech or transcription model whose project's OpenAI key is a ChatGPT account says it needs an API key, in the Playground and on `/v1`. ([#894](https://github.com/logicplanes/kaeso/pull/894))
- The request log counts every keepalive a stream wrote, also while Kaeso holds back a tool call or leaves events out. A provider's own keepalive replayed to an app of the same format is not counted. ([#888](https://github.com/logicplanes/kaeso/pull/888))
- Tool calls from newest-version clients reach older MCP servers without the newest version's `_meta` claims, and an MCP client known by its metadata document signs in again after registration churn trimmed its registration. ([#736](https://github.com/logicplanes/kaeso/pull/736), [#743](https://github.com/logicplanes/kaeso/pull/743))
- The response cache and every other Valkey user reconnect on their own after Valkey refused the gateway's password for a while, and a response cache clear keeps the replies stored since the clear. ([#711](https://github.com/logicplanes/kaeso/pull/711), [#732](https://github.com/logicplanes/kaeso/pull/732))
- An alias whose route names a removed model can be renamed, and its 404 says no model is left for the request. ([#658](https://github.com/logicplanes/kaeso/pull/658))

#### KPP

- An MP3 whose ID3v1 tag reaches back over its first frame no longer crashes the audio length reader. ([#876](https://github.com/logicplanes/kaeso/pull/876))

#### Console

- The console patches the router's code-split wrapper, so a route replayed after its module arrived works as React 19 expects. ([#731](https://github.com/logicplanes/kaeso/pull/731))
- The Security page lists an organization's agents with access in a section of its own, and the Projects page shows its Active, Archived and All tabs beside the title like every other page. ([#655](https://github.com/logicplanes/kaeso/pull/655), [#758](https://github.com/logicplanes/kaeso/pull/758))
- On a phone, the update button on Instance › Updates moves under See what's new instead of past the screen's edge. ([#676](https://github.com/logicplanes/kaeso/pull/676))
- A request's reply tab lines up its stop tag with the first line of a wrapped note, every right in an access view lines up with its heading, and the copy and retry buttons under a Playground reply line up with its text. ([#865](https://github.com/logicplanes/kaeso/pull/865), [#866](https://github.com/logicplanes/kaeso/pull/866), [#867](https://github.com/logicplanes/kaeso/pull/867))

#### UI library

- The route editor stays usable on short screens and phones, a Segmented wider than its row scrolls, links in a paragraph no longer overlap each other's touch areas, a small select gets a full hit area, and a system theme change no longer replays transitions. ([#659](https://github.com/logicplanes/kaeso/pull/659), [#661](https://github.com/logicplanes/kaeso/pull/661))
- An empty table whose columns don't fit no longer scrolls sideways, and table column headers stay flush under the page header while you scroll. ([#713](https://github.com/logicplanes/kaeso/pull/713), [#902](https://github.com/logicplanes/kaeso/pull/902))
- Diagrams in the docs no longer have a thin box drawn around them inside their card. ([#830](https://github.com/logicplanes/kaeso/pull/830))

#### Documentation

- The request flow page gives the right answers for limits: no Retry-After for a used-up budget, 403 for a spend budget that can't price a feature, and 529 in the Anthropic format when the gateway is busy. ([#646](https://github.com/logicplanes/kaeso/pull/646))

#### Self-hosting

- The installer refuses to take over an existing install, moves a local install off taken ports, checks the typed domain and installs Docker on Linux when asked, and picks a free network range when it runs again on an install that never started. ([#677](https://github.com/logicplanes/kaeso/pull/677), [#680](https://github.com/logicplanes/kaeso/pull/680))

### Security

- Kaeso fetches an MCP client's metadata document only from a public address, whatever networks MCP servers may reach. ([#826](https://github.com/logicplanes/kaeso/pull/826))
- Voice and video ids can no longer steer provider calls, links on a host other than the provider's own are fetched from public addresses only, video and voice lookups count against rates, and `/v2` reaches the gateway. ([#829](https://github.com/logicplanes/kaeso/pull/829))
- The Render template keeps the client's address behind Render by reading the header Cloudflare sets instead of a forwarded one the caller can extend. ([#747](https://github.com/logicplanes/kaeso/pull/747))
- The gateway shares one memory budget, the size of `body_limits.in_flight`, among all providers' answers, so large answers from a provider or a custom provider can no longer run it out of memory: a request that gets no room within 10 seconds is answered 503, and a stream that would need more than the budget ends with the stream limit's error. ([#912](https://github.com/logicplanes/kaeso/pull/912))
- MCP portal clients meet the organization's two-factor and single sign-on rules and need the person's `tools.use` right. Their grants and tokens stop working when the project is archived or the organization is scheduled for deletion, and a password change that signs agents out, or signing out everywhere, ends them too. ([#911](https://github.com/logicplanes/kaeso/pull/911))
- A key with platform access creates and rotates keys only within its own model list, expiry and Tools access, and creates none while limits apply to it; a key can still rotate itself. ([#914](https://github.com/logicplanes/kaeso/pull/914))
- A key limited to some models no longer lists, reads, downloads, polls or deletes videos and image generations made with other models of its project. ([#915](https://github.com/logicplanes/kaeso/pull/915))
- Pending agent sign-ins for a client are capped per network, so requests from one network no longer end other people's, and client names drop invisible and direction-changing characters. ([#916](https://github.com/logicplanes/kaeso/pull/916))
- With Keep media off, a file a request sent where a media type belongs no longer stays in the request log inside the note that stands for it. ([#918](https://github.com/logicplanes/kaeso/pull/918))

## [0.5.6] - 2026-11-02

### Added

- Cerebras is a built-in provider: add its key and call its models from any app format ([#642](https://github.com/logicplanes/kaeso/pull/642))

### Changed

- The model API takes request bodies up to 32 MiB by default, as Anthropic does, instead of 8 MiB ([#617](https://github.com/logicplanes/kaeso/pull/617))
- Kaeso decodes large requests about a third faster by counting each body once ([#623](https://github.com/logicplanes/kaeso/pull/623))

#### Gateway

- The gateway serves more requests per second under heavy load and spends less CPU on each ([#600](https://github.com/logicplanes/kaeso/pull/600))
- A response cache lookup on a large request no longer holds up other requests on the same gateway thread ([#626](https://github.com/logicplanes/kaeso/pull/626))
- A fresh install starts with KPMR's OpenRouter prices as of 2 November 2026, 22:15 UTC ([#644](https://github.com/logicplanes/kaeso/pull/644))

#### KPP

- A Chat Completions tool call streamed without an id no longer slows the stream down as it grows ([#615](https://github.com/logicplanes/kaeso/pull/615))
- Kaeso translates large Responses requests, such as long Codex threads, with less work ([#627](https://github.com/logicplanes/kaeso/pull/627))
- Kaeso translates streamed replies with less work per chunk, 1.3 to 1.6 times faster for the common pairs ([#641](https://github.com/logicplanes/kaeso/pull/641))

#### Self-hosting

- Updates finish 10 to 15 seconds sooner, because new containers report healthy as soon as they are ([#636](https://github.com/logicplanes/kaeso/pull/636))

### Fixed

- Streamed tool calls keep the tool name the app defined ([#598](https://github.com/logicplanes/kaeso/pull/598))
- Shortening an organization's log retention asks first, and saving one retention keeps an unsaved edit of the other ([#602](https://github.com/logicplanes/kaeso/pull/602))
- Streams that break off log the tool call Kaeso was still holding back and count its tokens in the usage estimate ([#603](https://github.com/logicplanes/kaeso/pull/603))
- Tool call arguments, citations and unknown parts that a Responses stream sends only in the finished item reach every app ([#606](https://github.com/logicplanes/kaeso/pull/606))
- A system or developer message between two tool results reaches Chat Completions models after the last result ([#608](https://github.com/logicplanes/kaeso/pull/608))
- An Anthropic stream error in another shape or in plain text keeps the provider's message ([#609](https://github.com/logicplanes/kaeso/pull/609))
- An ended session sends you to sign in from any page, the request log stops refetching a page that keeps failing, and the project overview explains what couldn't load ([#610](https://github.com/logicplanes/kaeso/pull/610))
- A Chat Completions stream's second finish chunk no longer adds an empty text block after the stop ([#612](https://github.com/logicplanes/kaeso/pull/612))
- Date pickers name the day you picked, and the request and audit logs filter by days in the install's time zone ([#613](https://github.com/logicplanes/kaeso/pull/613))
- A Combobox lists every option again after a pick, and a data table you can open rows in is a grid that doesn't open a row when you select its text ([#621](https://github.com/logicplanes/kaeso/pull/621))
- The project's forms show why a name was refused under the name, and the key and service account dialogs go back to it ([#624](https://github.com/logicplanes/kaeso/pull/624))
- Request logs say a stream ended because Kaeso restarted, not because the app left, and a broken-off upload is no longer called too large ([#625](https://github.com/logicplanes/kaeso/pull/625))
- The `postgres.pool_size` setting now says it sizes each instance's pool and that background jobs open up to 8 connections outside it ([#633](https://github.com/logicplanes/kaeso/pull/633))
- The gateway raises its open-file limit at startup, so heavy traffic no longer runs it out of sockets at about 500 streams ([#635](https://github.com/logicplanes/kaeso/pull/635))
- Automatic updates retry within the window's hour when they can't start, and no longer retry a release whose update rolled back ([#639](https://github.com/logicplanes/kaeso/pull/639))
- The updater gives each Docker call its own timeout, so a hung Docker no longer holds an update for 10 minutes past its health deadline ([#640](https://github.com/logicplanes/kaeso/pull/640))
- The password hint wraps under its field instead of running past the dialog and off a phone's screen ([#645](https://github.com/logicplanes/kaeso/pull/645))

#### Gateway

- Long agent conversations no longer hit "busy translating" at half the memory budget ([#601](https://github.com/logicplanes/kaeso/pull/601))
- Limit checks cost the same however many requests are open, instead of slowing Valkey down as streams pile up ([#604](https://github.com/logicplanes/kaeso/pull/604))
- Limited streams no longer pause for Valkey once a minute, and a limited reply ends as soon as it is charged ([#607](https://github.com/logicplanes/kaeso/pull/607))
- Requests no longer wait for PostgreSQL every 30 seconds when a key's cached entries expire ([#616](https://github.com/logicplanes/kaeso/pull/616))
- Budgets no longer lose up to 10 seconds of usage when their counter is rebuilt during a usage write ([#619](https://github.com/logicplanes/kaeso/pull/619))
- A restart no longer loses the last seconds of usage and request logs when Docker stops the gateway before its requests have drained ([#631](https://github.com/logicplanes/kaeso/pull/631))
- Scheduling an organization's deletion no longer reads every user of the install, and no longer reports an error once the organization is scheduled ([#632](https://github.com/logicplanes/kaeso/pull/632))
- Request logs keep flowing after ClickHouse recovers from a stall, instead of the writer hanging until a restart ([#634](https://github.com/logicplanes/kaeso/pull/634))

#### Console

- Instance users and organizations stay in the gateway's order instead of sorting only the rows loaded so far ([#597](https://github.com/logicplanes/kaeso/pull/597))
- The playground's model list follows catalogue changes, the audit log's Clear search removes the target filter, and deleting your account forgets what the browser kept ([#599](https://github.com/logicplanes/kaeso/pull/599))

### Security

- Changing your password can also disconnect your agents, for when someone else may have connected one ([#605](https://github.com/logicplanes/kaeso/pull/605))
- A disabled key can no longer be rotated into a working one; enable it first ([#618](https://github.com/logicplanes/kaeso/pull/618))
- Ending your own sessions is now recorded in the instance's audit log ([#620](https://github.com/logicplanes/kaeso/pull/620))
- An agent no longer sees organizations and projects it was shut out of in your memberships or a member's rights ([#622](https://github.com/logicplanes/kaeso/pull/622))
- An organization past its deletion date can no longer be restored, and a restore under way stops its final deletion instead of losing its logs ([#628](https://github.com/logicplanes/kaeso/pull/628))
- Changing an organization's log retention or content logging now needs a recent sign-in, and the right is marked sensitive ([#629](https://github.com/logicplanes/kaeso/pull/629))
- Agent sign-ins are limited per address and capped, unknown agent tokens count toward key throttling, and sign-in errors go back only to approved agents ([#638](https://github.com/logicplanes/kaeso/pull/638))

#### Gateway

- An ownership transfer racing with a demotion, removal or leave no longer leaves an organization without an owner ([#611](https://github.com/logicplanes/kaeso/pull/611))
- A key created while its member is removed, its account deleted or its project or service account archived is refused or archived with the rest ([#614](https://github.com/logicplanes/kaeso/pull/614))
- A burst of sign-in attempts can no longer run the gateway out of memory ([#630](https://github.com/logicplanes/kaeso/pull/630))

## [0.5.5] - 2026-11-02

Kaeso 0.5.5 fixes the verification code input so its cells line up with the Verify button and the fields around them on every screen that asks for a code. Fresh installs start with KPMR's OpenRouter models as of 2 November 2026, 14:35 UTC, and running installs get the same data from KPMR on their own. There are no breaking changes in this release.

**Contributors:** @dvnold

**Full changes:** [v0.5.4...v0.5.5](https://github.com/logicplanes/kaeso/compare/v0.5.4...v0.5.5)

### Changed

#### Gateway

- A fresh install starts with KPMR's OpenRouter models as of 2 November 2026, 14:35 UTC. The snapshot adds `z-ai/glm-5.3-flashx-legal`, removes `nousresearch/hermes-3-llama-3.1-405b` and `nousresearch/hermes-3-llama-3.1-70b`, which OpenRouter no longer lists, and changes the price of `google/gemma-4-26b-a4b-it`. Running installs get the same data from KPMR on their own. ([#594](https://github.com/logicplanes/kaeso/pull/594))

### Fixed

#### UI library

- The verification code cells line up with the Verify button and the fields around them instead of hugging the left edge. The `OTPInput` row now takes its container's width, up to the 400px sign-in column, and the cells share it at 48px high (`md`) or 40px (`sm`). This applies to the sign-in two-step step, the sign-in-again dialog, two-factor set-up and the second-factor field. The empty focused cell also shows a blinking caret, which the global reduced-motion rule keeps still. ([#593](https://github.com/logicplanes/kaeso/pull/593))

## [0.5.4] - 2026-11-02

Kaeso 0.5.4 fixes Claude Code requests to models whose output limit is below 32,000 tokens, which were refused before. Fresh installs start with KPMR model data as of 2 November 2026 and current prices for two OpenRouter models. Running installs get the same data from KPMR on their own. There are no breaking changes in this release.

**Contributors:** @dvnold

**Full changes:** [v0.5.3...v0.5.4](https://github.com/logicplanes/kaeso/compare/v0.5.3...v0.5.4)

### Changed

#### Gateway

- A fresh install starts with KPMR's model data as of 2 November 2026, 12:30 UTC, with OpenRouter's current prices for DeepSeek V4.1 Flash 1017 and Gemma 4 26B A4B. Running installs get the same data from KPMR on their own. ([#591](https://github.com/logicplanes/kaeso/pull/591))

### Fixed

- Claude Code reaches models whose output limit is below 32,000 tokens, such as Command A. A request from another format that asks for more output than the model's maximum now gets that maximum, and `kaeso-adapted` names the app's field, such as `max_tokens`. Requests in the provider's own format are unchanged. ([#590](https://github.com/logicplanes/kaeso/pull/590))

## [0.5.3] - 2026-11-02

Kaeso 0.5.3 widens what the gateway accepts from Codex and Claude Code. Codex requests now reach Groq, Moonshot and Cohere models, and Claude Code requests reach OpenAI models, with the fields a provider refuses left out or adapted and named in response headers. Fresh installs start with KPMR's model data as of 2 November 2026, which removes `openai/gpt-5.2-chat` from OpenRouter, and running installs get the same data from KPMR on their own. There are no breaking changes in this release.

**Contributors:** @dvnold

**Full changes:** [v0.5.2...v0.5.3](https://github.com/logicplanes/kaeso/compare/v0.5.2...v0.5.3)

### Changed

#### Gateway

- A fresh install starts with KPMR's model data as of 2 November 2026, 09:30 UTC: OpenRouter no longer lists `openai/gpt-5.2-chat`, and five of its prices and three of its limits changed. Running installs get the same data from KPMR on their own. ([#587](https://github.com/logicplanes/kaeso/pull/587))

### Fixed

- Codex requests reach Groq models. Groq refuses `prompt_cache_key`, which Codex sends on every request, so Kaeso leaves a Responses app's key out for Groq and names it in the `kaeso-left-out` header; a Chat app's own key is refused before sending, as Groq would refuse it. ([#584](https://github.com/logicplanes/kaeso/pull/584))
- Claude Code reaches OpenAI models. Its `metadata.user_id` is 150 characters long, and OpenAI takes at most 128 in `safety_identifier`, so an Anthropic app's longer id reaches OpenAI as its SHA-256 hash, the same for the same id, and the `kaeso-adapted` header names it. Ids that fit, and every other provider, are unchanged. ([#585](https://github.com/logicplanes/kaeso/pull/585))
- Codex requests reach Moonshot and Cohere models. Their profiles refuse `parallel_tool_calls`, which Codex sends as `true` on every request; `true` only allows parallel calls, so Kaeso leaves it out and names it in the `kaeso-left-out` header, while `false` is still refused. ([#586](https://github.com/logicplanes/kaeso/pull/586))

## [0.5.2] - 2026-11-02

Kaeso 0.5.2 lets Claude Code and Codex work with models that list no effort levels or don't reason, instead of failing those requests. Kaeso now leaves out the unsupported effort or adaptive thinking and reports it in the `kaeso-left-out` header, while an unsupported effort value or enabled thinking still returns an error. Fresh installs start with KPMR's models and prices as of 2 November 2026, and four DeepSeek models now refuse JSON schemas before sending. There are no breaking changes in this release.

**Contributors:** @dvnold

**Full changes:** [v0.5.1...v0.5.2](https://github.com/logicplanes/kaeso/compare/v0.5.1...v0.5.2)

### Changed

#### Gateway

- A fresh install starts with KPMR's models and prices as of 2 November 2026, which add OpenRouter's `openai/gpt-5.2-chat` and update several OpenRouter prices and limits. `deepseek-flash`, `deepseek-v4-pro`, `deepseek-v4-flash` and `deepseek-v4-flash-vision-exp` no longer list structured output, so Kaeso refuses a JSON schema for them before sending and names `response_format`, while JSON mode (`json_object`) works as before. Running installs get the same data from KPMR on their own. ([#581](https://github.com/logicplanes/kaeso/pull/581))

### Fixed

- Claude Code and Codex now reach models that list no effort levels or don't reason. Kaeso leaves out the effort (`output_config.effort`, `reasoning.effort` or `reasoning_effort`) or adaptive `thinking` that the model cannot use, and names it in the `kaeso-left-out` header. An effort outside the model's levels, and enabled thinking or a budget for a non-reasoning model, are still refused. ([#580](https://github.com/logicplanes/kaeso/pull/580))

## [0.5.1] - 2026-11-02

This release fixes several ways that requests from coding agents failed when sent to models in another API format. Tool results with images now reach Chat Completions models, and Codex tool namespaces no longer repeat their descriptions. Anthropic, DeepSeek, Mistral and Groq targets now accept requests from OpenAI apps, Claude Code and MCP clients that failed against them before. A fresh install starts with KPMR's models and prices as of 1 November 2026.

**Contributors:** @dvnold

**Full changes:** [v0.5.0...v0.5.1](https://github.com/logicplanes/kaeso/compare/v0.5.0...v0.5.1)

### Changed

#### Gateway

- A fresh install starts with KPMR's models and prices as of 1 November 2026. The snapshot adds Ollama Cloud's MiMo V2.6 Flash and Pro, and changes OpenRouter's prices for five models, the output limit of GPT OSS 20B and Mistral Large 4's effort levels. ([#578](https://github.com/logicplanes/kaeso/pull/578))

### Fixed

- Codex requests to models outside OpenAI now send each tool namespace's description once, in front of its first tool, instead of in front of every tool. MCP servers group many tools under one namespace, so the repeated text could push a single turn past Claude's 1M context window. ([#573](https://github.com/logicplanes/kaeso/pull/573))
- Images and files a tool returns reach Chat Completions models in the user message after the tool results, instead of the whole request being refused, so Claude Code's Read and Codex's `view_image` work through DeepSeek, Mistral and OpenRouter. The tool message keeps the result's text and says that the rest follows, and the user message names the tool call before its images and files. ([#574](https://github.com/logicplanes/kaeso/pull/574))
- Anthropic and DeepSeek refused tool schemas whose root has no `type: "object"`, and Mistral refused functions without `parameters`. Kaeso now writes `type: "object"` first in such roots for Anthropic and, through the ToolSchemaRoot::TypedObjectUnions profile setting, for DeepSeek, and Mistral's profile sends the empty object schema for a function without parameters. Requests from OpenAI apps and MCP clients no longer fail only because of the target. ([#575](https://github.com/logicplanes/kaeso/pull/575))
- Kaeso sends the end user to Chat Completions providers as `safety_identifier`, which Groq rejects with a 400 error. Groq's profile now sends the id as `user` through the new `end_user_as_user()` setting, so Claude Code and other Anthropic apps no longer fail on Groq models. ([#576](https://github.com/logicplanes/kaeso/pull/576))

## [0.5.0] - 2026-10-31

- **Breaking:** Kaeso reads its model data from KPMR, the Kaeso Provider & Model Registry, as signed catalogues instead of fetching models.dev ([#571](https://github.com/logicplanes/kaeso/pull/571))

### Added

- ClickHouse is optional: an install can turn request logs off or use its own ClickHouse ([#569](https://github.com/logicplanes/kaeso/pull/569))
- Projects can answer repeated identical requests from an opt-in response cache ([#570](https://github.com/logicplanes/kaeso/pull/570))

### Changed

- Kaeso reads its model data from KPMR, the Kaeso Provider & Model Registry, as signed catalogues instead of fetching models.dev ([#571](https://github.com/logicplanes/kaeso/pull/571))
- Dependencies updated ([#564](https://github.com/logicplanes/kaeso/pull/564))

### Fixed

#### UI library

- Disclosure rows line up their chevron and hint with the title ([#563](https://github.com/logicplanes/kaeso/pull/563))

## [0.4.8] - 2026-10-30

### Added

- Moonshot (Kimi) is a built-in provider: add its key and call its models from any app format ([#561](https://github.com/logicplanes/kaeso/pull/561))
- QwenCloud, Alibaba's model platform outside mainland China, formerly Model Studio, is a built-in provider: add its key and call its models and embeddings from any app format ([#562](https://github.com/logicplanes/kaeso/pull/562))
- Every provider's mark shows in its owner's colours, in light and dark mode
- Cohere is a built-in provider: add its key and call its models from any app format ([#557](https://github.com/logicplanes/kaeso/pull/557))
- Ollama Cloud is a built-in provider: add its key and call its models from any app format ([#560](https://github.com/logicplanes/kaeso/pull/560))

### Changed

- On-or-off filters are pills that match the selects beside them, the audit log's agent filter is called Agents, and the provider picker's groups drop their counts
- Underline tabs start on the content edge, under the page heading, and preview the selection line on hover
- A dialog's layers and steps crossfade in place instead of sliding sideways
- Add models shows each model's name over its full id
- Kaeso names every provider mark's owner and says it is not affiliated with any of them ([#558](https://github.com/logicplanes/kaeso/pull/558))
- Dependencies updated ([#547](https://github.com/logicplanes/kaeso/pull/547), [#548](https://github.com/logicplanes/kaeso/pull/548), [#549](https://github.com/logicplanes/kaeso/pull/549), [#550](https://github.com/logicplanes/kaeso/pull/550), [#554](https://github.com/logicplanes/kaeso/pull/554), [#555](https://github.com/logicplanes/kaeso/pull/555), [#556](https://github.com/logicplanes/kaeso/pull/556))

#### UI library

- The UI library's site uses the same favicon as the documentation and the console ([#545](https://github.com/logicplanes/kaeso/pull/545))
- The UI library's changelog now links to kaeso.app/changelog instead of a page of its own ([#546](https://github.com/logicplanes/kaeso/pull/546))

### Fixed

- Rows with a second line no longer overflow into the next row in menus and comboboxes, and time zones show their offset at the row's end
- A button at the edge of a settings row, such as See what's new, is no longer cut short

### Security

#### Gateway

- Custom providers and SSO discovery never reach Alibaba Cloud's metadata service ([#544](https://github.com/logicplanes/kaeso/pull/544))

## [0.4.7] - 2026-10-30

### Added

- Vercel AI Gateway is a built-in provider: add its key and call its models from any app format ([#537](https://github.com/logicplanes/kaeso/pull/537))

### Changed

- Dependencies updated ([#522](https://github.com/logicplanes/kaeso/pull/522))

#### Gateway

- A fresh install starts with models.dev's models and prices as of 30 October 2026 ([#542](https://github.com/logicplanes/kaeso/pull/542))

### Fixed

- Names refuse invisible characters everywhere, and a NUL byte no longer causes a server error ([#523](https://github.com/logicplanes/kaeso/pull/523))
- The console says when the catalogue, aliases or a chart couldn't load, and charts add no invisible tab stops ([#526](https://github.com/logicplanes/kaeso/pull/526))
- Usage tiles say when they couldn't load, Add member shows its whole message, and docs tables get names of their own ([#528](https://github.com/logicplanes/kaeso/pull/528))
- Console and UI library: status not by colour alone, wrapping list rows on phones, a clean theme switch, Undo for key disables and a Save button for project names ([#529](https://github.com/logicplanes/kaeso/pull/529))
- Toast actions close their toast, errors don't pile up or outlive a retry, and list focus survives a removed row ([#531](https://github.com/logicplanes/kaeso/pull/531))
- The service account sheet keeps Rename on screen on phones, and tables no longer redraw every row while scrolling ([#532](https://github.com/logicplanes/kaeso/pull/532))
- Rate-limited answers say how long to wait in the right unit, and "1 minute" rather than "1 minutes" ([#533](https://github.com/logicplanes/kaeso/pull/533))
- Codex sessions with subagents work on Grok and every other non-OpenAI model, and a tool_choice without tools no longer reaches providers that refuse it ([#535](https://github.com/logicplanes/kaeso/pull/535))
- Settings pages share the phone bar's edges on tablets, and access rows, the timing bar and the providers table line up ([#536](https://github.com/logicplanes/kaeso/pull/536))
- After an upgrade that adds a built-in provider, its models.dev models appear at once instead of after models.dev next changes ([#540](https://github.com/logicplanes/kaeso/pull/540))

#### Gateway

- Keys expire on the date chosen, the Platform API refuses unknown fields, both log retentions shrink together, and unreadable settings are named ([#521](https://github.com/logicplanes/kaeso/pull/521))
- A replaced provider key is no longer used for up to 30 seconds after the change ([#524](https://github.com/logicplanes/kaeso/pull/524))
- Key expiry and organization deletion emails say the time, on the install's clock, instead of implying the whole day ([#534](https://github.com/logicplanes/kaeso/pull/534))

#### Console

- The System page keeps saying the status couldn't load while it refreshes, instead of flickering back to loading ([#530](https://github.com/logicplanes/kaeso/pull/530))

### Security

- Invitations send one address at most five emails an hour ([#527](https://github.com/logicplanes/kaeso/pull/527))

## [0.4.6] - 2026-10-28

### Changed

#### Gateway

- A fresh install starts with models.dev's models and prices as of 28 October 2026 ([#520](https://github.com/logicplanes/kaeso/pull/520))

### Fixed

- Kaeso overhead no longer counts the time the app takes to upload the request body ([#519](https://github.com/logicplanes/kaeso/pull/519))

#### Console

- The console no longer logs a React error when a page's loading view appears before its code has loaded ([#517](https://github.com/logicplanes/kaeso/pull/517))

## [0.4.5] - 2026-10-27

### Added

- The request log filters by format and shows each request's cached share, and usage reports a cache hit rate by route ([#511](https://github.com/logicplanes/kaeso/pull/511))

### Changed

- Every control shows its hover, press and open states, dark text reads clearly and the library works in forced colours ([#502](https://github.com/logicplanes/kaeso/pull/502))
- Buttons, links, key caps and text fields show every state, fit long labels and say what changed ([#503](https://github.com/logicplanes/kaeso/pull/503))
- Dialogs, menus, tooltips, toasts and the command palette keep their place and describe their controls once ([#505](https://github.com/logicplanes/kaeso/pull/505))
- Tabs, pagination, the sidebar and settings rows keep focus, mirror right to left and stay visible in forced colours ([#506](https://github.com/logicplanes/kaeso/pull/506))
- Data tables are one tab stop with range selection, and lists, badges, avatars and rights read clearly on every row ([#507](https://github.com/logicplanes/kaeso/pull/507))
- Charts handle empty and extreme data, keep their labels inside and survive forced colours, and code views are one tab stop ([#508](https://github.com/logicplanes/kaeso/pull/508))

#### Gateway

- A fresh install starts with models.dev's models and prices as of 27 October 2026 ([#515](https://github.com/logicplanes/kaeso/pull/515))

#### UI library

- Checkboxes, radios, switches, sliders, selects and pickers show every state and keep their popups on screen ([#504](https://github.com/logicplanes/kaeso/pull/504))
- The playground keeps focus, reserves its room and says when a response ends ([#509](https://github.com/logicplanes/kaeso/pull/509))

### Fixed

- Claude's calls to tools without parameters reach Codex and Chat apps as {}, and tool calls whose arguments aren't an object no longer stop a thread on Claude ([#501](https://github.com/logicplanes/kaeso/pull/501))
- Buttons and switches keep focus when their tooltip turns on or off, highlighted rows read clearly in forced colours, and a typed date is reported once ([#513](https://github.com/logicplanes/kaeso/pull/513))
- The request log warns about a missing cache breakpoint only when nothing was cached, counts breakpoints passed through to Anthropic, and leaves embedding routes' cache hit rate empty ([#514](https://github.com/logicplanes/kaeso/pull/514))

#### UI library

- Data tables keep focus after the last page and shrink range selections, page links recover from a page past the end, and charts write missing values as a dash ([#512](https://github.com/logicplanes/kaeso/pull/512))

## [0.4.4] - 2026-10-26

Kaeso 0.4.4 makes Claude work better behind OpenAI-format apps such as Codex: their prompts are cached, and tools whose schema has a root union reach Claude and Grok. Fresh installs start from the model catalogue of 26 October 2026, with 554 models. The release has no breaking changes, and the audit log now shows changes as a highlighted diff.

**Contributors:** @dvnold

**Full changes:** [v0.4.3...v0.4.4](https://github.com/logicplanes/kaeso/compare/v0.4.3...v0.4.4)

### Changed

- The audit log shows a change as a diff, with added and removed lines tinted, only the changed words marked, and unchanged lines folded away behind a button. A small edit to a long event now stands out at a glance. ([#496](https://github.com/logicplanes/kaeso/pull/496))

#### Gateway

- A fresh install starts with the model catalogue snapshot of 26 October 2026, which holds 554 models and their prices for the providers Kaeso supports. OpenRouter drops one model, and fourteen OpenRouter models have new prices. ([#498](https://github.com/logicplanes/kaeso/pull/498))

### Fixed

- Tools whose parameter schema has a union at its root, such as Codex Desktop's `automation_update`, now work on Claude and Grok models instead of failing every turn. Kaeso merges the union into one object schema, and the tool description lists each variant. Each merged tool is named in the `kaeso-adapted` response header. ([#494](https://github.com/logicplanes/kaeso/pull/494))
- Requests to Claude from Chat Completions and Responses apps, such as Codex, now cache the tool list, system prompt and conversation, so repeated turns cost less input. Cache breakpoints stay within Anthropic's limit of four, and `prompt_cache_retention` set to `24h` asks for a one-hour cache lifetime instead of failing. Cache reads are counted in the usage the app receives. ([#495](https://github.com/logicplanes/kaeso/pull/495), [#497](https://github.com/logicplanes/kaeso/pull/497))

## [0.4.3] - 2026-10-25

Kaeso 0.4.3 lets agents such as Claude Code and Codex connect to an instance's remote MCP server, sign in with OAuth and act under rights that the user and the instance and organization policies allow. A new custom provider now needs only a base URL and a key, because Kaeso detects its format, key style, embeddings, token counting and models. Codex, Claude Code and Grok CLI work with Claude, GPT, Grok and Mistral models in more cases, and Mistral's answers reach Chat Completions apps as plain text. The design tokens package no longer exports `brandVersion`, the one change that asks integrators to act, and a fresh install starts from the model catalogue's data as of 25 October 2026.

- **Breaking:** The design tokens package no longer exports `brandVersion`, so code that imports it must drop that import. ([#467](https://github.com/logicplanes/kaeso/pull/467))

**Contributors:** @dvnold

**Full changes:** [v0.4.2...v0.4.3](https://github.com/logicplanes/kaeso/compare/v0.4.2...v0.4.3)

### Added

- Adding a custom provider takes only its base URL and key. Kaeso detects the API format, key style, embeddings, token counting and the models the server offers, and the review step lets you change any of it before saving. A trailing or doubled `/v1` and a pasted endpoint path are dropped from the base URL when it is saved. ([#449](https://github.com/logicplanes/kaeso/pull/449))
- Agents such as Claude Code, Codex, Cursor, Gemini CLI and OpenCode can connect to an instance's remote MCP server at `/mcp`. They sign in with OAuth 2.1 and PKCE through the console and act with rights the user grants, capped by the instance's and each organization's agent policies. Every tool call is kept for 90 days as the agent's activity, and the console lists each account's agents so they can be renamed or revoked. ([#450](https://github.com/logicplanes/kaeso/pull/450))
- The documentation site and the UI library's showcase end their sidebars with a legal menu linking to Kaeso's privacy policy and imprint, a theme menu and a language menu. The menus replace the language and theme selects, and the UI library's `ThemeMenu` can open upward with its `side` and `align` props. ([#474](https://github.com/logicplanes/kaeso/pull/474))
- Kaeso now has Claude Code and Cursor plugins that connect to an instance's `/mcp` address and include a skill on using its tools. The console's Agents page also offers one-click connection steps for Claude Code, Cursor and GitHub Copilot, filled in with the instance's own address. ([#475](https://github.com/logicplanes/kaeso/pull/475))

### Changed

- The Add models dialog shows models in a table with a checkbox on each row, and models already in the catalogue stay locked. Adding a provider key starts with provider tiles, with connected providers first, and a press on a tile continues to the key step. ([#487](https://github.com/logicplanes/kaeso/pull/487))

#### Gateway

- A fresh install starts with the model catalogue snapshot as of 25 October 2026, which holds 555 models and their prices for the providers Kaeso supports. The providers list adds `munito` and `munito-eu`. ([#489](https://github.com/logicplanes/kaeso/pull/489))

### Removed

#### UI library

- The design tokens package no longer exports `brandVersion`, a second version number in its brand file that could disagree with Kaeso's own. Nothing in the repository read it, and a test now keeps a version field out of the brand file. ([#467](https://github.com/logicplanes/kaeso/pull/467))

### Fixed

- Refusals to sign up or create an organization, shown on installs that are invitation-only or limit email domains, are now translated in German and Chinese in the console. The check that finds untranslated Platform API messages now covers more of the gateway's services. ([#435](https://github.com/logicplanes/kaeso/pull/435))
- Toasts, empty states and confirmations in the console are shorter, each says one thing, and they are checked for length in English, German and Chinese. Several German dialog texts are shortened to fit as well. ([#440](https://github.com/logicplanes/kaeso/pull/440))
- Two refusals about a model's tool choice and thinking settings fit on one line: `auto` with the tool named in the prompt, and `enabled` thinking with `budget_tokens`. Their German and Chinese wording follows the new text. ([#443](https://github.com/logicplanes/kaeso/pull/443))
- The development pages and agent guides now match the code. The update job runs every 60 seconds with a five-minute gap between checks, and the development stack's mock serves xAI and Together AI as well. ([#446](https://github.com/logicplanes/kaeso/pull/446))
- Buttons in the console start with a verb: the last step after creating a key reads Finish, and the updates page button reads See what's new. The new wording is in English, German and Chinese, and the docs follow it. ([#448](https://github.com/logicplanes/kaeso/pull/448))
- Overview pages end with a Next steps list. The docs site no longer keeps redirects, and documentation kept in the repository's READMEs, such as the model catalogue sync details, now lives on the docs site. Fixture conventions have their own reference page. ([#453](https://github.com/logicplanes/kaeso/pull/453))
- The console shows images people sent with a new Thumbnail component from the UI library, which crops them to a square and shows the text alternative when an image cannot load. Every UI library component now exports its variant lists, and the showcase checks that each page declares them. ([#455](https://github.com/logicplanes/kaeso/pull/455))
- Grok CLI over Chat Completions works with models served in other formats, because the `model_id` field it replays on assistant messages is left out when a request crosses to another format. Chat providers receive that field only in profiles that keep it, which is SpaceX's. ([#462](https://github.com/logicplanes/kaeso/pull/462))
- Mistral answers over Chat Completions now arrive as plain text, with its thinking in `reasoning_content`, so Grok CLI and other Chat apps no longer fail or print raw thinking JSON. Empty stream chunks no longer crash tool-call turns, and reasoning that Chat apps replay reaches the providers that accept it. ([#463](https://github.com/logicplanes/kaeso/pull/463))
- Codex works with Claude, Grok and Mistral models, and a thread that started on a GPT model can switch to any of them. System and developer messages reach Anthropic in the next user turn, and hosted web search goes to providers with a matching tool and is left out elsewhere. What a provider cannot take is named in the `kaeso-left-out` header of the reply. ([#464](https://github.com/logicplanes/kaeso/pull/464))
- Mistral accepts requests from apps that send `temperature: 0`, such as aider's default, because the Mistral profile sends `top_p: 1` with greedy sampling, which changes nothing at that temperature. Error bodies in Mistral's and vLLM's shapes now reach apps with their message, and context window errors are reported as context too long. ([#465](https://github.com/logicplanes/kaeso/pull/465))
- Claude models work in Chat Completions and Responses apps that replay history. Claude's signed thinking is restored only into the turn it came from, and for the models that check the binding, a block whose conversation changed is dropped instead of failing the request. Carried reasoning is stored under new keys, so a conversation in flight during the upgrade continues without its earlier thinking. ([#466](https://github.com/logicplanes/kaeso/pull/466))
- Claude Code's tool search works with GPT, Grok and Mistral models. Tools marked for deferred loading stay out of the upstream request until a tool search loads them, then they are sent as ordinary function tools, instead of the first request of each session being refused. ([#472](https://github.com/logicplanes/kaeso/pull/472))
- Claude Code's WebSearch works with GPT and Grok models, and Mistral answers it without searching instead of failing. Anthropic's web search tool becomes hosted web search on OpenAI Responses and xAI's search on SpaceX, with its domain filters, and search results return to Anthropic apps as search blocks. ([#473](https://github.com/logicplanes/kaeso/pull/473))

#### Console

- The invitation page drops an invitation's token from its cache as soon as the person leaves the page, including when the invitation has expired, been revoked or already been used. Before, the token could stay in the cache after the page was left. ([#437](https://github.com/logicplanes/kaeso/pull/437))
- The console no longer invents a name, key prefix or format list for a provider that the gateway does not list, such as one an old key still points at. It shows the provider's id as the gateway sent it, a plain ellipsis for the prefix, and only the format the model is sent as. ([#439](https://github.com/logicplanes/kaeso/pull/439), [#452](https://github.com/logicplanes/kaeso/pull/452))
- Confirmation dialogs in the console open fresh every time, so a removal in progress for one limit or key no longer shows as busy for another item. About twenty dialogs for sessions, organizations, users, providers, keys, members and roles now keep their requests in their own component. ([#457](https://github.com/logicplanes/kaeso/pull/457))

#### UI library

- The UI library's showcase examples and tests use Kaeso's placeholder key prefix and gateway address, so the code people copy from the showcase matches the repository's placeholders. ([#436](https://github.com/logicplanes/kaeso/pull/436))
- Calendar, ToastCapsule, DisplayOptions, ThemeMenu, SelectionBar and CommandPalette now forward a ref to their root element, where before the ref was dropped. ThemeMenu takes `data-force` for its states page, and SwapText and ThemeMenu gain showcase pages. ([#441](https://github.com/logicplanes/kaeso/pull/441))
- Every UI library component that renders an element forwards its ref, and the lint check now fails for an exported component that renders without one. Props and behavior are unchanged, and the few components with no root element are listed with their reasons. ([#451](https://github.com/logicplanes/kaeso/pull/451))

#### Documentation

- The self-hosting pages name the console's real pages and labels, add `KAESO_TRUSTED_PROXIES` to the `.env` table, and describe the notice sent when someone changes their email address. The requirements and the 529 response are corrected to match the code. ([#444](https://github.com/logicplanes/kaeso/pull/444))
- The Platform API, concept and console pages now match the code, including which operations need a recent sign-in, the `PUT` and `DELETE` conventions, the model inputs and outputs, and that Mistral receives developer messages as system messages. ([#447](https://github.com/logicplanes/kaeso/pull/447))

## [0.4.2] - 2026-10-25

Kaeso 0.4.2 lets organization admins add their own providers and rotate keys in one step. Hard budgets and token rates now refuse a single request that could cross them, so operators may see more refusals up front. Streams that finished are no longer logged as client disconnects, and request logs, the console and a Server-Timing header show the time Kaeso adds to each request. Codex and the ChatGPT desktop app can use Claude, Grok and Mistral models, and many documentation and console layouts were reworked for phones.

**Contributors:** @dvnold

**Full changes:** [v0.4.1...v0.4.2](https://github.com/logicplanes/kaeso/compare/v0.4.1...v0.4.2)

### Added

- Organization admins can add custom providers, such as a self-hosted vLLM, Ollama or an internal proxy, on any API format Kaeso speaks. Managing them needs the new `providers.custom.manage` right, and the `custom_providers.enabled` and `custom_providers.allowed_networks` settings control whether they may be used and which networks they may reach. ([#427](https://github.com/logicplanes/kaeso/pull/427))
- API keys and platform keys can be rotated in one step, from the console or the Platform API. The new key keeps the old key's name, owner, access, models and key limits, and the old key keeps working for a grace period of 0, 1, 24 or 168 hours that you choose. ([#422](https://github.com/logicplanes/kaeso/pull/422))
- Request logs, the console and a `Server-Timing` header show the time Kaeso itself spends on each model request, apart from the provider's time. The log gains `overhead_ms` and `stream_processing_ms` columns, and the `kaeso_gateway_overhead_seconds` metric records the same per provider. ([#423](https://github.com/logicplanes/kaeso/pull/423))
- Codex and the ChatGPT desktop app can use Claude, Grok and Mistral models. Namespaced tools become plain function tools, hosted web search maps to Claude's web search tool, and client metadata stays out of other formats. Claude always searches live, so a Codex setting of cached search is refused for Claude with a hint to set live search or turn search off, and the refusal for Mistral gives the same hint. ([#396](https://github.com/logicplanes/kaeso/pull/396))

#### Documentation

- The new `kaeso-bench` crate measures the time and memory Kaeso adds under thousands of concurrent streams, client disconnects and slow clients, end to end over real sockets. Its report gives the Kaeso version, commit, CPU and every parameter with each run. ([#425](https://github.com/logicplanes/kaeso/pull/425))

### Changed

- Requirements for the end-to-end suites are now installed in CI with hash checking, so every package is pinned with its hashes. Two advisory fixes update `undici` to 8.12.3 and `crypto-bigint` to 0.7.6. ([#384](https://github.com/logicplanes/kaeso/pull/384))
- Diagrams in the documentation sit centred in a framed well with a caption. Kaeso's own parts are drawn in ink, outside services are dashed, and edge labels no longer have lines running through them, with the frame provided by a new `Figure` component in the UI library. ([#388](https://github.com/logicplanes/kaeso/pull/388))
- On phones, long lines in code blocks wrap with a hanging indent instead of running off the edge, and Copy still copies the code as written. ([#402](https://github.com/logicplanes/kaeso/pull/402))
- The documentation search no longer shows a count beside each group, while the console's pickers and palette keep theirs. ([#403](https://github.com/logicplanes/kaeso/pull/403))
- Table headers can wrap onto several lines with the `wrap` option of `Table.HeaderCell`, and the documentation wraps headers longer than 24 characters, so the sign-in comparison fits its column. ([#405](https://github.com/logicplanes/kaeso/pull/405))
- The `density` option of `Table` set to compact puts 8px between columns, and the documentation uses it for tables of five or more columns. Wide Configuration and Chinese KPP tables now fit desktop widths, and long type names may break between words. ([#408](https://github.com/logicplanes/kaeso/pull/408))
- Development dependencies in the console, docs and UI library move `happy-dom` to 21.0.4, which fixes a code injection vulnerability in its ESM compiler. ([#414](https://github.com/logicplanes/kaeso/pull/414))
- On phones, a wide diagram in the documentation opens on the part it is about, the nodes marked in ink, instead of its middle. The `Figure` component takes a `focus` option for the share of its width to open on. ([#418](https://github.com/logicplanes/kaeso/pull/418))
- Wrapped code lines keep the indent of the line they continue, so a continued command option sits under its own option. The Platform API error example, the last code block that scrolled on desktop, now wraps at every width. ([#430](https://github.com/logicplanes/kaeso/pull/430))

#### Documentation

- The diagrams on the introduction, concept, self-hosting and development pages are redrawn to show the install's boundary, each check's statuses and the path of a request. The Upgrades page gains a diagram that links each update result to the step where it happens. ([#389](https://github.com/logicplanes/kaeso/pull/389), [#390](https://github.com/logicplanes/kaeso/pull/390), [#391](https://github.com/logicplanes/kaeso/pull/391))
- On phones, documentation tables of three or more columns show each row as a list with its labels instead of scrolling sideways. ([#394](https://github.com/logicplanes/kaeso/pull/394))
- Console, guide, API, self-hosting and contributor pages are split into shorter sentences and paragraphs, with lists where they listed things. No fact, setting or command changed. ([#395](https://github.com/logicplanes/kaeso/pull/395), [#397](https://github.com/logicplanes/kaeso/pull/397), [#398](https://github.com/logicplanes/kaeso/pull/398))
- The KPP reference pages read in shorter sentences, with lists for what each codec refuses and drops. The provider profiles and the Chat Completions providers move to a new page, and links to it are updated. ([#399](https://github.com/logicplanes/kaeso/pull/399))
- Documentation search shows pages whose title or description match first, then matching sections, then pages that only mention the words. ([#400](https://github.com/logicplanes/kaeso/pull/400))
- The changelog is no longer built into the documentation. The sidebar's Changelog link goes to the changelog on the Kaeso website, in the page's language, and old changelog addresses redirect there. ([#401](https://github.com/logicplanes/kaeso/pull/401))
- Long code in documentation tables breaks after separators such as slashes, dots and equals signs, so reference tables such as the Platform API routes fit the desktop column. ([#406](https://github.com/logicplanes/kaeso/pull/406))
- The two KPP allowlist tables on the cross-format page now fit the desktop width, with scope and origin dialect in one column. ([#407](https://github.com/logicplanes/kaeso/pull/407))
- Shell commands and code samples are reformatted to fit the page on desktop, with long commands continuing on the next line after a backslash. The upgrade script names the release address once and checks the hash in two steps. ([#409](https://github.com/logicplanes/kaeso/pull/409))
- Markdown, text and plain-text examples wrap like prose at every width instead of scrolling sideways. ([#410](https://github.com/logicplanes/kaeso/pull/410))
- On phones, a table column with mostly short values sits beside its labels even when one value is long. ([#411](https://github.com/logicplanes/kaeso/pull/411))
- The diagram on the benchmark page runs top to bottom and fits a phone without scrolling. The stream counts in its options table are written as 100, 1,000 and 5,000. ([#428](https://github.com/logicplanes/kaeso/pull/428))
- The key rotation example in the Platform API guide names the key's address once, so its command fits the desktop column. ([#429](https://github.com/logicplanes/kaeso/pull/429))
- The German and Chinese custom provider examples send the English prompt, so their code matches the other languages. ([#431](https://github.com/logicplanes/kaeso/pull/431))
- The Configuration settings tables show each variable and TOML key in one column, so most names stay on one line on desktop and phones, and a table cell can now hold a line break. ([#432](https://github.com/logicplanes/kaeso/pull/432))

### Fixed

- A non-streaming Responses request through a ChatGPT plan now returns the reasoning, web search call and message items with their types, as OpenAI does. Before, the items came back without a type. ([#416](https://github.com/logicplanes/kaeso/pull/416))
- A stream whose last event reached the app is logged as a success, even when the app closes the connection right after it. Before, such requests could be logged as client disconnects with status 499, and a provider that closed its stream after the last event could fail the request. ([#421](https://github.com/logicplanes/kaeso/pull/421))
- A stream that ends because the app stopped reading it is logged as `client_stalled` instead of `client_disconnected`, and the console and metrics show the new kind. Real disconnects stay `client_disconnected`. ([#424](https://github.com/logicplanes/kaeso/pull/424))

#### UI library

- On this page marks the section you are reading when you scroll back up, and marks the last section at the bottom of a page. ([#393](https://github.com/logicplanes/kaeso/pull/393))
- Tables no longer scroll sideways by two pixels when a link ends a text column at the table's edge. ([#404](https://github.com/logicplanes/kaeso/pull/404))

#### Documentation

- Long page titles in the documentation sidebar no longer end in an ellipsis, with short navigation labels in English, German and Chinese. ([#392](https://github.com/logicplanes/kaeso/pull/392))
- A diagram group's title moves along its top edge when an arrow enters the group at its top-left corner, so the arrow is no longer hidden behind the title. ([#415](https://github.com/logicplanes/kaeso/pull/415))

### Security

- Hard spend budgets and token rates refuse a request whose output bound could cross them, even when it is the only request in flight. Password reset is refused where the organization requires SSO, and the Azure wire server address is blocked as a metadata address. ([#385](https://github.com/logicplanes/kaeso/pull/385))

## [0.4.1] - 2026-10-23

Kaeso 0.4.1 is a patch release with no breaking changes, so existing provider keys, integrations and configuration need no change. It fixes the stop reason that Chat Completions and Messages clients receive when a ChatGPT account calls a tool, and it corrects many console and UI library layouts, most visibly on phones. Dependency updates for the gateway, console, docs and showcase are included.

**Contributors:** @dvnold

**Full changes:** [v0.4.0...v0.4.1](https://github.com/logicplanes/kaeso/compare/v0.4.0...v0.4.1)

### Changed

- The Rust workspace moves the `p256` crate from 0.13.2 to 0.14.0. Installs need no configuration change. ([#372](https://github.com/logicplanes/kaeso/pull/372))
- The pnpm workspace moves React and React DOM to 19.3.1 and `happy-dom` to 21.0.3 across the console, docs, showcase and UI library, with their type packages and `@tanstack/react-virtual` updated alongside. ([#376](https://github.com/logicplanes/kaeso/pull/376))

#### UI library

- The showcase app moves `@astrojs/react` to 7.1.0 and `@astrojs/mdx` to 8.1.0, which raise the minimum Node.js version to 22.22.0 for the showcase. ([#374](https://github.com/logicplanes/kaeso/pull/374), [#375](https://github.com/logicplanes/kaeso/pull/375))

### Fixed

- The QR code keeps its square size beside text, so the Grok sign-in code and the authenticator setup code on Security no longer sit small in a tall box. ([#377](https://github.com/logicplanes/kaeso/pull/377))
- Chat Completions and Messages clients now get `finish_reason` `tool_calls` and `stop_reason` `tool_use` when a ChatGPT account calls a tool, streamed or not, instead of `stop` or `end_turn`. The `openai_responses` mapping page now describes how the stop reason is derived. ([#379](https://github.com/logicplanes/kaeso/pull/379))
- Project limit meters, audit log filters, the instance organization stat captions, settings page headers and role badges now line up across the console, including on phones. The settings header wraps like the page header, and role badges use one neutral style everywhere. ([#380](https://github.com/logicplanes/kaeso/pull/380))

#### Console

- Console tables give room to the columns that hold the most text, so names, models, targets and costs stay readable on phones and desktop. The org overview breakdown is now a data table on phones, where it previously ran off screen. ([#383](https://github.com/logicplanes/kaeso/pull/383))

#### UI library

- Collapsible rows such as Customize and Every right are now plain disclosures without a box or padding, so their chevrons and hints line up with the section around them. ([#378](https://github.com/logicplanes/kaeso/pull/378))
- Settings rows stack their controls under their text on phones, and ghost buttons at a row's end align with outlined buttons. Chart table toggles get their own line on phones, code blocks fade out at the edge they can scroll to, and pinned table headers run straight to the edge. ([#381](https://github.com/logicplanes/kaeso/pull/381))
- Off switches read clearly in dark mode, and select and date triggers share the outline of text inputs. Side sheets fill the phone screen, copyable ids keep their copy icon inside the card edge, and picker option counts line up with the values beside them. ([#382](https://github.com/logicplanes/kaeso/pull/382))

## [0.4.0] - 2026-10-23

Kaeso 0.4.0 lets organizations add ChatGPT accounts as OpenAI provider keys, and Grok accounts as an experimental SpaceX provider key, so projects can draw on those plans instead of API accounts. Nothing in this release is breaking, so existing provider keys and integrations need no change. The gateway's ctutils dependency moves to 0.4.4 to fix a timing advisory in encryption and password hashing, so upgrading is recommended for every install.

**Contributors:** @dvnold

**Full changes:** [v0.3.9...v0.4.0](https://github.com/logicplanes/kaeso/compare/v0.3.9...v0.4.0)

### Added

- An organization can add a ChatGPT account as an OpenAI provider key, so a project's requests use the account's ChatGPT plan instead of an OpenAI API account. Sign-in ends with pasting the loopback address the browser lands on, and the account's requests go to OpenAI's plan endpoint, which refuses embeddings and token counts. Its tokens renew before they expire, and an account whose sign-in is revoked shows as signed out until an admin signs it in again. ([#365](https://github.com/logicplanes/kaeso/pull/365), [#366](https://github.com/logicplanes/kaeso/pull/366), [#367](https://github.com/logicplanes/kaeso/pull/367))
- Organizations can add a Grok account as an experimental SpaceX provider key, so a project's requests use the account's Grok plan where it includes API access. The key is marked experimental in the console, the Platform API and the documentation, because it relies on xAI's device sign-in rather than a documented contract for third-party apps. A plan without API access is reported as such, and requests are not sent to xAI. ([#369](https://github.com/logicplanes/kaeso/pull/369))

### Changed

#### Documentation

- The repository runs the OpenSSF Scorecard weekly, after pushes to `dev` and on demand, and the README shows its score. The rsa timing advisory it reports, which no release of that crate fixes and which cannot affect Kaeso, is ignored in `osv-scanner.toml` with the same reason as in `deny.toml`, and a test keeps the two files in step. ([#363](https://github.com/logicplanes/kaeso/pull/363), [#364](https://github.com/logicplanes/kaeso/pull/364))

### Security

- The gateway now uses ctutils 0.4.4, which fixes RUSTSEC-2026-0385: a dependency that generated masks and compared values in non-constant time, used by envelope encryption, password hashing and signed tokens. Installs need no configuration change. ([#370](https://github.com/logicplanes/kaeso/pull/370))

## [0.3.9] - 2026-10-23

Kaeso 0.3.9 changes the sign-in-again dialog so that single sign-on is offered only when no password or sign-in link can confirm a recent sign-in, and providers that cannot confirm one are no longer offered. Integrations that read the sign-in-again, security or SSO fields, or handle the sso_error codes, must be updated because `sends_auth_time` is renamed and two codes are replaced. Operators gain the `kaeso instance admin-sso` command for choosing the organization whose single sign-on may administer an instance.

- **Breaking:** The `sends_auth_time` field of the security and SSO endpoints is renamed to `confirms_sign_in`, and the `stale_sign_in` and `no_auth_time` codes are replaced by `cannot_confirm`. Integrations should read the new field, handle the new code, and expect `sso` to be empty whenever a password, sign-in link or set-password option is available. ([#361](https://github.com/logicplanes/kaeso/pull/361))

**Contributors:** @dvnold

**Full changes:** [v0.3.8...v0.3.9](https://github.com/logicplanes/kaeso/compare/v0.3.8...v0.3.9)

### Added

- The `kaeso instance admin-sso` command sets the organization whose single sign-on may administer the instance, or clears it with `none`, from the server's shell. Installs without passwords or sign-in links could not set this before without editing the database. Each change is written to the audit log and applies at once. ([#360](https://github.com/logicplanes/kaeso/pull/360))

### Changed

#### Documentation

- The GitHub release page keeps its tagline, highlights and breaking changes, then lists every changelog entry under its section heading instead of linking to the full changelog. ([#359](https://github.com/logicplanes/kaeso/pull/359))

### Fixed

- Sign-in again offers single sign-on only when no password or sign-in link can confirm the account, so people are no longer sent back to a dialog that single sign-on cannot satisfy. A confirmation whose ID token has no `auth_time`, or a stale one, is refused with the `cannot_confirm` code, and the provider is no longer offered for recent sign-in. ([#361](https://github.com/logicplanes/kaeso/pull/361))

## [0.3.8] - 2026-10-23

Kaeso 0.3.8 contains no change that operators must act on when they upgrade. It moves the console, gateway and updater images to newer Go, Node and distroless bases, pins newer ClickHouse and Mailpit versions in the Compose files, and updates Rust and JavaScript dependencies. The console's API client no longer relies on the Redocly OpenAPI core package, and toasts in the UI library no longer catch clicks meant for buttons beside them.

**Contributors:** @dvnold

**Full changes:** [v0.3.7...v0.3.8](https://github.com/logicplanes/kaeso/compare/v0.3.7...v0.3.8)

### Changed

- Upgrades the Rust dependencies, including tokio from 1.53.2 to 1.53.3 and tower-http from 0.6.11 to 0.7.1, and updates clickhouse and aws-lc-rs. ([#351](https://github.com/logicplanes/kaeso/pull/351), [#352](https://github.com/logicplanes/kaeso/pull/352))
- Upgrades 24 JavaScript packages across the console, UI library, showcase and documentation, among them React and react-dom 19.3.1, TanStack Router, Playwright and Vitest. ([#357](https://github.com/logicplanes/kaeso/pull/357))

#### Console

- The console generates its API client without a Redocly config of its own, so it no longer depends on the Redocly OpenAPI core package. ([#354](https://github.com/logicplanes/kaeso/pull/354))

#### Documentation

- Upgrades mermaid from 11.17.2 to 12.2.0 and regenerates the documentation diagrams as SVG files. ([#355](https://github.com/logicplanes/kaeso/pull/355))

#### Self-hosting

- Moves the console, gateway and updater images to newer Go, Node and distroless base images, and pins newer ClickHouse and Mailpit versions in the Compose files. ([#348](https://github.com/logicplanes/kaeso/pull/348), [#349](https://github.com/logicplanes/kaeso/pull/349), [#350](https://github.com/logicplanes/kaeso/pull/350))

### Fixed

#### UI library

- Toasts no longer catch clicks meant for a button beside or below them. The hover area that keeps an expanded stack open now covers only the gaps between toasts, so a button in a member's sheet always receives its click. ([#358](https://github.com/logicplanes/kaeso/pull/358))

## [0.3.7] - 2026-10-22

Operators need to act on this release: compose.yaml changed beyond its image versions and must be installed by hand, and a reverse proxy of your own is trusted only when it is named in the trusted proxies setting. Single sign-on now starts only after the email, organization sign-in links are removed, and changing or deleting an SSO connection ends the sessions it signed in. The gateway also stops deeply nested requests from crashing it, keeps one key from holding the whole translation memory budget, and refuses unpriced models under a spend budget.

- **Breaking:** Organization start links are removed and sign-in starts after the email, so point links and bookmarks at `/sign-in` instead. ([#319](https://github.com/logicplanes/kaeso/pull/319))
- **Breaking:** A model a key may not use now answers 404 like an unknown model instead of 403, so clients that match on 403 must change. ([#334](https://github.com/logicplanes/kaeso/pull/334))
- **Breaking:** Metrics listen on loopback by default, so a scraper on another host needs `metrics_listen` set to a reachable address. ([#335](https://github.com/logicplanes/kaeso/pull/335))
- **Breaking:** `compose.yaml` changed beyond its image versions, so install the release's file by hand and run Compose from the install's folder. ([#342](https://github.com/logicplanes/kaeso/pull/342), [#343](https://github.com/logicplanes/kaeso/pull/343))
- **Breaking:** A reverse proxy of your own is trusted only when named in the trusted proxies setting, since the default trusts loopback and the edge network. ([#344](https://github.com/logicplanes/kaeso/pull/344))

**Contributors:** @dvnold

**Full changes:** [v0.3.6...v0.3.7](https://github.com/logicplanes/kaeso/compare/v0.3.6...v0.3.7)

### Added

- Instance administration can be opened to one organization's single sign-on through a new instance setting, which names that organization or none, the default. An instance admin's session from that provider can then use the instance API while the organization manages the account. Changing the setting still needs a password or sign-in link, and each change is audited as `instance.admin_sso_update`. ([#338](https://github.com/logicplanes/kaeso/pull/338))

#### Console

- An organization's Security page says when its identity provider's sign-ins can never count as recent, and `GET orgs/{org}/security` returns it as `sso.sends_auth_time`.

### Changed

- Prometheus metrics listen on loopback by default instead of on every interface. The gateway image still listens on all interfaces inside its container, which is what the documented port mapping reaches, and Compose publishes the port nowhere. ([#335](https://github.com/logicplanes/kaeso/pull/335))
- A sign-in through the single sign-on of the organization that manages an account now opens all of that person's organizations, and Require single sign-on applies only to those accounts. An organization manages the accounts whose address is at one of its verified domains, and guests keep their own sign-in. ([#337](https://github.com/logicplanes/kaeso/pull/337))
- The identity provider of the organization that manages an account now owns its address. `POST me/email` is refused for such an account, and a sign-in through that provider replaces the stored address with a newer verified one at a verified domain. An address another account holds is never taken. ([#339](https://github.com/logicplanes/kaeso/pull/339))
- Signing in again from a managed account's single sign-on offers that organization's identity provider first, with the password and an email link beside it. `GET me/sign-in-again` lists the managing organization first in `sso`, and a provider that doesn't send `auth_time` is left out. ([#340](https://github.com/logicplanes/kaeso/pull/340))

### Fixed

#### Console

- The sign-in-again dialog no longer keeps offering an identity provider that never sends `auth_time`, such as one run on Clerk. After one failed confirmation it explains why and offers the password or an email link, and a confirmation without `auth_time` now returns `no_auth_time` instead of `stale_sign_in`.
- Setting up an authenticator app from a single sign-on session asks to sign in another way instead of showing an error whose Try again failed the same way.

#### UI library

- A dialog that finishes closing after another dialog opened no longer takes focus from it, so a search typed into a combobox stays and its options remain. ([#346](https://github.com/logicplanes/kaeso/pull/346))

### Security

- Single sign-on starts only after the person enters their email, and the organization start link is removed. A planted link can no longer sign a signed-out browser in to another account, and links point to `/sign-in` instead. ([#319](https://github.com/logicplanes/kaeso/pull/319))
- Deleting an organization's SSO connection, or saving it with a new issuer or client id, ends every session that connection signed in, and the audit entry records `sessions_ended`. `DELETE me/sso-links/{org}` likewise ends the account's sessions from that organization's SSO and now needs a recent sign-in. ([#320](https://github.com/logicplanes/kaeso/pull/320))
- Reset links, sign-in links and the link sign-up sends to an existing account go to the account's stored address. Addresses are compared in NFKC-normalized form, so lookalike addresses no longer receive another account's links or dodge its sign-in limits. ([#321](https://github.com/logicplanes/kaeso/pull/321))
- Confirming a new email address now signs out every other session of the account. The session that opens the confirmation link stays when it belongs to the account, otherwise the session that asked for the change stays. ([#323](https://github.com/logicplanes/kaeso/pull/323))
- The authenticator-code lock also applies to account changes that ask for a code, and regenerating recovery codes needs an authenticator or recovery code. IPv4-mapped client addresses count as their IPv4 address for throttling, and a changed email address is reported as in use only after the second factor passed. ([#324](https://github.com/logicplanes/kaeso/pull/324))
- A deeply nested model API request is refused with 400 instead of aborting the gateway, which dropped every request and stream of every organization. Bodies nested more than 127 levels deep are refused before any codec parses them. ([#326](https://github.com/logicplanes/kaeso/pull/326))
- A request holds its full translation memory estimate only while it is decoded and encoded, and one key can hold at most a quarter of the `body_limits.in_flight` budget. A request that finds no room within 10 seconds gets 503 with `Retry-After: 10`, and whitespace no longer counts toward the estimate. ([#327](https://github.com/logicplanes/kaeso/pull/327))
- Request bodies have a total read deadline, `server.body_read_deadline`, 60 seconds by default, so a body sent one byte at a time gets the same 400 as a stalled one. The gateway also caps its connections with `server.max_connections`, 4096 by default. ([#328](https://github.com/logicplanes/kaeso/pull/328))
- The request log's CSV export quotes every text cell and adds an apostrophe in front of values that start a formula or contain a semicolon, pipe or tab. Spreadsheet programs can no longer run a formula from a model name or user agent. ([#329](https://github.com/logicplanes/kaeso/pull/329))
- The models catalogue that sets the prices spend budgets use is fetched only over https, or over plain http when the feed is on the local machine. Redirects are followed at most three times and only to the same host over https. ([#331](https://github.com/logicplanes/kaeso/pull/331))
- Under a spend budget, a model with no price, or a zero price from the feed, is refused with 403 naming the model instead of counting as free. A price an admin sets by hand, including zero, still counts as set. ([#332](https://github.com/logicplanes/kaeso/pull/332))
- Model ids of `.` and `..`, and ids with either between slashes, are refused in the codecs and the Platform API. They can no longer change the path of a provider request. ([#333](https://github.com/logicplanes/kaeso/pull/333))
- A model a key may not use now answers 404 with the same message as a model that doesn't exist, instead of 403. A restricted key can no longer list a project's catalogue by probing model names. ([#334](https://github.com/logicplanes/kaeso/pull/334))
- Release builds no longer restore shared caches or run dependency build scripts while holding publishing credentials. Release notes are checked for install commands, pipes into a shell and instructions to change variables. ([#341](https://github.com/logicplanes/kaeso/pull/341))
- The console and the edge run a Caddy built with Go 1.26.9 and `x/net` 0.60.0, which fix six HTTP/2 vulnerabilities. The edge now runs the console image without the capability to bind privileged ports, and PostgreSQL is pinned to a rebuild with a fixed zlib. ([#342](https://github.com/logicplanes/kaeso/pull/342))
- The updater refuses containers that change any security-relevant setting, and its Docker proxy allows bind mounts only from the install's folder. Inspect calls accept only the full or short container id that the updater itself uses. ([#343](https://github.com/logicplanes/kaeso/pull/343))
- New installs write their files with a restrictive umask and give `master-keys` to the gateway's user, so only that user can read it. The edge network has a fixed subnet that the gateway trusts for forwarded addresses, and the edge Caddy runs read-only with its admin API off. This release changes `compose.yaml` beyond its image versions, so install it by hand, and a reverse proxy of your own is trusted only when named in the trusted proxies setting. ([#344](https://github.com/logicplanes/kaeso/pull/344))
- The console refuses sign-in redirects to other hosts, forgets secrets and one-time link tokens once they are used, requires Trusted Types, and updates by hand only after every check passes. ([#345](https://github.com/logicplanes/kaeso/pull/345))

#### Gateway

- A request that touches a session now invalidates its cached entry instead of writing back the row it read, so a revoke, deactivation or demotion takes effect at once instead of lingering for up to 30 seconds. ([#322](https://github.com/logicplanes/kaeso/pull/322))
- A key restricted to some models no longer gets every model of its project during a cache invalidation race. The cached access table lists unrestricted keys and service accounts too, an unlisted key gets no models, and the gateway reloads the table once when it meets an unknown key. ([#330](https://github.com/logicplanes/kaeso/pull/330))

## [0.3.6] - 2026-10-22

### Changed

#### Console

- The sign-in page always asks for the email first, and offers single sign-on only for the organization that verified the email's domain, as large services do. Links to `/sign-in?org=…` show the same email page.

#### Gateway

- Single sign-on is set up per organization and no longer switched on for the whole install: `auth.oidc` and `KAESO_AUTH_OIDC` are gone. In a config file the old key stops startup with a clear message; as an environment variable it only logs a warning, so remove it.
- An organization's start link (`/platform/v1/auth/oidc/start?org=…`) goes straight to its identity provider only while **Start without a click** is on; otherwise it opens the email page and keeps `next`. The Sign-in link on an organization's Security page is now that start link, so share it again if you published the old address.

#### Platform API

- `auth/methods` no longer has `sso`, and names a `provider` only after an email or for a start link with Start without a click; `instance/settings` no longer has `sign_in.sso`. `POST auth/oidc/start` with `org` needs Start without a click or a signed-in member of the organization; otherwise send `email`.

## [0.3.5] - 2026-10-21

Kaeso 0.3.5 changes how the gateway limits request bodies and memory, and it tightens sign-in, invitation and project membership rules. Operators may need to raise `body_limits.model_api` for large uploads, and should review default project membership, since it no longer copies current members. Integrations that use `GET auth/oidc/start` or spend budgets should check the entries under Changed. Several security fixes are included, so upgrading is recommended.

**Full changes:** [v0.3.4...v0.3.5](https://github.com/logicplanes/kaeso/compare/v0.3.4...v0.3.5)

### Changed

#### Gateway

- The model API takes request bodies up to 8 MiB instead of 32 MiB, and the Playground up to 1 MiB; raise `body_limits.model_api` for large PDFs or many images. The new setting `body_limits.in_flight`, 512 MiB by default, bounds the memory requests hold while Kaeso translates them.

#### Platform API

- Making a project the default no longer adds the organization's current members to it; people who join from then on start there.
- `GET auth/oidc/start` hands the browser to the console's sign-in page, which goes on to the identity provider at once when nobody is signed in.
- `TotpRequired` carries `attempts` and `codes_locked`, and `auth/methods` names the provider's organization in `org_name`.

### Security

- A wrong second-factor code counts against its sign-in: after three the password or sign-in link is needed again, and after ten in a row authenticator codes stop working until a recovery code or a password reset by email, and the account's owner gets an email. ([GHSA-h2fm-vp9c-hh88](https://github.com/logicplanes/kaeso/security/advisories/GHSA-h2fm-vp9c-hh88))
- One model API request can no longer exhaust the gateway's memory: bodies are smaller, messages, content blocks, tools and embedding inputs are counted before they are decoded, and translation shares a memory budget. ([GHSA-vr6h-jrf4-8f5w](https://github.com/logicplanes/kaeso/security/advisories/GHSA-vr6h-jrf4-8f5w))
- An SSO start link no longer signs a browser in on its own: when someone is signed in, the sign-in page names the organization and waits for a click, and an SSO answer for another person never replaces or ends the browser's session. ([GHSA-r9x9-pm2q-m3vr](https://github.com/logicplanes/kaeso/security/advisories/GHSA-r9x9-pm2q-m3vr))
- Holding Update organization alone no longer adds anyone to a project by making it the default. ([GHSA-xjcx-5v89-jfx4](https://github.com/logicplanes/kaeso/security/advisories/GHSA-xjcx-5v89-jfx4))
- SSO sessions date from when the person signed in at the identity provider, so a reused provider session no longer counts as a recent sign-in, and confirmations need the provider's `auth_time`. ([GHSA-w8jw-655f-5vvg](https://github.com/logicplanes/kaeso/security/advisories/GHSA-w8jw-655f-5vvg))
- Under a spend budget, Kaeso refuses provider-side tools, MCP servers, search options and service tiers it can't price, instead of letting them spend past the budget. ([GHSA-5h99-c7qh-j7ww](https://github.com/logicplanes/kaeso/security/advisories/GHSA-5h99-c7qh-j7ww))
- Project admins can't change or remove members whose organization role gives them rights the admin lacks, and only organization owners change owners in projects. ([GHSA-hv9c-x3hp-gj93](https://github.com/logicplanes/kaeso/security/advisories/GHSA-hv9c-x3hp-gj93))
- Accepting a second invitation no longer restores project roles taken away after the first, and accepting one revokes the address's other pending invitations. ([GHSA-22ff-ww33-472c](https://github.com/logicplanes/kaeso/security/advisories/GHSA-22ff-ww33-472c))
- Invitations and the SSO default role can't give people rights in the default project that the inviter can't grant there. ([GHSA-h7qj-hxgg-pqcv](https://github.com/logicplanes/kaeso/security/advisories/GHSA-h7qj-hxgg-pqcv))
- A release feed can hold back update checks for at most an hour and no longer stops the update job, and Check now works while it waits. ([GHSA-fqpg-49fp-rpww](https://github.com/logicplanes/kaeso/security/advisories/GHSA-fqpg-49fp-rpww))
- Provider error bodies reach apps with key fragments and account ids redacted, in every format and in streams. ([GHSA-gh4q-232c-7r4p](https://github.com/logicplanes/kaeso/security/advisories/GHSA-gh4q-232c-7r4p))
- `GET me/keys` lists only the keys of organizations the session may open. ([GHSA-xq25-6hwj-5xgv](https://github.com/logicplanes/kaeso/security/advisories/GHSA-xq25-6hwj-5xgv))
- Release tooling refuses outside links and commands in release notes and shows them to the maintainer before the tag. ([GHSA-6xrm-g82c-5h3p](https://github.com/logicplanes/kaeso/security/advisories/GHSA-6xrm-g82c-5h3p))

## [0.3.4] - 2026-10-21

Kaeso 0.3.4 changes only the Console. The Organization Security page now shows whether single sign-on admits only addresses the identity provider marks verified, and sign-in prompts for single sign-on sessions no longer offer a password or email link the account may lack. No configuration or code changes are needed when upgrading.

**Full changes:** [v0.3.3...v0.3.4](https://github.com/logicplanes/kaeso/compare/v0.3.3...v0.3.4)

### Changed

#### Console

- The Organization Security page shows whether single sign-on admits only addresses the identity provider marks verified, without opening Edit.
- Pages that ask a single sign-on session to sign in another way, such as for administration or for another organization, no longer promise a password or email link the account may not have. The instance page's tab no longer repeats the word Instance.

## [0.3.3] - 2026-10-21

The notes for version 0.3.3 list a single change, to the release artwork on the changelog, which now fills its frame in the 16:9 shape it was drawn in. Nothing in these notes asks people who run or integrate Kaeso to change configuration or code when they upgrade. The release is a documentation fix.

**Full changes:** [v0.3.2...v0.3.3](https://github.com/logicplanes/kaeso/compare/v0.3.2...v0.3.3)

### Fixed

#### Documentation

- Each release's artwork on the changelog fills its frame in the shape it was drawn in, 16:9, instead of sitting between empty bars.

## [0.3.2] - 2026-10-21

### Added

#### Platform API

- `GET me/sign-in-again` lists how the signed-in account can confirm a recent sign-in, narrowed to an organization's own single sign-on when `org` requires it, and whether it can set a password by email first. `POST me/sign-in-again/sso` starts a confirmation at a linked organization's identity provider.

### Fixed

#### Console

- Confirming a recent sign-in through single sign-on no longer loops. The console opens the identity provider in a window of its own, the page and what you typed stay, and the action repeats by itself once you've signed in there; a refusal says why instead of asking again.
- **Add models** says when a model's values can't load instead of staying silent.
- An account without a password, such as one that signs in through single sign-on, gets a link by email to set one: from **Email me a link** under **Account** › **Security**, and in the dialog when an action needs another sign-in and nothing else works. Both used to end at a step it couldn't take.
- A sign-in ends the session its browser had, so signing in again to confirm an action no longer leaves a session behind each time; **Sessions** listed dozens for one browser.

#### Self-hosting

- Valkey starts again on an install that already has data. Since 0.3.0 its container started as root without capabilities, so it couldn't enter its own `appendonlydir` and exited, which rolled back an upgrade from 0.2. It now runs as the image's own user and needs no capabilities.
- The updater verifies releases again. It asked GitHub for a release's attestations at an address that read `sha256:…` as a URL of its own, so every update from the console or in a window was refused with "cannot be fetched (request failed)". Installs that use the updater update to this release by hand once; from then on it updates them itself.

### Security

- A confirmation through single sign-on only confirms the signed-in account. It asks the identity provider for a fresh sign-in (`prompt=login`, `max_age=0`), refuses another person, an identity that isn't linked and an older sign-in, and replaces the session; it used to start a new sign-in that could switch accounts.

## [0.3.1] - 2026-10-21

Kaeso 0.3.1 is a small follow-up to 0.3.0 with no breaking changes. The gateway now checks for new releases every 5 minutes, and Settings shows the last check only when it failed. The documentation changelog is split into one page per minor series, and the UI library's ReleaseArt takes an image source for stored release artwork.

**Full changes:** [v0.3.0...v0.3.1](https://github.com/logicplanes/kaeso/compare/v0.3.0...v0.3.1)

### Added

- Each release on the documentation's changelog shows its artwork, the same picture as the console's What's new dialog. The documentation's Content Security Policy allows images from the update server for it.

#### UI library

- `ReleaseArt` takes a `src` prop, an image of a release's stored artwork, shown in the same frame as the drawn picture, which stays as the fallback if the image doesn't load.

### Changed

- The gateway checks for new releases every 5 minutes instead of twice a day, and 15 minutes after a failed check. An unchanged release list costs only a `304` answer.

#### Console

- `Settings → Instance → Updates` no longer shows when the gateway last looked for releases; it says only when a check failed.

### Fixed

#### Documentation

- The changelog is split into one page per minor series, so no page outgrows the site's page budget. Older series sit on their own pages, and links to a version, including old version anchors, open the page that holds it. The 0.3.0 documentation and showcase could not be deployed until this was fixed.

## [0.3.0] - 2026-10-21

Kaeso 0.3.0 adds six built-in providers, so DeepSeek, SpaceX (xAI's API), Together AI, Groq, OpenRouter and Mistral can be added with a key and called from any app format. It tightens access: only owners transfer ownership, single sign-on admits only linked accounts and verified email domains, and forwarded addresses are trusted only from loopback by default. Five changes need action when you upgrade, listed under breaking, and most of the rest make requests, streams, budgets and the console faster or more accurate.

- **Breaking:** Only owners can transfer ownership: custom roles and individual grants lose the right, and the content logging right is renamed `logs.content.manage`, so grant it again where people switch content logging. ([#229](https://github.com/logicplanes/kaeso/pull/229))
- **Breaking:** The gateway trusts X-Forwarded-For only from loopback by default. Set `KAESO_TRUSTED_PROXIES` when a reverse proxy sits outside the Compose package, or every client shares the proxy's address in logs and throttles. ([#247](https://github.com/logicplanes/kaeso/pull/247))
- **Breaking:** Single sign-on signs in only accounts linked to the organization's identity provider. Existing members whose accounts predate their organization's single sign-on must link them once under Account, Security. ([#252](https://github.com/logicplanes/kaeso/pull/252))
- **Breaking:** Single sign-on admits only email domains the organization has verified with a DNS TXT record. Publish the record and choose Verify domains under Security before relying on single sign-on after upgrading. ([#264](https://github.com/logicplanes/kaeso/pull/264))
- **Breaking:** Single sign-on no longer trusts private-network identity providers by default, so set `KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS` to true for one. Turn off required verified addresses only for providers that never send the claim. ([#270](https://github.com/logicplanes/kaeso/pull/270))

**Contributors:** @dvnold

**Full changes:** [v0.2.2...v0.3.0](https://github.com/logicplanes/kaeso/compare/v0.2.2...v0.3.0)

### Added

- Count requests for a model whose provider has no token-count endpoint are refused in the app's own format with a 400 that names the model, instead of reaching the provider. ([#197](https://github.com/logicplanes/kaeso/pull/197))
- DeepSeek, SpaceX (xAI's API, with its Grok models), Together AI, Groq, OpenRouter and Mistral are built-in providers. An organization adds a key on Providers and calls their models from any app format, under the usual keys, limits and logs. ([#200](https://github.com/logicplanes/kaeso/pull/200), [#202](https://github.com/logicplanes/kaeso/pull/202), [#203](https://github.com/logicplanes/kaeso/pull/203), [#204](https://github.com/logicplanes/kaeso/pull/204), [#209](https://github.com/logicplanes/kaeso/pull/209), [#213](https://github.com/logicplanes/kaeso/pull/213))
- Providers that speak OpenAI Chat Completions can declare the fields they rename or refuse, such as `max_completion_tokens`, the `developer` role or `safety_identifier`, so Anthropic Messages and Responses apps no longer get a 422 from them. ([#212](https://github.com/logicplanes/kaeso/pull/212))
- `cargo xtask record` takes any provider in the registry with `--provider` and records its replies into a folder of its own, so new providers can be checked against live replies. ([#198](https://github.com/logicplanes/kaeso/pull/198))
- NVIDIA NIM is not a built-in provider in this release: its support was added and then withdrawn until its calls can be checked against the live API. ([#206](https://github.com/logicplanes/kaeso/pull/206), [#210](https://github.com/logicplanes/kaeso/pull/210))
- Request bodies that stall end after `server.body_read_timeout`, apps that stop reading a stream release the provider call, and the optional `streams.max_duration` and `streams.max_bytes` settings end long replies in the app's format. ([#266](https://github.com/logicplanes/kaeso/pull/266))
- `GET orgs/{org}/providers` lists every provider with its name, key page, key prefix, formats and token counting, so clients read provider facts from the gateway instead of keeping their own table. ([#281](https://github.com/logicplanes/kaeso/pull/281))

#### UI library

- The console draws a provider's own mark wherever it names the provider, and the providers added in this release have marks of their own. ([#216](https://github.com/logicplanes/kaeso/pull/216))
- The UI library adds CommandList, a searchable list that stays fast with thousands of rows, and ProviderPicker and ModelPicker are built on it. ([#257](https://github.com/logicplanes/kaeso/pull/257))

#### Documentation

- The documentation explains how providers work in one concept page, and adds a supported providers page that lists each provider's formats, host and where its keys come from. ([#217](https://github.com/logicplanes/kaeso/pull/217))

### Changed

- The console no longer reloads every loaded page of a long list when the window regains focus, and a change under an organization no longer reloads every list inside it. ([#221](https://github.com/logicplanes/kaeso/pull/221))
- Provider logos follow each provider's brand guidelines in one colour per theme, and Anthropic and Groq show a letter where their terms don't allow the logo in an interface. ([#223](https://github.com/logicplanes/kaeso/pull/223))
- A request for a model the provider no longer serves is refused locally with the same 404, and the provider is asked again only once the last answer is five minutes old. ([#228](https://github.com/logicplanes/kaeso/pull/228))
- The console asks the gateway for less: one list per resource, no lookups one at a time, and a live request log that keeps up with bursts of more than 100 requests. ([#233](https://github.com/logicplanes/kaeso/pull/233))
- The gateway keeps serving from its caches while it cannot hear Valkey invalidations, and concurrent misses share one load instead of each querying PostgreSQL. ([#235](https://github.com/logicplanes/kaeso/pull/235))
- Large and long requests use less memory and CPU, because the gateway shares one copy of each request and translates large bodies off its async worker threads. ([#236](https://github.com/logicplanes/kaeso/pull/236))
- Every console page lines up on one edge, and boxes start and end on the gutter with their text 12 pixels further in, on phones as well as desktops. ([#237](https://github.com/logicplanes/kaeso/pull/237))
- Limit checks no longer wait behind large cache reads and writes on Valkey, because bulk transfers use their own connections. ([#242](https://github.com/logicplanes/kaeso/pull/242))
- When a provider refuses the project's provider key, apps get a 502 provider error without the key details, and the provider's reason is kept, redacted, in the request log. ([#244](https://github.com/logicplanes/kaeso/pull/244))
- The gateway trusts X-Forwarded-For only from loopback by default, so set `KAESO_TRUSTED_PROXIES` for a reverse proxy outside the Compose package. ([#247](https://github.com/logicplanes/kaeso/pull/247))
- Every model and provider choice in the console is searchable and grouped, and the Providers page lists only the providers the organization has keys for. ([#258](https://github.com/logicplanes/kaeso/pull/258))
- The key dialog links each provider's API key page, and Add models warns when a provider has no key yet or when a bulk add would be large. ([#259](https://github.com/logicplanes/kaeso/pull/259))
- The key dialog opens SpaceX's API keys page directly, and it links Mistral's key page with a hint that Mistral keys have no fixed prefix. ([#275](https://github.com/logicplanes/kaeso/pull/275))
- Every built-in provider shows its own logo in the console, including Anthropic and Groq, and SpaceX's mark stays readable at small sizes. ([#279](https://github.com/logicplanes/kaeso/pull/279))
- The console reads every provider's name, key page, key prefix and formats from the gateway's list, so providers the gateway adds appear without a console update. ([#290](https://github.com/logicplanes/kaeso/pull/290))

#### Gateway

- Streams to one provider spread over several HTTP/2 connections, so hundreds of concurrent requests no longer queue behind one connection's stream limit. ([#222](https://github.com/logicplanes/kaeso/pull/222))
- Model requests find their catalogue entry and each provider's record in constant time, however many models and providers are configured. ([#224](https://github.com/logicplanes/kaeso/pull/224), [#230](https://github.com/logicplanes/kaeso/pull/230))
- The models.dev sync check reads only its timestamps and content hash on each run, instead of loading the whole stored snapshot every five minutes. ([#225](https://github.com/logicplanes/kaeso/pull/225))
- A burst of requests that finds a lost budget counter rebuilds it from PostgreSQL once instead of once per request. ([#251](https://github.com/logicplanes/kaeso/pull/251))
- A fresh install starts with the models and prices that models.dev listed at the release, 561 models across the providers Kaeso calls. ([#316](https://github.com/logicplanes/kaeso/pull/316))

#### KPP

- Long tool loops from Chat Completions apps on Claude or the Responses API restore kept reasoning in one pass per request, so requests late in a conversation translate faster. ([#227](https://github.com/logicplanes/kaeso/pull/227))

#### Console

- The console's tests cover every branch again, so the coverage gate passes on the release branch. ([#310](https://github.com/logicplanes/kaeso/pull/310))

#### Documentation

- The Release workflow can be re-run after a partial release, and it checks its release commit against an independent run of the version script before pushing only the tag. ([#220](https://github.com/logicplanes/kaeso/pull/220))
- The published crates `kaeso-kpp` and `kaeso-codecs` are packaged, documented and checked for API breaks on every change, and the KPP decoders are fuzzed nightly. ([#231](https://github.com/logicplanes/kaeso/pull/231))
- Code may carry a comment only where a careful reader would otherwise get it wrong, such as a workaround or a security invariant, and CI rejects leftover task notes in comments. ([#254](https://github.com/logicplanes/kaeso/pull/254))

#### Self-hosting

- Release images ship a gateway binary built with link-time optimisation, which is 28 percent smaller; local builds and CI keep the faster release profile. ([#273](https://github.com/logicplanes/kaeso/pull/273))

### Fixed

- Anthropic-format streams no longer fail when an OpenAI-compatible provider sends running usage on every chunk, as vLLM-based providers do. ([#219](https://github.com/logicplanes/kaeso/pull/219))
- Hard budgets and token rates reserve a worst case for each concurrent request, so a burst of expensive requests cannot overrun them, and a long stream keeps its reservation. ([#232](https://github.com/logicplanes/kaeso/pull/232))
- Replies and streams that finish without usage are charged an estimate instead of nothing, and the request log marks the usage as estimated. ([#238](https://github.com/logicplanes/kaeso/pull/238))
- Tool calls and errors from OpenAI-compatible providers are no longer dropped, merged or taken for a finished reply, and non-object tool arguments are refused for Anthropic apps instead of changed. ([#246](https://github.com/logicplanes/kaeso/pull/246))
- Project pages say when their keys, members, service accounts or limits could not load, instead of showing an empty list. ([#248](https://github.com/logicplanes/kaeso/pull/248))
- Writes to Anthropic's one-hour prompt cache are charged at their own price, twice the input price, instead of the five-minute price. ([#249](https://github.com/logicplanes/kaeso/pull/249))
- A revoked API key or ended session stops working at once across instances, and shared cache entries are signed with a key derived from the master key, so planted entries are ignored. ([#250](https://github.com/logicplanes/kaeso/pull/250))
- A stream error from a provider stops the provider request, so it no longer keeps generating and charging after the error is reported. ([#253](https://github.com/logicplanes/kaeso/pull/253))
- Replies from OpenAI-compatible providers with unusual usage, ids or finish reasons reach every app intact, and a stream that ends before its finish is reported as an error. ([#256](https://github.com/logicplanes/kaeso/pull/256))
- Release links are https only, request logs no longer load remote images, and the docs and showcase send strict transport security, nosniff and a referrer policy. ([#263](https://github.com/logicplanes/kaeso/pull/263))
- Responses streams whose text or tool arguments arrive only in their final events reach apps in other formats instead of an empty reply. ([#267](https://github.com/logicplanes/kaeso/pull/267))
- Server-sent events whose first field name starts with a byte order mark are written so that they read back the same. ([#268](https://github.com/logicplanes/kaeso/pull/268))
- Shutdown closes connections still open after the grace period, startup retries an unreachable PostgreSQL, and log and usage writes no longer lose rows. ([#269](https://github.com/logicplanes/kaeso/pull/269))
- Three earlier changes that later merges had undone are back in place: Chat reply translation, key safeguards and signed cache entries. ([#276](https://github.com/logicplanes/kaeso/pull/276))
- DeepSeek stops at the output limit apps in every format send, because its chat profile now uses `max_tokens`, and budgets hold enough for SpaceX reasoning. ([#278](https://github.com/logicplanes/kaeso/pull/278))
- Reasoning from DeepSeek, Groq, Together AI, OpenRouter and SpaceX reaches Anthropic and Responses apps and the Playground, and the request log stores it as reasoning rather than raw blocks. ([#283](https://github.com/logicplanes/kaeso/pull/283))
- The Playground refuses a model the provider does not serve with the same 404 and message as the model API, and the request log shows that message from the first failure. ([#288](https://github.com/logicplanes/kaeso/pull/288))
- Finished Playground replies no longer show up as 499 errors, and a failed or cut-off reply says why in its column. ([#289](https://github.com/logicplanes/kaeso/pull/289))
- Certificate checks no longer trust the distrusted emSign roots and intermediates, as the advisories against the certificate stack require. ([#293](https://github.com/logicplanes/kaeso/pull/293))
- OpenRouter errors carry the upstream provider's reason, such as a shared rate limit, to Anthropic and Responses apps and the request log, instead of only Provider returned error. ([#294](https://github.com/logicplanes/kaeso/pull/294))
- Request log messages appear in the person's language, with backtick spans set as code, and the request sheet states each outcome once. ([#295](https://github.com/logicplanes/kaeso/pull/295))
- Account pages explain why an organization's only owner cannot leave, order sessions by last use with readable client names, and describe two-factor authentication the same way everywhere. ([#297](https://github.com/logicplanes/kaeso/pull/297))
- Numbers, dates, context sizes and prices read the same way across the console, in English, German and Chinese. ([#298](https://github.com/logicplanes/kaeso/pull/298))
- Members and projects can be searched, archived items have their own tab, and inviting people keeps the address that was typed. ([#299](https://github.com/logicplanes/kaeso/pull/299))
- The model picker filters by provider at any number of providers, opens with an empty search, and greys out models the provider does not serve. ([#300](https://github.com/logicplanes/kaeso/pull/300))
- Single sign-on shows the sign-in callback to register before a connection exists, each domain's verification state, and why it cannot be required yet. ([#302](https://github.com/logicplanes/kaeso/pull/302))
- Audit logs name every action and target in words, show the time zone, and keep the target column readable at every width. ([#303](https://github.com/logicplanes/kaeso/pull/303))
- The Playground keeps its conversation while the tab is open, Clear can be undone, and replies show tokens and costs in the same form as the request logs. ([#304](https://github.com/logicplanes/kaeso/pull/304))
- Add models shows prices, how many models match, and exactly how many Add every current would add, and the Models page shows each provider's logo once per group. ([#305](https://github.com/logicplanes/kaeso/pull/305))
- Instance admins see each user's organizations and can reopen What's new, and the instance pages show dates, badges and update states that make sense. ([#309](https://github.com/logicplanes/kaeso/pull/309))
- Enter confirms text in an input method without submitting a dialog, and Enter in a search field inside a dialog keeps filtering. ([#311](https://github.com/logicplanes/kaeso/pull/311))
- The Providers page keeps a search's result when a refresh fails and explains why the first key cannot be added, and folded values are labelled for screen readers. ([#312](https://github.com/logicplanes/kaeso/pull/312))
- Inviting people stops at an invalid address still being typed, splits a pasted row of addresses into one tag each, and keeps focus after a role change. ([#313](https://github.com/logicplanes/kaeso/pull/313))
- Step dialogs keep what was typed when someone clicks outside them, and confirmations opened over a sheet dim the page behind them. ([#315](https://github.com/logicplanes/kaeso/pull/315))
- Copyable values show in full, Enter submits dialogs, field edges reach 3 to 1 contrast, and sheets keep their content while they close. ([#280](https://github.com/logicplanes/kaeso/pull/280))
- Provider keys name their provider in dialogs and menus, the providers list keeps every detail on narrow screens, and large organizations can search it. ([#282](https://github.com/logicplanes/kaeso/pull/282))
- Usage charts name each UTC day by its own date in every time zone and mark the period that is still running. ([#284](https://github.com/logicplanes/kaeso/pull/284))
- The request log keeps the model and provider readable at every width, and its model filter follows the chosen provider. ([#285](https://github.com/logicplanes/kaeso/pull/285))
- Sign-in shows a wrong password under the field, opens the app when you are already signed in, and carries your address into a password reset. ([#286](https://github.com/logicplanes/kaeso/pull/286))

#### Console

- Console pages line up on the gutter and show their shape while they load, and request logs fit a phone with the Status header shown whole. ([#239](https://github.com/logicplanes/kaeso/pull/239), [#240](https://github.com/logicplanes/kaeso/pull/240))
- The sign-in page loads about 2 kB less JavaScript before its first paint, which keeps it inside its size budget. ([#272](https://github.com/logicplanes/kaeso/pull/272))
- The playground's controls are translated in the console's development server, as they already are in the production build. ([#287](https://github.com/logicplanes/kaeso/pull/287))
- The command palette searches the organization's projects, members and keys on its pages, and recent requests show their project and time to tell them apart. ([#306](https://github.com/logicplanes/kaeso/pull/306))
- Organization pages show each provider's own name, order and formats from the first frame instead of briefly showing raw ids. ([#314](https://github.com/logicplanes/kaeso/pull/314))

#### UI library

- Tables, lists, date presets and form errors work with a keyboard and a screen reader, and selected rows and menu hints meet contrast requirements. ([#261](https://github.com/logicplanes/kaeso/pull/261))
- Charts that show a loading state first draw once their data arrives, so the overview's Requests chart no longer stays empty. ([#277](https://github.com/logicplanes/kaeso/pull/277))
- Checkbox and radio edges reach 3 to 1 contrast in light and dark mode, the same as field edges. ([#307](https://github.com/logicplanes/kaeso/pull/307))
- Closing a sheet whose row has gone no longer takes the focus from a dialog opened meanwhile. ([#318](https://github.com/logicplanes/kaeso/pull/318))

#### Documentation

- The requirements page lists every host an install connects to, and the quick start creates the master key with the release's gateway image. ([#243](https://github.com/logicplanes/kaeso/pull/243))

### Security

- Each release's compose file pins the Kaeso images by digest, and manual upgrades can verify them with `gh attestation verify`. ([#218](https://github.com/logicplanes/kaeso/pull/218))
- The updater refuses to create a container with more rights than the one it replaces, and it pulls only Kaeso images by digest. ([#226](https://github.com/logicplanes/kaeso/pull/226))
- Only owners can transfer ownership, custom roles and grants can no longer include that right, and the content logging right is renamed `logs.content.manage`. ([#229](https://github.com/logicplanes/kaeso/pull/229))
- Caddy and the updater run unprivileged, the databases drop their Linux capabilities, and every service has memory, process and log limits. ([#234](https://github.com/logicplanes/kaeso/pull/234))
- Single sign-on signs in only accounts linked to the organization's identity provider, and existing members link their account once under Account, Security. ([#252](https://github.com/logicplanes/kaeso/pull/252))
- Sign-in links ask for the second factor, account changes need a code, and email changes can be cancelled from the old address. ([#255](https://github.com/logicplanes/kaeso/pull/255))
- Only a person re-enables a key that a person disabled, keys cannot create platform-access keys, and instance admin changes to people need a recent sign-in. ([#262](https://github.com/logicplanes/kaeso/pull/262))
- Single sign-on admits only addresses at email domains the organization has verified with a DNS TXT record. ([#264](https://github.com/logicplanes/kaeso/pull/264))
- Single sign-on refuses link-local and cloud metadata addresses, issuers with queries, reuse of a stored secret for a changed issuer, and unverified email addresses, and private networks are off by default. ([#270](https://github.com/logicplanes/kaeso/pull/270))
- The sign-in page shows its own message for an SSO failure instead of text taken from the address, so a crafted link cannot show arbitrary text. ([#271](https://github.com/logicplanes/kaeso/pull/271))
- Advisories against the certificate stack are resolved, so the gateway rejects certificates chained through distrusted emSign intermediates. ([#292](https://github.com/logicplanes/kaeso/pull/292))

## [0.2.2] - 2026-10-18

Kaeso 0.2.2 lets installs update themselves in a daily or weekly window, and it replaces the `updates.apply` setting with `updates.mode`, so remove `apply` from any TOML file before you upgrade. Installs now look for releases at Kaeso's own update service instead of GitHub's API, so they need outgoing access to it or a mirror set in `updates.releases_url`. Each install has one time zone that the console uses for every time it shows, and users see a What's new dialog once after an update. The release also splits the instance settings into General, Logging and System pages and fixes phone zoom and the sign-in method prompt.

- **Breaking:** `updates.apply` and `KAESO_UPDATES_APPLY` are replaced by `updates.mode` and `KAESO_UPDATES_MODE`; remove `apply` from any TOML file before you upgrade. ([#160](https://github.com/logicplanes/kaeso/pull/160))

**Contributors:** @dvnold

**Full changes:** [v0.2.1...v0.2.2](https://github.com/logicplanes/kaeso/compare/v0.2.1...v0.2.2)

### Added

- Each install has one IANA time zone, set in `instance.timezone` (`KAESO_INSTANCE_TIMEZONE`, default `UTC`). The setup page takes the first user's browser zone, instance admins change it under General, and the console shows every time in it. Platform API responses carry it in the `Kaeso-Time-Zone` header, and API timestamps stay RFC 3339 in UTC. ([#159](https://github.com/logicplanes/kaeso/pull/159))
- Updates install either manually or automatically, in a daily or weekly window in the install's time zone, set with `updates.mode` (`KAESO_UPDATES_MODE`, `manual` or `automatic`). Major releases and releases with manual steps always wait for an admin, and only `updates.check` turns off looking for releases. `updates.apply` is replaced by `updates.mode`, and a TOML configuration that still sets `apply` is refused at start. ([#160](https://github.com/logicplanes/kaeso/pull/160))
- After an update, the console shows what changed once, in a What's new dialog with the release's artwork and an option to show its notes. It lists each release since the last version the user saw, up to 10, newest first, and records the version as seen when the dialog closes. The Platform API adds `GET /me/whats-new` and `POST /me/whats-new/seen` for this. ([#161](https://github.com/logicplanes/kaeso/pull/161))
- Each release gets its own artwork, chosen once by Kaeso's update service and stored with the release, so installs keep the same picture for a version. The What's new dialog draws the stored artwork and falls back to the version's own artwork when a spec is missing or unreadable. The UI library's `ReleaseArt` draws eight geometric styles in twelve palettes from a spec. ([#169](https://github.com/logicplanes/kaeso/pull/169))

#### UI library

- The UI library adds `ReleaseArt` for abstract release artwork and `releaseArtSvg` for writing the same picture as a standalone SVG file. `StatusDot` takes an optional `icon`, and `setFormatTimeZone` makes `formatDate`, `formatRelative` and chart axes show times in one IANA zone, while calendar pickers keep local days. ([#157](https://github.com/logicplanes/kaeso/pull/157))

### Changed

- Instance settings are split into General, Logging and System pages, with General first in the sidebar. The System page holds the email transport and a Send test email button, and the old `/settings/instance/settings` address is removed without a redirect. ([#158](https://github.com/logicplanes/kaeso/pull/158))
- Installs look for new releases at Kaeso's own update service instead of GitHub's API, and `updates.releases_url` now defaults to it. A mirror that answers in the same format or in GitHub's releases format still works, and installs need outgoing access to the service. ([#162](https://github.com/logicplanes/kaeso/pull/162))

#### Console

- The What's new dialog only moves forward now, with Next through missed releases and Continue on the last one, so the Back button is gone. ([#168](https://github.com/logicplanes/kaeso/pull/168))

### Fixed

- Phones no longer zoom in when a text field is tapped in the console, the documentation or the showcase. Text fields render at 16px on touch screens, quick second taps on buttons no longer zoom, and pinch zoom still works. ([#154](https://github.com/logicplanes/kaeso/pull/154))
- The recent sign-in dialog waits for the profile and asks the gateway which methods apply to the account, then offers exactly one way first. People without a password, such as single sign-on accounts, no longer see a password field, and disabled methods are not offered. ([#156](https://github.com/logicplanes/kaeso/pull/156))

## [0.2.1] - 2026-10-18

Kaeso 0.2.1 changes only how releases are published on GitHub. The release page now shows a short summary, while CHANGELOG.md and the documentation keep the full notes. The changes in this release touch only the release workflow, the release-notes script and the releasing guide, so there is nothing to act on when you upgrade a running install.

**Contributors:** @dvnold

**Full changes:** [v0.2.0...v0.2.1](https://github.com/logicplanes/kaeso/compare/v0.2.0...v0.2.1)

### Changed

#### Documentation

- The release page on GitHub now carries a short version of the notes: a tagline, up to five highlights and every breaking change in one sentence. The full notes stay in `CHANGELOG.md` and in the documentation site's changelog, and the releasing guide explains the short version. ([#147](https://github.com/logicplanes/kaeso/pull/147))

## [0.2.0] - 2026-10-18

Kaeso 0.2.0 lets self-hosted installs learn about new releases and, with the optional updater, apply them in one click. It also adds installs that sign in with single sign-on alone, CORS for browser apps, and model availability in the project catalogue. Requests that a provider or model would refuse, such as Anthropic Messages requests without max_tokens, are now refused before they are sent, so check any app that relied on Kaeso filling in the limit. The gateway no longer logs the setup link, the console no longer shows an API key's secret a second time, and the documentation is rewritten, with diagrams, code tabs and a changelog page.

- **Breaking:** Anthropic Messages requests without `max_tokens` are now refused with 400, as Anthropic refuses them. Forced tool choice for Claude Fable 5.1, Opus 5.5 and Sonnet 5.5, and OpenAI Responses output limits below 16, are also refused before sending. Apps that relied on Kaeso filling in the output limit must send `max_tokens` themselves. ([#34](https://github.com/logicplanes/kaeso/pull/34))

**Contributors:** @dvnold

**Full changes:** [v0.1.0...v0.2.0](https://github.com/logicplanes/kaeso/compare/v0.1.0...v0.2.0)

### Added

#### Gateway

- Web apps can call the model API from a browser: `KAESO_CORS_ALLOWED_ORIGINS` lists their origins, which then get CORS headers on `/v1`, preflights answered without a key, and readable `kaeso-*` and `retry-after` headers. Nothing changes while it is empty, the default, and `*` is refused. ([#33](https://github.com/logicplanes/kaeso/pull/33))

#### UI library

- `ThemeSelect`, a select for the system, light or dark theme, with its label and choices in the provider's language, beside `ThemeMenu`. The documentation site's sidebar now shows the same language and theme selects as the showcase. Every `ThemeProvider` on a page follows the same theme choice, so a `ThemeMenu` or `ThemeSelect` in one island changes the others too. ([#25](https://github.com/logicplanes/kaeso/pull/25))
- `icons.update` in the UI library's icon vocabulary.

#### Documentation

- A changelog page on the documentation site, after the introduction, made from `CHANGELOG.md` in English, German and Simplified Chinese. It shows every release with its date in the page's language, an address such as `/changelog#v0.1.0`, Latest and pre-release marks, and links to its GitHub release and to the changes since the release before. The showcase's changelog shows the same releases, marks and links, with its section names in the page's language, and shows unreleased changes only when there are any. ([#29](https://github.com/logicplanes/kaeso/pull/29))
- Both sites list every page in every language in `sitemap.xml`, with `hreflang` alternates and `x-default`, and name the sitemap in `robots.txt`. Every page has a canonical address and Open Graph and Twitter tags with a preview image. Not-found pages and the showcase's examples and states pages stay out of search results. On phones, both sites open search from a button in the header, for which `AppFrame` takes `phoneActions`. The showcase's View source links, `llms.txt` and changelog links open the release's tag instead of `dev`, and its German and Chinese page descriptions and its German search placeholder are fixed. ([#28](https://github.com/logicplanes/kaeso/pull/28))
- Diagrams in the documentation are `mermaid` code blocks drawn at build time into a light and a dark SVG in Kaeso's colours and type. They follow the theme, are named for screen readers by `accTitle` and `accDescr`, and are searchable by their labels; no Mermaid code reaches the browser. A diagram that doesn't parse, or a code block that draws with box-drawing characters, fails the build with its file and line. The UI library adds `ThemeImage`, which follows the theme and prints the light version, and `Code flow="text"`, so long inline code breaks with its sentence. A nested folder's page is named by its title in the sidebar. ([#54](https://github.com/logicplanes/kaeso/pull/54))
- Code examples in the documentation show as language tabs, such as curl, Python and TypeScript, and the reader's choice carries to every group on the page and on the next page. Next steps show as link cards, and every heading links to itself. In `@logicplanes/kaeso-ui`, `CodeBlock` takes `tab` and `onTabChange`, and `Link` gains the `heading` and `card` variants. ([#91](https://github.com/logicplanes/kaeso/pull/91))
- A new guide, Automate with the Platform API, walks from creating a project, adding a provider key and a model, and creating an app's key with a service account, to calling the model and reading usage and logs. It takes every key from the environment. ([#99](https://github.com/logicplanes/kaeso/pull/99))
- Ideas and questions have a home in GitHub Discussions: the issue chooser links to it, an Ideas discussion asks for the idea in a sentence or two, and the contributing page explains the categories and how an agreed idea becomes a feature request. ([#31](https://github.com/logicplanes/kaeso/pull/31))
- Documentation pages show the current version wherever they write `{{version}}`, replaced at build time from the repository's version in text, code and frontmatter, so a release never needs a page edited. A backslash before it keeps it literal.

#### Self-hosting

- Updates for self-hosted installs: the gateway checks GitHub for new releases twice a day and shows the running and newest versions, with release notes, under Settings › Instance › Updates. `KAESO_UPDATES_CHECK=false` turns the check off. The optional updater (`COMPOSE_PROFILES=updater`, `KAESO_UPDATER_TOKEN`) applies a release in one click: it verifies the signed build provenance, pulls images by digest, waits for migrations, and rolls back when the new version doesn't start and the database wasn't migrated. Major releases and releases with manual steps update by hand, and every update is audited. Caddy serves an updating page in three languages meanwhile, and each release carries an attested `release.json` and the `kaeso-updater` image. ([#40](https://github.com/logicplanes/kaeso/pull/40))

### Changed

- The README shows a short recording of the console, in a light and a dark version, instead of a screenshot: connecting a provider key, creating an API key, sending a request and watching it arrive in the request logs. `pnpm demo` records it again on the seeded development stack.

#### Gateway

- The project catalogue knows whether each model's provider serves it to the project's provider key. Check availability on the Models page (`POST …/models/check`) asks the provider, requests teach it too, and a model marked Unavailable is left out of `GET /v1/models`. Changing a provider key resets its models to Not checked. Models that models.dev marks deprecated show Deprecated and have `lifecycle: "deprecated"` in Anthropic listings. A request for a model the provider doesn't serve fails with 404 and `param: model` in the app's format, with a message that names the provider and the model. Kaeso confirms this with the provider's model endpoint first and never retries. ([#37](https://github.com/logicplanes/kaeso/pull/37))

#### Console

- Smaller console downloads: a project's overview loads 25 kB less JavaScript and the sign-in page 4 kB less, the documentation site's frame 3.6 kB less, and a page's code is requested while the console starts instead of after its first render. `AppFrame` loads its phone navigation sheet once the page is idle or on the first tap, and the charts no longer need d3-scale's colour and number-format modules. ([#35](https://github.com/logicplanes/kaeso/pull/35))

#### Documentation

- The documentation follows one binding style guide, with page types, voice, code examples and a checklist. It is now ordered by the reader's journey: introduction, get started, concepts, console, API, self-hosting and development. Moved pages keep their old addresses through redirects, and the concepts overview defines Kaeso's terms once and ends with its pages as next steps. ([#73](https://github.com/logicplanes/kaeso/pull/73), [#74](https://github.com/logicplanes/kaeso/pull/74), [#83](https://github.com/logicplanes/kaeso/pull/83), [#97](https://github.com/logicplanes/kaeso/pull/97))
- The introduction, quick start, calling models, coding tools and model API pages lead with requests you can run in curl, Python or TypeScript. Coding tools walks through Claude Code, Codex and other tools step by step, and the get started overview lists its pages as next steps. ([#49](https://github.com/logicplanes/kaeso/pull/49), [#90](https://github.com/logicplanes/kaeso/pull/90), [#93](https://github.com/logicplanes/kaeso/pull/93), [#94](https://github.com/logicplanes/kaeso/pull/94), [#117](https://github.com/logicplanes/kaeso/pull/117), [#133](https://github.com/logicplanes/kaeso/pull/133))
- Request flow explains each step with a diagram that fits a phone and says that Kaeso's own 503 answers reach OpenAI-format apps as 500. Format translation lists what Kaeso refuses per target, and the rights page explains its notes once and states each grant rule plainly. ([#95](https://github.com/logicplanes/kaeso/pull/95), [#96](https://github.com/logicplanes/kaeso/pull/96), [#98](https://github.com/logicplanes/kaeso/pull/98))
- The model API, errors and Platform API pages are rewritten and checked against the gateway. The errors page opens with a failing request, shows how to read its `kaeso-request-id` and lists one cause per row. The Platform API reference leads with a runnable request and corrects which actions need a recent sign-in, and the API overview is a short list of its pages. ([#48](https://github.com/logicplanes/kaeso/pull/48), [#85](https://github.com/logicplanes/kaeso/pull/85), [#100](https://github.com/logicplanes/kaeso/pull/100), [#101](https://github.com/logicplanes/kaeso/pull/101))
- The console pages are rewritten as task guides and checked against the console, with labels from its catalogs. This covers organizations and members, provider keys and models, API keys and limits, request logs and the Playground, and account and instance administration. A new section explains recent sign-in, and the overview is a short map of the console's pages. ([#51](https://github.com/logicplanes/kaeso/pull/51), [#103](https://github.com/logicplanes/kaeso/pull/103), [#104](https://github.com/logicplanes/kaeso/pull/104), [#105](https://github.com/logicplanes/kaeso/pull/105), [#106](https://github.com/logicplanes/kaeso/pull/106), [#107](https://github.com/logicplanes/kaeso/pull/107), [#108](https://github.com/logicplanes/kaeso/pull/108))
- The self-hosting pages are rewritten and corrected against the code. Configuration is the one reference for every setting, and a new page explains how an install works. Domains, email and sign-in are task guides, Upgrades leads with the update by hand and leaves updater internals to the architecture page, and Troubleshooting gives each message its own fix. Corrections include the email delivery limits and that only PostgreSQL keeps the password it was created with. ([#50](https://github.com/logicplanes/kaeso/pull/50), [#75](https://github.com/logicplanes/kaeso/pull/75), [#121](https://github.com/logicplanes/kaeso/pull/121), [#122](https://github.com/logicplanes/kaeso/pull/122), [#123](https://github.com/logicplanes/kaeso/pull/123), [#124](https://github.com/logicplanes/kaeso/pull/124), [#125](https://github.com/logicplanes/kaeso/pull/125))
- The development guides are rewritten. Local setup is one path from a fresh clone to passing tests, with a new Development stack page and Colima on macOS. Contributing follows the order in which a contributor works, and the testing and releasing pages keep to the commands and steps. ([#52](https://github.com/logicplanes/kaeso/pull/52), [#76](https://github.com/logicplanes/kaeso/pull/76), [#112](https://github.com/logicplanes/kaeso/pull/112), [#114](https://github.com/logicplanes/kaeso/pull/114), [#115](https://github.com/logicplanes/kaeso/pull/115))
- The architecture and KPP internals pages are tightened and corrected. Reasoning across formats and codec design have pages of their own, every mapping page opens with what it is for, and the longest sentences become lists and tables. ([#53](https://github.com/logicplanes/kaeso/pull/53), [#119](https://github.com/logicplanes/kaeso/pull/119), [#120](https://github.com/logicplanes/kaeso/pull/120), [#128](https://github.com/logicplanes/kaeso/pull/128), [#129](https://github.com/logicplanes/kaeso/pull/129), [#130](https://github.com/logicplanes/kaeso/pull/130), [#131](https://github.com/logicplanes/kaeso/pull/131))
- German and Chinese documentation pages use the glossary's terms and the console's labels throughout: German with the formal imperative, Chinese with 实例 for an install and 身份提供商 for the identity provider. Links follow the anchors that changed. ([#132](https://github.com/logicplanes/kaeso/pull/132), [#137](https://github.com/logicplanes/kaeso/pull/137), [#138](https://github.com/logicplanes/kaeso/pull/138))
- The documentation's and the showcase's changelog pages refuse raw HTML, and links other than http, https and mailto, in `CHANGELOG.md`. Each site checks every part it renders with the Markdown parser that renders it, and the build fails and names the line, so a changelog entry can never run code on either site. HTML written in a code span or a code block is fine.

### Removed

#### Documentation

- The performance, dependencies and KPP field classes pages are gone. The licence policy lives under Contributing and the field classes under KPP internals, and each old address leads to the page that replaces it. ([#111](https://github.com/logicplanes/kaeso/pull/111), [#113](https://github.com/logicplanes/kaeso/pull/113), [#127](https://github.com/logicplanes/kaeso/pull/127))

### Fixed

- German and Chinese read consistently across the console, the UI library, the showcase, the documentation site, the emails and the updating page. German addresses the reader as Sie and Chinese as 您, both follow the translation glossary, and every Platform API message now has a German and a Chinese translation in the console. CI fails on text left in English, on informal address and on mixed punctuation, and a gateway test fails when a Platform API message has no console translation. ([#84](https://github.com/logicplanes/kaeso/pull/84), [#86](https://github.com/logicplanes/kaeso/pull/86), [#87](https://github.com/logicplanes/kaeso/pull/87), [#88](https://github.com/logicplanes/kaeso/pull/88), [#89](https://github.com/logicplanes/kaeso/pull/89), [#92](https://github.com/logicplanes/kaeso/pull/92), [#110](https://github.com/logicplanes/kaeso/pull/110))

#### Gateway

- Requests are refused before sending wherever the API or the model would refuse them. Anthropic Messages requests without `max_tokens` get Anthropic's 400 `invalid_request_error` instead of the model's output limit, while the OpenAI formats still get it; OpenAI Responses requests with `max_output_tokens` below 16 are refused, also from other formats; Claude Fable 5.1, Opus 5.5 and Sonnet 5.5 requests with a forced tool choice are refused, with a new catalogue field, Accepts a forced tool choice, to change it per model; and adaptive thinking for a Claude model without it is refused. Anthropic-format error bodies carry the request's id in `request_id`, and capability refusals name the app's own field. ([#34](https://github.com/logicplanes/kaeso/pull/34))
- Rights changes no longer leave a right without one it needs. A change to a member's, service account's or role's rights is refused with `400` when it removes a needed right, also when that right already lacked another of its needs. A custom role change that would leave any member, project member or service account who holds the role with a right but without its need is refused with `400`, in the console too. The message names the right, its need and how many holders it affects, and nobody's rights change. ([#41](https://github.com/logicplanes/kaeso/pull/41), [#42](https://github.com/logicplanes/kaeso/pull/42))
- A single sign-on refused by the identity provider, such as with `access_denied`, ends its sign-in flow and returns to the sign-in page with `next`. When the sign-in began from an organization's sign-in link, it also keeps `org`, so that organization's button shows again. Requests refused before they reach a model in another format name the field the app sent, such as `max_completion_tokens` or `max_tokens` rather than `max_output_tokens`. The bundled Caddy has a health check, so `docker compose up -d --wait` returns only once Caddy serves too. ([#44](https://github.com/logicplanes/kaeso/pull/44))
- Model availability is recorded more reliably. The request log keeps the provider's own 404 message, while the app still gets Kaeso's explanation. A check or request under way while an org admin replaced, assigned, made default or deleted a provider key no longer records the old key's answer over the reset; the check reports such models as `key_changed`. A provider that answers 404 to `GET /v1/models/{model}`, such as an OpenAI-compatible service without that endpoint, no longer makes every model Unavailable. Kaeso marks a model unavailable only when the provider's listing answers and lacks it; otherwise it passes the 404 through and reports the check as `inconclusive`. ([#46](https://github.com/logicplanes/kaeso/pull/46))

#### Console

- The console's audit logs show the actor's profile picture, in the Actor column and in the actor filter, instead of only an initial, and a project's API keys show their owner's picture. ([#30](https://github.com/logicplanes/kaeso/pull/30))
- Everything typed after ⌘K or Ctrl+K reaches the search of the documentation site and the console's command palette, also while its code is still loading and in the moment before its field has focus. `CommandPalette` takes `query` to show a query its host keeps. ([#61](https://github.com/logicplanes/kaeso/pull/61))
- Turning two-factor authentication on or off, or changing your password, no longer signs you out when the console was loading something at the same moment.

#### UI library

- Collapsible, Accordion and the sidebar no longer shift their content while they open or close, so a press during the animation is no longer lost. ([#22](https://github.com/logicplanes/kaeso/pull/22))
- The component registry in `@logicplanes/kaeso-ui` lists every component's default variants again, without an extra `_DEFAULT` entry per component. ([#27](https://github.com/logicplanes/kaeso/pull/27))
- Dialogs whose content changes, such as a `StepDialog`'s steps or a `LayerDialog`'s layers, stay centered and resize smoothly instead of jumping. `StepDialog` takes `result` to show what the last step made in the same dialog, so creating a key or a platform key, or setting up two-factor authentication, no longer opens a second dialog. A dialog stays open while its work is underway: `Dialog` and `LayerDialog` take `busy`, and `StepDialog` and `AlertDialog` are busy while they submit. Closing Create key while the key is being created no longer loses its one-time secret, and no console action can be sent twice. ([#38](https://github.com/logicplanes/kaeso/pull/38))
- The parts of `@logicplanes/kaeso-ui` that load their code on demand recover from a failed download instead of staying broken until a reload. This covers `AppFrame`'s phone navigation and the collapsed sidebar's peek, the sidebar's menus, tooltips, date pickers, and a list's checkboxes and later rows. The next tap, hover, focus or scroll loads the code again, from a fresh address in Chromium and WebKit; nothing retries on its own. While `AppFrame`'s sheet is still on its way, Escape, a tap outside or the toggle takes the tap back, and a pointer that leaves the button cancels the peek. ([#45](https://github.com/logicplanes/kaeso/pull/45))
- `ScrollArea`, and with it the tables in the documentation, scrolls only in its own direction and only when its content overflows, so a table that fits no longer bounces or holds back the page's scroll. Inline `Code` in the documentation flows with the text around it and has 4px of padding inside the chip, so a comma or closing bracket after it stays beside it. `Code` takes `flow="cell"` for long code in a table cell. ([#58](https://github.com/logicplanes/kaeso/pull/58))
- On touch screens, code blocks keep their first line clear of the copy button, so the end of a one-line command is no longer hidden on a phone. ([#78](https://github.com/logicplanes/kaeso/pull/78))
- A step dialog that moves on while a select is still closing no longer causes ResizeObserver loop errors. Every resize observer in the library now applies its changes together on the next frame. ([#82](https://github.com/logicplanes/kaeso/pull/82))

#### Documentation

- Tables in the documentation keep their words whole and scroll inside a named region when they are wider than the screen, and the previous and next links show their label above the page title. A ScrollArea with an `aria-label` is now a region that screen readers announce. ([#24](https://github.com/logicplanes/kaeso/pull/24))
- The introduction's diagram runs top to bottom, so it fits a phone in every language. ([#80](https://github.com/logicplanes/kaeso/pull/80))
- Statements that no longer matched the gateway and the codecs are corrected. Among them are which instance and update settings need a recent sign-in, what effort `none` does on Claude, and which OpenAI error bodies reach which apps. ([#136](https://github.com/logicplanes/kaeso/pull/136))

#### Self-hosting

- The console image sets the permissions of its files itself, so an image built with a strict umask serves the console instead of restarting silently, and it names any file it can't read. Each release pulls both images for both platforms without signing in and fails with what to do when a package is private, and the guides use `docker compose up -d --wait` and show a proxy in Docker on a network of its own. Both sites ship their Content Security Policy in a `<meta>` and in `csp.txt` and `_headers`, with the documentation under `script-src 'self'; style-src 'self'`, now that ScrollArea and Select no longer add an inline `<style>` element. ([#36](https://github.com/logicplanes/kaeso/pull/36))

### Security

#### Gateway

- The gateway no longer logs the setup link, which anyone reading its logs could have used to take over an install before its first user existed; it says to run `kaeso setup-link` instead. Installs can sign in with single sign-on alone: the sign-in page offers the identity provider's button when it is the only one or comes from an organization's sign-in link (`/sign-in?org=…`), and can start at the provider without a click. `GET /platform/v1/auth/oidc/start` links straight to the provider. Setup with passwords off asks for none, and `kaeso user sign-in-link <email>` prints an audited one-time link. Single sign-on returns to the page in `next`, which must be a console path, and the cross-site refusal names the `Origin` header to send. ([#39](https://github.com/logicplanes/kaeso/pull/39))

#### Console

- The console no longer shows an API key's secret again after its dialog was closed; until a reload, the next Create key opened on the last key's secret. The secret now leaves the page and the console's memory once the dialog has closed. Every console dialog opens fresh, including transfer ownership, add owner, send test email, change email, change password, export requests and add models, through `DialogScope` in `@logicplanes/kaeso-ui`, which mounts its content anew on each open. The command palette keeps its results while it closes, and the documentation search opens with an empty query. ([#32](https://github.com/logicplanes/kaeso/pull/32))

## [0.1.0] - 2026-10-16

The first release of Kaeso, the open-source AI gateway you run yourself: the gateway, KPP, the console, the UI library and the documentation, from one repository under one version.

### Added

#### Model API

- OpenAI- and Anthropic-compatible endpoints under `/v1`: `chat/completions`, `responses` and `responses/input_tokens`, `embeddings`, `messages` and `messages/count_tokens`, and `models` and `models/{id}` in both formats, with streaming. Every request is translated through KPP, so each generation format reaches every chat model in the project's catalogue, whatever its provider.
- OpenAI and Anthropic as providers, OpenAI through Responses by default; pooled HTTP clients with rustls and HTTP/2; connect, total, first-byte and stream-idle timeouts, with a per-model timeout for the total and first-byte limits; cancellation of the provider request when the app goes away.
- Errors in the app's own format, no retries and no passthrough; `kaeso-request-id` on every response, and `kaeso-model` and `kaeso-provider` once the model is known, errors included.
- Keepalive frames on long streams, readable reasoning across formats, and reasoning kept between tool calls for OpenAI Chat apps on other providers.
- Tool results nested more than four levels deep are refused with an error that says so, instead of being translated.
- Usage for streams that end early, estimated and marked as such, and honest outcomes for streams that fail after their headers were sent.

#### Catalogue, keys and limits

- A per-project model catalogue filled from a shipped [models.dev](https://models.dev) snapshot, synced every 24 hours, with overrides, custom models, bulk adds and aliases.
- Provider keys owned by the organization: several per provider, one default, assignment to projects, envelope encryption with AES-256-GCM under a rotatable master key ring, write-only.
- API keys per project for members and service accounts, with expiry, inference and platform access, disabling and archiving; organization platform keys; expiry warnings.
- Model access and limits on projects, members and keys: request and token rates, token and spend budgets per day, month or in total, hard or soft, with alerts for budgets; counts up to 10^12 and spend budgets up to 1,000,000,000 USD.
- Hard budgets are never skipped: when a project's limits can't be loaded, the request is refused with 503, and budget counters that may be wrong after a failed update are dropped and rebuilt from PostgreSQL before the next request they limit.
- Exact decimal prices and amounts, which the Platform API accepts only as decimal strings or whole numbers, as documented; costs at the prices of request time; usage by day, week, month, model, key, member and project.

#### Request logs

- One metadata row per model request and, when the organization and project allow it, the request and the full reply in ClickHouse, batched and bounded; retention per organization; filters, export as JSON Lines or CSV in which cells that a spreadsheet would read as formulas are neutralised, deletion by time range and a storage overview.

#### Platform API

- Everything the console does, under `/platform/v1`, described by a generated [OpenAPI document](https://github.com/logicplanes/kaeso/blob/dev/openapi.json): organizations, members, invitations, projects, service accounts, keys, provider keys, models, limits, usage, logs, the audit log, security settings and instance administration.
- Fine-grained rights with built-in and custom roles ([rights](https://docs.kaeso.app/concepts/rights)); every organization and project endpoint checks exactly one right, and a right is granted and removed together with the rights it needs.
- Revisions for catalogue models and limits: `ETag` on reads and changes, and `If-Match` on changes and deletions, answered with 412 when the entry changed since, as the OpenAPI document declares.
- A 503 that names the cause while PostgreSQL, ClickHouse or Valkey can't be reached, and normal answers again as soon as it is back, without a restart.
- One naming and one shape throughout: single sign-on is `sso` in instance settings and in the sign-in methods, and every list, the roles of an organization included, answers with the same envelope of `data`, `has_more` and `next_cursor`.
- Audit logs for the instance, each organization and each project, and an export of the organization's log.
- Streamed Playground requests to a project's models as the signed-in member.

#### Accounts and sign-in

- First-start setup, email and password with TOTP and recovery codes, sign-in links, password resets, single sign-on through each organization's OIDC provider with email domains in Unicode or ASCII form, and sign-up by instance setting with allowed email domains.
- HttpOnly session cookies, session lists, recent sign-in for sensitive actions, required two-factor authentication and single sign-on per organization, and throttled sign-in attempts, each counted before it is checked and per /64 for IPv6 clients.
- Changing the password, resetting it or changing the email address retires older sign-in links, reset links and two-factor challenges; changing the password or two-factor authentication keeps the session's original sign-in time and method.
- Identity providers must use https; plain http is accepted only for providers on private addresses.
- Pictures of people, organizations and projects; the user's own account, language and notifications, email changes with confirmation, leaving an organization and deleting the account; ownership transfer of an organization.
- Instance administration: users (invite, deactivate, reset two-factor authentication, end sessions, make instance admin), organizations, settings, model sources with a manual sync, system status and the instance audit log; organization deletion with a grace period during which the organization stays readable.
- Emails for every account, security, organization and alert event, in English, German and Simplified Chinese.

#### Console

- The web console for a Kaeso install, built with React 19 and TanStack Router and Query, drawn only with `@logicplanes/kaeso-ui`, and talking to the gateway through a client generated from the Platform API document.
- First-run setup, sign-in with a password, a sign-in link, an authenticator code or single sign-on, sign-up where the install allows it, password resets and invitations.
- The organization overview with usage by project and the providers page; the project overview: requests, tokens, cost and errors over a period, charts by day, week or month, a breakdown by model, key or member, limits and recent errors.
- API keys with expiry, access, models and limits and their one-time reveal; the model catalogue with capabilities, prices, aliases and overrides; members, service accounts and roles with their rights; limits and budgets at every level. Edits to models and limits send their revision, and an edit that comes after someone else's says so and loads the current version.
- Request logs in a dense table with filters, a live mode, an inspector for each request and its content, and exports as JSON Lines or CSV.
- The Playground: one prompt to several models side by side, streamed, with their parameters.
- Settings for the account (profile, password and two-factor authentication, sessions, own API keys, memberships, notifications, appearance and language), the organization (general with deletion and restore, members with invitations and roles, security and single sign-on, platform keys, logging and retention, audit log) and the instance (users, organizations, settings, model sources, system status, audit log).
- The command palette and keyboard shortcuts throughout, and a toast while the gateway can't be reached.
- Every word in English, German and Simplified Chinese, following the account's language or the browser's; light and dark themes; phone and desktop layouts; a visible label and an accessible name for every control, a Skip to content link, and lists that work from the keyboard.

#### KPP

- `kaeso-kpp` on crates.io, for Rust 1.85 and later: canonical, stateless types for generation, token counting, embeddings and model listings, with messages of ordered blocks, tools, output formats, reasoning and sampling settings, usage with the provider's raw usage, and `KppError`; stream events with one block lifecycle; model listings paged the same way for every format; origin-bound `Extras`, raw unknown blocks and opaque reasoning, so data KPP does not model is kept and replayed only to its own format; `validate()` and `required_capabilities()`; a public API that can grow without breaking callers.
- `kaeso-codecs` on crates.io, for Rust 1.88 and later: sans-IO codecs for Anthropic Messages (with token counting), OpenAI Chat Completions, OpenAI Responses (with input token counting) and OpenAI Embeddings, covering requests, responses, server-sent event streams, errors and model listings.
- Lossless same-format round trips for every fixture, including exact spellings of `null`, defaults and stream chunking.
- `check()` refuses everything a target cannot express with an `Unsupported` error that names the feature, before anything is sent; errors for coding tools' pre-release fields say which setting to change.
- Cross-format rules: a scoped allowlist of fields that may be dropped, origin-bound file ids and reasoning, reasoning settings mapped by a fixed effort and budget table, and reasoning that travels with the conversation and comes back to its provider unchanged.
- Each crate's README opens with an example that runs as a doctest and links to the reference at [docs.kaeso.app](https://docs.kaeso.app/development/kpp/).
- `dispatch` selects every codec function by format at run time; `sse` parses and writes event streams incrementally; `testing` compares JSON and event streams structurally for round-trip tests in other crates.

#### UI library

- `@logicplanes/kaeso-tokens` on npm: every design value of Kaeso, from the pure white and pure black canvases, a tint-free grey ramp, status and chart colours and the type scale to sizes, radii, elevation, control material and motion; as CSS variables, a Tailwind CSS v4 theme in which only token values exist, TypeScript constants and JSON; with contrast tested for every text role, status colour and chart colour in both modes.
- `@logicplanes/kaeso-ui` on npm: 73 component entry points on Base UI and Tailwind CSS v4, from the app frame, sidebar, buttons and inputs to menus, dialogs, tables, settings groups, code blocks, Markdown and a command palette, with popups, such as the sidebar menus and date pickers, that load their code in the background once the page is idle, so the first press opens them at once; charts drawn as React SVG; Kaeso's own composites for models, providers, keys, status codes and the Playground.
- Keyboard access throughout: a Skip to content link in every app frame, dialogs that open on their first field or their safe action, `LayerDialog` moving focus into the layer it shows and Back returning it to the row or button that opened the layer (lower layers keep their state and scroll position, and ⌘/Ctrl+Enter keeps submitting), and `List` as a WAI-ARIA grid with one tab stop, where the arrows or `j` and `k` move, Space or `x` selects, Shift extends, Enter opens and the right arrow reaches a row's actions.
- `@logicplanes/kaeso-ui/i18n` with every library text in English, German and Simplified Chinese, `@logicplanes/kaeso-ui/format` for numbers, money, tokens and dates (compact token counts keep three significant digits in every language, and amounts too small to show read as less than the smallest one, such as "< $0.000001"), and `@logicplanes/kaeso-ui/theme` for light, dark and system themes without a flash on load.
- Inter and Geist Mono included, one entry point per component, and rules for coding agents shipped in the package: `AGENTS.md`, the design foundations and a generated registry of every component, prop and variant.
- The showcase at [ui.kaeso.app](https://ui.kaeso.app): every component with a live demo and its props, in light and dark, with every page built in English, German and Simplified Chinese at its own address.

#### Documentation

- [docs.kaeso.app](https://docs.kaeso.app) in English, German and Simplified Chinese: getting started, self-hosting, the console, the model API, the Platform API and errors, concepts such as the request flow, format translation and rights, and development of Kaeso itself.
- Pages are Markdown files with links between files checked at build time, GitHub's heading anchors and alerts, images from the pages' own folder, raw HTML kept as text, and only http, https and mailto links out.
- Search with ⌘K or Ctrl+K, the console's frame and themes, an HTML file per page and language with canonical addresses and alternates, a 404 page per language and a sitemap, for any static host.
- Bundle budgets of 216 kB for the frame and 24 kB for each page's content.

#### Self-hosting

- One binary, `kaeso`: `serve`, `migrate`, `master-key generate` and `rewrap`, `setup-link`, `user reset-2fa`, `healthcheck`, which probes the configured listen address, and `openapi`.
- Configuration through `KAESO_*` variables or a TOML file, with secrets from files, validated at startup ([configuration](https://docs.kaeso.app/self-hosting/configuration)): `server.header_read_timeout` (default 30s), which closes connections that are slow to send headers or sit idle, trusted proxies, limits on request bodies and on provider responses, a throttle on failed API key lookups per client address, and email over SMTP or only logged.
- Several gateway instances behind one proxy, sharing PostgreSQL, ClickHouse and Valkey.
- One initial schema of nine PostgreSQL and two ClickHouse migrations, run at startup under a lock; migrations only move forward.
- `/healthz`, `/readyz`, Prometheus metrics on a separate port, including `kaeso_usage_rows_dropped_total` for usage rows PostgreSQL refuses for good, and structured JSON logs.
- A graceful shutdown that finishes requests in progress, writes the last usage and request logs and sends queued emails.
- Non-root images for linux/amd64 and linux/arm64, with provenance and a software bill of materials: `ghcr.io/logicplanes/kaeso-gateway` on a distroless base, and `ghcr.io/logicplanes/kaeso-console`, served by Caddy with a strict content security policy.
- A one-file Docker Compose package with Caddy, PostgreSQL, ClickHouse and Valkey, attached to every release with an example configuration file ([self-hosting](https://docs.kaeso.app/self-hosting)). It asks for a password for each store, `POSTGRES_PASSWORD`, `POSTGRES_SUPERUSER_PASSWORD`, `CLICKHOUSE_PASSWORD` and `VALKEY_PASSWORD`, and for `KAESO_DOMAIN`.
- A hardened package: the gateway signs in to PostgreSQL as an application role that is not a superuser, ClickHouse's user can't manage users and grants, Valkey requires a password, containers can't gain privileges and run without Linux capabilities (Caddy keeps only the right to bind ports 80 and 443, the gateway has a read-only file system), third-party images are pinned by version and digest, and Caddy sends `Strict-Transport-Security`.

#### Quality

- Unit and integration tests against real PostgreSQL, ClickHouse and Valkey, with line coverage gates for the gateway and KPP and coverage thresholds for the UI library, the tokens, the console and the documentation site.
- The official `openai` and `anthropic` Python SDKs against KPP's encoders, against the gateway with a mock provider built from KPP's fixtures, and against a fresh install of the Compose package.
- A fixture corpus with provenance for every format, a cross-format golden matrix, property tests, fuzz targets for every decoder and benchmarks.
- Playwright suites for the console against a stack of its own, and for the documentation site and the showcase with accessibility checks in both themes.
- KPP's crates checked and tested with the oldest Rust version they declare, and the examples in their READMEs run as doctests.
- Dependency audits, MIT-compatible licences checked for every dependency and every shipped bundle, and a check that the code has no comments.

#### Release

- A Release workflow that runs only from `prod`: it prepares the version changes and the changelog without write access to the repository, lets only jobs that run nothing but git push the release commit and the tag, syncs the release commit back to `dev`, and pins every action by commit SHA.

[Unreleased]: https://github.com/logicplanes/kaeso/compare/v0.12.10...HEAD
[0.12.10]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.10
[0.12.9]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.9
[0.12.8]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.8
[0.12.7]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.7
[0.12.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.6
[0.12.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.5
[0.12.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.4
[0.12.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.3
[0.12.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.2
[0.12.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.1
[0.12.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.12.0
[0.11.9]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.9
[0.11.8]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.8
[0.11.7]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.7
[0.11.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.6
[0.11.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.5
[0.11.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.4
[0.11.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.3
[0.11.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.2
[0.11.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.1
[0.11.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.11.0
[0.10.7]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.7
[0.10.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.6
[0.10.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.5
[0.10.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.4
[0.10.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.3
[0.10.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.2
[0.10.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.1
[0.10.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.10.0
[0.9.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.9.0
[0.8.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.8.1
[0.8.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.8.0
[0.7.9]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.9
[0.7.8]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.8
[0.7.7]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.7
[0.7.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.6
[0.7.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.5
[0.7.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.4
[0.7.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.3
[0.7.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.2
[0.7.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.1
[0.7.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.7.0
[0.6.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.6.0
[0.5.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.6
[0.5.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.5
[0.5.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.4
[0.5.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.3
[0.5.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.2
[0.5.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.1
[0.5.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.5.0
[0.4.8]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.8
[0.4.7]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.7
[0.4.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.6
[0.4.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.5
[0.4.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.4
[0.4.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.3
[0.4.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.2
[0.4.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.1
[0.4.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.4.0
[0.3.9]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.9
[0.3.8]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.8
[0.3.7]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.7
[0.3.6]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.6
[0.3.5]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.5
[0.3.4]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.4
[0.3.3]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.3
[0.3.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.2
[0.3.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.1
[0.3.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.3.0
[0.2.2]: https://github.com/logicplanes/kaeso/releases/tag/v0.2.2
[0.2.1]: https://github.com/logicplanes/kaeso/releases/tag/v0.2.1
[0.2.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.2.0
[0.1.0]: https://github.com/logicplanes/kaeso/releases/tag/v0.1.0

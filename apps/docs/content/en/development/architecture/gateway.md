---
title: Gateway
description: The request path, the crates, the configuration and the rules the gateway's Rust code follows.
order: 1
---

The gateway is the one server of an install, built from the Rust workspace in `crates/` into one binary, `kaeso-instance`. Apps call it with the official OpenAI and Anthropic SDKs or Google's Gen AI SDK, and the console and scripts manage it through the Platform API. [Request flow](../../concepts/request-flow.md) describes a request from the outside; this page describes the inside.

## The request path

A model request passes the same steps in the same order:

```mermaid
sequenceDiagram
  accTitle: The model API's request path
  accDescr: The model API checks the key, decodes the request with KPP, resolves the model, checks the limits, picks the provider key, encodes the request with KPP and sends it. It decodes the reply and encodes it for the app with KPP, replies, and then charges usage in Valkey and PostgreSQL and logs the request in ClickHouse.
  participant App
  participant Gateway as model_api
  participant KPP
  participant Provider
  participant Stores
  App->>Gateway: Request on /v1
  Note over Gateway: Check the key
  Gateway->>KPP: decode
  Note over Gateway: Resolve the model<br>Check the limits<br>Pick the provider key
  Gateway->>KPP: encode
  Gateway->>Provider: Send
  Provider-->>Gateway: Reply
  Gateway->>KPP: decode, encode
  Gateway-->>App: Reply
  Gateway->>Stores: Charge, log
```

The key, the project's catalogue, limits and log settings and the provider key a request needs come from memory. Each entry is loaded from PostgreSQL, shared with other instances through Valkey, which also tells them when it changes, and loaded again at least every 30 seconds. An entry asked for again within a second is found without a full look in the cache, and it is gone from there the moment the cache drops it (`crates/kaeso-server/src/cache/kept.rs`). An entry a request read within the last hour is loaded again in the background before it runs out, and of those read within the last day the 64 of each kind that were read last, so a request after a pause doesn't wait for PostgreSQL (`crates/kaeso-server/src/cache.rs`); those refreshes take two PostgreSQL connections at a time, more only while many entries are due, and a request looks up its project's entries beside each other while its body arrives. The `account_renewal` job renews the access tokens of ChatGPT and Grok accounts used within the last week before they are due, so no request waits for the provider's sign-in service (`crates/kaeso-server/src/services/credentials.rs`).

In a project with the [response cache](../../console/response-cache.md) on, the gateway looks the encoded request up in Valkey before it sends it. A hit is decoded from its sealed entry and encoded for the app, without the provider (`crates/kaeso-server/src/services/response_cache.rs`).

The guardrails the project uses check the request before it goes out and the reply before the app gets it (`services/guardrails`, [guardrails](../../console/guardrails.md)). A project with several keys of one provider draws them by priority, then by weight (`services/key_pool.rs`). A key that was refused, ran out of credit or hit a rate limit gives way to the next for a while. With traces on, each request becomes an OpenTelemetry trace with a span for each step that called a provider (`services/otel.rs`, [traces](../../self-hosting/monitoring.md#traces)).

A Platform API request authenticates with a session cookie, an API key with platform access, a platform key or an agent's access token. Each endpoint then checks exactly one right, and a service changes PostgreSQL and writes an audit event.

| Code | Where |
| --- | --- |
| The model API (`/v1`, `/v1beta` for the Gemini format in `model_api/gemini.rs`, which also answers Gemini's paths under `/v1`, and `/v2` for ElevenLabs' voice list in `model_api/elevenlabs.rs`) | `crates/kaeso-server/src/model_api` |
| The Platform API (`/platform/v1`) | `crates/kaeso-server/src/platform` |
| The MCP server and its OAuth sign-in (`/mcp`, `/oauth`) | `crates/kaeso-server/src/mcp` |
| The MCP portal (`/mcp/{project}`) | `crates/kaeso-server/src/portal` |
| SCIM 2.0 (`/platform/v1/orgs/{org}/scim/v2`) | `crates/kaeso-server/src/scim` |
| What sources report: requests and tool calls clients made without the gateway (`/ingest`) | `crates/kaeso-server/src/ingest` |
| The services both use | `crates/kaeso-server/src/services` |

## Crates

| Crate | Job |
| --- | --- |
| `kaeso-instance` | The binary: its command line (`serve`, `migrate`, `master-key`, `setup-link`, `user`, `sso`, `config`, `mail`, `kpmr`, `tls`, `healthcheck`, `openapi`), startup and shutdown, and its allocator, mimalloc. The only crate that may use `anyhow` |
| `kaeso-server` | The routers for `/v1`, `/v1beta`, `/v2`, `/platform/v1`, `/mcp`, health and metrics, with extractors, error mapping, the OpenAPI document, CSRF checks, request ids and body limits. Also the services behind both APIs, the configuration, background jobs and telemetry |
| `kaeso-core` | Domain rules without I/O: ids, rights and roles, the key format, model resolution, the catalogue, capabilities, limits, costs and the stream reply assembler. `data/` holds the model data each release ships |
| `kaeso-store` | PostgreSQL through sqlx, ClickHouse, the Valkey connections (one for limit checks and counters, two for cache entries and kept reasoning) with the cache invalidation, and the migrations of both databases |
| `kaeso-upstream` | Provider transport: HTTP clients, auth headers, base URLs, timeouts, streaming bodies and cancellation |
| `kaeso-crypto` | Envelope encryption (AES-256-GCM), the master key ring, passwords, TOTP, the redacting secret types, the TLS settings of every connection Kaeso opens, hybrid post-quantum key exchange first, and the Ed25519 and ML-DSA-87 signature checks of the KPMR catalogue and releases |
| `kaeso-mail` | SMTP delivery and every email, in three languages ([emails](emails.md)) |
| `kaeso-update` | Updates without I/O: the release manifest, the update policy, the updater's protocol and the gateway settings a release refuses that an earlier one took ([updates](updates.md)) |
| `kaeso-file` | A configuration file with everything a gateway serves, `kaeso.toml`, without I/O: reads and checks it, names every mistake with its line and column, and turns it into the types of `kaeso-core`. The gateway doesn't read such a file yet |
| `kaeso-mcp` | MCP messages without I/O: the JSON-RPC envelope that keeps every member as written, protocol versions, request metadata, header checks, error codes and the names tools get outside Kaeso |
| `kaeso-updater` | The optional updater, the only part of Kaeso that talks to Docker ([updates](updates.md)) |
| `kaeso-testkit` | Test-only: development and test databases, the mock provider built from KPP's fixtures, and a mock identity provider |
| `kaeso-bench` | The [gateway benchmark](../benchmark.md): the whole gateway in a process of its own, between real clients and the mock provider |
| `kaeso-kpp`, `kaeso-codecs` | KPP's types and codecs ([KPP internals](../kpp/index.md)) |
| `kpp-conformance` | The server behind the [SDK conformance suite](../testing.md#sdk-conformance) |
| `xtask` | `cargo xtask kpmr` refreshes the model data, and `cargo xtask record` [records provider responses](../kpp/fixtures.md#recording-live-responses) |

Every crate takes its version, edition and lints from the root `Cargo.toml`. Only `kaeso-kpp` and `kaeso-codecs` are published to crates.io.

## Rules

Every change to the gateway follows these rules, and lints and tests enforce most of them.

1. **Wire formats live only in KPP.** The gateway never parses or builds OpenAI, Anthropic or Gemini JSON by hand; `kaeso_codecs::dispatch` does. The gateway's own JSON is the Platform API and its error envelope.
2. **No passthrough.** Every model request is decoded to KPP and encoded again, even when the app and the provider speak the same format.
3. **Retries and fallbacks only where they are set.** A failed provider call fails, in the app's format, unless the step's or the project's retries try it again after a short-lived failure, or an alias's route falls back on that failure ([alias routes](../../concepts/alias-routes.md)).
4. **Never drop data silently.** What KPP refuses (`Unsupported`) goes back to the app as an error in its own format, before anything reaches a provider. A `KppError` is never caught and ignored.
5. **No panics in library crates.** No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, panicking indexing or `unsafe` outside tests and the binary's startup. The workspace lints and `#![forbid(unsafe_code)]` enforce it.
6. **Secrets never leave memory unprotected.** Provider keys, master keys, API key secrets, session ids, sign-in tokens, TOTP secrets and passwords live in redacting wrapper types. They are never logged, traced, printed, stored in ClickHouse, returned by an API or put into an error message.
7. **Money is never a float.** Use `rust_decimal::Decimal` in Rust, `NUMERIC` in PostgreSQL and `Decimal` in ClickHouse. Live spend counters in Valkey are integer nano-dollars, rounded up.
8. **One right per endpoint, every change audited.** Every Platform API endpoint checks exactly one right from `crates/kaeso-core/src/rights/catalogue.rs` ([rights](../../concepts/rights.md)), except `me/*` and `auth/*`. `instance/*` checks the instance admin flag. Routes are registered with their right, so a missing check fails a test.
9. **Organizations are isolated.** Every query that reads an organization's data filters by the organization from the authenticated context, never from user input alone.
10. **Migrations only move forward.** They run at startup under a lock, from `crates/kaeso-store/migrations/postgres` and `crates/kaeso-store/migrations/clickhouse`. A released file is never edited, so a schema change is a new file. A migration that needs a manual step makes the release a major one.
11. **The OpenAPI document is generated.** Operation summaries and descriptions go in `#[utoipa::path(summary = …, description = …)]`, type descriptions in `#[schema(description = …)]`, and descriptions of fields, variants and query parameters in `#[doc = "…"]`. Write the document again with `cargo run -q -p kaeso-instance -- openapi > openapi.json`.
12. **Tests are deterministic.** Clocks and random sources are injected, and nothing sleeps to synchronise; tests poll with deadlines.

## Configuration

Every setting is one row of the table in `crates/kaeso-server/src/config/settings.rs`: its TOML key, environment variable, type, default, whether it is a secret, and a one-sentence description. Provider settings are a single pattern row, `providers.<id>.<field>`. The table repeats it for every provider in `crates/kaeso-core/src/provider.rs` and every field in `PROVIDER_FIELDS`.

`config/load.rs` merges the defaults, the TOML file named by `KAESO_CONFIG` and the `KAESO_*` variables, including `_FILE` variables for secrets. It reads the file with the `toml` crate, durations such as `30s` or `1h 30m` with `config/duration.rs` and sizes with `config/size.rs`, and every error names its setting. An empty `KAESO_CONFIG` counts as unset. A configuration crate such as figment would be a second source of truth for keys and defaults.

Tests check that every variable follows its key and maps back, and that variable names can't collide. They also check that required settings and secrets have no default, and that `deploy/kaeso.example.toml` sets every setting but the secrets to its default. They also render the table into a reviewed snapshot. A change to a setting changes that snapshot, and [configuration](../../self-hosting/configuration.md) is updated from it.

## Provider ids

A provider id is lowercase letters and digits with single hyphens between them, `^[a-z0-9]+(-[a-z0-9]+)*$`. The rule lives in `ProviderId` and `ID_PATTERN` in `crates/kaeso-core/src/provider.rs`, and every id that enters the gateway goes through it. That covers configuration keys and variables, provider keys and catalogue models in the Platform API, and the KPMR import.

A compile-time check holds every id in `PROVIDERS` to the rule. The PostgreSQL CHECK constraints on the `provider` columns use the same pattern, which a store test compares. Another test checks every provider in the shipped KPMR snapshot.

## Custom providers

An organization's own providers live in the `custom_providers` table, one row per organization and id. `OrgProviders` in `crates/kaeso-core/src/providers.rs` resolves an id to a `ProviderRef`: the organization's custom provider first, then the built-in one, so a built-in provider a later release adds under a taken id never receives that organization's keys. The request path never queries for it: the project's cached `ProjectModels` carries its organization's custom providers, and every change to one forgets the cached models of the organization's projects.

A custom provider speaks the plain dialect, `ChatProfile::OPENAI` for Chat Completions, with no refused-key messages and no account sign-in. Its calls go through `kaeso_upstream::guard`, the same address check OIDC discovery uses. The resolver checks every address a name resolves to on each new connection, `check_literal` checks an IP address in the URL before each call, and guarded clients use no proxy and their own connection pool. Metrics label every custom provider `custom`; request logs and usage keep its id.

## Model data

`crates/kaeso-core/data/kpmr.json` is a snapshot of the [KPMR](../../kpmr/index.md) catalogue in format 1, for the providers Kaeso calls, so a fresh install works without network access. Its `provider_ids` list every provider KPMR knows, which a custom provider can't take. The folder's `README.md` records the snapshot's revision, when KPMR generated it and its SHA-256.

`kaeso_core::kpmr` reads a catalogue: it checks the format, keeps the providers Kaeso calls, skips a model that doesn't parse or prices in another unit, and verifies the Ed25519 signature against the trusted keys. `Fields::from_kpmr` turns a model into catalogue fields. KPMR writes a modality list it doesn't know as empty, so an empty `modalities.input` or `modalities.output` reads as unknown, like a missing one, except the output of a model of kind `decision`; the capability check refuses no input or output an unknown list might allow, and the provider answers. Besides names, prices, limits and capabilities, KPMR gives these:

| Field | From | Meaning |
| --- | --- | --- |
| `adaptive_thinking` | `reasoning.adaptive_thinking` | Anthropic models: whether the model accepts `thinking: {type: "adaptive"}`. With `false`, KPP turns an effort from another format into a thinking budget |
| `thinking_binding` | `reasoning.thinking_binding` | `true` for an Anthropic model that checks a replayed thinking block against the conversation that produced it (preserved thinking, such as Claude Fable 5.1, Opus 5.5, Sonnet 5.5 and Haiku 5.5). For such a model, a request from another format that replays Claude's thinking, and an Anthropic Messages app's request whose history calls a tool it no longer declares, or whose thinking Claude refused because something before it changed, ask Anthropic to drop a block whose conversation changed ([Anthropic Messages](../kpp/anthropic-messages.md)). It takes effect only with adaptive thinking, which `block_binding` needs. Absent means it doesn't check |
| `forced_tool_choice` | `capabilities.forced_tool_choice` | `false` for a model that refuses a forced tool choice (Anthropic's `tool_choice` `any` or `tool`), so the gateway refuses `required`, `any` or a named tool before it calls the provider. Absent means the model takes one |
| `efforts` | `reasoning.efforts` | The effort levels the model supports; levels this version doesn't know are left out |
| `egress_dialect` | `gateway.egress_dialect` | The format Kaeso sends: one of the provider's dialects, by default its generation dialect (`openai_responses` for OpenAI). A model of kind `embedding` is sent as Embeddings when its provider has that format. Without one, a generation or token count in a dialect the provider lists in `Provider::native` for the model goes in the app's own dialect (`pipeline::native_egress`) |
| `cache_write_1h_price` | `pricing.cache_write_1h` | The price of a one-hour cache write; absent, or dropped when an override sets the input price, means twice the input price |
| `price_tiers` | `pricing.tiers` | Prices for long prompts: each tier's prices apply to every token of a request, output included, whose prompt, cached tokens included, is longer than its `context_above` tokens. `kaeso_core::cost::prices_for_prompt` picks the highest tier the prompt exceeds; a price the tier leaves out is the base price, and its one-hour cache write is twice the tier's input price unless one is set by hand. An override that sets the input, output, cache read or cache write price without tiers drops KPMR's, and one KPMR tier that doesn't parse is skipped alone |
| `input_image_price`, `output_image_price`, `cache_read_image_price` | `pricing.input_image`, `pricing.output_image`, `pricing.cache_read_image` | Prices per million image tokens. Image tokens are the share of a request's input, output or cache reads that the provider reports as images (`Usage::input_image_tokens` and its siblings); they cost these prices, and the input, output or cache read price without them. With an image output price, `output_price` is the price of text output. An override that sets a token price without any image price drops KPMR's |
| `input_audio_price`, `output_audio_price`, `cache_read_audio_price` | `pricing.input_audio`, `pricing.output_audio`, `pricing.cache_read_audio` | Prices per million audio tokens: the share of input, output and cache reads the provider reports as audio (`Usage::input_audio_tokens`, `output_audio_tokens`, `cache_read_audio_tokens`), such as a transcribe model's audio or `gpt-4o-mini-tts`'s speech; without them, the input, output and cache-read prices. An override that sets a token price without an audio price drops KPMR's |
| `reasoning_price` | `pricing.reasoning` | The price per million reasoning tokens: the share of output the provider reports as reasoning (`Usage::reasoning_tokens`), after image and audio output; without it, the output price. A budget's worst case holds the output at the dearer of the two. An override that sets a token price without a reasoning price drops KPMR's |
| `unit_prices` | `pricing.per_unit` and `pricing.per_unit_strict` | Prices per image, megapixel, second, minute, hour, million characters, video or million video tokens, of the `input`, the `output` or a realtime `session`, for the requests whose `size`, `quality`, `resolution`, `audio` (video with sound), `duration` (a video's length in seconds), `mode`, `style`, `voice_control`, `input_video`, `max_pixels` (an image up to that many pixels) and `duration_above` (clips longer than that many seconds) match; `minimum_seconds` is the least a request is billed for, such as Groq's 10 seconds. Speech counts its characters, a transcript the length of its audio, a sound or music its length, a video job the video tokens its provider reports, a realtime session its length. `kaeso_core::cost::media_cost` multiplies them by a request's `MediaUnits` and adds them to its token cost. Of the prices whose known conditions match, it takes the one that matches most, then the narrowest range; for a condition the request doesn't name, the lowest of those that match the rest most. `mode`, `style`, voices and Kling's `sound` come from the request's extras (`kaeso_core::cost::video_settings`, `image_style`). An own token price without unit prices drops KPMR's, except the one per search. An own price per search leaves KPMR's other unit prices, and an own price per another unit leaves KPMR's per search. One unit price of `per_unit` that doesn't parse is skipped alone; one of `per_unit_strict` with a field or unit Kaeso doesn't know drops that whole list ([strict prices per unit](../../kpmr/catalogue.md#strict-prices-per-unit)). A price `per = "search"` is the fee per web search the provider ran (`Usage::web_searches`), such as Anthropic's and OpenAI's $0.01; a reply with searches and no such price is logged with a partly unknown cost. A price `per = "query"`, of the `input` only, is a rerank's price per query (`MediaUnits::queries`): the search units the reply reports, else `cost::rerank_queries`, one for every 100 documents at the providers that bill so and one a request elsewhere. Megapixels of `input` are those the headers of the request's uploaded images state (`cost::input_pixels`); a linked image leaves them unknown, so the cost is partly unknown and a budget's worst case unbounded. |
| `decisions` | `kind`, `decisions` | What a decision model answers: `only` for KPMR's kind `decision`, then `question_types`, `max_questions`, `max_options`, `max_levels` and `max_images`. Decisions don't follow `egress_dialect`: each provider's `Provider.decisions` table names the format and profile it takes them in, as `images` and `videos` do for media, so `gpt-6-luna` is a chat model and a decision model under one id |
| `lifecycle` | `lifecycle` | When the provider announced, deprecates and shuts down the model, and its replacement; the `model_lifecycle` job and the console's retiring models read it ([model lifecycle](../../concepts/model-lifecycle.md#what-kpmr-publishes)) |

A catalogue entry's value is its override, else KPMR's. Unless `KAESO_KPMR_SYNC` is `false`, the `kpmr_sync` job checks every minute whether the gateway is due to ask KPMR again, by `KAESO_KPMR_INTERVAL` or the catalogue's `refresh_seconds`. It sends the stored ETag, takes `304` as unchanged, refuses a catalogue no trusted key signed, and stores the result with its ETag in PostgreSQL. A `503` or `429` with `Retry-After` makes the job's loop run it again after that long (`JobError::retry_in`), and a `400` to the provider filter is asked once more without it. Other instances reload it through Valkey. At startup, the newer of the stored and the built-in snapshot wins. Data stored by a release with fewer providers or fields gets the missing providers from the built-in snapshot and is fetched again right away, even when KPMR hasn't changed.

Refresh the snapshot before a release:

```bash
cargo xtask kpmr
```

The task downloads `https://kpmr.kaeso.app/v1/catalogue` for the providers Kaeso calls, verifies its signature against the built-in key and checks that the gateway reads every model. `--url` or `KPMR_URL` changes the address, and `--public-keys` or `KPMR_PUBLIC_KEYS` trusts more keys. It then writes the catalogue exactly as KPMR sent it and the table in `crates/kaeso-core/data/README.md`, and a test checks that the two agree.

## Background jobs

Every gateway runs the jobs in `crates/kaeso-server/src/jobs/mod.rs`, each first after a random wait of up to 30 seconds and then on its interval. Each job takes a PostgreSQL advisory lock, so one gateway of an install runs it at a time and the others skip that round. One connection beside the pool holds all the locks of a gateway (`crates/kaeso-store/src/pg/advisory.rs`). `kaeso_job_runs_total` counts each run by its outcome.

| Job | Every | What it does |
| --- | --- | --- |
| `webhooks` | 5 seconds | Sends the webhook deliveries that are due ([webhooks](../../console/webhooks.md)) |
| `log_jobs` | 30 seconds | Deletes ranges of request logs and shortens their retention in ClickHouse |
| `account_renewal` | 1 minute | Renews the access tokens of ChatGPT and Grok accounts before they are due |
| `media_jobs` | 1 minute | Asks the providers about started videos and image generations nobody has billed yet, bills the ones that ended and renews what the running ones hold of hard budgets ([videos](../../api/videos.md#costs-and-logs)) |
| `notifications` | 1 minute | At 8:31 in the instance's time zone, sends the waiting digests, the monthly cost reports and the weekly summaries ([emails](emails.md#notifications)) |
| `mcp_sync` | 1 minute | Syncs the tools of each MCP server whose `mcp_servers.sync_interval` has passed |
| `update_check` | 1 minute | Checks for releases when one is due and starts an automatic update ([updates](updates.md)); then reads what Kaeso's maintainers announce |
| `batches` | 5 minutes | Asks the providers about open batches and records their usage |
| `kpmr_sync` | 1 minute | Fetches the model data when it is due ([model data](#model-data)) |
| `exchange_rates` | 5 minutes | Fetches the ECB's reference rates 6 hours after the last fetch that worked, or 15 minutes after one that failed ([currencies](../../concepts/currencies.md)) |
| `model_lines` | 10 minutes | Moves each project's model lines to the provider's newest model, by their policy |
| `org_deletion` | 10 minutes | Deletes the organizations whose deletion is due |
| `cleanup` | 1 hour | Deletes stale sessions, tokens and invitations, old agent activity and webhook deliveries, announcements that have ended, and the ids of usage writes and what was noted of stored responses after 30 days, removes limits that keys archived by an earlier release left behind, and revokes unused agents |
| `key_expiry_warnings` | 1 hour | Emails 7 days and 1 day before an API key or platform key expires |
| `model_lifecycle` | 1 hour | Sends model shutdown announcements and warnings, and on a shutdown day moves to or adds the replacement ([model lifecycle](../../concepts/model-lifecycle.md)) |

## Usage and request logs

The model API hands every finished request to one sink. It adds the request's usage to a batch in memory, keyed by day, project, key, member, model, route and the provider key that paid, and writes the batch to PostgreSQL's `usage_daily` every 10 seconds. The same sink charges the limit counters in Valkey, which are rebuilt from `usage_daily` and the batch. A rebuild waits for the requests between adding to the batch and charging (`limits::Charging`), so it counts each of them once. The statement that reads the sums also says which of the gateway's writes they hold, and the rebuild adds the others from memory (`usage::Reading`), so a write that ends meanwhile, or whose answer was lost, counts once too. Before it reads, it marks the counters that are missing and has the other gateways write what they hold (`limits::others`, on a channel of its own, since a release that doesn't know a message drops its caches). A charge that finds a mark is kept beside it under the id of its write, and the rebuild adds those whose write the sums don't hold. A gateway has one question out at a time, and requests that need one meanwhile share the next, so a day's first minute doesn't put a question for every budget. Without an answer of every gateway, or when the question can't be put, `limits::raise` compares once more 15 seconds later and never lowers a counter. A request is charged under the limits that stand at its end, or, when they can't be read then, under those it began with (`Outcome::limits`); the counters of any other limit it may belong to are dropped before they are read again (`Distrusted`). The Usage pages, the Platform API's `usage` endpoints and the instance's organization totals read only `usage_daily`, or by the instance's days the view `usage_local_days`.

`usage_daily` has UTC days. Beside it, `usage_zone_days` has those of the instance's time zone (`kaeso_store::pg::zone_days`), which each write adds to in the same transaction; `usage_local_days` takes the days before `usage_zone_runs.since` from the first and the others from the second. A zone is a run: the job `usage_days` counts it from the quarter hours, a day a step, from the latest back to the first whose quarter hours are kept, beside the run that is shown, and then puts it in its place at once. Each step holds the lock every write of usage shares (`locks::USAGE_ZONE`), for as long as one day takes, and leaves behind how far it came, so a gateway that stops loses nothing and a zone that changes meanwhile starts a new run. Quarter hours don't know the formats, the paying key, media and unpriced requests, so rows of a day that differ only in these are divided in proportion. Afterwards the job, each minute, compares today, yesterday and one older day in turn with their quarter hours, and counts a day that differs again as a whole: during an update a gateway of an earlier release writes only the other tables, and it may deliver late. A difference that stays after counting is kept in `usage_zone_gaps`, with one warning in the log, and the day is left alone until the difference is another one. An install in UTC has no run and writes nothing more.

Each flush is one transaction under a UUID that `usage_writes` records first (`add_usage_once`), with the tool calls counted beside it. The id of a write is fixed when its batch opens: each shard of the batch keeps it beside what it counts, and every flush closes the open batch and opens the next. A write that fails because PostgreSQL is unavailable or conflicts keeps its rows and id and goes again first, so a write whose answer was lost adds nothing the second time; a batch closed while one waits joins the next write no try has reached yet, so two writes wait, not one more per flush. One PostgreSQL refuses for its data is split into one write per row under ids derived from the batch's. Every row a shard counts is also handed to the journal (`services/usage/spool.rs`) under the open batch's id, in the same locked step, where rows of one key and model add up. A task batches rows for 50 milliseconds from the first notification, including time spent waiting for a previous sync. It then appends them as one line a write to `journal-<uuid>/<write id>.jsonl` in the spool folder and syncs it; a write goes to PostgreSQL only once its lines are on disk, and its file goes once it is written. The gateway holds the folder's `lock` file locked (`flock`) for as long as it runs, so it is released however the process ends. A start reads, in the background, the journals whose lock it can take, adding up the lines of each write into the write its gateway took, and the files an earlier version wrote at shutdown; it removes each file once every write from it is done. At shutdown, `usage::flush_at_shutdown` waits for a write under way, then retries for 10 seconds beside the request log's last flush, and leaves what is left in the journal.

A scoped limit's counter key carries its scope (`Limit::counter`). When the scope changes, the limit counts on a new counter rebuilt from what the new scope used. Reservations of requests, jobs and batches in flight stay under `Limit::holds`, one key per limit and period. They keep counting when a scope widens, and whoever made them releases them there.

An organization's limits are a cached list of their own beside each project's, and a request counts against those that count its project (`Limit::counts`). Their counters rebuild from `usage_daily` across the organization, narrowed to their projects and scope.

The same flush also writes `usage_quarter_hours`, by UTC quarter hour (every zone's offset is a multiple of 15 minutes) and without the provider key, and the daily cleanup drops its rows after 95 days. The `overview` routes read today and its usual day from it, as days of the instance's time zone (`kaeso_core::calendar`) with 92 or 100 quarters when the clocks change, and keep the past days in memory for a quarter of an hour, as they no longer change. A limit's window (`Limit::start`, `Limit::instance`) is a calendar period in the organization's time zone, resolved when the limits load, or for a rolling one the last hours or days in whole UTC hours. A window that starts at UTC midnight, such as every daily and monthly limit in UTC with the default start, keeps the counter key and the `usage_daily` rebuild it always had, until its zone first changes: from then on a window's key carries when the zone last changed (`Limit::zone_changed`, kept by triggers on `organizations` and `instance_settings`), so a zone that comes back counts afresh. Others rebuild from `usage_quarter_hours` from the window's start, or from `usage_quarter_hours_since` and the whole days in `usage_daily` before it when the window reaches back further. A rolling counter is a hash of hourly fields that admission sums and trims (`REBUILD_ROLLING` fills it from `used_by_hour`); its reservations are also kept by the hour they began in, so those of an hour the window has left stop counting, except a batch's, which is charged as its results settle. A counter's key carries the zone's change (`Limit::instance`), while reservations stay under the window alone (`Limit::window`), so a zone edit that leaves the window in place keeps them. Alerts of such windows are deduplicated in `limit_alerts_sent` by the window's start.

Request logs go to ClickHouse's `request_log` and `request_content` through their own buffer. Without `clickhouse.url`, `AppState::clickhouse` is `None`: the gateway runs no ClickHouse migrations, starts no log writer, keeps no bodies for logging, and the logs endpoints answer `404`. A request body in the Anthropic Messages, Chat Completions, Responses or Gemini format keeps each history element of 512 bytes or more (`system`/`instructions`/`systemInstruction`, each message or input item, each tool) once per project in `request_content_part`, under the first 16 bytes of its SHA-256, and holds `{"$kaeso_part":"<hash>"}` in its place; `request_parts` counts them, and reading splices them back byte for byte. A per-project cache of written hashes writes a part again at most once an hour, and range deletion keeps a part whose `last_at` lies within an hour of the range's end. Until a part is written, the rows that wait with it share one copy, which counts once toward `logs.buffer_size`; the writer's batches skip ClickHouse's asynchronous inserts, which would keep them waiting. ClickHouse migration 0007 dropped ClickHouse's own `usage_daily` once usage moved to PostgreSQL. Tool calls through the MCP portal go to `tool_calls` and `tool_call_content`.

A video job outlives the request that starts it, so PostgreSQL's `videos` table keeps each one: its project, the provider's job id, the provider key and prices it started with, and the status last seen. Starting a job logs it at no cost. The first retrieve or download that sees the job end sets `accounted_at` in one conditional `UPDATE`, and only the request that set it hands the finished job to the sink, so concurrent requests bill a video once ([Videos API](../../api/videos.md#costs-and-logs)). The `media_jobs` job asks about the unbilled ones every minute for a day; then it asks once more and ends a job still running, or one it can't ask about, as failed in the same conditional `UPDATE` (`end_overdue`), the latter without units, which `kaeso-cost` reads as unknown. ElevenLabs image generations in `image_generations` work the same way.

## Running requests

Each gateway keeps the requests it serves now in `services::running::Running`: 64 shards of a map from request id to an entry, each behind its own lock. A request adds its entry when it arrives, and its `Live` handle removes it when dropped, so every way out takes it out: a reply, an error, an app that hangs up, a shutdown or a panic. The handle records the status first when there is one, else 499. A request's progress is a single atomic store: the phase, the first output and, once per streamed batch, the estimated output tokens. Only a try that is sent takes a short lock, on the entry's model and provider, so the request path waits on no watcher and allocates nothing per token. While a console watches, on this gateway or on another one, an ended entry stays 10 seconds, at most 128 a shard, so the console still learns its status; with nobody watching, an ended request leaves nothing behind.

`GET …/logs/running` streams them as server-sent events. Each stream ticks every 250 ms, reads its project's entries, applies the request log's filters, and writes an event only when something changed: new or changed requests in full, output that grew as `progress`, and ended requests with their status. A gateway serves at most 256 streams (`MAX_WATCHERS`). Each ends after two minutes, and at once when the gateway shuts down, so rights are checked again and a shutdown never waits for one.

Gateways of one install share their running requests through Valkey only while a console watches. The console's gateway marks the project in `live:w:{project}`, a hash of gateway to expiry that it renews every 2 seconds. Every 500 ms, a gateway with requests in a project that another gateway watches writes them as its field of `live:r:{project}`. A stream reads the other gateways' fields every 500 ms and leaves out those older than 2 seconds. Without Valkey, a console sees its own gateway's requests.

## Logged replies

With content logging on, the gateway stores each chat reply as the serde JSON of `kaeso_kpp::Response`, and an image, speech or transcription reply as that of `kaeso_kpp::Reply` under its kind as format 2, such as `{"format": 2, "image": {…}}`, in the `reply` column of ClickHouse's `request_content`. The console's log inspector draws it as stored. An organization may keep content for up to 36,500 days, so every later console must still read a reply logged today. Media that isn't kept is stored as `{"kaeso_media": {"media_type", "bytes", "reason"}}` in place of its base64 text, with `width` and `height` for an image; `reason` is `not_kept`, or `too_large` for a file beyond the request's 10 MiB. Kept media stays as the base64 text it arrived as.

- **The first form has no version field.** Snapshots in `crates/kaeso-server/src/services/snapshots/` pin it for representative replies, and `logged_replies_keep_the_v0_1_form` fails on a serde change to a KPP type.
- **A change to that form is a format change.** From the first change on, the gateway writes a `format` number into the reply, `2` for the second form. The console learns the new form and keeps its renderer for every older one. Accepting the changed snapshots is never enough on its own.
- **The console reads only what it knows.** It draws a reply without `format` with its current renderer, and shows a reply with any `format` value as the stored JSON with a note (`isKnownReplyForm` in `apps/console/src/features/project/logs/render.ts`).

## Settings stored as JSON

Prices, model overrides, alias routes, guardrail rules, agent protection and a custom provider's decisions API are JSON in PostgreSQL. A newer release may have written them: after someone goes back to this one, and while both run in a rolling update.

- **Read them with `kaeso_core::stored::read`,** not with `serde_json::from_value`. It leaves out the fields this release doesn't know, while the same type refuses them in the API (`deny_unknown_fields`).
- **Write them back with `stored::keeping`,** which keeps those fields in what an update changes.
- **What narrows where something applies is never left out alone.** A unit price with an unknown condition is left out whole, so what it priced has an unknown cost. The same goes for a field that narrows a price tier: add `known_items` to `price_tiers` with it, since a tier's unknown field is left out today.
- **A route with an unknown rule or step can't be read, but its alias keeps its name.** `Catalogue::resolve` refuses it, so no request reaches a model of the same name past the alias. Whatever asks which aliases use a model goes through `ProjectAliases`, which finds the models of an unreadable route by the ids in its JSON.
- **Rename a cache in Valkey** (`Caches::new`) when a type in it gains a field, a rule or a step: an older release writes its entries without it.
- **Some JSON is read whole or not at all:** a provisioned key's request, the scorers an eval runs with and the usage spool, which has a version of its own.

## Error messages

The console shows the Platform API's `message` as it is, in a toast, so every message is one short sentence:

- At most 90 characters as written in the code, placeholders included, and at most 120 once filled in. It ends with a period.
- One sentence: join two thoughts with a semicolon (`Your session has ended; sign in again.`) or drop the second. No abbreviations such as "e.g." and no line breaks.
- Say what is wrong and, when it fits, what to do. Name fields as code spans and put the field in `param`.
- No internal names, such as ClickHouse, Valkey, configuration keys or module paths, and no trailing technical detail. Log those with `tracing`.
- Internal causes, such as `ApiError::internal` and log lines, start with a lowercase letter. Messages for people start with a capital letter or a code span.

`crates/kaeso-server/tests/server/error_copy.rs` scans the code behind the Platform API and fails on a message that breaks these rules. The integration tests check every answer they receive (`crates/kaeso-server/tests/server/common/copy.rs`). The model API keeps its providers' error formats, so these rules don't apply to it.

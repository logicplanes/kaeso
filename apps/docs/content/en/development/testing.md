---
title: Testing
description: Every check a change must pass, what each test suite covers and how to run it.
order: 4
---

Every change comes with tests that assert on what a person or an app sees. Commands run from the repository root. Suites that need databases need the [development stack](stack.md).

## Before a change is done

Every change passes these:

```bash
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
```

```bash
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

Then run these for the parts you changed:

| Changed | Also run |
| --- | --- |
| KPP | The [SDK conformance suite](#sdk-conformance), `cargo test --doc -p kaeso-kpp -p kaeso-codecs` and the [fuzz targets' checks](#fuzzing) |
| The gateway | The [SDK suite](#sdk-suite) |
| `deploy/`, a Dockerfile, packaging | The [install test](#install-test) and `docker build -f deploy/console.Dockerfile .` |
| `.github/workflows` | `actionlint`, `zizmor .github/workflows` |
| `apps/desktop` | The [app for Mac's tests](#the-app-for-mac) |
| `apps/desktop-windows-linux` | The [app for Windows and Linux's tests](#the-app-for-windows-and-linux) |
| An interface | [Pictures before and after](#pictures-before-and-after) |

[Continuous integration](#continuous-integration) runs the same checks on every pull request.

### Pictures before and after

A pull request that changes what people see shows it in pictures before and after. They cover light and dark, phone and desktop width, English, German and Chinese where words change, and WebKit. For the console, `pnpm shots` takes them from the [stack with sample data](stack.md) in one go. It builds the console twice, from where your branch leaves `origin/dev` and from your checkout. It shows both with the same data and writes a table of the pictures to `apps/console/.shots/out/pictures.md`:

```bash
pnpm shots /orgs/{org}/projects/{project}/keys --languages en,de,zh-CN
```

`{org}` and `{project}` stand for the sample organization and project. `--plan` takes a module that lists pages and a step to run on each, such as opening a dialog; `pnpm shots --help` lists every option. Look at every picture at full size and fix what looks wrong before you push.

## TypeScript

| Command | Checks |
| --- | --- |
| `pnpm lint` | ESLint or oxlint in every package, with Kaeso's own rules: layout-only class names, no colours outside the tokens, no text written straight into the console. For the docs, every page with `check:content` |
| `pnpm format:check` | Prettier |
| `pnpm typecheck` | TypeScript, after building the libraries in `packages/` |
| `pnpm test` | Vitest with coverage thresholds in both libraries, the console and the docs. Then the tests of `scripts/`, among them the [version check](releasing.md#the-version-in-the-repository) |
| `pnpm i18n` | Every text of the console has German and Chinese with the same placeholders, and nothing is left over ([translations](translations.md#checking)) |
| `pnpm knip` | Unused files, exports and dependencies |
| `pnpm build` | Every production build and its bundle budgets. The documentation's build then runs `scripts/check-site.mjs`, which checks the sitemap and every page's head |
| `pnpm licenses:check` | After a build: the license of every package whose code ships ([license policy](contributing.md#add-a-dependency)) |
| `pnpm release:check` | After a build: both libraries packed as npm would, with every file they must ship, at one version |
| `pnpm e2e` | Playwright in the console, the docs and the workbench, one after another. The workbench's suite tests its build, so run `pnpm build` first |

`pnpm --filter <package> <script>` runs one package's script. The packages are `kaeso-console`, `kaeso-docs`, `kaeso-workbench`, `@logicplanes/kaeso-ui` and `@logicplanes/kaeso-tokens`. After you change a library, run `pnpm build:packages` before a filtered run. Each package's coverage thresholds are in its `vitest.config.ts`, and they only ever go up.

Playwright needs Chromium, and WebKit for the workbench's suite and the console's navigation spec, installed once:

```bash
pnpm --filter kaeso-console exec playwright install chromium webkit
pnpm --filter kaeso-workbench exec playwright install webkit
```

### The console

Unit tests run in happy-dom against the Platform API, stubbed per test (`apps/console/src/test/network.ts`, with fixtures in `src/test/fixtures/`). `renderApp(path)` mounts the whole console at an address, and `renderUi` mounts a single component.

Tests assert on what a person sees and on the requests sent, and they pass in any order. To check the order, run `pnpm --filter kaeso-console exec vitest run --sequence.shuffle`. Test files under `src/routes` start with `-`, so the route generator skips them.

The end-to-end suite never touches the development stack. It starts its own, the Compose project `kaeso-console-e2e`, with the gateway on `127.0.0.1:28080` and the console on http://localhost:3100. The stack and its data are removed when the run ends. To keep it running between runs, start it yourself and tell the suite:

```bash
node apps/console/scripts/stack.mjs up --e2e
KAESO_E2E_STACK=running pnpm --filter kaeso-console e2e
```

The specs build on each other, starting with `01-public`, which sets the install up. CI runs them in five parts, and a new spec runs in part 5 unless `PART_1`, `PART_2`, `PART_3` or `PART_4` in `.github/workflows/ci.yml` names it. The parts should take about equally long. A spec that brings its own data can run in any part, so a long one is split into files and named in shorter parts, as the phone-width and layout-shift checks are by area and width. A test fails on any error the browser reports, including a `console.error`, so specs import `test` and `expect` from `apps/console/e2e/support.ts`. Every spec runs in Chromium, and the navigation spec also in WebKit, the engine of the app for Mac.

The end-to-end suite runs the development server, which has none of the files the build splits the console into. The first-load suite opens one page of each kind in the build, in Chromium and WebKit, with the unit tests' data and no gateway, and lets the files arrive in every order that matters: a loading frame's at each step React takes while the page waits, and every other file last. Each load must end with the page's content and throw nothing:

```bash
pnpm --filter kaeso-console build
pnpm --filter kaeso-console first-load
```

A new kind of page goes into `apps/console/first-load/pages.ts`, and what it asks the gateway for into `apps/console/src/test/first-load.ts`.

### The documentation site

The unit tests and the end-to-end suite use the fixture pages in `apps/docs/e2e/fixtures/content`, never the real pages, so editing documentation never breaks a test. `pnpm --filter kaeso-docs e2e` runs Playwright, axe included, against a production build of the fixtures, in every language and at phone width. `pnpm --filter kaeso-docs check:content` and the build check the real pages. The diagram renderer's tests draw in Chromium, so `pnpm test` needs the Chromium that Playwright installs.

### The UI library and the workbench

Component tests run in happy-dom with Testing Library. The general components are tested in [logicplanes/taso](https://github.com/logicplanes/taso), Kaeso's own here.

The workbench shows every state of Kaeso's own components. Its end-to-end suite runs Playwright against its production build, so run `pnpm build` first. It checks accessibility with axe in both themes, and the keyboard and focus rings. It also checks the tokens' type scale, motion and geometry, and every component page at phone width. Its tests of the navigation and the media player run in WebKit too.

## Rust

Install the Cargo tools once:

```bash
cargo install cargo-deny cargo-llvm-cov cargo-nextest sqlx-cli --locked
```

| Command | Checks |
| --- | --- |
| `cargo fmt --all --check` | Formatting (`rustfmt.toml`) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Lints, among them no `unwrap`, `expect`, `panic!` or panicking indexing outside tests (`Cargo.toml`, `clippy.toml`) |
| `cargo test --workspace --all-features` | Every test |
| `cargo coverage-kpp` | The tests of `kaeso-kpp` and `kaeso-codecs` under `cargo llvm-cov`, with their coverage threshold |
| `cargo test --doc -p kaeso-kpp -p kaeso-codecs` | The examples in both crates' READMEs, their documentation on docs.rs, which `cargo llvm-cov` doesn't run |
| `cargo coverage-gateway` | The tests of every other crate except `kpp-conformance` and `xtask` under `cargo llvm-cov nextest`, each test in a process of its own and all of them at once, with their coverage threshold. A test still running after 5 minutes is stopped and fails |
| `cargo test -p xtask -p kpp-conformance` | The repository tasks and the conformance server, which the coverage commands leave out |
| `cargo deny check` | Licenses, advisories, bans and sources of every dependency (`deny.toml`) |
| `cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check` | KPP's stricter policy: no runtime or HTTP crates in the library |
| `cargo sqlx prepare --workspace --check` | The offline query data in `.sqlx/` matches the queries |
| `cargo run -q -p kaeso-instance -- openapi \| diff - openapi.json` | `openapi.json` is current |

The coverage commands are aliases in `.cargo/config.toml`, which also holds their thresholds and the files they leave out. Tests that need the databases fail, rather than skip, when the databases aren't there.

`cargo coverage-gateway` also runs every scenario of the [gateway benchmark](benchmark.md) at small sizes. It fails on a stream left open, a disconnect that never reaches the provider or memory that grows without bound, never on a time.

The gateway's integration tests in `crates/kaeso-server/tests/server` are one test binary with one module per file, so the gateway is linked into them once. `cargo test -p kaeso-server --test server limits::` runs the tests of `limits.rs`. A new file needs a `mod` line in `main.rs`; a test in the binary fails when the line is missing. A test that needs a process to itself, such as `crates/kaeso-server/tests/inline_media_memory.rs`, which counts every allocation of its process, stays a file in `crates/kaeso-server/tests` and so a binary of its own.

`cargo sqlx prepare --check` needs `DATABASE_URL=postgres://kaeso:kaeso@127.0.0.1:55432/kaeso` with the migrations applied. The stack's gateway applies them when it starts. Without it, run `cargo sqlx migrate run --source crates/kaeso-store/migrations/postgres`.

`kaeso-kpp` and `kaeso-codecs` name the oldest Rust they support as `rust-version` in their `Cargo.toml`, and CI tests each crate with it. To do the same, install that version with `rustup toolchain install <version>` and run `cargo +<version> test --locked -p <crate>`.

### Test databases

Every test creates its own databases on the development PostgreSQL, ClickHouse and Valkey, so tests run in parallel without sharing state. `kaeso-testkit` names them and cleans them up:

| Name | Made by | Dropped |
| --- | --- | --- |
| `t_<uuid>` | `TestServices::start` in a test, or `kaeso-testkit fresh-services --temporary` | When the test ends, also on a panic, or by the sweep |
| `dev_<uuid>` | `kaeso-testkit fresh-services`, for a gateway you [run from source](stack.md#run-the-gateway-from-source) | Only by `kaeso-testkit drop-services dev_<uuid>` |
| `tpl_<hash>` | The first test after the migrations change: a PostgreSQL database with every migration applied, which each test's database is copied from | Never; one stays for each set of migrations |

The first test in a process sweeps away `t_` databases that are older than six hours and no longer in use. To keep a failed test's databases, run it with `KAESO_TEST_KEEP_DATABASES=1`, and it prints their names.

### Snapshots and references

Some tests compare against reviewed `insta` snapshots. When one changes, review the diff and update what depends on it:

| Snapshot | Holds | Also update |
| --- | --- | --- |
| `crates/kaeso-core/src/rights/snapshots/` | Every right and built-in role | [Rights](../concepts/rights.md) |
| `crates/kaeso-server/tests/server/snapshots/` | Every setting with its default and description | [Configuration](../self-hosting/configuration.md) and `deploy/kaeso.example.toml` |
| `crates/kaeso-codecs/tests/snapshots/` | The outcomes of the cross-dialect matrix and the decision matrix | The dialect's mapping page ([KPP internals](kpp/index.md#tests)) |
| `crates/kaeso-mail/src/snapshots/` | The text and HTML of every email | |

Three more tests guard text. `crates/kaeso-server/tests/server/error_copy.rs` checks every message the Platform API can send against the [error copy rules](architecture/gateway.md#error-messages). `crates/xtask/tests/docs_paths.rs` checks that every repository path and relative link in the Markdown files at the root and in `crates/`, `deploy/`, `e2e/`, `fuzz/` and `.github/` points at something that exists. `crates/kaeso-core/tests/supported_providers.rs` checks that [supported providers](../concepts/supported-providers.md) lists every provider in `PROVIDERS` with its formats and host, in every language, so adding a provider adds a row there.

### Stability suite

`crates/kaeso-server/tests/server/stability` runs the features that work long, in the background or across gateways under the failures a live install meets:

- providers that hang, trickle, break the connection or refuse in a storm;
- PostgreSQL, ClickHouse and Valkey that stop answering, refuse, fail over or lose an answer;
- a gateway that crashes mid-operation, and two gateways that race for the same work.

Each scenario checks the same things: every state ends within a bound, nothing is billed twice or lost, nothing is sent after a cancel, and the Platform API shows what is stored. `cargo test -p kaeso-server --test server stability::` runs it.

| Tool | Does |
| --- | --- |
| `kaeso_testkit::faults::FaultProxy` | A TCP proxy in front of any server. It passes, refuses, pauses, delays or trickles bytes, breaks the open connections, freezes them as a failover does while new ones pass, stops taking in what a connection sends after a request as a hung server does, or lets a request through and loses its answer |
| `Stores` and `env_through` | A fault proxy in front of each store, and a gateway that reaches its stores through them while the test reads them directly |
| `Isolated` | Another gateway of the same install on a runtime of its own. `crash()` ends it as a killed process ends, so a test checks what the other gateway takes over |
| The mock provider's markers | A provider that hangs before it answers or mid-stream, trickles, breaks the connection or fails in a storm ([SDK suite](#sdk-suite)) |

A scenario that takes minutes, such as an eval of 10,000 items, is marked `#[ignore = "stability: nightly"]`. Every pull request runs the others with the gateway's tests. The **Stability** workflow runs all of them each night and on every push to `prod`, as this command does:

```bash
cargo nextest run --profile stability -p kaeso-server --test server --run-ignored all -E 'test(/^stability::/)'
```

## End-to-end tests

The suites in `e2e/` run the official OpenAI, Anthropic, Google Gen AI, ElevenLabs, TypeSafe and MCP Python SDKs, pinned in `e2e/requirements.txt`, against KPP's encoders, the gateway, its MCP portal, a fresh install and the Helm chart. Set up their virtual environment once:

```bash
python3 -m venv e2e/.venv
e2e/.venv/bin/pip install -r e2e/requirements.txt
```

### SDK conformance

```bash
e2e/.venv/bin/pytest -q e2e/conformance
```

This suite checks that the SDKs accept everything KPP's encoders produce. It builds and starts `kpp-conformance`, a server in `crates/kpp-conformance`, on a random port. To use a server you started with `cargo run --release -p kpp-conformance`, set `KPP_CONFORMANCE_URL=http://127.0.0.1:8787`.

```mermaid
sequenceDiagram
  accTitle: A conformance request
  accDescr: The SDK sends a request whose model names a source dialect and a fixture. The server decodes it with the endpoint's codec, decodes the fixture with the source dialect's codec into KPP, encodes that with the endpoint's codec and returns the response, stream or error for the SDK to parse.
  participant SDK
  participant Server as kpp-conformance
  SDK->>Server: Request, model "dialect:fixture"
  Note over Server: Decode with the endpoint's codec
  Note over Server: Decode the fixture with the<br>source dialect's codec into KPP
  Note over Server: Encode with the endpoint's codec
  Server-->>SDK: Response, SSE stream or error
  Note over SDK: Parses it
```

| Endpoint | Codec | SDK calls |
| --- | --- | --- |
| `POST /v1/messages` | `anthropic_messages` | `messages.create`, `messages.stream` |
| `POST /v1/messages/count_tokens` | `anthropic_messages` | `messages.count_tokens` |
| `POST /v1/chat/completions` | `openai_chat` | `chat.completions.create`, `chat.completions.stream` |
| `POST /v1/responses` | `openai_responses` | `responses.create`, `responses.stream` |
| `POST /v1/responses/input_tokens` | `openai_responses` | `responses.input_tokens.count` |
| `POST /v1/embeddings` | `openai_embeddings` | `embeddings.create` |
| `GET /v1/models`, `GET /v1/models/{id}` | `anthropic_messages` with an `anthropic-version` header, otherwise `openai_chat` | `models.list`, `models.retrieve` |
| `POST /v1beta/models/{model}:{method}` | `gemini`, or `gemini_embeddings` for `embedContent` and `batchEmbedContents` | `models.generate_content`, `models.generate_content_stream`, `models.count_tokens`, `models.embed_content` (`google-genai`) |
| `GET /v1beta/models`, `GET /v1beta/models/{id}` | `gemini` | `models.list`, `models.get` (`google-genai`) |
| `POST /v1/images/generations`, `/v1/images/edits`, `/v1/images/variations` | `openai_images` | `images.generate` (also streamed), `images.edit` with uploads, `images.create_variation` |
| `POST /v1/audio/speech` | `openai_speech` | `audio.speech.create` (audio and `stream_format="sse"`) |
| `POST /v1/audio/transcriptions`, `/v1/audio/translations` | `openai_transcriptions` | `audio.transcriptions.create` in every `response_format` and streamed, `audio.translations.create` |
| `POST /v1/systemone` | `system_one`, JSON and uploads | `system_one` with questions, assets, extra headers and body fields (`typesafe-sdk`), and its errors; an OpenAI refusal reaching it |
| `POST /v1/decisions` | `openai_decisions` | `decisions.create` with every input item, question and cache field, its errors, and System One answers crossing to it (`openai`) |
| `POST /v1beta/decisions` | `gemini_decisions` | `decisions.create` with every content block and question type, its errors and safety blocks, and answers and refusals of the other formats crossing to it (`google-genai`) |
| `/v1/videos`, `/v1/videos/{id}`, `/v1/videos/{id}/remix`, `/v1/videos/{id}/content` | `openai_videos`, answering every job fixture of every video dialect | `videos.create` (JSON and with an upload), `videos.retrieve`, `videos.remix`, `videos.list`, `videos.download_content`, `videos.delete`, `videos.poll` |

Every response and stream [fixture](kpp/fixtures.md) of every generation dialect goes through every generation endpoint, streamed and not. The tests compare what the SDK parsed with what KPP decoded (`GET /_expected`), so a translation that loses text, tool arguments or readable reasoning fails. They also check that structured output stays valid JSON and that every error fixture raises the SDK's error with the right status (`e2e/conformance/test_errors.py`): `APIStatusError` in the OpenAI and Anthropic SDKs, `APIError` in `google-genai`.

Model listings must page and filter as the SDKs expect (`e2e/conformance/test_models.py`). `GET /_scenarios` lists every scenario the server offers.

### SDK suite

```bash
e2e/.venv/bin/pytest -q e2e/sdk
```

This suite runs the SDKs against the gateway, on the development databases. It builds the gateway and `kaeso-testkit`, starts the mock provider and the gateway, and sets up users, projects, provider keys, models and API keys through the Platform API. The tests cover streaming, keepalives, tools, images, PDFs, reasoning, both directions across providers, token counting, embeddings, model listings, every error class, limits, SDK retries and disconnects. `e2e/sdk/test_google_genai_sdk.py` runs `google-genai` against `/v1`, its default version, and `/v1beta`: generation and streams on every provider, tool loops with Gemini's thought signatures and with Claude's thinking, token counts, embeddings, model listings and Gemini's error shape. `e2e/sdk/test_audio.py` runs the OpenAI SDK's speech, transcription and translation calls, on OpenAI and ElevenLabs models; `e2e/sdk/test_elevenlabs.py` runs the official `elevenlabs` SDK against Kaeso: text to speech plain, streamed and timed, speech to text, sound effects, dialogue, the model and voice listings and a refused management call. `e2e/sdk/test_videos.py` runs the OpenAI SDK's video calls against SpaceX and MiniMax jobs at the mock provider: `create_and_poll`, an uploaded first frame, downloads with `Range`, a Hailuo file id, remix, listing, delete and the refused calls.

The mock provider (`crates/kaeso-testkit/src/mock_provider.rs`) chooses its reply from markers in the request:

| Marker | Effect |
| --- | --- |
| `[mock:fixture=NAME]` in the prompt | Replies with that fixture of the provider's format; `providers/<id>/<name>` picks a provider's recording |
| `[mock:gate=NAME]` in the prompt | Holds the request until the test opens the gate |
| `[mock:steps=NAME]` in the prompt | Sends a stream's first event, then one more each time the test steps the gate |
| `[mock:gen=N]` in the prompt | Makes up a reply of N tokens, streamed as a text delta per 4 tokens at 80 tokens a second, or the rate `[mock:tps=N]` sets |
| `[mock:endless]` with `[mock:gen=N]` in the prompt | Repeats the made-up stream's text deltas without end, encoding each only when it is sent. A pace above a delta a millisecond sends each millisecond's deltas as one chunk |
| `[mock:delta=C]` with `[mock:gen=N]` in the prompt | Makes each text delta of the made-up reply at least C characters long instead of 16 |
| `[mock:events=N]` in the prompt | Sends only a stream fixture's first N events and ends the stream there; with `[mock:cut]` the connection breaks after them instead of after half the stream |
| `[mock:tag=NAME]` in the prompt | Names the stream, so `MockProvider::closed_at(NAME)` returns when it was closed before its end |
| `[mock:stall]` in the prompt | Never answers a whole reply; a stream stops after its first event and never ends |
| `[mock:slow=MS]` in the prompt | Waits MS milliseconds before each event of a stream after the first |
| `[mock:silence=MS]` in the prompt | Waits MS milliseconds after a stream's first event, once |
| `[mock:fail=MODEL FIXTURE]` in the prompt | Answers the requests for that model with that error fixture; `stall` never answers, and a third part in milliseconds answers that late |
| `[mock:choose=N]` in the prompt | Answers each choice question of a decision request with its option N, from 0, at the probability the first option gets otherwise |
| `[mock:refuse]` in the prompt | Answers every question of a decision request with a refusal |
| `[mock:flaky=NAME N FIXTURE]` in the prompt | Fails the first N requests that carry it with that error fixture, or `drop` for a broken connection, and answers the ones after |
| `[mock:key-fail=PART FIXTURE]` in the prompt | Fails the requests whose provider key contains PART, so one key of a pool fails while another answers |
| `[mock:batch-running]`, `[mock:batch-fail]` in a batch's file | Keeps the batch running, or answers that line with a 400 |
| `[mock:job=running]`, `[mock:job=unanswered]` in an xAI video's or an ElevenLabs image generation's prompt | The job answers as running whenever it is asked about, or every question about it gets a 503 |
| A model id starting with `unserved-` | The format's model not found |
| `[mock:gate=NAME]` in the provider key | Holds `GET /v1/models` and `GET /v1/models/{id}` |
| `[mock:models=absent]` in the provider key | Answers both models endpoints with a bare 404 |
| `[mock:models=list-only]` in the provider key | Answers only `GET /v1/models/{id}` with a bare 404 |
| `[mock:models=list-refuses-key]` in the provider key | Answers `GET /v1/models/{id}` with a bare 404 and `GET /v1/models` with the format's wrong-key error |
| `[mock:models=typesafe]` in the provider key | Answers `GET /v1/models` with TypeSafe's own listing and `GET /v1/models/{id}` with a bare 404, as TypeSafe does |
| `[mock:models=endless]` in the provider key | Keeps the Anthropic listing on its first page |

On Cloudflare's account paths the mock answers Clef at `…/ai/run/@cf/cloudflare/{model}` in Cloudflare's envelope; `[mock:error=NAME]` there picks the error `recorded-NAME` of `system_one/providers/cloudflare-ai-gateway/errors/`.

`MockProvider::gate()` makes a gate and returns its marker. `wait_for(n)` returns once `n` requests have reached it, and `open()` lets them all through. That is how a test holds a request in flight without a sleep.

### MCP portal suite

```bash
e2e/.venv/bin/pytest -q e2e/mcp
```

This suite runs the official MCP Python SDK against a project's [MCP portal](../concepts/mcp-portal.md), on the development databases. It starts the mock MCP server (`kaeso-testkit mock-mcp`), which wants a secret header, and the gateway. It then adds the server with that header through the Platform API. The tests list and call tools in protocol version `2026-07-28` and through the `initialize` handshake of `2025-11-25`, and find each call in the request logs. They also check that the portal refuses a tool the project left off and a key without tool access.

### Install test

```bash
e2e/.venv/bin/pytest -q e2e/install
```

This suite builds the gateway, mock provider, console and updater images and runs `deploy/compose.yaml` from a clean state, with the overrides in `e2e/install`. It completes the first-start setup and calls the install with both SDKs. It also checks that PostgreSQL and ClickHouse give the gateway no rights it doesn't need, and that Valkey refuses connections without its password.

It also starts the last release from its published `compose.yaml` and replaces it with this build, once by hand and once through the updater's runner. A third run stops the release for the switch and goes back to it, as the updater does when a switch fails. No service may turn unhealthy, and the session, the key and the request log from before must still work.

The console image also runs Caddy, as in a real install. `KAESO_TEST_GATEWAY_IMAGE`, `KAESO_TEST_MOCK_IMAGE`, `KAESO_TEST_CONSOLE_IMAGE` and `KAESO_TEST_UPDATER_IMAGE` use images that are already built.

### Kubernetes test

```bash
e2e/.venv/bin/pytest -q e2e/kubernetes
```

This suite checks the Helm chart in `deploy/helm/kaeso`. `test_chart.py` renders it with `helm template` and compares it with the Compose install it mirrors, and checks every manifest with `kubeconform`; it needs `helm`, and for that one test `kubeconform` and its schemas, which `python e2e/kubernetes/schemas.py` downloads once, each from a pinned commit. `test_kind.py` installs the chart with its bundled stores and their NetworkPolicies on the cluster of `kubectl`'s current context, such as a [kind](https://kind.sigs.k8s.io) cluster with the images loaded. It gets the setup link, sends a request to the mock provider that the request log records, checks which pods reach the stores, upgrades the install while it keeps serving, switches Valkey to one outside the release, and turns the bundled ClickHouse off and on again. A second install bundles only Valkey, in a namespace that enforces the restricted Pod Security Standard, with PostgreSQL and ClickHouse outside the release and a service account of its own for the migration. A third starts the migration before the stores, on a ClickHouse volume whose first start was interrupted. It runs only with `KAESO_TEST_KIND=1`.

## Fuzzing

`fuzz/` holds one [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) target per KPP decoder, `decode_<dialect>`, one for the SSE parser, `sse`, one for MCP messages, `mcp`, one for the audio length probe, `audio_length`, and one for the image size probe, `image_size`. The decoder targets check that every decoder accepts any bytes without panicking, and that encoding the result into every dialect doesn't panic either. The `sse` target checks that the parser yields the same items however the input is split. The `mcp` target checks that any message Kaeso reads is written back whole, also after its tool is renamed, and that header values decode to what was encoded; its seed corpus is `crates/kaeso-mcp/fixtures`. The `audio_length` target checks that any bytes give a length within a day or none, without reading past its limits. The `image_size` target checks that a size it reads is never zero and is the same when read again. The `decode_openai_realtime` target checks that any text is read as a realtime event or refused with an `error` event, and that a `session.update` is written back as it was read. `fuzz/` is a Cargo workspace of its own, so `libfuzzer-sys` never reaches the library crates.

Every change checks that the targets build, and are formatted and linted:

```bash
cargo check --manifest-path fuzz/Cargo.toml --bins
cargo fmt --all --check --manifest-path fuzz/Cargo.toml
cargo clippy --manifest-path fuzz/Cargo.toml --all-targets -- -D warnings
```

Running the targets needs a nightly toolchain and cargo-fuzz:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
```

Run a target with a corpus folder and the dialect's fixtures as the seed corpus. The `sse` target takes every fixture:

```bash
mkdir -p fuzz/corpus/decode_openai_chat
cargo +nightly fuzz run decode_openai_chat \
  fuzz/corpus/decode_openai_chat crates/kaeso-codecs/fixtures/openai_chat \
  -- -max_total_time=600 -rss_limit_mb=2048 -max_len=65536
```

The **Fuzz** workflow runs every target for 10 minutes each night, and for 30 seconds on every pull request that changes KPP, `crates/kaeso-mcp` or `fuzz/`, where two jobs share the targets. It fails on a crash and keeps the input as an artifact: `fuzz-crash-<target>` at night, `fuzz-crash-<shard>` on a pull request. A crash is written to `fuzz/artifacts/<target>/`. Reproduce it with `cargo +nightly fuzz run <target> <file>`, turn it into a regression test in the codec, then fix the codec.

## The app for Mac

The unit tests of the Kaeso app for Mac are in `apps/desktop/KaesoTests`. They need Xcode 26 or later and [XcodeGen](https://github.com/yonaskolb/XcodeGen), which writes the Xcode project from `project.yml`. Generate the project, then run the tests, signed ad hoc:

```bash
cd apps/desktop
xcodegen generate
xcodebuild test -project Kaeso.xcodeproj -scheme Kaeso \
  -destination "platform=macOS" CODE_SIGN_IDENTITY=-
```

`apps/desktop/AGENTS.md` holds the app's rules, among them the bridge between the app and the console. [Kaeso app for Mac](../console/desktop-app.md) describes the app for the people who use it.

## The app for Windows and Linux

The Kaeso app for Windows and Linux is in `apps/desktop-windows-linux`: a Rust crate in `src-tauri`, outside the Cargo workspace and with its own `Cargo.lock`, and the page of the instance selector in `src`. On Linux, the crate needs GTK and WebKitGTK ([build the app yourself](../console/desktop-app-windows-linux.md#build-the-app-yourself)). Run the crate's checks, then the page's:

```bash
cargo fmt --check --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml
cargo clippy --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --locked
cargo deny --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml check
pnpm --filter kaeso-desktop test
```

Start the app against the page's development server with `pnpm --filter kaeso-desktop app dev`, and look at each window you changed in light and dark, in English, German and Chinese. The app follows the system's language, so start it with `LANGUAGE=de` or `LANGUAGE=zh_CN` on Linux.

`apps/desktop-windows-linux/AGENTS.md` holds the app's rules. [Kaeso app for Windows and Linux](../console/desktop-app-windows-linux.md) describes the app for the people who use it.

## Continuous integration

The CI workflow, `.github/workflows/ci.yml`, runs on every pull request, on every push to `dev`, and inside the Release workflow, which runs every job before it tags. On a pull request and in a merge group, its first job decides which areas changed, and the jobs of unchanged areas are skipped. The console's, the docs site's and the workbench's own suites (their unit tests and end-to-end tests, and the console's image) run only when that app, `packages/` or the workspace's Node.js setup changed, so a change to a docs page doesn't run the console's. The gateway's tests, the images, the install test and the Kubernetes test run when a crate the gateway is built from changed, not for a change to the crates only the `kaeso` command is built from, and the published crates have jobs of their own for theirs. A file that tests of another part read, such as the console's error texts, belongs to that part's area too; `scripts/ci-jobs.test.mjs` lists them. GitHub has few Macs to give, so the jobs that need one run only when something they test changed: the app for Mac's when `apps/desktop` changed, and the `kaeso` command's when the command, a crate it is built from or a script that packs it changed. Both also run when the workflow they are in changes. Macs with an Apple processor are the scarcest, and a job can wait hours for one, so in a pull request only a change to the app for Mac takes one: the command is built, installed and upgraded on an Intel Mac, which also compiles it for Apple processors when a dependency, the build or the packaging changed. On `dev`, **Arm Macs** takes them, so CI there waits for none. Every other job runs on `dev`, but the one that writes the checksums and manifests of the command's archives, which needs all of them. In a release, every job runs before **Tag**. A job that runs several checks runs each of them, also after one failed, so one run shows everything that is wrong. A new push to a pull request cancels the run before it. A run on `dev` goes to its end, and the newest of the pushes that come meanwhile runs next, so some commit of `dev` is always tested whole.

The one required check is **CI**. It passes when **Changes** and **Repository checks** passed and every other job passed or was skipped. A pull request into `dev` can't be merged until it is green ([get it merged](contributing.md#get-it-merged)).

| Job | Runs |
| --- | --- |
| Changes | Decides which areas a pull request changes |
| Repository checks | No change to a file that [only a release writes](releasing.md#the-mcp-view), in a pull request; no `TODO`, `FIXME`, `XXX` or `HACK` notes in comments and no comments in Markdown code blocks; `actionlint` and `zizmor` when a workflow changed; `docker compose config` for both Compose files when `deploy/` changed |
| Rust checks | `cargo fmt` and `cargo clippy` for the workspace and `fuzz/`, `cargo check` of the fuzz targets, then the PostgreSQL migrations and `cargo sqlx prepare --workspace --check` |
| Test KPP | `cargo coverage-kpp` and the doc tests of `kaeso-kpp` and `kaeso-codecs`, when one of them changed |
| Test CLI | `cargo test -p kaeso-cli` on macOS (an Intel Mac) and Windows; Linux runs it with the gateway's tests, or in **Repository tooling** when the gateway didn't change |
| Minimum Rust version | `cargo check` and `cargo test` of each KPP crate with its `rust-version` |
| Test gateway | `cargo coverage-gateway`, with the development stack, in two shards whose line coverage is merged and checked against the alias's threshold in one more job |
| Repository tooling | `node scripts/version.mjs check`, the tests of CI's areas and of the release workflow, and `cargo test -p xtask -p kpp-conformance`; when **Test gateway** doesn't run, also the tests of the `kaeso` command, of the supported providers page and of the emails' names of rights, which read the documentation and the console |
| Rust dependencies | `cargo deny check`, with the workspace's policy and KPP's, when a `Cargo.toml`, `Cargo.lock` or a policy changed |
| Advisories | `osv-scanner scan source --recursive .`: every lockfile (`Cargo.lock`, `fuzz/Cargo.lock`, the app for Windows and Linux's `Cargo.lock`, `pnpm-lock.yaml`, each `requirements.txt` and the `go.mod` the images' Caddy is built from) against the [OSV](https://osv.dev) database, which has GitHub's, RustSec's, PyPA's and Go's advisories, at every severity. On a pull request it runs when a lockfile or an `osv-scanner.toml` changed |
| Published crates | `cargo publish --dry-run` and `cargo doc` with warnings as errors for `kaeso-kpp` and `kaeso-codecs`, and `cargo semver-checks`: against the last published version for a minor release, and on a pull request against its base for a patch release, unless it is labelled `breaking` |
| Fuzz runs | The **Fuzz** workflow for 30 seconds per target in two jobs, when KPP, `crates/kaeso-mcp` or `fuzz/` changed; not on a push to `dev`, which the nightly run covers |
| SDK conformance | `pytest -q e2e/conformance` |
| SDK end-to-end and OpenAPI document | Builds the gateway once, checks that `openapi.json` is current, then runs `pytest -q e2e/sdk` and `pytest -q e2e/mcp` |
| Images (gateway, mock provider, updater, console) | Build the four images; the console's job also checks that its image serves the console with a content security policy. A pull request or a merge group builds the three Rust images with the `pr` profile of `Cargo.toml`, which compiles like `dev` and takes a fraction of the time; `dev` and releases build them with `release`, and on `dev` **Images (pull request cache)** builds them with `pr` once more, for the caches pull requests read. A pull request that changes nothing an image is built from takes the whole image from there |
| Install test | `pytest -q e2e/install` with those images |
| Kubernetes test | `pytest -q e2e/kubernetes` with the gateway, mock provider and console images, on a kind cluster |
| TypeScript checks | `pnpm knip`, then `pnpm format:check`, `pnpm lint`, and `pnpm i18n` at the same time, then `pnpm typecheck` |
| TypeScript test | `pnpm test`: the UI library in one job, the tokens, the docs site, the workbench, the scripts, the MCP views and the page of the app for Windows and Linux in another, and the console in three shards whose coverage is merged and checked in one more job |
| TypeScript build | `pnpm build`, `pnpm licenses:check` and `pnpm release:check`; its summary says whether the gateway holds the [MCP view](releasing.md#the-mcp-view) these sources build. On a pull request `node scripts/public-api.mjs` compares the npm packages with the newest release: a prop, export, token or import path that is gone, newly required or takes less fails, unless `scripts/public-api-accepted.json` says why the next minor release may take it |
| End-to-end console, docs and workbench | Each package's `e2e`, the console's in five parts, one of which also builds the console and checks its first loads, and the workbench's in shards, its accessibility checks and its WebKit tests in a job each |
| App for Mac | On the newest macOS image, with Xcode 27: checks that the Xcode project isn't committed, generates it with XcodeGen and runs the [app's tests](#the-app-for-mac), signed ad hoc |
| App for Linux, App for Windows | The [app's checks](#the-app-for-windows-and-linux), then the packages: deb, rpm and AppImage on Linux, where the installed deb must start, and the installer on Windows. The packages are the artifacts `desktop-linux` and `desktop-windows` |

Jobs that need `packages/tokens` and `packages/ui` built restore the build from a cache whose key is the content of every tracked file the build reads, and build them when that content is new.

When an end-to-end shard fails, the job **End-to-end console report** or **End-to-end workbench report** merges the shards' results into one HTML report, the artifact `playwright-console` or `playwright-workbench`.

Eight workflows run on a schedule:

- **Fuzz** runs each night, as described in [fuzzing](#fuzzing).
- **Arm Macs** runs each night, and on a push to `dev` that changes the app for Mac or the `kaeso` command: the app's tests, and the command built, installed and upgraded on a Mac with an Apple processor.
- **Stability** runs each night and on every push to `prod`: the whole [stability suite](#stability-suite), the scenarios that take minutes included.
- **Gateway trial** runs each night, and on pull requests that change the recording or how the images are built: it builds the gateway with a [recorded profile](releasing.md#the-gateways-profile) as a release does, on amd64 and arm64, and publishes nothing. It fails when that gateway copies more than 10 KiB at once for each request, which `scripts/benchmark/count-copies.sh` counts: a request's futures are built in their boxes, and only the finished program shows whether they are.
- **Audits** runs every hour: `cargo deny check` for the workspace and KPP, and the OSV scan of **Advisories** for every lockfile. A new advisory against a dependency on `dev` fails a run within the hour it is published, about when GitHub's Dependabot alerts list it, even when nothing changes.
- **Pinned tools** runs every Monday, never on a pull request. It fails when a tool that Dependabot can't read has a newer release that is at least seven days old, and names each place that pins it: downloads such as Helm, `cargo install --version`, `tool: name@version`, the Swift packages of the app for Mac, Node.js and pnpm. `node scripts/pinned-tools.mjs` does the same locally with `gh` signed in. A tool left behind on purpose is listed in the script's `HELD` with the reason and a date. A pin the script can't read also fails its tests.
- **Codex types** runs every morning, never on a pull request. It reads from the source of Codex's newest release which input items, content parts, tools, request fields, reasoning efforts and stream events Codex knows, which fields each item, part and tool has and which of them may be missing, and compares them with `crates/kaeso-core/tests/coding_apps/types.json`. When something is new, or isn't where the script reads it any more, the run fails and opens an issue that names it, one for each release. While that issue is open, later runs pass. `node scripts/codex-wire.mjs --renew` writes the new list. For what Codex sends, the test `coding_apps` then fails until `cases.json` beside it has a request with each new type and field, and its snapshot shows what every provider gets of it. Codex only reads stream events, so no test asks for a new one: check whether Kaeso's streams need it.
- **Scorecard** runs every Tuesday and after every push to `dev`. The [OpenSSF Scorecard](https://scorecard.dev) checks the repository's security practices, such as pinned actions, token permissions and branch protection. It publishes the score and shows its findings under **Security › Code scanning**.

**Unstarted jobs** runs when a CI, Arm Macs or Release run has failed. GitHub ends a job that no machine took within about 15 minutes, mostly one for an arm64 Mac, as cancelled, and the run fails with it. When that is the only thing wrong with a run, and no newer run of its branch exists, the workflow starts those jobs again, up to six times. A run with any other failure, or one that someone cancelled, stays as it is. In a release, the jobs of a protected environment wait for your approval again, and the workflow waits three and a half hours in all.

**Claude Security** runs on every pull request from a branch of this repository that is not a draft, apart from Dependabot's, while the repository variable `CLAUDE_SECURITY` is `on`. The [Claude Security plugin](https://code.claude.com/docs/en/claude-security) scans the change for vulnerabilities and posts one review, with suggested fixes where it has them. A critical or high finding fails the job; a pull request from a fork passes without a scan, since its runs get no secrets or variables. Each scan is billed to the Claude API key in the secret `ANTHROPIC_API_KEY`.

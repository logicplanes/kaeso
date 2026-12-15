---
title: Gateway benchmark
description: Measure the time and memory Kaeso adds with streams, disconnects and slow apps, and read what each number means.
order: 5
---

The benchmark runs the whole gateway between real clients and the mock provider, so every number is Kaeso's own. Start the [development stack](stack.md), then run every scenario at full size:

```bash
cargo run --release -p kaeso-bench
```

It prints a table and writes `target/bench/report.md`, `target/bench/report.json` and the gateway's log, `target/bench/gateway.log`.

## How it works

The benchmark starts fresh databases on the development stack, the mock provider from `kaeso-testkit`, and the gateway in a process of its own. The clients and the mock provider share the benchmark's process. Every request crosses real sockets on both sides of the gateway:

```mermaid
flowchart TD
  accTitle: The benchmark's processes
  accDescr: The clients send requests over TCP to the gateway, which runs in its own process with the development databases and calls the mock provider over TCP. The clients and the mock provider run in the benchmark's process.
  clients[Clients]:::outside -- TCP --> gateway[Gateway process<br>kaeso-bench gateway]:::accent
  gateway -- TCP --> mock[Mock provider]:::outside
  gateway --> data[(PostgreSQL<br>ClickHouse<br>Valkey)]
```

- **The gateway** runs as `kaeso-instance serve` does, with the same router, connection handling, limits, request logs and metrics. It gets a fresh process before each scenario, and 50 requests and 8 streams warm it up.
- **The request path** is the one most apps take: the clients call `POST /v1/chat/completions` in the OpenAI Chat Completions format for `gpt-4o`. Kaeso translates each request to the OpenAI Responses format for the mock, and each reply back.
- **The mock provider** writes a reply's first chunk at once and the next ones at a fixed gap, 100 ms by default. With four tokens a chunk, that is 40 tokens a second per stream.
- **The clients** open one connection per stream, at most 100 at a time. They close connections with a reset, so a run of thousands of streams doesn't use up the local ports.

## Run it

These options choose the scenarios and their sizes; every scenario and default applies when you leave them out:

| Option | Default | Sets |
| --- | --- | --- |
| `--scenarios` | All | Scenarios to run, comma-separated: `baseline`, `streams`, `cancellation`, `slow-clients`, `mixed`, `portal`, `agent`, `masking` |
| `--baseline-requests`, `--baseline-concurrency` | 20,000, 64 | Non-streamed requests in the baseline and the connections they go over |
| `--streams` | 100, 1,000, 5,000 | Concurrent stream counts, one run each |
| `--gap-ms`, `--chunks` | 100, 100 | The mock's gap between two chunks and the chunks in a stream |
| `--cancel-streams`, `--cancel-share` | 1,000, 0.3 | Streams in the cancellation scenario and the share that disconnects |
| `--slow-streams`, `--slow-share` | 1,000, 0.1 | Streams in the slow-client scenario and the share that reads slowly |
| `--slow-read-every-ms` | Never | How often a slow client reads after its first chunk |
| `--idle-timeout-ms` | 5,000 | The gateway's `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` |
| `--mixed-streams` | 1,000 | Streams in the mixed scenario |
| `--opening` | 100 | Streams the clients open at once |
| `--agent-requests`, `--agent-paced-requests`, `--agent-every-ms` | 300, 300, 250 | Back-to-back and paced streams in the agent scenario, and the milliseconds from one paced stream to the next |
| `--agent-paused-requests`, `--agent-pause-ms` | 5, 31,000 | Streams the agent scenario sends after a pause each, and that pause in milliseconds |
| `--smoke` | Off | Small sizes, as CI runs them |
| `--out` | `target/bench` | Where the reports and the log go |

For example, to measure 2,000 streams with a chunk every 10 ms:

```bash
cargo run --release -p kaeso-bench -- \
  --scenarios streams --streams 2000 --gap-ms 10
```

Each stream takes a socket on the client, two in the gateway and one in the mock. Raise the limit on open files before you run 5,000 streams:

```bash
ulimit -n 65536
```

## Scenarios

Each scenario starts with a fresh gateway:

- **Baseline.** The clients send non-streamed requests as fast as the gateway answers them, then the same requests to the mock provider alone.
- **Concurrent streams.** The clients open each stream count, read every chunk, and close. The same streams also run against the mock provider alone, without Kaeso.
- **Cancellation.** A share of the streams disconnects at a point between a fifth and four fifths of the stream. Their mock streams never end on their own, so each disconnect has a provider request to close. The others read to the end.
- **Slow clients.** A share of the clients reads the first chunk and then stops, on a small receive buffer, while the mock writes a 4 KiB text delta every millisecond without end. They use a second project that logs no content, so the gateway's memory shows what it buffers for them, not the reply it keeps for the log. The others read normally.
- **Mixed.** Streams, disconnects and slow clients at once, beside non-streamed requests as fast as the gateway answers them.
- **MCP portal.** After 50 warm-up calls, the clients call a read-only tool of the mock MCP server through a project's [MCP portal](../concepts/mcp-portal.md) for 10 seconds over 8 connections (1 second over 2 with `--smoke`). It reports calls per second, Kaeso's time, the MCP server's and the gateway's CPU per call.
- **Agent session.** One client sends the streams of a coding agent's session, one after another on one connection. Each request is about 50 KB in the Anthropic Messages format: a system prompt, 24 tool definitions with their schemas, and a conversation of tool calls and their results. It asks for an alias whose route has one step, the mock's OpenAI Responses model, in a project that logs content. The streams go back to back first, then one every 250 ms for longer than the 30 seconds after which Kaeso loads a project's settings again, then each after a pause longer than that. Last comes a late turn of a Codex session, back to back: about 3 MB in the OpenAI Responses format, with instructions, 24 tools and 600 turns of reasoning, a function call and its output, for the mock's Anthropic Messages model.
- **Built-in rules.** The [built-in guardrail rules](../console/guardrails.md#built-in-rules), every detector set to mask, scan about 16 MiB (1 MiB with `--smoke`) of agent-like text with an email address, a phone number, a key and an IP address on every line. It runs in the benchmark's process, without the gateway, and reports how long the scan took and how many MiB a second that is.

## Read the numbers

Every time comes as percentiles over all requests or chunks of a run:

| Number | Means |
| --- | --- |
| Requests/s | Non-streamed requests the gateway answered per second, the mock's time included |
| Overhead | Kaeso's own time before it called the provider, from the `kaeso` entry of the [`server-timing` header](../api/replies.md#response-headers). It starts when the request reaches Kaeso's handler and leaves out the time the client took to send the body |
| Added latency | A percentile of the client's time for a non-streamed request through Kaeso, minus the same percentile for the same requests over as many connections to the mock alone. It is what calling a provider through Kaeso adds, the extra connection included |
| Latency | The client's time for a whole non-streamed request |
| Gateway CPU per request | The CPU time, user and system, the gateway process used during the baseline divided by its requests, its background work included. It is what each request costs the machine that runs Kaeso, without the clients and the mock |
| Added time to first byte | The client's time to the first chunk minus the provider's time to answer, the `upstream` entry of `server-timing`. It holds the overhead, Kaeso's work on the first chunk and the extra connection |
| Added chunk gap | A percentile of the gaps between the client's reads through Kaeso, minus the same percentile with the mock alone. Values around zero mean Kaeso adds no delay between chunks |
| Gateway memory | The gateway process's resident memory, read with `ps`: after the warm-up, at the peak, and when the most streams were open |
| Per open stream | The memory with the most streams open, minus the memory after the warm-up, divided by the streams open then |
| Disconnect to upstream closed | From a client's reset until the mock provider sees its stream closed |
| Ended after the last read | From a slow client's last read until the mock provider sees its stream closed. That is the idle timeout plus the moment the mock needs to fill the sockets and Kaeso's queue |
| Logged as client_stalled | Stalled streams, counted by `kaeso_stream_failures_total{kind="client_stalled"}` |
| Growth per stream | The peak memory minus the memory after the warm-up, divided by the scenario's streams |
| Left open | Streams the mock provider still had open after the scenario |

The agent session reports the overhead of its three ways of sending apart, and the late turn in a table of its own. The late turn's overhead is mostly decoding the Responses request and translating it to Anthropic Messages, so it shows what a body of megabytes costs. Back to back, everything a request needs is in memory, so the number is the work on the request itself: checking, decoding and translating 50 KB. Paced, some requests meet an entry that is being loaded again. After a pause, every entry is older than 30 seconds, and Kaeso has loaded each one again in the background because the session used it within the last 15 minutes; this row shows what the first request after an agent's pause costs. After a pause of more than 15 minutes, which the scenario doesn't wait for, the entries have run out and the first request waits for PostgreSQL and Valkey. The mock provider's key is an API key: the scenario doesn't cover a provider account that signs in and renews its token.

A gateway that keeps whatever a stalled app doesn't read grows by the mock's chunks until the idle timeout. That shows as a growth per stream far above the per open stream of a run without slow clients.

The report also names the Kaeso version, the commit and the build, the machine's CPU, cores and memory, and every parameter. Compare runs from the same machine with release builds: the clients and the mock provider take CPU from the same machine as the gateway.

## Checks

A run fails, and the command exits with an error, when a check fails. The checks are about correctness, never about time:

- Every request and stream completed, except the ones that disconnected or stopped reading.
- Every disconnect reached the mock provider as a closed stream.
- Every stalled stream ended, and Kaeso logged each as `client_stalled`.
- The gateway's memory grew by less than 1 MiB per stream while some clients stopped reading.
- No stream was left open at the mock provider after any scenario.
- Every tool call through the MCP portal reached the MCP server.
- The built-in rules found every value planted in their text.

`cargo coverage-gateway` runs the benchmark with `--smoke` (`crates/kaeso-bench/tests/smoke.rs`), so CI runs every scenario at small sizes on every change to the gateway.

## Release benchmark

Every release runs the full benchmark against the release before it, on a DigitalOcean droplet made for the run and deleted after it. The [Release](releasing.md#make-a-release) workflow calls the **Benchmark** workflow (`.github/workflows/benchmark.yml`) once the GitHub release is published. A benchmark that fails shows in that run but never fails the release. The Release run stays open until the benchmark ends, about 2 to 3 hours; to start another Release before that, cancel the earlier run, whose release is already out and whose droplet is deleted as it stops.

```mermaid
sequenceDiagram
  accTitle: The release benchmark
  accDescr: The runner makes keys for the run and creates a droplet through the DigitalOcean API. It drives the droplet over SSH, fetches the reports, deletes the droplet and saves the comparison to the benchmarks branch.
  participant runner as Runner
  participant api as DigitalOcean API
  participant droplet as Droplet
  participant branch as benchmarks branch
  runner->>api: Create a droplet with the run's public keys
  runner->>droplet: SSH: build both tags, run them in turn
  droplet-->>runner: report.json of every run
  runner->>api: Delete the droplet and check it is gone
  runner->>branch: benchmark.json and benchmark.md
```

### What runs where

- **The runner** checks that each release's tag is the commit its `release.json` names, makes an SSH key pair and a host key for the droplet, creates the droplet, drives it over SSH and compares the reports. It deletes the droplet when the job ends, however it ends.
- **The droplet** is a `c-4`, 4 dedicated CPUs and 8 GB, in `lon1` on Ubuntu 24.04 (`ubuntu-24-04-x64`), the same for every release. It builds `kaeso-bench` from both tags with the release profile, then runs the new release and the one before in turn, three times each: A B A B A B. Every run gets fresh databases on the development stack.
- **The results** go to the job summary, to the run's `benchmark` artifact with every run's report and logs for 90 days, and to the `benchmarks` branch as `X.Y.Z/benchmark.json` and `X.Y.Z/benchmark.md`.

### Read the report

The report's table shows, for each scenario, the median of each release's three runs and the change. A change is a regression when it is more than 10 % worse and every run of the new release is worse than every run of the release before. The summary names each regression; none of them fails the release.

Absolute numbers depend on the host a droplet lands on. Compare the two releases within one report: they ran on the same machine, in the same hour, in turns. The report names the CPU model, the kernel, the Docker version, the droplet's size, region and image, and both commits.

A run whose report names another version or commit than its tag doesn't count. A run that fails a check keeps its numbers, and the report lists the check under **Runs with problems**.

### Run it again

Run **Benchmark** on `prod` to repeat a release's benchmark or to measure an older one. Only a repository admin can start or re-run a run with a droplet by hand, since it costs money; the run the Release workflow starts needs no more. Leave `baseline` empty to compare with the release before:

```bash
gh workflow run benchmark.yml --ref prod -f version=1.4.0 -f baseline=1.3.2
```

A dry run does everything but call DigitalOcean, on any branch. The runner stands in for the droplet over SSH, with debug builds and the `--smoke` sizes, and nothing is saved to the branch:

```bash
gh workflow run benchmark.yml --ref prod -f version=1.4.0 -f dry_run=true
```

Without a token, a release's benchmark writes "No DigitalOcean token is set up yet, so this release has no benchmark." to its summary and ends.

### Token and security

The DigitalOcean token is the secret `DIGITALOCEAN_BENCH_TOKEN` of the `benchmark` environment, which deploys only from `prod` and has no required reviewers, since a review would hold the release run. Release passes the secret on by name, as GitHub requires for a called workflow, and it has a value only in the benchmark job, the one job in that environment. No pull request, fork or other branch can read it. Give the token custom scopes and nothing more:

| Scope | Used for |
| --- | --- |
| `droplet:create`, `tag:create` | Create the droplet with its tags |
| `droplet:read`, `tag:read`, `sizes:read` | Wait for it, find old droplets, check the size is offered |
| `droplet:delete` | Delete it |
| `regions:read`, `image:read`, `snapshot:read`, `vpc:read`, `actions:read` | Required by DigitalOcean with the droplet scopes |

- **The droplet holds no secret**: no DigitalOcean token, no GitHub token and no SSH key from the DigitalOcean account. Its user data carries the run's public key, a host key made for the run and a firewall that lets in only SSH from the runner's address. SSH takes only that key, for one user, with no passwords and no forwarding. DigitalOcean emails a one-time root password for each droplet, since it gets no key from the account; nothing takes a password over the network, and the droplet locks it once it is set up.
- **The runner pins the droplet's host key**, so it talks to no other machine. The token reaches `curl` only on its standard input, never on a command line, in a log or in a file.
- **The job deletes its droplet** and checks that it is gone. Each droplet carries the tag `kaeso-bench` and one with the run's ID. If a runner is lost before it deletes one, the droplet powers itself off after 3 hours, which stops its work but not its billing, and the next run deletes any `kaeso-bench` droplet older than 3 hours. One benchmark runs at a time, and a newer run replaces one that is still waiting.
- **Nothing the droplet returns runs as code.** The runner reads its reports as JSON and keeps only plain characters of its text, and its log lines can't issue workflow commands. The only job that may write holds no DigitalOcean token, never reaches the droplet, and writes nothing but `X.Y.Z/benchmark.json` and `X.Y.Z/benchmark.md` from the checked report.
- **The workflow** grants no permissions by default and each job only what it needs, pins every action by its commit, and runs on nothing a pull request can start. `actionlint` and `zizmor` check it in CI.

## Next steps

- [Testing](testing.md): Run every check a change must pass.
- [Performance](../self-hosting/performance.md): Compare Kaeso with LiteLLM, Bifrost and Portkey on BerriAI's benchmark.
- [Health and metrics](../self-hosting/monitoring.md): Watch Kaeso's overhead on a running install.
- [Request flow](../concepts/request-flow.md#failed-streams): See how Kaeso ends streams that fail or stall.

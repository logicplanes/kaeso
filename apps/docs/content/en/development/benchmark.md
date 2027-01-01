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
- **The request path** is the one most apps take: the clients call `POST /v1/chat/completions` in the OpenAI Chat Completions format for `gpt-6-luna`. Kaeso translates each request to the OpenAI Responses format for the mock, and each reply back.
- **The mock provider** writes a reply's first chunk at once and the next ones at a fixed gap, 100 ms by default. With four tokens a chunk, that is 40 tokens a second per stream.
- **The clients** open one connection per stream, at most 100 at a time. They close connections with a reset, so a run of thousands of streams doesn't use up the local ports.

## Run it

These options choose the scenarios and their sizes; every scenario and default applies when you leave them out:

| Option | Default | Sets |
| --- | --- | --- |
| `--scenarios` | All | Scenarios to run, comma-separated: `baseline`, `streams`, `cancellation`, `slow-clients`, `mixed`, `portal`, `agent`, `masking` |
| `--baseline-requests`, `--baseline-concurrency` | 20,000, 64 | Non-streamed requests in the baseline and the connections they go over |
| `--streams` | 100, 1,000, 2,500, 5,000 | Concurrent stream counts, one run each |
| `--gap-ms`, `--chunks` | 100, 100 | The mock's gap between two chunks and the chunks in a stream |
| `--cancel-streams`, `--cancel-share` | 1,000, 0.3 | Streams in the cancellation scenario and the share that disconnects |
| `--slow-streams`, `--slow-share` | 1,000, 0.1 | Streams in the slow-client scenario and the share that reads slowly |
| `--slow-read-every-ms` | Never | How often a slow client reads after its first chunk |
| `--idle-timeout-ms` | 5,000 | The gateway's `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` |
| `--mixed-streams` | 1,000 | Streams in the mixed scenario |
| `--opening` | 100 | Streams the clients open at once |
| `--agent-requests`, `--agent-paced-requests`, `--agent-every-ms` | 300, 300, 250 | Back-to-back and paced streams in the agent scenario, and the milliseconds from one paced stream to the next |
| `--agent-paused-requests`, `--agent-pause-ms` | 15, 31,000 | Streams the agent scenario sends after a pause each, and that pause in milliseconds |
| `--gateway` | The built-in gateway | A built `kaeso-instance` to measure instead; `--gateway-commit` and `--gateway-profile` say in the report what it was built from |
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

To measure a gateway that is built already, such as the program of a release's image, instead of the one in the benchmark, name it with `--gateway`. `--no-default-features` then leaves the built-in one out, which makes the build much shorter:

```bash
cargo run --release -p kaeso-bench --no-default-features -- \
  --gateway ./kaeso-instance
```

## Scenarios

Each scenario starts with a fresh gateway:

- **Baseline.** The clients send non-streamed requests as fast as the gateway answers them, then the same requests to the mock provider alone.
- **Concurrent streams.** The clients open each stream count, read every chunk, and close. From the moment all of them are open until the first one ends, single short streams open beside them, one every 20 ms. The same streams also run against the mock provider alone, without Kaeso.
- **Cancellation.** A share of the streams disconnects at a point between a fifth and four fifths of the stream. Their mock streams never end on their own, so each disconnect has a provider request to close. The others read to the end.
- **Slow clients.** A share of the clients reads the first chunk and then stops, on a small receive buffer, while the mock writes a 4 KiB text delta every millisecond without end. They use a second project that logs no content, so the gateway's memory shows what it buffers for them, not the reply it keeps for the log. The others read normally.
- **Mixed.** Streams, disconnects and slow clients at once, beside non-streamed requests as fast as the gateway answers them.
- **MCP portal.** After 50 warm-up calls, the clients call a read-only tool of the mock MCP server through a project's [MCP portal](../concepts/mcp-portal.md) for 10 seconds over 8 connections (1 second over 2 with `--smoke`). It reports calls per second, Kaeso's time, the MCP server's and the gateway's CPU per call.
- **Agent session.** One client sends the streams of a coding agent's session, one after another on one connection. Each request is about 50 KB in the Anthropic Messages format: a system prompt, 24 tool definitions with their schemas, and a conversation of tool calls and their results. It asks for an alias whose route has one step, the mock's OpenAI Responses model, in a project that logs content. The streams go back to back first, then one every 250 ms for longer than the 30 seconds after which Kaeso loads a project's settings again, then each after a pause longer than that. Last comes a late turn of a Codex session, back to back: about 3 MB in the OpenAI Responses format, with instructions, 24 tools and 600 turns of reasoning, a function call and its output, for the mock's Anthropic Messages model.
- **Built-in rules.** The [built-in guardrail rules](../console/guardrails.md#built-in-rules), every detector set to mask, mask about 16 MiB (1 MiB with `--smoke`) of agent-like text with an email address, a phone number, a key and an IP address on every line. The same request goes three times each through a project with the rules and through one without. The difference between the medians of Kaeso's own time is what the rules take, reported as a time and as MiB a second. Every value has to reach the mock provider as a placeholder.

## Read the numbers

Every time comes as percentiles over all requests or chunks of a run:

| Number | Means |
| --- | --- |
| Requests/s | Non-streamed requests the gateway answered per second, the mock's time included |
| Overhead | Kaeso's own time before it called the provider, from the `kaeso` entry of the [`server-timing` header](../api/replies.md#response-headers). It starts when the request reaches Kaeso's handler and leaves out the time the client took to send the body |
| Added latency | A percentile of the client's time for a non-streamed request through Kaeso, minus the same percentile for the same requests over as many connections to the mock alone. It is what calling a provider through Kaeso adds, the extra connection included |
| Latency | The client's time for a whole non-streamed request |
| Gateway CPU per request | The CPU time, user and system, the gateway process used during the baseline divided by its requests, its background work included. It is what each request costs the machine that runs Kaeso, without the clients and the mock |
| Added time to first byte | The client's time to the first chunk minus the provider's time to answer, the `upstream` entry of `server-timing`. It holds the overhead, Kaeso's work on the first chunk and the extra connection. **All open** is for the single streams that open while all the others are open: what a new stream waits on a gateway that serves so many. **Opening** is for the streams themselves, which open at once: they mostly wait for each other, the clients and the mock on a machine that is busy for a moment, so it differs widely from run to run |
| Machine busy, all open | The share of the machine's CPU time that wasn't idle from the moment all streams were open until the first one ended, with the clients, the mock and the databases in it. Close to 100 %, work waits for a processor, and the added time to first byte shows how long. Only Linux reports it |
| Gateway CPU per stream | The CPU time the gateway process used while one stream count ran, divided by those streams. The single new streams beside them are in it, so it is higher with few streams |
| Added chunk gap | A percentile of the gaps between the client's reads through Kaeso, minus the same percentile with the mock alone. Values around zero mean Kaeso adds no delay between chunks |
| Gateway memory | The gateway process's resident memory, read from the operating system: after the warm-up, at the peak, and when the most streams were open |
| Per open stream | The memory with the most streams open, minus the memory after the warm-up, divided by the streams open then |
| Disconnect to upstream closed | From a client's reset until the mock provider sees its stream closed |
| Ended after the last read | From a slow client's last read until the mock provider sees its stream closed. That is the idle timeout plus the moment the mock needs to fill the sockets and Kaeso's queue |
| Logged as client_stalled | Stalled streams, counted by `kaeso_stream_failures_total{kind="client_stalled"}` |
| Growth per stream | The peak memory minus the memory after the warm-up, divided by the scenario's streams |
| Left open | Streams the mock provider still had open after the scenario |

The agent session reports the overhead of its three ways of sending apart, and the late turn in a table of its own. The late turn's overhead is mostly decoding the Responses request and translating it to Anthropic Messages, so it shows what a body of megabytes costs. Back to back, everything a request needs is in memory, so the number is the work on the request itself: checking, decoding and translating 50 KB. Paced, some requests meet an entry that is being loaded again. After a pause, every entry is older than 30 seconds, and Kaeso has loaded each one again in the background because the session used it within the last hour; this row shows what the first request after an agent's pause costs. After a pause of a day, or of more than an hour on an install that uses many projects, which the scenario doesn't wait for, the entries have run out and the first request waits for PostgreSQL and Valkey. The mock provider's key is an API key: the scenario doesn't cover a provider account that signs in and renews its token.

A gateway that keeps whatever a stalled app doesn't read grows by the mock's chunks until the idle timeout. That shows as a growth per stream far above the per open stream of a run without slow clients.

The report also names the Kaeso version, the commit and the build, the machine's CPU, cores and memory, and every parameter. Compare runs from the same machine with release builds: the clients and the mock provider take CPU from the same machine as the gateway.

## Checks

A run fails, and the command exits with an error, when a check fails. The checks are about correctness, never about time:

- Every request and stream completed, the single new streams included, except the ones that disconnected or stopped reading.
- Every disconnect reached the mock provider as a closed stream.
- Every stalled stream ended, and Kaeso logged each as `client_stalled`.
- The gateway's memory grew by less than 1 MiB per stream while some clients stopped reading.
- No stream was left open at the mock provider after any scenario.
- Every tool call through the MCP portal reached the MCP server.
- The built-in rules found every value planted in their text.

`cargo coverage-gateway` runs the benchmark with `--smoke` (`crates/kaeso-bench/tests/smoke.rs`), so CI runs every scenario at small sizes on every change to the gateway.

## Compare two builds

`compare` measures two built gateways against each other, such as one with a change and one without. It runs both in shuffled order, round after round, on fresh databases, with request logs off, with them on, and with TLS to the provider:

```bash
cargo run --release -p kaeso-bench --no-default-features -- compare \
  --baseline ./before/kaeso-instance --candidate ./after/kaeso-instance \
  --rounds 10 --out target/compare
```

`compare.md` and `compare.json` in the output folder hold, for each setup, the requests a second and the CPU per request at 64 clients, what Kaeso adds at the median and the 99th percentile at 16 clients, the CPU of every kind of request, and the peak memory. Each difference is the mean over the rounds with its 99% interval; one whose interval includes zero is no difference. `--gateway-cpus 0,1` keeps the gateway on its own CPUs, and `--expect-faster` fails unless the candidate takes less CPU per request at 64 clients in each setup, and when any kind of request takes more in all three. The nightly **Gateway trial** compares the gateway built with a [recorded profile](releasing.md#the-gateways-profile) this way.

## Release benchmark

A stable release can be benchmarked against the stable release before it, on a DigitalOcean droplet made for the run and destroyed afterwards. The maintainer decides which releases are measured. The results are in the [kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks) repository: `X.Y.Z/benchmark.json` and `X.Y.Z/benchmark.md` for each measured version, and a table of them in its README.

```mermaid
sequenceDiagram
  accTitle: The release benchmark
  accDescr: The maintainer creates a droplet through the DigitalOcean API and runs the benchmark on it over SSH, fetches the results, destroys the droplet and commits the results to the kaeso-benchmarks repository.
  participant maintainer as Maintainer
  participant api as DigitalOcean API
  participant droplet as Droplet
  participant results as kaeso-benchmarks
  maintainer->>api: Create a droplet with the run's public keys
  maintainer->>droplet: SSH: clone the release's tag, run scripts/benchmark/run.sh
  droplet-->>maintainer: benchmark.json and benchmark.md
  maintainer->>api: Destroy the droplet and check it is gone
  maintainer->>results: Commit the results and the index
```

### What runs where

- **The run is driven** from a server of the maintainer's, not from GitHub Actions, so the Release run never waits for it and no workflow can reach a DigitalOcean token. Each run gets its own SSH key pair and host key; the host key is pinned, and only that server's address can reach the droplet over SSH.
- **The droplet** is a `c-4`, 4 dedicated CPUs and 8 GB, on Ubuntu 24.04 (`ubuntu-24-04-x64`), the same for every release; `benchmark.json` records the region it ran in. It holds no secret. It clones the new release's tag and runs `scripts/benchmark/run.sh`, which measures both releases in turn, three times each: A B B A A B, so neither release always runs first. Every run gets fresh databases on the development stack.
- **What is measured** is the gateway people install: the published `kaeso-gateway` image of each release for the machine's architecture, by the digest its `release.json` names. The program is taken out of the image and runs in a container next to the clients and the mock provider.
- **One `kaeso-bench` drives both**, built from the new release's tag, so the clients and the mock provider are the same for both releases.
- **Cleanup**: the droplet is destroyed when the run ends, however it ends, and checked to be gone. A droplet that outlives its run powers itself off after 12 hours.

### Run it yourself

`scripts/benchmark/run.sh` runs the same benchmark on any Ubuntu 24.04 machine and needs no GitHub token. Run as root on a fresh machine, it installs what it needs first:

```bash
sudo scripts/benchmark/run.sh --version 1.4.0 --baseline 1.3.2 --out /var/tmp/bench-out
```

It writes `benchmark.json`, `benchmark.md`, the plan, the machine and every run's report into the out directory. Before the first round, it tries each release at small sizes and stops with the end of its logs when one can't be measured or fails a check. Releases from 0.7.0 on can; older ones lack the built-in rules the benchmark sets up. It exits with an error when either release has no run that counts. Leave out `--baseline` to compare with the release before. `--smoke` checks the harness in minutes, with the sizes CI uses; `--rounds` sets the runs per release, 3 by default.

### Read the report

The report's table shows, for each scenario, the median of each release's three runs, the lowest and the highest of them in brackets, and the change. A change is a regression when it meets all three conditions:

- It is more than 10 % worse.
- Every run of the new release is worse than every run of the release before.
- The medians lie further apart than the runs of either release do among themselves.

The report names each regression.

**On a full machine, the first byte isn't judged.** Where the machine was at least 95 % busy with both releases while all streams were open, the added time to first byte shows how long work waits for a processor, and differs up to threefold between runs of the same release. Its row then reads **machine full, not judged** in place of a verdict. Both values and the change stay, and **Machine busy, all open** shows the load. A release that fills the machine alone is still judged, and one that needs more CPU time shows it in **Gateway CPU per stream**, which stays steady on a full machine.

Absolute numbers depend on the host a droplet lands on. Compare the two releases within one report: they ran on the same machine, in the same hour, in turns. The report names the CPU model, the kernel, the Docker version, the droplet's size, region and image, and both commits.

**Reports from 0.10.7 on measure the published images.** Earlier reports measured a gateway that was built into `kaeso-bench` from each tag, with other compiler settings than the image, and scanned the built-in rules' text without the gateway. Compare the two releases within a report, and don't read the step from an earlier report to a later one as a change in Kaeso. The report names both images and the commit of `kaeso-bench`.

**Reports after 0.11.8 time new streams while all are open.** Up to 0.11.8, **Added time to first byte** was that of the streams while they all opened at once. It differed by about a quarter from run to run of the same release, and a regression didn't have to exceed such a difference. Don't compare the old number with **Added time to first byte p50, all open**.

**Reports after 0.12.0 judge the first byte only on a machine with room.** The report of 0.12.0 named the first byte at 5,000 streams a regression, and 22 further rounds, on a machine that was full with both releases, didn't confirm it. Since then the streams also run at 2,500, where the machine has room, and the report shows how busy it was and how much CPU time each stream took. Where both releases fill the machine, the first byte is shown but not judged. Earlier reports stay as they are.

A run whose gateway names another version than its release doesn't count. A run that fails a check keeps its numbers, and the report lists the check under **Runs with problems**.

## Next steps

- [Testing](testing.md): Run every check a change must pass.
- [Performance](../self-hosting/performance.md): Compare Kaeso with LiteLLM, Bifrost and Portkey on BerriAI's benchmark.
- [Health and metrics](../self-hosting/monitoring.md): Watch Kaeso's overhead on a running install.
- [Request flow](../concepts/request-flow.md#failed-streams): See how Kaeso ends streams that fail or stall.

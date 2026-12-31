---
title: Requirements
description: The server, network access and disk space a Kaeso install needs.
order: 1
---

Kaeso runs on one Linux server with Docker. Size the disk by how many requests you log.

## Server

| Resource | Minimum |
| --- | --- |
| System | Linux with Docker Engine and Docker Compose 2.24 or newer, on `linux/amd64` or `linux/arm64` |
| CPU | 2 vCPUs |
| Memory | 4 GB. ClickHouse uses the most, up to its limit `CLICKHOUSE_MEMORY` ([container limits](configuration.md#container-limits)) |
| Disk | 20 GB, plus room for request logs |

[The updater](upgrades.md#the-updater) also needs Docker Engine 25 or newer.

## Memory and images

ClickHouse, which keeps the request logs, takes more memory than all other databases together. Measured on 2026-10-31 with Docker 29.5.2, before and after a run of the [gateway benchmark](../development/benchmark.md):

| Service | Memory at idle | Memory after the benchmark | Image |
| --- | --- | --- | --- |
| ClickHouse | 193 MiB | 256 MiB | 981 MB |
| PostgreSQL | 75 MiB | 75 MiB | 672 MB |
| Valkey | 15 MiB | 15 MiB | — |
| Gateway | — | — | 117 to 141 MB |

ClickHouse was measured again on 2026-11-16, at idle and 5 minutes after the benchmark's baseline, agent session and 1,000 streams. Of its own diagnostics tables it writes only the query log, kept for a week, and the error log, kept for a month; Kaeso reads none of them. Before that, the same run left it at 461 MiB and 697 MiB. An install from an earlier release keeps the diagnostics tables it already wrote, which stop growing.

With [request logs off](installation.md#choose-how-to-keep-request-logs), the install doesn't run ClickHouse. That saves about 0.2 GB of memory at idle and 0.25 GB after load, and the 981 MB image. Usage, limits and budgets work the same either way.

## Network

The install needs a domain whose DNS record points at the server, and these connections:

| Direction | Ports or hosts | For |
| --- | --- | --- |
| Incoming | TCP ports 80 and 443, and UDP port 443 for HTTP/3 | The certificate and HTTPS |
| Outgoing | The host of each provider you use ([supported providers](../concepts/supported-providers.md)), or the base URL you set for it ([provider settings](configuration.md#provider-settings)) | The providers you use |
| Outgoing | `oauth2.googleapis.com` | Access tokens for Gemini Enterprise Agent Platform service account keys |
| Outgoing | `dashscope-*.aliyuncs.com` | QwenCloud's images, `qwen3-tts-flash` audio and Wan videos, which QwenCloud answers with links ([Images API](../api/images.md#providers)) |
| Outgoing | The hosts that keep providers' finished videos, as their references show them: `vidgen.x.ai` for SpaceX, `video-product.cdn.minimax.io` and Alibaba Cloud OSS buckets such as `public-cdn-video-data-algeng.oss-cn-wulanchabu.aliyuncs.com` for MiniMax, `aigc-files.bigmodel.cn` for Z.ai. ElevenLabs names no fixed host; OpenRouter and Together AI serve files from their own hosts, and Veo and Gemini Omni inside their answers | Downloading a finished video ([Videos API](../api/videos.md#download-a-video)) |
| Outgoing | `kpmr.kaeso.app` | Model data from [KPMR](../kpmr/index.md), asked for changes as often as KPMR says, about every minute ([how often](../kpmr/sync.md#how-often-the-gateway-asks)) |
| Outgoing | `update.kaeso.app` | Looking for new Kaeso releases, every 5 minutes; the anonymous [usage report](usage-report.md), once a day once an instance admin agrees; [feedback](feedback.md) people send from the console; [announcements](announcements.md) from Kaeso's maintainers, after a look for releases |
| Outgoing | `www.ecb.europa.eu` | The ECB's reference rates for [currencies](../concepts/currencies.md), every 6 hours ([exchange rates](configuration.md#exchange-rates)) |
| Outgoing | `acme-v02.api.letsencrypt.org`, `acme.zerossl.com` | Caddy getting and renewing the certificate |
| Outgoing | `ghcr.io`, `pkg-containers.githubusercontent.com` | Docker pulling Kaeso's images, when you install or update |
| Outgoing | `registry-1.docker.io`, `auth.docker.io`, `production.cloudflare.docker.com` | Docker pulling the images of PostgreSQL, ClickHouse, Valkey and the updater's socket proxy |
| Outgoing | `github.com`, `release-assets.githubusercontent.com` | Downloading a release's `compose.yaml` and `release.json`, by hand or by the updater |
| Outgoing | `api.github.com` | The updater, and `gh attestation verify`, fetching a release's attestations |
| Outgoing | `tmaproduction.blob.core.windows.net` | The updater, and `gh attestation verify`, fetching the contents of the attestations, which GitHub keeps there. `gh` needs it. While a firewall blocks it, the updater asks `api.github.com` once more for each instead, which GitHub allows until 10 March 2028 |
| Outgoing | Your SMTP server | Sign-in links, invitations, alerts and security notices ([email](email.md)) |
| Outgoing | Your organizations' identity providers | Single sign-on, when an organization connects one ([sign-in](sign-in.md)) |
| Outgoing | The base URLs of your organizations' custom providers | Their requests, directly and never through a proxy ([custom providers](configuration.md#custom-providers)) |
| Outgoing | The addresses of the MCP servers your organizations add, over HTTPS | Their tools, with sign-in and metadata requests; a private network only when `mcp_servers.allowed_networks` lists it ([MCP servers](configuration.md#mcp-servers)) |
| Outgoing | The addresses of the webhooks and guardrails your organizations add | Deliveries and checks; a private network only when `webhooks.allowed_networks` or `guardrails.allowed_networks` lists it ([webhooks](configuration.md#webhooks), [guardrails](configuration.md#guardrails)) |
| Outgoing | Your trace collector, when `otel.endpoint` is set | Traces of requests and tool calls ([traces](monitoring.md#traces)) |

Without internet access, Kaeso works with the model data built into the release, and you update by hand. Turn off the outgoing checks as [installs without internet access](upgrades.md#installs-without-internet-access) shows.

## Disk for request logs

Request logs live in ClickHouse, and take no disk when they are off. Plan for this much disk per million requests:

| Logging | Per million requests |
| --- | --- |
| Metadata only: model, status, tokens, cost and timing | About 0.1 GB |
| Metadata and content, at about 2.5 KB of text per request | About 0.65 GB |

Content grows with the size of your prompts and replies. Retention caps the total. At a million requests a day, the default retention keeps about 9 GB of metadata (90 days) and 16 GB of content (30 days).

A coding agent sends its whole conversation again with every turn, so one session's request bodies are nearly the same. Kaeso stores each long message, system prompt and tool of a request in the Anthropic Messages, OpenAI Chat Completions, OpenAI Responses or Gemini format once per project, and a body names them instead of repeating them, so a session's content grows with its number of turns rather than with their square. In a test session of 80 turns, 2.5 MB of request bodies took 42 KB on disk, and its first 40 turns half of that.

Each organization chooses its retention on its **Logging** page, within the instance's maximums ([request logs](../console/request-logs.md)). The instance's **System** page shows how much the logs take.

## Disk for PostgreSQL

PostgreSQL keeps usage and the audit logs for good, and they take most of its disk. The tables grow with the number of keys and models in use, not with the number of requests:

| Kept | Adds | Disk, with indexes |
| --- | --- | --- |
| Usage by day, for good | A row for each key, model and day | About 0.6 GB per million rows |
| Usage by quarter hour, for 95 days | A row for each key, model and quarter hour with requests | About 0.4 GB per million rows |
| Audit log, for good | A row for each change | About 0.4 GB per million rows |

An install where 200 keys each use 2 models for 8 hours a day adds about 150,000 rows a year of usage by day, 0.1 GB, and holds 1.2 million rows by quarter hour, 0.4 GB. With 3 million rows of usage by day and 2 million audit events, the console's usage of a whole year took 1 to 2 seconds and a page of the audit log a few milliseconds.


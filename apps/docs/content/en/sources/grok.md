---
title: Grok Build TUI
description: Count the requests of the Grok Build TUI, the terminal app of Grok Build (formerly Cursor), with tokens and cost, and its MCP tool calls.
order: 5
---

The Grok Build TUI, the `grok` command, is the terminal app of Grok Build (formerly Cursor) and takes the place of the Grok CLI and the Cursor CLI. It can send OpenTelemetry events about each model request and tool call to a collector of your own. Sent to a Kaeso source, they become observed requests and MCP tool calls in the project, while the TUI keeps calling its models' providers directly. Grok Build's desktop app doesn't send these events.

[Add a source](index.md#add-a-source) of the kind **Grok Build TUI**, then set these variables in the shell you start `grok` from, with your install's address and the source's key:

```sh
export GROK_EXTERNAL_OTEL=1
export OTEL_LOGS_EXPORTER=otlp
export OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf
export OTEL_EXPORTER_OTLP_ENDPOINT=https://kaeso.example.com/ingest/otlp
export OTEL_EXPORTER_OTLP_HEADERS="Authorization=Bearer sk-kso-src-…"
export OTEL_LOG_TOOL_DETAILS=1
```

Run `grok` and send it a prompt. The source shows **Connected** within a few seconds, and the request appears in the project's request logs. It can take up to 30 seconds when the TUI can't reach xAI as it starts.

## Where the settings go

The TUI sends nothing until both `GROK_EXTERNAL_OTEL=1` and an exporter, here `OTEL_LOGS_EXPORTER=otlp`, are set. It takes the collector's headers only from the environment, never from its config file, so set at least `OTEL_EXPORTER_OTLP_HEADERS` in the shell. Keep the protocol at `http/protobuf`: Kaeso doesn't take gRPC. Metrics add nothing, so leave `OTEL_METRICS_EXPORTER` unset.

`OTEL_LOG_TOOL_DETAILS=1` lets the TUI name the MCP servers and tools it calls; without it, every MCP call is `mcp_tool` on no named server.

## Keep the prompts

The TUI leaves your prompts, its replies and tool bodies out of its events. To keep them, turn on **Keep prompts and replies** for the source and add two variables:

```sh
export OTEL_LOG_USER_PROMPTS=1
export OTEL_LOG_TOOL_CONTENT=1
```

The first sends your prompts and the TUI's replies, the second each tool call's input and output. Replies stay out when `OTEL_LOG_ASSISTANT_RESPONSES=0` is set, or a managed configuration turns them off. Kaeso drops content a source sends while the source doesn't keep content.

## What Kaeso reads

| Grok Build TUI event | In Kaeso |
| --- | --- |
| `grok_code.api_request` | A request: model, tokens with cache reads and writes, reasoning, and the cost xAI reported |
| `grok_code.api_error` | A failed request; a rate limit is a 429 |
| `grok_code.user_prompt`, `grok_code.assistant_response` | The turn's prompt, with its first request, and its reply, with its last |
| `grok_code.tool_result` of an MCP tool | A tool call with its server, tool, duration and outcome |

The TUI counts the whole prompt as input, cached tokens included, and passes on the output count of the API it called. Over the Responses API, the default for Grok models, that count includes the reasoning; an output count smaller than the reasoning leaves it out, so Kaeso adds the two. Kaeso keeps input, cache and reasoning as counts of their own.

The TUI's requests count as xAI's, priced from the project's catalogue or KPMR. A model xAI doesn't sell, such as a Claude model, counts at the provider that prices it in the project's catalogue. Without a price there, it counts at its maker or its only seller in KPMR. A request still without a price counts as xAI's, at the cost the TUI reported.

When you're signed in with an account that has an email address, each event names it, so a source that matches members by email counts the request for that member.

## Next steps

- [Sources](../concepts/sources.md): How Kaeso counts observed requests, and whose they are.
- [Claude Code](claude-code.md): Count Claude Code's requests and MCP tool calls.

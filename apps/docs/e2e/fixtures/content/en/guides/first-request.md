---
title: First request
description: Send a first request through the gateway, step by step.
order: 3
steps: true
---

Send a first request through Kaeso and read its reply.

## Before you begin

- An API key from [Keys and limits](keys-and-limits.md).

## Set up your tool

Point your tool at the install:

```json tab="Claude Code" title="~/.claude/settings.json"
{ "env": { "ANTHROPIC_BASE_URL": "https://kaeso.example.com" } }
```

```toml tab="Codex" title="~/.codex/config.toml"
model_provider = "kaeso"
```

## Send the request

Send a request with curl:

```bash
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

The reply holds the text and its usage:

```json collapsed
{
  "id": "resp_01JAR2N7",
  "object": "response",
  "model": "claude-haiku-4-5",
  "status": "completed",
  "output": [
    {
      "type": "message",
      "role": "assistant",
      "content": [{ "type": "output_text", "text": "Requests pass the gate." }]
    }
  ],
  "usage": { "input_tokens": 12, "output_tokens": 9 }
}
```

## Next steps

- [Provider keys](provider-keys.md): Connect the providers the gateway calls.

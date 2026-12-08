---
title: Erste Anfrage
description: Eine erste Anfrage über das Gateway senden, Schritt für Schritt.
order: 3
steps: true
---

Senden Sie eine erste Anfrage über Kaeso und lesen Sie die Antwort.

## Bevor Sie beginnen

- Ein API-Schlüssel aus [Schlüssel und Limits](keys-and-limits.md).

## Ihr Werkzeug einrichten

Richten Sie Ihr Werkzeug auf die Installation aus:

```json tab="Claude Code" title="~/.claude/settings.json"
{ "env": { "ANTHROPIC_BASE_URL": "https://kaeso.example.com" } }
```

```toml tab="Codex" title="~/.codex/config.toml"
model_provider = "kaeso"
```

## Die Anfrage senden

Senden Sie eine Anfrage mit curl:

```bash
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

Die Antwort enthält den Text und seinen Verbrauch:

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

## Nächste Schritte

- [Anbieter-Schlüssel](provider-keys.md): Die Anbieter verbinden, die das Gateway aufruft.

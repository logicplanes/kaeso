---
title: OpenClaw
description: Fügen Sie Kaeso als Modellanbieter Ihrer OpenClaw-Agents hinzu.
---

[OpenClaw](https://docs.openclaw.ai/) nimmt Kaeso als eigenen Anbieter an. Tragen Sie ihn mit den Modellen, die Ihre Agents nutzen, in `~/.openclaw/openclaw.json` ein. OpenClaw liest den Schlüssel aus `KAESO_API_KEY`:

```json5
{
  models: {
    providers: {
      kaeso: {
        baseUrl: "https://kaeso.example.com/v1",
        apiKey: "${KAESO_API_KEY}",
        api: "openai-completions",
        models: [
          {
            id: "claude-haiku-4-5",
            name: "Claude Haiku 4.5",
            input: ["text", "image"],
            contextWindow: 200000,
            maxTokens: 64000,
            compat: { supportsUsageInStreaming: true },
          },
        ],
      },
    },
  },
  agents: { defaults: { model: { primary: "kaeso/claude-haiku-4-5" } } },
}
```

Prüfen Sie die Einrichtung mit einem Agent-Durchlauf:

```bash
openclaw agent --local -m "Write a haiku about gateways."
```

Der Agent antwortet, und die Anfrage erscheint in den [Anfrageprotokollen](../console/request-logs.md) Ihres Projekts.

## Weitere Modelle hinzufügen

Geben Sie jedem Modell, das Ihre Agents aufrufen, einen Eintrag unter `models`. Seine `id` ist der Name des Modells in Ihrem Projekt: ein Alias, `provider/model` oder die ID des Modells. Übernehmen Sie `contextWindow` und `maxTokens` aus `context_length` und `top_provider.max_completion_tokens` in [`GET /v1/models`](../api/model-api.md#modelle-auflisten). Wählen Sie dann ein Modell pro Durchlauf mit `--model kaeso/<model>` oder als Standard mit `openclaw models set kaeso/<model>`.

`openclaw onboard` mit einem eigenen Anbieter liest stattdessen jedes Modell aus Kaeso. Es schreibt den Schlüssel allerdings in die Konfigurationsdatei und gibt jedem Modell ein Kontextfenster von 128.000 Token.

## Token in Streams zählen

`compat: { supportsUsageInStreaming: true }` lässt OpenClaw am Ende eines Streams nach der Nutzung fragen. Kaeso sendet sie mit den Kosten der Anfrage. Ohne die Einstellung warnt OpenClaw, dass der Anbieter keine Token-Nutzung geliefert hat, und zählt einen gestreamten Durchlauf mit null Token.

## Claude im Anthropic-Format aufrufen

Für Claude-Modelle kann ein zweiter Anbieter `api: "anthropic-messages"` nutzen. Seine Basis-URL hat kein `/v1`, weil OpenClaw `/v1/messages` selbst anhängt:

```json5
{
  models: {
    providers: {
      "kaeso-anthropic": {
        baseUrl: "https://kaeso.example.com",
        apiKey: "${KAESO_API_KEY}",
        api: "anthropic-messages",
        models: [
          {
            id: "claude-haiku-4-5",
            name: "Claude Haiku 4.5",
            input: ["text", "image"],
            contextWindow: 200000,
            maxTokens: 64000,
          },
        ],
      },
    },
  },
}
```

## Nächste Schritte

- [Modelle und Aliasse](../console/models-and-aliases.md): Nehmen Sie die Modelle, die Ihre Agents aufrufen, in den Katalog des Projekts auf.
- [API-Schlüssel](../console/api-keys.md): Geben Sie OpenClaw einen eigenen Schlüssel, beschränkt auf die Modelle, die es braucht.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viel Ihre Agents ausgeben können.

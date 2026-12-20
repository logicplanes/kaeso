---
title: Andere Tools
description: Binden Sie Qwen Code, Aider, Cline, Continue, Crush, Copilot CLI, Goose, Kilo Code und andere Tools an Ihre Installation an.
order: 6
---

Binden Sie jedes Tool an, in dem Sie eine Basis-URL für OpenAI oder Anthropic setzen können:

| Das Tool spricht | Basis-URL | Den Schlüssel senden als |
| --- | --- | --- |
| OpenAI Chat Completions oder Responses | `https://kaeso.example.com/v1` | API-Schlüssel oder Bearer-Token |
| Anthropic Messages | `https://kaeso.example.com` | API-Schlüssel (`x-api-key`) oder Bearer-Token |

Manche Tools brauchen mehr als die Basis-URL. Lehnt ein Limit eine Anfrage ab, bekommt jedes Tool einen Fehler, der das Limit nennt und wann es zurückgesetzt wird.

## Qwen Code

[Qwen Code](https://github.com/QwenLM/qwen-code) spricht OpenAI Chat Completions. Wählen Sie OpenAI als Anmeldung und das Modell mit `-m`:

```bash
export OPENAI_BASE_URL=https://kaeso.example.com/v1
export OPENAI_API_KEY=sk-kso-…
qwen --auth-type openai -m claude-sonnet-5-5
```

## Aider

Starten Sie [Aider](https://aider.chat/docs/llms/openai-compat.html) mit `--model openai/<model>` und `OPENAI_API_BASE=https://kaeso.example.com/v1` oder mit `--model anthropic/<model>` und `ANTHROPIC_API_BASE=https://kaeso.example.com`. Fügen Sie `--no-show-model-warnings` für Modelle hinzu, die Aider nicht kennt; seine Token-Zahlen sind eigene Schätzungen.

Bevor Sie einen Chat auf ein Claude-Modell umstellen, führen Sie `/clear` aus. Aider sendet das lesbare Reasoning von Modellen wie DeepSeek als Text zurück, und Claude kann so ein Gespräch ablehnen.

## Cline

Führen Sie `cline auth` aus, wählen Sie **Bring your own provider** und dann **OpenAI Compatible**, und geben Sie `https://kaeso.example.com/v1` als Basis-URL, den API-Schlüssel und das Modell ein ([Cline CLI](https://docs.cline.bot/cline-cli/overview)). Cline nimmt eine Basis-URL nur für seinen OpenAI-kompatiblen Anbieter an, also laufen auch Claude-Modelle über Chat Completions.

In einem Skript macht `cline auth -p openai -k <key> -b https://kaeso.example.com/v1 -m <model>` dasselbe. Andere Benutzer des Rechners können den Schlüssel in der Prozessliste lesen, solange es läuft.

## Continue

Fügen Sie ein Modell mit `provider: openai` und `apiBase: https://kaeso.example.com/v1` hinzu oder mit `provider: anthropic` und `apiBase: https://kaeso.example.com/v1/` ([Anbieter in Continue](https://docs.continue.dev/customize/model-providers/top-level/openai)).

## Crush

Fügen Sie einen Anbieter mit `type: "openai-compat"` und `base_url: "https://kaeso.example.com/v1"` hinzu oder mit `type: "anthropic"` und `https://kaeso.example.com` ([eigene Anbieter in Crush](https://github.com/charmbracelet/crush#custom-providers)). Geben Sie jedem Modell ein `context_window` und ein `default_max_tokens`.

## GitHub Copilot CLI

Setzen Sie `COPILOT_PROVIDER_BASE_URL=https://kaeso.example.com/v1`, `COPILOT_PROVIDER_API_KEY` und `COPILOT_MODEL` ([Modelle in der Copilot CLI](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-llm-models)). Für Anthropic Messages kommt `COPILOT_PROVIDER_TYPE=anthropic` mit `https://kaeso.example.com` dazu, für OpenAI Responses `COPILOT_PROVIDER_WIRE_API=responses`. `COPILOT_OFFLINE=true` überspringt die Anmeldung bei GitHub.

## Goose

Setzen Sie `OPENAI_HOST=https://kaeso.example.com` ohne `/v1`: [Goose](https://goose-docs.ai/docs/getting-started/providers/) hängt `v1/chat/completions` selbst an. Für Anthropic Messages setzen Sie stattdessen `ANTHROPIC_HOST`.

Um eine Sitzung mit einem anderen Modell fortzusetzen, übergeben Sie `--provider` und `--model` an `goose run --resume`. Sonst behält die Sitzung ihr Modell.

## Kilo Code

Fügen Sie in `~/.config/kilo/kilo.json` einen Anbieter mit `npm: "@ai-sdk/openai-compatible"` und `options.baseURL: "https://kaeso.example.com/v1"` hinzu, oder `@ai-sdk/anthropic` mit derselben Basis-URL ([Kilo Code](https://kilo.ai/docs)). Sein Dialog **Custom provider** listet die Modelle Ihres Projekts, sobald Sie Basis-URL und Schlüssel eingeben.

## Nächste Schritte

- [API-Schlüssel](../console/api-keys.md): Beschränken Sie den Schlüssel eines Tools auf die Modelle, die es braucht, oder geben Sie ihm ein Ablaufdatum.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld ein Tool verbrauchen kann.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn ein Tool das Modell eines anderen Anbieters aufruft.

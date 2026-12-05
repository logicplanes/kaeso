---
title: Von LiteLLM umsteigen
description: Übertragen Sie Modelle, Schlüssel, Budgets und Routing eines LiteLLM-Proxys auf Kaeso, und stellen Sie Ihre Apps um.
order: 4
---

Apps, die einen LiteLLM-Proxy aufrufen, wechseln mit drei Änderungen zu Kaeso: die Basis-URL, der Schlüssel und, wo sie abweichen, die Modellnamen. Kaeso hat keine `config.yaml`; Modelle, Schlüssel und Routen richten Sie in der Konsole oder über die [Platform API](../api/platform-api.md) ein.

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [{"role": "user", "content": "Write a haiku about gateways."}]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

completion = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const completion = await client.chat.completions.create({
  model: "claude-haiku-4-5",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

Apps, die die Routen `/anthropic` oder `/gemini` von LiteLLM aufrufen, nutzen stattdessen die eigenen [Anthropic- und Gemini-Endpunkte](calling-models.md) von Kaeso unter derselben Adresse.

## Einstellungen von LiteLLM übertragen

### Modelle und Routing

| LiteLLM | Kaeso |
| --- | --- |
| Ein Eintrag in `model_list` | Ein Modell im [Katalog](../console/models-and-aliases.md) des Projekts |
| `litellm_params.api_key` | Ein [Anbieter-Schlüssel](../console/provider-keys.md) |
| `model_name` | Ein [Alias](../console/models-and-aliases.md#alias-erstellen) oder der eigene Name des Modells |
| Mehrere Deployments unter einem `model_name` | Ein Alias mit einer Aufteilung oder einem Bestes-Schritt |
| `routing_strategy` | Eine Aufteilung nach Gewicht oder ein Bestes-Schritt nach `cost`, `latency`, `throughput` oder `least_busy` |
| `fallbacks`, `context_window_fallbacks` | Der Fallback eines Schritts ([Alias-Routen](../concepts/alias-routes.md#fallbacks)) |
| `num_retries` | **Wiederholungen** des Projekts oder `retries` eines Schritts |
| `timeout`, `request_timeout` | Das Timeout eines Schritts oder der Header `kaeso-timeout` |

### Schlüssel und Limits

| LiteLLM | Kaeso |
| --- | --- |
| Virtueller Schlüssel | Ein [API-Schlüssel](../console/api-keys.md), `sk-kso-…` |
| Master-Key und `/key/generate` | Ein Schlüssel mit Zugriff **Plattform** und die Platform API |
| `models` an einem Schlüssel | Die Modelle, die der Schlüssel aufrufen darf |
| `max_budget`, `budget_duration` | Ein Ausgabenbudget ([Limits und Budgets](../console/limits-and-budgets.md)) |
| `rpm_limit`, `tpm_limit` | Eine Anfragerate, eine Token-Rate |
| `duration` | Das Ablaufdatum des Schlüssels |
| Team | Ein [Projekt](../console/organizations-and-projects.md) |
| Interner Benutzer | Ein [Mitglied](../console/members-and-roles.md) mit einer Rolle |

### Protokolle und Funktionen

| LiteLLM | Kaeso |
| --- | --- |
| Ausgabenprotokolle | Die [Anfrageprotokolle](../console/request-logs.md) und die Nutzung |
| Callbacks wie Langfuse oder OpenTelemetry | [OpenTelemetry-Traces](../self-hosting/monitoring.md#traces) |
| Caching | Der [Antwort-Cache](../console/response-cache.md) |
| Guardrails | [Guardrails](../console/guardrails.md) |
| Prompt-Verwaltung | [Prompts](../console/prompts.md) |
| MCP-Gateway | Das [MCP-Portal](../concepts/mcp-portal.md) |
| `drop_params` | Keine Entsprechung: Kaeso lehnt ein Feld, das es nicht übertragen kann, mit einem Fehler ab, der es nennt ([Formatübersetzung](../concepts/format-translation.md)) |

## Modellnamen beibehalten

Legen Sie für jeden `model_name`, den Ihre Apps senden, einen Alias an, damit sie ihn weiter senden können. Ein Aliasname hat keine Leerzeichen und kein `/`, also wird ein `model_name` wie `openai/gpt-5-mini` stattdessen zum Modellnamen: Kaeso nimmt `provider/model` für jedes Modell im Katalog an ([Modellnamen](../api/model-api.md#modellnamen)).

## Eine App nach der anderen umstellen

Solange Apps noch LiteLLM aufrufen, kann sein generischer API-Logger jede Anfrage an eine [LiteLLM-Quelle](../sources/litellm.md) in Kaeso melden. Der Verkehr des Proxys erscheint dann in den Anfrageprotokollen, der Nutzung und den Kosten von Kaeso neben den Apps, die Sie schon umgestellt haben. Richten Sie jede App auf Kaeso aus, sobald Sie bereit sind, und entfernen Sie dann den Proxy.

## Nächste Schritte

- [Schnellstart](quick-start.md): Installieren Sie Kaeso, und verbinden Sie Ihren ersten Anbieter.
- [Alias-Routen](../concepts/alias-routes.md): Bauen Sie Ihre Fallbacks und Ihre Lastverteilung als Routen nach.
- [Limits und Budgets](../console/limits-and-budgets.md): Geben Sie Schlüsseln, Mitgliedern und Projekten ihre Budgets und Raten.
- [LiteLLM](../sources/litellm.md): Zählen Sie die Anfragen des Proxys in Kaeso, während Sie umstellen.

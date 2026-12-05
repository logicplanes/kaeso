---
title: Von Helicone umsteigen
description: Stellen Sie Apps vom Gateway von Helicone auf Kaeso um, und finden Sie zu jedem Helicone-Header die Entsprechung.
order: 5
---

Apps, die das AI Gateway oder den Proxy von Helicone aufrufen, wechseln mit einer neuen Basis-URL und einem Kaeso-API-Schlüssel zu Kaeso. Die Header von Helicone entsprechen eigenen Headern und Projekteinstellungen von Kaeso. Die Dienste von Helicone laufen im Wartungsmodus, seit Mintlify das Unternehmen im März 2026 übernommen hat ([Ankündigung von Helicone](https://web.archive.org/web/20260304080716/https://www.helicone.ai/blog/joining-mintlify)).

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

Entfernen Sie `Helicone-Auth` und die übrigen `Helicone-`-Header aus dem Client. Der Kaeso-Schlüssel steht dort, wo vorher der Anbieter-Schlüssel oder der Helicone-Schlüssel stand.

## Header von Helicone übertragen

### Anfragen

| Helicone | Kaeso |
| --- | --- |
| Helicone-API-Schlüssel oder `Helicone-Auth` | Ein Kaeso-[API-Schlüssel](../console/api-keys.md) als Bearer-Token |
| In Helicone gespeicherte Anbieter-Schlüssel | [Anbieter-Schlüssel](../console/provider-keys.md) der Organisation |
| `gpt-5-mini/openai`, nur ein Anbieter | `openai/gpt-5-mini` ([Modellnamen](../api/model-api.md#modellnamen)) |
| Eine kommagetrennte Liste von Modellen als Fallbacks | Ein Alias mit Fallbacks ([Alias-Routen](../concepts/alias-routes.md#fallbacks)) |
| `Helicone-Retry-Enabled` | **Wiederholungen** des Projekts oder `retries` eines Schritts |
| `Helicone-RateLimit-Policy` | Raten und Budgets für Schlüssel, Mitglieder und Projekte ([Limits und Budgets](../console/limits-and-budgets.md)) |
| `Helicone-Cache-Enabled`, `Cache-Control` | Der [Antwort-Cache](../console/response-cache.md), mit `Cache-Control` pro Anfrage |
| `prompt_id` und `inputs` | `kaeso-prompt` und `kaeso-prompt-variables` ([Prompts in Anfragen](../api/prompts.md)) |

### Protokolle

| Helicone | Kaeso |
| --- | --- |
| `Helicone-Property-<Name>` | Der Header `kaeso-tags`, bis zu 10 Tags wie `checkout` |
| `Helicone-Session-Id` | Ein Tag wie `session:4f2a` |
| `Helicone-User-Id` | Ein Schlüssel pro Mitglied oder Dienstkonto |
| `Helicone-Omit-Request`, `Helicone-Omit-Response` | `kaeso-log-content: off`, für beides |
| `Helicone-Id` in der Antwort | `kaeso-request-id` |
| Feedback und Bewertungen | `POST /v1/feedback` ([Feedback-Bewertungen](../api/model-api.md#feedback-bewertungen)) |
| Exporte in andere Tools | [OpenTelemetry-Traces](../self-hosting/monitoring.md#traces) |

Die Tags von Kaeso sind Werte, keine Namen mit Werten. Ein Tag hat 1 bis 64 Kleinbuchstaben, Ziffern, `.`, `_`, `:` und `-`, also steht `team:checkout` für `Helicone-Property-Team: checkout`. Eine Anfrage mit einem anderen Tag lehnt Kaeso mit 400 ab.

## Apps umstellen, die ohne den Proxy protokollieren

Apps, die ihre Protokolle asynchron an Helicone senden, ohne seinen Proxy, können stattdessen an eine [Quelle](../sources/index.md) in Kaeso melden. Eine OpenTelemetry-Quelle nimmt GenAI-Spans und -Events an ([OpenTelemetry](../sources/opentelemetry.md)). Die Anfragen zählen dann in den Protokollen, der Nutzung und den Kosten des Projekts, auch wenn Kaeso sie nicht routen oder begrenzen kann.

## Nächste Schritte

- [Schnellstart](quick-start.md): Installieren Sie Kaeso, und verbinden Sie Ihren ersten Anbieter.
- [Alias-Routen](../concepts/alias-routes.md): Bauen Sie die Fallbacks von Helicone als Routen nach.
- [Anfrageprotokolle](../console/request-logs.md): Finden Sie Anfragen nach Schlüssel, Modell, Tag oder Status.
- [Modell-API](../api/model-api.md): Schlagen Sie jeden Header nach, den Kaeso liest und sendet.

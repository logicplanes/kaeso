---
title: Prompts in Anfragen
description: Einen Prompt aus der Bibliothek des Projekts per Namen, mit Version oder Label und seinen Variablen, in eine Modellanfrage einfüllen.
order: 1
---

Ein Projekt bewahrt seine Prompts auf der Konsolenseite **Prompts** in Versionen auf ([Prompts](../console/prompts.md)). Eine App nennt einen Prompt in einer Modellanfrage, statt seinen Text zu senden, und Kaeso füllt die Version ein, die die Anfrage verlangt. Was Apps erhalten, ändern dann eine neue Version und ein verschobenes Label, kein Deployment.

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -H "kaeso-prompt: support-reply" \
  -H 'kaeso-prompt-variables: {"company": "Acme"}' \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [{"role": "user", "content": "Where is my parcel?"}]
  }'
```

```python tab="Python"
import json
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

reply = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Where is my parcel?"}],
    extra_headers={
        "kaeso-prompt": "support-reply",
        "kaeso-prompt-variables": json.dumps({"company": "Acme"}),
    },
)
print(reply.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const reply = await client.chat.completions.create(
  {
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Where is my parcel?" }],
  },
  {
    headers: {
      "kaeso-prompt": "support-reply",
      "kaeso-prompt-variables": JSON.stringify({ company: "Acme" }),
    },
  },
);
console.log(reply.choices[0].message.content);
```

Die Header wirken in jedem Format: Chat Completions, Responses, Anthropic Messages und Gemini, auch mit den SDKs von Anthropic und Google Gen AI. Jeder Schlüssel des Projekts, der Modelle aufrufen darf, darf die Prompts des Projekts nutzen.

## Eine Version nennen

`kaeso-prompt` nimmt den Namen des Prompts oder seine ID `prompt_…` und optional nach `@` eine Version:

| Wert des Headers | Version |
| --- | --- |
| `support-reply` | Die mit dem Label `production` |
| `support-reply@3` | Version 3, die sich nie ändert |
| `support-reply@staging` | Die mit dem Label `staging` |
| `support-reply@latest` | Die neueste |

Eine Anfrage ohne Version braucht ein Label `production`; ohne es lehnt Kaeso sie ab. Ein verschobenes Label ändert, was die nächste Anfrage erhält, auf allen Gateways der Installation zugleich.

## Variablen

Der Text eines Prompts kann Variablen enthalten, geschrieben als `{{name}}`. `kaeso-prompt-variables` gibt ihre Werte als JSON-Objekt aus Zeichenketten an. Eine Variable mit einem Standardwert in der Version darf fehlen. Header-Werte enthalten nur ASCII; schreiben Sie andere Zeichen daher als `\u`-Escapes, was `json.dumps` in Python von selbst tut.

Kaeso ersetzt die Variablen in einem Durchgang und nur im Text. Ein Wert, der `{{…}}` enthält, bleibt wie geschrieben, sodass Werte von Personen keine anderen Variablen erreichen.

## OpenAI Responses

Eine Responses-Anfrage kann den Prompt stattdessen in ihrem Feld `prompt` nennen, wie bei den Prompts von OpenAI:

```python tab="Python"
reply = client.responses.create(
    prompt={
        "id": "support-reply",
        "version": "staging",
        "variables": {"company": "Acme"},
    },
    input="Where is my parcel?",
)
```

```ts tab="TypeScript"
const reply = await client.responses.create({
  prompt: { id: "support-reply", version: "staging", variables: { company: "Acme" } },
  input: "Where is my parcel?",
});
```

Ist `id` der Name oder die ID eines Prompts des Projekts, füllt Kaeso ihn ein und lässt `prompt` aus dem Gesendeten weg. `version` ist eine Nummer oder ein Label, und ohne sie gilt `production`. Die Anfrage darf `model` weglassen und erhält dann das Modell, das die Version nennt. Jede andere `id`, etwa die eigenen `pmpt_…` von OpenAI, geht wie bisher an den Anbieter. Einen Prompt zugleich in `prompt` und in `kaeso-prompt` zu nennen, wird abgelehnt.

## Wie Kaeso ihn einfüllt

Kaeso füllt den Prompt in die dekodierte Anfrage ein, bevor irgendetwas anderes sie liest. Die Wahl des Modells, [Guardrails](../console/guardrails.md), [Limits](../console/limits-and-budgets.md), der [Antwort-Cache](../console/response-cache.md) und die Kosten sehen alle die gefüllte Anfrage.

- Die Systemnachrichten der Version kommen vor den eigenen Systemtext der Anfrage, ihre übrigen Nachrichten vor die Nachrichten der Anfrage.
- Die eigenen Einstellungen der Anfrage gewinnen. Temperatur, Top P, höchstens Ausgabe-Tokens und Reasoning-Aufwand der Version gelten, wo die Anfrage keine setzt.
- Das Modell der Version gilt nur für eine Responses-Anfrage ohne `model`.
- Prompts enthalten nur Text. Bilder und Dateien gehören in die Anfrage.

Das [Anfrageprotokoll](../console/request-logs.md) behält die Anfrage so, wie die App sie gesendet hat, und nennt Prompt und Version daneben. Sein Filter **Prompt** findet die Anfragen eines Prompts, und der Export hat die Spalten `prompt` und `prompt_version`.

Prompts füllen Anfragen aus, die Text erzeugen, und deren Token-Zählungen. Batches und Realtime-Sitzungen nehmen keine.

## Fehler

Kaeso lehnt diese Anfragen mit Status 400 im Format der App ab, bevor etwas den Anbieter erreicht. `param` nennt den Header oder das Feld.

| Problem | `param` |
| --- | --- |
| `kaeso-prompt` ist kein Name, `name@3` oder `name@label` | `kaeso-prompt` |
| Kein Prompt des Projekts hat diesen Namen, oder er ist archiviert | `kaeso-prompt` |
| Die Version oder das Label gibt es nicht, oder der Prompt hat keine Versionen | `kaeso-prompt` oder `prompt.version` |
| Die Variablen sind kein JSON-Objekt aus Zeichenketten | `kaeso-prompt-variables` oder `prompt.variables` |
| Eine Variable ohne Standardwert erhält keinen Wert | `kaeso-prompt-variables.<name>` oder `prompt.variables.<name>` |
| Ein Wert nennt eine Variable, die die Version nicht hat | `kaeso-prompt-variables.<name>` oder `prompt.variables.<name>` |
| Ein Wert ist länger als 64 KiB | `kaeso-prompt-variables.<name>` oder `prompt.variables.<name>` |
| `kaeso-prompt-variables` ohne `kaeso-prompt` | `kaeso-prompt-variables` |
| Ein Prompt in einer Anfrage, die keinen Text erzeugt, etwa Embeddings | `kaeso-prompt` |

## Nächste Schritte

- [Prompts](../console/prompts.md): Prompts und Versionen hinzufügen, Labels verschieben und vergleichen, wie Versionen abschneiden.
- [Modell-API](model-api.md): Endpunkte, Header und Modellnamen nachschlagen.
- [Anfrageprotokolle](../console/request-logs.md): Die Anfragen eines Prompts finden und bewerten.

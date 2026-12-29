---
title: Message-Batches-API
description: Viele Messages-Anfragen zum halben Preis ausführen, mit Anthropics Message-Batches-API, innerhalb Ihrer Schlüssel und Limits.
order: 9
---

Ein Message Batch führt viele Messages-Anfragen an ein Claude-Modell innerhalb von 24 Stunden aus, zum halben Live-Preis. Kaeso bedient Anthropics Message-Batches-API, sodass der Batch-Ablauf des Anthropic-SDKs unverändert funktioniert: einen Batch anlegen, nach seinem Stand fragen und seine Ergebnisse lesen ([Batch Processing](https://platform.claude.com/docs/en/build-with-claude/batch-processing)). Für OpenAIs Batch-Format siehe die [Batches-API](batches.md).

```bash tab="curl"
curl https://kaeso.example.com/v1/messages/batches \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "requests": [
      {
        "custom_id": "request-1",
        "params": {
          "model": "claude-haiku-4-5",
          "max_tokens": 1024,
          "messages": [{"role": "user", "content": "Hello"}]
        }
      }
    ]
  }'
```

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(base_url="https://kaeso.example.com", api_key=os.environ["KAESO_API_KEY"])

batch = client.messages.batches.create(
    requests=[
        {
            "custom_id": "request-1",
            "params": {
                "model": "claude-haiku-4-5",
                "max_tokens": 1024,
                "messages": [{"role": "user", "content": "Hello"}],
            },
        }
    ]
)
batch = client.messages.batches.retrieve(batch.id)
if batch.processing_status == "ended":
    for line in client.messages.batches.results(batch.id):
        print(line.custom_id, line.result.type)
```

```typescript tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

let batch = await client.messages.batches.create({
  requests: [
    {
      custom_id: "request-1",
      params: {
        model: "claude-haiku-4-5",
        max_tokens: 1024,
        messages: [{ role: "user", content: "Hello" }],
      },
    },
  ],
});
batch = await client.messages.batches.retrieve(batch.id);
if (batch.processing_status === "ended") {
  for await (const line of await client.messages.batches.results(batch.id)) {
    console.log(line.custom_id, line.result.type);
  }
}
```

## Welche Modelle

Ein Message Batch läuft bei Anthropic, mit dem Anthropic-Schlüssel des Projekts, zum halben Live-Preis. Jede Anfrage eines Batches nennt dasselbe Modell, und dieses Modell ist eines von Anthropic. Kaeso übersetzt Batches noch nicht zwischen Formaten, also wird ein Modell eines anderen Anbieters abgelehnt.

## Endpunkte

| Methode und Pfad | Was er tut |
| --- | --- |
| `POST /v1/messages/batches` | Legt einen Batch aus `requests` an, je eine `custom_id` und die `params` einer Messages-Anfrage |
| `GET /v1/messages/batches` | Listet die Message Batches des Projekts, neueste zuerst, so wie Kaeso sie zuletzt von Anthropic gelesen hat (`limit`, `after_id`, `before_id`) |
| `GET /v1/messages/batches/{message_batch_id}` | Liest einen Batch und fragt dabei Anthropic nach seinem Stand |
| `POST /v1/messages/batches/{message_batch_id}/cancel` | Bricht einen Batch ab |
| `DELETE /v1/messages/batches/{message_batch_id}` | Löscht einen beendeten Batch, auch bei Anthropic |
| `GET /v1/messages/batches/{message_batch_id}/results` | Streamt die Ergebnisse eines beendeten Batches als JSONL, eine Zeile je Anfrage |

Ein Batch hat eine Kaeso-ID (`msgbatch_…`). Seine `results_url` zeigt auf die Adresse Ihrer Modell-API (`api_url`, oder `public_url`, wenn es keine gibt), nie auf Anthropic. Er antwortet nur Schlüsseln des Projekts, das ihn angelegt hat; für jeden anderen Schlüssel gibt es ihn nicht. Er bleibt bei Anthropic unter dem Anbieter-Schlüssel, der ihn angelegt hat: Nutzt das Projekt einen anderen Schlüssel für Anthropic, erreicht Kaeso ihn nicht mehr.

Kaeso behält keine Kopie der Ergebnisse. Es streamt sie von Anthropic, sobald eine App danach fragt, und schreibt jede Zeile neu, wie sie ankommt; Anthropic behält sie 29 Tage nach dem Anlegen des Batches. Das Löschen eines Batches löscht seine Ergebnisse bei Anthropic, daher löscht Kaeso nur einen beendeten Batch, nachdem es seine Ergebnisse verbucht hat. Solange es sie noch verbucht, bekommt der Aufruf 409 `conflict_error`, den die Anthropic-SDKs von selbst wiederholen. Brechen Sie einen laufenden Batch zuerst ab.

## Was Kaeso prüft

Kaeso liest jede Anfrage so, wie `/v1/messages` eine Live-Anfrage liest, bevor irgendetwas Anthropic erreicht:

- Jede Anfrage hat eine eigene `custom_id`, 1 bis 64 Buchstaben, Ziffern, `_` oder `-`, und `params`, die eine gültige Messages-Anfrage sind.
- Eine Anfrage lässt `stream`, `speed` und `fallbacks` weg und verlangt `max_tokens` von mindestens 1, wie Anthropic es in einem Batch fordert. Ein `thread` wird abgelehnt, wie bei einer Live-Anfrage.
- Das Modell wird wie bei einer Live-Anfrage aufgelöst, nach Name, `provider/model` oder ID, und der Schlüssel muss es nutzen dürfen. Ein Alias wird abgelehnt: Ein Batch nennt ein Modell. Ebenso ein abgeschaltetes Modell oder eines, das Anthropic dem Schlüssel des Projekts nicht bereitstellt.
- Auch jedes weitere Modell, das eine Anfrage nennt, etwa das eines Werkzeugs, muss der Schlüssel nutzen dürfen ([das Modell](../concepts/request-flow.md#das-modell)).
- Das Modell kann, was jede Anfrage von ihm verlangt, etwa Tools oder Thinking, und jedes Tool-Ergebnis folgt seinem Tool-Aufruf.
- Der Anthropic-Schlüssel des Projekts ist ein API-Schlüssel.
- Das Projekt nutzt keine [Guardrails](../console/guardrails.md). Eine Guardrail prüft jede Anfrage und Antwort im Vorbeigehen, und die Anfragen und Antworten eines Batches kommen nicht einzeln vorbei.

Eine Anfrage, die eine Regel verletzt, lehnt den ganzen Batch ab und nennt die Anfrage, etwa `requests.3.params.max_tokens`. Kaeso schreibt jede Anfrage für Anthropic neu, mit dem Modell so, wie Anthropic es nennt, sodass ein Modell mit abweichender **Modell-ID beim Anbieter** unter dieser ID läuft. Die Header `kaeso-left-out` und `kaeso-adapted` der Antwort nennen je einmal, was Kaeso in irgendeiner Anfrage weggelassen oder angepasst hat, wie bei einer Live-Anfrage.

Der Body muss in das Body-Limit der Modell-API passen (`body_limits.model_api`). Wie jede Anfrage an die Modell-API darf er mit `gzip` oder `zstd` komprimiert sein.

## Kosten, Limits und Protokolle

- Das Anlegen eines Batches zählt als eine Anfrage gegen die Raten des Schlüssels. Seine Anfragen zählen nicht gegen Raten pro Minute. Das Anlegen eines Batches prüft und reserviert seine Höchstzahl an Tokens und die Ausgaben zum halben Preis gegen harte Token- und Ausgabenbudgets, bis der Batch endet, und lehnt Funktionen ab, die ein Ausgabenbudget nicht bepreisen kann.
- Endet ein Batch, verbucht Kaeso jede Anfrage, die lief, als Anfrage an das Modell des Batches, zum halben Live-Preis. Das [Anfrage-Log](../console/request-logs.md) hat für jede einen Eintrag, mit Anthropics Nutzung, ihren Kosten, dem Anbieter-Schlüssel, der bezahlt hat, und ihrer `custom_id` als Anfrage-ID des Anbieters. Websuchen kosten den vollen Preis, wie Anthropic sie [berechnet](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool#batch-requests).
- Jede Anfrage wird einmal verbucht. Hält ein Gateway an, während es einen Batch verbucht, verbucht das nächste nur den Rest.
- Eine Anfrage, die bei Anthropic scheiterte, wird mit ihrem Status und ohne Nutzung verbucht. Eine Anfrage, die abgebrochen wurde oder abgelaufen ist, lief nie und wird nicht verbucht.
- Kaeso fragt Anthropic alle fünf Minuten nach offenen Batches, und immer, wenn eine App nach einem Batch oder seinen Ergebnissen fragt. Eine App wartet nicht, während Kaeso die Ergebnisse verbucht.

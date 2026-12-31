---
title: Kosten, Header und Feedback
description: Was Kaeso jeder Antwort mitgibt, ihre Kosten und Header, und wie Apps eine Antwort nachträglich bewerten.
order: 2
---

Neben der Antwort des Modells trägt jede Antwort, was Kaeso ergänzt: was sie gekostet hat, wohin sie ging und wie sie behandelt wurde. Apps können eine Antwort nachträglich mit einer Feedback-Bewertung versehen.

## Kosten in Antworten

Das Nutzungsobjekt einer Antwort nennt die Kosten der Anfrage. Coding-Tools, SDKs und Evaluierungswerkzeuge zeigen so, was Kaeso berechnet hat, statt die Token selbst zu bepreisen. Chat Completions und Responses tragen sie als `usage.cost`, wie OpenRouter, die Messages-API in `usage` und die Gemini-API in `usageMetadata`.

Ein Stream nennt sie einmal, in der Nutzung, mit der er endet: im Chat-Completions-Chunk, den `stream_options.include_usage` anfordert, in `response.completed`, in `message_delta` oder im letzten Chunk von Gemini. Mit `stream_options.continuous_usage_stats` hat die Nutzung jedes Chunks keine Kosten; der Nutzungs-Chunk am Ende hat sie. Nennt die Anfrage weitere Modelle, fehlen die Kosten im Stream, sofern der Anbieter nicht vorab sagt, welches antwortet: Das zeigt sich erst am Ende. Das Anfrageprotokoll enthält sie.

| Feld | Wert |
| --- | --- |
| `cost` | Der Betrag in USD als Zahl, wie ihn der Eintrag im Anfrageprotokoll nennt; `0` bei einem Treffer im Antwort-Cache |
| `cost_partial` | `true`, wenn ein Teil der Anfrage keinen Preis hatte und `cost` deshalb unter den ganzen Kosten liegt; sonst nicht vorhanden |
| `cost_currency`, `cost_in_currency` | Die Währung der Organisation und der Betrag darin zum heutigen Kurs, wenn die Währung nicht USD ist ([Währungen](../concepts/currencies.md)) |

Die Gemini-API schreibt die letzten drei `costPartial`, `costCurrency` und `costInCurrency`. `cost` fehlt, wenn das Modell gar keinen Preis hat. Meldet der Anbieter keine Nutzung, schätzt Kaeso die Token. Eine nicht gestreamte Antwort nennt dann die Kosten der Schätzung; ein Stream nennt keine, weil Kaeso erst nach seinem Ende schätzt. Embeddings, Bilder, Audio, Reranking und Entscheidungen nennen ihre Kosten nur im Header `kaeso-cost`. Eine [Echtzeit-Sitzung](realtime.md) nennt sie in keinem von beiden: Ihre Ereignisse tragen keine Kosten, ihr Eintrag im Anfrageprotokoll schon.

Der Playground und Schlüssel, deren Inhaber im Projekt `costs.view` hat, erhalten diese Felder; andere Schlüssel erhalten keine. Die Kostenfelder, die ein Anbieter in seine eigene Nutzung schreibt, erreichen die App nie so, wie er sie schreibt: Kaeso schreibt seine eigenen, die bei OpenRouter dem entsprechen, was OpenRouter als berechnet nennt ([Hinweise zu Anbietern](../concepts/provider-notes.md)). Die SDKs von OpenAI und Anthropic behalten die Felder als zusätzliche Felder, etwa `usage.cost` in Python. Googles Gen AI SDK lässt Felder weg, die seine Typen nicht definieren; dort nennen der rohe Body und der Header `kaeso-cost` die Kosten.

Die Felder sind in jedem Projekt eingeschaltet. Ein Projekt, dessen Apps Felder ablehnen, die die API ihres Anbieters nicht definiert, schaltet sie in seinen Einstellungen mit **Kosten in Antworten** aus ([Projekteinstellungen](../console/organizations-and-projects.md#projekteinstellungen-ändern)). Der Header `kaeso-cost` und das Anfrageprotokoll bleiben.

## Antwort-Header

#### `kaeso-request-id`

Die ID der Anfrage, `req_…`, in jeder Antwort. Das Anfrageprotokoll zeigt dieselbe ID.

#### `kaeso-upstream-request-id`

Die ID, die der Anbieter seiner Antwort gab (sein `request-id`, `x-request-id` oder das `cf-aig-log-id` von Cloudflare AI Gateway), für seinen Support. In Antworten und in Fehlern, die der Anbieter beantwortet hat, vom Routenschritt, der antwortete; fehlt bei einem Treffer im Antwort-Cache, bevor ein Anbieter antwortete und wenn der Anbieter keine sendete. Das Anfrageprotokoll zeigt sie als **Upstream-Anfrage**.

#### `kaeso-cost`

Was eine nicht gestreamte Antwort gekostet hat, wie ihr Eintrag im Anfrageprotokoll sagen wird, zum [eigenen Preis](../concepts/currencies.md#projektpreise) des Projekts, wo es einen gesetzt hat: der Betrag in USD, `0` bei einem Treffer im Antwort-Cache oder `unknown`, wenn das Modell keinen Preis für das hat, was es gemacht hat. Nur wenn der Inhaber des Schlüssels im Projekt `costs.view` hat; nicht beim Start eines Videojobs oder einer Bildgenerierung, die abgerechnet werden, wenn sie enden.

#### `kaeso-provider`

Der Anbieter, der die Anfrage bedient hat, etwa `anthropic`, sobald das Modell feststeht, auch bei Fehlern.

#### `kaeso-model`

Die Modell-ID des Anbieters, sobald das Modell feststeht, auch bei Fehlern.

#### `kaeso-left-out`

Was Kaeso weggelassen hat, weil das Modell keine Entsprechung hat, so benannt wie in der Anfrage, etwa `tools[1], text.verbosity`, `temperature` für ein Modell, das nur seine Standardtemperatur annimmt, und auch `top_p` und `top_k`, wenn dieses Modell Claude ist, etwa Claude Opus 4.7 und neuer, oder `messages[4].output_config.effort` für die Aufwandsstufe einer Systemnachricht; `frequency_penalty` mit `0` für ein Modell, dessen Format keine Penalties hat; `messages[1].name` für den Teilnehmernamen einer Chat-Completions-Nachricht; `seed` für ein Modell, das über OpenAI Responses bedient wird; `service_tier` von Codex für eines, das es nicht wird; `top_k` oder Geminis `generationConfig.topK` für ein Modell ohne Top-k; ein Item der Unterhaltung mit Typ und ID, etwa `web_search_call ws_67c9…`. Eine Unterhaltung kommt mit jedem Zug ganz mit. Von ihren Items und Nachrichten nennen dieser Header und `kaeso-adapted` deshalb je Art die ersten drei und zählen die übrigen, etwa `agent message (9 more)`. Beide Header bleiben höchstens 1 KiB lang, weil Proxys für alle Header einer Antwort nur wenige KiB annehmen: Ein längerer nennt weniger und zählt mehr, etwa `agent message (12)`, und endet mit der Zahl der übrigen, etwa `37 more`. Ein Komma in einer ID und jedes Zeichen, das ein Header nicht tragen kann, steht als `_`. Nur an Antworten, die etwas weggelassen haben ([weggelassene Tools](../development/kpp/cross-format.md#weggelassene-tools), [Modelle ohne Aufwandsstufen](../development/kpp/reasoning.md#modelle-ohne-aufwandsstufen), [neutrale Werte](../development/kpp/sampling.md#neutrale-werte), [Top K](../development/kpp/sampling.md#top-k)).

#### `kaeso-adapted`

Die Tools, deren Parameter-Schema Kaeso zu einem Objekt zusammengeführt hat, weil das Modell keine Union an seiner Wurzel annimmt, mit ihrem Pfad in der Anfrage, etwa `tools[0].tools[3]`. Das Modell sieht die Varianten in der Beschreibung des Tools, und seine Aufrufe erreichen die App unverändert. Außerdem die Tool-Aufrufe im Gespräch, deren Argumente Kaeso für ein Modell, das nur Objekte annimmt, zu einem Objekt gemacht hat, als `tool call` mit der ID des Aufrufs, etwa `tool call call_abc`. Und `max_uses` oder `max_tool_calls`, wenn Kaeso eine Websuche, die die App ohne Obergrenze gesendet hat, begrenzt hat, weil ein Ausgabenbudget gilt ([eine Websuche ohne Obergrenze](../concepts/limits.md#eine-websuche-ohne-obergrenze)).

Außerdem die Tool-Ergebnisse, deren Bilder und Dateien Kaeso für ein Chat-Completions-Modell in die nächste Benutzernachricht verschoben hat, als `tool result` mit der ID des Aufrufs, etwa `tool result call_abc`. Außerdem die `metadata.user_id` einer Anthropic-App, die Kaeso als ihren SHA-256-Hash gesendet hat, weil der Anbieter eine kürzere Endnutzer-ID annimmt, etwa die 128 Zeichen von OpenAI. Außerdem ein Ausgabelimit über dem des Modells in einer Anfrage aus einem anderen Format, das Kaeso auf das Maximum des Modells gesenkt hat, mit dem Feld der App, etwa `max_tokens`.

Außerdem das Ausgabelimit einer Anfrage an ein ChatGPT-Abo, dessen Route es ablehnt: Kaeso beendet die Antwort selbst, sobald ihre geschätzte Ausgabe das Limit erreicht, mit dem Stoppgrund des Formats dafür, etwa `max_tokens`, mit dem Feld der App. Außerdem die Stoppsequenzen und ein Ausgabelimit unter 16 Token einer Anfrage aus einem anderen Format an ein Modell, das über OpenAI Responses bedient wird: Kaeso beendet die Antwort selbst an der ersten Stoppsequenz oder am Limit, mit dem Feld der App, etwa `stop` ([OpenAI Responses im Gateway](../development/kpp/sampling.md#openai-responses-im-gateway)). Außerdem abgeschaltetes Thinking für ein Modell, das immer Reasoning nutzt und stattdessen seine niedrigste Aufwandsstufe bekommt, mit dem Feld der App, etwa `thinking`.

Außerdem eine Aufwandsstufe, die das Modell nicht nennt und die zur nächstgelegenen Stufe wird, die es nennt, mit dem Feld der App, etwa `output_config.effort`, und adaptives Denken für ein Claude-Modell ohne adaptives Denken, das zu `enabled`-Denken mit Budget wird, als `thinking`. Ebenso ein Denk-Budget für Claude Opus 4.7 und neuer, die Budgets ablehnen, das zu adaptivem Denken mit der Aufwandsstufe des Budgets wird, als `thinking`, bei einer Gemini-App als `generationConfig.thinkingConfig`. Außerdem die `tool_addition`- und `tool_removal`-Blöcke der Systemnachrichten einer Anthropic-App, deren Tool-Änderungen Kaeso auf die Tool-Liste angewandt hat, die ein Modell in einem anderen Format bekam, mit dem Pfad des Blocks, etwa `messages[4].blocks[1]`.

Außerdem ein Tool, in dessen Parameter-Schema Kaeso ein `pattern` für einen Anbieter umgeschrieben hat, der Patterns kompiliert, mit seinem Pfad, etwa `tools[2]`. Außerdem der JSON-Modus für ein Modell in einem Format ohne ihn, etwa Claude, den Kaeso mit einem Satz am Ende des System-Prompts verlangt, mit dem Feld der App, etwa `response_format`. Außerdem `count_estimated` an einer Token-Zählung, die Kaeso geschätzt hat, weil der Anbieter des Modells nicht zählen kann ([Token-Zählung](../concepts/providers.md)).

Außerdem ein Ausgabeschema, das Kaeso in die Teilmenge umgeschrieben hat, die Claude annimmt, oder dessen Beschreibung oder `strict: false` es für Claude oder Gemini ins Schema übernommen hat, mit dem Feld der App, etwa `response_format`, und ein striktes Tool, dessen Schema es für Claude umgeschrieben hat, mit seinem Pfad ([Anfragen aus anderen Dialekten](../development/kpp/anthropic-messages.md#anfragen-aus-anderen-dialekten)). Nur an Antworten, die ein Tool, einen Aufruf, ein Ergebnis, eine Tool-Änderung, die ID des Endnutzers, das Ausgabelimit, das Ausgabeformat oder die Aufwandsstufe angepasst oder eine Zählung geschätzt haben ([strukturierte Ausgabe](../development/kpp/cross-format.md#strukturierte-ausgabe), [Modelle, die immer Reasoning nutzen](../development/kpp/reasoning.md#modelle-die-immer-reasoning-nutzen), [Tool-Schemas mit Union-Wurzel](../development/kpp/cross-format.md#tool-schemas-mit-union-wurzel), [Argumente von Tool-Aufrufen](../development/kpp/cross-format.md#argumente-von-tool-aufrufen), [Medien in Tool-Ergebnissen](../development/kpp/media.md#medien-in-tool-ergebnissen), [Inline-Tools](../development/kpp/cross-format.md#inline-tools), [Anbieterprofile](../development/kpp/openai-chat-providers.md#anbieterprofile)).

#### `kaeso-route`

Jeder Schritt der Route eines Alias, den die Anfrage erreichte, der Reihe nach als Structured-Field-Liste ([RFC 9651](https://www.rfc-editor.org/rfc/rfc9651)): der Pfad des Schritts, sein `model` als `provider/model`, sein `status` (der des Anbieters oder der, den Kaeso einem eigenen Fehler gibt: 502, wenn der Anbieter nicht erreichbar ist oder Kaesos Schlüssel ablehnt, 504, wenn er nicht rechtzeitig antwortet) und `dur`, seine Dauer in Millisekunden, wenn er scheiterte. Die Antwort selbst kann im Format der App einen anderen Status tragen, etwa 503 für Anthropics 529 an eine OpenAI-App. `tries` zählt, wie oft der Schritt die Anfrage gesendet hat, seine Wiederholungen und die Schlüssel des Projekts für den Anbieter, die er versuchte, eingeschlossen, wenn es mehr als einmal war.

Ein Schritt, den der Schlüssel nicht nutzen darf, trägt `skipped` und kein Modell; ein Schritt, der übersprungen wurde, weil er gerade scheiterte, trägt `skipped` und sein Modell. Der Eintrag eines Bestes-Schritts trägt `by`, den zuerst versuchten Zweig `branch` und den Wert jedes Zweigs als `b0`, `b1`, … ([Bestes](../concepts/alias-routes.md#bestes)). Der Eintrag eines Klassifizierungsschritts trägt `classify`, sein Entscheidungsmodell als `model`, das vergebene `label` oder `else`, `p`, die Wahrscheinlichkeit des Labels in Prozent, `cached` für ein Label, das eine frühere Anfrage erhielt, `else` mit dem Grund, aus dem eine Anfrage ohne Label `else` nahm, etwa `timeout`, und `dur`, wie lange die Anfrage auf das Label wartete ([Klassifizierung](../concepts/alias-routes.md#klassifizierung)). Etwa `"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`.

Nur bei Antworten an einen Alias ([Alias-Routen](../concepts/alias-routes.md#was-apps-und-protokolle-sehen)).

#### `kaeso-limits`

Wie viel von jeder geltenden Rate und jedem harten Budget übrig ist, als Structured-Field-Liste: Ebene (`org`, `project`, `member`, `key`, `group` oder `group_each`), was das Limit zählt (`requests`, `tokens`, `input_tokens`, `output_tokens`, `cached_tokens`, `spend` oder `tool_calls`) und sein Fenster (`minute`, `hour`, `day`, `week`, `month`, `total` oder die Länge eines rollierenden, etwa `24h` oder `7d`), etwa `"key.requests.minute"`, mit `model`, wenn das Limit Modelle nennt, und `provider`, wenn es Anbieter nennt, `limit`, `remaining` und `reset` in Sekunden: bis das Fenster neu beginnt oder bei einem rollierenden, bis sein ältester Verbrauch es verlässt (keins für ein Gesamtbudget). Ausgaben sind ein USD-String. `remaining` gilt vor dieser Anfrage, nur eine Anfragerate zählt sie schon mit.

Nur wenn der Inhaber des Schlüssels die Limits des Projekts sehen darf (`limits.view`), Ausgaben nur mit `costs.view`; eine 429 von Kaeso trägt das Limit, das sie abgelehnt hat, mit `remaining=0` ([Limits und Budgets](../console/limits-and-budgets.md#was-eine-app-sieht)).

#### Rate-Limit-Header

Dieselben Limits wie `kaeso-limits`, in den Headern, die jedes API-Format für seine eigenen Limits hat, für Apps und Coding-Tools, die sie lesen. Jeder kommt vom Limit mit dem wenigsten Rest unter denen, die das zählen, und nennt, was nach dieser Anfrage übrig ist, wie die Header der Anbieter:

- Anthropic Messages: `anthropic-ratelimit-requests-limit`, `-remaining` und `-reset`, ebenso für `tokens`, `input-tokens` und `output-tokens`, den Reset als RFC-3339-Zeit.
- OpenAI-Formate: `x-ratelimit-limit-requests`, `x-ratelimit-remaining-requests` und `x-ratelimit-reset-requests`, ebenso für `tokens`, den Reset als Dauer wie `17s` oder `6m0s`.
- OpenAI Responses zusätzlich: `x-codex-primary-used-percent`, `-window-minutes` und `-reset-at` für das am stärksten genutzte Budget und `x-codex-secondary-*` für die am stärksten genutzte Rate. Codex zeigt sie unter seiner Eingabe und warnt bei 75, 90 und 95 %. Ein Fenster steht in Minuten, ein Monat als 30 Tage.

Eine Ablehnung, die eine Wiederholung nicht übersteht, etwa ein aufgebrauchtes Budget, erreicht Codex ab 0.178 als `usage_limit_reached` mit dem Code `spend_limit_reached`, damit Codex Kaesos Meldung statt seiner eigenen zeigt. Kaeso erkennt Codex an seinem User-Agent. Andere Apps bekommen OpenAIs `insufficient_quota`. Gemini hat solche Header nicht. Gesendet mit denselben Rechten wie `kaeso-limits`.

#### `x-codex-turn-state`

Der Zustand eines Zugs, den OpenAI einer Anfrage über ein [ChatGPT-Konto](../console/provider-keys.md#mit-einem-chatgpt-konto-anmelden) mitgibt, von Kaeso versiegelt. Eine App, die ihn mit den weiteren Anfragen desselben Zugs unverändert zurücksendet, wie Codex es tut, hilft OpenAI, die zwischengespeicherte Eingabe des Zugs zu finden. Er gilt nur für denselben Kaeso-Schlüssel und dasselbe Konto; alles andere in diesem Header lässt Kaeso weg. Nur in Antworten im Format OpenAI Responses.

#### `kaeso-cache`

`hit`, wenn der [Antwort-Cache](../console/response-cache.md) geantwortet hat, `miss`, wenn die Anfrage zum Anbieter ging, `bypass`, wenn sie nicht cachebar war oder die App `Cache-Control: no-store` gesendet hat. Nur in Projekten mit eingeschaltetem Cache.

#### `age`

Die Sekunden seit dem Speichern der gecachten Antwort. Nur bei `kaeso-cache: hit`.

#### `kaeso-guardrails`

Ein Eintrag je [Guardrail](../console/guardrails.md#was-apps-sehen), die die Anfrage oder die Antwort geprüft hat: ihr Name, `phase`, `action`, `category`, `failure` und `dur` in Millisekunden. Nur in Projekten, deren Anfragen Guardrails durchlaufen.

#### `Deprecation`

Kommt mit `Sunset` und `Link`. Der Tag der Abkündigung, der Tag der Abschaltung und Links zum Nachfolger und zur Ankündigung des Anbieters. Nur für ein Modell, das sein Anbieter auslaufen lässt ([Modell-Lebenszyklus](../concepts/model-lifecycle.md#antworten-tragen-die-daten)).

#### `server-timing`

`upload;dur=…`, die Zeit in Millisekunden, die die App zum Senden des Bodys brauchte. Danach `kaeso;dur=…`, die eigene Zeit von Kaeso in Millisekunden, bevor es den Anbieter aufrief, oder bis zur Antwort, wenn die Anfrage keinen erreichte, ohne den Upload und ohne die Zeit, die gescheiterte Schritte eines Alias auf ihre Anbieter gewartet haben. Zuletzt `upstream;dur=…`, die Zeit des Anbieters bis zu seinem ersten Byte, sobald sie bekannt ist.

Ein Stream sendet den Header mit seinen übrigen Headern, daher steht die Zeit, die Kaeso für das Übersetzen des Streams braucht, nur im [Anfrageprotokoll](../console/request-logs.md#anfrage-lesen).

## Feedback-Bewertungen

Eine App teilt Kaeso mit `POST /v1/feedback` mit, wie gut eine Antwort war, und nennt die Anfrage mit der ID aus deren Header `kaeso-request-id`. Jeder Schlüssel des Projekts, der Modelle aufrufen darf, kann jede Anfrage des Projekts bewerten, auch die des Playgrounds und gemeldete. Mit dem OpenAI-SDK:

```bash tab="curl"
curl https://kaeso.example.com/v1/feedback \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "request_id": "req_01m7h88803ep3sk3rt84ynzy2c",
    "name": "helpful",
    "score": true,
    "comment": "Solved it on the first try.",
    "user": "customer-481"
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.chat.completions.with_raw_response.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "helpful", "score": True},
    cast_to=object,
)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.chat.completions
  .create({
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "helpful", score: true },
});
```

Mit dem Anthropic-SDK, dessen Basis-URL kein `/v1` hat:

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.messages.with_raw_response.create(
    model="claude-haiku-4-5",
    max_tokens=200,
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/v1/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "accuracy", "score": 0.8},
    cast_to=object,
)
```

```ts tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.messages
  .create({
    model: "claude-haiku-4-5",
    max_tokens: 200,
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/v1/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "accuracy", score: 0.8 },
});
```

| Feld | Wert |
| --- | --- |
| `request_id` | Die ID der Anfrage, `req_…`. Sie muss eine Anfrage aus dem Projekt des Schlüssels sein |
| `score` | Eine Zahl von 0 bis 1, oder `true` oder `false`, die als 1 und 0 zählen |
| `name` | Optional. Der Name der Bewertung: 1 bis 64 Kleinbuchstaben, Ziffern, `.`, `_`, `:` und `-`; ohne Angabe `score` |
| `comment` | Optional. Höchstens 2.000 Zeichen |
| `user` | Optional. Ihr eigener Name für die Person, die bewertet hat, höchstens 256 Zeichen |

Eine Anfrage hält eine Bewertung je Name: Wer einen Namen erneut sendet, ersetzt diese Bewertung, und dieselbe Bewertung zweimal zu senden ändert nichts. Kaeso antwortet mit der gespeicherten Bewertung: `request_id`, `name`, `score`, `kind` (`number` oder `boolean`) und `updated_at`. Der Aufruf ist keine Modellanfrage: Er kostet nichts und zählt gegen kein Limit.

Fehler kommen in OpenAIs Format. Ein Body, den Kaeso nicht annehmen kann, erhält Status 400, mit dem Feld in `param`. Eine Anfrage, die nicht im Projekt des Schlüssels liegt, erhält Status 404.

Kaeso findet eine Anfrage, sobald ihre Antwort beendet ist. Auf einer Installation mit mehreren Gateways kann eine Anfrage eine Sekunde länger brauchen, bis sie im Protokoll steht. Ein 404 für eine Anfrage aus den letzten 10 Minuten trägt deshalb `x-should-retry: true` und `retry-after: 1`, und die SDKs von OpenAI und Anthropic versuchen es von selbst erneut.

Das [Anfrageprotokoll](../console/request-logs.md#eine-anfrage-bewerten) zeigt, filtert und exportiert die Bewertungen und behält sie genau so lange wie ihre Anfrage. Wer die Metadaten des Protokolls sehen darf, sieht die Bewertungen und die Angabe `user`; Kommentare erfordern das Recht, Inhalte zu sehen. Kaeso behält Kommentare auch in einem Projekt, das keine Inhalte protokolliert; lassen Sie personenbezogene Daten deshalb weg.

---
title: Alias-Routen
description: Leiten Sie jede Anfrage an einen Alias zum passenden Modell, und weichen Sie aus, wenn eines ausfällt.
order: 3
---

Ein Alias hält eine Route: die Schritte, die eine Anfrage nimmt, wenn eine App den Alias als `model` sendet. Eine Route kann auf ein anderes Modell ausweichen, wenn eines scheitert, nach dem verzweigen, was die Anfrage verlangt, und den Verkehr nach Gewicht auf Modelle aufteilen. Sie kann auch das Modell wählen, das gerade am günstigsten, am schnellsten oder am wenigsten ausgelastet ist, oder ein Entscheidungsmodell fragen, welche Art Anfrage es ist, etwa einfach oder komplex, und sie an das Modell für diese Art schicken.

```mermaid
flowchart TD
  accTitle: Eine Alias-Route
  accDescr: Anfragen an den Alias fast, deren Header x-plan paid ist, gehen an Claude Sonnet, das bei einem Fehler auf GPT-5 ausweicht. Jede andere Anfrage wird nach Aufrufer aufgeteilt, 90 Prozent an Claude Haiku und 10 Prozent an GPT-5 mini.
  start([fast]) --> plan{x-plan ist paid}
  plan -->|Dann| sonnet[anthropic/claude-sonnet-5-5]
  sonnet -.->|Fallback| gpt[openai/gpt-5]
  plan -->|Sonst| split{Aufteilung nach Aufrufer}
  split -->|90 %| haiku[anthropic/claude-haiku-4-5]
  split -->|10 %| mini[openai/gpt-5-mini]
```

## Schritte

Eine Route ist ein Baum aus fünf Arten von Schritten. Eine Route aus einem Modell ist der Alias, wie er immer war.

| Schritt | Was er tut |
| --- | --- |
| Modell | Ruft ein Modell aus dem Katalog des Projekts auf. Sein Fallback, ein Schritt beliebiger Art, übernimmt, wenn das Modell aus einem Grund scheitert, den der Schritt nennt |
| Bedingung | Nimmt `then`, wenn ihre Regeln für die Anfrage gelten, sonst `else`. `all` verlangt jede Regel, `any` eine davon |
| Aufteilung | Schickt jede Anfrage in einen von 2 bis 8 Zweigen, nach Gewichten von 1 bis 99 Prozent, die zusammen 100 ergeben |
| Bestes | Schickt jede Anfrage in den besten von 2 bis 8 Zweigen nach `cost`, `latency`, `throughput` oder `least_busy`, dann in den nächstbesten, dann in seinen Fallback |
| Klassifizierung | Fragt ein Entscheidungsmodell, welches von 2 bis 8 Labels zur Anfrage passt, und nimmt den Zweig dieses Labels, sonst `else` |

Eine Route hat höchstens 32 Schritte und ist höchstens 12 Schritte tief. Jedes Modell, das sie nennt, muss beim Speichern im Katalog des Projekts sein.

## Bedingungen

Eine Bedingung hat 1 bis 10 Regeln. Jede Regel liest eine Angabe über die Anfrage:

| Feld | Gilt, wenn |
| --- | --- |
| `header` | Ein Anfrage-Header `equals`, `not_equals` oder `contains` einen Wert, oder `present` oder `absent` ist. Namen sind kleingeschrieben, Werte werden genau verglichen und haben bis zu 200 Zeichen. Ein zweimal gesendeter Header gilt für `equals` und `contains`, wenn einer der Werte passt |
| `format` | Das API-Format der App ist `in` oder `not_in` einer Liste: `openai_chat`, `openai_responses`, `anthropic_messages`, `openai_embeddings`, `gemini`, `gemini_embeddings`, `openai_decisions`, `system_one`, `gemini_decisions` |
| `feature` | Die Anfrage nutzt `images`, `pdfs`, `tools`, `reasoning`, `structured_output` (ein JSON-Schema) oder `streaming`, oder nicht |
| `input_tokens` | Die Eingabe hat `at_least` oder `below` eine Zahl von Tokens, geschätzt aus der Größe der Anfrage mit 4 Bytes je Token |
| `key`, `member`, `service_account` | Der API-Schlüssel, das Mitglied oder das Dienstkonto, das die Anfrage sendete, ist `in` oder `not_in` einer Liste von bis zu 100 |

Routen können `authorization`, `proxy-authorization`, `cookie`, `x-api-key`, `x-goog-api-key` und `api-key` nicht lesen, weil sie Zugangsdaten enthalten. Um nach Ihren eigenen Benutzern zu leiten, senden Sie aus Ihrer App einen Header wie `x-plan`. Eine Browser-App kann ihn erst senden, wenn die Installation ihn in `KAESO_CORS_ALLOWED_HEADERS` listet ([Browser-Apps](../self-hosting/configuration.md#browser-apps)).

## Aufteilungen

Eine Aufteilung zieht für jede Anfrage eine Zahl und nimmt den Zweig, dessen Gewicht sie abdeckt:

- `by: request` zieht für jede Anfrage neu, aus ihrer Anfrage-ID.
- `by: caller` hält jeden Aufrufer auf einem Zweig: den API-Schlüssel, sonst das Mitglied, sonst das Dienstkonto. Nutzen Sie das für A/B-Tests, damit eine App ein Modell sieht. Solange die Aufteilung ihren Platz in der Route behält, verschiebt eine Änderung der Gewichte nur die Aufrufer, deren Zahl eine neue Grenze überschreitet.
- `by: header` hält jeden Wert des in `header` genannten Headers auf einem Zweig, etwa `x-user-id` mit der ID Ihrer eigenen Nutzer, sodass jeder Ihrer Nutzer hinter einem API-Schlüssel ein Modell sieht. Anfragen ohne den Header werden jedes Mal neu gezogen.

## Bestes

Ein Bestes-Schritt vergleicht seine Zweige nach `by` und versucht den besten zuerst, dann den nächstbesten. Ein Zweig zählt mit dem Wert des ersten Modells, das die Anfrage in ihm erreicht.

| `by` | Bester Zweig | Wert |
| --- | --- | --- |
| `cost` | Der günstigste für diese Anfrage | Die Preise des Katalogs für die Eingabe-Token der Anfrage und für die Ausgabe, die die Modelle der Route zuletzt schrieben, höchstens für das Ausgabelimit der Anfrage |
| `latency` | Die schnellste Antwort | Bei einer gestreamten Anfrage die Zeit bis zu ihrem ersten Token, bei einer anderen die Zeit bis zu ihrer ganzen Antwort, in Millisekunden |
| `throughput` | Die meiste Ausgabe pro Sekunde | Ausgabe-Token pro Sekunde: bei einem Stream ab seinem ersten Token, bei einer anderen Anfrage über ihre ganze Antwort |
| `least_busy` | Die wenigsten laufenden Anfragen | Die Anfragen, die das Gateway, das die Anfrage annimmt, gerade an das Modell sendet |

`latency`, `throughput` und die Ausgabe, die `cost` zählt, sind Durchschnitte über etwa die letzten zehn Minuten, in denen ältere Anfragen weniger zählen. Kaeso führt sie je Organisation, Anbieter und Modell und teilt sie über Valkey zwischen allen Gateways einer Installation. Jedes Gateway schreibt zweimal pro Sekunde, was seine Anfragen gemessen haben, und seine Anfragen teilen sich eine halbe Sekunde lang die Zahlen, die es gelesen hat; eine Wahl hinkt den neuesten Anfragen eines anderen Gateways also höchstens eine Sekunde hinterher. Jede Anfrage an ein Modell, das eine Route seines Projekts vergleicht, trägt zu ihnen bei, auch Anfragen, die das Modell direkt nennen. Jede wird ab dem Senden des Versuchs gemessen, der antwortete, sodass ein zuvor gescheiterter Schritt nicht zählt. Gestreamte und andere Anfragen werden getrennt gemessen, da sie auf Verschiedenes warten.

Ein Zweig mit weniger als 5 neueren Anfragen wird nicht verglichen; etwa 5 Prozent der Anfragen versuchen ihn zuerst, damit ein neues Modell gemessen wird. Bei wenigen Anfragen pro Minute behält ein Schritt daher meist die Reihenfolge der Route. Bis eines der Modelle der Route geantwortet hat, zählt `cost` nur die Eingabe. Zweige mit gleichen oder ohne Werte behalten die Reihenfolge der Route.

`least_busy` zählt die Anfragen jedes Gateways für sich, aus jeder Route und aus Anfragen, die das Modell nennen. Bei mehreren Gateways hinter einem Load Balancer, der Anfragen gleichmäßig verteilt, folgt die Zahl jedes Gateways der der Installation.

Scheitert ein Zweig aus einem Grund, den `fall_back_on` des Schritts nennt, versucht die Anfrage den nächstbesten Zweig und nach dem letzten den `fallback` des Schritts. Ein Modell in einem Zweig versucht zuerst seinen eigenen Fallback, für die Gründe, die dieser nennt; ein Fehler, den er nicht übernimmt, geht trotzdem zum nächsten Zweig. Ein Zweig über einem [Limit oder Budget](../console/limits-and-budgets.md) seines Anbieters oder Modells scheitert als `limited`, bevor etwas gesendet wird. Ein Zweig, dessen Modell der Schlüssel nicht nutzen darf, kommt zuletzt und zeigt keinen Wert. Sind die Messwerte nicht lesbar, nimmt der Schritt seine Zweige in der Reihenfolge der Route; eine Anfrage scheitert nie ihretwegen.

Dieser Schritt sendet jede Anfrage an das Modell, das für sie am wenigsten kostet:

```json
{
  "type": "best",
  "by": "cost",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

Dieser sendet Anfragen an das Modell, das zuletzt am schnellsten antwortete, und an ein drittes Modell, wenn beide scheitern:

```json
{
  "type": "best",
  "by": "latency",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ],
  "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz3" }
}
```

Dieser bevorzugt das Modell, das schneller schreibt, etwa für lange Antworten:

```json
{
  "type": "best",
  "by": "throughput",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

Dieser verteilt Anfragen auf zwei Modelle danach, woran jedes gerade arbeitet:

```json
{
  "type": "best",
  "by": "least_busy",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

## Klassifizierung

Ein Klassifizierungsschritt stellt einem [Entscheidungsmodell](../api/decisions.md) eine Auswahlfrage zur Anfrage: Welches seiner Labels passt am besten? Die Anfrage nimmt den Zweig des Labels, das das Modell wählte. Sie nimmt `else`, wenn kein Label sicher genug passt, und immer dann, wenn das Modell nicht rechtzeitig antworten kann, sodass eine Route nie an einem Klassifizierungsschritt scheitert.

```mermaid
flowchart TD
  accTitle: Eine Route nach Schwierigkeit
  accDescr: Anfragen an den Alias smart gehen an einen Klassifizierungsschritt, der ein Entscheidungsmodell fragt, ob sie einfach oder komplex sind. Einfache Anfragen gehen an ein kleines Modell, komplexe an ein starkes, und Anfragen, die das Modell nicht sicher genug einordnen kann, nehmen else, zum starken Modell.
  start([smart]) --> classify{Klassifizierung: simple oder complex}
  classify -->|simple| small[openai/gpt-5-mini]
  classify -->|complex| strong[anthropic/claude-sonnet-5-5]
  classify -.->|Sonst| fallback[anthropic/claude-sonnet-5-5]
```

```json
{
  "type": "classify",
  "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz9",
  "branches": [
    {
      "label": "simple",
      "description": "Short questions, small edits and lookups that a small model answers well.",
      "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" }
    },
    {
      "label": "complex",
      "description": "Reasoning over several steps, code across files, analysis or long writing.",
      "min_probability": 60,
      "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    }
  ],
  "else": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" },
  "timeout_ms": 1500
}
```

| Feld | Was es enthält |
| --- | --- |
| `model` | Das Entscheidungsmodell: ein Modell aus dem Katalog des Projekts, das Auswahlfragen beantwortet. Die Konsole bietet nur solche an |
| `question` | Was das Modell gefragt wird, bis zu 500 Zeichen. Standard ist `Which of these describes the request best?` |
| `branches` | 2 bis 8 Labels. Ein `label` hat bis zu 32 Kleinbuchstaben, Ziffern, `-` und `_` und ist nicht `else`. Seine `description`, bis zu 300 Zeichen, sagt dem Modell, welche Anfragen dazu passen. `min_probability`, 1 bis 99 Prozent, macht es strenger: Eine Anfrage, bei der das Modell weniger sicher ist, nimmt `else` |
| `else` | Der Schritt für jede Anfrage, die kein Label nahm |
| `reads` | `last_message` (Standard), `first_message` oder `all_messages` des Nutzers |
| `system` | Ob das Modell auch den Systemprompt der Anfrage liest; standardmäßig `false` |
| `max_input_tokens` | Wie viel Text das Modell höchstens liest, 100 bis 32.000 Tokens zu 4 Bytes je Token; standardmäßig 2.000. Ein längerer Text behält sein erstes Viertel und sein Ende |
| `timeout_ms` | Wie lange die Anfrage auf das Label wartet, 100 bis 10.000 Millisekunden; standardmäßig 1.500. Ein kürzeres `kaeso-timeout` verkürzt es |

Das Modell liest nur, was der Nutzer schrieb: den Text der Nachrichten des Nutzers, ohne Werkzeugergebnisse und ohne Blöcke, die ein Client ganz in ein eigenes Tag hüllt, etwa `<system-reminder>…</system-reminder>`. Wählen Sie, was es liest, danach, wie Ihre App mit dem Alias spricht. Ein Agent sendet mit jeder Anfrage das ganze Gespräch, also ordnet `last_message` ein, was jetzt gefragt wird, und `first_message` behält ein Label für die ganze Aufgabe.

Ein Klassifizierungsschritt steht vor jedem Modell: In einem Fallback oder einem `best`-Schritt würde er Anfragen einordnen, nachdem schon ein Modell antwortete, daher wird die Route abgelehnt. Eine Route hat höchstens 4 Klassifizierungsschritte, und eine Anfrage passiert höchstens 2 davon, wartet also auf höchstens zwei Labels. Bedingungen und Aufteilungen entscheiden zuerst, sodass eine Anfrage nur die Klassifizierungsschritte auf ihrem eigenen Weg durch die Route fragt.

### Wann eine Anfrage else nimmt

| Grund | Wann |
| --- | --- |
| `unsure` | Das Label, das das Modell wählte, hat eine geringere Wahrscheinlichkeit als sein `min_probability` |
| `refused` | Das Modell verweigerte die Antwort |
| `timeout` | Kein Label innerhalb von `timeout_ms` |
| `failed` | Das Entscheidungsmodell scheiterte, etwa mit 5xx, oder seine Antwort ließ sich nicht lesen |
| `limited` | Ein [Limit oder Budget](../console/limits-and-budgets.md), das das Entscheidungsmodell zählt, oder das Ratenlimit des Anbieters |
| `held` | Das Entscheidungsmodell scheiterte gerade und wird eine Weile übersprungen, wie ein Modellschritt ([übersprungene Schritte](#übersprungene-schritte)) |
| `skipped` | Der Schlüssel darf das Entscheidungsmodell nicht nutzen |
| `no_text` | Die Anfrage hat keinen Text des Nutzers, etwa eine Embedding- oder Rerank-Anfrage; nichts wird gefragt |
| `token_count` | Eine Token-Zählung übernimmt ein Label, das eine frühere Anfrage erhielt, und fragt nie nach einem |
| `removed` | Das Entscheidungsmodell wurde aus dem Katalog entfernt |

Eine Realtime-Sitzung hat beim Öffnen keinen Text, nimmt also an jedem Klassifizierungsschritt `else`.

### Labels, Kosten und der Cache

- Jedes Label ist eine eigene Anfrage an das Entscheidungsmodell, gesendet als der Aufrufer: derselbe Schlüssel, dasselbe Mitglied oder dasselbe Dienstkonto. Sie zählt gegen jedes Limit und Budget, das ihr Modell zählt, Anfragelimits eingeschlossen, und kostet, was die Preise des Modells sagen. Das Anfrageprotokoll zeigt sie mit der Quelle `route`, verknüpft mit der Anfrage, die sie einordnete. Hat die App `kaeso-log-content: off` gesendet, behält auch die Anfrage für das Label keinen Inhalt.
- Eine Anfrage mit demselben Text, an einem Schritt mit demselben Modell, derselben Frage und denselben Labels, übernimmt das Label, das eine frühere erhielt, aus Valkey und auf jedem Gateway der Installation. Ein übernommenes Label kostet nichts und zählt gegen kein Limit. Es bleibt eine Stunde, oder so lange, wie `KAESO_ROUTES_CLASSIFY_CACHE_TTL` sagt; `0s` schaltet den Cache ab ([Konfiguration](../self-hosting/configuration.md)).
- Guardrails und der [Antwort-Cache](../console/response-cache.md) prüfen die Anfrage, nicht die Frage zu ihr.

## Fallbacks

Scheitert ein Modellschritt, wechselt Kaeso zu seinem Fallback, wenn `fall_back_on` des Schritts den Grund nennt. Jeder andere Fehler, und der Fehler des letzten Schritts, geht an die App zurück wie ohne Route.

- `unavailable`: Der Anbieter ist nicht erreichbar, antwortet nicht rechtzeitig, ist überlastet oder antwortet mit 5xx; er lehnt den Anbieter-Schlüssel des Projekts ab oder bedient das Modell nicht; das Projekt hat keinen Anbieter-Schlüssel dafür.
- `limited`: Das Ratenlimit oder Kontingent des Anbieters (429), oder ein Kaeso-[Limit oder -Budget](../console/limits-and-budgets.md), das das Modell oder den Anbieter des Schritts zählt: 429, oder 403 für ein Ausgabenbudget, das die Anfrage nicht bepreisen kann. Kann Kaeso die Limits gar nicht prüfen (503), weicht kein Schritt aus.
- `unsupported`: Das Modell kann etwas nicht annehmen, das die Anfrage nutzt, etwa Bilder, PDFs, Werkzeuge oder ein JSON-Schema. Kaeso weiß das aus dem Katalog, bevor es etwas sendet. Auch eine Aufwandsstufe zählt dazu, wenn ein Modell zwar Stufen nennt, aber über Converse von Amazon Bedrock antwortet, wohin Kaeso noch keine senden kann, solange ein späteres Modell sie annimmt, auf das die Anfrage ausweichen kann. Sonst antwortet der Schritt ohne die Stufe, wie es ein Modell ohne Aufwandsstufen immer tut. Lässt ein Schritt eine Einstellung weg, die nur sagt, wie eine Anfrage bedient wird, etwa `service_tier` von Codex, ist das kein Grund auszuweichen: Er antwortet zum Standardpreis seines Anbieters. [`kaeso-left-out`](../api/replies.md#kaeso-left-out) nennt, was ein Schritt weggelassen hat.
- `rejected`: Der Anbieter lehnt die Anfrage selbst ab: 400 oder 413, etwa ein zu langer Kontext oder Inhalt, den er filtert, oder 404 für etwas, das die Anfrage nennt, etwa eine Datei, während er das Modell anbietet.

Ein Schritt weicht bei `unavailable`, `limited` und `unsupported` aus, wenn er keine anderen nennt. Nehmen Sie `rejected` nur für einen Fallback auf, der annehmen kann, was das erste Modell ablehnte, etwa ein Modell mit längerem Kontext.

`timeout_seconds` eines Schritts, 1 bis 3600, ist die Zeit, die Kaeso auf das erste Byte des Modells wartet, und auf eine nicht gestreamte Antwort, bevor der Schritt als `unavailable` scheitert. Ohne den Wert gilt das Zeitlimit des Modells. Eine Anfrage kann es mit dem Header `kaeso-timeout` in Sekunden für jeden Schritt verkürzen, den sie erreicht, etwa eine interaktive App, die höchstens 20 Sekunden wartet; ein längerer Wert ändert nichts ([Zeitlimits](../api/model-api.md#zeitlimits)).

`retries` eines Schritts, 0 bis 3, gibt an, wie oft Kaeso sein Modell erneut versucht, bevor der Schritt fehlschlägt oder ausweicht, wenn der Anbieter nicht erreichbar war, die Verbindung abbrach, mit 5xx antwortete oder überlastet war. Vor jedem Versuch wartet Kaeso 0,25 bis 2 Sekunden oder das `Retry-After` des Anbieters, wenn es höchstens 5 Sekunden beträgt; ein längeres beendet die Versuche. Eine Zeitüberschreitung, ein Ratenlimit oder eine abgelehnte Anfrage wird nie erneut versucht: Der Anbieter arbeitet an einer abgelaufenen Anfrage vielleicht noch und berechnet sie. Die Versuche teilen sich das Timeout des Schritts, und keiner beginnt, sobald der Stream begonnen hat. Ohne `retries` gilt die Einstellung **Wiederholungen** des Projekts, 0, wenn nichts gesetzt ist, wie für eine Anfrage, die ein Modell nennt ([Projekteinstellungen](../console/organizations-and-projects.md#projekteinstellungen-ändern)).

Ein Stream gilt als beantwortet, sobald er Ausgabe trägt. Einer, der vorher scheitert, etwa bei einem Konto am Limit seines Plans, weicht aus wie ein Schritt, der mit diesem Fehler geantwortet hat. Nichts weicht mehr aus, sobald der Stream Ausgabe getragen hat: Ein Stream, der später abbricht, endet mit einem Fehlerereignis, wie ohne Route.

### Übersprungene Schritte

- **Ein Modell, das der Schlüssel nicht nutzen darf.** Kaeso überspringt den Schritt, ohne ihn zu nennen, damit ein eingeschränkter Schlüssel nichts über die Route erfährt. Eine Anfrage, die keinen erlaubten Schritt findet, erhält 404, wie für ein unbekanntes Modell.
- **Ein Modell, das gerade scheiterte.** Scheitert ein Schritt aus einem Grund, der anhält, überspringen spätere Anfragen ihn eine Weile und gehen direkt zum nächsten Schritt. Ein Anbieter, der den Schlüssel des Projekts ablehnte oder kein Guthaben mehr hat, wird 5 Minuten lang übersprungen, mit allen seinen Modellen. Ohne Guthaben bleiben seine kostenlosen Modelle, deren Preise alle `0` sind, in Gebrauch. Ein kostenloses Modell, dessen eigenes Kontingent verbraucht ist, wird allein übersprungen. Ein Konto, dessen Plan sein Nutzungslimit erreicht hat, etwa ein ChatGPT-Konto, wird mit allen seinen Modellen so lange übersprungen, wie der Anbieter sagt, mindestens 5 Minuten und höchstens eine Woche. Nennt der Anbieter keine Zeit, wie OpenAI bei einem ChatGPT-Plan, wird das Konto 5 Minuten lang übersprungen und nach jedem weiteren Limit in Folge dreimal so lange, höchstens 2 Stunden; eine Antwort des Kontos beginnt wieder bei 5 Minuten. Ein Modell, das der Anbieter dem Schlüssel nicht bereitstellt, wird 5 Minuten lang übersprungen. Ein Ratenlimit hält so lange, wie sein `Retry-After` sagt, höchstens 5 Minuten. Ein unerreichbares oder überlastetes Modell, eine Zeitüberschreitung oder eine 5xx-Antwort hält 30 Sekunden. Kaeso überspringt einen Schritt nur, wenn sein `fall_back_on` den Grund nennt und ein späterer Schritt antworten kann; sonst versucht es den Schritt erneut. Eine Antwort des Modells beendet das Warten. Alle Gateways einer Installation teilen dies über Valkey: einen Schritt, den ein Gateway scheitern sah, überspringen alle, und das erste, das ihn antworten sieht, gibt ihn für alle frei.
- **Ein aus dem Katalog entferntes Modell.** Kaeso überspringt den Schritt. Das Entfernen eines Modells löscht die Aliasse, die nur zu ihm führen; eine Route, die auch andere Modelle nutzt, behält es als Schritt, den die `models`-Liste des Alias ohne `target` zeigt. Bleibt kein anderer Schritt, erhält die Anfrage 404: ``The alias `fast` has no model left for this request; ask a project admin.`` Umbenennen lässt sich der Alias weiterhin; um seine Route zu ändern, ersetzen oder entfernen Sie zuerst diesen Schritt.

## Limits, Kosten und der Cache

- Jeder Schritt, den eine Anfrage versucht, zählt gegen die Limits seines Modells, Anfrageraten eingeschlossen. Ein Schritt, der scheitert, gibt zurück, was er von einem Budget hielt, bevor der nächste Schritt fragt. Die Wiederholungen eines Schritts zählen einmal.
- Nutzung und Kosten sind die des antwortenden Schritts, zu den Preisen seines Modells. Gescheiterte Schritte kosten in Kaeso nichts. Ein Anbieter kann eine Anfrage trotzdem abrechnen, an der er arbeitete, bevor ein Schritt sein Zeitlimit erreichte.
- Der [Antwort-Cache](../console/response-cache.md) wird für das Modell jedes Schritts befragt, also antwortet eine gecachte Antwort jedes Schritts.
- Das Label eines Klassifizierungsschritts ist eine eigene Anfrage an sein Entscheidungsmodell, mit eigener Nutzung und eigenen Kosten ([Labels, Kosten und der Cache](#labels-kosten-und-der-cache)).

## Was Apps und Protokolle sehen

- `kaeso-model` und `kaeso-provider` nennen den Schritt, der antwortete, oder den, der zuletzt scheiterte.
- `kaeso-route` nennt jeden Schritt, den die Anfrage erreichte, der Reihe nach mit seinem Pfad in der Route, wie ein Probelauf ihn nennt, mit Modell und Status und, wenn er scheiterte, seiner Dauer in Millisekunden: `"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`. Ein Schritt, den der Schlüssel nicht nutzen darf, trägt `skipped` und kein Modell; ein Schritt, der übersprungen wurde, weil er gerade scheiterte, trägt `skipped` und sein Modell ([Antwort-Header](../api/replies.md#antwort-header)). Ein Schritt, der die Anfrage mehrmals sendete, weil er sein Modell erneut versuchte oder mehr als einen der Schlüssel des Projekts für seinen Anbieter versuchte ([Schlüssel eines Projekts wählen](../console/provider-keys.md#schlüssel-eines-projekts-wählen)), trägt `tries` mit der Zahl seiner Sendungen, etwa `status=200;tries=2`.
- Ein Klassifizierungsschritt, den die Anfrage erreicht, fügt `kaeso-route` einen eigenen Eintrag hinzu, vor den Schritten, zu denen er führte: `"route";classify;model="openai/gpt-6-luna";label="complex";p=91;dur=212`. Er nennt das Entscheidungsmodell, das Label, die Wahrscheinlichkeit, die das Modell ihm gab, in Prozent, und die Millisekunden, die die Anfrage wartete. Ein übernommenes Label trägt `cached`. Eine Anfrage, die ohne Label `else` nahm, nennt den Grund, etwa `label="else";else="timeout"`.
- Ein Bestes-Schritt, den die Anfrage erreicht, fügt `kaeso-route` einen eigenen Eintrag hinzu, vor den Schritten, zu denen er führte, etwa `"route";by=latency;branch=1;b0=812;b1=304`. Er nennt, wonach der Schritt verglich, den Zweig, den er zuerst versuchte, ab 0 gezählt, und den Wert jedes Zweigs. Latenz steht in Millisekunden, Durchsatz in Token pro Sekunde, Kosten in milliardstel US-Dollar; `explored` kennzeichnet einen Zweig, der zum Messen versucht wurde. Ein Zweig, den der Schlüssel nicht nutzen darf, hat keinen Wert, und ebenso kein Zweig eines `cost`-Schritts für einen Schlüssel, dessen Inhaber die Kosten des Projekts nicht sehen darf.
- Das [Anfrageprotokoll](../console/request-logs.md) hält den Alias als angefragtes Modell fest, oder den Namen, den die App gesendet hat, wenn sie den Alias ausgeschrieben hat (`Opus 5.5` für `opus-5.5`), und listet die Schritte, die es zuerst versuchte oder übersprang, jeden mit Status, Fehler und Dauer. Es zeigt auch, was jeder Bestes-Schritt wählte, mit dem Wert jedes Zweigs, und das Label jedes Klassifizierungsschritts mit der Entscheidungsanfrage, die er sendete. Filtern Sie das Protokoll mit `route_label` nach einem Label. Ein Versuch, den ein Schritt wiederholte, steht ebenfalls dort, als erneut versucht markiert, und zählt in seinem Filter nicht als Ausweichen.
- `/v1/models` listet den Alias mit den Angaben seines Hauptmodells: die `then`-Seite von Bedingungen, der schwerste Zweig von Aufteilungen und der erste Zweig von Bestes-Schritten. Darf der Schlüssel dieses Modell nicht nutzen, zeigt der Alias das erste andere Modell, das er nutzen darf.
- `kaeso_alias_fallbacks_total{provider, reason}` zählt die Schritte, die auswichen oder übersprungen wurden ([Zustand und Metriken](../self-hosting/monitoring.md)).
- `kaeso_upstream_retries_total{provider, outcome}` zählt die Anfragen, die ein Schritt erneut sendete, danach, ob ein Versuch beantwortet wurde (`answered`) oder jeder fehlschlug (`gave_up`).
- `kaeso_route_classifications_total{outcome}` zählt die Labels, die Klassifizierungsschritte vergaben, nach `label`, `cached` oder dem Grund, aus dem eine Anfrage `else` nahm; `kaeso_route_classify_duration_seconds` ist, wie lange sie auf eines warteten.

## Eine Route testen

Ein Probelauf schickt eine Anfrage durch eine Route, ohne ein Modell aufzurufen oder etwas zu protokollieren: Er zeigt jede Bedingung mit den Regeln, die zutrafen, die Zahl, die jede Aufteilung zieht, und den Zweig, den sie nimmt, und jedes Modell, das die Anfrage der Reihe nach versuchen würde. Für jeden Bestes-Schritt zeigt er die Werte und die Reihenfolge, in der er seine Zweige versucht; seine `rankings` enthalten die Werte jedes Bestes-Schritts, auch derer, die die Anfrage nicht erreicht. Ein Probelauf fragt kein Entscheidungsmodell: Geben Sie jedem Klassifizierungsschritt in `labels` nach seinem Pfad das Label, dem er folgen soll, etwa `"labels": { "route": "complex" }`; ein ausgelassener Schritt nimmt `else`. Die Route muss nicht gespeichert sein. In der Konsole nutzen Sie den Tab **Testen** des Alias ([Modelle und Aliasse](../console/aliases.md#eine-route-testen)); per Skript senden Sie die Route und die Merkmale der Anfrage an die Plattform-API:

```bash
curl -X POST "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/aliases/trace" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "alias": "alias_01k7a3f8m2xq4v9c5r6t8w0yz3",
    "route": {
      "type": "model",
      "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1",
      "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    },
    "request": {
      "headers": [{ "name": "x-plan", "value": "enterprise" }],
      "format": "openai_chat",
      "input_tokens": 1200
    }
  }'
```

Mit `alias` ziehen Aufteilungen nach Aufrufer und nach Header so wie für die Anfragen dieses Alias. Aufteilungen, die je Anfrage ziehen, nehmen `seed` anstelle der ID der Anfrage, sodass derselbe `seed` dieselben Zweige zieht. Agenten bekommen denselben Probelauf als lesendes Tool ([MCP](../api/mcp.md)).

Um eine echte Anfrage durch eine Route zu senden, gespeichert oder nicht, geben Sie der Anfrage des [Playgrounds](../console/playground.md) die Route als `route`, den Alias, den sie bearbeitet, als `alias` und die Header als `headers` mit. Die Anfrage läuft als Sie, wird abgerechnet und mit der Quelle `playground` protokolliert, und ihr Header `kaeso-route` zeigt jeden Schritt, den sie versuchte, und das Label, das jeder Klassifizierungsschritt vergab.

## Eine Route setzen

In der Konsole bauen Sie die Route auf der Seite des Alias ([Modelle und Aliasse](../console/aliases.md#alias-erstellen)). Per Skript senden Sie sie als `route`, wenn Sie einen Alias über die [Plattform-API](../api/platform-api.md) erstellen oder ändern. Dieser Alias versucht Claude Sonnet, und GPT-5, wenn Sonnet nicht verfügbar oder durch ein Ratenlimit begrenzt ist:

```bash
curl -X PATCH "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/aliases/$ALIAS" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "route": {
      "type": "model",
      "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1",
      "fall_back_on": ["unavailable", "limited"],
      "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    }
  }'
```

Anfragen nehmen die neue Route sofort. Eine Route, die Kaeso ablehnt, nennt das Feld im `param` des Fehlers, etwa `route.fallback.model`; ein Probelauf lehnt dieselben Routen ab.

## Nächste Schritte

- [Modelle und Aliasse](../console/models-and-aliases.md): Nehmen Sie Modelle in den Katalog auf und geben Sie ihnen Aliasse.
- [Ablauf einer Anfrage](request-flow.md): Sehen Sie jede Prüfung, die eine Anfrage durchläuft, und welchen Fehler sie erhält.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie ein Modell, damit seine Anfragen zu einem Fallback wechseln.

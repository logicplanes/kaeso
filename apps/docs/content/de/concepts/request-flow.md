---
title: Ablauf einer Anfrage
description: Eine Modellanfrage durch das Gateway verfolgen und erfahren, welchen Fehler sie erhält und was sie kostet.
order: 2
---

Jede Modellanfrage durchläuft dieselben Prüfungen in derselben Reihenfolge. Wenn Sie sie kennen, wissen Sie, welchen Fehler eine Anfrage erhält und wann sie berechnet wird.

```mermaid
sequenceDiagram
  accTitle: Ablauf einer Anfrage
  accDescr: Die App sendet eine Anfrage an das Gateway. Das Gateway prüft den Schlüssel, liest die Anfrage, löst das Modell auf, fragt die Guardrails des Projekts, prüft die Limits und wählt den Anbieter-Schlüssel; jede Prüfung kann die Anfrage mit den gezeigten Status ablehnen. Es sendet die übersetzte Anfrage an den Anbieter, fragt die Guardrails, die Antworten prüfen, gibt die übersetzte Antwort an die App zurück und berechnet dann die Nutzung und protokolliert die Anfrage.
  participant App as Ihre App
  participant Gateway
  participant Provider as Anbieter
  App->>Gateway: Anfrage
  Note over Gateway: Schlüssel prüfen<br>401, 403 oder 429
  Note over Gateway: Anfrage lesen<br>400, 413, 415, 503 oder 529
  Note over Gateway: Modell auflösen<br>400, 404 oder 410
  Note over Gateway: Guardrails fragen<br>400, 429 oder 503
  Note over Gateway: Limits prüfen<br>403, 429, 503 oder 529
  Note over Gateway: Anbieter-Schlüssel wählen<br>502
  Gateway->>Provider: Übersetzte Anfrage
  Note over Gateway,Provider: Zeitüberschreitung 504<br>Nicht erreichbar 502
  Provider-->>Gateway: Antwort
  Note over Gateway: Guardrails für Antworten fragen<br>400 oder 503
  Gateway-->>App: Übersetzte Antwort
  Note over Gateway: Nutzung berechnen und protokollieren
```

Kaeso übersetzt jede Anfrage, statt sie durchzureichen, und sendet sie einmal, es sei denn, das Projekt oder ein Alias-Schritt lässt es das Modell nach einem kurzen Ausfall erneut versuchen ([Alias-Routen](alias-routes.md#fallbacks)). Lehnt ein Schritt eine Anfrage ab, erhält die App den Fehler in ihrem eigenen Format, mit einem Status, den das Diagramm unter diesem Schritt zeigt.

## Der Schlüssel

Das Gateway liest den API-Schlüssel aus `x-api-key`, `x-goog-api-key` oder `xi-api-key`, sonst aus `Authorization: Bearer`. Der Schlüssel bestimmt das Projekt und handelt dort mit den Rechten seines Mitglieds oder Dienstkontos.

Der Schlüssel muss Modelle aufrufen dürfen, und sein Inhaber braucht das Recht `api.request`. Plattform-Schlüssel einer Organisation rufen nie Modelle auf. Nach zu vielen Anfragen mit unbekannten Schlüsseln von einer Adresse erhält diese Adresse eine Zeit lang 429.

## Die Anfrage

Der Body einer Anfrage darf bis zu `KAESO_BODY_LIMITS_MODEL_API` groß sein, standardmäßig 32 MiB. Auf einen größeren antwortet Kaeso mit 413. Ein mit `gzip` oder `zstd` komprimierter Body zählt mit seiner entpackten Größe, und jedes andere `Content-Encoding` erhält 415 ([Anfragekörper](../api/model-api.md#anfragekörper)).

KPP zählt, was der Body enthält, bevor es etwas decodiert. Eine Anfrage erhält 400, wenn sie eines davon enthält:

- mehr als 100.000 Nachrichten oder Eingabeelemente;
- mehr als 10.000 Inhaltsblöcke in einer Nachricht;
- mehr als 10.000 Werkzeuge;
- mehr als 2.048 Embedding-Eingaben;
- Objekte und Arrays, die mehr als 127 Ebenen tief verschachtelt sind.

Danach schätzt Kaeso den Speicher, den die Anfrage beim Übersetzen braucht. Die Schätzung beruht auf ihrem Body, wie er ankommt, und auf ihren Nachrichten, Blöcken und Werkzeugen. Nach dem Decodieren zählt Kaeso nur noch, was das Decodieren behalten hat.

Solange die laufenden Übersetzungen `KAESO_BODY_LIMITS_IN_FLIGHT` schon ausschöpfen, standardmäßig 512 MiB, oder der Schlüssel schon ein Viertel davon hält, wartet die Anfrage. Nach 10 Sekunden erhält sie 503 mit `Retry-After: 10`, im Anthropic-Format 529. Einen mit `gzip` oder `zstd` gesendeten Body entpackt Kaeso nur, wenn seine Anfrage Speicher für das hält, was daraus werden kann, denn wenige Kilobyte können entpackt so groß werden wie das ganze Body-Limit. Solange seine Anfrage wartet, behält Kaeso ihn nicht entpackt; alle seine Wartezeiten zusammen dauern höchstens diese 10 Sekunden.

Dann decodiert KPP die Anfrage aus dem Format der App, etwa Chat Completions oder Messages, in sein kanonisches Format. Eine Anfrage, die sich nicht lesen lässt, lehnt Kaeso hier ab. Ebenso eine, die etwas verlangt, das Kaeso nie an einen Anbieter sendet, etwa mehr als eine Auswahl oder gespeicherten Responses-Zustand.

## Das Modell

Kaeso sucht den Modellnamen im Katalog des Projekts: zuerst als Alias, dann als `provider/model`, dann als eigene ID des Modells und zuletzt als ausgeschriebener Name eines Alias, etwa `Opus 5.5` für `opus-5.5` ([Namen, wie Apps sie zeigen](../console/aliases.md#namen-wie-apps-sie-zeigen)). Ein Name, der dort nicht steht, erhält 404. Eine ID, die mehrere Anbieter im Projekt bedienen, erhält 400; nennen Sie sie dann als `provider/model`. Die Route eines Alias wählt das Modell, und scheitert es, laufen die Prüfungen ab hier für seinen Fallback erneut ([Alias-Routen](alias-routes.md)).

Darf das Mitglied oder der Schlüssel das Modell nicht nutzen, erhält die Anfrage ebenfalls 404. Die Meldung ist dieselbe wie bei einem unbekannten Namen, damit ein Schlüssel nicht erfährt, welche anderen Modelle das Projekt hat. Ein Modell, das sein Anbieter abgeschaltet hat, erhält 410 mit dem Tag der Abschaltung und dem Nachfolger; in einem Alias weicht die Route auf ihren nächsten Schritt aus ([Modell-Lebenszyklus](model-lifecycle.md#nach-der-abschaltung)).

Dasselbe gilt für jedes weitere Modell, das die Anfrage ihrem Anbieter nennt: die Ausweichmodelle eines Gateways wie OpenRouters `models` oder Vercels `providerOptions.gateway.models`, Claudes `fallbacks` und das `model` eines Werkzeugs oder Plugins, das der Anbieter ausführt. Jedes muss im Katalog des Projekts stehen und dem Mitglied und dem Schlüssel offenstehen; der 404 nennt das Feld, und ein Admin kann das Modell hinzufügen. Ein Name, den weder das Projekt noch KPMR kennt, erhält 404, wenn das Mitglied oder der Schlüssel eine Modellliste hat, und 403 unter einem Ausgabenbudget, das keinen Preis dafür hat; sonst kommt er durch. Dasselbe gilt für eine Auswahl, die der Anbieter trifft, etwa Claudes `fallbacks: "default"` oder OpenRouters `preset`, nur mit 400 statt 404. Antwortet ein weiteres Modell, zählt und kostet die Anfrage als dieses Modell.

Der Katalogeintrag sagt, was das Modell kann. Kaeso antwortet mit 400, wenn eine Anfrage etwas braucht, das dem Modell fehlt:

- Bilder, PDFs, Tools, ein JSON-Schema, `enabled`-Denken oder ein Denk-Budget;
- eine Aufwandsstufe, die Kaeso nicht kennt;
- eine erzwungene Tool-Wahl (`required`, `any` oder ein benanntes Tool) für ein Modell, das keine annimmt, etwa Claude Fable 5.1, Opus 5.5 und Sonnet 5.5;
- Embeddings von einem Generierungsmodell oder Text von einem Embeddings-Modell;
- Entscheidungen von einem Generierungsmodell oder Text von einem reinen Entscheidungsmodell ([Decisions-API](../api/decisions.md#was-abgelehnt-wird)).

Ein Modell ohne Aufwandsstufen und eines auf Amazon Bedrock, das über Converse antwortet, erhält stattdessen keine Aufwandsstufe, ein Modell ohne Reasoning kein adaptives Denken, und ein Modell, das nur die Standardtemperatur annimmt, keine Temperatur. Claude Opus 4.7 und neuer erhalten außerdem weder `top_p` noch `top_k`. Der Header `kaeso-left-out` der Antwort nennt, was Kaeso weggelassen hat. In einer Alias-Route geht die Anfrage mit einer Aufwandsstufe, die Kaeso nicht über Converse senden kann, stattdessen weiter, solange ein späteres Modell sie annimmt ([Fallbacks](alias-routes.md#fallbacks)). Eine Aufwandsstufe, die das Modell nicht nennt, wird zur nächstgelegenen Stufe, die es nennt, und adaptives Denken für ein Claude-Modell ohne adaptives Denken zu `enabled`-Denken mit Budget. Ein Denkbudget für Claude Opus 4.7 und neuer wird dagegen zu adaptivem Denken. Das nennt der Header `kaeso-adapted` der Antwort ([Modelle ohne Aufwandsstufen](../development/kpp/reasoning.md#modelle-ohne-aufwandsstufen)).

Eine Anfrage in einem OpenAI-Format für ein Claude-Modell braucht kein Ausgabelimit: Kaeso sendet das Maximum des Modells. Eine Messages-Anfrage ohne `max_tokens` erhält 400, so wie bei Anthropic. Eine Anfrage aus einem anderen Format, die mehr Ausgabe verlangt, als das Modell schreiben kann, erhält stattdessen das Maximum des Modells, und der Header `kaeso-adapted` der Antwort nennt das Feld, etwa `max_tokens`. Claude Code etwa verlangt von jedem Modell, das es nicht kennt, 32.000 Token.

## Guardrails

Nutzt das Projekt [Guardrails](../console/guardrails.md), fragt Kaeso sie zu einer Anfrage mit Text einmal, in ihrer Reihenfolge, vor dem Antwort-Cache und dem ersten Schritt einer Alias-Route. Ein Aufrufer, der bereits über einer seiner Anfrageraten liegt, erhält zuerst 429, ohne dass die Guardrails gefragt werden. Blockiert eine Guardrail, erhält die App 400; scheitert eine, die bei Fehlern ablehnt, erhält sie 503. Keine der beiden Anfragen erreicht einen Anbieter, fällt auf einen anderen Schritt zurück oder kostet etwas. Eine Ersetzung geht an die nächste Guardrail und dann an den Anbieter. Guardrails, die Antworten prüfen, sehen die Antwort, bevor Kaeso sie für die App schreibt, und eine gestreamte nur, wenn sie Streams zurückhalten.

## Limits

Kaeso prüft jedes zutreffende Limit in einem Schritt: die Raten und Budgets des Schlüssels, seines Mitglieds und des Projekts, für alle Modelle oder für dieses.

| Lage | Ergebnis |
| --- | --- |
| Über einer Rate | 429 mit `Retry-After` |
| Über einem harten Budget | 429. Die Meldung sagt, wann das Budget zurückgesetzt wird |
| Unter einem Ausgabenbudget, mit einer Funktion, die es nicht bepreisen kann | 403, mit dem Namen der Funktion ([Funktionen, die ein Ausgabenbudget nicht bepreisen kann](limits.md#funktionen-die-ein-ausgabenbudget-nicht-bepreisen-kann)) |
| Über einem weichen Budget | Die Anfrage geht durch. Weiche Budgets warnen nur |
| Valkey nicht erreichbar | 503 mit `Retry-After: 5` (529 im Anthropic-Format) für eine Anfrage unter einem harten Budget, protokolliert als `overloaded`. Jede andere Anfrage geht ungeprüft durch |
| Die Limits des Projekts lassen sich nicht laden | 503 für jede Anfrage, weil Kaeso nicht erkennen kann, welche Limits gelten |

Apps in den OpenAI-Formaten erhalten diese 503-Antworten als 500, die ihre SDKs wiederholen. [Limits und Budgets](../console/limits-and-budgets.md) erklärt, wie Sie Limits setzen.

## Der Anbieter-Schlüssel

Kaeso nutzt die Anbieter-Schlüssel, die dem Projekt für den Anbieter des Modells zugewiesen sind, sonst den Standard der Organisation für diesen Anbieter. Fehlen beide, erhält die Anfrage 502 wie bei einem abgelehnten Anbieter-Schlüssel, und die Meldung bittet um einen Organisations-Admin. Sind mehrere Schlüssel zugewiesen, kommen die mit der kleinsten Prioritätszahl zuerst. Jeder Aufrufer behält einen von ihnen, gezogen nach den Gewichten der Schlüssel. Ein Schlüssel, der abgelehnt wird, kein Guthaben mehr hat oder sein Ratenlimit erreicht, überlässt die Anfrage dem nächsten ([Schlüssel eines Projekts wählen](../console/provider-keys.md#schlüssel-eines-projekts-wählen)). Kaeso entschlüsselt den Schlüssel mit dem Hauptschlüssel und hält ihn im Speicher, wobei es ihn mindestens alle 30 Sekunden neu liest. Bis 15 Minuten nach der letzten Anfrage des Projekts liest es ihn vor Ablauf der 30 Sekunden im Hintergrund neu, sodass Anfragen nicht darauf warten.

## Senden an den Anbieter

KPP prüft die Anfrage am Format des Anbieters und codiert sie. Was dieses Format nicht ausdrücken kann, lehnt Kaeso ab, bevor etwas den Anbieter erreicht ([Formatübersetzung](format-translation.md)). Für eine Chat-Completions- oder Gemini-App, die über ein anderes Format bedient wird, fügt Kaeso zuerst das Reasoning aus früheren Zügen wieder ein ([Reasoning zwischen Zügen](format-translation.md#reasoning-zwischen-zügen)).

In einem Projekt mit eingeschaltetem [Antwort-Cache](../console/response-cache.md) beantwortet Kaeso eine Anfrage, für die eine Antwort gespeichert ist, ohne den Anbieter. Eine Anfrage mit `Cache-Control: only-if-cached` ohne gespeicherte Antwort erhält 504 ([Einzelne Anfrage steuern](../console/response-cache.md#einzelne-anfrage-steuern)).

Kaeso ruft jeden Anbieter in seinem eigenen API-Format auf, etwa Anthropic mit Messages und Groq mit Chat Completions. [Unterstützte Anbieter](supported-providers.md) listet die Formate jedes Anbieters.

Vier Zeitlimits begrenzen den Aufruf: den Verbindungsaufbau, eine ganze Anfrage, das erste Byte eines Streams und die Stille zwischen zwei Chunks. Ein eigenes Zeitlimit des Modells im Katalog ersetzt die Zeitlimits für Anfrage und erstes Byte, und der Header `kaeso-timeout` der App kann sie verkürzen, nie verlängern ([Zeitlimits](../api/model-api.md#zeitlimits)). Eine Zeitüberschreitung erhält 504, ein nicht erreichbarer Anbieter 502. Die [Konfiguration](../self-hosting/configuration.md) listet die Einstellungen und ihre Standardwerte.

## Die Antwort

KPP decodiert die Antwort in das kanonische Format und codiert sie im Format der App, bei einem Stream Event für Event. Kaeso lehnt eine Antwort nie wegen ihres Inhalts ab. Was das Format der App nicht ausdrücken kann, erreicht die App nicht. Das Anfrageprotokoll behält es, wenn die Inhaltsprotokollierung eingeschaltet ist.

Ein Fehler des Anbieters erreicht eine App im selben Format genau so, wie der Anbieter ihn gesendet hat. Eine App in einem anderen Format erhält dieselbe Bedeutung in ihrem eigenen Format. Die Ausnahme ist ein Anbieter, der den Anbieter-Schlüssel des Projekts ablehnt: Jede App erhält dann einen Anbieterfehler, 502, der auf einen Organisations-Admin verweist. [Fehler](../api/errors.md) listet jeden Fehler.

Antworten tragen die Header `kaeso-model` und `kaeso-provider`. Die Header eines Streams gehen hinaus, sobald der Anbieter die erste Ausgabe sendet oder das erste Keepalive fällig ist. Ein Fehler des Anbieters davor erreicht die App mit seinem Status, wie ohne Stream, und eine Alias-Route weicht auf ihren Fallback aus ([Fallbacks](alias-routes.md#fallbacks)). Solange ein Stream offen und still ist, schreibt Kaeso Keepalives, die das SDK der App ignoriert.

## Fehlgeschlagene Streams

Sind die Header eines Streams gesendet, kann sich sein Status nicht mehr ändern. Ein Stream, der danach fehlschlägt, endet mit einem Fehler-Event im Format der App, und das Anfrageprotokoll verzeichnet den Fehler:

| Ursache | Protokollierter Status | Fehlerart |
| --- | --- | --- |
| Der Anbieter sendet ein Fehler-Event | Der Status des Fehlers, sonst 502 | Die Art des Fehlers |
| Die Verbindung zum Anbieter bricht ab, oder der Stream endet zu früh | 502 | `stream_interrupted` |
| Der Anbieter schweigt länger als das Leerlauf-Zeitlimit | 504 | `timeout` |
| Der Stream erreicht `KAESO_STREAMS_MAX_DURATION` oder `KAESO_STREAMS_MAX_BYTES` | 502 | `stream_limit` |
| KPP kann ein Event nicht für die App codieren | Der Status des Fehlers, sonst 500 | Die Art des Fehlers |

Nach einem Fehler-Event des Anbieters hört Kaeso auf zu lesen und schließt die Anfrage beim Anbieter, sodass der Anbieter aufhört zu generieren.

Ein Stream, dessen letztes Event, etwa `response.completed`, `message_stop` oder `data: [DONE]`, die App erreicht hat, ist abgeschlossen. Danach lässt ihn nichts mehr fehlschlagen: Eine abgebrochene Verbindung zum Anbieter, ein schweigender Anbieter, ein Stream-Limit oder ein Herunterfahren beendet den Stream nur, ohne Fehler-Event.

Die Nutzung zählt einen solchen Stream als Fehler. Das Anfrageprotokoll zeigt in `stream_progress`, wie weit er kam: die Events des Anbieters, die an die App geschriebenen Bytes und Keepalives, die Zeit bis zu den ersten Bytes und die Zeit, die Kaeso zum Übersetzen der Events brauchte. Die Metrik `kaeso_requests_total` zählt ihn trotzdem als 200, den gesendeten Status ([Zustand und Metriken](../self-hosting/monitoring.md)).

Eine App, die so lange wie `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` nichts von ihrem Stream liest, gilt als getrennt: Kaeso stoppt die Anfrage beim Anbieter und protokolliert sie als 499 mit der Fehlerart `client_stalled`. Die Metrik `kaeso_stream_failures_total` zählt sie unter dieser Art.

Kaeso liest einen Stream beim Anbieter nur etwa 64 KiB weiter, als die Verbindung zur App schon abgenommen hat, und unter Linux hält die Verbindung höchstens 128 KiB ungesendet. Ein Stream, dessen App langsam oder gar nicht mehr liest, belegt deshalb wenig Speicher, meist einige hundert KiB, und andere Anfragen behalten den Platz, den `KAESO_BODY_LIMITS_IN_FLIGHT` den Antworten der Anbieter gibt.

## Verbindungsabbrüche

Schließt eine App die Verbindung, bevor das letzte Event eines Streams sie erreicht hat, stoppt Kaeso die Anfrage beim Anbieter sofort, sodass der Anbieter aufhört zu generieren. Kaeso protokolliert die Anfrage als 499 mit der Fehlerart `client_disconnected`.

Viele Apps, etwa Codex, schließen die Verbindung, sobald sie das letzte Event haben. Kaeso protokolliert einen solchen Stream als abgeschlossen, mit dem Status 200 und der Nutzung, die der Anbieter gemeldet hat.

Eine solche Anfrage, und ebenso einen abgebrochenen Stream, berechnet Kaeso mit dem, was der Anbieter gemeldet hat, plus einer Schätzung des Rests:

- die Eingabe aus der Nutzung, die der Anbieter zu Beginn des Streams meldet, sonst aus seinem Endpunkt zum Zählen von Token, sonst aus der Größe der Anfrage;
- die Ausgabe aus dem empfangenen Inhalt.

Eine nicht gestreamte Anfrage berechnet Kaeso mit ihrer Eingabe, sobald Kaeso sie an den Anbieter gesendet hat und keine Antwort kommt: Die App geht, ein Timeout läuft ab, oder jemand stoppt ihre Sitzung. Die Eingabe schätzt Kaeso aus dem Text der Anfrage, mit etwa 1.600 Tokens für ein Bild oder eine PDF-Seite. Eine Antwort, die eine Guardrail blockiert, kostet, was der Anbieter gemeldet hat.

Ein Anbieter, der mit einem Fehler antwortet, kostet nichts. Geht eine Route nach einem Schritt weiter, dessen Timeout abgelaufen ist, zeigen der Protokolleintrag und seine Kosten den Schritt, der geantwortet hat; der Anbieter des ersten Schritts kann berechnen, was er schon begonnen hatte.

Manche OpenAI-kompatiblen Anbieter lassen die Nutzung weg. Endet eine Antwort oder ein Stream ohne jede Nutzungsangabe des Anbieters, schätzt Kaeso sie genauso, die Ausgabe aus der ganzen Antwort.

Diese Protokolleinträge enthalten `usage.estimated: true`, und Kosten und Limits verwenden dieselben Zahlen. Schätzungen der Ausgabe fallen bei Reasoning, das der Anbieter nicht streamt, zu niedrig aus. Die Metrik `kaeso_usage_estimates_total` zählt sie nach Anbieter und Grund ([Zustand und Metriken](../self-hosting/monitoring.md)).

## Herunterfahren

Bei einem Shutdown-Signal nimmt das Gateway keine neuen Verbindungen mehr an. Offene Anfragen und Streams erhalten `KAESO_SHUTDOWN_GRACE` zum Abschluss, standardmäßig 30 Sekunden.

Eine danach noch offene Anfrage erhält den Fehler „Kaeso is restarting and ended this request. Send it again.“ im Format der App: 503, in den OpenAI-Formaten 500. Ein gestarteter, noch nicht abgeschlossener Stream endet stattdessen mit einem Fehler-Event.

Kaeso berechnet und protokolliert beide mit der Fehlerart `shutdown`, einen Stream mit geschätzter Nutzung. Eine Sekunde später schließt Kaeso die Verbindungen, die noch offen sind.

## Nutzung und Protokolle

Kaeso berechnet die Token zu den Preisen des Modells zum Zeitpunkt der Anfrage, dem Schlüssel, dem Mitglied und dem Projekt, und rechnet sie auf ihre Budgets an. Das Anfrageprotokoll hält die Metadaten fest. Anfrage und Antwort hält es fest, wenn die Inhaltsprotokollierung für Organisation und Projekt eingeschaltet ist.

Die Protokollierung hält nie eine Anfrage auf: Die Antwort geht zuerst hinaus. Unter einem harten Budget oder einer Token-Rate berechnet Kaeso die Anfrage, bevor ihre Antwort endet, sodass die nächste Anfrage der App sie bereits mitzählt. Einträge warten im Speicher und gehen stapelweise an ClickHouse. Ist der Puffer voll, verwirft Kaeso die ältesten Einträge ([Anfrageprotokolle](../console/request-logs.md)). Die Nutzung geht an PostgreSQL, sodass eine Installation mit [ausgeschalteten Anfrageprotokollen](../self-hosting/installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden) trotzdem jede Anfrage berechnet und zählt.

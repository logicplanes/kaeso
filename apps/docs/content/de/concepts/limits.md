---
title: Wie Limits arbeiten
description: Was eine laufende Anfrage von Ihren Budgets und Raten belegt, welche Funktionen ein Ausgabenbudget ablehnt, und warum.
order: 4
---

Ein hartes Budget oder eine Token-Rate funktioniert nur, wenn Kaeso weiß, was eine Anfrage kosten kann, bevor es sie sendet. Diese Seite erklärt, was eine laufende Anfrage von Ihren Limits belegt und welche Funktionen Kaeso unter einem Ausgabenbudget ablehnt, weil es sie nicht bepreisen kann. [Limits und Budgets](../console/limits-and-budgets.md) zeigt, wie Sie Limits festlegen.

## Was eine laufende Anfrage belegt

Solange noch laufende Anfragen ein hartes Budget oder eine Token-Rate aufbrauchen könnten, lehnt Kaeso die nächste Anfrage mit `Retry-After: 1` ab, bis sie fertig sind. Jede laufende Anfrage hält, was sie höchstens kosten kann, zu den Preisen, die das Projekt für das Modell zahlt, seinen [eigenen](currencies.md#projektpreise), wo es sie gesetzt hat. Das sind ihre Eingabe, aus ihrer Größe geschätzt, und ihr Ausgabelimit (`max_tokens` oder `max_output_tokens`, sonst das des Modells). Die Eingabe ist höchstens das Kontextfenster des Modells oder sein Eingabelimit, wo der Anbieter ein kleineres setzt, etwa 272.000 Token bei GPT-5. Ein Stream hält es, solange er läuft.

Eine Anfrage, die weitere Modelle nennt, etwa die Ausweichmodelle eines Gateways, hält, was das teuerste davon kosten kann, bei Claudes `fallbacks` alle zusammen, da Anthropic jeden Versuch berechnet. Die Limits jedes dieser Modelle zählen sie, solange sie läuft. Danach zählen ihre Token und Kosten nur als die des Modells, das geantwortet hat.

Ein Video oder eine Bilderzeugung hält es von ihrem Start, bis sie abgerechnet oder fehlgeschlagen ist, im Budgetzeitraum ihres Starts. Auch ihre Kosten zählen in diesem Zeitraum. Halten noch entstehende Videos, was eine Anfrage braucht, lehnt Kaeso sie mit `Retry-After: 60` ab und sagt das.

Eine [Echtzeit-Sitzung](../api/realtime.md) hält, solange sie läuft, eine Antwort im ungünstigsten Fall: das Ausgabelimit ihres Modells und den Rest seines Kontextfensters. Nach jeder Antwort und alle 30 Sekunden zählt ihr Verbrauch in ihren Budgets, im Zeitraum, in dem er anfiel, und ein aufgebrauchtes hartes Budget beendet sie. So kann eine Sitzung ein hartes Budget um ihre letzte Antwort überschreiten, eine [ElevenLabs-Sitzung](../api/elevenlabs.md#echtzeit-sitzungen) um das, was sie in den letzten 30 Sekunden gesendet hat.

Eine Transkription, eine Übersetzung oder ein Voice Changer hält, wie lange das hochgeladene Audio höchstens dauern kann, zum höchsten Preis des Modells pro Sekunde, Minute oder Stunde Audio; ein Modell mit Preisen pro Token hält die Größe des Uploads als Eingabe und das Ausgabelimit des Modells. Eine unkomprimierte WAV-Datei dauert genau so lange wie ihre Samples; jede andere Datei höchstens so lange, wie ihre Header angeben oder ihre Größe bei 4 kbit/s erlaubt, je nachdem, was länger ist, sodass ein großer Upload mehr hält, als sein Header behaupten mag ([Audio](../api/audio.md#kosten-und-logs)).

Die Eingabe zählt zum höchsten der Eingabe- und Cache-Preise des Modells, zu seinen Preisen für lange Prompts, wenn die geschätzte Eingabe die Schwelle einer Stufe überschreitet. Eine Websuche und die Beta `context-1m-…` bei einem kürzeren Fenster halten den höchsten all dieser Preise ([Websuchen und langer Kontext](#websuchen-und-langer-kontext)). Verlangt eine Anfrage Anthropics Ein-Stunden-Cache, gehört dazu der Schreibpreis dieses Caches ([Modelle und Aliasse](../console/models-and-aliases.md#werte-eines-modells-ändern)).

Das Limit der Reasoning-Modelle von SpaceX vor Grok 5 lässt das Reasoning aus, daher hält eine Anfrage an eines von ihnen das Ausgabelimit des Modells. Ein ChatGPT-Konto kann kein Ausgabelimit senden, daher hält auch eine Anfrage darüber das Ausgabelimit des Modells. Unter einem Budget hält eine Anfrage mindestens, was eine durchschnittliche Anfrage im Zeitraum oder in den 30 Tagen davor gekostet hat.

Eine Anfrage, die mehr kosten könnte, als von einem harten Budget oder einer Token-Rate übrig ist, lehnt Kaeso ab, auch wenn nichts anderes läuft. Die Meldung bittet um weniger Ausgabe-Token oder, wenn das Audio die Kosten bestimmt, um kürzeres Audio: bei einer Transkription, einer Übersetzung, einem Voice Changer oder einer nach Länge abgerechneten Chat-Anfrage. Hat eine Token-Rate Platz für die Anfrage, sobald ältere Anfragen aus ihrer Minute fallen, nennt die Meldung stattdessen, wann ein neuer Versuch möglich ist. Um unter einem kleinen Budget mehr Anfragen gleichzeitig auszuführen, senden Sie ein niedrigeres Ausgabelimit.

Eine Anfrage ohne Ausgabelimit an ein Modell ohne Ausgabelimit und ohne Kontextfenster kann Kaeso nicht begrenzen. Ebenso wenig begrenzt es Audio, das es nie liest: einen Link oder eine Datei-ID an ein Modell, das nach Länge abrechnet, oder einen Teil einer Chat-Anfrage, den es nicht lesen kann; ebenso wenig ein als Link gesendetes Bild an ein Modell, das je Megapixel der Eingabe abrechnet. Eine solche Anfrage kommt durch, wenn nichts anderes läuft, und kann ein Limit daher allein überschreiten. Unter einem harten Budget ohne abgeschlossene Anfrage in seinem Zeitraum oder den 30 Tagen davor läuft sie allein; noch entstehende Videos und Bilderzeugungen halten sie aber nicht auf.

Ein hartes Budget kann etwas über seinem Betrag enden, denn die Eingabe, die eine Anfrage hält, ist mit 4 Bytes pro Token geschätzt. Code und Sprachen wie Chinesisch brauchen mehr Tokens, ebenso das, was der Anbieter selbst hinzufügt, etwa die Seiten, die er für eine Suche liest. Jede Anfrage, die noch läuft, wenn das Budget ausgeht, kann diese Differenz einmal hinzufügen; danach lehnt das Budget die nächsten ab. Auch der Durchlauf, den Claude für eine Komprimierung an einer Token-Schwelle macht, wird nicht gehalten.

Unter einem Ausgabenbudget hält eine Anfrage, die Claudes Fast Mode oder Inferenz nur in den USA oder bei Google AI Studio Geminis Stufe `priority` verlangt, den [höheren Satz](currencies.md#projektpreise). Bedient die eigene Einstellung eines OpenAI-Projekts Anfragen in einer teureren Stufe, erfährt Kaeso das erst aus der Antwort und zählt den Listenpreis.

## Funktionen, die ein Ausgabenbudget nicht bepreisen kann

Kaeso bepreist eine Anfrage nach ihren Tokens und nach den Websuchen, die ihr Anbieter meldet, wenn das Modell einen Preis pro Suche hat. Manche Funktionen rechnen pro Aufruf oder zu einem höheren Satz ab, für den Kaeso keinen Preis oder keine Zählung hat. Solange ein Ausgabenbudget für eine Anfrage gilt, hart oder weich, lehnt Kaeso sie deshalb mit Status 403 ab, bevor sie den Anbieter erreicht, wenn sie Folgendes verwendet:

- ein Werkzeug, das der Anbieter ausführt, außer einer [Websuche, die Kaeso bepreisen kann](#websuchen-und-langer-kontext): `code_execution` oder `web_fetch` von Anthropic oder `file_search`, `image_generation`, `code_interpreter` oder `mcp` von OpenAI;
- eine Websuche an ein Modell ohne Preis pro Suche oder ohne Kontextfenster, und eine ohne Obergrenze für ihre Suchen, wenn das Projekt [keine Obergrenze setzt](#eine-websuche-ohne-obergrenze);
- `web_search` von OpenAI, wenn Kaeso es an Claude sendet, `web_search_preview` von OpenAI bei einem Modell ohne Reasoning, das OpenAI zu einem anderen Preis pro Suche abrechnet, eine Websuche, die xAI ausführt, und jede Websuche in einem Batch;
- `mcp_servers`, `web_search_options`, `plugins` von OpenRouter oder `search_parameters` von xAI;
- einen `service_tier` außer `auto`, `default`, `flex`, `on_demand` oder `standard_only`, etwa `priority`;
- die `anthropic-beta` `context-1m-…`, die lange Prompts zu einem höheren Satz abrechnet, bei einem Modell mit einem Kontextfenster unter 1.000.000 Tokens und ohne Preise für lange Prompts;
- ein Modell ohne Eingabe- oder Ausgabepreis, außer das Projekt hat seinen [eigenen Preis](currencies.md#projektpreise) dafür gesetzt. Ein Preis von null ist ein Preis: Ein kostenloses Modell kommt durch. Embeddings und Entscheidungen brauchen nur einen Eingabepreis, und die Ausgabe einer Entscheidung wird nie berechnet.

Werkzeuge, die die App selbst ausführt, sind erlaubt: Funktionen und eigene Werkzeuge, `bash`, `text_editor`, `computer`, `memory` und `wait` von Anthropic sowie `local_shell`, `apply_patch`, `computer_use_preview` und die `namespace`-Tools von OpenAI, die Funktionen gruppieren. Token-Budgets und Raten lehnen diese Funktionen nicht ab, und ohne Ausgabenbudget sind alle Funktionen erlaubt.

Um eine solche Funktion zu nutzen, rufen Sie sie mit einem Schlüssel auf, für den kein Ausgabenbudget gilt: weder das des Schlüssels noch das seines Inhabers noch das des Projekts. Die Fehlermeldung nennt die Funktion und die Ebene des Budgets, etwa „This key has a spend budget that can't price `code_execution_20250825`; ask an admin.“ Fehlt einer Websuche nur ihre Obergrenze, in einem Projekt, das keine setzt, nennt die Meldung stattdessen das Feld, das die App senden muss, etwa „This key has a spend budget, so a web search needs `max_uses`.“ Fehlt ihr der Preis, nennt die Meldung, wo er festgelegt wird: „This key has a spend budget, so a web search needs a price in Models › Prices.“

### Websuchen und langer Kontext

Eine Websuche ist unter einem Ausgabenbudget erlaubt, wenn das Modell einen Preis pro Suche hat und die Anfrage ihre Suchen begrenzt. Der Preis ist der von KPMR oder der, den Sie als **Preis pro Websuche** festlegen, im Formular eines eigenen Modells oder unter **Modelle** › **Preise** ([Preise](../console/models-and-aliases.md#preise)).

| Anfrage | Obergrenze |
| --- | --- |
| Das Werkzeug `web_search` von Anthropic | `max_uses` am Werkzeug |
| Das Werkzeug `web_search` von OpenAI Responses | `max_tool_calls` an der Anfrage |
| Das Werkzeug `web_search` von Anthropic, an OpenAI Responses gesendet | `max_uses`, gesendet als `max_tool_calls` |

Ein ChatGPT-Konto kann keine Obergrenze senden, also bleibt eine Websuche darüber abgelehnt. Eine Antwort, die endet, bevor der Anbieter seine Nutzung meldet, etwa ein Stream, den die App abbricht, zählt jede Suche, die die Obergrenze erlaubt hat.

Solange die Anfrage läuft, hält sie den Preis pro Suche für jede Suche, die die Obergrenze erlaubt. Nach einer Suche ruft der Anbieter das Modell erneut auf, und jeder Aufruf kann das ganze Kontextfenster lesen und berechnen, auch der erste, wenn die Anfrage auf ein Dokument verlinkt. Die serverseitige Schleife von Claude ruft das Modell bis zu 10-mal pro Anfrage auf, auch nachdem eine Suche über `max_uses` hinaus fehlschlägt; eine Anfrage an Claude hält deshalb zehn Kontextfenster. OpenAI Responses ignoriert Werkzeugaufrufe über `max_tool_calls` hinaus und ruft das Modell nach jeder Suche einmal mehr auf; eine Anfrage an OpenAI hält deshalb ein Fenster pro Suche und ein weiteres. Jedes Fenster zählt zum höchsten Eingabepreis des Modells, aus seinen eigenen Preisen und seinen Preisen für lange Prompts. Mit `max_uses: 5` hält eine Anfrage an Claude Haiku 4.5, mit einem Fenster von 200.000 Tokens und 1,25 $ pro Million für das Schreiben in den Cache, 2,50 $ für zehn Fenster und 0,05 $ für fünf Suchen, zusätzlich zu ihrer Ausgabe. Bei einem Modell mit einem Fenster von 1.000.000 Tokens, etwa Claude Opus 5.5, halten allein die zehn Fenster 50 $.

Danach zählt das Budget die Suchen, die der Anbieter gemeldet hat, und die Tokens, die er berechnet hat. Ein hartes Budget, dessen ganzer Betrag kleiner ist als das, was die Anfrage hält, lehnt sie mit Status 429 ab, und die Meldung bittet, sie ohne Websuche zu senden. Token-Budgets und Raten halten nur die geschätzte Eingabe und die Ausgabe der Anfrage, sodass die Tokens, die eine Websuche hinzufügt, ein hartes Token-Budget überschreiten können.

Die `anthropic-beta` `context-1m-…` ist bei einem Modell erlaubt, dessen Kontextfenster bereits 1.000.000 Tokens hat, etwa Claude Opus 4.6, Claude Sonnet 4.6 und spätere Modelle, weil Anthropic sie dort ignoriert. Bei einem Modell mit kürzerem Fenster ist sie erlaubt, wenn das Modell Preise für lange Prompts hat, aus dem Katalog oder von Hand gesetzt. Die Anfrage hält dann ihre geschätzte Eingabe bis zu 1.000.000 Tokens, zum höchsten der Preise des Modells und seiner Preise für lange Prompts.

#### Eine Websuche ohne Obergrenze

Manche Apps senden eine Websuche ohne Obergrenze, etwa Codex mit `web_search` von OpenAI Responses. Solange ein Ausgabenbudget gilt, setzt Kaeso die Obergrenze dann selbst, an der Anfrage, die es an den Anbieter sendet, und hält, was so viele Suchen kosten können, statt die Anfrage abzulehnen. Eine eigene Obergrenze der App bleibt immer so, wie die App sie gesendet hat.

- **Wie viele.** Standardmäßig 5 Suchen pro Anfrage, wie in den Beispielen von Anthropic: genug, damit ein Agent etwas nachschlagen und prüfen kann, während eine Anfrage an OpenAI nicht mehr als sechs Kontextfenster hält. Ändern Sie das im Projekt unter **Einstellungen** › **Websuchen unter einem Ausgabenbudget**, von 1 bis 50, in der Platform API unter `…/projects/{project}/search-cap`, oder wählen Sie **Anfrage ablehnen** (0), um solche Anfragen wie bisher abzulehnen. Das Ändern braucht **Limits verwalten** (`limits.manage`).
- **Wo.** `max_uses` am Werkzeug `web_search` von Anthropic, auch wenn Kaeso es an OpenAI Responses sendet, und `max_tool_calls` an einer Anfrage an OpenAI Responses. Ein als `null` gesendetes Feld gilt als weggelassen. OpenAI zählt jedes eingebaute Werkzeug gegen `max_tool_calls`, deshalb bleibt eine Anfrage abgelehnt, die auch eines hat, das die App ausführt, etwa `local_shell` oder `apply_patch`, ebenso Formate ohne ein solches Feld: `web_search_options` von Chat Completions, ein ChatGPT-Konto und Batches.
- **Was es meldet.** Der Header [`kaeso-adapted`](../api/replies.md#kaeso-adapted) der Antwort nennt das Feld, das Kaeso gesetzt hat, und der Protokolleintrag der Anfrage zeigt **Websuchen: Von Kaeso wegen des Ausgabenbudgets auf 5 Suchen begrenzt** (`search_cap` in der Platform API).

Ohne Ausgabenbudget sendet Kaeso die Anfrage so, wie die App sie gesendet hat.

## Nächste Schritte

- [Limits und Budgets](../console/limits-and-budgets.md): Fügen Sie Limits hinzu, ändern und kopieren Sie sie, und sehen Sie, was eine App erhält, wenn eines eine Anfrage ablehnt.
- [Fehler](../api/errors.md): Sehen Sie, wie eine abgelehnte Anfrage in jedem API-Format aussieht.
- [Ablauf einer Anfrage](request-flow.md): Sehen Sie, wo die Prüfung der Limits unter den anderen Prüfungen einer Anfrage steht.

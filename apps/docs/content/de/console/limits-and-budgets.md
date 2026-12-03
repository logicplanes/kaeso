---
title: Limits und Budgets
description: Begrenzen Sie Anfragen, Token und Ausgaben der Organisation, eines Projekts, eines Mitglieds oder eines Schlüssels.
order: 7
---

Limits begrenzen die Anfragen, Token und Ausgaben der Organisation, eines Projekts, eines Mitglieds oder Dienstkontos oder eines Schlüssels. Eine Anfrage muss jedes Limit bestehen, das für sie gilt: das ihres Schlüssels, ihres Inhabers, ihres Projekts und ihrer Organisation.

## Limit hinzufügen

1. Wählen Sie auf der Seite **Limits** eines Projekts **Limit hinzufügen**.
2. **Für wen gilt es?** Wählen Sie das Projekt, ein Mitglied oder Dienstkonto, oder einen Schlüssel.
3. **Welches Limit?** Wählen Sie Art, was es zählt, Betrag und Zeitraum. Wählen Sie bei einem Budget außerdem, ob es hart ist und wann es warnt. **Weitere Optionen** legt sein Fenster fest und bei Token, welche Token es zählt. Der Satz unter **Zählt Anfragen an** liest das ganze Limit vor, etwa „Bis zu 200,00 $ pro Monat für Anfragen an Anthropic.“, und sobald es gespeichert werden kann, zeigt der Dialog, was es in seinem Fenster bisher verbraucht hätte.
4. Um anderen Anbietern dasselbe Limit mit eigenen Beträgen zu geben, wählen Sie für jeden **Weiteren Anbieter hinzufügen**. Beim Speichern entsteht ein Limit pro Anbieter.

Die Seite listet jedes Limit mit seinem Verbrauch. **Alle**, **Projekt**, **Mitglieder** und **Schlüssel** zeigen je eine Ebene, und **Alle Anbieter** beschränkt die Liste auf die Limits, die einen Anbieter zählen. Die Limits eines Mitglieds, Dienstkontos oder Schlüssels stehen auch in dessen Sheet.

Limits zu sehen erfordert das Recht **Limits ansehen**, sie zu ändern **Limits verwalten**.

## Limits der Organisation

Ein Limit der Organisation zählt die Anfragen aller Projekte zusammen oder die der gewählten Projekte, etwa 200 $ im Monat für Anthropic über alle Teams.

1. Öffnen Sie in den Einstellungen der Organisation **Limits** und wählen Sie **Limit hinzufügen**.
2. Wählen Sie wie bei einem Limit des Projekts, was es begrenzt, was es zählt und den Betrag. Seine Modelle sind Modelle eines Anbieters, etwa Claude Opus bei Anthropic, wie auch immer jedes Projekt sie nennt.
3. Lassen Sie unter **Zählt Anfragen in** die Auswahl **Alle Projekte**, um jedes Projekt zu zählen, auch später hinzugefügte, oder wählen Sie einige.

Jedes Limit in einem Projekt, das es zählt, bleibt darunter: das des Projekts, seiner Mitglieder und seiner Schlüssel. Ein höheres wird abgelehnt, und wer das Limit der Organisation unter eines senkt, wird gebeten, jenes zuerst zu senken. Die Seite **Limits** eines Projekts listet die Limits der Organisation, die es zählen, unter **Organisation**.

Die Limits der Organisation zu sehen erfordert **Organisationslimits ansehen**, sie zu ändern **Organisationslimits verwalten**. Ihre Warnungen gehen an die Inhaber und Admins der Organisation.

## Arten von Limits

| Art | Zählt | Zeitraum |
| --- | --- | --- |
| Ausgabenbudget | Die Währung der Organisation, zu den Preisen des Modells; geprüft in US-Dollar zum neuesten Kurs ([Währungen](../concepts/currencies.md#ausgabenbudgets)) | Eine Stunde, ein Tag, eine Woche, ein Monat, insgesamt oder die letzten Stunden oder Tage |
| Token-Budget | Token: alle oder nur Input-, Output- oder Cache-Token | Ebenso |
| Anfragebudget | Erfolgreiche Anfragen | Ebenso |
| Anfragerate | Anfragen | Eine gleitende Minute |
| Token-Rate | Token: alle oder nur Input-, Output- oder Cache-Token | Eine gleitende Minute |
| Tool-Aufrufrate | Aufrufe der Tools des Projekts über sein MCP-Portal | Eine gleitende Minute |

„Insgesamt“ beginnt nie neu. Eine Anfrage, die der [Antwort-Cache](response-cache.md) beantwortet, kostet nichts, zählt aber ihre Anfrage und ihre Token.

Ein Limit kann nicht höher sein als dasselbe Limit eine Ebene darüber, das alle seine Anfragen zählt. Das Ausgabenbudget eines Schlüssels bleibt in dem seines Inhabers, das eines Mitglieds in dem des Projekts und das eines Projekts in dem der Organisation. Das Budget eines Schlüssels für Claude Opus bleibt im Budget des Projekts für Anthropic, aber nicht in einem für OpenAI.

## Fenster

Stunden, Tage, Wochen und Monate eines Budgets sind Kalenderzeiträume in der Zeitzone der Organisation. Das ist die der Instanz, bis ein Admin in den Einstellungen **Allgemein** der Organisation unter **Zeitzone für Limits** eine andere wählt; eine neue verschiebt das Fenster jedes Limits. Unter **Weitere Optionen** kann ein Tages-, Wochen- oder Monatsbudget zu einer anderen Stunde beginnen, ein Wochenbudget an einem anderen Wochentag und ein Monatsbudget an einem anderen Tag von 1 bis 28, etwa freitags um 09:00 oder am 15. jedes Monats.

Ein Stunden- oder Tagesbudget kann auch rollieren: Wählen Sie unter **Weitere Optionen** **Rollierend** und wie viele der letzten Stunden (bis 720) oder Tage (bis 90) es zählt. Es zählt in ganzen UTC-Stunden, die aktuelle eingeschlossen, sodass der Verbrauch einer Stunde das Fenster verlässt, sobald das Fenster über sie hinausgerückt ist. Ein aufgebrauchtes rollierendes Budget sagt, wann sein ältester Verbrauch es verlässt, und sein `Retry-After` nennt die Sekunden bis dahin.

Ein neues Limit und ein Zähler, den Kaeso neu aufbaut, lesen den Verbrauch aus der Nutzung, die Kaeso 95 Tage lang viertelstundenweise aufbewahrt. Ein Fenster, das weiter zurückreicht oder vor die Version, die Nutzung viertelstundenweise aufbewahrt, zählt stattdessen die ganzen Tage, die es umfasst.

Fenster, Beginn und welche Token ein Limit zählt, werden beim Hinzufügen festgelegt; um sie zu ändern, entfernen Sie das Limit und fügen ein neues hinzu.

## Was ein Limit zählt

Ein Limit zählt jede Anfrage oder nur die Anfragen an die Anbieter und Modelle, die es nennt. Wählen Sie unter **Zählt Anfragen an** eine beliebige Mischung, etwa Anthropic und OpenAI, Claude Opus und Claude Sonnet oder Anthropic und dazu `deepseek-flash` bei DeepSeek. Der Satz unter der Auswahl sagt, was das Limit zählt.

Eine Anfrage zählt, wenn ihr Modell genannt ist oder der Anbieter, der sie bedient. Ein Anbieter ist ein eingebauter Anbieter oder einer der [eigenen Anbieter](custom-providers.md) der Organisation. Die Liste zeigt die Anbieter des Katalogs und die eigenen, dazu die mit einem Schlüssel, wenn Sie Schlüssel sehen dürfen; jeden anderen finden Sie über die Suche, etwa ElevenLabs. Ein genannter Anbieter umfasst alle seine Modelle, daher verlassen seine Modelle die Auswahl.

- **Alias-Routen.** Jeder Schritt zählt gegen die Limits seines eigenen Modells und Anbieters. Lehnt ein Limit für einen Anbieter einen Schritt ab, [weicht](../concepts/alias-routes.md) die Route bei `limited` auf den nächsten Schritt aus. Dieser Schritt zählt gegen die Limits seines eigenen Anbieters.
- **Jede Art von Anfrage.** Chats, Embeddings, Bilder, Videos, Audio, Batches und Echtzeit-Sitzungen zählen nach dem Modell und Anbieter, die sie bedienen. Die Anfragen einer [Quelle](../sources/index.md) zählen nach dem Anbieter, den sie meldet.
- **Entfernte Modelle.** Verlässt ein Modell das Projekt, verlässt es jedes Limit, das es nennt. Ein Limit, das nichts anderes nannte, geht mit ihm, ebenso eines, das nur einen gelöschten eigenen Anbieter nannte.
- **Rollende Updates.** Solange Gateways einer früheren Version noch Anfragen bedienen, prüfen sie ein Limit, das ein Modell oder kein Modell nennt, wie bisher, und lassen ein Limit, das mehrere Modelle oder einen Anbieter nennt, ungeprüft.

Eine Tool-Aufrufrate zählt die Tools des Projekts und nennt daher keine Anbieter oder Modelle.

Ein Token-Budget oder eine Token-Rate zählt alle Token einer Anfrage oder unter **Weitere Optionen** nur ihre **Input-Token**, ihre **Output-Token** oder ihre **Cache-Token**, die aus dem Cache des Anbieters gelesenen und in ihn geschriebenen. Während eine Anfrage läuft, hält ein Output-Limit ihr Ausgabelimit und ein Input- oder Cache-Limit, was ihr Input sein kann. Ein Anfragebudget zählt die erfolgreichen Anfragen und hält eine für jede laufende Anfrage und die Zeilen eines laufenden Stapels; eine Video- oder Bildgenerierung zählt, sobald sie beginnt.

Um Anfragen woandershin zu schicken, sobald ein Limit aufgebraucht ist, lassen Sie Apps einen [Alias](../concepts/alias-routes.md) aufrufen, dessen spätere Schritte andere Modelle nutzen: Ein Schritt, den ein Limit ablehnt, fällt bei `limited` zurück.

## Harte und weiche Budgets

Eine Rate lehnt Anfragen darüber immer ab und warnt nie. Ein Budget ist hart, solange **Danach Anfragen ablehnen** eingeschaltet ist, wie bei einem neuen Limit. Ein hartes Budget lehnt Anfragen ab, bis sein Zeitraum neu beginnt. Ein weiches Budget lässt Anfragen durch und warnt nur.

Anfragen, die [Quellen](../sources/index.md) melden, zählen auf Budgets und Warnungen wie die eigenen des Gateways, und ein Budget zeigt, wie viel seiner Nutzung sie ausmachen. Kaeso kann sie nicht ablehnen, weil sie nie über Kaeso laufen, aber ein hartes Budget, das sie aufbrauchen, lehnt die Anfragen ab, die über Kaeso laufen.

Ein Budget warnt bei bis zu 10 Prozentwerten seines Betrags, standardmäßig bei 50, 80 und 100 Prozent. Bei jedem schickt Kaeso eine E-Mail an die Inhaber und Admins der Organisation und an die Admins des Projekts. Beim Budget eines Schlüssels geht sie auch an dessen Inhaber. Jede E-Mail nennt die Organisation, das Projekt, wofür das Budget gilt, seinen Betrag, was verbraucht wurde und wann es zurückgesetzt wird; ein aufgebrauchtes hartes Budget schickt dieselben Fakten unter **Limit erreicht**. Jede Person kann die Warnungen unter **Budget-Warnungen** in ihrem Konto abschalten.

## Funktionen, die ein Ausgabenbudget nicht bepreisen kann

Kaeso bepreist eine Anfrage nach ihren Tokens und nach den Websuchen, die ihr Anbieter meldet, wenn das Modell einen Preis pro Suche hat. Manche Funktionen rechnen pro Aufruf oder zu einem höheren Satz ab, für den Kaeso keinen Preis oder keine Zählung hat. Solange ein Ausgabenbudget für eine Anfrage gilt, hart oder weich, lehnt Kaeso sie deshalb mit Status 403 ab, bevor sie den Anbieter erreicht, wenn sie Folgendes verwendet:

- ein Werkzeug, das der Anbieter ausführt, außer einer [Websuche, die Kaeso bepreisen kann](#websuchen-und-langer-kontext): `code_execution` oder `web_fetch` von Anthropic oder `file_search`, `image_generation`, `code_interpreter` oder `mcp` von OpenAI;
- eine Websuche ohne Obergrenze für ihre Suchen oder an ein Modell ohne Preis pro Suche oder ohne Kontextfenster;
- `web_search` von OpenAI, wenn Kaeso es an Claude sendet, `web_search_preview` von OpenAI bei einem Modell ohne Reasoning, das OpenAI zu einem anderen Preis pro Suche abrechnet, eine Websuche, die xAI ausführt, und jede Websuche in einem Batch;
- `mcp_servers`, `web_search_options`, `plugins` von OpenRouter oder `search_parameters` von xAI;
- einen `service_tier` außer `auto`, `default`, `flex`, `on_demand` oder `standard_only`, etwa `priority`;
- die `anthropic-beta` `context-1m-…`, die lange Prompts zu einem höheren Satz abrechnet, bei einem Modell mit einem Kontextfenster unter 1.000.000 Tokens und ohne Preise für lange Prompts;
- ein Modell ohne Eingabe- oder Ausgabepreis oder mit einem Preis von null, außer ein Admin hat diesen Preis am Modell von Hand gesetzt. Embeddings und Entscheidungen brauchen nur einen Eingabepreis, und die Ausgabe einer Entscheidung wird nie berechnet.

Werkzeuge, die die App selbst ausführt, sind erlaubt: Funktionen und eigene Werkzeuge, `bash`, `text_editor`, `computer` und `memory` von Anthropic sowie `local_shell`, `apply_patch`, `computer_use_preview` und die `namespace`-Tools von OpenAI, die Funktionen gruppieren. Token-Budgets und Raten lehnen diese Funktionen nicht ab, und ohne Ausgabenbudget sind alle Funktionen erlaubt.

Um eine solche Funktion zu nutzen, rufen Sie sie mit einem Schlüssel auf, für den kein Ausgabenbudget gilt: weder das des Schlüssels noch das seines Inhabers noch das des Projekts. Die Fehlermeldung nennt die Funktion und die Ebene des Budgets, etwa „This key has a spend budget that can't price `code_execution_20250825`; ask an admin.“ Fehlt einer Websuche nur ihre Obergrenze, nennt die Meldung stattdessen das Feld, das die App senden muss, etwa „This key has a spend budget, so a web search needs `max_uses`.“

### Websuchen und langer Kontext

Eine Websuche ist unter einem Ausgabenbudget erlaubt, wenn das Modell einen Preis pro Suche hat und die Anfrage ihre Suchen begrenzt. Der Preis stammt aus dem Katalog oder aus den von Hand gesetzten Preisen pro Einheit des Modells ([Modelle und Aliasse](models-and-aliases.md#werte-eines-modells-ändern)).

| Anfrage | Obergrenze |
| --- | --- |
| Das Werkzeug `web_search` von Anthropic | `max_uses` am Werkzeug |
| Das Werkzeug `web_search` von OpenAI Responses | `max_tool_calls` an der Anfrage |
| Das Werkzeug `web_search` von Anthropic, an OpenAI Responses gesendet | `max_uses`, gesendet als `max_tool_calls` |

Ein ChatGPT-Konto kann keine Obergrenze senden, also bleibt eine Websuche darüber abgelehnt. Eine Antwort, die endet, bevor der Anbieter seine Nutzung meldet, etwa ein Stream, den die App abbricht, zählt jede Suche, die die Obergrenze erlaubt hat.

Solange die Anfrage läuft, hält sie den Preis pro Suche für jede Suche, die die Obergrenze erlaubt. Nach einer Suche ruft der Anbieter das Modell erneut auf, und jeder Aufruf kann das ganze Kontextfenster lesen und berechnen, auch der erste, wenn die Anfrage auf ein Dokument verlinkt. Die serverseitige Schleife von Claude ruft das Modell bis zu 10-mal pro Anfrage auf, auch nachdem eine Suche über `max_uses` hinaus fehlschlägt; eine Anfrage an Claude hält deshalb zehn Kontextfenster. OpenAI Responses ignoriert Werkzeugaufrufe über `max_tool_calls` hinaus und ruft das Modell nach jeder Suche einmal mehr auf; eine Anfrage an OpenAI hält deshalb ein Fenster pro Suche und ein weiteres. Jedes Fenster zählt zum höchsten Eingabepreis des Modells, aus seinen eigenen Preisen und seinen Preisen für lange Prompts. Mit `max_uses: 5` hält eine Anfrage an Claude Haiku 4.5, mit einem Fenster von 200.000 Tokens und 1,25 $ pro Million für das Schreiben in den Cache, 2,50 $ für zehn Fenster und 0,05 $ für fünf Suchen, zusätzlich zu ihrer Ausgabe. Bei einem Modell mit einem Fenster von 1.000.000 Tokens, etwa Claude Opus 5.5, halten allein die zehn Fenster 50 $.

Danach zählt das Budget die Suchen, die der Anbieter gemeldet hat, und die Tokens, die er berechnet hat. Ein hartes Budget, dessen ganzer Betrag kleiner ist als das, was die Anfrage hält, lehnt sie mit Status 429 ab, und die Meldung bittet, sie ohne Websuche zu senden. Token-Budgets und Raten halten nur die geschätzte Eingabe und die Ausgabe der Anfrage, sodass die Tokens, die eine Websuche hinzufügt, ein hartes Token-Budget überschreiten können.

Die `anthropic-beta` `context-1m-…` ist bei einem Modell erlaubt, dessen Kontextfenster bereits 1.000.000 Tokens hat, etwa Claude Opus 4.6, Claude Sonnet 4.6 und spätere Modelle, weil Anthropic sie dort ignoriert. Bei einem Modell mit kürzerem Fenster ist sie erlaubt, wenn das Modell Preise für lange Prompts hat, aus dem Katalog oder von Hand gesetzt. Die Anfrage hält dann ihre geschätzte Eingabe bis zu 1.000.000 Tokens, zum höchsten der Preise des Modells und seiner Preise für lange Prompts.

## Limit ändern

Beim Bearbeiten ändern Sie den Betrag eines Limits, was es zählt und, bei einem Budget, seine Warnungen und ob es hart ist. Ändern sich die Anbieter oder Modelle eines Budgets, zählt es neu, was seine neue Auswahl im aktuellen Zeitraum verbraucht hat. Um Art, Zeitraum oder Fenster zu ändern, entfernen Sie das Limit und fügen Sie ein neues hinzu.

Hat jemand anderes das Limit geändert, nachdem die Seite geladen wurde, meldet das Speichern dies und lädt das aktuelle Limit. Nehmen Sie Ihre Änderung dann erneut vor.

**Kopieren nach …** im Menü des Limits eines Mitglieds oder Schlüssels legt dasselbe Limit für ein anderes Mitglied, Dienstkonto oder einen anderen Schlüssel an: Sie wählen nur, für wen, und Art, Betrag, Zeitraum, Anbieter, Modelle und Warnungen kommen vom kopierten Limit. Wer schon ein Limit dieser Art und dieses Zeitraums für dieselben Anbieter und Modelle hat, wird nicht angeboten, weil jeder nur eines haben kann.

**Sortieren** ordnet jede Ebene nach **Ebene**, der Vorgabe, oder nach **Am meisten genutzt**: das vollste Limit zuerst, Limits mit unbekannter Nutzung zuletzt. Die Adresse der Seite behält die Reihenfolge.

## Was eine App sieht

Kaeso beantwortet eine abgelehnte Anfrage mit Status 429, im API-Format der App, mit einer Meldung, die das Limit nennt. Ein Limit für einen Anbieter nennt den Anbieter, etwa „Budget used up: the project's monthly spend budget of 200 USD for Anthropic; it resets at …“:

- Über einer Rate sagt die Meldung, wann ein neuer Versuch möglich ist, und der Header `Retry-After` nennt die Sekunden.
- Bei einem aufgebrauchten Budget sagt die Meldung, wann das Budget neu beginnt, oder bei einem rollierenden, wann sein ältester Verbrauch das Fenster verlässt.
- Über einer Tool-Aufrufrate erhält ein MCP-Client Status 429 mit `Retry-After` und einen JSON-RPC-Fehler, der sagt, wann ein neuer Versuch möglich ist.

Apps müssen nicht auf eine 429 warten. Jede Antwort der Model API trägt `kaeso-limits` mit dem, was von jeder Rate und jedem harten Budget übrig ist und wann es frei wird, damit ein Batch-Job nahe einer Token-Rate langsamer werden und ein Agent vor dem Ende eines Budgets aufhören kann, etwa `"key.requests.minute";limit=60;remaining=41;reset=17`. Ein Limit der Organisation lautet `org`, etwa `"org.spend.month"`. Ein Anfragebudget lautet `requests` mit seinem Zeitraum, etwa `"project.requests.day"`, ein Token-Limit, das nur manche Token zählt, `input_tokens`, `output_tokens` oder `cached_tokens`, und ein rollierendes Fenster nennt seine Länge, etwa `"key.tokens.24h"` oder `"org.spend.7d"`. Ein Limit, das Modelle nennt, trägt `model`, und eines, das Anbieter nennt, `provider`. Eine 429 von Kaeso trägt das Limit, das sie abgelehnt hat, mit `remaining=0`. Der Header kommt nur, wenn der Inhaber des Schlüssels die Limits des Projekts sehen darf, Ausgaben nur mit dem Recht, Kosten zu sehen ([Antwort-Header](../api/model-api.md)).

Solange noch laufende Anfragen ein hartes Budget oder eine Token-Rate aufbrauchen könnten, lehnt Kaeso die nächste Anfrage mit `Retry-After: 1` ab, bis sie fertig sind. Jede laufende Anfrage hält, was sie höchstens kosten kann, zu den Preisen des Modells. Das sind ihre Eingabe, aus ihrer Größe geschätzt, und ihr Ausgabelimit (`max_tokens` oder `max_output_tokens`, sonst das des Modells). Ein Stream hält es, solange er läuft.

Ein Video oder eine Bilderzeugung hält es von ihrem Start, bis sie abgerechnet oder fehlgeschlagen ist, im Budgetzeitraum ihres Starts. Auch ihre Kosten zählen in diesem Zeitraum. Halten noch entstehende Videos, was eine Anfrage braucht, lehnt Kaeso sie mit `Retry-After: 60` ab und sagt das.

Eine [Echtzeit-Sitzung](../api/model-api.md#echtzeit-sitzungen) hält, solange sie läuft, eine Antwort im ungünstigsten Fall: das Ausgabelimit ihres Modells und den Rest seines Kontextfensters. Nach jeder Antwort und alle 30 Sekunden zählt ihr Verbrauch in ihren Budgets, im Zeitraum, in dem er anfiel, und ein aufgebrauchtes hartes Budget beendet sie. So kann eine Sitzung ein hartes Budget um ihre letzte Antwort überschreiten, eine [ElevenLabs-Sitzung](../api/elevenlabs.md#echtzeit-sitzungen) um das, was sie in den letzten 30 Sekunden gesendet hat.

Eine Transkription, eine Übersetzung oder ein Voice Changer hält, wie lange das hochgeladene Audio höchstens dauern kann, zum höchsten Preis des Modells pro Sekunde, Minute oder Stunde Audio; ein Modell mit Preisen pro Token hält die Größe des Uploads als Eingabe und das Ausgabelimit des Modells. Eine unkomprimierte WAV-Datei dauert genau so lange wie ihre Samples; jede andere Datei höchstens so lange, wie ihre Header angeben oder ihre Größe bei 4 kbit/s erlaubt, je nachdem, was länger ist, sodass ein großer Upload mehr hält, als sein Header behaupten mag ([Audio](../api/audio.md#kosten-und-logs)).

Die Eingabe zählt zum höchsten der Eingabe- und Cache-Preise des Modells, zu seinen Preisen für lange Prompts, wenn die geschätzte Eingabe die Schwelle einer Stufe überschreitet. Eine Websuche und die Beta `context-1m-…` bei einem kürzeren Fenster halten den höchsten all dieser Preise ([Websuchen und langer Kontext](#websuchen-und-langer-kontext)). Verlangt eine Anfrage Anthropics Ein-Stunden-Cache, gehört dazu der Schreibpreis dieses Caches ([Modelle und Aliasse](models-and-aliases.md#werte-eines-modells-ändern)).

Das Limit von SpaceX lässt das Reasoning aus, daher hält eine Anfrage an ein Reasoning-Modell von SpaceX das Ausgabelimit des Modells. Ein ChatGPT-Konto kann kein Ausgabelimit senden, daher hält auch eine Anfrage darüber das Ausgabelimit des Modells. Unter einem Budget hält eine Anfrage mindestens, was eine durchschnittliche Anfrage im Zeitraum oder in den 30 Tagen davor gekostet hat.

Eine Anfrage, die mehr kosten könnte, als von einem harten Budget oder einer Token-Rate übrig ist, lehnt Kaeso ab, auch wenn nichts anderes läuft. Die Meldung bittet um weniger Ausgabe-Token oder, wenn das Audio die Kosten bestimmt, um kürzeres Audio: bei einer Transkription, einer Übersetzung, einem Voice Changer oder einer nach Länge abgerechneten Chat-Anfrage. Hat eine Token-Rate Platz für die Anfrage, sobald ältere Anfragen aus ihrer Minute fallen, nennt die Meldung stattdessen, wann ein neuer Versuch möglich ist. Um unter einem kleinen Budget mehr Anfragen gleichzeitig auszuführen, senden Sie ein niedrigeres Ausgabelimit.

Eine Anfrage ohne Ausgabelimit an ein Modell ohne Ausgabelimit und ohne Kontextfenster kann Kaeso nicht begrenzen. Ebenso wenig begrenzt es Audio, das es nie liest: einen Link oder eine Datei-ID an ein Modell, das nach Länge abrechnet, oder einen Teil einer Chat-Anfrage, den es nicht lesen kann. Eine solche Anfrage kommt durch, wenn nichts anderes läuft, und kann ein Limit daher allein überschreiten. Unter einem harten Budget ohne abgeschlossene Anfrage in seinem Zeitraum oder den 30 Tagen davor läuft sie allein; noch entstehende Videos und Bilderzeugungen halten sie aber nicht auf.

> [!NOTE]
> Kaeso zählt Limits in Valkey. Solange Valkey nicht erreichbar ist, lassen Raten und weiche Budgets Anfragen durch, und harte Budgets lehnen sie mit Status 503 und `Retry-After: 5` ab, im Anthropic-Format mit 529. Das Anfrageprotokoll zeigt sie als `overloaded`, als Ablehnung von Kaeso selbst, nicht als Fehler des Anbieters.

## Nächste Schritte

- [API-Schlüssel](api-keys.md): Geben Sie jeder App einen eigenen Schlüssel, damit ihre Limits ihre eigenen sind.
- [Anfrageprotokolle](request-logs.md): Finden Sie die Anfragen, die ein Limit abgelehnt hat.
- [Fehler](../api/errors.md): Sehen Sie, wie eine abgelehnte Anfrage in jedem API-Format aussieht.

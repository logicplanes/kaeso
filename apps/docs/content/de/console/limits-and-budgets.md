---
title: Limits und Budgets
description: Begrenzen Sie Anfragen, Token und Ausgaben der Organisation, eines Projekts, eines Mitglieds oder eines Schlüssels.
order: 5
---

Begrenzen Sie, wie viele Anfragen und Token und wie viel Geld die Organisation, ein Projekt, ein Mitglied oder ein einzelner Schlüssel verbrauchen darf. Eine Anfrage muss jedes Limit bestehen, das für sie gilt: das ihres Schlüssels, ihres Inhabers, ihres Projekts und ihrer Organisation.

## Limit hinzufügen

1. Wählen Sie auf der Seite **Limits** eines Projekts **Limit hinzufügen**.
2. Wählen Sie unter **Gilt für** das Projekt, ein Mitglied oder Dienstkonto, oder einen Schlüssel.
3. Wählen Sie Art, Wert und Zeitraum, und was es zählt. Wählen Sie bei einem Budget außerdem, ob es hart ist. **Weitere Optionen** legt fest, wann es warnt, sein Fenster und bei Token, welche Token es zählt. Bei einem Limit für einzelne Anbieter oder Modelle liest der Satz unter **Zählt Anfragen an** das ganze Limit vor, etwa „Bis zu 200,00 $ pro Monat für Anfragen an Anthropic.“, und sobald es gespeichert werden kann, zeigt der Dialog unter dem Wert, was es in seinem Fenster bisher verbraucht hätte.
4. Um anderen Anbietern dasselbe Limit mit eigenen Beträgen zu geben, wählen Sie für jeden **Weiteren Anbieter hinzufügen**. Beim Speichern entsteht ein Limit pro Anbieter.

Die Seite listet jedes Limit mit seinem Verbrauch. **Alle**, **Projekt**, **Mitglieder** und **Schlüssel** zeigen je eine Ebene, und **Alle Anbieter** beschränkt die Liste auf die Limits, die einen Anbieter zählen. Die Limits eines Mitglieds, Dienstkontos oder Schlüssels stehen auch in dessen Sheet.

![Die Seite Limits eines Projekts mit jedem Limit, für wen es gilt, und einem Balken des Verbrauchs](images/limits.webp "Limits: jedes Limit des Projekts mit dem bisherigen Verbrauch.")

Limits zu sehen erfordert das Recht **Limits ansehen**, sie zu ändern **Limits verwalten**.

## Limits der Organisation

Ein Limit der Organisation zählt die Anfragen aller Projekte zusammen oder die der gewählten Projekte, etwa 200 $ im Monat für Anthropic über alle Teams.

1. Öffnen Sie in den Einstellungen der Organisation **Limits** und wählen Sie **Limit hinzufügen**.
2. Wählen Sie wie bei einem Limit des Projekts, was es begrenzt, was es zählt und den Betrag. Seine Modelle sind Modelle eines Anbieters, etwa Claude Opus bei Anthropic, wie auch immer jedes Projekt sie nennt.
3. Lassen Sie unter **Zählt Anfragen in** die Auswahl **Alle Projekte**, um jedes Projekt zu zählen, auch später hinzugefügte, oder wählen Sie einige.

Jedes Limit in einem Projekt, das es zählt, bleibt darunter: das des Projekts, seiner Mitglieder und seiner Schlüssel. Ein höheres wird abgelehnt, und wer das Limit der Organisation unter eines senkt, wird gebeten, jenes zuerst zu senken. Die Seite **Limits** eines Projekts listet die Limits der Organisation, die es zählen, unter **Organisation**.

Die Limits der Organisation zu sehen erfordert **Organisationslimits ansehen**, sie zu ändern **Organisationslimits verwalten**. Ihre Warnungen gehen an die Inhaber und Admins der Organisation.

## Limits für Gruppen

Ein Limit kann statt der ganzen Organisation eine ihrer [Gruppen](groups.md) zählen, etwa 50 $ im Monat für die externen Mitarbeitenden oder 20 Anfragen pro Minute für jede von ihnen.

1. Wählen Sie in den **Limits** der Organisation **Limit hinzufügen**, dann unter **Gilt für** **Eine Gruppe** und die Gruppe.
2. Lassen Sie **Jedes Mitglied für sich** aus, um die Mitglieder der Gruppe zusammen zu zählen, oder schalten Sie es ein, damit jedes Mitglied den Betrag für sich hat.
3. Wählen Sie, was es zählt, und die Projekte, wie bei einem Limit der Organisation.

Die Anfragen eines Mitglieds zählen gegen die Limits jeder seiner Gruppen, neben denen seines Projekts, seinen eigenen und denen seines Schlüssels; das erste aufgebrauchte lehnt ab. Tritt jemand einer Gruppe bei oder verlässt sie, zählen ihre Limits ihn ab seiner nächsten Anfrage. Ein Limit einer Gruppe bleibt innerhalb der Limits der Organisation, die ihre Projekte zählen. In `kaeso-limits` heißt es `group`, für das eigene jedes Mitglieds `group_each`, etwa `"group.spend.month"`. Das Budget einer Gruppe benachrichtigt die Inhaber und Admins der Organisation; eines, das jedes Mitglied für sich hat, sendet keine Benachrichtigungen. Wer eine Gruppe löscht, löscht ihre Limits; das Audit-Log nennt sie beim Löschen. Muss Kaeso das Budget einer Gruppe aus gespeicherter Nutzung neu zählen, zählt es die Mitglieder, die die Gruppe dann hat.

## Arten von Limits

| Art | Zählt | Zeitraum |
| --- | --- | --- |
| Ausgabenbudget | Die Währung der Organisation, zu den Preisen, die das Projekt zahlt ([Projektpreise](../concepts/currencies.md#projektpreise)); geprüft in US-Dollar zum neuesten Kurs ([Währungen](../concepts/currencies.md#ausgabenbudgets)) | Eine Stunde, ein Tag, eine Woche, ein Monat, insgesamt, die letzten Stunden oder Tage oder jede Agent-Sitzung |
| Token-Budget | Token: alle oder nur Input-, Output- oder Cache-Token | Ebenso |
| Anfragebudget | Erfolgreiche Anfragen | Ebenso |
| Anfragerate | Anfragen | Eine gleitende Minute |
| Token-Rate | Token: alle oder nur Input-, Output- oder Cache-Token | Eine gleitende Minute |
| Tool-Aufrufrate | Aufrufe der Tools des Projekts über sein MCP-Portal | Eine gleitende Minute |
| Tool-Aufruf-Budget | Tool-Aufrufe, die das Modell in den Antworten einer Agent-Sitzung macht | Jede Agent-Sitzung |
| Zeitlimit | Minuten seit der ersten Anfrage einer Agent-Sitzung | Jede Agent-Sitzung |

„Insgesamt“ beginnt nie neu. Eine Anfrage, die der [Antwort-Cache](response-cache.md) beantwortet, kostet nichts, zählt aber ihre Anfrage und ihre Token.

Ein Limit kann nicht höher sein als dasselbe Limit eine Ebene darüber, das alle seine Anfragen zählt. Das Ausgabenbudget eines Schlüssels bleibt in dem seines Inhabers, das eines Mitglieds in dem des Projekts und das eines Projekts in dem der Organisation. Das Budget eines Schlüssels für Claude Opus bleibt im Budget des Projekts für Anthropic, aber nicht in einem für OpenAI.

## Fenster

Stunden, Tage, Wochen und Monate eines Budgets sind Kalenderzeiträume in der Zeitzone der Organisation. Das ist die der Instanz, bis ein Admin in den Einstellungen **Allgemein** der Organisation unter **Zeitzone für Limits** eine andere wählt; eine neue verschiebt das Fenster jedes Limits. Solange beide Zonen gleich sind, ist der Tag eines Budgets der Tag, den Übersicht und Analytics zeigen. Unter **Weitere Optionen** kann ein Tages-, Wochen- oder Monatsbudget zu einer anderen Stunde beginnen, ein Wochenbudget an einem anderen Wochentag und ein Monatsbudget an einem anderen Tag von 1 bis 28, etwa freitags um 09:00 oder am 15. jedes Monats.

Ein Stunden- oder Tagesbudget kann auch rollieren: Wählen Sie unter **Weitere Optionen** **Rollierend** und wie viele der letzten Stunden (bis 720) oder Tage (bis 90) es zählt. Es zählt in ganzen UTC-Stunden, die aktuelle eingeschlossen, sodass der Verbrauch einer Stunde das Fenster verlässt, sobald das Fenster über sie hinausgerückt ist. Ein aufgebrauchtes rollierendes Budget sagt, wann sein ältester Verbrauch es verlässt, und sein `Retry-After` nennt die Sekunden bis dahin.

Ein neues Limit und ein Zähler, den Kaeso neu aufbaut, lesen den Verbrauch aus der Nutzung, die Kaeso 95 Tage lang viertelstundenweise aufbewahrt. Ein Fenster, das weiter zurückreicht oder vor die Version, die Nutzung viertelstundenweise aufbewahrt, zählt stattdessen die ganzen Tage, die es umfasst.

Fenster, Beginn und welche Token ein Limit zählt, werden beim Hinzufügen festgelegt; um sie zu ändern, entfernen Sie das Limit und fügen ein neues hinzu.

## Agent-Sitzungen

Ein Coding-Agent arbeitet in Sitzungen, und ein Ausgaben-, Token- oder Anfragebudget mit dem Zeitraum **Agent-Sitzung** zählt jede Sitzung getrennt: Eine Sitzung, die aus dem Ruder läuft, wird abgelehnt, während die anderen weiterlaufen, etwa „jede Sitzung darf höchstens 5 USD ausgeben und 300 Tool-Aufrufe machen". Zwei Arten zählen nur je Sitzung: ein **Tool-Aufruf-Budget**, die Tool-Aufrufe, die das Modell in den Antworten der Sitzung macht, und ein **Zeitlimit**, die Minuten seit der ersten Anfrage der Sitzung.

- Eine Sitzung ist die Kennung, die ihr Client mit jeder Anfrage sendet: `x-claude-code-session-id` von Claude Code, `session-id` von Codex, `x-opencode-session-id` von OpenCode oder `kaeso-session-id` von jeder anderen App ([einer Sitzung folgen](request-logs.md#einer-sitzung-folgen)). Es zählen nur Modellanfragen über die API; Anfragen ohne Sitzungskennung und die, die eine [Quelle](../sources/index.md) meldet, zählen in keinem Sitzungslimit.
- Eine Sitzung gehört dem Schlüssel und Mitglied, die sie sendeten: Ein anderer Schlüssel oder ein anderes Mitglied mit derselben Kennung zählt getrennt.
- Die Zähler einer Sitzung bleiben 7 Tage nach ihrer letzten Anfrage. Ein Schlüssel und Mitglied beginnen höchstens 2.000 Sitzungen pro UTC-Tag, die für sich zählen; spätere neue Sitzungen dieses Tages teilen sich ein Budget.
- Ein Sitzungslimit benachrichtigt nur bei den Schwellen, die Sie ihm geben, standardmäßig bei keiner, und höchstens einmal pro Stunde, gleich welche Sitzung sie überschreitet.
- `kaeso-limits` nennt ein Sitzungslimit mit `session`, etwa `"key.spend.session"`, `"project.tool_calls.session"` oder für ein Zeitlimit `"project.seconds.session"`, in Sekunden.

## Was ein Limit zählt

Ein Limit zählt jede Anfrage oder nur die Anfragen an die Anbieter und Modelle, die es nennt. Wählen Sie unter **Zählt Anfragen an** eine beliebige Mischung, etwa Anthropic und OpenAI, Claude Opus und Claude Sonnet oder Anthropic und dazu `deepseek-flash` bei DeepSeek. Der Satz unter der Auswahl sagt, was das Limit zählt.

Eine Anfrage zählt, wenn ihr Modell genannt ist oder der Anbieter, der sie bedient. Ein Anbieter ist ein eingebauter Anbieter oder einer der [eigenen Anbieter](custom-providers.md) der Organisation. Die Liste zeigt die Anbieter des Katalogs und die eigenen, dazu die mit einem Schlüssel, wenn Sie Schlüssel sehen dürfen; jeden anderen finden Sie über die Suche, etwa ElevenLabs. Ein genannter Anbieter umfasst alle seine Modelle, daher verlassen seine Modelle die Auswahl.

- **Alias-Routen.** Jeder Schritt zählt gegen die Limits seines eigenen Modells und Anbieters. Lehnt ein Limit für einen Anbieter einen Schritt ab, [weicht](../concepts/alias-routes.md) die Route bei `limited` auf den nächsten Schritt aus. Dieser Schritt zählt gegen die Limits seines eigenen Anbieters.
- **Jede Art von Anfrage.** Chats, Embeddings, Bilder, Videos, Audio, Batches und Echtzeit-Sitzungen zählen nach dem Modell und Anbieter, die sie bedienen. Die Anfragen einer [Quelle](../sources/index.md) zählen nach dem Anbieter, den sie meldet.
- **Entfernte Modelle.** Verlässt ein Modell das Projekt, verlässt es jedes Limit, das es nennt. Ein Limit, das nichts anderes nannte, geht mit ihm, ebenso eines, das nur einen gelöschten eigenen Anbieter nannte.
- **Archivierte Schlüssel.** Wird ein Schlüssel archiviert, von Hand oder mit seinem Projekt, seinem Dienstkonto oder seinem Mitglied, werden auch seine eigenen Limits entfernt. Das Audit-Log nennt jedes als entferntes Limit mit dem, was es erlaubte. Limits für das Projekt, ein Mitglied oder ein Dienstkonto gehen nicht mit einem Schlüssel.
- **Rollende Updates.** Solange Gateways einer früheren Version noch Anfragen bedienen, prüfen sie ein Limit, das ein Modell oder kein Modell nennt, wie bisher, und lassen ein Limit, das mehrere Modelle oder einen Anbieter nennt, ungeprüft.

Eine Tool-Aufrufrate zählt die Tools des Projekts und nennt daher keine Anbieter oder Modelle.

Ein Token-Budget oder eine Token-Rate zählt alle Token einer Anfrage oder unter **Weitere Optionen** nur ihre **Input-Token**, ihre **Output-Token** oder ihre **Cache-Token**, die aus dem Cache des Anbieters gelesenen und in ihn geschriebenen. Während eine Anfrage läuft, hält ein Output-Limit ihr Ausgabelimit und ein Input- oder Cache-Limit, was ihr Input sein kann. Ein Anfragebudget zählt die erfolgreichen Anfragen und hält eine für jede laufende Anfrage und die Zeilen eines laufenden Stapels; eine Video- oder Bildgenerierung zählt, sobald sie beginnt.

Um Anfragen woandershin zu schicken, sobald ein Limit aufgebraucht ist, lassen Sie Apps einen [Alias](../concepts/alias-routes.md) aufrufen, dessen spätere Schritte andere Modelle nutzen: Ein Schritt, den ein Limit ablehnt, fällt bei `limited` zurück.

## Harte und weiche Budgets

Eine Rate lehnt Anfragen darüber immer ab und warnt nie. Ein Budget ist hart, solange **Danach Anfragen ablehnen** eingeschaltet ist, wie bei einem neuen Limit. Ein hartes Budget lehnt Anfragen ab, bis sein Zeitraum neu beginnt. Ein weiches Budget lässt Anfragen durch und warnt nur.

Unter jedem Ausgabenbudget, ob hart oder weich, lehnt Kaeso eine Anfrage mit Status 403 ab, wenn sie eine Funktion nutzt, die es nicht bepreisen kann, etwa ein Code-Tool, das der Anbieter ausführt ([Funktionen, die ein Ausgabenbudget nicht bepreisen kann](../concepts/limits.md#funktionen-die-ein-ausgabenbudget-nicht-bepreisen-kann)).

Anfragen, die [Quellen](../sources/index.md) melden, zählen auf Budgets und Warnungen wie die eigenen des Gateways, und ein Budget zeigt, wie viel seiner Nutzung sie ausmachen. Kaeso kann sie nicht ablehnen, weil sie nie über Kaeso laufen, aber ein hartes Budget, das sie aufbrauchen, lehnt die Anfragen ab, die über Kaeso laufen.

Ein Budget warnt bei bis zu 10 Prozentwerten seines Betrags, standardmäßig bei 50, 80 und 100 Prozent. Bei jedem schickt Kaeso eine E-Mail an die Inhaber und Admins der Organisation und an die Admins des Projekts. Beim Budget eines Schlüssels geht sie auch an dessen Inhaber. Jede E-Mail nennt die Organisation, das Projekt, wofür das Budget gilt, seinen Betrag, was verbraucht wurde und wann es zurückgesetzt wird; ein aufgebrauchtes hartes Budget schickt dieselben Fakten unter **Limit erreicht**. Jede Person kann die Warnungen unter **Budget-Warnungen** in ihrem Konto abschalten.

## Limit ändern

Beim Bearbeiten ändern Sie den Betrag eines Limits, was es zählt und, bei einem Budget, seine Warnungen und ob es hart ist. Ändern sich die Anbieter oder Modelle eines Budgets, zählt es neu, was seine neue Auswahl im aktuellen Zeitraum verbraucht hat. Um Art, Zeitraum oder Fenster zu ändern, entfernen Sie das Limit und fügen Sie ein neues hinzu.

Hat jemand anderes das Limit geändert, nachdem die Seite geladen wurde, meldet das Speichern dies und lädt das aktuelle Limit. Nehmen Sie Ihre Änderung dann erneut vor.

**Kopieren nach …** im Menü des Limits eines Mitglieds oder Schlüssels legt dasselbe Limit für ein anderes Mitglied, Dienstkonto oder einen anderen Schlüssel an: Sie wählen nur, für wen, und Art, Betrag, Zeitraum, Anbieter, Modelle und Warnungen kommen vom kopierten Limit. Wer schon ein Limit dieser Art und dieses Zeitraums für dieselben Anbieter und Modelle hat, wird nicht angeboten, weil jeder nur eines haben kann.

**Sortieren** ordnet jede Ebene nach **Ebene**, der Vorgabe, oder nach **Am meisten genutzt**: das vollste Limit zuerst, Limits mit unbekannter Nutzung zuletzt. Die Adresse der Seite behält die Reihenfolge.

## Agent-Schutz und Spitzen

Der [Agent-Schutz](agent-protection.md) bremst einen Coding-Agenten, der in einer Schleife hängt, immer wieder scheitert oder stillsteht, stoppt eine Sitzung von Hand und meldet, wenn eine Organisation, ein Projekt, ein Mitglied oder ein Schlüssel in einer Stunde weit mehr verbraucht als sonst.

## Nutzungsspitzen

Jede Viertelstunde vergleicht Kaeso die eben vergangene Stunde jeder Organisation, jedes Projekts, Mitglieds und Schlüssels mit dem, was sie in dieser Stunde sonst tun, und die Benachrichtigung **Nutzungsspitzen** und das Webhook-Ereignis `usage.spike` melden es allen, die dort die Limits verwalten, und dem Inhaber des Schlüssels, wenn sie weit darüber liegt:

- **Die übliche Stunde** ist der größere von zwei Medianen: derselben Stunde an jedem der sieben Tage davor, der einen Arbeitstag von einer Nacht unterscheidet, und der 24 Stunden davor, der diese Woche von den vorigen unterscheidet, oder derselben Stunde eine Woche davor, für Arbeit, die an einem Tag der Woche läuft. Ein einzelner voller Tag oder eine volle Stunde verschiebt keinen Median.
- **Eine Spitze** ist mindestens das Dreifache des Üblichen und über einer Untergrenze, um mindestens diese: 10 USD Ausgaben, 2 Millionen Token, 1.000 Anfragen oder 100 fehlgeschlagene Anfragen in einer Stunde. Ein Projekt, das von 2 auf 9 Anfragen ging, hat keine Spitze.
- **Eine Meldung pro Spitze.** Ausgaben, Token und Anfragen steigen gemeinsam und melden sich einmal, Ausgaben zuerst; fehlgeschlagene Anfragen melden sich getrennt. Solange ein Schlüssel oder Mitglied eine Spitze hat, melden sein Projekt und seine Organisation denselben Anstieg nicht. Eine Spitze, die anhält, meldet sich erst nach zwei ruhigen Stunden wieder.
- Ein Projekt oder Schlüssel, der vor weniger als einem Tag angelegt wurde, hat noch kein Übliches; sein erster voller Tag ist keine Spitze. Einer, der früher angelegt wurde und die ganze Woche ruhig war, hat eine Spitze aus dem Nichts.

Die Benachrichtigung nennt, um wie viel es mehr als üblich war, und öffnet das Anfrageprotokoll der letzten Stunde, eingegrenzt auf den Schlüssel oder das Mitglied und bei Fehlern auf fehlgeschlagene Anfragen, bei einer Spitze der Organisation ihre Nutzung. Spitzen lesen die Nutzung, die Kaeso ohnehin je Viertelstunde führt; Anfragen kostet das nichts.

## Was eine App sieht

Kaeso beantwortet eine abgelehnte Anfrage mit Status 429, im API-Format der App, mit einer Meldung, die das Limit nennt. Ein Limit für einen Anbieter nennt den Anbieter, etwa „Budget used up: the project's monthly spend budget of 200 USD for Anthropic; it resets at …“:

- Über einer Rate sagt die Meldung, wann ein neuer Versuch möglich ist, und der Header `Retry-After` nennt die Sekunden.
- Bei einem aufgebrauchten Budget sagt die Meldung, wann das Budget neu beginnt, oder bei einem rollierenden, wann sein ältester Verbrauch das Fenster verlässt.
- Bei einem aufgebrauchten Sitzungslimit nennt die Meldung es und sagt, eine neue Sitzung zu beginnen, etwa „Session limit reached: the project's tool call budget of 300 tool calls per session; start a new session." Sie hat kein `Retry-After`: Die Sitzung kann nicht weiter, eine neue schon.
- Über einer Tool-Aufrufrate erhält ein MCP-Client Status 429 mit `Retry-After` und einen JSON-RPC-Fehler, der sagt, wann ein neuer Versuch möglich ist.

Apps müssen nicht auf eine 429 warten. Jede Antwort der Model API trägt `kaeso-limits` mit dem, was von jeder Rate und jedem harten Budget übrig ist und wann es frei wird, damit ein Batch-Job nahe einer Token-Rate langsamer werden und ein Agent vor dem Ende eines Budgets aufhören kann, etwa `"key.requests.minute";limit=60;remaining=41;reset=17`. Ein Limit der Organisation lautet `org`, etwa `"org.spend.month"`. Ein Anfragebudget lautet `requests` mit seinem Zeitraum, etwa `"project.requests.day"`, ein Token-Limit, das nur manche Token zählt, `input_tokens`, `output_tokens` oder `cached_tokens`, und ein rollierendes Fenster nennt seine Länge, etwa `"key.tokens.24h"` oder `"org.spend.7d"`. Ein Limit, das Modelle nennt, trägt `model`, und eines, das Anbieter nennt, `provider`. Eine 429 von Kaeso trägt das Limit, das sie abgelehnt hat, mit `remaining=0`. Der Header kommt nur, wenn der Inhaber des Schlüssels die Limits des Projekts sehen darf, Ausgaben nur mit dem Recht, Kosten zu sehen ([Antwort-Header](../api/model-api.md)).

Coding-Tools, die die Limit-Header ihres Anbieters lesen, sehen dieselben Zahlen darin: Codex warnt bei 75, 90 und 95 % eines Budgets oder einer Rate und zeigt ab 0.178 Kaesos Meldung, wenn ein Budget ablehnt ([Rate-Limit-Header](../api/replies.md#rate-limit-header)).

[Wie Limits arbeiten](../concepts/limits.md) erklärt, was eine laufende Anfrage von einem Budget belegt, sodass Sie erkennen, wann Kaeso eine Anfrage schon vor dem Start ablehnt, und welche Funktionen ein Ausgabenbudget ablehnt.

> [!NOTE]
> Kaeso zählt Limits in Valkey. Solange Valkey nicht erreichbar ist, lassen Raten und weiche Budgets Anfragen durch, und harte Budgets lehnen sie mit Status 503 und `Retry-After: 5` ab, im Anthropic-Format mit 529. Das Anfrageprotokoll zeigt sie als `overloaded`, als Ablehnung von Kaeso selbst, nicht als Fehler des Anbieters.

## Nächste Schritte

- [API-Schlüssel](api-keys.md): Geben Sie jeder App einen eigenen Schlüssel, damit ihre Limits ihre eigenen sind.
- [Anfrageprotokolle](request-logs.md): Finden Sie die Anfragen, die ein Limit abgelehnt hat.
- [Fehler](../api/errors.md): Sehen Sie, wie eine abgelehnte Anfrage in jedem API-Format aussieht.
- [Wie Limits arbeiten](../concepts/limits.md): Sehen Sie, was eine laufende Anfrage belegt und welche Funktionen ein Ausgabenbudget ablehnt.

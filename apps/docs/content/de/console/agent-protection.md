---
title: Agent-Schutz
description: Bremsen Sie festgefahrene Coding-Agenten, stoppen Sie eine Sitzung und erfahren Sie von Nutzungsspitzen.
order: 5
---

Coding-Agenten laufen stundenlang selbstständig, und ein festgefahrener kann viel ausgeben, bevor jemand hinsieht. Kaeso beobachtet jede Agent-Sitzung auf Schleifen und Stillstand, lässt die Personen eines Projekts eine Sitzung sofort stoppen und meldet ihnen Nutzungsspitzen. [Limits und Budgets](limits-and-budgets.md#agent-sitzungen) begrenzen, was jede Sitzung verbrauchen darf.

## Regeln

Der **Agent-Schutz** auf der Seite **Limits** eines Projekts beobachtet jede Agent-Sitzung, also die Anfragen, die ein Client mit einer Sitzungskennung versieht, etwa Claude Code, und greift ein, wenn eine seiner Regeln auslöst:

- **Wiederholte Schritte**: Dieselben Tool-Aufrufe mit denselben Argumenten brachten Anfrage für Anfrage dieselben Ergebnisse.
- **Wiederholte Fehler**: Derselbe Fehler, den ein neuer Versuch nicht behebt, oder dieselben fehlgeschlagenen Tool-Ergebnisse, Anfrage für Anfrage.
- **Antworten ohne Neues**: leere Antworten oder dieselbe Antwort wie zuvor, jede binnen zwei Minuten nach der Anfrage davor.
- **Ausbrüche**: Weit mehr Anfragen in einer Minute als in den belebten Minuten der letzten halben Stunde derselben Sitzung.

Jede Regel ist aus, oder **Warnen** (meldet es allen, die die Benachrichtigung **Agent-Sitzungen** erhalten, und sendet das Webhook-Ereignis `agent_session.tripped`), **Bremsen** (10 Minuten lang wartet jede Anfrage der Sitzung zuerst einige Sekunden, 10, wenn Sie nichts anderes wählen) oder **Stoppen** (lehnt sie mit Status 429 ab, „Session stopped: …; start a new session.", bis jemand die Sitzung fortsetzt; das Anfrageprotokoll kennzeichnet sie als **Sitzung gestoppt**). **Empfehlung übernehmen** setzt, was Kaeso an langen Sitzungen von Coding-Agenten gemessen hat: stoppen nach 8 Wiederholungen oder 6 Fehlern in Folge, warnen nach 8 Antworten ohne Neues, bremsen bei 60 Anfragen in einer Minute, die auch das Fünffache der üblichen Minute der Sitzung sind. Das Abfragen desselben Befehls nach neuer Ausgabe, kurze Wiederholungen und ruhige Stunden lösen sie nicht aus. Anfragen ohne Sitzungskennung werden nie beobachtet, ebenso wenig die, die eine [Quelle](../sources/index.md) meldet: Sie laufen nie über Kaeso, daher kann Kaeso sie weder bremsen noch stoppen.

Das Anfrageprotokoll markiert eine Anfrage, die eine Regel auslöste, und filtert danach. Die Regeln ändern darf, wer die Limits des Projekts verwalten darf; das Audit-Log hält jede Änderung fest.

## Sitzung stoppen

**Sitzung stoppen** in der Sitzungsansicht oder bei einer laufenden Anfrage einer Sitzung, die eine App über die API gesendet hat, stoppt sie sofort: Ihre laufenden Anfragen enden, eine wartende Antwort mit Status 429 und ein Stream mit dem Fehlerereignis seines Formats, und jede spätere Anfrage der Sitzung wird mit „Session stopped: Ada stopped it; start a new session." abgelehnt. Wählen Sie, wie lange: bis jemand sie fortsetzt (höchstens 7 Tage), oder für einige Minuten, Stunden oder einen Tag. **Fortsetzen** lässt sie weiterlaufen und hebt auch den Stopp oder die Bremse einer Regel auf. Gestoppt wird jeder Schlüssel und jedes Mitglied, das die Kennung der Sitzung in diesem Projekt sendet; andere Sitzungen und Projekte laufen weiter. Das Anfrageprotokoll kennzeichnet die Anfragen, die ein Stopp beendet oder abgelehnt hat, als **Sitzung gestoppt** (Fehlerart `session_stopped`). Stoppen braucht das Recht `sessions.stop`, das die Admins eines Projekts haben, und das Audit-Log hält jeden Stopp und jede Fortsetzung fest. Die API, der MCP-Server zur Verwaltung und `kaeso session stop|resume` tun dasselbe.

Ein Stopp erreicht nur die Anfragen, die über Kaeso laufen. Eine Sitzung, deren Anfragen eine [Quelle](../sources/index.md) nur meldet, etwa wenn Claude Code Anthropic selbst aufruft, lässt sich nicht stoppen: Statt **Sitzung stoppen** sagt die Sitzungsansicht, dass Kaeso die Sitzung sieht, ihre Anfragen aber nicht über Kaeso laufen, und die API lehnt den Stopp mit 409 `session_not_carried` ab. Kaeso prüft das bei jedem Stopp neu, unter den laufenden Anfragen der Sitzung und in den letzten 30 Tagen des Anfrageprotokolls, sodass sich die Sitzung stoppen lässt, sobald ihr Agent eine Anfrage über Kaeso sendet. In einer Sitzung mit beidem beendet und verweigert der Stopp die Anfragen über Kaeso, und der Dialog sagt, dass die gemeldeten weiterlaufen. Eine frühere Sperre einer solchen Sitzung lässt sich weiterhin mit **Fortsetzen** aufheben. Eine Installation ohne Anfrageprotokolle nimmt jeden Stopp an, weil Kaeso nicht nachsehen kann.

## Nutzungsspitzen

Jede Viertelstunde vergleicht Kaeso die eben vergangene Stunde jeder Organisation, jedes Projekts, Mitglieds und Schlüssels mit dem, was sie in dieser Stunde sonst tun, und die Benachrichtigung **Nutzungsspitzen** und das Webhook-Ereignis `usage.spike` melden es allen, die dort die Limits verwalten, und dem Inhaber des Schlüssels, wenn sie weit darüber liegt:

- **Die übliche Stunde** ist der größere von zwei Medianen: derselben Stunde an jedem der sieben Tage davor, der einen Arbeitstag von einer Nacht unterscheidet, und der 24 Stunden davor, der diese Woche von den vorigen unterscheidet, oder derselben Stunde eine Woche davor, für Arbeit, die an einem Tag der Woche läuft. Ein einzelner voller Tag oder eine volle Stunde verschiebt keinen Median.
- **Eine Spitze** ist mindestens das Dreifache des Üblichen und über einer Untergrenze, um mindestens diese: 10 USD Ausgaben, 2 Millionen Token, 1.000 Anfragen oder 100 fehlgeschlagene Anfragen in einer Stunde. Ein Projekt, das von 2 auf 9 Anfragen ging, hat keine Spitze.
- **Eine Meldung pro Spitze.** Ausgaben, Token und Anfragen steigen gemeinsam und melden sich einmal, Ausgaben zuerst; fehlgeschlagene Anfragen melden sich getrennt. Solange ein Schlüssel oder Mitglied eine Spitze hat, melden sein Projekt und seine Organisation denselben Anstieg nicht. Eine Spitze, die anhält, meldet sich erst nach zwei ruhigen Stunden wieder.
- Ein Projekt oder Schlüssel, der vor weniger als einem Tag angelegt wurde, hat noch kein Übliches; sein erster voller Tag ist keine Spitze. Einer, der früher angelegt wurde und die ganze Woche ruhig war, hat eine Spitze aus dem Nichts.

Die Benachrichtigung nennt, um wie viel es mehr als üblich war, und öffnet das Anfrageprotokoll der letzten Stunde, eingegrenzt auf den Schlüssel oder das Mitglied und bei Fehlern auf fehlgeschlagene Anfragen, bei einer Spitze der Organisation ihre Nutzung. Spitzen lesen die Nutzung, die Kaeso ohnehin je Viertelstunde führt, einschließlich der Anfragen, die [Quellen](../sources/index.md) melden; Anfragen kostet das nichts. Eine Spitze warnt nur: Sie bremst und stoppt nichts.

## Nächste Schritte

- [Limits und Budgets](limits-and-budgets.md#agent-sitzungen): Ausgaben, Tool-Aufrufe und Minuten jeder Sitzung begrenzen.
- [Anfrageprotokolle](request-logs.md#einer-sitzung-folgen): Einer Sitzung folgen und sehen, welche Anfrage eine Regel auslöste.
- [Webhooks](webhooks.md): `agent_session.tripped` und `usage.spike` an Ihre eigenen Werkzeuge senden.

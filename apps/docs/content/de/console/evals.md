---
title: Evals
description: Senden Sie einen Datensatz an Modelle und Prompt-Versionen und vergleichen Sie die Antworten, bevor Sie ändern, was Apps erhalten.
order: 13
---

Ein Eval sendet jeden Eintrag eines [Datensatzes](datasets.md) an jeden Kandidaten, ein Modell mit optional einer [Prompt](prompts.md)-Version, und bewertet die Antworten. Seine Ergebnisse zeigen je Kandidat, wie viele Antworten jeden Bewerter bestanden haben, die mittlere Bewertung, die Kosten und die Dauer, und je Eintrag die Antworten aller Kandidaten nebeneinander.

Sie benötigen das Recht **Evals ansehen**, um die Evals auf der Seite **Evals** zu sehen, und **Evals ausführen**, um eines zu starten oder abzubrechen. Beide sind sensibel, da Ergebnisse Prompts und Antworten enthalten, und setzen **Datensätze ansehen** voraus; die Rollen Entwickler und Admin haben sie.

## Ein Eval starten

1. Öffnen Sie die Seite **Evals** des Projekts und wählen Sie **Eval erstellen**, oder wählen Sie bei einem Datensatz **Eval ausführen**.
2. Geben Sie einen Namen ein und wählen Sie den Datensatz.
3. Fügen Sie bis zu 8 Kandidaten hinzu. Jeder nennt ein Modell aus dem Katalog des Projekts und optional einen Prompt aus der Bibliothek mit seiner Version; ohne Version nimmt er die mit dem Label `production`, und das Eval behält diese Nummer.
4. Fügen Sie bis zu 16 Bewerter hinzu und wählen Sie, wie viele Aufrufe gleichzeitig laufen, von 1 bis 16.
5. Prüfen Sie die Schätzung und wählen Sie **Eval starten**. Ein Eval mit 1.000 oder mehr Aufrufen fragt vor dem Start noch einmal nach.

Ein Eval ruft die Modelle als Sie auf, wie der Playground: Ihr Modellzugriff, die Limits und Budgets des Projekts und Ihre eigenen sowie die Guardrails gelten. Ein mit einem API-Schlüssel gestartetes Eval braucht einen Schlüssel, der Modelle aufrufen darf, und behält auch dessen Modellzugriff, Limits und Budgets; es endet, sobald der Schlüssel deaktiviert, archiviert wird oder abläuft. Jeder Aufruf wird mit der Quelle **Eval** protokolliert und dem Projekt berechnet. Ein Projekt führt 2 Evals gleichzeitig aus; die übrigen warten als **In der Warteschlange**. Während ein Eval läuft, können sich die Einträge seines Datensatzes nicht ändern.

## Bewerter

Jeder Bewerter gibt einer Antwort eine Bewertung von 0 bis 1, und die Antwort besteht, wenn die Bewertung den Schwellenwert des Bewerters erreicht: standardmäßig 1, für einen Bewerter mit Modell 0,5.

| Bewerter | Bewertet mit 1, wenn |
| --- | --- |
| Exakte Übereinstimmung | Die Antwort ist die erwartete Antwort des Eintrags, ohne Leerraum am Rand, oder dasselbe JSON, wenn der Eintrag JSON erwartet. |
| Enthält | Die Antwort enthält die erwartete Antwort oder den Text, den Sie angeben. Groß- und Kleinschreibung zählt. |
| Regulärer Ausdruck | Das Muster passt irgendwo in der Antwort. |
| Gültiges JSON | Die Antwort ist JSON, auch in einem Markdown-Codeblock. |
| JSON-Schema | Die Antwort ist JSON, das das Schema annimmt. Verweise auf andere Dokumente werden nicht verfolgt. |
| Modell als Bewerter | Ein Modell Ihrer Wahl liest Ihre Bewertungskriterien, die Anfrage, die erwartete Antwort und die Antwort und gibt eine Bewertung von 0 bis 1 mit Begründung. |

Ein Eintrag ohne erwartete Antwort wird von der exakten Übereinstimmung und von Enthält ohne Text nicht bewertet. Die Aufrufe des bewertenden Modells werden wie die der Kandidaten protokolliert und berechnet.

## Schätzung und Limits

Die Schätzung addiert die Eingabe-Tokens jedes Eintrags, grob aus seiner Größe gezählt, und seine meisten Ausgabe-Tokens zu den Preisen jedes Modells sowie die Aufrufe des bewertenden Modells. **Mindestens** heißt, dass ein Modell keinen Preis oder kein Ausgabelimit hat, das Eval also mehr kosten kann. **Kostenlos** heißt, dass jedes Modell den Preis null hat; die Aufrufe zählen trotzdem gegen Ihre Limits.

Lehnt ein Rate-Limit einen Aufruf ab, wartet das Eval, bis es zurückgesetzt wird, und macht weiter. Scheitert ein Anbieter oder antwortet er nicht rechtzeitig, versucht das Eval den Eintrag bis zu 3 Mal. Ist ein Budget aufgebraucht, endet das Eval als **Budget aufgebraucht** und behält seine Ergebnisse.

## Ein Eval abbrechen

**Eval abbrechen** beendet das Eval sofort als **Abgebrochen**. Seine laufenden Aufrufe enden innerhalb von Sekunden, auf welchem Gateway sie auch laufen, und keine weiteren starten. Beantwortete Aufrufe behalten ihre Antworten, ihre Kosten und ihren Platz im Anfrageprotokoll; ein beendeter Aufruf steht dort mit dem Status 499. Einträge, die das Eval nicht fertig bearbeitet hat, erscheinen als **übersprungen**.

Startet ein Gateway während eines Evals neu, übernimmt ein anderes Gateway seine Einträge sofort; hält ein Gateway ohne Vorwarnung an, übernimmt ein anderes sie innerhalb einer Minute.

## Die Ergebnisse lesen

Öffnen Sie ein Eval, um seinen Status, seinen Fortschritt und das Abschneiden jedes Kandidaten zu sehen. Der Fortschritt zählt die beendeten Aufrufe sowie die gerade laufenden oder übersprungenen. Ein Eintrag, dessen Aufruf läuft, verlinkt seine Anfrage, die das Anfrageprotokoll unter den laufenden Anfragen zeigt. **Einträge** listet jeden Eintrag mit den bestandenen Bewertern jedes Kandidaten; öffnen Sie einen, um die Anfrage, die erwartete Antwort, die Antwort jedes Kandidaten mit Bewertungen und Begründungen, die Feedback-Bewertungen seiner Anfrage und einen Link zu dieser Anfrage im Anfrageprotokoll zu sehen. **Exportieren** speichert die Ergebnisse als CSV, eine Zeile je Eintrag und Kandidat.

## Nächste Schritte

- [Datensätze](datasets.md): Sammeln Sie die Einträge, die ein Eval sendet.
- [Prompts](prompts.md): Verschieben Sie `production` auf die Version mit der besten Bewertung.
- [Anfrageprotokolle](request-logs.md): Filtern Sie nach der Quelle **Eval**, um jeden Aufruf der Evals zu sehen.

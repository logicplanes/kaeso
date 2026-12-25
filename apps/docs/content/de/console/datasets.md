---
title: Datensätze
description: Sammeln Sie Testanfragen mit dem, was eine gute Antwort enthält, von Hand, aus einer JSON-Lines-Datei oder aus dem Anfrageprotokoll.
order: 12
---

Der Reiter **Datensätze** der Seite **Evals** eines Projekts bewahrt Sammlungen von Testanfragen auf. Jeder Eintrag ist eine Anfrage und optional das, was eine gute Antwort enthält. So kann ein Eval dieselben Anfragen mit Modellen und Prompt-Versionen ausführen und ihre Antworten bewerten.

Sie benötigen das Recht **Datensätze ansehen**, um den Reiter zu sehen (ohne **Evals ansehen** zeigt die Seite **Evals** nur die Datensätze), und **Datensätze verwalten**, um Datensätze zu ändern. Protokollierte Anfragen zu kopieren erfordert zusätzlich **Protokollierte Anfragen zu Datensätzen hinzufügen**, das **Prompts und Ausgaben ansehen** voraussetzt. Datensätze enthalten Prompts und Antworten, daher sind alle drei sensibel; die Rollen Entwickler und Admin haben sie, die Rolle Betrachter nicht.

## Einen Datensatz hinzufügen

Öffnen Sie die Seite **Evals** des Projekts, wechseln Sie zu **Datensätze**, wählen Sie **Datensatz erstellen**, geben Sie einen Namen und optional eine Beschreibung ein. Öffnen Sie ihn, um Einträge auf eine von drei Arten hinzuzufügen.

- **Eintrag hinzufügen** nimmt eine Nachricht, eine optionale Systemnachricht, die **Erwartete Antwort** und **Prompt-Variablen**.
- **Hochladen** nimmt eine JSON-Lines-Datei mit einem Eintrag pro Zeile. Eine Datei mit einer fehlerhaften Zeile fügt nichts hinzu und nennt die Zeile.
- **Zu Datensatz hinzufügen** auf der Seite **Anfrageprotokolle** kopiert die Anfragen, die ihre Filter zeigen, höchstens die neuesten 1.000. Dieselbe Schaltfläche im Inspektor einer Anfrage kopiert diese Anfrage; bei einer Anfrage, deren Inhalt nicht protokolliert wurde, ist sie ausgegraut.

Eine aus dem Protokoll kopierte Anfrage behält, was die App gesendet hat, im Chat-Completions-Format, und der Text ihrer Antwort wird zur erwarteten Antwort. Eine Anfrage, die einen [Prompt aus der Bibliothek](prompts.md) eingefüllt hat, behält die Werte seiner Variablen, damit ein Eval den Prompt erneut einfüllen kann. Anfragen ohne protokollierten Inhalt, Anfragen, die keinen Text erzeugen, etwa Embeddings, und Einträge über 256 KiB werden ausgelassen; die Meldung nennt, wie viele.

## Format eines Eintrags

Jede Zeile eines Uploads und eines Exports ist ein Eintrag:

```json
{"input": {"messages": [{"role": "user", "content": "Where is my parcel?"}]}, "expected": "It arrives tomorrow.", "variables": {"company": "Acme"}, "metadata": {"ticket": 4471}}
```

| Feld | Enthält |
| --- | --- |
| `input` | Den Body einer OpenAI-Chat-Completions-Anfrage ohne `model`, da jeder Kandidat eines Evals sein eigenes nennt. Tools, Bilder und Einstellungen wie `temperature` bleiben erhalten; `stream` entfällt. |
| `expected` | Was eine gute Antwort enthält: Text oder beliebiges JSON für strukturierte Antworten. Optional. |
| `variables` | Werte für die Variablen eines Prompts aus der Bibliothek, den ein Eval einfüllt, als Zeichenketten. Optional. |
| `metadata` | Alles andere, das beim Eintrag bleiben soll, bis zu 32 Schlüssel. Optional. |

Kaeso prüft jedes `input` so, wie eine Modellanfrage geprüft würde, und speichert es in einer einheitlichen Form, damit Einträge gleich aussehen, egal wie sie hinzugefügt wurden.

## Ändern, exportieren und archivieren

Öffnen Sie einen Eintrag, um zu ändern, was er erwartet und welche Variablen er hat, oder um ihn zu entfernen. **Exportieren** speichert alle Einträge als JSON Lines im Format des Uploads. **Datensatz archivieren** behält seine Einträge für die Evals, die darauf liefen, verhindert aber jede Änderung; archivierte Datensätze stehen unter **Archiviert**.

Ein Projekt hat höchstens 100 Datensätze, ein Datensatz höchstens 10.000 Einträge, und ein Upload höchstens 32 MiB. Das Audit-Log verzeichnet jede Änderung und jeden Export.

## Nächste Schritte

- [Prompts](prompts.md): Bewahren Sie die Prompts, die ein Eval vergleicht, in Versionen auf.
- [Anfrageprotokolle](request-logs.md): Finden Sie die Anfragen, die sich als Testfälle lohnen.
- [Mitglieder und Rollen](members-and-roles.md): Geben Sie Personen die Rechte, Datensätze zu sehen und zu verwalten.

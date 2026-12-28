---
title: Protokolle aufbewahren, exportieren und löschen
description: Legen Sie fest, was Protokolle aufbewahren und wie lange, behalten Sie Medien, exportieren Sie Protokolle und löschen Sie sie endgültig.
nav: Aufbewahrung und Export
order: 8
---

Legen Sie fest, was die Anfrageprotokolle eines Projekts aufbewahren und wie lange, behalten Sie die Medien in Anfragen, exportieren Sie Protokolle für Tabellen oder Datensätze, und löschen Sie sie endgültig.

## Aufbewahrung

Jede Organisation legt unter **Einstellungen** › Ihre Organisation › **Protokollierung** fest, was sie aufbewahrt und wie lange:

| Einstellung | Standard | Wirkung |
| --- | --- | --- |
| Anfrageinhalte protokollieren | An | Ob Anfragen und Antworten mit ihren Protokolleinträgen gespeichert werden |
| Medien aufbewahren | Aus | Ob protokollierte Inhalte ihre Bilder, Audios und Dateien behalten, bis 10 MiB je Anfrage |
| Aufbewahrung der Metadaten | 90 Tage | Wie lange Protokolleinträge bleiben |
| Aufbewahrung der Inhalte | 30 Tage | Wie lange Anfragen und Antworten bleiben. Nie länger als die Metadaten |

Eine kürzere Aufbewahrung löscht nach Ihrer Bestätigung sofort ältere Einträge, und die Einträge, die sie behält, laufen danach ebenfalls nach der kürzeren Aufbewahrung ab; eine längere gilt für neue. Die Installation legt die Standards für neue Organisationen fest und die längste Aufbewahrung, die eine Organisation wählen darf ([Instanzeinstellungen](instance-administration.md#installationseinstellungen-ändern)). Diese Einstellungen zu ändern, ebenso die Inhaltsprotokollierung oder das Aufbewahren von Medien der Organisation, erfordert das Recht **Protokollierung verwalten** und eine kürzliche Anmeldung.

Ein Projekt kann die Inhaltsprotokollierung für sich in seinen **Einstellungen** ausschalten, mit dem Recht **Inhaltsprotokollierung schalten**. Eine App hält den Inhalt einer einzelnen Anfrage mit dem Header `kaeso-log-content: off` heraus ([Modell-API](../api/model-api.md#inhalt-aus-dem-protokoll-halten)). Einschalten kann es sie nicht, solange die Organisation sie ausgeschaltet hat. Dasselbe Recht schaltet **Medien aufbewahren** für das Projekt, was nicht geht, solange die Organisation keine Medien aufbewahrt.

## Medien in Anfragen und Antworten

Standardmäßig bewahren Anfrageprotokolle keine Medien auf. Ein Bild, ein Audioclip, ein Video oder eine Datei in einer Anfrage oder Antwort wird als Medientyp, Größe und, bei einem Bild, mit den Abmessungen protokolliert. Die Tabs nennen es mit dem, was bekannt ist, etwa **Bild** und **PNG, 1.024 × 768, 1,2 MB, nicht aufbewahrt**. Medien in den Argumenten oder der Antwort eines Tool-Aufrufs werden genauso protokolliert. In längerem Text, etwa Markdown oder der Antwort eines Tools, weicht eine `data:`-URL einem Hinweis wie `[kaeso_media: image/png, 1258291 bytes, not_kept]`. Ein Anfragekörper, der kein JSON ist oder tiefer als 128 Ebenen verschachtelt ist, wird als eine Datei protokolliert. Base64 zählt auch dann als Datei, wenn es in Zeilen umbrochen oder nicht ganz gültig ist.

Schalten Sie **Medien aufbewahren** ein, um diese Dateien mit den Inhalten aufzubewahren: unter **Einstellungen** › Ihre Organisation › **Protokollierung** für die Organisation und in den **Einstellungen** eines Projekts für das Projekt. Beide müssen eingeschaltet sein, die Inhaltsprotokollierung ebenfalls. Kaeso bewahrt dann auf, was Apps inline senden oder hochladen, und die Bilder und Sprachausgaben, die Modelle zurückgeben.

Eine Anfrage bewahrt höchstens 10 MiB Medien auf, gezählt in der Reihenfolge der Dateien über Anfrage und Antwort hinweg. Eine Datei, die nicht mehr passt, erscheint als **zu groß zum Aufbewahren**. Eine gestreamte Bild- oder Sprachantwort wird genauso protokolliert wie eine, die im Ganzen ankommt. Kaeso bewahrt nie das Video auf, das ein Videomodell erzeugt und das die App in einer späteren Anfrage abruft, und nie das Audio einer Echtzeit-Sitzung.

Die Tabs **Anfrage** und **Antwort** zeigen ein aufbewahrtes Bild klein und nach einem Klick in einem Fenster, so groß es hineinpasst, spielen aufbewahrtes Audio und Video ab und bieten jede Datei zum Herunterladen an. Die Konsole zeichnet oder spielt nur Dateien, deren Bytes ein PNG-, JPEG-, GIF-, WebP- oder AVIF-Bild oder MP3-, WAV-, Ogg-, FLAC-, MP4- oder WebM-Audio oder -Video sind. Alles andere, etwa ein SVG, eine HTML-Seite oder ein PDF, lässt sich nur herunterladen. Medien im Web erscheinen als Link, und die Konsole ruft sie nie ab.

Bei eingeschalteter Inhaltsprotokollierung protokolliert Kaeso den Text eines Transkripts und die Antwort einer Bild- oder Sprachanfrage, mit ihren Medien aufbewahrt oder ausgelassen wie oben.

Inhalte, die protokolliert wurden, bevor Kaeso Medien ausließ, behalten die Medien, mit denen sie gespeichert wurden, bis ihre Inhaltsaufbewahrung endet. Um sie früher zu entfernen, verkürzen Sie die Aufbewahrung für **Inhalte** oder [löschen Sie die Protokolle](#protokolle-löschen) dieser Tage.

Aufbewahrte Medien zählen zum Platz unter **Speicher**, werden mit den Inhalten gelöscht, wenn deren Aufbewahrung endet, und gehören zu einem Export mit Inhalten.

## Protokolle exportieren

**Exportieren** lädt die Anfragen herunter, die zu den aktuellen Filtern passen:

| Format | Enthält |
| --- | --- |
| CSV | Metadaten, für Tabellenkalkulationen. Die Kosten stehen in `cost_usd`, in einer Organisation mit anderer Währung auch in dieser, etwa `cost_eur` ([Währungen](../concepts/currencies.md)) |
| JSON Lines | Metadaten, eine Anfrage pro Zeile |
| JSON Lines mit Inhalt | Metadaten und die gespeicherten Anfragen und Antworten |

Exportieren erfordert das Recht **Protokolle exportieren**, mit Inhalt zusätzlich **Prompts und Ausgaben ansehen**.

**Zu Datensatz hinzufügen** kopiert die Anfragen, die zu den Filtern passen, höchstens die neuesten 1.000, in einen [Datensatz](datasets.md) für Evals; dieselbe Schaltfläche im Inspektor einer Anfrage kopiert diese Anfrage. Dafür ist das Recht **Protokollierte Anfragen zu Datensätzen hinzufügen** nötig.

Unter **Tools** lädt **Exportieren** die Tool-Aufrufe herunter, die zu den Filtern dort passen, in denselben drei Formaten; mit Inhalt trägt jeder Aufruf seine gespeicherten Argumente und sein Ergebnis. Die Datei heißt `kaeso-tool-calls-…`.

In CSV setzt Kaeso jeden Textwert in doppelte Anführungszeichen. Ein `'` setzt es vor jeden Wert, der mit `=`, `+`, `-`, `@`, einem Tabulator oder einem Wagenrücklauf beginnt. Dasselbe gilt für einen Wert mit `;`, `|` oder einem Tabulator und nach einem solchen Trennzeichen, wenn eines dieser Zeichen folgt. Eine Tabellenkalkulation zeigt den Wert dann als Text, statt ihn als Formel auszuführen, an welchem Trennzeichen sie auch teilt.

## Protokolle löschen

Der Tab **Speicher** unter **Protokollierung** zeigt, wie viele Einträge die Organisation aufbewahrt und wie viel Platz sie je Projekt belegen. **Logische Größe** zählt den Inhalt jeder Anfrage so, wie er ankam; **Auf Datenträger** zählt eine lange Nachricht, die ein Gespräch in späteren Anfragen wiederholt, einmal, so wie Kaeso sie speichert, und jede Anfrage liest sich weiterhin genau so, wie sie gesendet wurde. Er und der Tab **Löschungen** erfordern das Recht **Protokollspeicher ansehen**.

1. Wählen Sie auf dem Tab **Löschungen** neben **Protokolle löschen** die Option **Löschen**.
2. Wählen Sie ganze UTC-Tage und alle Projekte oder eines.
3. Geben Sie zur Bestätigung `delete` ein.

Kaeso löscht die Protokolle dieser Tage endgültig und behält Nutzung und Kosten. Die Liste zeigt jede Löschung als **In Warteschlange** oder **Erledigt**, und höchstens 10 Löschungen warten zugleich. Sie listet auch die Löschungen, die eine kürzere Aufbewahrung startet, als **Kürzere Aufbewahrung der Metadaten** oder **Kürzere Aufbewahrung der Inhalte**. Eine Löschung, die fehlgeschlagen ist und erneut laufen wird, zeigt „Neuer Versuch:“ und den Fehler. Löschen erfordert das Recht **Protokolle löschen** und eine kürzliche Anmeldung.

## Personenbezogene Daten in Protokollen

Anfrageprotokolle enthalten oft personenbezogene Daten. Jeder Eintrag behält die IP-Adresse des Clients, den User-Agent und den Schlüssel oder das Mitglied, das die Anfrage sendete. Ist **Anfrageinhalte protokollieren** an, wie zu Beginn, behält ein Eintrag auch Anfrage und Antwort: alles, was Menschen eintippten und die App sendete, etwa Namen, E-Mail-Adressen oder Kundendaten.

Die Protokolle bleiben in den eigenen Datenbanken Ihrer Installation, und Kaeso sendet nichts davon an seine Maintainer ([Was Kaeso nach Hause sendet](../self-hosting/usage-report.md)). Wer die Installation betreibt und die Organisationen darauf entscheiden, was aufbewahrt wird, und für diese Protokolle gilt Datenschutzrecht wie die DSGVO wie für alle anderen personenbezogenen Daten, die sie aufbewahren.

So behalten Sie weniger oder antworten einer Person, die nach ihren Daten fragt:

- Schalten Sie **Anfrageinhalte protokollieren** für die Organisation oder ein Projekt aus, oder senden Sie `kaeso-log-content: off` mit einer Anfrage ([Aufbewahrung](#aufbewahrung)).
- Verkürzen Sie **Aufbewahrung der Inhalte** und **Aufbewahrung der Metadaten**, die bei 30 und 90 Tagen beginnen.
- Halten Sie E-Mail-Adressen, Telefonnummern, IBANs, Kartennummern und IP-Adressen mit eingebauten Regeln und **Im Anfrageprotokoll maskieren** aus gespeicherten Inhalten heraus ([eingebaute Regeln](guardrails.md#eingebaute-regeln)).
- Finden Sie die Anfragen einer Person auf der Seite **Anfrageprotokolle** über ihr Mitglied oder ihren Schlüssel, und [exportieren](#protokolle-exportieren) Sie sie oder [löschen](#protokolle-löschen) Sie die Tage, die sie enthalten.

## Nächste Schritte

- [Anfrageprotokolle](request-logs.md): Finden Sie eine Anfrage, beobachten Sie laufende und folgen Sie einer Coding-Sitzung.
- [Datensätze](datasets.md): Sammeln Sie protokollierte Anfragen als Testfälle für Evals.
- [Anforderungen](../self-hosting/requirements.md): Planen Sie den Speicherplatz, den Anfrageprotokolle belegen.

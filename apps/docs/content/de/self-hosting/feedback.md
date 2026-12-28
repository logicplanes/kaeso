---
title: Feedback aus der Konsole
description: Was Feedback senden überträgt, wie das Gateway es signiert, was update.kaeso.app aufbewahrt und wie Sie es ausschalten.
order: 20
---

Jede angemeldete Person kann Kaesos Entwicklern in der Konsole ein Problem oder eine Idee schicken: **Feedback senden** im Kontomenü unter ihrem Namen oder auf einem Smartphone am Ende der **Einstellungen**. Die Konsole gibt die Nachricht an Ihr Gateway, und das Gateway leitet sie an `update.kaeso.app` weiter. Nichts geht hinaus, bevor die Person **Feedback senden** drückt, und der Dialog zeigt ihr vorher den genauen Text.

## Was ein Feedback enthält

So sieht ein vollständiges Feedback aus, wie das Gateway es weiterleitet. **Was gesendet wird** im Dialog zeigt der Person diesen Text, bevor sie ihn sendet.

```json
{
  "schema": 1,
  "kind": "problem",
  "message": "The request log stays empty after I added a key.",
  "reply_to": "owner@example.com",
  "details": {
    "version": "{{version}}",
    "deploy": "compose",
    "browser": "Firefox 140",
    "system": "macOS",
    "page": "/orgs/$org/projects/$project/logs"
  }
}
```

| Feld | Werte | Was es ist |
| --- | --- | --- |
| `schema` | `1` | Das Format. |
| `kind` | `problem`, `idea`, `other` | Was die Person gewählt hat: **Problem**, **Idee** oder **Sonstiges**. |
| `message` | 1 bis 2.000 Zeichen | Was sie geschrieben hat. |
| `reply_to` | Eine E-Mail-Adresse oder `null` | Nur wenn sie **Kaeso darf mir per E-Mail antworten** ankreuzt: die Adresse des Kontos, die sie ändern kann. |
| `details` | Die fünf Werte unten oder `null` | Nur wenn sie **Technische Details anhängen** ankreuzt. |
| `details.version` | Etwa `{{version}}` | Die Kaeso-Version, die das Gateway ausführt. |
| `details.deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | Wie Kaeso läuft. |
| `details.browser` | Etwa `Firefox 140` oder `null` | Der Browser und seine Hauptversion. |
| `details.system` | `iPadOS`, `iOS`, `Android`, `ChromeOS`, `Windows`, `macOS`, `Linux` oder `null` | Das Betriebssystem. |
| `details.page` | Etwa `/orgs/$org/projects/$project/logs` | Die Konsolenseite als Route: `$org` und `$project` stehen dort, wo die IDs waren, und die Abfrage fehlt. |

Das Gateway prüft jedes Feld, bevor es etwas sendet: `version` und `deploy` müssen seine eigenen sein, und `page` muss eine Route ohne IDs sein.

## Was es nie enthält

- Logs, Schlüssel, Prompts, Antworten oder andere Inhalte von Anfragen
- Namen oder IDs von Organisationen, Projekten, Personen oder Schlüsseln und den Namen des Kontos
- Ihre Domain, öffentliche URL, Hostnamen oder IP-Adressen
- Nichts aus dem Nutzungsbericht und nichts, was ein Feedback mit ihm verknüpft

Was eine Person in die Nachricht schreibt, entscheidet sie selbst; der Dialog fragt nach dem, was passiert ist, nicht nach Daten.

## Wie es übertragen wird

Der Browser spricht nie mit `update.kaeso.app`. Er schickt das Feedback an die Platform API des Gateways, und das Gateway sendet es weiter, sodass jedes Feedback von einem Gateway kommt.

```mermaid
sequenceDiagram
    accTitle: Wie ein Feedback übertragen wird
    accDescr: Die Konsole schickt das Feedback an das Gateway. Das Gateway registriert einmal seinen Schlüssel, holt eine Aufgabe, löst sie und sendet das signierte Feedback an update.kaeso.app, das mit einer Referenz antwortet.
    participant C as Konsole
    participant G as Gateway
    participant U as update.kaeso.app
    C->>G: POST /platform/v1/me/feedback
    G->>U: Schlüssel der Installation registrieren (nur beim ersten Mal)
    G->>U: Aufgabe anfordern
    U-->>G: Aufgabe
    G->>G: Arbeitsnachweis, etwa eine Sekunde
    G->>U: Signiertes Feedback mit dem Nachweis
    U-->>G: Referenz
    G-->>C: Gesendet
```

- **Der Schlüssel der Installation.** Beim ersten Feedback erzeugt das Gateway ein Ed25519-Schlüsselpaar. Der private Schlüssel liegt in der Datenbank, verschlüsselt mit dem [Hauptschlüssel](configuration.md#hauptschlüssel) wie Provider-Schlüssel; `update.kaeso.app` bewahrt nur den öffentlichen Schlüssel auf. Allein an ihm erkennt es die Installation: Das Gateway registriert nur ihn, und nichts anderes verweist auf ihn.
- **Die Signatur.** Jede Anfrage trägt eine HTTP-Nachrichtensignatur ([RFC 9421](https://www.rfc-editor.org/rfc/rfc9421)) über Methode, Pfad und den Digest des Inhalts ([RFC 9530](https://www.rfc-editor.org/rfc/rfc9530)), mit Zeit und einer zufälligen Nonce. `update.kaeso.app` lehnt eine falsche Signatur ab, eine Zeit, die mehr als fünf Minuten abweicht, und eine Nonce, die es schon gesehen hat.
- **Der Arbeitsnachweis.** Vor jedem Feedback stellt `update.kaeso.app` eine Aufgabe, die das Gateway etwa eine Sekunde eines Kerns und 8 MiB Speicher kostet (Argon2id), gebunden an genau diesen Inhalt. Das Gateway rechnet sie außerhalb der Threads, die Anfragen beantworten, eine nach der anderen.

Kaeso ist Open Source, deshalb kann niemand beweisen, dass eine Anfrage von einem unveränderten Gateway kommt. Diese Maßnahmen machen Missbrauch stattdessen langsam und nachvollziehbar: Ein Schlüssel lässt sich sperren, jeder Schlüssel darf nur wenige Nachrichten am Tag senden, neue Schlüssel sind pro Tag begrenzt, und jede Nachricht kostet eine Sekunde Arbeit. Sie verhindern nicht, dass jemand Unsinn schreibt, und wer bereit ist, tagelang viele Installationen zu betreiben, kann trotzdem mehr senden, als er sollte; die Entwickler schalten den Kanal dann eine Weile ab.

## Grenzen

- Am Gateway: 5 Feedbacks pro Person und Stunde, 30 pro Installation und Tag. Eine Ablehnung sagt, wie lange Sie warten müssen.
- Bei `update.kaeso.app`: 10 am Tag für einen Schlüssel, der seit mindestens einem Tag registriert ist, 2 am Tag für einen neueren; eine Grenze für alle Installationen zusammen; und wenige neue Schlüssel pro Adresse und Tag, nur im Speicher gezählt.

## Ausschalten

Jede dieser Möglichkeiten blendet **Feedback senden** für alle aus:

- **In der Konsole:** Ein Instanz-Admin schaltet **Feedback aus der Konsole** unter **Einstellungen** › **Instanz** › **Updates** aus. Das Audit-Log der Instanz hält die Änderung fest.
- **In der Konfiguration:** Setzen Sie `KAESO_FEEDBACK=off` in der `.env` oder `feedback = false` in der TOML-Datei ([Konfiguration](configuration.md#updates)) und starten Sie das Gateway neu. Das hat Vorrang vor der Konsole.
- **Ohne Release-Suche:** Mit `KAESO_UPDATES_CHECK=false` spricht das Gateway mit keinem Release-Server, daher ist auch Feedback aus.
- **Mit einem Spiegel:** Zeigt `KAESO_UPDATES_RELEASES_URL` auf Ihren eigenen Spiegel, geht Feedback stattdessen an dessen `/v1/feedback`. Mit der API von GitHub dort ist es aus.

```bash
echo "KAESO_FEEDBACK=off" >> .env
docker compose up -d --wait
```

Ein ausgeschalteter [Nutzungsbericht](usage-report.md) lässt Feedback an: Jedes Feedback sendet eine Person bewusst. Hat das Gateway den Release-Server bei seiner letzten Prüfung nicht erreicht, öffnet sich der Dialog trotzdem und sagt, warum er nicht senden kann. Eine Demo-Installation bietet es nie an.

## Was Ihre Installation festhält

Das Audit-Log der Instanz hält **Feedback an Kaesos Entwickler gesendet** fest, mit wer es gesendet hat, seiner Art und ob eine Antwortadresse und Details angehängt waren; nie die Nachricht. Unter **Einstellungen** › **Instanz** › **Updates** zeigt **Ansehen, wie es gesendet wird** neben **Feedback aus der Konsole** den Fingerabdruck des Schlüssels und wann zuletzt Feedback hinausging.

## Was update.kaeso.app aufbewahrt

| Was | Wie lange |
| --- | --- |
| Jedes Feedback: seine Felder oben, wann es ankam, der Fingerabdruck des Schlüssels und ob der Schlüssel neu war | 180 Tage nach Eingang |
| Jeder Schlüssel: der öffentliche Schlüssel, wann er registriert und zuletzt genutzt wurde | 365 Tage nach der letzten Nutzung |
| Adressen, für die Grenzen pro Adresse | Nur im Speicher, nie gespeichert |

Die Entwickler lesen Feedback vertraulich und nutzen eine Antwortadresse nur, um auf dieses Feedback zu antworten. Nichts wird weitergegeben, veröffentlicht oder mit dem Nutzungsbericht verknüpft. Wie jede Anfrage steht es 14 Tage mit seiner Adresse im Zugriffslog des Servers. Kaesos [Datenschutzerklärung](https://kaeso.app/de/datenschutz#feedback) ist die verbindliche Beschreibung.

## Nächste Schritte

- [Was Kaeso nach Hause sendet](usage-report.md): Den täglichen Nutzungsbericht ansehen, der von Feedback getrennt ist.
- [Instanzverwaltung](../console/instance-administration.md#kaeso-aktualisieren): Feedback in der Konsole ausschalten.
- [Konfiguration](configuration.md#updates): Feedback, Bericht und Release-Suche in der `.env` oder der TOML-Datei einstellen.

---
title: Instanzliste und Anmeldungen
nav: Instanzliste
description: Wo kaeso Ihre Instanzen und Anmeldungen unter macOS, Linux und Windows ablegt, und das Dateiformat der Instanzliste.
order: 3
---

`kaeso` legt zwei Dinge auf Ihrem Rechner ab: die Liste Ihrer Instanzen in einer JSON-Datei und Ihre Anmeldungen im Anmeldedatenspeicher des Betriebssystems. Die Datei enthält nie ein Token, Sie können sie also lesen, kopieren und sichern.

```json
{
  "version": 1,
  "current": "01a2517e-5512-724f-8397-aa2b6f7d8076",
  "instances": [
    {
      "id": "01a2517e-5512-724f-8397-aa2b6f7d8076",
      "name": "Example",
      "url": "https://kaeso.example.com",
      "added_at": "2026-12-07T10:00:00Z",
      "last_opened_at": null
    }
  ]
}
```

## Wo die Liste liegt

Die Datei heißt `instances.json` und liegt in Kaesos Einstellungsordner:

| System | Ordner |
| --- | --- |
| macOS | `~/Library/Application Support/Kaeso` |
| Linux | `$XDG_CONFIG_HOME/kaeso`, oder `~/.config/kaeso`, wenn das nicht gesetzt oder kein absoluter Pfad ist |
| Windows | `%APPDATA%\Kaeso` |

`KAESO_CONFIG_DIR` nennt einen anderen Ordner. `kaeso instance list --json` gibt den Pfad der Datei als `file` aus. Unter macOS und Linux legt der Befehl den Ordner nur für Sie an (Modus `0700`) und die Datei nur für Sie lesbar (`0600`).

## Dateiformat

Die Datei ist ein JSON-Objekt in UTF-8.

#### `version`

Ganzzahl · erforderlich

Die Version des Formats, derzeit `1`. `kaeso` lehnt eine Datei mit höherer Version ab und bittet Sie um ein Update.

#### `current`

UUID oder `null`

Die `id` der Instanz, gegen die Befehle von `kaeso` laufen. Eine Instanz in einer App zu öffnen ändert sie nicht.

#### `instances`

Array

Ihre Instanzen in Ihrer Reihenfolge: Neue kommen ans Ende, und die App kann sie verschieben.

#### `id`

UUID · erforderlich

Die Identität der Instanz auf diesem Rechner, kleingeschrieben mit Bindestrichen. Sie ändert sich nie, und Anmeldungen werden unter ihr gespeichert.

#### `name`

Text · erforderlich

Wie Sie die Instanz nennen, 1 bis 100 Zeichen.

#### `url`

Text · erforderlich

Der Origin der Instanz: Schema, Host und, sofern nicht der Standard des Schemas, Port, ohne Pfad und ohne Schrägstrich am Ende. Zwei Einträge teilen nie einen Origin.

#### `added_at`

RFC-3339-Zeit in UTC · erforderlich

Wann die Instanz hinzugefügt wurde.

#### `last_opened_at`

RFC-3339-Zeit in UTC, oder `null`

Wann Sie sich zuletzt bei der Instanz angemeldet, sie zur aktuellen gemacht oder sie in der App geöffnet haben. Die App startet mit der neuesten.

Ein Programm behält beim Schreiben der Datei jedes Feld, das es nicht kennt, im Objekt und in jeder Instanz. So kann eine App eigene Felder neben diesen führen.

## Die Liste in der Kaeso-App

Die [Kaeso-App für Windows und Linux](../console/desktop-app-windows-linux.md#instanzen-mit-kaeso-teilen) liest und schreibt dieselbe Datei und sucht zweimal pro Sekunde nach Änderungen. Sie legt die Cookies und den Speicher jeder Instanz in einem Ordner ab, der nach der `id` benannt ist.

`kaeso instance remove` nimmt eine Instanz von der Liste, und die App löscht dann diesen Ordner: sofort, wenn sie läuft, sonst beim nächsten Start. Eine Instanz in der App zu entfernen löscht die hier für sie gespeicherte Anmeldung aus dem Anmeldedatenspeicher und aus `credentials.json`, ohne sie bei der Instanz zu beenden.

## Die Datei schreiben

Mehrere Programme können die Liste gleichzeitig ändern, daher folgt jedes denselben Schritten:

1. `instances.lock` im selben Ordner öffnen, bei Bedarf anlegen, und darauf eine exklusive, beratende Sperre nehmen: `flock` unter macOS und Linux, `LockFileEx` unter Windows.
2. `instances.json` lesen.
3. Den neuen Inhalt in eine temporäre Datei im selben Ordner schreiben und sie über `instances.json` umbenennen.
4. Die Sperre freigeben.

Ein Leser braucht keine Sperre, weil das Umbenennen die Datei auf einmal ersetzt. `kaeso` wartet bis zu 10 Sekunden auf die Sperre. Nichts löscht `instances.lock` je.

## Lokale Installationen

`kaeso up` legt jede Installation in einem eigenen Ordner ab, `local/<Name>`, neben der Liste. Der Ordner enthält, was [das Installationsskript](../self-hosting/installation.md) schreibt: `compose.yaml`, `.env` mit den Passwörtern der Installation, die Datei `master-keys` und `compose.override.yaml` mit ihrem Port. `docker.json` nennt das Docker mit ihren Daten. Die Daten der Installation liegen in Docker-Volumes des Compose-Projekts `kaeso-<Name>`.

Eine Installation ist die Instanz der Liste, deren `url` `http://localhost:<Port>` ist, mit dem Port aus der `.env` der Installation. Die Liste hat dafür kein eigenes Feld.

> [!IMPORTANT]
> Sichern Sie `master-keys` zusammen mit den Daten. Ohne die Datei liest nichts die Geheimnisse, die die Installation gespeichert hat.

## Wo Anmeldungen liegen

Eine Anmeldung besteht aus einem Zugriffstoken und einem Refresh-Token. `kaeso` erneuert das Zugriffstoken selbst und legt beide im Anmeldedatenspeicher Ihres Systems ab:

| System | Speicher |
| --- | --- |
| macOS | Schlüsselbund |
| Linux | Secret Service, etwa GNOME Keyring oder KWallet |
| Windows | Anmeldeinformationsverwaltung |

Jeder Eintrag hat den Dienst `app.kaeso.cli` und die `id` der Instanz als Konto.

Nachdem Sie ein neueres `kaeso` installiert haben, kann macOS fragen, ob es die Anmeldung nutzen darf, die ein früheres gespeichert hat. Antwortet der Speicher nicht innerhalb von zwei Sekunden, sagt `kaeso`, dass es auf ihn wartet (mit `--json` das Ereignis `waiting_for_credential_store` auf der Standardfehlerausgabe); wählen Sie **Immer erlauben**, damit nicht erneut gefragt wird. Nach zwei Minuten ohne Antwort hört es mit dem Exit-Code `1` auf und sagt, wie es weitergeht: `kaeso` erlauben, wenn das System fragt, oder die Einträge `app.kaeso.cli` löschen und sich neu anmelden, oder `KAESO_CREDENTIAL_STORE=file` nutzen.

Ist der Speicher nicht nutzbar, etwa auf einem Server ohne Secret Service, legt `kaeso` Anmeldungen in `credentials.json` neben der Liste ab, nur für Sie lesbar. `kaeso whoami` zeigt, welcher der beiden eine Anmeldung hält. `KAESO_CREDENTIAL_STORE` entscheidet:

| Wert | Anmeldungen gehen in |
| --- | --- |
| `auto` | Den Anmeldedatenspeicher, oder die Datei, wenn der Speicher nicht nutzbar ist; ein Speicher, der nicht antwortet, ist ein Fehler, aber eine Anmeldung, die er nicht rechtzeitig annimmt, kommt in die Datei |
| `keyring` | Nur den Anmeldedatenspeicher; ohne ihn scheitert der Befehl |
| `file` | Nur die Datei |

> [!IMPORTANT]
> `credentials.json` enthält Tokens im Klartext. Halten Sie die Datei aus Backups und Images heraus, die Sie teilen, und nutzen Sie in der CI lieber `KAESO_TOKEN`.

`kaeso logout` beendet die Anmeldung bei der Instanz und entfernt sie aus dem Speicher und der Datei.

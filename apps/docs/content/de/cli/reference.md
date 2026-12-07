---
title: Befehle
description: Jeder kaeso-Befehl mit seinen Optionen, die Umgebungsvariablen, die JSON-Ausgabe und die Exit-Codes.
order: 2
---

`kaeso` nimmt einen Befehl und dessen Optionen: `kaeso <Befehl> [Optionen]`. `kaeso --help` und `kaeso <Befehl> --help` geben dieselbe Referenz in Ihrem Terminal aus.

```bash
kaeso instance list --json
```

## Bei jedem Befehl

#### `--instance`, `-i`

Text · Standard: die aktuelle Instanz

Die Instanz, gegen die der Befehl läuft: ihr Name, ihre Adresse oder ihre ID. Groß- und Kleinschreibung des Namens spielt keine Rolle.

#### `--json`

Schalter

Gibt das Ergebnis als JSON auf der Standardausgabe aus und stellt nie eine Frage ([JSON-Ausgabe](#json-ausgabe)).

#### `--help`, `-h`

Schalter

Gibt die Hilfe des Befehls aus. `kaeso --version` gibt nur die Version aus; [`kaeso version`](#kaeso-version) ergänzt, woraus der Befehl gebaut wurde.

## Instanzen

#### `kaeso instance add <Adresse>`

Optionen: `--name`, `--no-use`

Prüft, ob Kaeso unter der Adresse antwortet, und fügt sie Ihrer Liste hinzu. Eine Adresse ohne Schema nutzt HTTPS; Adressen auf diesem Rechner oder im lokalen Netz nutzen HTTP. `--name` setzt den Namen, ohne Angabe einen aus der Adresse. Zwei Instanzen können nicht gleich heißen. Die neue Instanz wird zur aktuellen, außer Sie übergeben `--no-use`. Eine bereits gelistete Adresse hinzuzufügen ändert nichts.

#### `kaeso instance list`

Alias: `ls`

Listet Ihre Instanzen mit Adresse, ob Sie angemeldet sind und wann Sie jede zuletzt genutzt haben. `*` markiert die aktuelle.

#### `kaeso instance use <Instanz>`

Alias: `switch`

Macht eine Instanz zur aktuellen.

#### `kaeso instance rename <Instanz> <Name>`

Gibt einer Instanz einen anderen Namen mit höchstens 100 Zeichen.

#### `kaeso instance remove <Instanz>`

Alias: `rm` · Option: `--yes`, `-y`

Meldet Sie von einer Instanz ab und nimmt sie von Ihrer Liste. Am Terminal fragt der Befehl zuerst; `--yes` überspringt die Frage. Ohne Terminal oder mit `--json` fragt er nie.

#### `kaeso instance current`

Alias: `show`

Zeigt die Instanz, gegen die Befehle laufen.

## Anmeldung

#### `kaeso login [Instanz]`

Alias: `sign-in` · Optionen: `--device`, `--no-browser`

Meldet Sie über Ihren Browser an. Die Instanz ist eine aus Ihrer Liste oder die Adresse einer neuen, die der Befehl hinzufügt; ohne Angabe die aktuelle. Eine Instanz, die Sie nennen, wird zur aktuellen. `--no-browser` gibt die Anmeldeadresse aus, statt sie zu öffnen. `--device` zeigt einen Code, den Sie auf einem beliebigen Gerät auf der Seite `/device` der Instanz eingeben.

#### `kaeso logout`

Alias: `sign-out`

Beendet die Anmeldung bei der Instanz und entfernt sie von diesem Rechner.

#### `kaeso whoami`

Zeigt, wer bei der Instanz angemeldet ist, wo die Anmeldung liegt, und Ihre Organisationen.

## Ressourcen

#### `kaeso org list`

Alias: `ls`

Listet die Organisationen, die die Anmeldung sieht, mit Ihrer Rolle in jeder.

#### `kaeso project list`

Alias: `ls` · Optionen: `--org`, `--archived`, `--limit`

Listet die Projekte einer Organisation. `--org` nimmt den Namen oder die ID der Organisation und ist nur nötig, wenn Sie mehreren angehören. `--archived` schließt archivierte Projekte ein, und `--limit` hört nach so vielen auf.

## Der Befehl selbst

#### `kaeso version`

Zeigt die Version, den Commit und sein Datum, das System, für das der Befehl gebaut wurde, den Compiler, wo der Befehl liegt und wie er aktualisiert wird. Mit `--json` heißen die Felder `version`, `commit`, `commit_date`, `target`, `rustc`, `path`, `installed_by` und `upgrade_command`.

#### `kaeso upgrade`

Optionen: `--check`, `--to`, `--force`

Installiert das neueste Release von `kaeso` über den Befehl, den Sie ausführen, nachdem es den Download geprüft hat ([den Befehl aktualisieren](install.md#den-befehl-aktualisieren)). `--check` meldet nur, ob es ein neueres Release gibt. `--to` nennt das Release, das installiert wird, auch ein älteres, und `--force` installiert das Release erneut, wenn es schon in Gebrauch ist.

Hat ein Paket den Befehl installiert, schlägt `kaeso upgrade` mit Exit-Code 1 fehl und nennt die Aktualisierung des Pakets. Es ändert nie eine Instanz.

#### `kaeso man`

Option: `--dir`

Gibt die Handbuchseite von `kaeso` aus. `--dir` schreibt stattdessen je Befehl eine Seite in diesen Ordner, etwa `kaeso-upgrade.1`.

#### `kaeso completions <Shell>`

Shells: `bash`, `elvish`, `fish`, `powershell`, `zsh`

Gibt das Vervollständigungsskript für die Shell aus ([einrichten](install.md#das-handbuch-lesen-und-befehle-vervollständigen)).

## Umgebungsvariablen

#### `KAESO_INSTANCE`

Text

Die zu verwendende Instanz, wie `--instance`. Sind beide gesetzt, gilt die Option.

#### `KAESO_TOKEN`

Text

Ein Zugriffstoken anstelle der gespeicherten Anmeldung. Der Befehl erneuert und speichert es nie.

#### `KAESO_CREDENTIAL_STORE`

`auto`, `keyring` oder `file` · Standard: `auto`

Wo Anmeldungen liegen ([wo Anmeldungen liegen](instance-list.md#wo-anmeldungen-liegen)).

#### `KAESO_CONFIG_DIR`

Pfad

Der Ordner mit der Instanzliste, anstelle [des Ordners Ihres Systems](instance-list.md#wo-die-liste-liegt).

#### `KAESO_DOWNLOAD_URL`

URL · Standard: `https://github.com/logicplanes/kaeso/releases`

Eine Kopie von Kaesos Releases, von der `kaeso upgrade` und die Installationsprogramme herunterladen. Sie muss HTTPS verwenden.

#### `KAESO_LANG`

`en`, `de` oder `zh` · Standard: die Sprache Ihres Systems

Die Sprache von Hilfe, Meldungen und Fehlern. JSON-Schlüssel und Fehlercodes sind in jeder Sprache gleich.

#### `NO_COLOR`

Beliebiger nicht leerer Wert

Schaltet Farben aus. Der Befehl nutzt Farben nur an einem Terminal.

## JSON-Ausgabe

Mit `--json` gibt ein erfolgreicher Befehl ein JSON-Dokument auf der Standardausgabe aus; `--help` und `--version` bleiben reiner Text. Listen sind Objekte mit einem benannten Array, etwa `instances`, `organizations` oder `projects`, damit später Felder hinzukommen können.

Ein fehlgeschlagener Befehl gibt nichts auf der Standardausgabe aus und dieses Objekt auf der Standardfehlerausgabe:

```json
{
  "error": {
    "code": "sign_in_needed",
    "exit_code": 4,
    "message": "Sie sind bei Example nicht angemeldet.",
    "hint": "Melden Sie sich mit `kaeso login --instance \"Example\"` an.",
    "request_id": null
  }
}
```

`request_id` ist die Anfrage-ID der Instanz, wenn die Instanz die Anfrage abgelehnt hat. Während `kaeso login --json` wartet, gibt es eine Zeile auf der Standardfehlerausgabe aus: `{"event":"authorize_url","url":…}`, oder mit `--device` ein Ereignis `device_code` mit `user_code`, `verification_uri`, `verification_uri_complete` und `expires_in`.

## Exit-Codes

| Code | `code` im JSON | Bedeutung |
| --- | --- | --- |
| 0 | | Erledigt |
| 1 | `failed` | Aus einem anderen Grund fehlgeschlagen |
| 2 | `usage` | Falscher Befehl, falsche Option oder falscher Wert |
| 3 | `no_instance` | Keine Instanz gewählt, oder die genannte steht nicht in Ihrer Liste |
| 4 | `sign_in_needed` | Nicht angemeldet, oder die Anmeldung ist beendet |
| 5 | `permission_denied` | Die Anmeldung darf das nicht |
| 6 | `not_found` | Die Ressource gibt es nicht |
| 7 | `conflict` | Die Änderung widerspricht dem Zustand der Ressource |
| 8 | `rate_limited` | Zu viele Anfragen |
| 9 | `unreachable` | Die Instanz antwortet nicht oder ist kein Kaeso |
| 10 | `instance_error` | Die Instanz ist gescheitert |
| 11 | `cancelled` | Sie haben eine Frage verneint oder die Anmeldung abgelehnt |

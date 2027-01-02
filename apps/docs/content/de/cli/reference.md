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

#### `--events`

Schalter · braucht `--json` · für `up`, `down`, `restart`, `update`, `local servers` und `local remove`

Gibt für alles, was geschieht, eine Zeile JSON aus, für ein Programm, das den Fortschritt zeigt ([Ereignisse](#ereignisse)).

#### `--help`, `-h`

Schalter

Gibt die Hilfe des Befehls aus. `kaeso --version` gibt nur die Version aus; [`kaeso version`](#kaeso-version) ergänzt, woraus der Befehl gebaut wurde.

## Instanzen

#### `kaeso instance add <Adresse>`

Optionen: `--name`, `--no-use`

Prüft, ob Kaeso unter der Adresse antwortet, und fügt sie Ihrer Liste hinzu. Eine Adresse ohne Schema nutzt HTTPS; Adressen auf diesem Rechner oder im lokalen Netz nutzen HTTP.

`--name` setzt den Namen, ohne Angabe einen aus der Adresse. Zwei Instanzen können nicht gleich heißen. Die neue Instanz wird zur aktuellen, außer Sie übergeben `--no-use`. Die erste Instanz einer leeren Liste wird es immer. Eine bereits gelistete Adresse hinzuzufügen ändert nichts.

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

Meldet Sie über Ihren Browser an. Die Instanz ist eine aus Ihrer Liste oder die Adresse einer neuen, die der Befehl hinzufügt; ohne Angabe die aktuelle. Eine Instanz, die Sie nennen, wird zur aktuellen.

`--no-browser` gibt die Anmeldeadresse aus, statt sie zu öffnen. `--device` zeigt einen Code, den Sie auf einem beliebigen Gerät auf der Seite `/device` der Instanz eingeben.

#### `kaeso logout`

Alias: `sign-out`

Beendet die Anmeldung bei der Instanz und entfernt sie von diesem Rechner.

#### `kaeso whoami`

Zeigt, wer bei der Instanz angemeldet ist, wo die Anmeldung liegt, und Ihre Organisationen.

## Coding-Tools

#### `kaeso setup [tool…]`

Optionen: `--org`, `--project`, `--models`, `--expires`, `--repo`, `--managed`, `--dry-run`, `--undo`, `--force`, `--yes`, `--no-status-line`, `--chain-status-line`, `--no-web-search`

Bindet `claude-code`, `codex`, `opencode` und `gemini-cli`, ohne Angabe jedes auf diesem Rechner gefundene, mit je einem eigenen Schlüssel an ein Projekt an und schreibt ihre Einstellungen. Ist der Rechner bei der Instanz noch nicht angemeldet, meldet er zuerst an. `--undo` stellt die Einstellungen wieder her und archiviert die Schlüssel ([Coding-Tools anbinden](setup.md)).

#### `kaeso setup key <tool>`

Optionen: `--slot`

Gibt den Schlüssel von `claude-code` oder `codex` für das Tool aus, das diesen Befehl dafür aufruft; `--slot` nennt die Einrichtung eines Repositorys. In ein Terminal schreibt er nicht.

#### `kaeso setup headers`

Optionen: `--parent`, `--dir`

Gibt Repository und Branch des Git-Checkouts im aktuellen Ordner, in `--dir` oder mit `--parent` im Ordner des Programms, das den Befehl aufruft, als JSON-Header `kaeso-repository` und `kaeso-branch` aus; außerhalb eines Checkouts `{}`. Claude Code und das OpenCode-Plugin, das `kaeso setup` schreibt, rufen ihn auf ([Repository und Branch](setup.md#repository-und-branch)).

#### `kaeso setup status`

Optionen: `--line`, `--slot`, `--then`

Listet für jedes Tool, das `kaeso setup` auf diesem Rechner eingerichtet hat, das Budget, das dem Verbrauch am nächsten ist. `--line <tool>` gibt eine kurze Zeile für die Statuszeile des Tools aus, oder nichts, wenn kein Budget gilt; `--then` führt zuerst einen anderen Statuszeilen-Befehl aus und zeigt den Teil von Kaeso hinter dessen Ausgabe ([Budget in der Statuszeile von Claude Code](setup.md#budget-in-der-statuszeile-von-claude-code)).

## Ressourcen

Befehle für das, was eine Instanz enthält, lesen sich bei jeder Ressource gleich: `kaeso <Ressource> <Verb>`. Die meisten Ressourcen nehmen auch ihren Plural, etwa `kaeso keys list`. `kaeso <Ressource> <Verb> --help` listet jede Option eines Befehls.

```bash
kaeso key list --project "Checkout assistant"
kaeso key create deploy --expires 90
```

### Was die Befehle gemeinsam haben

#### `list`, `show`, `create`, `update`, `delete`

Aliasse: `ls` für `list`, `get` für `show`, `rm` für `delete`

Die Verben, die jede Ressource nutzt, soweit die Instanz sie hat. Eine Ressource, die archiviert statt gelöscht wird, hat `archive`. `show`, `update` und `delete` nehmen den Namen oder die ID; tragen zwei denselben Namen, verlangt der Befehl die ID.

#### `--org`, `--project`

Text · Standard: Ihre einzige Organisation, deren einziges Projekt

Die Organisation und das Projekt, in denen ein Befehl arbeitet, als Name oder ID. Sie brauchen `--org` nur, wenn Sie mehreren Organisationen angehören, und `--project` nur, wenn die Organisation mehrere Projekte hat.

#### `--limit`, `--after`

Bei Listen, die die Instanz seitenweise liefert · Standard: alles

`--limit` beendet eine Liste nach so vielen Zeilen. Bleibt etwas übrig, nennt der Befehl den Wert für `--after`, mit dem es weitergeht; mit `--json` ist es `next_cursor`.

#### `--yes`, `-y`

Schalter

Überspringt die Frage, bevor ein Befehl löscht, archiviert oder ein Geheimnis ersetzt. Ohne Terminal oder mit `--json` fragt der Befehl nie und scheitert mit Exit-Code `2`, wenn Sie `--yes` nicht übergeben.

#### `--body`

JSON-Text, `@DATEI` oder `-` für die Standardeingabe

Die Ressource als JSON, für Ressourcen mit mehr Feldern als Optionen: eigene Anbieter, Guardrails, MCP-Server, Prompt-Versionen und Evals. Die Felder sind die der [Platform API](../api/platform-api.md). Optionen, die Sie zusätzlich übergeben, gehen den gleichen Feldern im Body vor.

#### `--output`, `-o`

Pfad · bei `export`

Schreibt einen Export in eine Datei statt auf die Standardausgabe.

### Geheimnisse

Ein Befehl, der ein Geheimnis anlegt oder ersetzt, gibt es einmal aus: `key create`, `key rotate`, `source create`, `source rotate`, `guardrail secret`, `webhook create`, `webhook secret` und `shared-link create`. Mit `--json` ist das Geheimnis ein Feld des Ergebnisses. Kein anderer Befehl zeigt es noch einmal, und der Befehl schreibt es nie in eine Datei oder ein Protokoll.

`provider-key create` und `provider-key replace` lesen den Schlüssel eines Anbieters aus `--secret-file`, einer Datei oder `-` für die Standardeingabe. So erscheint der Schlüssel nie im Verlauf Ihrer Shell.

### Organisationen und Projekte

#### `kaeso org`

Verben: `list`, `show`, `update`, `delete`, `restore`, `leave`

Organisationen, denen Sie angehören. `update` setzt `--name`, `--currency` und `--limits-time-zone`. `delete` plant die Löschung der Organisation, und `restore` nimmt sie während der Frist zurück.

#### `kaeso project`

Verben: `list`, `show`, `create`, `update`, `archive`

Die Projekte einer Organisation. `list --archived` schließt archivierte Projekte ein. `update` setzt `--name` und `--retries`.

### Personen und Zugriff

#### `kaeso member`

Verben: `list`, `show`, `add`, `update`, `remove`

Mitglieder der Organisation oder mit `--project` eines Projekts. `add` nimmt ein Mitglied der Organisation in ein Projekt auf. `--role`, `--add-right` und `--remove-right` legen fest, was das Mitglied darf.

#### `kaeso invite`

Verben: `list`, `show`, `create`, `resend`, `delete`

Einladungen in die Organisation. `create` nimmt die E-Mail-Adresse und `--role`.

#### `kaeso group`

Verben: `list`, `show`, `create`, `update`, `grants`, `add`, `remove`, `delete`

Die Gruppen der Organisation, aus SCIM, Anmeldungen oder in Kaeso erstellt. `list --member` listet die Gruppen einer Person. `grants` setzt die Organisationsrolle (`--role`) und die Rollen in Projekten (`--projects`, als JSON mit einer optionalen Modellliste je Projekt), die die Gruppe gibt; es ersetzt, was sie bisher gab. `add` und `remove` ändern die Mitglieder einer in Kaeso erstellten Gruppe; die anderen setzen SCIM und Anmeldungen. [Wie Gruppen funktionieren](../console/groups.md)

#### `kaeso role`

Verben: `list`, `show`, `create`, `update`, `delete`

Eingebaute und eigene Rollen. `create` nimmt `--scope`, `org` oder `project`, und die `--rights` der Rolle.

Die CLI meldet sich als Agent an. Agenten können `tools.use` auch dann nicht vergeben, wenn Ihnen die Organisation gehört. [Verwalten Sie Rollen mit diesem Recht in der Konsole](../console/members-and-roles.md#eigene-rolle-erstellen).

#### `kaeso key`

Verben: `list`, `show`, `create`, `rename`, `rotate`, `networks`, `enable`, `disable`, `archive`

Die API-Schlüssel eines Projekts. `list --mine` listet Ihre Schlüssel in jedem Projekt, und `archive --mine` archiviert einen davon ohne das Recht, die Schlüssel des Projekts zu verwalten. `create --service-account` macht den Schlüssel zu dem eines Dienstkontos. `--expires` beendet einen neuen Schlüssel nach 1, 7, 30 oder 90 Tagen oder mit dem Beginn eines Tages wie `2027-03-31` in der Zeitzone der Instanz; ohne die Option läuft er nie ab, was die Organisation oder das Projekt verbieten kann. `rotate` ersetzt einen Schlüssel, und mit `--grace-hours` funktioniert der alte so lange weiter.

#### `kaeso service-account`

Verben: `list`, `show`, `create`, `update`, `archive`

Die Dienstkonten eines Projekts. `archive` archiviert auch die Schlüssel des Kontos.

#### `kaeso platform-key`

Verben: `list`, `show`, `enable`, `disable`, `archive`

Die Plattform-Schlüssel der Organisation für die Platform API.

### Anbieter und Modelle

#### `kaeso provider`

Verben: `list`, `custom list`, `custom show`, `custom create`, `custom update`, `custom delete`

Die Anbieter, die Kaeso kennt, und unter `custom` die eigenen Anbieter der Organisation, die `create` und `update` als `--body` nehmen.

#### `kaeso provider-key`

Verben: `list`, `show`, `create`, `update`, `replace`, `check`, `default`, `assign`, `delete`

Die Anbieter-Schlüssel, die eine Organisation speichert. `check` fragt den Anbieter, ob der Schlüssel funktioniert, `default` macht ihn zum Standard des Anbieters, und `assign` nennt die Projekte, die ihn nutzen.

#### `kaeso model`

Verben: `list`, `show`, `add`, `update`, `search`, `check`, `delete`

Der Modellkatalog eines Projekts. `search` findet Modelle, die das Projekt hinzufügen könnte, und `add` nimmt eines mit `--provider` auf. `check` fragt die Anbieter, welche Modelle sie noch anbieten.

#### `kaeso alias`

Verben: `list`, `show`, `create`, `update`, `delete`

Die Aliasse eines Projekts. `--model` sendet jede Anfrage an ein Modell; `--route` nimmt eine ganze [Alias-Route](../concepts/alias-routes.md) als JSON.

#### `kaeso limit`

Verben: `list`, `show`, `create`, `update`, `delete`

Limits und Budgets der Organisation oder mit `--project` eines Projekts. `create` nimmt `--kind`, `--amount` und `--period`; `--hard` lehnt Anfragen über dem Limit ab, und `--alert-at` setzt die Prozentwerte, bei denen benachrichtigt wird. Ohne `--project` zählt `--group` die Mitglieder einer Gruppe, zusammen oder mit `--each-member true` jedes für sich. `list` und `show` nennen die Gruppe, für die ein solches Limit gilt, als `Gruppe Engineers` oder `jedes Mitglied von Engineers`; eine Anmeldung, die die Gruppen der Organisation nicht sehen darf, bekommt die ID der Gruppe.

#### `kaeso agent-protection`

Verben: `show`, `update`

Mit `--project`, wie das Projekt seine Agent-Sitzungen vor Schleifen, wiederholten Fehlern, Stillstand und Ausbrüchen schützt. `update` ändert nur, was es nennt: `--repeats`, `--errors`, `--stalls` und `--bursts` nehmen `off`, `alert`, `slow` oder `stop`, `--repeats-after` und ähnliche, nach wie vielen in Folge eine Regel auslöst, und `--recommended` geht von Kaesos Empfehlung aus ([Agent-Schutz](../console/agent-protection.md)).

#### `kaeso session`

Verben: `list`, `stop`, `resume`

Mit `--project` zeigt `list` die Agent-Sitzungen, die gerade gestoppt oder gebremst sind. `stop <session>` stoppt eine Sitzung über die Kennung, die ihr Client sendet, etwa die von Claude Code: Ihre laufenden Anfragen enden, und spätere werden abgelehnt, bis `--minutes` vergangen sind oder `resume <session>` sie weiterlaufen lässt. Dafür braucht es das Recht `sessions.stop`.

#### `kaeso price`

Verben: `list`, `history`, `set`, `unset`, `cancel`

Die Preise, die ein Projekt für seine Modelle zahlt ([Projektpreise](../concepts/currencies.md#projektpreise)). `set` nimmt den Anbieter, `--model`, Preise wie `--input` und `--output` pro Million Token und `--search` pro Websuche in `--currency`, `--percent` des Preises von KPMR für die nicht angegebenen Preise, oder ohne `--model` für jedes Modell des Anbieters, und `--starts` für einen späteren Beginn; `--body` fügt Preise für lange Prompts und andere Einheiten als JSON hinzu, etwa `{"prices":{"price_tiers":[…]}}`. Ein neuer Preis ersetzt den geltenden ganz, nennen Sie also jeden Preis, der bleiben soll. `unset` beendet einen Preis, und `cancel` zieht einen geplanten zurück, bevor er beginnt.

### Nutzung und Protokolle

#### `kaeso usage`

Verben: `today`, `show`, `split`, `timeline`

Anfragen, Tokens und Kosten der Organisation oder mit `--project` eines Projekts. `--from` und `--to` setzen den Zeitraum, als Tage wie `2026-01-31`, `today` oder `yesterday` in der Zeitzone der Instanz, und `--by` die Gruppierung. Kosten tragen ihre Währung. Wo eine Option eine Zeit nimmt, wie bei `kaeso request` und `kaeso audit`, nimmt sie auch einen Tag; ein Tag bei `--to` schließt diesen Tag ein. `today` zeigt heute neben einem üblichen Tag, wo der Monat enden wird und wie viel auf jemanden wartet. `split` führt die `--top` größten Gruppen von `--by` und alle anderen auf, jede mit ihrer Änderung zum Zeitraum davor; `--top-by` legt fest, was eine Gruppe groß macht.

#### `kaeso request`

Verben: `list`, `show`, `follow`, `export`, `errors`

Die protokollierten Anfragen eines Projekts. `list`, `follow` und `export` teilen ihre Filter, etwa `--status`, `--failed`, `--model`, `--key` und `--min-cost`. `follow` gibt jede Anfrage aus, wenn sie beginnt und endet, bis Sie Strg+C drücken; mit `--json` gibt es ein JSON-Ereignis je Zeile aus. `export` schreibt NDJSON, und `errors` gruppiert fehlgeschlagene Anfragen nach Ursache.

#### `kaeso audit`

Verben: `list`, `show`, `export`

Audit-Ereignisse der Organisation oder mit `--project` eines Projekts. `--actor`, `--action`, `--target`, `--from` und `--to` filtern sie; `--actor` nimmt die E-Mail-Adresse eines Mitglieds oder die ID eines Benutzers oder Schlüssels. Tabellen nennen Mitglieder mit E-Mail-Adresse und Agenten mit Namen. `export` schreibt NDJSON.

### Mehr von einem Projekt

#### `kaeso prompt`

Verben: `list`, `show`, `create`, `update`, `archive`, `versions`, `publish`

Die Prompt-Bibliothek des Projekts. `publish` fügt eine Version hinzu, angegeben als `--body`.

#### `kaeso dataset`

Verben: `list`, `show`, `create`, `update`, `archive`, `items`, `export`

Die Datensätze des Projekts. `export` schreibt JSON Lines, einen Eintrag je Zeile.

#### `kaeso eval`

Verben: `list`, `show`, `start`, `cancel`, `export`

Die Evals des Projekts. `start` nimmt das Eval als `--body`, und `export` schreibt die Ergebnisse als CSV.

#### `kaeso source`

Verben: `list`, `show`, `create`, `update`, `rotate`, `archive`

Die Quellen des Projekts für Anfragen aus anderen Werkzeugen. `create` nimmt `--kind`.

### Mehr von einer Organisation

#### `kaeso guardrail`

Verben: `list`, `show`, `create`, `update`, `secret`, `delete`

Die Guardrails der Organisation, angegeben als `--body`. `secret` gibt einem Guardrail ein neues Signaturgeheimnis.

#### `kaeso mcp-server`

Verben: `list`, `show`, `create`, `update`, `refresh`, `tools`, `delete`

Die MCP-Server der Organisation, angegeben als `--body`. `refresh` liest die Tools eines Servers neu ein, und `tools` listet sie.

#### `kaeso webhook`

Verben: `list`, `show`, `create`, `update`, `test`, `secret`, `deliveries`, `delete`

Die Webhooks der Organisation. `list`, `show` und `deliveries` funktionieren mit einer Anmeldung, die Webhooks sehen darf; die anderen brauchen einen Plattform-Schlüssel ([nur in der Konsole](#nur-in-der-konsole)). `create` nimmt `--url` und `--events`; `kaeso webhook create --help` nennt jedes Ereignis. `test` sendet ein Testereignis, und `deliveries` listet, was zuletzt gesendet wurde.

#### `kaeso shared-link`

Verben: `list`, `create`, `update`, `delete`

Links, die Nutzung mit Personen außerhalb der Organisation teilen. `create` nimmt `--kind` und gibt den Link einmal aus; um seine Adresse erneut zu kopieren, öffnen Sie **Geteilte Links** in der Konsole. `update` nimmt `--title`, `--audience` und `--show-costs` oder jedes andere Feld mit `--body` und behält die Adresse.

#### `kaeso security`

Verben: `show`, `require-2fa`, `key-lifetime`

Die Sicherheitseinstellungen der Organisation. `require-2fa` nimmt `true` oder `false`, und `key-lifetime` die Höchstzahl an Tagen, die ein neuer API-Schlüssel gelten darf.

#### `kaeso scim`

Verb: `show`

Wie es um die SCIM-Bereitstellung steht.

### Die Instanz

Diese Befehle brauchen einen Instanz-Admin, dessen Anmeldung die Rechte der Instanz erhalten hat.

#### `kaeso system show`

Zeigt die Version der Instanz und den Zustand ihrer Teile.

#### `kaeso system settings`

Verben: `show`, `update`

Die Einstellungen der Instanz: wer Konten und Organisationen anlegen darf, die erlaubten Domains, die Zeitzone, wie lange Protokolle aufbewahrt werden, das Löschen von Organisationen und geteilte Links.

#### `kaeso system user`

Verben: `list`, `show`, `deactivate`, `reactivate`

Die Benutzer der Instanz. `list` nimmt `--search` und `--state`.

#### `kaeso system org`

Verben: `list`, `show`, `create`, `rename`, `delete`, `restore`

Jede Organisation der Instanz. `create --owner` legt eine für jemand anderen an.

#### `kaeso system audit`

Optionen: `--actor`, `--action`, `--from`, `--to`, `--limit`, `--after`

Listet die Audit-Ereignisse der Instanz, die neuesten zuerst.

### Jeder Endpunkt

#### `kaeso api <Methode> <Pfad>`

Optionen: `--query`, `-q` · `--body` · `--output`, `-o`

Ruft jeden Endpunkt der [Platform API](../api/platform-api.md) auf, angemeldet als Sie. Die Methode ist `get`, `post`, `put`, `patch` oder `delete`, und der Pfad ist der Teil nach `/platform/v1/`. `--query NAME=WERT` fügt einen Abfrageparameter hinzu und lässt sich wiederholen. Der Befehl gibt eine JSON-Antwort so aus, wie sie kam, und jede andere Antwort unverändert.

```bash
kaeso api get orgs/org_01hw/rights
```

### Nur in der Konsole

Eine Anmeldung des Befehls ist ein Agent Ihres Kontos, und eine Instanz lehnt Agenten für einige Dinge ab. Erledigen Sie diese in der Konsole:

- Das Anlegen einer eigenen Organisation.
- Das Anlegen oder Rotieren eines Plattform-Schlüssels.
- Ihre eigenen Sitzungen und Agenten.
- Single Sign-on und erlaubte Netze einer Organisation.
- Das SCIM-Token.
- Das Ernennen von Instanz-Admins und das Löschen von Benutzern der Instanz.
- Das Hinzufügen, Ändern, Testen und Löschen von Webhooks und das Ersetzen ihres Signaturgeheimnisses, unter **Einstellungen** › Ihre Organisation › **Webhooks**.
- Das Hinzufügen eines Anbieter-Schlüssels, der sich als die eigene AWS-Identität des Gateways anmeldet, und das Ersetzen seines Geheimnisses, unter **Anbieter**.
- Das Vergeben der Organisationsrolle Admin und das Ändern von Mitgliedern, Dienstkonten oder Rollen mit einem Recht, das kein Agent bekommt, etwa `tools.use` der eingebauten Projektrollen ([Rechte](../concepts/rights.md#nie-für-agenten)).

Webhooks nehmen auch einen [Plattform-Schlüssel](../api/platform-api.md#authentifizierung) an: Setzen Sie `KAESO_TOKEN` darauf und geben Sie mit `--org` die ID der Organisation an. Ohne ihn fragen `kaeso webhook create`, `update`, `test`, `secret` und `delete` die Instanz gar nicht erst; sie nennen die Seite der Konsole und enden mit `5`.

## Lokale Installationen

Diese Befehle brauchen Docker ([Kaeso auf Ihrem Rechner betreiben](local.md)). Alle außer `kaeso up` und `kaeso local` wirken auf die Installation, die `--instance` nennt, sonst auf die der aktuellen Instanz oder auf die einzige.

#### `kaeso up [Name]`

Optionen: `--port`, `--version`, `--no-open`, `--no-use`, `--no-updater`, `--local-servers`

Startet die Installation mit diesem Namen, ohne Angabe `local`, und vorher Docker, wenn es nicht läuft. Der Befehl startet auch, was fehlt, und räumt zuvor Container auf, die ein Update zurückgelassen hat: Er entfernt einen, dessen Dienst einen weiteren hat, und gibt dem einzigen seinen Namen zurück. Die Daten bleiben. Ist ein Update abgebrochen, nachdem ein neueres Release als das in der `compose.yaml` die Datenbanken umgestellt hatte, macht er mit diesem Release weiter, denn ein älteres läuft nicht darauf. Legen Sie eine ältere `compose.yaml` zurück, während ein neueres Release läuft, startet der Befehl das ältere, sofern keine Migration dazwischenliegt. Beim ersten Mal installiert der Befehl Kaeso zuerst, fügt es Ihrer Liste hinzu, macht es zur aktuellen Instanz und öffnet den Einrichtungslink. `--port` setzt den Port, ohne Angabe den ersten freien ab 8080, und `--version` das Release, ohne Angabe das neueste stabile. `--no-open` gibt den Einrichtungslink nur aus, `--no-use` behält die aktuelle Instanz bei, außer Ihre Liste war leer, und `--no-updater` lässt den Updater weg. `--local-servers` lässt die neue Installation [Server auf Ihrem Computer erreichen](local.md#server-auf-ihrem-computer-erreichen); ohne die Option fragt der Befehl in einem Terminal und lässt es sonst aus.

#### `kaeso down`

Hält die Installation an und behält ihre Daten.

#### `kaeso restart [Dienst…]`

Startet die Installation neu oder nur die genannten Dienste, etwa `gateway`, und vorher Docker, wenn es nicht läuft. Macht die Installation wie bei `kaeso up` mit einem neueren Release weiter, wechseln alle Dienste auf dieses Release.

#### `kaeso status`

Zeigt, ob die Installation läuft, ihre Adresse, ihre Version, ihren Ordner und den Zustand jedes Dienstes: den schlechtesten, wenn ein Dienst mehrere Container hat, und `missing` in JSON, wenn er keinen hat. Läuft die Installation, ist aber gestört, gibt der Befehl dasselbe aus und endet mit dem Exit-Code 10, damit ein Skript es erkennt. Eine angehaltene oder startende Installation endet mit 0; mit `--json` unterscheidet sie `state`. `left_over` nennt Container, die ein Update zurückgelassen hat, und `installing` das Release, das der Updater installiert, solange die Installation nicht vollständig ist. `local_servers` ist `on`, `off` oder, wenn die `compose.override.yaml` von Hand geändert wurde, `by_hand`.

#### `kaeso logs [Dienst…]`

Optionen: `--follow`, `-f` · `--tail` · `--since` · `--timestamps`, `-t`

Gibt aus, was die Dienste protokolliert haben, ohne Angabe die letzten 100 Zeilen jedes Dienstes. `--follow` gibt laufend weiter aus, `--tail` setzt die Zeilenzahl, und `--since` nimmt eine Dauer wie `10m` oder einen Zeitstempel. Mit `--json` ist jede Zeile ein Objekt mit `service` und `line`. Nach `kaeso down` oder für einen Dienst ohne Container gibt es keine Protokolle, und der Befehl endet mit dem Exit-Code 1.

#### `kaeso update`

Optionen: `--version` · `--yes`, `-y`

Aktualisiert die Installation auf das neueste stabile Release oder auf das mit `--version` genannte und startet vorher Docker, wenn es nicht läuft. Der Befehl wechselt nie auf ein früheres Release. `--yes` stimmt einem Release zu, dessen Hinweise Schritte von Hand nennen; ohne die Option und ohne Terminal oder mit `--json` endet ein solches Update mit dem Exit-Code 11.

#### `kaeso admin <Befehl…>`

Führt einen Befehl des Programms `kaeso-instance` der Installation aus und reicht dessen Argumente unverändert weiter; Optionen von `kaeso` stehen deshalb vor `admin`. Mit `--json` enthält das Ergebnis `exit_code`, `stdout` und `stderr`.

#### `kaeso local list`

Alias: `ls`

Listet die Installationen auf diesem Rechner mit Zustand, Adresse und Version auf. `*` markiert die Installation der aktuellen Instanz.

Mit `--json` nennt `update` das neueste stabile Release, wenn es neuer ist als das installierte. Der Befehl sieht höchstens alle sechs Stunden auf GitHub nach, nach fünf Minuten erneut, wenn GitHub nicht geantwortet hat. Er wartet darauf nie länger als zwei Sekunden. `local_servers` ist, was [`kaeso local servers`](#kaeso-local-servers-onoff) zeigt, oder `null` vor dem ersten Start, der es entscheidet.

#### `kaeso local check`

Zeigt, welches Docker auf diesem Rechner ist, ob Kaeso darin laufen kann und welcher Port ab 8080 als erster frei ist. Der Befehl startet nichts, antwortet innerhalb von zwei Sekunden und endet auch dann mit 0, wenn Kaeso nicht laufen kann. Mit `--json` enthält `docker` die Felder `state` (`running`, `stopped`, `missing` oder `not_allowed`), `engine`, `version`, `compose`, `memory` und `free`. `found` listet die Docker-Engines dieses Rechners auf, und `problems` enthält zu jedem Problem [`reason`](#ereignisse), `message` und `hint`. `local_servers` sagt, welche [Server auf Ihrem Computer](local.md#server-auf-ihrem-computer-erreichen) eine neue Installation erreichen dürfte: `all`, `open` für solche, die nicht nur auf `127.0.0.1` lauschen, oder `null` in einem [Rootless-Docker](local.md#rootless-docker), dessen eigene Einstellungen es zuerst erlauben müssen.

#### `kaeso local servers [on|off]`

Lässt die eigenen Anbieter und MCP-Server der Installation jeden Server auf Ihrem Computer erreichen oder beendet das, und startet das Gateway neu, wenn die Installation läuft ([Server auf Ihrem Computer erreichen](local.md#server-auf-ihrem-computer-erreichen)). Ohne `on` oder `off` zeigt der Befehl, was eingestellt ist. Mit `--json` ist `local_servers` `on`, `off` oder `by_hand`, `host` der Name für Adressen und `address` die eine erlaubte Adresse.

#### `kaeso local remove [Name]`

Alias: `rm` · Option: `--yes`, `-y`

Löscht eine Installation mit all ihren Daten und nimmt sie von Ihrer Liste. In einem Terminal bittet der Befehl Sie, den Namen der Installation einzugeben; `--yes` überspringt die Frage. Ohne Terminal oder mit `--json` löscht er nur mit `--yes`. Mit `--yes` zählt nur der eigene Name der Installation, nicht der einer Instanz Ihrer Liste.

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

Ein Zugriffstoken anstelle der gespeicherten Anmeldung oder ein Plattform-Schlüssel, der die ID der Organisation in `--org` braucht. Der Befehl erneuert und speichert es nie.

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

`request_id` ist die Anfrage-ID der Instanz, wenn die Instanz die Anfrage abgelehnt hat. `kaeso setup` und `kaeso setup --undo` richten jedes Tool für sich ein oder machen es für sich rückgängig: Scheitern einige Tools, enthält die Standardausgabe trotzdem das Ergebnis jedes Tools und die Standardfehlerausgabe den Fehler, der den Exit-Code bestimmt ([wenn sich die Einstellungen eines Tools nicht ändern lassen](setup.md#wenn-sich-die-einstellungen-eines-tools-nicht-ändern-lassen)). Während `kaeso login --json` wartet, gibt es eine Zeile auf der Standardfehlerausgabe aus: `{"event":"authorize_url","url":…}`, oder mit `--device` ein Ereignis `device_code` mit `user_code`, `verification_uri`, `verification_uri_complete` und `expires_in`. `kaeso up --json` und `kaeso update --json` geben auf dieselbe Weise die Ereignisse `installing`, `pulling`, `starting` und `updating` aus sowie `starting_docker` mit `engine`, bevor sie Docker starten. Ein Befehl, der auf den Updater der Installation wartet, gibt bei jedem Schritt `waiting_for_updater` mit `version` und `step` aus, `removing_left_over` mit `containers`, bevor er entfernt, was ein Update zurückgelassen hat, und `update_set_aside`, wenn er ein Update verwirft, an dem nichts mehr arbeitet ([eine lokale Installation aktualisieren](local.md#aktualisieren)). Jeder Befehl gibt `{"event":"waiting_for_credential_store"}` aus, wenn der Anmeldedatenspeicher des Systems länger als zwei Sekunden für eine Antwort braucht ([wo Anmeldungen liegen](instance-list.md#wo-anmeldungen-liegen)).

### Ereignisse

`--events` ist für Programme, die zeigen, was `kaeso up`, `down`, `restart`, `update`, `local servers` oder `local remove` tut. Damit geht alles auf die Standardausgabe, ein JSON-Objekt je Zeile:

```bash
kaeso --json --events up
```

```json
{"event":"hello","protocol":1,"version":"{{version}}","steps":["docker","release","images","databases","gateway","answer"]}
{"event":"step","step":"images","state":"running","done":734003200,"total":1610612736,"unit":"bytes"}
{"event":"step","step":"images","state":"done"}
{"event":"note","reason":"memory_low","message":"…","hint":"…","details":{"memory":2000000000}}
{"event":"done","data":{"name":"local","state":"running"}}
```

- **`hello`** kommt zuerst und nennt die erwarteten Schritte. Ein nicht genannter kann trotzdem kommen, und ein nicht nötiger bleibt aus.
- **`step`** sagt, wann ein Schritt läuft und wann er fertig ist. Scheitert der Befehl, ist der Schritt gescheitert, der noch läuft. Während Images herunterladen, zählen `done` und `total` Bytes, wenn Docker jede Größe kennt, sonst Images.
- **`note`** nennt etwas Wissenswertes, das den Befehl nicht aufhält.
- **`done`** oder **`failed`** kommt zuletzt. `data` ist, was `--json` ohne `--events` ausgibt, und `error` das Objekt von oben mit `reason` und `details`.

Übergehen Sie Ereignisse, Schritte, Gründe und Felder, die Sie nicht kennen; spätere Versionen fügen welche hinzu. Nennen Sie eine Installation bei ihrem eigenen Namen: Mit `--events` zählt der Name einer Instanz Ihrer Liste nicht. Nur `data` enthält den Einrichtungslink, und keine Zeile ein Passwort oder einen Schlüssel. `kaeso up` gibt bei jedem Start einen neuen Link aus, bis es den ersten Benutzer gibt.

Die Schritte sind `docker`, `release`, `images`, `settings`, `databases`, `gateway` und `answer`, in dieser Reihenfolge. `kaeso down` hat `stop` und `kaeso local remove` hat `delete`.

> [!IMPORTANT]
> Lassen Sie die Standardeingabe des Befehls offen, solange er läuft. Wird sie geschlossen, bricht er ab, wie bei Strg+C und SIGTERM. Die Installation bleibt ganz. Ein abgebrochenes `kaeso up` macht dort weiter, und ein Update, das vor dem Start des neuen Release abbricht, ändert nichts.

`reason` ist ein fester Name oder `null`, wenn nur die Meldung sagt, was geschehen ist. Diese betreffen Docker:

| `reason` | Bedeutung | `details` |
| --- | --- | --- |
| `docker_missing` | Docker ist nicht installiert | |
| `docker_stopped` | Docker läuft nicht oder antwortet nicht | `engine`, wenn der Befehl eines gestartet hat |
| `docker_not_allowed` | Ihr Konto darf Docker nicht verwenden | |
| `docker_old` | Docker Engine ist älter als 28 | `version` |
| `other_docker` | Die Daten der Installation liegen in einem anderen Docker | `answers`, `holds` |
| `windows_containers` | Docker führt Windows-Container statt Linux-Container aus | |
| `compose_missing` | Docker Compose ist nicht installiert | |
| `compose_old` | Docker Compose ist älter als 2.24 | `version` |
| `architecture` | Für diesen Rechner gibt es keine Images von Kaeso | |
| `memory_low` | Docker hat weniger als 4 GB Arbeitsspeicher | `memory` |
| `disk_full` | Auf Dockers Datenträger ist zu wenig Platz | `needed`, `free` |

Bei `other_docker` ist `answers` das Docker, das jetzt antwortet, und `holds` das mit den Daten, jeweils mit `engine` und `context`. `holds` ist `null`, wenn es nicht bekannt ist.

Diese betreffen die Installation:

| `reason` | Bedeutung | `details` |
| --- | --- | --- |
| `name_invalid` | So kann eine Installation nicht heißen | |
| `port_taken` | Etwas anderes belegt den Port | `port` |
| `release_unreachable` | Das Release ließ sich nicht herunterladen | |
| `release_unknown` | Dieses Release gibt es nicht | `version` |
| `image_unreachable` | Die Images ließen sich nicht herunterladen | |
| `did_not_start` | Ein Dienst wurde nicht gesund | `service` |
| `no_answer` | Die Dienste laufen, aber Kaeso antwortet nicht | `url` |
| `steps_by_hand` | Das Release verlangt Handarbeit | `version`, `notes` |
| `never_back` | Die Installation ist auf einem neueren Release | `installed`, `version` |
| `update_running` | Der Updater installiert gerade ein Release | `version`, `step` |
| `local_servers_unreachable` | Die Container dieses Dockers können diesen Computer nicht erreichen | |
| `local_servers_not_in_effect` | Die Wahl ist gespeichert, aber das Gateway läuft womöglich noch mit der vorherigen | |
| `cancelled` | Der Befehl wurde abgebrochen | |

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

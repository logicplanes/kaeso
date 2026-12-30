---
title: Coding-Tools anbinden
nav: Coding-Tools
description: Claude Code, Codex, OpenCode und Gemini CLI mit einem Befehl auf Kaeso ausrichten, jedes mit eigenem Schlüssel, und wieder zurücksetzen.
order: 2
---

`kaeso setup` bindet die Coding-Tools auf Ihrem Rechner an ein Projekt in Kaeso an. Der Befehl meldet Sie an, gibt jedem Tool einen eigenen Schlüssel und schreibt die Einstellungen des Tools so, wie das Tool sie dokumentiert. Die Seite **API-Schlüssel** der Konsole zeigt den Befehl für ihr Projekt unter **Coding-Tool anbinden**.

```bash
kaeso setup --instance kaeso.example.com --org org_01jx7n4t2b8k5m3c9q6w0d1f4h --project proj_01jx7n4w8q2c9v5d3h6k1m0r7t
```

## Voraussetzungen

- Der Befehl `kaeso` auf diesem Computer. Er wird [mit einer Zeile installiert](install.md), ohne Server und ohne Docker.
- Die Rechte, im Projekt eigene Schlüssel anzulegen und Anfragen zu senden (`keys.own.create` und `api.request`), auch in der Anmeldung, die Sie für `kaeso login` freigeben.
- Eines der Tools: Claude Code, Codex, OpenCode oder Gemini CLI.

## Tools anbinden

1. Rufen Sie `kaeso setup` mit der Instanz und dem Projekt auf. Ohne `--org` und `--project` wählen Sie beide im Terminal aus einer Liste; gibt es nur eine Organisation oder nur ein Projekt, nimmt der Befehl dieses.
2. Ist dieser Rechner noch nicht angemeldet, öffnet sich Ihr Browser zur Anmeldung.
3. Der Befehl findet die Tools auf Ihrem Rechner an ihrem Befehl oder ihrem Einstellungsordner und fragt im Terminal, wenn er mehr als eines findet, welche er einrichten soll (Eingabe für alle). Er legt für jedes einen Schlüssel an, schreibt ihre Einstellungen und nennt die geänderten Dateien.
4. Er prüft den Schlüssel jedes Tools mit einer Anfrage im Format des Tools, so wie das Tool nach seinen Modellen fragt, und sagt, wie viele Modelle der Schlüssel aufrufen kann oder warum die Anfrage abgelehnt wurde.
5. Starten Sie das Tool. Seine Anfragen laufen jetzt über Kaeso.

Um nur einige Tools anzubinden, nennen Sie sie: `kaeso setup claude-code codex`. Der Befehl nimmt `claude-code`, `codex`, `opencode` und `gemini-cli`. `--yes` fragt nichts: Der Befehl richtet jedes gefundene Tool ein, behält eine vorhandene Statuszeile, sofern Sie nicht `--chain-status-line` angeben, und braucht `--org` und `--project`, wenn es mehr als eines zur Auswahl gibt. Ohne Terminal oder mit `--json` fragt der Befehl ebenfalls nie.

`kaeso setup` erneut aufzurufen ist sicher. Ein Tool, dessen Schlüssel noch Ihr eigener aktiver Schlüssel des Projekts ist, jedes Modell der Einstellungen aufrufen kann und noch antwortet, behält ihn, und wenn seine Einstellungen schon enthalten, was der Befehl schreiben würde, ändert sich nichts, und die Zeile des Tools sagt das. `--models` oder `--expires`, ein Schlüssel, der archiviert ist, innerhalb einer Woche abläuft oder den die Instanz ablehnt, ein anderes Projekt oder eine andere auf dem Rechner angemeldete Person ergeben einen neuen Schlüssel, und der alte wird archiviert. Antwortet die Instanz auf die Prüfung einen Moment lang nicht, wird der Schlüssel deshalb nicht ersetzt. Einen Anbieter, den Sie in Codex oder OpenCode von Hand für dieselbe Instanz angelegt haben, ändert der Befehl, statt einen zweiten daneben anzulegen.

Gibt die Installation ihrer Modell-API [einen eigenen Hostnamen](../self-hosting/domains-and-tls.md#eigener-hostname-für-die-modell-api), meldet der Befehl Sie weiterhin unter der Adresse der Instanz an und schreibt die der Modell-API in die Tools. Er erkennt beide als die dieser Instanz: Erneut aufgerufen stellt er früher eingerichtete Tools um und behält ihre Schlüssel. Antwortet die Adresse der Modell-API noch nicht, ändert er kein Tool und sagt das.

Der Befehl nennt außerdem Einstellungen, die Vorrang vor seinen haben, sodass das Tool trotzdem anderswohin ginge: im Repository, in dem Sie ihn aufrufen, `.claude/settings.json` und `.claude/settings.local.json` von Claude Code, `.codex/config.toml` von Codex, `opencode.json` und `.opencode/` von OpenCode, `.gemini/settings.json` von Gemini CLI und jede `.env` zwischen dort und Ihrem Benutzerordner, die Gemini CLI statt `~/.gemini/.env` liest; die Administratoreinstellungen von Claude Code; ein Codex-Profil mit eigenem `model_provider`; und die Variablen, die Ihre Shell exportiert. Einstellungen, die ein Tool an ein anderes Gateway schickten, etwa eine andere `ANTHROPIC_BASE_URL` oder ein `model_provider` von Codex, ersetzt er und nennt sie; `--undo` stellt sie wieder her.

## Was er schreibt

Jeder Schlüssel heißt nach Tool und Rechner, etwa „Claude Code · ada-mbp“, läuft nach 90 Tagen ab und darf jedes Modell aufrufen, das Sie im Projekt nutzen dürfen. `--expires` nimmt 1, 7, 30 oder 90 Tage, ein Datum oder `never`, und `--models` beschränkt den Schlüssel auf einige Modelle. Archivieren Sie einen Schlüssel auf der Seite **API-Schlüssel**, um ein Tool abzuschneiden.

| Tool | Datei | Was es bekommt | Wo der Schlüssel liegt |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/settings.json` | `ANTHROPIC_BASE_URL` und `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` in `env`, `apiKeyHelper`, `customHeadersHelper` und `statusLine` | Wo `kaeso` Ihre Anmeldungen aufbewahrt |
| Codex | `~/.codex/config.toml` | `model_provider = "kaeso"`, einen Anbieter `[model_providers.kaeso]` mit `auth.command` und ein `model`, das der Schlüssel aufrufen kann, wenn Ihres keines ist | Wo `kaeso` Ihre Anmeldungen aufbewahrt |
| OpenCode | `~/.config/opencode/opencode.json` und daneben `plugin/kaeso-repository.js` | Einen Anbieter `kaeso` mit Ihren Modellen und ein Plugin, das Ihr Repository nennt | Eine Datei, die nur Sie lesen können, über `{file:…}` |
| Gemini CLI | `~/.gemini/.env` und `~/.gemini/settings.json` | `GOOGLE_GEMINI_BASE_URL`, `GEMINI_API_KEY` und die Anmeldung per API-Schlüssel | `~/.gemini/.env`, nur für Sie lesbar |

Claude Code listet dann in seiner Auswahl `/model` die Modelle des Projekts, die der Schlüssel aufrufen darf. Claude Code und Codex fragen `kaeso setup key <tool>` nach ihrem Schlüssel, wann immer sie ihn brauchen. Der Befehl gibt den Schlüssel nur an ein Tool aus, nie in ein Terminal. Die übrigen Einstellungen der Tools bleiben, wie sie sind; eine Zugangsdaten-Einstellung, die Claude Code oder Codex stattdessen senden würde, etwa `ANTHROPIC_API_KEY` in `env` von Claude Code, wird entfernt. Eine Variable, die Ihre Shell exportiert, hat Vorrang vor diesen Dateien, daher nennt der Befehl jede, die er findet, etwa `ANTHROPIC_API_KEY` oder `GEMINI_API_KEY`; entfernen Sie sie aus Ihrem Shell-Profil. Gemini CLI liest außerdem eine `.env` im Ordner, in dem es startet, vor `~/.gemini/.env`.

`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `XDG_CONFIG_HOME` und `GEMINI_CLI_HOME` verschieben diese Dateien so, wie sie sie für die Tools verschieben. Unter Windows ist `~` Ihr Benutzerordner.

Der Befehl ändert nur die Einstellungen, die er setzt: Kommentare, die Reihenfolge der Einstellungen, Einrückung, Zeilenenden und eine Byte-Order-Mark bleiben, wie sie waren, auch in `opencode.jsonc` und in der `settings.json` von Gemini CLI mit Kommentaren. Die `opencode.jsonc` von OpenCode bekommt die Einstellungen, wenn es eine gibt, da OpenCode sie nach `opencode.json` liest. Eine Einstellungsdatei, die auf eine andere verweist, bleibt ein Verweis, und die Datei, auf die sie verweist, bekommt die Änderung.

`--dry-run` zeigt nur die Einstellungen, die der Befehl ergänzen, entfernen oder ersetzen würde, nie die übrigen Einstellungen der Dateien, und legt keinen Schlüssel an. Mit `--json` listet er für eine App oder ein Skript die Dateien jedes Tools: `shown` (den Pfad), `creates` und `sets`, die Einstellungen, die er ergänzt (`null` für eine Schlüsseldatei); `takes_out` nennt Einstellungen, die er entfernt, und `replaces` Einstellungen, die das Tool anderswohin schickten, mit ihrem bisherigen Wert. Die Websuche von Codex braucht unter einem Ausgabenbudget des Projekts eine Obergrenze für Suchen; `--no-web-search` schaltet sie in den Einstellungen von Codex aus.

## Wenn sich die Einstellungen eines Tools nicht ändern lassen

Jedes Tool wird für sich eingerichtet: Ein Problem mit den Einstellungen eines Tools hält die anderen nie auf. Der Befehl lässt eine solche Datei genau so, wie sie ist, legt für dieses Tool keinen Schlüssel an und sagt, was wo nicht stimmt:

```text
✗ OpenCode ist nicht eingerichtet: ~/.config/opencode/opencode.json setzt provider.kaeso auf etwas anderes als ein Objekt (Zeile 3, Spalte 16), darum lässt kaeso die Datei unverändert.
  Korrigieren Sie das dort und rufen Sie den Befehl erneut auf.
```

Er lässt eine Datei unverändert, wenn sie kein gültiges JSON oder TOML ist, kein Text in UTF-8 ist, eine Einstellung, die der Befehl ändert, mit einem anderen Typ enthält, als das Tool dokumentiert, diese Einstellung zweimal setzt, größer als 4 MB ist, schreibgeschützt ist, ein Ordner ist oder auf eine Datei verweist, die es nicht gibt, und wenn ein Ordner auf ihrem Weg eine Datei ist. Die Dateien eines Tools werden ganz oder gar nicht geschrieben: Scheitert ein Schreiben, bekommen die zuvor geschriebenen Dateien zurück, was sie enthielten.

`kaeso setup` endet mit `0`, wenn jedes Tool, an dem er gearbeitet hat, eingerichtet ist. Lassen sich eines oder mehrere nicht einrichten, richtet er die anderen trotzdem ein und endet mit dem [Exit-Code](reference.md#exit-codes) ihres Fehlers, oder mit `1`, wenn sie aus verschiedenen Gründen scheiterten. Mit `--json` listet die Standardausgabe dann trotzdem jedes Tool, jedes mit einem `outcome`: `set_up`, `unchanged`, wenn sich nichts geändert hat, `planned` bei `--dry-run`, `skipped` mit einem `reason` (`not_found`, `not_chosen`, `stopped` oder `no_repository_settings` bei `--repo`) oder `failed` mit einem `error`, der `file`, `line` und `column` nennt. `--undo` arbeitet für jedes Tool genauso, mit dem `outcome` `undone`, `failed` oder, nach Strg+C, `skipped`.

Strg+C bricht mit dem Exit-Code `11` ab und lässt keinen unbenutzten Schlüssel zurück: Ein Schlüssel, der gerade erstellt, ersetzt oder zurückgenommen wird, wird zuerst archiviert, bereits erledigte Tools bleiben erledigt, und die Ausgabe nennt die, zu denen es nicht mehr kam. Ein zweites Strg+C bricht sofort ab; ein Schlüssel, der dabei zurückbleiben kann, wird mit dem Befehl genannt, der ihn archiviert.

## Budget in der Statuszeile von Claude Code

Claude Code zeigt das Budget von Kaeso unter seinem Prompt, etwa `Kaeso · 78 % von $50 heute · neu ab 00:00`: das Budget, das dem Verbrauch am nächsten ist, unter denen, die den Schlüssel des Tools zählen: sein eigenes, Ihres, das des Projekts oder eines der Organisation, das das Projekt zählt, wenn Sie die Limits der Organisation sehen dürfen. Von den [Limits der Gruppen](../console/groups.md#grenzen) zählt sie die Ihrer eigenen Gruppen, die sich deren Mitglieder teilen; eines, das jedes Mitglied für sich hat, meldet keinen Verbrauch zum Anzeigen, und ohne das Recht, die Mitglieder der Organisation zu sehen, zählt kein Limit einer Gruppe. Die Zeile wird bei 75 % gelb und bei 95 % rot und zeigt nichts, wenn kein Budget gilt oder die Instanz nicht erreichbar ist. Sie braucht das Recht, die Limits des Projekts zu sehen.

Claude Code ruft dafür `kaeso setup status --line claude-code` auf, der die Instanz höchstens alle 30 Sekunden fragt. Eine Statuszeile, die Sie schon haben, bleibt: Im Terminal fragt der Befehl, ob der Teil von Kaeso dahinter erscheinen soll, und `--chain-status-line` tut das ohne Frage. `--no-status-line` lässt die Statuszeile weg. `kaeso setup status` listet das Budget jedes Tools, das auf diesem Rechner eingerichtet ist.

## Repository und Branch

Claude Code und OpenCode teilen Kaeso außerdem das Repository und den Branch mit, in denen sie arbeiten, damit die [Anfrageprotokolle](../console/request-logs.md) zeigen, für welche Arbeit jede Anfrage war. Beide rufen `kaeso setup headers` auf. Der Befehl liest den Git-Checkout und gibt die Adresse seines Remotes `origin` ohne Nutzernamen, Passwort oder Token aus, dazu den Branch; außerhalb eines Checkouts gibt er keine Header aus, und die Anfragen des Tools gehen wie bisher durch. Einen Branch oder eine Adresse mit Zeichen, die ein Header nicht tragen kann, lässt er aus.

- Claude Code ruft ihn über `customHeadersHelper` alle fünf Minuten auf, sodass der Branch `git checkout` folgt. Claude Code liest diese Einstellung nur aus Ihren eigenen und den Administratoreinstellungen, und ein Helper, den Sie schon für ein anderes Gateway eingerichtet haben, bleibt.
- OpenCode 1 lädt das Plugin neben seinen Einstellungen. Es ruft den Befehl höchstens einmal pro Minute auf und fügt die Header nur Anfragen an den Anbieter `kaeso` hinzu. OpenCode 2 lädt es nicht.
- Codex nennt sein Repository selbst. Gemini CLI sendet keins von beiden.

## Einstellungen eines Repositorys

`--repo` schreibt die Einstellungen des Repositorys, in dem Sie sind, statt Ihrer eigenen: `.claude/settings.local.json`, `.codex/config.toml` und `opencode.json`. Gemini CLI hat keine Einstellungen pro Repository. Die Einrichtung eines Repositorys bekommt einen eigenen Schlüssel, der dort liegt, wo Ihre eigenen Schlüssel liegen, und ersetzt nie den Schlüssel Ihrer Einstellungen. Der Befehl nennt jede Datei, die er schreibt und die Git nicht ignoriert: Diese Dateien nennen Pfade auf Ihrem Rechner, tragen Sie sie daher vor dem Commit in `.gitignore` ein.

## Einstellungen für jedes Konto eines Rechners

`--managed` schreibt die Administratoreinstellungen von Claude Code, die jedes Konto des Rechners liest und nicht ändern kann. Rufen Sie den Befehl als Administrator auf, etwa mit `sudo`:

```bash
sudo kaeso setup --managed --instance kaeso.example.com
```

Die Datei ist `/Library/Application Support/ClaudeCode/managed-settings.json` unter macOS, `/etc/claude-code/managed-settings.json` unter Linux und `C:\Program Files\ClaudeCode\managed-settings.json` unter Windows. Sie nennt die Instanz über ihre Adresse; der Befehl braucht dafür keine Anmeldung und legt keinen Schlüssel an. Er fragt die Instanz nach der Adresse ihrer Modell-API; antwortet sie nicht, schreibt er die der Instanz selbst und sagt das. Danach ruft jede Person einmal `kaeso setup claude-code` für einen eigenen Schlüssel auf.

## Rückgängig machen

```bash
kaeso setup --undo
```

`--undo` stellt jede Datei Byte für Byte so her, wie sie vor der ersten Einrichtung war, und archiviert die Schlüssel der Tools. Zum Archivieren braucht die Anmeldung von kaeso `account.keys.manage`, das **Vollzugriff** enthält; ohne das Recht nennt `--undo` jeden Schlüssel, den Sie in der Konsole archivieren. Nennen Sie Tools, um nur diese zurückzusetzen. Eine Datei, die sich nach der Einrichtung geändert hat, bleibt, wie sie ist; `--force` setzt sie trotzdem zurück. Fügen Sie `--repo` oder `--managed` hinzu, um diese Einstellungen zurückzusetzen. Auch ein erneutes `kaeso setup` lässt eine Datei, die Sie geändert haben, seit er sie schrieb, unverändert, es sei denn, Sie fügen `--force` hinzu.

Der Befehl bewahrt seine Sicherungen neben Ihrer [Instanzliste](instance-list.md) auf, in `setup`.

## Nächste Schritte

- [API-Schlüssel](../console/api-keys.md): Die Schlüssel der Tools sehen, deaktivieren und archivieren.
- [Limits und Budgets](../console/limits-and-budgets.md): Dem Projekt oder Ihren Schlüsseln ein Budget geben.
- [Befehle](reference.md): Jede Option von `kaeso setup`.

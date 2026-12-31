---
title: Kaeso-CLI
nav: Überblick
description: Verwalten Sie alle Ihre Kaeso-Instanzen mit einem Befehl, kaeso, als Mensch am Terminal oder als Agent.
order: 3
---

`kaeso` ist ein Befehl für alle Kaeso-Instanzen, die Sie nutzen. Sie fügen Ihre Instanzen einmal hinzu, melden sich bei jeder im Browser an und führen Befehle gegen jede davon aus. Er läuft unter macOS, Linux und Windows.

```bash
kaeso login kaeso.example.com
kaeso project list
```

## Bevor Sie beginnen

- Die Adresse einer Kaeso-Instanz, etwa `kaeso.example.com`, und ein Konto dort.

## Den Befehl installieren

Führen Sie die Zeile für Ihr System auf Ihrem eigenen Computer aus. Sie installiert nur den Befehl, der keinen Server und kein Docker braucht:

```bash tab="macOS und Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://kaeso.app/install-cli.ps1 | iex
```

```bash tab="Homebrew"
brew install logicplanes/tap/kaeso
```

`kaeso --version` gibt danach `kaeso {{version}}` aus. [CLI installieren und aktualisieren](install.md) nennt jeden Download, die Linux-Pakete, `kaeso upgrade` und wie Sie den Befehl entfernen.

## Bei einer Instanz anmelden

1. Führen Sie `kaeso login` mit der Adresse der Instanz aus:

   ```bash
   kaeso login kaeso.example.com
   ```

2. Ihr Browser öffnet die Zustimmungsseite der Instanz. Melden Sie sich dort an, wenn die Konsole danach fragt.
3. Wählen Sie, was der Befehl tun darf, und wählen Sie **Autorisieren**.
4. Das Terminal gibt `Bei Example (kaeso.example.com) als … angemeldet` aus.

![Ein Terminal mit kaeso login kaeso.example.com: Der Befehl gibt die Adresse aus, die er im Browser öffnet, wartet und meldet dann die Anmeldung bei Example als Ada Okafor](images/cli-sign-in.webp "Eine Anmeldung von Anfang bis Ende. Die lange Adresse ist die, die der Befehl in Ihrem Browser öffnet.")

Der Befehl prüft, ob Kaeso unter der Adresse antwortet, fügt die Instanz Ihrer Liste hinzu und macht sie zur aktuellen. Die Anmeldung legt er im Anmeldedatenspeicher Ihres Betriebssystems ab ([wo Anmeldungen liegen](instance-list.md#wo-anmeldungen-liegen)).

Die Anmeldung ist ein Agent Ihres Kontos mit dem Namen Kaeso CLI. Er kann nie mehr als Sie, und Sie widerrufen ihn in der Konsole unter **Einstellungen** › **Konto** › **Agenten** ([Agenten](../api/mcp.md)).

Unter **Einstellungen** › **Konto** › **Agenten** können Sie den Anmeldebefehl für diese Instanz kopieren. Die CLI ruft die Plattform-API direkt auf. Ihr Eintrag zeigt kein Modell und ihre Befehle erscheinen nicht in der Liste der MCP-Tool-Aufrufe.

### Ohne Browser anmelden

Auf einem Server, in einem Container oder über SSH melden Sie sich stattdessen mit einem Code an:

```bash
kaeso login kaeso.example.com --device
```

Der Befehl gibt einen Code wie `BCDF-GHJK` und die Adresse `https://kaeso.example.com/device` aus. Öffnen Sie die Adresse auf einem beliebigen Gerät, melden Sie sich an, geben Sie den Code ein und autorisieren Sie. Der Code gilt 15 Minuten.

> [!WARNING]
> Geben Sie einen Code nur ein, wenn Sie die Anmeldung selbst gestartet haben. Ein Code, den Ihnen jemand anderes gibt, meldet dessen Rechner bei Ihrem Konto an.

## Mehrere Instanzen nutzen

Fügen Sie weitere Instanzen hinzu, wechseln Sie dann zwischen ihnen oder nennen Sie eine für einen einzelnen Befehl:

```bash
kaeso instance add staging.kaeso.example.com --name Staging
kaeso instance list
kaeso instance use Staging
kaeso whoami --instance kaeso.example.com
```

`kaeso instance list` markiert die aktuelle Instanz mit `*`. `--instance` und `KAESO_INSTANCE` nehmen den Namen, die Adresse oder die ID einer Instanz und gelten für jeden Befehl.

![Ein Terminal mit kaeso instance list, das die Instanz Example mit einem Stern markiert, und kaeso whoami, das Konto, Instanz und Organisation ausgibt](images/cli-instance-list.webp "Der Stern markiert die aktuelle Instanz; kaeso whoami sagt, wer Sie dort sind.")

## Befehle ausführen

Befehle für die Ressourcen einer Instanz lesen sich überall gleich: eine Ressource, dann was damit geschieht.

```bash
kaeso org list
kaeso project list --org Northwind
```

`--org` nimmt den Namen oder die ID einer Organisation. Sie lassen es weg, wenn Sie einer einzigen Organisation angehören.

![Ein Terminal mit kaeso project list, das fünf Projekte in Spalten ausgibt: Name, Erstellungstag und ID](images/cli-project-list.webp "kaeso project list: eine Zeile je Projekt, mit der ID, die andere Befehle annehmen.")

## In Skripten und Agenten nutzen

Hängen Sie `--json` an einen beliebigen Befehl. Das Ergebnis ist dann ein JSON-Dokument auf der Standardausgabe, und der Befehl stellt nie eine Frage:

```bash
kaeso project list --json
```

Ein fehlgeschlagener Befehl gibt seinen Fehler als JSON auf der Standardfehlerausgabe aus. Sein Exit-Code sagt, was schiefging, etwa `4`, wenn eine Anmeldung nötig ist ([Exit-Codes](reference.md#exit-codes)).

In der CI geben Sie dem Befehl ein Zugriffstoken in `KAESO_TOKEN` und die Instanz in `KAESO_INSTANCE`. Er nutzt dann weder den Anmeldedatenspeicher noch einen Browser.

### Einen Coding-Agenten damit arbeiten lassen

Ein Agent, der auf Ihrem Computer Befehle ausführen kann, etwa Claude Code oder Codex, kann `kaeso` nutzen, sobald Sie sich angemeldet haben. Bitten Sie ihn zum Beispiel: „Zeig mir mit dem Befehl kaeso, was jedes Modell gestern gekostet hat“:

```bash
kaeso usage show --by model --from yesterday --to yesterday --json
```

- **Er hat die Rechte, die Sie dem Befehl** bei der Anmeldung gegeben haben. Soll ein Agent nur lesen, wählen Sie auf der Zustimmungsseite weniger Rechte.
- **Ohne `--yes` wird nichts gelöscht oder archiviert,** wenn ein Agent `--json` angibt: Der Befehl schlägt mit dem Exit-Code `2` fehl.
- **Erstellen Sie Schlüssel selbst.** `kaeso key create` gibt den neuen Schlüssel aus, der dann in der Unterhaltung des Agenten stehen bliebe.

Mit dem [MCP-Server](../api/mcp.md) hat ein Agent eine eigene Anmeldung mit eigenen Rechten und bittet Sie um ein Recht, das ihm fehlt.

## Nächste Schritte

- [CLI installieren und aktualisieren](install.md): Laden Sie den Befehl für Ihr System herunter, aktualisieren oder entfernen Sie ihn und richten Sie Vervollständigungen und das Handbuch ein.
- [Kaeso auf Ihrem Rechner betreiben](local.md): Installieren und starten Sie ein eigenes Kaeso mit `kaeso up` und Docker.
- [Befehle](reference.md): Schlagen Sie jeden Befehl, jede Option, Umgebungsvariable und jeden Exit-Code nach.
- [Instanzliste und Anmeldungen](instance-list.md): Sehen Sie, wo die Liste und Ihre Anmeldungen liegen, und das Dateiformat der Liste.

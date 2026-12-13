---
title: CLI installieren und aktualisieren
nav: Installieren und aktualisieren
description: Laden Sie kaeso für macOS, Linux oder Windows herunter, prüfen Sie den Download und halten Sie den Befehl aktuell.
order: 1
---

Installieren Sie `kaeso` mit einem Befehl unter macOS, Linux und Windows, oder laden Sie es aus dem Release herunter. Das Installationsprogramm prüft den Download, bevor es etwas installiert.

```bash tab="macOS und Linux"
curl -fsSL https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.ps1 | iex
```

## Mit dem Installationsprogramm installieren

1. Führen Sie den Befehl für Ihr System vom Anfang dieser Seite aus. Unter Windows führen Sie ihn in PowerShell aus.
2. Das Installationsprogramm endet mit `kaeso {{version}} is installed at` und dem Pfad. Unter macOS und Linux ist das `~/.local/bin/kaeso`, unter Windows `%LOCALAPPDATA%\Programs\Kaeso\bin\kaeso.exe`.
3. Unter macOS und Linux fügen Sie den Ordner Ihrem `PATH` hinzu, wenn das Installationsprogramm meldet, dass er fehlt, mit der Zeile, die es ausgibt. Unter Windows fügt es ihn selbst hinzu; öffnen Sie ein neues Terminal.
4. Führen Sie `kaeso version` aus. Es gibt `kaeso {{version}}` aus und woraus der Befehl gebaut wurde.

Das Installationsprogramm wählt den Download für Ihr System und Ihren Prozessor und vergleicht dessen SHA-256 mit `kaeso-checksums.txt` des Release. Es installiert nichts, wenn sie sich unterscheiden oder der heruntergeladene Befehl nicht startet.

Um in einen anderen Ordner oder ein älteres Release zu installieren, übergeben Sie dem Installationsprogramm Optionen:

```bash tab="macOS und Linux"
curl -fsSL https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.sh | sh -s -- --dir /usr/local/bin --version {{version}}
```

```powershell tab="Windows"
$env:KAESO_CLI_DIR = "C:\Tools"
$env:KAESO_CLI_VERSION = "{{version}}"
irm https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.ps1 | iex
```

Unter Linux installiert `--static` den statischen Build, gleich welche glibc das System hat.

## Downloads

Jedes Release hat diese Dateien unter den Assets [seiner Seite auf GitHub](https://github.com/logicplanes/kaeso/releases/latest). Die Links sind die von Kaeso {{version}}.

| System | Prozessor | Download |
| --- | --- | --- |
| macOS | Apple silicon | [kaeso-{{version}}-aarch64-apple-darwin.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-apple-darwin.tar.gz) |
| macOS | Intel | [kaeso-{{version}}-x86_64-apple-darwin.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-apple-darwin.tar.gz) |
| Linux | x86_64 | [kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz) |
| Linux | ARM64 | [kaeso-{{version}}-aarch64-unknown-linux-gnu.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-unknown-linux-gnu.tar.gz) |
| Linux, statisch | x86_64 | [kaeso-{{version}}-x86_64-unknown-linux-musl.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-unknown-linux-musl.tar.gz) |
| Linux, statisch | ARM64 | [kaeso-{{version}}-aarch64-unknown-linux-musl.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-unknown-linux-musl.tar.gz) |
| Windows | x86_64 | [kaeso-{{version}}-x86_64-pc-windows-msvc.zip](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-pc-windows-msvc.zip) |
| Windows | ARM64 | [kaeso-{{version}}-aarch64-pc-windows-msvc.zip](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-pc-windows-msvc.zip) |

Die Linux-Downloads brauchen glibc 2.35 oder neuer, wie in Ubuntu 22.04 und Debian 12. Die statischen brauchen keine Bibliothek des Systems und laufen auf jeder Distribution, auch auf Alpine; das Installationsprogramm wählt sie bei einer älteren glibc.

Jedes Archiv entpackt sich in einen Ordner mit `kaeso`, den Vervollständigungsskripten für fünf Shells in `completions`, den Handbuchseiten in `man` und der Lizenz.

### Einen Download von Hand installieren

1. Laden Sie das Archiv für Ihr System und `kaeso-checksums.txt` in einen Ordner herunter.
2. Prüfen Sie das Archiv. Der Befehl gibt den Namen des Archivs und `OK` aus:

   ```bash tab="Linux"
   sha256sum --check --ignore-missing kaeso-checksums.txt
   ```

   ```bash tab="macOS"
   shasum -a 256 --check --ignore-missing kaeso-checksums.txt
   ```

   ```powershell tab="Windows"
   (Get-FileHash kaeso-{{version}}-x86_64-pc-windows-msvc.zip).Hash.ToLower()
   Select-String x86_64-pc-windows-msvc kaeso-checksums.txt
   ```

   Unter Windows geben die beiden Befehle denselben Hash aus.

3. Entpacken Sie das Archiv und verschieben Sie `kaeso` in einen Ordner Ihres `PATH`.

Um zu prüfen, wo ein Download gebaut wurde, verifizieren Sie seine Attestierung mit der GitHub CLI. Sie nennt den Release-Workflow und den Commit:

```bash
gh attestation verify kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz --repo logicplanes/kaeso
```

### Pakete für Debian, Ubuntu, Fedora und RHEL

Ein Release hat außerdem `kaeso-cli-{{version}}-linux-x86_64.deb` und `.rpm`, und beide für `aarch64`. Sie enthalten den statischen Build und installieren `/usr/bin/kaeso`, die Handbuchseiten und die Vervollständigungen für bash, zsh und fish.

```bash tab="Debian und Ubuntu"
sudo apt install ./kaeso-cli-{{version}}-linux-x86_64.deb
```

```bash tab="Fedora und RHEL"
sudo dnf install ./kaeso-cli-{{version}}-linux-x86_64.rpm
```

### Aus dem Quellcode bauen

Mit [rustup](https://rustup.rs) bauen Sie den Befehl aus Kaesos Repository in Cargos `bin`-Ordner:

```bash
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cargo install --locked --path kaeso/crates/kaeso-cli
```

## Den Befehl aktualisieren

`kaeso upgrade` installiert das neueste Release über den Befehl, den Sie ausführen:

```bash
kaeso upgrade
```

Es gibt die Änderung aus, etwa `kaeso 1.4.0 ist jetzt 1.5.0.`, oder `kaeso {{version}} ist bereits installiert.`

Der Befehl lädt das Archiv des Release für Ihr System herunter, prüft dessen SHA-256 gegen `kaeso-checksums.txt` und startet den neuen Befehl einmal, bevor er den alten ersetzt. Ein fehlgeschlagenes oder unterbrochenes Upgrade lässt den alten Befehl an seinem Platz. Unter Windows wird eine Datei, die ein anderes Programm kurz festhält, etwa ein Virenscanner, der den neuen Befehl prüft, etwa zwei Sekunden lang erneut versucht. Bleibt sie festgehalten, nennt der Fehler diese Datei.

- `kaeso upgrade --check` meldet nur, ob es ein neueres Release gibt.
- `kaeso upgrade --to {{version}}` installiert dieses Release, auch ein älteres.

`kaeso upgrade` ändert nur den Befehl `kaeso`. Eine Instanz aktualisiert sich selbst oder über ihre eigene Installation ([Upgrades](../self-hosting/upgrades.md)).

> [!NOTE]
> Hat ein Paket `kaeso` installiert, mit einem `.deb`, einem `.rpm`, Homebrew, Scoop, winget oder Nix, rührt `kaeso upgrade` den Befehl nicht an und sagt, wie dieses Paket aktualisiert wird.

Auf einem Server ohne Zugang zu GitHub setzen Sie `KAESO_DOWNLOAD_URL` auf eine Kopie der Releases, von der die Installationsprogramme und `kaeso upgrade` dann herunterladen. Die Kopie liefert dieselben Pfade wie `https://github.com/logicplanes/kaeso/releases`, über HTTPS.

## Das Handbuch lesen und Befehle vervollständigen

`kaeso man` gibt die Handbuchseite aus, und die Archive und Linux-Pakete enthalten je Befehl eine Seite. Um sie mit `man` zu lesen, schreiben Sie sie in einen Ordner Ihres `MANPATH`:

```bash
kaeso man --dir ~/.local/share/man/man1
man kaeso-upgrade
```

`kaeso completions` gibt das Vervollständigungsskript für `bash`, `zsh`, `fish`, `powershell` oder `elvish` aus; dieselben Skripte liegen im Ordner `completions` des Archivs. Für zsh schreiben Sie es in einen Ordner Ihres `fpath`, hier einen, den `~/.zshrc` mit `fpath=(~/.zfunc $fpath)` hinzufügt, bevor sie `compinit` aufruft:

```bash
mkdir -p ~/.zfunc
kaeso completions zsh > ~/.zfunc/_kaeso
```

## Den Befehl entfernen

Löschen Sie die Datei, die das Installationsprogramm geschrieben hat, `~/.local/bin/kaeso` oder `%LOCALAPPDATA%\Programs\Kaeso\bin\kaeso.exe`. Ihre Instanzliste und Ihre Anmeldungen bleiben, wo sie sind ([Instanzliste und Anmeldungen](instance-list.md)); melden Sie sich vorher mit `kaeso logout` bei jeder Instanz ab, um die Anmeldungen zu beenden.

## Wenn etwas schiefgeht

### `kaeso: command not found`

Der Ordner, in den das Installationsprogramm geschrieben hat, steht nicht in Ihrem `PATH`. Fügen Sie die Zeile, die es ausgegeben hat, der Startdatei Ihrer Shell hinzu, etwa `~/.zshrc` oder `~/.bashrc`, und öffnen Sie ein neues Terminal.

### Das Installationsprogramm meldet, das Archiv sei nicht das des Release

Der Download ist unterwegs beschädigt worden, oder etwas zwischen Ihnen und GitHub hat ihn verändert. Führen Sie das Installationsprogramm erneut aus. Bleibt es dabei, laden Sie aus einem anderen Netz herunter und melden Sie es.

### `kaeso upgrade` meldet, Sie dürfen nicht in den Ordner schreiben

Der Befehl liegt in einem Ordner, in den Ihr Konto nicht schreiben darf, etwa `/usr/local/bin`. Führen Sie `sudo kaeso upgrade` aus, unter Windows `kaeso upgrade` in einem als Administrator gestarteten Terminal, oder installieren Sie mit dem Installationsprogramm in Ihren Benutzerordner.

## Nächste Schritte

- [Kaeso-CLI](index.md): Melden Sie sich bei einer Instanz an und führen Sie Ihre ersten Befehle aus.
- [Befehle](reference.md): Schlagen Sie `kaeso upgrade`, `kaeso version` und jeden anderen Befehl nach.

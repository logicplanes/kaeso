---
title: Kaeso-App für Windows und Linux
nav: App für Windows und Linux
description: Nutzen Sie die Konsole unter Windows oder Linux in einem eigenen Fenster und wechseln Sie zwischen Ihren Kaeso-Installationen.
order: 27
---

Die Kaeso-App für Windows und Linux zeigt die Konsole jeder Installation, die Sie nutzen, in einem nativen Fenster, mit den Menüs und Tastenkürzeln Ihres Systems. Fügen Sie Ihre Installationen einmal hinzu und wechseln Sie dann mit Strg+Umschalt+O zwischen ihnen. Auf einem Mac nutzen Sie die [Kaeso-App für den Mac](desktop-app.md).

## Bevor Sie beginnen

- Ein PC mit Windows 10 oder neuer und einem 64-Bit-Prozessor von Intel oder AMD, oder ein Linux-Desktop mit GTK 3 und WebKitGTK 4.1, etwa Ubuntu 22.04, Debian 12 oder Fedora 38 oder neuer, auf x86_64 oder aarch64.
- Die Adresse einer Kaeso-Installation, etwa `kaeso.example.com`. Ohne eine probieren Sie die Demo aus.

## App installieren

Laden Sie das Paket für Ihr System aus den Dateien des [neuesten Release von Kaeso](https://github.com/logicplanes/kaeso/releases/latest) auf GitHub herunter. Linux-Pakete für ARM-Computer enden auf `aarch64` statt auf `x86_64`.

| System | Paket | Installation |
| --- | --- | --- |
| Windows | `Kaeso-{{version}}-windows-x86_64-setup.exe` | Öffnen Sie das Installationsprogramm. Es installiert Kaeso für Ihr Konto, ohne Administratorrechte. |
| Debian, Ubuntu | `Kaeso-{{version}}-linux-x86_64.deb` | `sudo apt install ./Kaeso-{{version}}-linux-x86_64.deb` |
| Fedora, openSUSE | `Kaeso-{{version}}-linux-x86_64.rpm` | `sudo dnf install ./Kaeso-{{version}}-linux-x86_64.rpm` |
| Jedes andere Linux | `Kaeso-{{version}}-linux-x86_64.AppImage` | `chmod +x Kaeso-{{version}}-linux-x86_64.AppImage`, dann öffnen Sie die Datei. |

Öffnen Sie **Kaeso** aus dem Startmenü oder der App-Liste Ihres Desktops. Die App öffnet sich mit der Instanzauswahl.

Unter Windows zeigt die App Seiten mit Microsoft Edge WebView2, das Windows 11 mitbringt; unter Windows 10 lädt das Installationsprogramm es herunter, wenn es fehlt. Unter Linux nutzen die deb- und rpm-Pakete GTK und WebKitGTK Ihrer Distribution, und das AppImage bringt eigene Kopien mit ([Lizenzen](../development/contributing.md#die-app-für-windows-und-linux)).

> [!NOTE]
> Das Windows-Installationsprogramm ist nicht mit einem Codesignatur-Zertifikat signiert, daher warnt Microsoft Defender SmartScreen womöglich vor dem Start. Wählen Sie **Weitere Informationen** und dann **Trotzdem ausführen**, oder [prüfen Sie zuerst, dass der Release-Workflow von Kaeso die Datei gebaut hat](../development/releasing.md#pakete-eines-release-prüfen).

### App selbst bauen

Um die App zu ändern, bauen Sie sie stattdessen aus dem Repository von Kaeso. Sie brauchen Node.js 24, pnpm und Rust ([lokale Einrichtung](../development/local-setup.md)). Installieren Sie unter Windows außerdem die Microsoft C++ Build Tools. Installieren Sie unter Debian oder Ubuntu GTK, WebKitGTK und die Werkzeuge für die Pakete:

```bash
sudo apt-get install libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev patchelf rpm
```

Holen Sie den Code dieses Release und bauen Sie dann die Pakete:

```bash
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cd kaeso
pnpm install
pnpm --filter kaeso-desktop app build
```

Die Pakete liegen in `apps/desktop-windows-linux/src-tauri/target/release/bundle`. Eine selbst gebaute App sucht nie nach Updates; bauen Sie daher jedes neue Release auf dieselbe Weise.

## Instanz hinzufügen

Eine Instanz ist eine Kaeso-Installation in der App.

1. Öffnen Sie die Auswahl mit Strg+Umschalt+O. Beim ersten Start öffnet die App sie von selbst.
2. Geben Sie die Adresse der Installation ein, etwa `kaeso.example.com`, und drücken Sie die Eingabetaste.
3. Die App prüft, ob dort Kaeso antwortet, fügt die Instanz hinzu und öffnet ihre Anmeldeseite.

Eine Adresse ohne `https://` oder `http://` verwendet HTTPS. Adressen auf diesem Computer oder im lokalen Netz, etwa `localhost`, `kaeso.local` oder `192.168.1.20`, verwenden HTTP, solange Sie nicht `https://` eingeben. Die App benennt die Instanz nach ihrer Adresse.

Bevor Sie Ihre erste Instanz hinzufügen, fügt **Demo öffnen** am Fuß der Auswahl die schreibgeschützte Demo von Kaeso hinzu.

## Zwischen Instanzen wechseln

Drücken Sie Strg+Umschalt+O oder wählen Sie **Wechseln** im Kontomenü am Fuß der Seitenleiste der Konsole. Tippen Sie, um nach Name oder Adresse zu filtern, wählen Sie eine Instanz mit den Pfeiltasten und drücken Sie die Eingabetaste. Esc oder **Zurück** bringt Sie zurück zur Instanz, von der Sie kamen; die Liste markiert sie mit **Aktuell**.

Sie öffnen eine Instanz auch über das Menü **Instanz** oder mit Strg+1 bis Strg+9 für die ersten neun. Die App startet mit der Instanz, die Sie zuletzt genutzt haben, in der App oder mit `kaeso`.

Jede Instanz in der Auswahl hat eine Schaltfläche **…** mit einem Menü: **Umbenennen …**, **Nach oben** und **Nach unten**, **Im Browser öffnen**, **Adresse kopieren** und **Entfernen …**. Der Name erscheint in der App und in `kaeso`, und zwei Instanzen können nicht gleich heißen.

## Instanzen mit kaeso teilen

Die App und der [Befehl `kaeso`](../cli/index.md) führen auf diesem Computer eine gemeinsame Liste der Instanzen. Eine Instanz, die Sie in einem von beiden hinzufügen, umbenennen oder entfernen, erscheint binnen einer Sekunde im anderen, solange beide laufen.

- **Anmeldungen bleiben getrennt.** Die App meldet sich mit dem Cookie der Konsole an und `kaeso` mit einem eigenen Token, Sie melden sich also in jedem einmal an.
- **Eine Instanz in der App zu öffnen ändert nicht, gegen welche `kaeso` läuft.** Das tun nur `kaeso instance use` und `kaeso login`. Die erste Instanz, die Sie hinzufügen, wird zu dieser Instanz.
- **Eine Instanz zu entfernen entfernt sie aus beiden.** Die App löscht ihre Cookies und ihren Speicher, und `kaeso` verliert seine Anmeldung auf diesem Computer.

Wenn Sie von einer Version aktualisieren, die eine eigene Liste führte, übernimmt die App diese Instanzen einmalig in die gemeinsame Liste. Jede behält ihren Namen, ihren Platz und ihre Anmeldung.

Wenn Sie das Fenster schließen, beendet sich die App.

## Anmelden

Die App meldet Sie in Ihrem Standardbrowser an, wo Single Sign-on, Passkeys und Ihr Passwortmanager wie gewohnt funktionieren.

1. Wählen Sie auf der Anmeldeseite der Instanz in der App **Im Browser fortfahren**.
2. Melden Sie sich im Browser an, wenn Sie dort noch nicht angemeldet sind.
3. Der Browser fragt „Die Kaeso-App als … öffnen?“, mit Ihrem Namen und Ihrer E-Mail-Adresse. Wählen Sie **Kaeso öffnen**, und erlauben Sie dem Browser, den Link zu öffnen, wenn er fragt.

Die App kommt nach vorn und zeigt die Konsole, angemeldet. Die Schritte zwischen App, Browser und Installation sind die der App für den Mac ([Anmelden](desktop-app.md#anmelden)): ein Einmalcode, der 60 Sekunden gilt, und nur zusammen mit einem Geheimnis, das die App nie verlässt.

Die Sitzung der App ist eine eigene: Sie erscheint unter **Konto** › **Sitzungen**, und eine Abmeldung im Browser meldet die App nicht ab. Auf Installationen mit Anmeldung im Browser läuft Single Sign-on nie in der App. Wenn eine Seite zu einem Identitätsanbieter wechselt, startet die App stattdessen die Anmeldung im Browser.

Vor einer heiklen Aktion, etwa dem Rotieren eines Schlüssels, bittet die Konsole Sie zu bestätigen, dass Sie es sind. Wählen Sie **Im Browser fortfahren** und dann **Bestätigen**; die App macht mit dem weiter, was Sie gerade getan haben.

Ältere Installationen zeigen kein **Im Browser fortfahren**. Melden Sie sich auf der Seite in der App mit Ihrem Passwort oder über Single Sign-on an.

## Konsole in der App nutzen

- **Andere Websites.** Ein Link zu einer anderen Website öffnet sich in Ihrem Standardbrowser. Fenster, die die Konsole selbst öffnet, etwa die Anmeldung eines Anbieters, öffnen sich als kleine Fenster der App.
- **Andere Apps.** Ein E-Mail-Link öffnet Ihre Mail-App. Ein Link zur Adresse einer anderen App, etwa **Zu VS Code hinzufügen**, zu einer Datei oder einer Netzwerkfreigabe, fragt zuerst mit **Diese Adresse in einer anderen App öffnen?** und der Adresse; es öffnet sich nichts, bis Sie **Öffnen** wählen.
- **Downloads** landen in Ihrem Download-Ordner. Ist ein Dateiname vergeben, bekommt die Datei eine Nummer, etwa `usage (1).csv`.
- **Zoomen** Sie mit Strg+=, Strg+- und Strg+0. Jede Instanz merkt sich ihren Zoom.
- **Drucken** Sie die Seite mit Strg+P.
- **Im Browser öffnen** und **Adresse kopieren** im Menü **Instanz** öffnen die Seite in Ihrem Standardbrowser oder kopieren ihre Adresse.
- **Coding-Tools.** **Coding-Tool anbinden** auf der Seite **API-Schlüssel** eines Projekts zeigt den Befehl `kaeso setup`, den Sie in einem Terminal ausführen; die App ändert die Einstellungen Ihrer Coding-Tools nicht selbst ([Coding-Tools anbinden](../cli/setup.md)).
- **Einstellungen …** im Menü **Datei** öffnet **Konto** › **Darstellung**. Das Fenster folgt dem **Design** der Konsole, und **System** folgt Ihrem Desktop. Die Zeilen für die Seitenleiste der App für den Mac gibt es hier nicht.

Die App spricht Englisch, Deutsch oder vereinfachtes Chinesisch und folgt dabei der Sprache Ihres Systems.

## So aktualisiert sich die App

Die App für Windows und das AppImage aktualisieren sich selbst. Sie suchen beim Start der App und danach einmal am Tag nach einer neuen Version. **Hilfe** › **Nach Updates suchen …** sucht sofort und meldet, wenn Sie die neueste Version haben.

In der App zeigt **Konto** › **Desktop**, das Browser nicht zeigen, die Version der App, **Nach Updates suchen**, das wie der Menübefehl sofort sucht, und einen Schalter, **Updates automatisch installieren**:

- **Ein**, anfangs: Die App lädt eine neue Version im Hintergrund und installiert sie, wenn Sie die App beenden. Unter Windows zeigt das Installationsprogramm kurz seinen Fortschritt; das AppImage wird ersetzt, und der nächste Start öffnet die neue Version.
- **Aus**: Die App fragt zuerst. Ein Dialog zeigt die neue Version und was neu ist. **Installieren und neu starten** lädt und installiert sie und öffnet dieselbe Instanz wieder, und **Später** fragt am nächsten Tag erneut. Bevor Sie wählen, lädt die App nichts.

**Nach Updates suchen …** fragt immer, bevor es installiert, gleich was Sie gewählt haben. Die App speichert die Wahl für Ihr Benutzerkonto, für jede Instanz. Ein Update, das sie geladen hat, bevor Sie den Schalter ausgeschaltet haben, installiert sie, wenn Sie die App beenden.

Ein deb- oder rpm-Paket gehört der Paketverwaltung Ihres Systems, deshalb ersetzt die App es nicht: **Desktop** meldet, dass sich die App nicht selbst aktualisiert. Erscheint eine neue Version, sagt die App es Ihnen einmal, und **Release-Seite öffnen** zeigt ihre Pakete. Installieren Sie das neue Paket so, wie Sie dieses installiert haben.

Die App nimmt Updates nur von den stabilen Releases von Kaeso auf GitHub an, und nur mit der Signatur von Kaeso. Eine Vorabversion installiert sie nie.

## Tastenkürzel

Die eigenen Tastenkürzel der Konsole, etwa Strg+K, funktionieren auch in der App ([In der Konsole zurechtfinden](index.md#in-der-konsole-zurechtfinden)). Unter Windows öffnen Alt und der unterstrichene Buchstabe eines Menüs dieses Menü. Unter Linux vergrößern auch Strg und die Plus-Taste, und der Ziffernblock zoomt und öffnet Instanzen. Unter Windows zoomen Plus und Minus dort, wo Ihre Tastaturbelegung sie hat: Auf einer deutschen Tastatur vergrößert Strg++, auf einer französischen verkleinern Strg und die Taste, die ein Minus schreibt, und Strg+Umschalt+6 öffnet die sechste Instanz. Eine Taste, die auf Ihrer Belegung mit AltGr einen Buchstaben schreibt, etwa O auf einer polnischen Tastatur, schreibt diesen Buchstaben und löst kein Tastenkürzel aus.

### Instanzen

| Tastenkürzel | Aktion |
| --- | --- |
| Strg+Umschalt+O | Instanz wechseln |
| Strg+1 bis Strg+9 | Eine der ersten neun Instanzen öffnen |
| Strg+Umschalt+N | Instanz hinzufügen |
| Strg+Alt+O | Seite im Browser öffnen |
| Strg+Umschalt+Alt+C | Adresse der Seite kopieren |

### Seiten

| Tastenkürzel | Aktion |
| --- | --- |
| Alt+← und Alt+→ | Zurück und vorwärts |
| Strg+R oder F5 | Seite neu laden |
| Strg+=, Strg+- und Strg+0 | Vergrößern, verkleinern und Originalgröße |
| Strg+P | Seite drucken |

### Das Fenster

| Tastenkürzel | Aktion |
| --- | --- |
| Strg+Alt+S | Seitenleiste ein- oder ausblenden |
| Strg+, | Einstellungen zur Darstellung öffnen |
| F11 | Vollbild ein- oder ausschalten |
| Strg+Q unter Linux, Alt+F4 unter Windows | App beenden |
| F1 | Diese Seite öffnen |

### Die Instanzauswahl

| Tastenkürzel | Aktion |
| --- | --- |
| ↑ und ↓ | Instanz wählen |
| Eingabetaste | Instanz öffnen oder die eingegebene Adresse hinzufügen |
| Esc | Eingabe löschen oder die Auswahl schließen |

## Datenschutz

Jede Instanz hat eigene Cookies, eigenen Speicher und Cache, getrennt von den anderen Instanzen und Ihren Browsern. Sie können bei mehreren Installationen gleichzeitig angemeldet sein, auch als verschiedene Personen.

Wenn Sie eine Instanz entfernen, in der App oder mit `kaeso instance remove`, löscht die App ihre Cookies und ihren Speicher, und die App und `kaeso` vergessen ihre Adresse. Das Entfernen in der App löscht auch die Anmeldung, die `kaeso` auf diesem Computer für sie gespeichert hat. Die Installation und Ihr Konto ändern sich nicht. Die Sitzungen der App und des Befehls bleiben unter **Konto** › **Sitzungen**, bis sie ablaufen; beenden Sie sie dort, um sie sofort abzumelden ([Andere Browser abmelden](account.md#andere-browser-abmelden)).

Die App verbindet sich nur mit den Instanzen, die Sie hinzufügen, und mit GitHub, um nach Updates zu suchen. Die Daten jeder Instanz liegen in Ihrem Benutzerprofil: unter `%APPDATA%\app.kaeso.desktop` unter Windows und unter `~/.local/share/app.kaeso.desktop` unter Linux. Die Liste der Instanzen ist die [Datei, die sie mit `kaeso` teilt](../cli/instance-list.md#wo-die-liste-liegt).

## Probleme beheben

### „Unter dieser Adresse antwortet keine Kaeso-Installation.“

Unter der Adresse antwortet etwas, aber nicht Kaeso, etwa ein Proxy vor der Installation, der zuerst eine Anmeldung verlangt.

1. Öffnen Sie die Adresse im Browser und prüfen Sie, ob sie die Anmeldeseite der Konsole zeigt.
2. Wenn ja, wählen Sie in der Auswahl **Trotzdem hinzufügen**.

### „Diese Adresse ist nicht erreichbar.“

Der Name lässt sich nicht auflösen, der Server läuft nicht, ein VPN ist aus, oder dem Zertifikat wird nicht vertraut. Öffnen Sie die Adresse im Browser, beheben Sie, was er meldet, und drücken Sie in der Auswahl erneut die Eingabetaste.

### „Adressen im Internet brauchen https://.“

Die App öffnet öffentliche Adressen nur über HTTPS; reines HTTP funktioniert nur auf diesem Computer und im lokalen Netz. Stellen Sie die Installation über HTTPS bereit ([Domains und TLS](../self-hosting/domains-and-tls.md)), oder geben Sie ihre Adresse im lokalen Netz ein.

### Der Browser kommt nicht zur App zurück

Der Browser übergibt die Anmeldung über einen `kaeso://`-Link an die App. Unter Linux registriert ein AppImage diesen Link beim ersten Start; öffnen Sie die App daher einmal aus der Datei, die Sie behalten, und verschieben Sie die Datei danach nicht. Fragt der Browser, ob er den Link öffnen darf, erlauben Sie es. Wählen Sie dann in der App erneut **Im Browser fortfahren**.

### „kaeso.example.com ist nicht erreichbar“

Die Installation antwortet nicht, oder dieser Computer ist offline. Auch wenn Sie eine Seite neu laden, während die Installation nicht antwortet, sehen Sie diesen Bildschirm. Die App versucht es weiter und zeigt die Konsole, sobald die Installation antwortet. Wählen Sie **Erneut versuchen**, um sofort neu zu laden, **Im Browser öffnen**, um zu sehen, was ein Browser meldet, oder **Instanz wechseln**, um eine andere Instanz zu öffnen.

### „Diese Kopie der App aktualisiert sich nicht selbst.“

Das meldet **Konto** › **Desktop**, wenn die Paketverwaltung Ihres Systems die App aus einem deb- oder rpm-Paket installiert ([so aktualisiert sich die App](#so-aktualisiert-sich-die-app)), oder wenn Sie die App selbst gebaut haben oder sie aus einem Build ohne den Update-Schlüssel von Kaeso stammt. Laden Sie das neueste Paket von der Release-Seite herunter und installieren Sie es über das alte.

### Die Auswahl meldet, dass Ihre Instanzliste nicht gelesen werden kann

Die App hat eine `instances.json` gefunden, die sie nicht nutzen kann: Eine neuere Version von Kaeso hat sie geschrieben, sie ist kein gültiges JSON, oder die App darf sie nicht lesen oder schreiben. Die App zeigt die Instanzen, die sie zuletzt gelesen hat, ändert nichts an der Datei und löscht keine Daten. Aktualisieren Sie die App, oder reparieren oder verschieben Sie die Datei, die die Meldung nennt; der Hinweis verschwindet von selbst.

## Nächste Schritte

- [Konto und Sprache](account.md): Schützen Sie Ihr Konto und wählen Sie Design und Sprache.
- [Anmeldung und Single Sign-on](../self-hosting/sign-in.md): Sehen Sie, was die Anmeldeseite anbietet und wie Sie wieder hineinkommen.
- [Installation](../self-hosting/installation.md): Installieren Sie Kaeso auf einem Server, mit dem Sie die App verbinden.

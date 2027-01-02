---
title: Kaeso-App für den Mac
nav: App für den Mac
description: Die Konsole im eigenen Mac-Fenster, ein Kaeso auf Ihrem Mac, Wechsel zwischen Ihren Installationen und Anmeldung im Browser.
order: 26
---

Die Kaeso-App für den Mac zeigt die Konsole jeder Installation, die Sie nutzen, in einem nativen Fenster, mit eigenen Menüs und Tastenkürzeln. Sie richtet auch ein eigenes Kaeso auf Ihrem Mac ein und betreibt es dort. Fügen Sie Ihre Installationen einmal hinzu und wechseln Sie dann mit ⇧⌘O zwischen ihnen.

![Die Kaeso-App für den Mac zeigt die Übersicht einer Organisation, mit den Fensterknöpfen und dem Titel der Seite auf einer Linie](images/mac-app-console.webp "Die App für den Mac: die Konsole in einem eigenen Fenster, mit den Fensterknöpfen und dem Titel der Seite auf einer Linie.")

## Bevor Sie beginnen

- Ein Mac mit macOS 14 Sonoma oder neuer.
- Für ein Kaeso auf diesem Mac: Docker Desktop, OrbStack oder Colima, mit 4 GB Arbeitsspeicher und 5 GB freiem Speicherplatz für Docker. Fehlt es, zeigt die App, woher Sie es bekommen.
- Für ein Kaeso, das schon läuft: seine Adresse, etwa `kaeso.example.com`.

## App installieren

1. Laden Sie `Kaeso-{{version}}.dmg` aus den Dateien des [neuesten Release von Kaeso](https://github.com/logicplanes/kaeso/releases/latest) auf GitHub herunter.
2. Öffnen Sie die Datei und ziehen Sie **Kaeso** auf **Applications**.
3. Öffnen Sie Kaeso aus Ihrem Programme-Ordner.

Die App öffnet sich mit zwei Wegen zum Anfangen: **Kaeso auf diesem Mac betreiben** und **Mit einem Kaeso verbinden**. Sie ist mit einer Developer ID signiert und notarisiert, daher öffnet macOS sie wie jede App eines bekannten Entwicklers.

### App selbst bauen

Um die App zu ändern, bauen Sie sie stattdessen aus dem Repository von Kaeso. Sie brauchen Xcode 26 oder neuer, [XcodeGen](https://github.com/yonaskolb/XcodeGen), Python 3.11 oder neuer und [rustup](https://rustup.rs), das den Befehl `kaeso` in der App baut. Installieren Sie XcodeGen und Python mit Homebrew und holen Sie den Code dieses Release:

```bash
brew install xcodegen python
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cd kaeso
```

Bauen Sie die App und packen Sie sie in ein Disk-Image. Das Skript signiert die App nur für diesen Mac und gibt den Pfad des Disk-Images aus, etwa `apps/desktop/build/release/Kaeso-{{version}}.dmg`:

```bash
apps/desktop/scripts/package.sh
```

Öffnen Sie das Disk-Image und ziehen Sie **Kaeso** auf **Applications**, wie oben. Eine selbst gebaute App sucht nie nach Updates, bauen Sie also jedes neue Release auf dieselbe Weise.

## Kaeso auf diesem Mac einrichten

Die App richtet ein ganzes Kaeso mit seinen Datenbanken in Docker auf Ihrem Mac ein. Sie brauchen weder Terminal noch Server.

1. Wählen Sie **Kaeso auf diesem Mac betreiben**, wenn sich die App zum ersten Mal öffnet. Später wählen Sie **Neues Kaeso auf diesem Mac …** am Fuß der Auswahl oder im Menü **Instanz**.
2. Wählen Sie **Einrichten**. Unter **Optionen** stehen der Name, zunächst `local`, und der Port, der erste freie ab 8080.
3. Die App startet Docker, falls es nicht läuft, lädt Kaeso und startet es. Das Laden dauert einige Minuten.
4. Erstellen Sie Ihr Konto auf der Seite, die sich öffnet.

![Die App richtet Kaeso ein: Docker ist gestartet, 147 von 419 MB sind geladen, und es dauert noch etwa 2 Minuten](images/mac-app-setting-up.webp "Kaeso wird eingerichtet: jeder Schritt, und wie lange das Laden noch dauert.")

Das Fenster können Sie währenddessen schließen. Das Kaeso-Symbol im Dock zeigt, wie weit es ist, und eine Mitteilung meldet, wenn Kaeso bereit ist; macOS fragt Sie einmal, ob Kaeso Mitteilungen senden darf. **Abbrechen** hält das Einrichten an. Was geladen ist, bleibt, und **Einrichten** macht dort weiter.

Dieses Kaeso antwortet nur auf Ihrem Mac, unter einer Adresse wie `http://localhost:8080`, und behält seine Daten dort. Es läuft weiter, wenn Sie die App beenden, und kommt wieder, sobald Docker startet, außer Sie haben es angehalten.

Die App und der [Befehl `kaeso`](../cli/local.md) verwalten dieselben Installationen: Eine, die Sie mit `kaeso up` angelegt haben, steht auch in der App, und der Befehl kennt die, die Sie hier einrichten. Im Terminal arbeitet `kaeso` weiter mit der [Instanz, die Sie gewählt haben](../cli/instance-list.md); `kaeso instance use local` wechselt zur neuen. In den Pfad Ihres Terminals legt die App `kaeso` nicht; [installieren Sie dafür den Befehl](../cli/install.md).

Ein Kaeso, das Sie in der App einrichten, erreicht Server auf Ihrem Mac wie LM Studio oder Ollama erst, wenn Sie es erlauben: mit **Server auf diesem Mac erreichen** unter **Optionen** oder [später in seinem Menü](#kaeso-auf-diesem-mac-verwalten). Seine Admins können dann [jeden Server auf Ihrem Mac](model-servers.md#auf-dem-eigenen-computer) erreichen.

### Docker holen

Auf einem Mac ohne Docker nennt die App Docker Desktop, OrbStack und Colima. Jeder Eintrag öffnet die Website in Ihrem Browser. Installieren und öffnen Sie eines davon, dann geht das Einrichten von selbst weiter.

### Stattdessen auf einem Server einrichten

Ein Kaeso auf Ihrem Mac ist für Sie allein. Für ein Team wählen Sie **Stattdessen auf einem Server einrichten** und geben Ihre Domain ein: Die App zeigt den Befehl für den Server, und **Verbinden** fügt diese Installation danach hinzu. Einzelheiten stehen in der [Installationsanleitung](../self-hosting/installation.md).

## Kaeso auf diesem Mac verwalten

Klicken Sie es in der Auswahl bei gedrückter Ctrl-Taste an, oder öffnen Sie das Menü **Instanz**, während Sie es nutzen:

- **Starten**, **Anhalten** und **Neu starten**. Ein angehaltenes Kaeso behält seine Daten, und auch seine Seite in der App hat einen Knopf **Starten**.
- **Auf … aktualisieren** erscheint, wenn es ein neueres Release gibt, daneben **Neu in …**. Kaeso startet für das Update neu. Verlangt ein Release Schritte von Hand, zeigt die App sie zuerst.
- **Updates automatisch installieren** ist aus, bis Sie es einschalten. Dann installiert die App ein neues Release von selbst, sobald sie 10 Minuten im Hintergrund war und nichts anderes im Gang ist. Kaeso startet dafür neu, und Anfragen, die in diesem Moment laufen, brechen ab. Ein Release, das Schritte von Hand verlangt, wartet auf Sie. Der Schalter fehlt, wo der [Updater](../self-hosting/upgrades.md#der-updater) von Kaeso selbst läuft.
- **Server auf diesem Mac erreichen** lässt seine eigenen Anbieter und MCP-Server auf Server wie LM Studio oder Ollama zugreifen. Anfangs ist das aus, und vor dem Einschalten sagt die App, was es öffnet. Kaeso startet dafür neu. Haben Sie die `compose.override.yaml` in seinem Ordner von Hand geändert, ist die Wahl abgeblendet, und Sie ändern es dort.
- **Protokolle anzeigen** öffnet ein Fenster mit den Zeilen aller Dienste, sobald sie kommen. Wählen Sie einen Dienst, suchen Sie oder sichern Sie die Zeilen in eine Datei.
- **API-Adresse kopieren** kopiert die Adresse für Ihre Werkzeuge, etwa `http://localhost:8080/v1`.
- **Im Finder zeigen** zeigt den Ordner mit den Einstellungen.
- **Löschen …** lässt Sie zuerst den Namen eingeben.

In der App hat auch seine Konsole **Jetzt aktualisieren** und dieselbe Wahl, unter **Einstellungen** › **Instanz** › **Updates**. Die App zeigt, wie das Update vorankommt, und öffnet danach wieder die Konsole.

> [!WARNING]
> **Löschen …** entfernt Benutzer, Schlüssel, Einstellungen und Anfrageprotokolle dieses Kaeso endgültig. Nichts stellt sie wieder her.

Beenden Sie die App, während sie ein Kaeso einrichtet oder eine Version lädt, fragt sie zuerst nach. **Beenden** bricht die Arbeit sauber ab, und beim nächsten Mal geht sie dort weiter. Alles andere erledigt die App noch, bevor sie sich beendet, etwa das Anhalten, Neustarten oder Löschen. Dauert das länger als eine Minute, fragt sie, ob sie sich trotzdem beenden soll.

## Instanz hinzufügen

Eine Instanz ist eine Kaeso-Installation in der App.

1. Öffnen Sie die Auswahl mit ⇧⌘O. Öffnet sich die App zum ersten Mal, wählen Sie **Mit einem Kaeso verbinden**.
2. Geben Sie die Adresse der Installation ein, etwa `kaeso.example.com`, und drücken Sie den Zeilenschalter.
3. Die App prüft, ob dort Kaeso antwortet, fügt die Instanz hinzu und öffnet ihre Anmeldeseite.

![Die Seite Mit einem Kaeso verbinden mit der eingegebenen Adresse kaeso.example.com und einer Zeile darunter, die anbietet, die Adresse hinzuzufügen](images/mac-app-add-instance.webp "Instanz hinzufügen: Adresse eingeben und den Zeilenschalter drücken.")

Eine Adresse ohne `https://` oder `http://` verwendet HTTPS. Adressen auf diesem Mac oder im lokalen Netz, etwa `localhost`, `kaeso.local` oder `192.168.1.20`, verwenden HTTP, solange Sie nicht `https://` eingeben. Die App benennt die Instanz nach ihrer Adresse, etwa **Example** für `kaeso.example.com`.

Am Fuß der Auswahl fügt **Demo ausprobieren** die schreibgeschützte Demo von Kaeso hinzu, und **Neues Kaeso auf diesem Mac …** [richtet ein eigenes ein](#kaeso-auf-diesem-mac-einrichten).

## Zwischen Instanzen wechseln

Drücken Sie ⇧⌘O oder wählen Sie **Wechseln** im Menü Ihres Bildes, unten in der Seitenleiste der Konsole. Tippen Sie, um nach Name oder Adresse zu filtern, wählen Sie eine Instanz mit den Pfeiltasten und drücken Sie den Zeilenschalter. Esc bringt Sie zurück zur Instanz, von der Sie kamen; die Liste markiert sie mit **Aktuell**.

![Die Instanzauswahl mit drei Instanzen: Example, mit Aktuell markiert, Staging und Local, das auf diesem Mac läuft](images/mac-app-instance-selector.webp "Die Auswahl listet Ihre Instanzen. Bei einer auf diesem Mac steht, ob sie läuft.")

Sie können eine Instanz auch im Menü **Instanz** öffnen, im Menü des Kaeso-Symbols im Dock oder mit ⌘1 bis ⌘9 für die ersten neun.

Die vier zuletzt genutzten Instanzen bleiben geladen, sodass der Wechsel zurück sofort geht. Die App startet mit der zuletzt genutzten Instanz oder mit der Auswahl, wenn Sie sie offen gelassen haben.

Um eine Instanz umzubenennen oder zu entfernen, klicken Sie sie in der Auswahl bei gedrückter Ctrl-Taste an und wählen im Menü **Umbenennen …** oder **Entfernen …**. Der Name erscheint nur in der App. Dasselbe Menü enthält **Im Browser öffnen** und **Adresse kopieren**. Bei einem Kaeso auf diesem Mac stehen statt **Entfernen …** [seine Befehle](#kaeso-auf-diesem-mac-verwalten) darin.

Wenn Sie das Fenster schließen, läuft die App weiter; ein Klick auf ihr Symbol im Dock holt es zurück.

## Anmelden

Die App meldet Sie in Ihrem Standardbrowser an, wo Single Sign-on, Passkeys und Ihr Passwortmanager wie gewohnt funktionieren.

![Die Anmeldeseite einer Instanz in der App mit dem Knopf Im Browser fortfahren und einem Link zur Anmeldung mit Passwort](images/mac-app-sign-in.webp "Die Anmeldeseite in der App: Im Browser fortfahren übergibt die Anmeldung an Ihren Standardbrowser.")

1. Wählen Sie auf der Anmeldeseite der Instanz in der App **Im Browser fortfahren**.
2. Melden Sie sich im Browser an, wenn Sie dort noch nicht angemeldet sind.
3. Der Browser fragt „Die Kaeso-App als … öffnen?“, mit Ihrem Namen und Ihrer E-Mail-Adresse. Wählen Sie **Kaeso öffnen**.

Die App kommt nach vorn und zeigt die Konsole, angemeldet.

```mermaid
sequenceDiagram
  accTitle: Anmeldung über den Browser
  accDescr: Die App öffnet die Anmeldung der Installation im Browser. Nach Ihrer Bestätigung gibt die Installation dem Browser einen Einmalcode, der Browser reicht ihn an die App weiter, und die App tauscht ihn gegen eine eigene Sitzung.
  participant A as App
  participant B as Browser
  participant K as Kaeso-Installation
  A->>B: Anmeldung mit einer Aufgabe öffnen
  B->>K: Anmelden, falls nötig
  B->>K: Kaeso öffnen: Code anfordern
  K-->>B: Einmalcode, 60 Sekunden gültig
  B-->>A: Code an die App übergeben
  A->>K: Code und das Geheimnis der App
  K-->>A: Eine neue Sitzung für die App
```

Der Code gilt einmal, 60 Sekunden lang, und nur zusammen mit einem Geheimnis, das die App nie verlässt. Die Sitzung der App ist eine eigene: Sie erscheint unter **Einstellungen** › **Konto** › **Sitzungen**, und eine Abmeldung im Browser meldet die App nicht ab. **Abbrechen** im Browser oder das Schließen des Tabs lässt die App, wie sie war.

Auf Installationen mit Anmeldung im Browser läuft Single Sign-on nie in der App. Wenn eine Seite zu einem Identitätsanbieter wechselt, startet die App stattdessen die Anmeldung im Browser.

### Bestätigen, dass Sie es sind

Vor einer heiklen Aktion, etwa dem Rotieren eines Schlüssels, bittet die Konsole Sie zu bestätigen, dass Sie es sind. Wählen Sie in der App **Im Browser fortfahren**. Ist Ihre Anmeldung im Browser älter, als die Installation erlaubt, melden Sie sich dort erneut an und wählen dann **Bestätigen**. Die App macht mit dem weiter, was Sie gerade getan haben, auf derselben Seite. Hat Ihr Konto ein Passwort, bestätigen Sie mit **Stattdessen Ihr Passwort verwenden** direkt in der App.

### Bei anderen Diensten anmelden

Wenn Sie ein ChatGPT- oder Grok-Konto oder einen MCP-Server verbinden, öffnet die App diese Anmeldung in Ihrem Standardbrowser. Dort funktionieren Ihre Passkeys, Ihre gespeicherten Passwörter, die Konten, bei denen Sie schon angemeldet sind, und die Anmeldung mit Apple oder Google. Die Seite in der App zeigt das Ergebnis von selbst.

- **ChatGPT** endet auf einer Seite, die nicht laden kann. Kopieren Sie ihre Adresse aus der Adressleiste des Browsers und fügen Sie sie in der App ein.
- **Ein MCP-Server** schickt den Browser zurück zu Kaeso. Sind Sie dort nicht bei Kaeso angemeldet, melden Sie sich mit dem Konto an, das Sie in der App verwenden. Niemand sonst kann eine Anmeldung abschließen, die Sie gestartet haben.

Auf einer älteren Installation öffnet sich die Anmeldung bei einem MCP-Server in der App, weil dort nur die App bei Kaeso angemeldet ist.

### Installationen ohne Anmeldung im Browser

Ältere Installationen zeigen kein **Im Browser fortfahren**. Melden Sie sich auf der Seite in der App mit Ihrem Passwort oder über Single Sign-on an. Ein Anmeldelink aus einer E-Mail öffnet sich in Ihrem Browser, nicht in der App.

## Konsole in der App nutzen

Oben im Fenster steht alles auf einer Linie: die Fensterknöpfe, der Knopf für die Seitenleiste, Zurück und Vor und der Titel der Seite mit ihren Tabs und Knöpfen. Darunter liegen die schmale Leiste und eine Karte mit den Seiten und dem Inhalt. Ziehen Sie an einer leeren Stelle der Linie oder der schmalen Leiste, um das Fenster zu bewegen, oder doppelklicken Sie darauf, um es zu zoomen. Auch eine Einstellungsseite hat ihren Namen auf der Linie.

Der Knopf für die Seitenleiste oder `[` blendet die Seiten aus und lässt die schmale Leiste stehen; auf der Linie bewegt sich dabei nichts. In einem Fenster unter 960 Pixeln ist neben dem Inhalt kein Platz für die Seiten: Der Knopf blendet sie über dem Inhalt ein, und ein zweiter Klick auf ihn oder auf eine der Seiten blendet sie wieder aus. Ist das Fenster wieder breiter, sind sie so, wie Sie sie gelassen haben. Im Vollbild behält alles außer den Fensterknöpfen seinen Platz.

Halten Sie den Knopf für Zurück oder Vor gedrückt, um eine Seite aus einer Liste zu wählen, oder wischen Sie mit zwei Fingern.

- **Andere Websites.** Ein Link zu einer anderen Website öffnet sich in Ihrem Standardbrowser, ebenso jeder Link, für den Sie bei gedrückter Control-Taste **Link im Browser öffnen** wählen. Eine Seite einer anderen Website im Fenster, etwa die eines Identitätsanbieters, zeigt ihre Adresse in einer Leiste oben. Auch die Anmeldung bei einem anderen Dienst [öffnet sich dort](#bei-anderen-diensten-anmelden). Eine Seite der Installation, die die Konsole in einem eigenen Fenster öffnet, ist ein kleines Fenster der App.
- **Andere Apps.** Ein E-Mail-Link öffnet Ihre Mail-App. Ein Link zur Adresse einer anderen App, etwa **Zu VS Code hinzufügen**, zu einer Datei oder einer Netzwerkfreigabe, fragt zuerst mit **Diese Adresse in einer anderen App öffnen?** und der Adresse; es öffnet sich nichts, bis Sie **Öffnen** wählen.
- **Downloads** landen in Ihrem Ordner „Downloads“. Eine Datei, deren Name schon vergeben ist, bekommt eine Nummer, etwa `usage 2.csv`.
- **Zoomen** Sie mit ⌘+, ⌘- und ⌘0. Jede Instanz merkt sich ihren Zoom.
- **Suchen** Sie Text auf der Seite mit ⌘F, und **drucken** Sie die Seite mit ⌘P.
- **Im Browser öffnen** öffnet die Seite, auf der Sie sind, in Ihrem Standardbrowser, und **Adresse kopieren** kopiert ihre Adresse. Beides steht im Menü **Instanz**.
- **Coding-Tools.** **Coding-Tool anbinden** auf der Seite **API-Schlüssel** eines Projekts zeigt den Befehl `kaeso setup`, den Sie in einem Terminal ausführen; die App ändert die Einstellungen Ihrer Coding-Tools nicht selbst ([Coding-Tools anbinden](../cli/setup.md)).

## Aussehen der Seitenleiste wählen

In der App hat **Einstellungen** › **Konto** › **Darstellung** zwei weitere Zeilen, die Browser nicht zeigen:

- **Seitenleiste**: wie die schmale Leiste und der Rand des Fensters aussehen, die den Inhalt einrahmen. **Durchscheinend** lässt den Schreibtisch hindurchscheinen, wie durch die Seitenleiste im Finder. **Deckend** verwendet die eigenen Farben der Konsole.
- **Transparenz**: wie viel vom Schreibtisch hindurchscheint, von 0 bis 100 %, anfangs 50 %. **Deckend** zeigt nichts davon.

![Die Seite Darstellung in der App mit den Zeilen für Design, Sprache, Seitenleiste und Transparenz](images/mac-app-appearance.webp "Darstellung in der App: Seitenleiste und Transparenz sind die zwei Zeilen, die Browser nicht zeigen.")

Mit ⌘, öffnen Sie die Seite. Die App speichert beides auf diesem Mac für jede Instanz. Das Fenster folgt dem **Design** der Konsole, und **System** folgt macOS.

## Updates der App wählen

Die App sucht einmal am Tag nach einer neuen Version. **Kaeso** › **Nach Updates suchen …** sucht sofort und meldet, wenn es nichts Neueres gibt.

In der App zeigt **Einstellungen** › **Konto** › **Desktop**, das Browser nicht zeigen, die Version der App, **Nach Updates suchen**, das wie der Menübefehl sofort sucht, und einen Schalter, **Updates automatisch installieren**:

- **Ein**, anfangs: Die App lädt eine neue Version im Hintergrund und installiert sie, wenn Sie die App beenden. Bleibt die App offen, installiert sie die neue Version, sobald sie 10 Minuten im Hintergrund war und einige Minuten niemand den Mac benutzt hat. Danach öffnet sie sich wieder mit derselben Instanz, Seite und demselben Fenster, und die App, die Sie zuletzt benutzt haben, bleibt vorne. Sie wartet, solange auf einer Seite ein Dialog offen ist oder Text steht, den Sie getippt haben, und solange ein Download läuft.
- **Aus**: Die App fragt zuerst. Ein Fenster zeigt die neue Version und was neu ist. **Installieren** lädt und installiert sie und öffnet die App wieder, **Später erinnern** fragt am nächsten Tag erneut, und **Diese Version überspringen** fragt erst bei einer späteren Version wieder, oder wenn Sie **Nach Updates suchen …** wählen. Kreuzen Sie in diesem Fenster **Updates in Zukunft automatisch laden und installieren** an, schaltet das den Schalter ein.

Die App speichert die Wahl auf diesem Mac für jede Instanz. Ein Update, das sie geladen hat, bevor Sie den Schalter ausgeschaltet haben, installiert sie, wenn Sie die App beenden.

Die App nimmt Updates nur aus den stabilen Releases von Kaeso auf GitHub an, und nur mit der Signatur von Kaeso. Eine Vorabversion installiert sie nie.

## Tastenkürzel

Die eigenen Tastenkürzel der Konsole, etwa ⌘K, funktionieren auch in der App ([In der Konsole zurechtfinden](index.md#in-der-konsole-zurechtfinden)).

### Instanzen

| Tastenkürzel | Wirkung |
| --- | --- |
| ⇧⌘O | Instanz wechseln |
| ⌘1 bis ⌘9 | Eine der ersten neun Instanzen öffnen |
| ⇧⌘N | Instanz hinzufügen |
| ⌥⌘O | Seite im Browser öffnen |
| ⌥⇧⌘C | Adresse der Seite kopieren |

### Seiten

| Tastenkürzel | Wirkung |
| --- | --- |
| ⌘[ und ⌘] | Zurück und vor |
| ⌘R | Seite neu laden |
| ⇧⌘R | Von der Instanz neu laden, ohne Cache |
| ⌘F | Auf der Seite suchen |
| ⌘G und ⇧⌘G | Zum nächsten oder vorherigen Treffer |
| ⌘E | Den markierten Text suchen |
| ⌘+, ⌘- und ⌘0 | Vergrößern, verkleinern und Originalgröße |
| ⌘P | Seite drucken |

### Das Fenster

| Tastenkürzel | Wirkung |
| --- | --- |
| ⌃⌘S | Seitenleiste ein- oder ausblenden |
| ⌘, | Einstellungen zur Darstellung öffnen |
| ⌃⌘F | Vollbild ein oder aus |
| ⌘W | Fenster schließen |
| ⌘? | Diese Seite öffnen |

### Die Instanzauswahl

| Tastenkürzel | Wirkung |
| --- | --- |
| ↑ und ↓ | Instanz wählen |
| Zeilenschalter | Öffnen, oder die eingegebene Adresse hinzufügen |
| ⌘-Zeilenschalter | Adresse hinzufügen, obwohl kein Kaeso antwortete |
| Esc | Eingabe löschen oder Auswahl schließen |

## Datenschutz

Jede Instanz hat eigene Cookies, eigenen Speicher und Cache, getrennt von den anderen Instanzen und Ihren Browsern. Sie können bei mehreren Installationen gleichzeitig angemeldet sein, auch als verschiedene Personen.

Wenn Sie eine Instanz entfernen, löscht die App ihre Cookies und ihren Speicher und vergisst ihre Adresse. Die Installation und Ihr Konto ändern sich nicht. Die Sitzung der App bleibt unter **Einstellungen** › **Konto** › **Sitzungen**, bis sie abläuft; beenden Sie sie dort, um sie sofort abzumelden ([Andere Browser abmelden](account.md#andere-browser-abmelden)).

Die App verbindet sich nur mit den Instanzen, die Sie hinzufügen, und mit GitHub, um nach Updates zu suchen. Beim Einrichten oder Aktualisieren eines Kaeso auf diesem Mac lädt sie außerdem Kaeso von GitHub und seine Datenbanken von Docker Hub. Nur die eigenen Seiten einer Instanz dürfen das Mikrofon nutzen, um im Playground einen Prompt aufzunehmen, nachdem macOS Sie gefragt hat.

## Probleme beheben

### „‚Local‘ liegt in OrbStack“ oder „‚Local‘ liegt in einem anderen Docker“

Sie haben dieses Kaeso in einem Docker eingerichtet, und dieser Mac nutzt jetzt ein anderes, in dem seine Daten fehlen. Die App hat nichts gestartet, also ist nichts verloren. Starten Sie das Docker, das sie nennt, oder starten Sie es neu, falls es schon läuft, und wählen Sie **Erneut versuchen**.

### „Unter dieser Adresse antwortet keine Kaeso-Installation.“

Unter der Adresse antwortet etwas, aber nicht Kaeso, etwa ein Proxy vor der Installation, der zuerst eine Anmeldung verlangt.

1. Öffnen Sie die Adresse in Ihrem Browser und prüfen Sie, ob sie die Anmeldeseite der Konsole zeigt.
2. Wenn ja, wählen Sie in der Auswahl **Trotzdem hinzufügen** oder drücken Sie ⌘-Zeilenschalter.

### „Diese Adresse ist nicht erreichbar.“

Der Name löst sich nicht auf, der Server läuft nicht, ein VPN ist aus, oder dem Zertifikat wird nicht vertraut. Öffnen Sie die Adresse in Safari, das denselben Zertifikaten vertraut wie die App, beheben Sie, was es meldet, und drücken Sie in der Auswahl erneut den Zeilenschalter.

### Die Auswahl bietet keine `http://`-Adresse zum Hinzufügen an

Die App öffnet öffentliche Adressen nur über HTTPS; einfaches HTTP funktioniert nur auf diesem Mac und im lokalen Netz. Stellen Sie die Installation über HTTPS bereit ([Domains und TLS](../self-hosting/domains-and-tls.md)) oder geben Sie ihre Adresse im lokalen Netz ein.

### Der Browser fragt nicht, ob er Kaeso öffnen soll

Ein Anmeldelink aus einer E-Mail öffnet einen neuen Tab, der nicht weiß, dass die App gefragt hat. Wählen Sie in der App erneut **Im Browser fortfahren**: Der Browser ist jetzt angemeldet und fragt sofort.

### „Diese Anmeldung ist abgelaufen oder wurde schon verwendet; beginnen Sie in der App von vorn.“

Der Code war älter als 60 Sekunden oder wurde schon verwendet. Wählen Sie in der App **Erneut versuchen**.

### „Ihr Browser ist bei einem anderen Konto angemeldet; melden Sie sich dort als … an und versuchen Sie es erneut.“

Der Browser hat eine andere Person bestätigt als die, die in der App angemeldet ist. Melden Sie sich im Browser ab, dort als die genannte Person an und wählen Sie in der App **Erneut versuchen**.

### „kaeso.example.com ist nicht erreichbar“

Die Installation antwortet nicht, oder dieser Mac ist offline. Die App versucht es weiter, erst bald, dann einmal pro Minute, und zeigt die Konsole, sobald die Installation antwortet. Wählen Sie **Erneut versuchen**, um sofort neu zu laden, oder **Instanz wechseln …**, um eine andere Instanz zu öffnen.

## Nächste Schritte

- [Konto und Sprache](account.md): Schützen Sie Ihr Konto und wählen Sie Design und Sprache.
- [Anmeldung und Single Sign-on](../self-hosting/sign-in.md): Sehen Sie, was die Anmeldeseite anbietet und wie Sie wieder hineinkommen.
- [Installation](../self-hosting/installation.md): Installieren Sie Kaeso auf einem Server, mit dem Sie die App verbinden.

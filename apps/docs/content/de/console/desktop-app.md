---
title: Kaeso-App für den Mac
nav: App für den Mac
description: Nutzen Sie die Konsole in einem eigenen Mac-Fenster, wechseln Sie zwischen Ihren Kaeso-Installationen und melden Sie sich im Browser an.
order: 26
---

Die Kaeso-App für den Mac zeigt die Konsole jeder Installation, die Sie nutzen, in einem nativen Fenster, mit eigener Seitenleiste, eigenen Menüs und Tastenkürzeln. Fügen Sie Ihre Installationen einmal hinzu und wechseln Sie dann mit ⇧⌘O zwischen ihnen.

![Die Kaeso-App für den Mac zeigt die Übersicht einer Organisation, mit den Fensterknöpfen im Kopf der Seitenleiste der Konsole](images/mac-app-console.webp "Die App für den Mac: die Konsole in einem eigenen Fenster, mit den Fensterknöpfen im Kopf der Seitenleiste.")

## Bevor Sie beginnen

- Ein Mac mit macOS 14 Sonoma oder neuer. Die Seitenleiste in Liquid Glass braucht macOS 26 Tahoe oder neuer.
- Die Adresse einer Kaeso-Installation, etwa `kaeso.example.com`. Ohne eine probieren Sie die Demo aus.

## App installieren

1. Laden Sie `Kaeso-{{version}}.dmg` aus den Dateien des [neuesten Release von Kaeso](https://github.com/logicplanes/kaeso/releases/latest) auf GitHub herunter.
2. Öffnen Sie die Datei und ziehen Sie **Kaeso** auf **Applications**.
3. Öffnen Sie Kaeso aus Ihrem Programme-Ordner.

Die App öffnet sich mit der Instanzauswahl. Sie ist mit einer Developer ID signiert und notarisiert, daher öffnet macOS sie wie jede App eines bekannten Entwicklers.

### App selbst bauen

Um die App zu ändern, bauen Sie sie stattdessen aus dem Repository von Kaeso. Sie brauchen Xcode 26 oder neuer, [XcodeGen](https://github.com/yonaskolb/XcodeGen) und Python 3.11 oder neuer. Installieren Sie XcodeGen und Python mit Homebrew und holen Sie den Code dieses Release:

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

## Instanz hinzufügen

Eine Instanz ist eine Kaeso-Installation in der App.

1. Öffnen Sie die Auswahl mit ⇧⌘O. Beim ersten Start öffnet die App sie von selbst.
2. Geben Sie die Adresse der Installation ein, etwa `kaeso.example.com`, und drücken Sie den Zeilenschalter.
3. Die App prüft, ob dort Kaeso antwortet, fügt die Instanz hinzu und öffnet ihre Anmeldeseite.

![Die Instanzauswahl mit der eingegebenen Adresse kaeso.example.com und einer Zeile darunter, die anbietet, die Adresse hinzuzufügen](images/mac-app-add-instance.webp "Instanz hinzufügen: Adresse eingeben und den Zeilenschalter drücken.")

Eine Adresse ohne `https://` oder `http://` verwendet HTTPS. Adressen auf diesem Mac oder im lokalen Netz, etwa `localhost`, `kaeso.local` oder `192.168.1.20`, verwenden HTTP, solange Sie nicht `https://` eingeben. Die App benennt die Instanz nach ihrer Adresse, etwa **Example** für `kaeso.example.com`.

Am Fuß der Auswahl fügt **Demo ausprobieren** die schreibgeschützte Demo von Kaeso hinzu, und **Kaeso installieren** öffnet die [Installationsanleitung](../self-hosting/installation.md).

## Zwischen Instanzen wechseln

Drücken Sie ⇧⌘O oder wählen Sie **Wechseln** im Kontomenü am Fuß der Seitenleiste der Konsole. Tippen Sie, um nach Name oder Adresse zu filtern, wählen Sie eine Instanz mit den Pfeiltasten und drücken Sie den Zeilenschalter. Esc bringt Sie zurück zur Instanz, von der Sie kamen; die Liste markiert sie mit **Aktuell**.

![Die Instanzauswahl über der Konsole mit der Instanz Example, ihrer Adresse und der Markierung Aktuell](images/mac-app-instance-selector.webp "Die Auswahl listet Ihre Instanzen; die, von der Sie kommen, ist mit Aktuell markiert.")

Sie können eine Instanz auch im Menü **Instanz** öffnen, im Menü des Kaeso-Symbols im Dock oder mit ⌃⌘1 bis ⌃⌘9 für die ersten neun.

Die vier zuletzt genutzten Instanzen bleiben geladen, sodass der Wechsel zurück sofort geht. Die App startet mit der zuletzt genutzten Instanz oder mit der Auswahl, wenn Sie sie offen gelassen haben.

Um eine Instanz umzubenennen oder zu entfernen, klicken Sie sie in der Auswahl bei gedrückter Ctrl-Taste an und wählen im Menü **Umbenennen …** oder **Entfernen …**. Der Name erscheint nur in der App. Dasselbe Menü enthält **Im Browser öffnen** und **Adresse kopieren**.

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

Der Code gilt einmal, 60 Sekunden lang, und nur zusammen mit einem Geheimnis, das die App nie verlässt. Die Sitzung der App ist eine eigene: Sie erscheint unter **Konto** › **Sitzungen**, und eine Abmeldung im Browser meldet die App nicht ab. **Abbrechen** im Browser oder das Schließen des Tabs lässt die App, wie sie war.

Auf Installationen mit Anmeldung im Browser läuft Single Sign-on nie in der App. Wenn eine Seite zu einem Identitätsanbieter wechselt, startet die App stattdessen die Anmeldung im Browser.

### Bestätigen, dass Sie es sind

Vor einer heiklen Aktion, etwa dem Rotieren eines Schlüssels, bittet die Konsole Sie zu bestätigen, dass Sie es sind. Wählen Sie in der App **Im Browser fortfahren**. Ist Ihre Anmeldung im Browser älter, als die Installation erlaubt, melden Sie sich dort erneut an und wählen dann **Bestätigen**. Die App macht mit dem weiter, was Sie gerade getan haben, auf derselben Seite. Hat Ihr Konto ein Passwort, bestätigen Sie mit **Stattdessen Ihr Passwort verwenden** direkt in der App.

### Installationen ohne Anmeldung im Browser

Ältere Installationen zeigen kein **Im Browser fortfahren**. Melden Sie sich auf der Seite in der App mit Ihrem Passwort oder über Single Sign-on an. Ein Anmeldelink aus einer E-Mail öffnet sich in Ihrem Browser, nicht in der App.

## Konsole in der App nutzen

Die Fensterknöpfe sitzen im Kopf der Seitenleiste, neben dem Knopf für die Seitenleiste. Die Uhr, Zurück und Vor stehen dort, wo die erste Zeile der Seitenleiste endet, oder neben dem Knopf für die Seitenleiste, solange sie ausgeblendet ist, und im Vollbild behalten diese Knöpfe ihren Platz über der Seitenleiste. Halten Sie den Knopf für Zurück oder Vor gedrückt, um eine Seite aus einer Liste zu wählen, oder wischen Sie mit zwei Fingern.

- **Andere Websites.** Ein Link zu einer anderen Website öffnet sich in Ihrem Standardbrowser, ebenso jeder Link, für den Sie bei gedrückter Control-Taste **Link im Browser öffnen** wählen; einen Link der Konsole öffnet ⌘-Klick in einem neuen Tab. Eine Seite einer anderen Website im Fenster, etwa die eines Identitätsanbieters, zeigt ihre Adresse in einer Leiste oben. Fenster, die die Konsole selbst öffnet, etwa die Anmeldung bei einem Anbieter, öffnen sich als kleine Fenster der App.
- **Andere Apps.** Ein E-Mail-Link öffnet Ihre Mail-App. Ein Link zur Adresse einer anderen App, etwa **Zu VS Code hinzufügen**, zu einer Datei oder einer Netzwerkfreigabe, fragt zuerst mit **Diese Adresse in einer anderen App öffnen?** und der Adresse; es öffnet sich nichts, bis Sie **Öffnen** wählen.
- **Downloads** landen in Ihrem Ordner „Downloads“. Eine Datei, deren Name schon vergeben ist, bekommt eine Nummer, etwa `usage 2.csv`.
- **Zoomen** Sie mit ⌘+, ⌘- und ⌘0. Jede Instanz merkt sich ihren Zoom.
- **Suchen** Sie Text auf der Seite mit ⌘F, und **drucken** Sie die Seite mit ⌘P.
- **Im Browser öffnen** öffnet die Seite, auf der Sie sind, in Ihrem Standardbrowser, und **Adresse kopieren** kopiert ihre Adresse. Beides steht im Menü **Instanz**.
- **Coding-Tools.** **Coding-Tool anbinden** auf der Seite **API-Schlüssel** eines Projekts zeigt den Befehl `kaeso setup`, den Sie in einem Terminal ausführen; die App ändert die Einstellungen Ihrer Coding-Tools nicht selbst ([Coding-Tools anbinden](../cli/setup.md)).

## Seiten in Tabs öffnen

Jede Instanz hält ihre Seiten in Tabs in der Titelleiste, ab dem linken Rand der Seite neben der Seitenleiste. Jeder Tab ist so breit wie die anderen, mit dem Symbol der Seite aus der Seitenleiste und ihrem Namen, bei der Seite eines Projekts gefolgt von dem des Projekts, und der Tab vorn hebt sich von der Leiste ab. Der Wechsel geschieht sofort, und die Seitenleiste bleibt, wie sie ist.

- **Tab öffnen** mit ⌘T oder dem **+** nach den Tabs: Er öffnet sich am Ende der Reihe mit der Startseite der Instanz.
- **Link in neuem Tab öffnen**: Klicken Sie bei gedrückter ⌘-Taste auf einen Link der Konsole, klicken Sie mit der mittleren Maustaste darauf, oder klicken Sie bei gedrückter Control-Taste darauf und wählen Sie **Link in neuem Tab öffnen**. Der Tab öffnet sich hinter dem vorderen; mit ⇧⌘-Klick kommt er nach vorn.
- **Tabs wechseln** Sie per Klick, mit ⌃Tab und ⌃⇧Tab oder mit ⌘1 bis ⌘8 für einen Tab nach seinem Platz und ⌘9 für den letzten. Passen nicht alle Tabs in die Leiste, listet das **⌄** an ihrem Ende alle auf.
- **Tab verschieben** Sie, indem Sie ihn entlang der Leiste ziehen.
- **Tab schließen** mit seinem **×**, das erscheint, wenn der Zeiger darauf steht, mit der mittleren Maustaste oder mit ⌘W. ⇧⌘T öffnet den zuletzt geschlossenen Tab wieder. Wenn Sie den letzten Tab schließen, schließt sich das Fenster.
- **Bei gedrückter Control-Taste auf einen Tab klicken** bietet **Tab schließen**, **Andere Tabs schließen**, **Tab duplizieren** und **Link kopieren**.

Zurück und Vor und die Listen, die sie zeigen, wenn Sie sie gedrückt halten, folgen den Seiten des Tabs vorn. Die Uhr daneben listet die letzten 15 Seiten, die Sie in den Tabs der Instanz geöffnet haben; wählen Sie eine, um zu ihr zurückzukehren. In einem schmalen Fenster teilen sich die Tabs die Leiste der Konsole; die, die nicht passen, stehen im **⌄**.

Jeder Tab behält seine Seite, wie Sie sie verlassen haben: ihre Filter, wie weit sie gescrollt war, eine geöffnete Anfrage und eine Antwort, die im Playground noch eintrifft. Die acht Tabs, die Sie zuletzt angesehen haben, bleiben bereit; ein anderer Tab baut seine Seite aus dem, was die App schon geladen hat, neu auf, wenn Sie ihn wählen, so weit gescrollt wie zuvor. Die Tabs teilen die Anmeldung der Instanz. Jede Instanz hat ihre eigenen Tabs, und die App öffnet sie beim nächsten Start wieder dort, wo Sie waren.

## Aussehen der Seitenleiste wählen

In der App hat **Konto** › **Darstellung** zwei weitere Zeilen, die Browser nicht zeigen:

- **Seitenleiste**: **Durchscheinend** lässt den Schreibtisch durch die Seitenleiste scheinen, wie im Finder. **Liquid Glass**, ab macOS 26, lässt die Seitenleiste als Glasfläche schweben, mit der Seite als Karte daneben. **Deckend** verwendet die eigenen Farben der Konsole.
- **Transparenz**: wie viel vom Schreibtisch durch die Seitenleiste scheint, von 0 bis 100 %, anfangs 50 %. **Deckend** zeigt nichts davon.

![Die Seite Darstellung in der App mit den Zeilen für Design, Sprache, Seitenleiste und Transparenz](images/mac-app-appearance.webp "Darstellung in der App: Seitenleiste und Transparenz sind die zwei Zeilen, die Browser nicht zeigen.")

Mit ⌘, öffnen Sie die Seite. Die App speichert beides auf diesem Mac für jede Instanz. Das Fenster folgt dem **Design** der Konsole, und **System** folgt macOS.

## Updates der App wählen

Die App sucht einmal am Tag nach einer neuen Version. **Kaeso** › **Nach Updates suchen …** sucht sofort und meldet, wenn es nichts Neueres gibt.

In der App zeigt **Konto** › **Desktop**, das Browser nicht zeigen, die Version der App, **Nach Updates suchen**, das wie der Menübefehl sofort sucht, und einen Schalter, **Updates automatisch installieren**:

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
| ⌃⌘1 bis ⌃⌘9 | Eine der ersten neun Instanzen öffnen |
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

### Tabs

| Tastenkürzel | Wirkung |
| --- | --- |
| ⌘T | Neuen Tab öffnen |
| ⌘W | Tab schließen |
| ⇧⌘T | Zuletzt geschlossenen Tab wieder öffnen |
| ⌃Tab und ⌃⇧Tab | Nächsten oder vorherigen Tab anzeigen |
| ⌘1 bis ⌘9 | Einen Tab nach seinem Platz anzeigen, mit ⌘9 den letzten |

### Das Fenster

| Tastenkürzel | Wirkung |
| --- | --- |
| ⌃⌘S | Seitenleiste ein- oder ausblenden |
| ⌘, | Einstellungen zur Darstellung öffnen |
| ⌃⌘F | Vollbild ein oder aus |
| ⇧⌘W | Fenster schließen |
| ⌘? | Diese Seite öffnen |

### Die Instanzauswahl

| Tastenkürzel | Wirkung |
| --- | --- |
| ↑ und ↓ | Instanz wählen |
| Zeilenschalter | Öffnen, oder die eingegebene Adresse hinzufügen |
| ⌘-Zeilenschalter | Adresse hinzufügen, obwohl kein Kaeso antwortete |
| Esc | Eingabe löschen oder Auswahl schließen |

## Datenschutz

Jede Instanz hat eigene Cookies, eigenen Speicher und Cache, getrennt von den anderen Instanzen und Ihren Browsern. Die Adressen und Titel der Tabs einer Instanz und die zuletzt darin geöffneten Seiten behält die App auf diesem Mac und vergisst sie, wenn Sie die Instanz entfernen. Sie können bei mehreren Installationen gleichzeitig angemeldet sein, auch als verschiedene Personen.

Wenn Sie eine Instanz entfernen, löscht die App ihre Cookies und ihren Speicher und vergisst ihre Adresse. Die Installation und Ihr Konto ändern sich nicht. Die Sitzung der App bleibt unter **Konto** › **Sitzungen**, bis sie abläuft; beenden Sie sie dort, um sie sofort abzumelden ([Andere Browser abmelden](account.md#andere-browser-abmelden)).

Die App verbindet sich nur mit den Instanzen, die Sie hinzufügen, und mit GitHub, um nach Updates zu suchen. Nur die eigenen Seiten einer Instanz dürfen das Mikrofon nutzen, um im Playground einen Prompt aufzunehmen, nachdem macOS Sie gefragt hat.

## Probleme beheben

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

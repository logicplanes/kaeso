---
title: Ankündigungen von Kaeso
description: Was die Entwickler von Kaeso ab und zu in der Konsole zeigen, wie das Gateway es prüft und wie Sie es ausschalten.
order: 21
---

Ab und zu haben die Entwickler von Kaeso allen etwas zu sagen, die mit Kaeso arbeiten: ein neuer Teil davon, eine Veranstaltung, eine Frage. Eine solche Ankündigung ist ein Fenster mit einem Bild, einem kurzen Text und manchmal einem Button, und jede Person sieht es einmal, wenn sie die Konsole öffnet. Ankündigungen sind von Anfang an eingeschaltet, und ein Instanz-Admin [schaltet sie mit einem Schalter aus](#ausschalten).

Hier kommen nur Neuigkeiten. Neue Releases bleiben unter **Updates** und in **Neu in Kaeso**, und nichts über Ihre Installation, Ihre Anbieter oder Ihre Ausgaben kommt je auf diesem Weg.

## Wann sie erscheinen

- **Einmal für jede Person.** Wer sie geschlossen oder mit **Weiter** weitergeblättert hat, hat sie gesehen, in jedem Browser und jeder App, in der er angemeldet ist. Bis dahin bleibt sie offen: Ein Klick daneben schließt sie nicht, und auch ihr Button nicht, der eine Seite in einem eigenen Tab öffnet. Wer nur den Tab geschlossen hat, sieht sie noch einmal.
- **Nur beim Öffnen von Kaeso.** Im Browser ist das der erste Tab der Konsole, nicht einer, der daneben geöffnet wird; in der App für Windows oder Linux, wenn sie startet, und in der App für Mac auch, wenn ihr geschlossenes Fenster wieder aufgeht. Eine Ankündigung, die mitten in der Arbeit ankommt, wartet, bis die Person Kaeso das nächste Mal öffnet, ebenso eine, die erst nach einem Klick oder Tastendruck kommt.
- **Nach allem anderen.** Wenn **Neu in Kaeso** oder die Frage nach dem Nutzungsbericht erscheint, wartet die Ankündigung auf das nächste Mal.
- **Bis zu ihrem letzten Tag.** Jede endet an einem Tag, den die Entwickler festlegen. Danach sieht sie niemand mehr, und das Gateway löscht sie.
- **Wo sie passt.** Eine Ankündigung kann für eine Version von Kaeso und spätere gedacht sein. Eine ältere Installation zeigt sie erst, wenn sie aktualisiert ist.
- **Nicht für Neue.** Wessen Konto jünger ist als eine Ankündigung, sieht sie nie.

Sie erscheint in der Sprache der Konsole: Englisch, Deutsch oder Chinesisch. Sie verschickt keine E-Mail und keine Benachrichtigung und hinterlässt keine Markierung in der Konsole.

## Wie sie auf Ihre Installation kommt

Nach einer [Release-Suche](upgrades.md#neue-releases) fragt das Gateway denselben Server nach der Liste der Ankündigungen, `update.kaeso.app/v1/announcements.json`. Eine unveränderte Liste kostet nur eine kurze `304`-Antwort. Gibt es eine neue, holt das Gateway auch ihre Bilder und legt alles in PostgreSQL ab. Die Liste und ihre Bilder haben zusammen eine Minute; was bis dahin nicht da ist, wartet auf eine spätere Suche, und keine Release-Suche schlägt deswegen fehl.

Der Browser spricht nie mit `update.kaeso.app`. Das Gateway liefert den Text und die Bilder selbst aus.

Das Gateway glaubt niemandem außer den Entwicklern von Kaeso, auch nicht dem Server, von dem die Liste kam:

- **Zwei Signaturen.** Jede Ankündigung ist mit Ed25519 und mit ML-DSA-87 signiert, das auch gegen einen [Quantencomputer](post-quantum.md) hält. Beide müssen zu einem der öffentlichen Schlüssel passen, die im Gateway eingebaut sind. Der Dienst, der die Liste ausgibt, hat die privaten Schlüssel nicht, und keine Einstellung fügt einen Schlüssel hinzu.
- **Jedes Bild mit seinem Hash.** Der signierte Text nennt SHA-256, Größe und Format jedes Bildes. Ein Bild, das abweicht, wird abgelehnt und mit ihm die Ankündigung.
- **Text, kein Code.** Eine Ankündigung enthält Absätze, Listen, Links zu `https://`-Adressen und Bilder. HTML und Skripte werden abgelehnt.
- **Zurückgezogen bleibt zurückgezogen.** Die Entwickler können eine Ankündigung zurückziehen. Eine ältere Liste bringt sie nicht wieder.

## Was update.kaeso.app erfährt

Nichts darüber, wer was gesehen hat: Das Gateway sendet keine Zahl, nicht einmal, wie viele Personen eine Ankündigung gesehen haben. Die Anfrage enthält nur `User-Agent: kaeso-gateway`, wie die Release-Suche. Wie jede Anfrage steht sie mit ihrer Adresse 14 Tage im Zugriffsprotokoll des Servers.

Ein Button oder ein Link in einer Ankündigung öffnet seine Seite in einem neuen Tab, und diese Website sieht dann den Besuch, wie bei jedem Link.

## Was Ihre Installation aufbewahrt

| Was | Wie lange |
| --- | --- |
| Jede Ankündigung und ihre Bilder | Bis zu ihrem letzten Tag |
| Wer sie gesehen hat, ohne Zeitpunkt | Bis zu ihrem letzten Tag oder bis das Konto gelöscht wird |

Die Konsole und die API zeigen niemandem, wer eine Ankündigung gesehen hat, auch Instanz-Admins nicht. Was abgelaufen ist, löscht das Gateway innerhalb eines Tages, ob es noch nach Ankündigungen sucht oder nicht.

## Ausschalten

Jeder dieser Wege beendet Ankündigungen für alle. Das Gateway holt dann keine, und sobald sie wieder an sind, liest es die Liste neu, bevor es eine zeigt:

- **In der Konsole:** Ein Instanz-Admin schaltet **Ankündigungen von Kaeso** unter **Einstellungen** › **Instanz** › **Updates** aus. Das Audit-Log der Instanz hält die Änderung fest.
- **In der Konfiguration:** Setzen Sie `KAESO_ANNOUNCEMENTS=off` in der `.env` oder `announcements = false` in der TOML-Datei ([Konfiguration](configuration.md#updates)) und starten Sie das Gateway neu. Das geht der Konsole vor.
- **Ohne Release-Suche:** Mit `KAESO_UPDATES_CHECK=false` spricht das Gateway mit keinem Release-Server, also gibt es auch keine Ankündigungen.

```bash
echo "KAESO_ANNOUNCEMENTS=off" >> .env
docker compose up -d --wait
```

Zeigt `KAESO_UPDATES_RELEASES_URL` auf Ihren eigenen Spiegel, fragt das Gateway diesen nach `/v1/announcements.json`; ein Spiegel ohne diese Datei kündigt nichts an. Mit der API von GitHub dort gibt es keine. In einer Demo-Installation erscheinen nie welche.

## Nächste Schritte

- [Was Kaeso nach Hause sendet](usage-report.md): Sehen Sie den täglichen Nutzungsbericht, der erst hinausgeht, wenn ein Instanz-Admin zustimmt.
- [Upgrades](upgrades.md#neue-releases): Sehen Sie, wie das Gateway nach neuen Releases sucht.
- [Konfiguration](configuration.md#updates): Stellen Sie Ankündigungen, Feedback und die Release-Suche in der `.env` oder der TOML-Datei ein.

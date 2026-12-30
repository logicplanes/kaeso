---
title: Nutzung ablesen und teilen
description: Lesen Sie Anfragen, Token und Kosten in Übersichten und Analysen, und teilen Sie schreibgeschützte Links mit Personen ohne Konto.
order: 23
---

Lesen Sie, was die Organisation und ihre Projekte nutzen, und teilen Sie es mit Personen ohne Konto.

## Nutzung ablesen

Die **Übersicht** der Organisation ist ihre Startseite und sagt, wie es ihr gerade geht. Das neueste Release steht darüber, bis Sie es schließen.

- **Heute.** Das große Zifferblatt ist der heutige Tag in der Zeitzone der Instanz, Mitternacht oben: Jeder Strich ist eine Viertelstunde, so lang wie ihre Anfragen, und sein äußeres Ende ist rot, wo Anfragen fehlschlugen. Die dünne Linie und die blassen Striche sind ein üblicher Tag, der Median der letzten vier gleichen Wochentage. Kennt Kaeso davon weniger als zwei, wird nur die Zahl verglichen, mit den letzten sieben Tagen. Zeigen Sie auf einen Strich, oder nehmen Sie die Pfeiltasten, um ihn abzulesen; die Projekte zeigen dieselbe Stunde. An den Tagen der Zeitumstellung hat das Zifferblatt 23 oder 25 Stunden, und die Stunde, die zweimal kommt, steht zweimal da. Die beiden kleinen Zifferblätter sind die Kosten und die Fehler von heute; ein Klick tauscht eines mit dem großen.
- **Was zu tun ist.** Das Dringendste zuerst, jedes einen Klick von der Stelle, an der es gelöst wird: Ein Anbieter lehnt einen Schlüssel ab, Anfragen schlugen eine Stunde oder länger fehl, ein Budget geht aus, ein Modell wird abgeschaltet, eine Modelllinie hat ein neues Modell, ein MCP-Server hat seine Tools geändert oder ist abgemeldet, ein API-Schlüssel läuft ab, ein Webhook wurde abgeschaltet. Wartet nichts, steht dort, was in Ordnung ist.
- **Der Monat.** Die Treppe zeigt, was der Monat bisher gekostet hat, und nach drei Tagen, wohin er im Tempo der letzten sieben führt. Die gepunktete Linie ist das Budget des Monats; reicht es nicht, sagt die Kachel, bis wann.
- **Projekte nach Stunde.** Der Tag jedes Projekts, ein Feld pro Stunde: je kräftiger, desto mehr, und rot, soweit Anfragen fehlschlugen. Eine Organisation mit nur einem Projekt zeigt hier dessen Modelle.

![Die Übersicht einer Organisation mit dem heutigen Tag als Zifferblatt, dem, was zu tun ist, den Kosten des Monats und jedem Projekt Stunde für Stunde](images/overview.webp "Übersicht: heute gegenüber einem üblichen Tag, was zu tun ist, der Monat und die Projekte.")

Die **Übersicht** eines Projekts zeigt dasselbe für ein Projekt, mit seinen Modellen nach Stunde; ein Modell führt zu seinen Anfragen von heute. Vor der ersten Anfrage nennt die Übersicht den nächsten Schritt: einen Anbieter-Schlüssel und ein Projekt, dann Modelle, einen API-Schlüssel und den Befehl, der die erste Anfrage sendet. Ohne das Recht auf Kosten zählt sie Token und Anfragen, ohne das Recht auf Nutzung zeigt sie nur, was zu tun ist.

**Analysen** zeigt Kosten, Anfragen, Token oder fehlgeschlagene Anfragen für einen Zeitraum Ihrer Wahl, von heute bis zur gesamten Laufzeit, als Kacheln. Jede Kachel ist ein Projekt, so groß wie sein Anteil an der Summe, und in die Modelle aufgeteilt, die es genutzt hat; die **Analysen** eines Projekts beginnen mit seinen Modellen. Neben der Summe stehen ihre Änderung gegenüber der Zeit davor, wer den Unterschied vor allem ausgemacht hat und was eine Anfrage gekostet hat, bei Token der Anteil aus dem Cache und bei Fehlern ihr Anteil und die häufigste Art. Ein Feld, das deutlich schneller gewachsen ist als das Ganze, ist gefüllt, blau oder bei Fehlern rot; eines, das weit zurückgefallen ist, hat nur einen Rand. Was für eine Kachel zu klein ist, steht in einer Zeile unter den anderen.

Die Zeit davor liegt ganze Wochen zurück, damit Wochentage auf Wochentage treffen: fünf Wochen bei den letzten 30 Tagen, eine Woche bei den letzten 7 Tagen und dieselben Stunden eine Woche zuvor für heute. Ein langer Zeitraum wird mit dem Jahr davor verglichen, die gesamte Laufzeit mit nichts. Verglichen werden nur ganze Tage; ein Tag, der noch läuft, ist heller gezeichnet. Tage, Wochen und Monate sind die der [Zeitzone](instance-administration.md) der Instanz, und bei der Zeitumstellung hat ein Tag 23 oder 25 Stunden. Nach einem Update auf diese Version oder einer Änderung der Zone zählt Kaeso die letzten drei Monate im Hintergrund neu, und bis dahin zeigt Analytics die bisherigen Tage. Ältere Tage bleiben, wie sie gezählt wurden; wo ein Zeitraum bis zu ihnen zurückreicht, sagt eine Zeile unter der Tafel, bis wann es UTC-Tage sind. In den neu gezählten Tagen ist um Mitternacht anteilig aufgeteilt, was jeder Anbieter-Schlüssel bezahlt und jedes Format und Medium ausgemacht hat, da Kaeso das nur nach Tagen aufbewahrt.

![Die Analysen eines Projekts mit seinen Modellen als Kacheln, jede so groß wie ihre Kosten, über den Tagen des Zeitraums](images/analytics.webp "Analysen: Jede Kachel ist so groß wie ihr Anteil an der Summe, darunter stehen die Tage.")

- **Eine Kachel öffnen.** Klicken Sie darauf, und sie nimmt die ganze Seite ein. Wählen Sie dort, wonach sie aufgeteilt wird, etwa nach den Mitgliedern oder Schlüsseln eines Projekts. Mit dem Recht, das Anfrageprotokoll zu lesen, führt ein Feld eines geöffneten Projekts zu seinen Anfragen, mit denselben Filtern und Tagen, und **Alle Anfragen** oben zu allem, was die Kachel zählt.
- **Einen Tag ansehen.** Zeigen Sie in der Leiste unter den Kacheln auf einen Tag, eine Stunde, eine Woche oder einen Monat, und jede Kachel zeigt diesen. Ein Klick hält ihn fest, ein zweiter lässt ihn los; die Pfeiltasten und die Eingabetaste tun dasselbe.
- **Zurückblicken.** Klicken Sie auf **fünf Wochen zuvor** oder die Zeit, die der Satz nennt, um die Seite zu sehen, wie sie damals war.
- **Anders aufteilen.** Die Tabs teilen nach Projekt, Modell, Mitglied und Anbieter auf. **Mehr** enthält Anbieter-Schlüssel, Routen, Apps, Repositories und Branches, in einem Projekt auch seine API-Schlüssel und Quellen und bei Fehlern die Fehlerarten. **Tools** öffnet dort die Tools eines Projekts mit ihren Aufrufen der letzten sieben Tage oder die MCP-Server der Organisation. Sie sehen nur, was Ihre Rechte zeigen.
- **Genaue Zahlen lesen.** **Als Liste zeigen** hat je eine Zeile mit Anteil und Änderung, Kosten insgesamt und pro Anfrage, Anfragen, Token, Fehlern und Fehlerquote, der aus dem Cache gelesenen Eingabe sowie Median und 95. Perzentil der Antwortzeit. Der Kopf einer Spalte sortiert die Zeilen. Nach den zwanzig größten fasst die letzte Zeile die weiteren zusammen. Reicht der Platz nicht für alle Spalten, bleiben die der gewählten Zahl; ein Smartphone zeigt sie in einer zweiten Zeile. **Exportieren** speichert die Zeilen mit allen Spalten als CSV, die in Ihrem Browser entsteht.

Apps, Repositories, Branches, Fehlerarten und Antwortzeiten stammen aus dem Anfrageprotokoll und reichen bis zu 90 Tage zurück oder so lange, wie das Protokoll aufbewahrt wird. Eine App ist [nach ihrem User-Agent benannt](request-logs.md#sehen-welcher-client-eine-anfrage-gesendet-hat), und ein [Repository oder Branch](request-logs.md#repository-und-branch-sehen) ist der, in dem ein Coding-Tool gearbeitet hat. Eine Route ist das Format der App, das Format, in dem Kaeso den Anbieter aufrief, und der Anbieter; dasselbe Modell kann über eine Route den Cache treffen und über eine andere nie, daher zeigt die Spalte **Cache** unter **Routen**, wo das Caching versagt. Anfragen aus der Zeit, bevor Kaeso Routen erfasste, erscheinen als **Route nicht erfasst**. **Anbieter-Schlüssel** teilt nach dem Schlüssel auf, mit dem jede Anfrage zuletzt gesendet wurde; **Kein Anbieter-Schlüssel** enthält die, die ohne einen gesendet wurden.

Für die Nutzung brauchen Sie das Recht **Gesamtnutzung ansehen**, für die Kosten **Gesamtkosten ansehen**. **Teilen** erstellt einen schreibgeschützten Link zur Seite für Personen ohne Konto ([was Sie teilen können](#was-sie-teilen-können)). Kosten stehen in der Währung der Organisation, zum EZB-Kurs des jeweiligen Tages ([Währungen](../concepts/currencies.md)).

## Was Sie teilen können

Ein geteilter Link zeigt die Zahlen einer Seite Personen ohne Kaeso-Konto, etwa der Buchhaltung oder einer Führungskraft. Er bleibt aktuell oder behält die Zahlen des Tages, an dem er entstand, und funktioniert nicht mehr, wenn er abläuft oder Sie ihn widerrufen.

Die Schaltfläche **Teilen** steht dort, wo die jeweilige Ansicht steht:

| Geteilt | Wo | Was der Link zeigt |
| --- | --- | --- |
| Analysen | **Analysen** der Organisation oder eines Projekts | Wie viel im Zeitraum genutzt wurde und wie sich das geändert hat, Tag für Tag, und die Nutzung nach Projekt, Modell, Schlüssel, Mitglied, Anbieter und App; bei einer Organisation auch, welches Projekt welches Modell nutzt |
| Mitgliedsstatistik | Das Blatt eines Mitglieds unter **Einstellungen** › Ihre Organisation › **Mitglieder** | Kosten, Anfragen, Token und fehlgeschlagene Anfragen eines Mitglieds, Tag für Tag, nach Projekt, Modell und App |
| Budgetstand | **Limits** eines Projekts | Die Limits und Budgets des Projekts mit Verbrauch und Prognose |
| Projektübersicht | **Übersicht** eines Projekts | Die letzten 30 Tage: Kosten, Anfragen, Token und fehlgeschlagene Anfragen, Tag für Tag, nach Modell |

Anfrageprotokolle werden nie geteilt: Sie können Prompts und Antworten enthalten. Auch Schlüssel, Adressen und IDs von Mitgliedern nicht.

## Eine Seite teilen

Drücken Sie **Teilen**, wo die Seite steht. Das Fenster zeichnet die Seite, die die andere Person bekommt, und jede Auswahl zeigt sich darin sofort. **Link kopieren** erstellt den Link und kopiert seine Adresse mit einem Druck; ein weiterer Druck kopiert dieselbe Adresse, bis Sie etwas anderes wählen. **E-Mail** öffnet eine Nachricht mit dem Link, dem, was er zeigt, und wie lange er gilt, und auf einem Gerät mit Teilen-Menü gibt eine weitere Schaltfläche den Link an die App, die Sie dort wählen.

![Das Fenster Seite zum Ansehen teilen: links die Seite verkleinert, rechts wer sie öffnen kann, wie lange sie offen ist und ob sie Kosten zeigt, und die Schaltfläche Link kopieren](images/share-window.webp "Teilen: Was Sie wählen, zeigt sich sofort in der kleinen Seite.")

Drei Angaben sind immer zu sehen:

- **Wer sie öffnen kann**: **Mitglieder dieser Organisation**, wenn sie angemeldet sind, oder **Alle mit dem Link**, wo die Organisation es erlaubt.
- **Wie lange sie offen ist**: 1, 7, 30 oder 90 Tage oder **Ohne Enddatum**, innerhalb der längsten Gültigkeit der Organisation.
- **Kosten zeigen**: standardmäßig aus und nur angeboten, wenn Sie Kosten sehen.

Alles Weitere steht unter **Titel, Namen und mehr**:

- **Titel**, den die Seite zeigt. Er nennt Projekt, Organisation oder Mitglied, außer Sie verbergen diesen Namen.
- **Was sie zeigt**: die Teile einer Analyse- oder Mitgliedsseite, zum Beispiel **Mitglieder** oder **Anbieter**. Ein weggelassener Teil fehlt auf der Seite, auf Papier und in ihrer CSV. Sind **Projekte** und **Modelle** beide an, zeigt die Seite, welches Projekt welches Modell nutzt.
- **Namen, die sie zeigt**: die Namen von Mitgliedern, Schlüsseln und Projekten sowie den Namen der Organisation mit ihrem Bild. Weggelassene Mitglieder, Schlüssel und Projekte erscheinen als *Mitglied 1*, *Schlüssel 2* und so weiter, nach der Zahl der Anfragen. Ein Mitglied, dessen Name eine E-Mail-Adresse enthält, erscheint immer als Nummer.
- **Zahlen**: die letzten Tage, bei jedem Öffnen aktuell, oder dieser Zeitraum, wie er jetzt ist; er ändert sich dann nicht mehr.

Ein Link zeigt nie mehr, als die Person sieht, die ihn erstellt hat. Bei jedem Öffnen prüft Kaeso, ob sie noch Mitglied ist und das Recht hat, zu teilen und zu sehen, was der Link zeigt. Ein Link, dessen Ersteller die Organisation verlassen oder diese Rechte verloren hat, funktioniert nicht mehr; fehlt nur das Recht, Kosten zu sehen, zeigt er sie nicht mehr.

## Die geteilte Seite

Die Seite öffnet sich unter `https://kaeso.example.com/share/…` in der Sprache und im hellen oder dunklen Modus des Betrachters, auf dem Telefon oder dem Computer. Sie ist für Menschen geschrieben, die Kaeso nicht kennen: Zuerst kommt die Summe mit einem Satz dazu, wie sie sich geändert hat und wer den größten Teil davon ausmacht, und was die Zahl zählt. Darunter zeigt eine Fläche aus Kacheln, wohin die Nutzung ging: Jede Kachel ist so groß wie ihr Anteil, und eine Kachel in vollem Blau ist am stärksten gewachsen. Drücken Sie auf eine Kachel, öffnet sie sich; zeigen Sie auf einen Tag, sehen Sie die Fläche an diesem Tag. Eine Liste zeigt dasselbe in Zeilen. Die Seite sagt, wann die Zahlen gezählt wurden, und am Fuß, bis wann sie angesehen werden kann.

![Eine geteilte Seite mit dem Titel Northwind Labs usage: ihre Kosten, eine Fläche aus Projekten mit ihren Modellen und darunter die Tage des Zeitraums](images/shared-page.webp "Eine geteilte Seite, wie jemand ohne Konto sie sieht.")

**CSV** speichert ihre Zeilen als Datei, und **Drucken** bringt die Seite aufs Papier oder in ein PDF, immer im hellen Modus. Auf Papier steht jeder Teil zusätzlich in Zeilen, weil sich dort nichts öffnen lässt, und die Zeit in der Zeitzone der Instanz. Sie führt nicht in die Konsole, und Suchmaschinen werden gebeten, sie nicht zu indexieren. Am Fuß steht ein kleines Zeichen **Erstellt mit Kaeso**, das Instanz-Admins ausschalten können.

Chats und Beiträge zeigen ein Bild der Seite: ihren Titel, ihre wichtigste Zahl, wie sie sich geändert hat, und die beiden größten Projekte, sonst Modelle, neben allen anderen. Es sagt nie, welches Projekt welches Modell nutzt. Das Bild eines Links für Mitglieder sagt nur, dass er für Mitglieder ist, ohne Titel und Zahlen. Seine Wörter sind englisch, oder deutsch, wenn die Person, die den Link erstellt hat, Kaeso auf Deutsch benutzt.

Ein abgelaufener oder widerrufener Link sagt das allen, die seine Adresse haben.

## Links verwalten

Das Fenster von **Teilen** listet die Links zu derselben Seite, **Einstellungen** › Ihre Organisation › **Geteilte Links** alle, die noch funktionieren, danach geordnet, wer sie öffnen kann, mit Ersteller, Zahl der Aufrufe, letztem Öffnen und Ablauf. An beiden Stellen können Sie:

- die Adresse erneut **kopieren**. Kaeso behält sie, verschlüsselt mit dem [Hauptschlüssel](../self-hosting/backups.md); ein Link von bevor Kaeso Adressen behielt oder einer, dessen Hauptschlüssel es nicht mehr gibt, lässt sich nicht kopieren und bekommt stattdessen eine neue Adresse.
- einen Link **ändern**: Titel, Namen, Kosten, Tage, Zielgruppe und Ablauf. Die Adresse bleibt; wer sie hat, sieht die Änderung beim nächsten Öffnen. Erweitern oder verlängern lässt sich ein Link nur innerhalb dessen, was sein Ersteller und Sie beide sehen. Ein Link aus der Zeit, bevor Kaeso zeigte, welches Projekt welches Modell nutzt und wie viel jedes Mitglied und jeder Schlüssel Tag für Tag nutzt, zeigt nur die Summen, bis er geändert wird oder eine neue Adresse bekommt; das Fenster sagt es vorher. Einer mit festen Zahlen aus dieser Zeit bleibt bei den Summen, bis er neue Zahlen bekommt.
- ihm eine **neue Adresse** geben, wenn die alte an die falsche Person geraten ist. Die alte funktioniert sofort nicht mehr.
- ihn **widerrufen**. Er funktioniert sofort nicht mehr, und Kaeso löscht seine Adresse.

Ohne `usage.share.manage` sehen und verwalten Sie nur Ihre eigenen Links. Mit diesem Recht braucht es eine [kürzliche Anmeldung](../self-hosting/sign-in.md#kürzliche-anmeldungen) und die Rechte, zu sehen, was der Link zeigt, um den Link einer anderen Person zu kopieren oder ihm eine neue Adresse zu geben.

Unter **Einstellungen** › Ihre Organisation › **Sicherheit** legt **Geteilte Links** fest: **Geteilte Links erlauben** (**Aus**, **Nur Mitglieder** oder **Alle mit dem Link**) und die **Längste Gültigkeit**. Eine Verschärfung gilt auch für frühere Links: Mit **Aus** funktionieren sie nicht mehr, mit **Nur Mitglieder** brauchen sie die Anmeldung eines Mitglieds, die die Anmelderegeln der Organisation erfüllt, etwa Zwei-Faktor-Authentifizierung oder Single Sign-on. Instanz-Admins können geteilte Links für die ganze Installation ausschalten ([Instanzverwaltung](instance-administration.md#installationseinstellungen-ändern)).

Erstellen, Öffnen, Kopieren, Ändern und Widerrufen eines Links stehen im Audit-Log, ohne seine Adresse. Wer `usage.share.manage` hat, bekommt eine E-Mail, wenn jemand einen Link teilt oder einen Link für Mitglieder für alle öffnet, und die Webhooks der Organisation für **Sicherheitseinstellungen geändert** bekommen ein Ereignis `share.created` ([Webhooks](webhooks.md)).

## Rechte

| Recht | Erlaubt |
| --- | --- |
| `usage.share` | Teilen, was Sie sehen, und eigene Links kopieren, ändern und widerrufen. Inhaber, Admins, Abrechnung, Entwickler und Mitglieder haben es |
| `usage.share.manage` | Jeden Link sehen, ändern und widerrufen, die kopieren, deren Zahlen Sie sehen, und die Richtlinie festlegen. Inhaber und Admins haben es |

Die Analysen einer Organisation zu teilen braucht `usage.org.view`, die Analysen oder Übersicht eines Projekts `usage.view` darin und seine Budgets `limits.view`. Die Statistik anderer zu teilen braucht `usage.org.view`; Ihre eigene braucht nichts weiter. Kosten zu zeigen braucht `costs.org.view` oder `costs.view`.

In der Platform API erstellt `POST /platform/v1/orgs/{org}/shared-links` einen Link, `GET` listet sie, und auf `…/shared-links/{link}` ändert `PATCH` einen und widerruft `DELETE` ihn. Seine Adresse steht nur in der Antwort, die ihn erstellt; erneut kopiert sie nur die Konsole ([Platform API](../api/platform-api.md)). Agenten, die mit dem MCP-Server von Kaeso verbunden sind, bekommen dasselbe als Tools ([MCP-Server](../api/mcp.md)).

## Nächste Schritte

- [Organisationen und Projekte](organizations-and-projects.md): Lesen Sie, was Analysen zeigen, bevor Sie sie teilen.
- [Mitglieder und Rollen](members-and-roles.md): Geben oder nehmen Sie die Rechte zum Teilen.
- [Webhooks](webhooks.md): Senden Sie neue geteilte Links an einen Chat oder ein Bereitschaftstool.

---
title: Nutzung ablesen und teilen
description: Lesen Sie Anfragen, Token und Kosten in Übersichten und Analysen, und teilen Sie schreibgeschützte Links mit Personen ohne Konto.
order: 23
---

Lesen Sie, was die Organisation und ihre Projekte nutzen, und teilen Sie es mit Personen ohne Konto.

## Nutzung ablesen

Die **Übersicht** der Organisation ist ihre Startseite. Sie beginnt mit dem Release, das Kaeso ausführt, und zeigt dann Anfragen, Token, Fehlerquote und, mit dem Recht auf Kosten, die Kosten der letzten 7, 14 oder 30 Tage. Jede Zahl steht mit ihrer Änderung gegenüber den Tagen davor, gezählt über ganze Tage ohne heute, sobald die Nutzung so weit zurückreicht und diese Tage mindestens 100 Anfragen hatten. Zeitraum und gewählte Zahl stehen in der Adresse, und dieses Gerät merkt sie sich. Die gewählte Zahl wird Tag für Tag gezeichnet und ordnet die Projekte darunter. Daneben stehen die Cache-Treffer und, mit demselben Recht, die Ausgaben des Monats nach Projekt. Ein Projekt hat eine Farbe in seiner Kachel, in der Seitenleiste und in jedem Diagramm; ein Projekt mit Bild nimmt die Farbe, die dem Bild am nächsten ist. Darunter stehen die letzten Änderungen, Anbieter-Schlüssel, MCP-Server, Mitglieder und die neuesten Modelle im Katalog. Der Titel des Diagramms öffnet **Analysen** bei dieser Kennzahl und diesem Zeitraum.

**Analysen** zeigt Anfragen, Token, Kosten, Fehler und Tool-Aufrufe für einen Zeitraum Ihrer Wahl, von heute bis zur gesamten Laufzeit, und vergleicht jede Summe mit dem Zeitraum davor, außer für heute, das noch läuft, und die gesamte Laufzeit. Die Summen stehen oben, und die gewählte wird gegen den Zeitraum davor gezeichnet, der als gestrichelte Linie erscheint: nach Stunden für ein bis zwei Tage, wenn Anfrageprotokolle an sind, nach UTC-Tagen bis zu einem Quartal, nach Wochen bis zu zwei Jahren und darüber nach Monaten. Unter dem Diagramm stehen die fünf Projekte und Modelle mit dem größten Anteil an dieser Summe, jeweils mit Anteil und Änderung. **Zuverlässigkeit** zeigt die fehlgeschlagenen Anfragen, ihre Arten und die langsamsten Stunden. **Kosten und Effizienz**, ohne das Recht auf Kosten **Effizienz**, zeigt die Cache-Treffer und die Token pro Anfrage und mit diesem Recht die Prognose für den Monat und die Kosten nach Projekt. Die Fehlerarten und die langsamsten Stunden stammen aus den Anfrageprotokollen, für Zeiträume bis 62 Tage. Einen Tag, eine Woche oder einen Monat, der noch läuft, zeichnet sie gestrichelt oder heller, und sein Tooltip sagt „bisher“. **Projekte**, **Modelle** und **Mitglieder** schlüsseln den Zeitraum zeilenweise auf, mit Anteil, Wachstum und Rückgang, Fehlerquote, Token, Cache-Treffern und Kosten. **Anbieter-Schlüssel** schlüsselt ihn nach dem zahlenden Schlüssel auf: dem Anbieter-Schlüssel, mit dem jede Anfrage zuletzt gesendet wurde, und **Kein Anbieter** für Anfragen, die an keinen gingen. Für die Nutzung brauchen Sie das Recht **Gesamtnutzung ansehen**, für die Kosten **Gesamtkosten ansehen**. **Teilen** erstellt einen schreibgeschützten Link zur Seite für Personen ohne Konto ([Nutzung ablesen und teilen](share-usage.md)). Kosten stehen in der Währung der Organisation, zum EZB-Kurs des jeweiligen Tages ([Währungen](../concepts/currencies.md)).

![Die Analysen eines Projekts mit den Summen des Zeitraums über einem Diagramm der Anfragen pro Tag](images/analytics.webp "Analysen: die Summen des Zeitraums, darunter die gewählte Kennzahl Tag für Tag.")

Die Spalte **Medien**, die ein breites Fenster braucht und bei Medienanfragen immer in der CSV-Datei steht, enthält die erzeugten Bilder, die gesprochenen Zeichen, die Länge des erzeugten oder transkribierten Audios und die erzeugten Videos mit ihrer Länge. Eine Gruppe, deren Anfragen keinen bekannten Preis hatten, zeigt ihre Kosten als **Unbekannt**; eine, bei der nur einige keinen hatten, zeigt ihre Kosten mit der Zahl der unbekannten Anfragen.

![Die Übersicht eines Projekts mit vier Zahlen der letzten 14 Tage über einem Diagramm der Anfragen pro Tag](images/overview.webp "Die Übersicht eines Projekts: Die gewählte Zahl wird Tag für Tag gezeichnet.")

Eine Aufschlüsselung beginnt mit den Anfragen, Token, Kosten oder der Fehlerquote des Zeitraums, je nach Ihrer Wahl. Sie zeigt die fünf größten Zeilen mit ihrem Anteil, bei der Fehlerquote nach fehlgeschlagenen Anfragen. Nach Tag, Woche oder Monat steht die Tabelle allein, und eine gewählte Zahl ordnet die Tage nach ihr. Wo der Zeitraum davor ebenso gezählt wird, steht auch die Änderung dabei. Die Tabelle darunter listet jede Zeile in derselben Reihenfolge auf, Tage, Wochen und Monate mit den neuesten zuerst.

Die Tabelle hat unter **Projekte**, **Modelle**, **Schlüssel**, **Mitglieder** und in jeder Aufschlüsselung dieselben Spalten: die Anfragen mit Trend und Anteil, die Zahl der Fehler und die Fehlerquote, die Token insgesamt und pro Anfrage, die Cache-Treffer, die Kosten insgesamt und pro Anfrage und Medien. Nach Client, Repository oder Branch fehlt der Trend, nach Tag, Woche oder Monat fehlen Trend und Anteil. Reicht der Platz nicht für alle, entfallen ganze Spalten, die am wenigsten gefragten zuerst; ein Smartphone zeigt den Namen, die Kosten und die gewählte Zahl, nach Route statt der Kosten die Cache-Treffer. Der Kopf einer Spalte sortiert die Zeilen, Unbekanntes zuletzt, und **CSV herunterladen** speichert alle Zeilen mit allen Spalten, in der angezeigten Reihenfolge, mit der ID jeder Zeile neben ihrem Namen; die Datei entsteht in Ihrem Browser. In der Aufschlüsselung eines Projekts öffnet eine Zeile die Anfragen, die sie zählt, in den Anfrageprotokollen, in den UTC-Tagen des Zeitraums: ein Tag, eine Woche oder ein Monat öffnet seine eigenen Tage; jede andere Zeile öffnet ihre Anfragen. Das gilt auch für die Zeilen unter **Modelle**, **Schlüssel** und **Mitglieder**; die Zeile **Playground** unter **Schlüssel** öffnet die des Playgrounds. Eine nicht erfasste Route öffnet nichts. Zeilen öffnen sich nur für alle, die die Anfrageprotokolle lesen dürfen.

Die **Übersicht** eines Projekts zeigt dieselben Zahlen für ein Projekt, seine neuesten Anfragen, sobald sie eintreffen, seine Modelle nach der gewählten Zahl, seine Schlüssel nach letzter Verwendung, seine Limits mit ihrem Verbrauch, seine Mitglieder und die letzten Änderungen. Ein neues Projekt nennt dort den nächsten Schritt: seine Modelle, einen Schlüssel, dann die erste Anfrage. Außer auf dem Smartphone nennt jede der neuesten Anfragen den Schlüssel, den Playground oder die [Quelle](../sources/index.md), von der sie kam. Seine **Analysen** zeigen dasselbe wie die der Organisation für ein Projekt, mit **Modelle**, **Schlüssel** und **Mitglieder**, dem Ausgabenbudget des Projekts neben der Prognose und der **Aufschlüsselung** nach Zeit, Route, Client, Repository, Branch oder Quelle. Eine Zeile einer Liste öffnet die Anfrageprotokolle des Zeitraums mit diesem Modell, diesem Schlüssel oder dieser Fehlerart.

Eine Route ist das Format der App, das Format, in dem Kaeso den Anbieter aufrief, und der Anbieter. Ihre Aufschlüsselung hat eine Spalte **Cache-Treffer**: den Anteil der Eingabe, der aus dem Prompt-Cache gelesen wurde. Dasselbe Modell kann über eine Route den Cache treffen und über eine andere nie, daher zeigt **Route**, wo das Caching versagt. Anfragen aus der Zeit, bevor Kaeso Routen erfasste, erscheinen als **Route nicht erfasst**.

**Nach Client** teilt die Nutzung eines Projekts nach der Client-App auf, die sie gesendet hat, [benannt nach ihrem User-Agent](request-logs.md#sehen-welcher-client-eine-anfrage-gesendet-hat): Coding-Tools, SDKs, HTTP-Bibliotheken und mehr, jede andere als **Anderer Client**, und Anfragen ohne User-Agent getrennt. Die Rangliste zeigt die fünf größten und zählt den Rest zusammen. Es liest die Anfrageprotokolle und wird daher für Zeiträume bis 62 Tage angeboten; die Zeile eines Clients öffnet seine Anfragen. **Nach Repository** und **Nach Branch** teilen die Nutzung ebenso nach dem Repository und Branch auf, in denen ein Coding-Tool gearbeitet hat ([Repository und Branch](request-logs.md#repository-und-branch-sehen)).

## Was Sie teilen können

Ein geteilter Link zeigt die Zahlen einer Seite Personen ohne Kaeso-Konto, etwa der Buchhaltung oder einer Führungskraft. Er bleibt aktuell oder behält die Zahlen des Tages, an dem er entstand, und funktioniert nicht mehr, wenn er abläuft oder Sie ihn widerrufen.

Die Schaltfläche **Teilen** steht dort, wo die jeweilige Ansicht steht:

| Geteilt | Wo | Was der Link zeigt |
| --- | --- | --- |
| Analysen | **Analysen** der Organisation oder eines Projekts | Die Summen des Zeitraums, das Diagramm der gewählten Kennzahl gegenüber den Tagen davor und die Nutzung nach Projekt, Modell, Schlüssel, Mitglied, Anbieter und Client |
| Mitgliedsstatistik | Das Blatt eines Mitglieds unter **Einstellungen** › Ihre Organisation › **Mitglieder** | Anfragen, Token, Kosten, Cache-Treffer und Verlauf eines Mitglieds, nach Modell und Projekt |
| Budgetstand | **Limits** eines Projekts | Die Limits und Budgets des Projekts mit Verbrauch und Prognose |
| Projektübersicht | **Übersicht** eines Projekts | Der Zeitraum, den die Übersicht zeigt: Anfragen, Kosten, Fehlerquote und Top-Modelle |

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
- **Namen, die sie zeigt**: die Namen von Mitgliedern, Schlüsseln und Projekten sowie den Namen der Organisation mit ihrem Bild. Weggelassene Mitglieder, Schlüssel und Projekte erscheinen als *Mitglied 1*, *Schlüssel 2* und so weiter, nach der Zahl der Anfragen. Ein Mitglied, dessen Name eine E-Mail-Adresse enthält, erscheint immer als Nummer.
- **Zahlen**: die letzten Tage, bei jedem Öffnen aktuell, oder dieser Zeitraum, wie er jetzt ist; er ändert sich dann nicht mehr.

Ein Link zeigt nie mehr, als die Person sieht, die ihn erstellt hat. Bei jedem Öffnen prüft Kaeso, ob sie noch Mitglied ist und das Recht hat, zu teilen und zu sehen, was der Link zeigt. Ein Link, dessen Ersteller die Organisation verlassen oder diese Rechte verloren hat, funktioniert nicht mehr; fehlt nur das Recht, Kosten zu sehen, zeigt er sie nicht mehr.

## Die geteilte Seite

Die Seite öffnet sich unter `https://kaeso.example.com/share/…` in der Sprache und im hellen oder dunklen Modus des Betrachters, auf dem Telefon oder dem Computer. Sie ist für Menschen geschrieben, die Kaeso nicht kennen: Zuerst kommen die Zahlen mit einem Satz dazu, was auffällt, dann ein Diagramm mit einer Erklärung, was es zählt, und wohin die Nutzung ging. Unter dem Titel steht, wie aktuell die Zahlen sind, und am Fuß, bis wann die Seite angesehen werden kann.

![Eine geteilte Seite mit dem Titel Checkout usage, ihren Kosten und Anfragen, einem Diagramm nach Tagen und den Anbietern und Modellen](images/shared-page.webp "Eine geteilte Seite, wie jemand ohne Konto sie sieht.")

**CSV** speichert ihre Zeilen als Datei, und **Drucken** bringt die Seite aufs Papier oder in ein PDF, immer im hellen Modus. Sie führt nicht in die Konsole, und Suchmaschinen werden gebeten, sie nicht zu indexieren. Am Fuß steht ein kleines Zeichen **Erstellt mit Kaeso**, das Instanz-Admins ausschalten können.

Chats und Beiträge zeigen ein Bild der Seite: ihren Titel, ihre wichtigste Zahl und das Diagramm. Das Bild eines Links für Mitglieder sagt nur, dass er für Mitglieder ist, ohne Titel und Zahlen. Seine Wörter sind englisch, oder deutsch, wenn die Person, die den Link erstellt hat, Kaeso auf Deutsch benutzt.

Ein abgelaufener oder widerrufener Link sagt das allen, die seine Adresse haben.

## Links verwalten

Das Fenster von **Teilen** listet die Links zu derselben Seite, **Einstellungen** › Ihre Organisation › **Geteilte Links** alle, die noch funktionieren, danach geordnet, wer sie öffnen kann, mit Ersteller, Zahl der Aufrufe, letztem Öffnen und Ablauf. An beiden Stellen können Sie:

- die Adresse erneut **kopieren**. Kaeso behält sie, verschlüsselt mit dem [Hauptschlüssel](../self-hosting/backups.md); ein Link von bevor Kaeso Adressen behielt oder einer, dessen Hauptschlüssel es nicht mehr gibt, lässt sich nicht kopieren und bekommt stattdessen eine neue Adresse.
- einen Link **ändern**: Titel, Namen, Kosten, Tage, Zielgruppe und Ablauf. Die Adresse bleibt; wer sie hat, sieht die Änderung beim nächsten Öffnen. Erweitern oder verlängern lässt sich ein Link nur innerhalb dessen, was sein Ersteller und Sie beide sehen.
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

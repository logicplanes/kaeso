---
title: API-Schlüssel
description: Erstellen Sie Schlüssel für Apps und Skripte, begrenzen Sie, was sie dürfen, und schalten Sie sie ab.
order: 4
---

Geben Sie jeder App und jedem Skript einen eigenen API-Schlüssel, und begrenzen Sie, was er aufrufen und ausgeben darf. Ein Schlüssel gehört einem Mitglied oder einem Dienstkonto in einem Projekt und handelt dort mit dessen Rechten. Eigener Modellzugriff und eigene Limits können ihn weiter einschränken.

![Die Seite API-Schlüssel eines Projekts mit jedem Schlüssel, seinem Besitzer, seinen Kosten der letzten 30 Tage, seinem Ablauf und seiner letzten Verwendung](images/api-keys.webp "API-Schlüssel: jeder Schlüssel des Projekts mit Besitzer und letzter Verwendung.")

## Schlüssel erstellen

1. Wählen Sie auf der Seite **API-Schlüssel** eines Projekts **Schlüssel erstellen**.
2. Geben Sie dem Schlüssel einen **Namen**, etwa `checkout-web`. Anfrageprotokolle und Warnungen zeigen ihn. Wählen Sie unter **Für** sich selbst oder ein Dienstkonto des Projekts.
3. **Er darf aufrufen**: Haken Sie **Modelle** für Apps an, die Modelle aufrufen, **Plattform-API** für Skripte, die das Projekt verwalten, oder beides. **Tools** fügt die Tools des Projekts über sein MCP-Portal hinzu. Ein Schlüssel braucht Modelle oder Plattform-API.
4. **Läuft ab**: Wählen Sie 1, 7, 30 oder 90 Tage, **An einem Datum** oder **Nie**. Ein Schlüssel mit Datum endet zu Beginn dieses Tages in der Zeitzone der Instanz.
5. **Modelle und Limits**, optional: Wählen Sie die Modelle, die der Schlüssel aufrufen darf, und setzen Sie eigene [Limits](limits-and-budgets.md). Ein als [Nicht verfügbar](models-and-aliases.md) markiertes Modell ist ausgegraut, weil der Anbieter es dem Schlüssel des Projekts nicht bereitstellt. Ohne sie darf der Schlüssel aufrufen, was sein Inhaber darf, innerhalb der Limits seines Inhabers und des Projekts.

**Schlüssel erstellt** zeigt dann den Schlüssel und eine Beispielanfrage damit. Ein Schlüssel besteht aus `sk-kso-` und 48 Buchstaben und Ziffern, und danach zeigt die Konsole nur noch seine ersten und letzten Zeichen.

> [!IMPORTANT]
> Kopieren Sie den Schlüssel, bevor Sie den Dialog schließen. Kaeso speichert nur einen Hash davon und kann ihn nicht erneut anzeigen. Haben Sie ihn nicht kopiert, fragt die Konsole vor dem Schließen nach.

Standardmäßig läuft ein Schlüssel nach 90 Tagen ab, oder nach der längsten erlaubten Option. Setzt die Organisation oder das Projekt eine maximale Schlüssellaufzeit, sind längere Optionen und **Nie** ausgeblendet.

Einen Schlüssel zu erstellen erfordert diese Rechte:

| Zu erstellen                       | Recht                                                                                                                            |
| ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| Eigene Schlüssel                   | **Eigene Schlüssel erstellen**                                                                                                   |
| Schlüssel eines Dienstkontos       | **Dienstkonto-Schlüssel erstellen**                                                                                              |
| Schlüssel eines anderen Mitglieds  | **Schlüssel für Mitglieder erstellen**; siehe [Schlüssel für ein Mitglied erstellen](#schlüssel-für-ein-mitglied-erstellen)      |
| Ein Schlüssel mit Plattformzugriff | Zusätzlich **Plattformzugriff vergeben**, eine Konsolensitzung und eine kürzliche Anmeldung; ein Schlüssel kann keinen erstellen |

Geben Sie jeder App und jeder Umgebung einen eigenen Schlüssel. Dann sind ihre Nutzung, Protokolle und Limits ihre eigenen, und das Abschalten eines Schlüssels betrifft nichts anderes.

## Schlüssel für ein Mitglied erstellen

Ein Projekt-Admin kann einen Schlüssel für ein anderes Mitglied einrichten, etwa beim Onboarding. Der Schlüssel gehört dem Mitglied: Er handelt mit dessen Rechten, zählt gegen dessen Limits und zeigt es als Inhaber. **Erstellt** nennt am Schlüssel die Person, die ihn eingerichtet hat.

1. Wählen Sie auf der Seite **API-Schlüssel** des Projekts **Schlüssel erstellen** und unter **Für** das Mitglied. Im Sheet eines Mitglieds unter **Mitglieder** beginnt **Schlüssel erstellen** mit diesem Mitglied.
2. **Wer das Geheimnis sieht**: Behalten Sie **Nur das Mitglied** oder wählen Sie **Sie, jetzt**.
3. Wählen Sie unter **Läuft ab**, wann der Schlüssel abläuft.
4. **Modelle und Limits**, optional: Die Liste enthält die Modelle, die Sie und das Mitglied beide aufrufen dürfen. Ohne Auswahl bleibt der Schlüssel bei diesen Modellen, wie sie heute sind.

Mit **Nur das Mitglied** gibt es noch keinen Schlüssel. Das Mitglied findet ihn unter **Schlüssel, die auf Sie warten**, auf der Seite **API-Schlüssel** des Projekts und unter **Einstellungen** › **Konto** › **API-Schlüssel**, und wählt binnen 7 Tagen **Schlüssel abholen**. Kaeso erstellt dann den Schlüssel und zeigt sein Geheimnis einmal, nur dem Mitglied. Das Abholen schlägt fehl, wenn das Mitglied das Projekt verlassen hat oder deaktiviert wurde, oder wenn Sie das Recht nicht mehr haben.

Mit **Sie, jetzt** zeigt die Konsole Ihnen das Geheimnis einmal, und Sie geben es weiter. Das erfordert eine Konsolensitzung, eine kürzliche Anmeldung und Ihr eigenes `api.request`, denn das Geheimnis ruft Modelle auf; ohne es bietet die Konsole nur **Nur das Mitglied** an.

> [!WARNING]
> Ein Geheimnis, das Sie sehen, handelt als das Mitglied. Senden Sie es über einen Kanal, den nur das Mitglied liest, oder behalten Sie **Nur das Mitglied**.

Der Schlüssel eines Mitglieds ruft nur Modelle auf: Er hat nie Plattformzugriff oder Tools. **Bereitgestellte Schlüssel** auf der Seite **API-Schlüssel** und im Sheet des Mitglieds listet, was eingerichtet wurde und ob es wartet, abgeholt, widerrufen oder abgelaufen ist. **Widerrufen** beendet einen wartenden.

Das Mitglied erhält in beiden Fällen eine E-Mail ohne das Geheimnis. Einen Schlüssel für ein Mitglied einzurichten erfordert **Schlüssel für Mitglieder erstellen**, das die Admins des Projekts haben. Das Mitglied braucht kein **Eigene Schlüssel erstellen**, nur das Recht, Modelle aufzurufen. Niemand kann, mit welchem Recht auch immer, das Geheimnis eines bestehenden Schlüssels lesen.

## Schlüssel finden und ändern

**Aktiv** listet die Schlüssel, die funktionieren, **Archiviert** die archivierten und **Alle** jeden Schlüssel, auch deaktivierte und abgelaufene. **Inhaber der Schlüssel** über der Liste zeigt die Schlüssel eines Mitglieds oder Dienstkontos.

Mit dem Recht **Alle Schlüssel ansehen** listet die Seite die Schlüssel aller. Nur mit **Eigene Schlüssel erstellen** oder **Eigene Schlüssel verwalten** listet sie Ihre eigenen Schlüssel im Projekt.

Das Suchfeld findet Schlüssel nach Name oder nach dem Teil des Schlüssels, den die Liste zeigt, und **Sortieren** ordnet sie nach **Name**, **Zuletzt verwendet** oder **Läuft zuerst ab**. `/` springt zur Suche. Ihre eigenen Schlüssel unter **Einstellungen** › **Konto** › **API-Schlüssel** haben dieselbe Suche und Sortierung.

Mit dem Recht, die Nutzung zu sehen, zeigt jeder Schlüssel auch seine Anfragen der letzten 30 Tage, mit dem Recht, Kosten zu sehen, auch deren Kosten. Diese Zahlen erscheinen ab 1.280 Pixeln Fensterbreite; ab 1.440 Pixeln kommt eine Linie der letzten 14 Tage dazu. Auf einem Smartphone zeigt jeder Schlüssel seine Kosten oder, ohne das Recht, Kosten zu sehen, seine Anfragen; läuft ein Schlüssel innerhalb von 14 Tagen ab, steht das an der Stelle der letzten Verwendung.

Wählen Sie einen Schlüssel, um sein Sheet zu öffnen. Es zeigt, wem der Schlüssel gehört, seinen Zugriff, wer ihn wann erstellt hat, seinen Ablauf, seine letzte Nutzung und seine ID. Mit dem Recht **Limits verwalten** können Sie dort jederzeit seine **Modelle** und **Limits** ändern. **Anfragen ansehen** öffnet die [Anfrageprotokolle](request-logs.md) gefiltert auf den Schlüssel und **Verlauf** das [Audit-Log](organizations-and-projects.md#audit-log-lesen) des Projekts gefiltert auf ihn, jeweils für alle, die es lesen dürfen.

## Schlüssel rotieren

Beim Rotieren ersetzt ein neuer Schlüssel mit demselben Namen, Inhaber, Zugriff, denselben Modellen und Limits den alten. Der alte Schlüssel funktioniert noch eine Schonfrist lang, die Sie wählen, damit Sie Ihre Apps ohne fehlgeschlagene Anfragen umstellen können. Rotieren Sie Schlüssel regelmäßig, oder sofort, wenn einer offengelegt sein könnte.

1. Wählen Sie im Menü im Sheet des Schlüssels **Rotieren**.
2. **Der alte Schlüssel gilt nicht mehr**: Wählen Sie **Sofort**, **Nach 1 Stunde**, **Nach 24 Stunden** oder **Nach 7 Tagen**.
3. **Der neue Schlüssel läuft ab**: Die Optionen sind dieselben wie beim Erstellen eines Schlüssels.

**Schlüssel rotiert** zeigt dann den neuen Schlüssel einmal an, wie **Schlüssel erstellt**. Bis zum Ende der Schonfrist funktionieren beide Schlüssel, dann läuft der alte ab. Würde der alte Schlüssel früher ablaufen, behält er seinen eigenen Ablauf, und Kaeso schickt für ihn keine Ablauf-E-Mails.

Das Sheet des alten Schlüssels zeigt **Ersetzt durch**, das des neuen **Rotiert aus**, jeweils mit einem Link zum anderen Schlüssel. Die Liste zeigt, wann ein ersetzter Schlüssel endet, und Anfrageprotokolle und Nutzung kennzeichnen ihn als ersetzt, damit Sie sehen, welche Apps ihn noch senden. Limits des neuen Schlüssels zählen von vorn.

Einen Schlüssel zu rotieren erfordert diese Rechte:

| Zu rotieren                        | Rechte                                                                                                |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Ihr eigener Schlüssel              | **Eigene Schlüssel erstellen** sowie **Eigene Schlüssel verwalten** oder **Alle Schlüssel verwalten** |
| Schlüssel eines Dienstkontos       | **Dienstkonto-Schlüssel erstellen** und **Alle Schlüssel verwalten**                                  |
| Ein Schlüssel mit Plattformzugriff | Zusätzlich **Plattformzugriff vergeben**, eine Konsolensitzung und eine kürzliche Anmeldung           |

Den Schlüssel eines Mitglieds rotiert nur sein Inhaber, weil der neue Schlüssel mit dessen Rechten handelt. Ein archivierter oder bereits rotierter Schlüssel lässt sich nicht rotieren; rotieren Sie stattdessen seinen Nachfolger. Ein deaktivierter Schlüssel auch nicht, weil sein Nachfolger aktiviert beginnen würde; aktivieren Sie ihn zuerst.

## Schlüssel abschalten

Neben **Rotieren** hat das Menü im Sheet eines Schlüssels drei Aktionen:

| Aktion       | Wirkung                                                                                                                                                                                                        |
| ------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Deaktivieren | Der Schlüssel hört sofort auf zu funktionieren. Sie können ihn wieder aktivieren                                                                                                                               |
| Aktivieren   | Ein deaktivierter Schlüssel funktioniert wieder. Hat eine Person ihn deaktiviert, aktiviert ihn nur eine Person, und unter **API-Schlüssel** im Konto lässt sich nur das eigene Deaktivieren rückgängig machen |
| Archivieren  | Der Schlüssel hört endgültig auf zu funktionieren, und seine eigenen [Limits](limits-and-budgets.md) werden entfernt. Sein Verlauf bleibt erhalten                                                                                                                                |

**Umbenennen** im selben Menü ändert den Namen des Schlüssels, etwa wenn er zu einer anderen App wechselt. Sein Secret funktioniert weiter, und das Audit-Protokoll hält den alten und den neuen Namen fest. Die eigenen Schlüssel zu ändern erfordert das Recht **Eigene Schlüssel verwalten**, die Schlüssel aller Personen zu ändern erfordert **Alle Schlüssel verwalten**.

Ein Schlüssel hört auch auf zu funktionieren, wenn er abläuft, wenn sein Projekt archiviert wird und wenn sein Mitglied das Projekt oder die Organisation verlässt. Kaeso schickt 7 Tage und 1 Tag vor dem Ablauf eine E-Mail. Sie geht an den Inhaber des Schlüssels, beim Schlüssel eines Dienstkontos an die Admins des Projekts. Jede Person kann diese E-Mails unter **Ihr Schlüssel läuft ab** in den **Benachrichtigungen** ihres Kontos abschalten.

**API-Schlüssel** in Ihrem [Konto](account.md) listet Ihre eigenen Schlüssel aus allen Projekten, wo Sie sie deaktivieren, aktivieren oder archivieren können. Neue Schlüssel erstellen Sie in einem Projekt.

## Erlaubte Netzwerke

Eine Liste erlaubter Netzwerke begrenzt, von wo Schlüssel funktionieren. Die Organisation, ein Projekt, ein Schlüssel und ein Plattform-Schlüssel können je eine halten, mit bis zu 50 IPv4- oder IPv6-Netzwerken in CIDR-Schreibweise, etwa `203.0.113.0/24` oder `2001:db8::/32`. Eine einzelne Adresse zählt als Netzwerk mit einer Adresse.

| Liste               | Wo Sie sie festlegen                            | Wer sie festlegt                                                                                   |
| ------------------- | ----------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Organisation        | **Einstellungen** › Ihre Organisation › **Sicherheit**  | **Erlaubte Netzwerke festlegen**, aus einer Konsolensitzung                                         |
| Projekt             | Die **Einstellungen** des Projekts              | **Erlaubte Netzwerke festlegen** im Projekt, aus einer Konsolensitzung                              |
| Schlüssel           | Das Sheet des Schlüssels                        | **Alle Schlüssel verwalten**                                                                        |
| Tokeneintrag | Das Sheet des Eintrags unter **Identitätsanbieter-Token** | **Alle Schlüssel verwalten**, aus einer Konsolensitzung |
| Plattform-Schlüssel | Die Details des Plattform-Schlüssels            | **Plattform-Schlüssel erstellen** und jedes Recht der Rolle Admin, aus einer Konsolensitzung        |

Eine Anfrage wird nur angenommen, wenn die Adresse des Aufrufers in jeder gesetzten Liste liegt: in der der Organisation, des Projekts und des Schlüssels. Für einen Plattform-Schlüssel gelten die Liste der Organisation und seine eigene. Eine leere Liste setzt keine eigene Grenze.

Eine Liste engt die Listen über ihr nur ein, daher lehnt Kaeso ein Netzwerk außerhalb von ihnen ab: Die Netzwerke eines Projekts liegen in denen der Organisation, die eines Schlüssels in beiden. Die Organisation kann ihre eigene Liste jederzeit einengen. Was sie dabei aus einer tieferen Liste ausschließt, lässt niemanden herein, und einen solchen Schlüssel zu rotieren funktioniert weiterhin.

Die Liste der Organisation, eines Projekts oder eines Plattform-Schlüssels zu ändern erfordert eine Anmeldung in den letzten 15 Minuten. API-Schlüssel können diese Listen nicht ändern, ein geleakter Schlüssel kann also nicht erweitern, von wo er funktioniert. Ein Schlüssel mit Plattformzugriff kann die Liste eines Schlüssels in seinem Projekt festlegen und einem Schlüssel, den er erstellt oder rotiert, eine Liste geben, aber nur innerhalb seiner eigenen. Ein rotierter Schlüssel behält seine Liste.

Kaeso prüft jede Anfrage, die ein Schlüssel authentifiziert: die Modell-API mit ihren Dateien, Batches und Echtzeit-WebSockets, die Platform API und das MCP-Portal. Eine abgelehnte Anfrage erhält einen 403, der die Adresse des Aufrufers nennt. Das Anfrageprotokoll verzeichnet abgelehnte Modellanfragen, und `kaeso_ip_allowlist_refusals_total` zählt jede Ablehnung nach Liste ([Zustand und Metriken](../self-hosting/monitoring.md)). Eine geänderte Liste gilt auf jedem Gateway ab der nächsten Anfrage.

Agenten und Anmeldungen am MCP-Portal halten Tokens, die überall funktionieren, wo ihr Client läuft, wie ein Schlüssel. Daher folgen auch sie den Listen der Organisation und des Projekts. Ein Aufruf eines Agenten in einer Organisation oder einem ihrer Projekte und jeder Aufruf einer Portal-Anmeldung kommt nur von innerhalb dieser Listen durch. Ein Client, der Kaeso von den Servern seines Herstellers aus erreicht, etwa Claude im Web, funktioniert dann nur, wenn die Listen die Adressen dieser Server enthalten.

Konsolensitzungen werden nicht geprüft, eine Liste sperrt also niemanden aus der Konsole aus, in der sie sich ändern lässt. Quellschlüssel und SCIM-Tokens werden ebenfalls nicht geprüft. Bevor Sie eine Liste speichern, die Ihre eigene Adresse auslässt, fragt die Konsole nach, weil die API-Schlüssel, Agenten und Portal-Anmeldungen, die Sie von dort nutzen, dann nicht mehr funktionieren.

> [!IMPORTANT]
> Die Liste ist nur so gut wie `KAESO_TRUSTED_PROXIES`. Kaeso liest die Adresse des Aufrufers nur dann aus `X-Forwarded-For`, wenn ein vertrauenswürdiger Proxy den Header sendet, und nie aus `Forwarded` oder anderen Headern. Vertrauen Sie zu vielen, kann ein Aufrufer jede Adresse vorgeben; vertrauen Sie zu wenigen, sieht jeder Aufrufer wie Ihr Proxy aus ([Reverse-Proxys](../self-hosting/domains-and-tls.md)).

Während eines Rolling Updates prüfen Gateways einer früheren Version die Listen noch nicht.

## Plattform-Schlüssel

Plattform-Schlüssel sind für Skripte und Infrastruktur, die die ganze Organisation verwalten, etwa Terraform. Ein Plattform-Schlüssel beginnt mit `sk-kso-org-`. Er handelt mit den Rechten der Rolle Admin in der Organisation und jedem Projekt und ruft nie Modelle auf.

1. Öffnen Sie **Einstellungen** › Ihre Organisation › **Plattform-Schlüssel** und wählen Sie **Plattform-Schlüssel erstellen**.
2. Geben Sie an, was den Schlüssel verwendet und wann er abläuft. Die Optionen und die maximale Schlüssellaufzeit der Organisation sind dieselben wie bei API-Schlüsseln.

Einen Plattform-Schlüssel zu erstellen erfordert das Recht **Plattform-Schlüssel erstellen**, jedes Recht der Rolle Admin, eine Konsolensitzung und eine kürzliche Anmeldung. Eine Rolle mit jedem Recht der Rolle Admin genügt, wie auch immer sie heißt; fehlt eines, bleiben **Plattform-Schlüssel erstellen**, **Rotieren** und das Bearbeiten der erlaubten Netzwerke eines Schlüssels deaktiviert und nennen den Grund. Plattform-Schlüssel deaktivieren, aktivieren und archivieren Sie wie API-Schlüssel, mit dem Recht **Plattform-Schlüssel deaktivieren**; hat eine Person einen Plattform-Schlüssel deaktiviert, aktiviert ihn nur eine Person.

**Rotieren** im Menü eines Plattform-Schlüssels funktioniert wie das [Rotieren eines API-Schlüssels](#schlüssel-rotieren) und behält den Namen des Schlüssels. Es erfordert beide Rechte, jedes Recht der Rolle Admin, eine Konsolensitzung und eine kürzliche Anmeldung.

Wählen Sie einen Plattform-Schlüssel, um seine Details zu öffnen: wer ihn wann erstellt hat, wann er abläuft, wann er zuletzt verwendet wurde, seine ID und die Aktionen seines Menüs. Nach einer Rotation verbinden **Ersetzt durch** und **Rotiert aus** den alten und den neuen Schlüssel, die denselben Namen tragen. Ein Plattform-Schlüssel, den das Audit-Log der Organisation nennt, öffnet dieselben Details.

Kaeso schickt 7 Tage und 1 Tag vor dem Ablauf eines Plattform-Schlüssels eine E-Mail, außer er ist deaktiviert, archiviert oder rotiert. Sie geht an alle in der Organisation mit **Plattform-Schlüssel erstellen** und an die Person, die den Schlüssel erstellt hat, solange sie noch Mitglied ist. Jede Person kann diese E-Mails unter **Ein Plattform-Schlüssel läuft ab** in den **Benachrichtigungen** ihres Kontos abschalten.

## Nächste Schritte

- [Modelle aufrufen](../get-started/calling-models.md): Senden Sie Ihre erste Anfrage mit dem neuen Schlüssel.
- [Limits und Budgets](limits-and-budgets.md): Begrenzen Sie, was ein Schlüssel anfragen und ausgeben darf.
- [Platform API](../api/platform-api.md): Verwalten Sie Projekte, Schlüssel und Modelle aus Skripten.

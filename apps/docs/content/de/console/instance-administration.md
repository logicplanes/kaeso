---
title: Instanzverwaltung
description: Verwalten Sie Benutzer, Organisationen, Einstellungen und Updates der ganzen Installation.
order: 25
---

Instanz-Admins betreiben die Installation. Der erste Benutzer, angelegt über den Einrichtungslink, ist einer und kann weitere zu Instanz-Admins machen. Instanz-Admin zu sein gibt keine Rechte in Organisationen: Sie sehen deren Metadaten, nie ihre Schlüssel, Protokolle oder Inhalte.

Die Seiten stehen in den **Einstellungen** unter **Instanz**: Öffnen Sie die **Einstellungen** in der Seitenleiste oder auf einem Smartphone im Menü.

## Benutzer verwalten

**Benutzer** listet jedes Konto der Installation: aktiv, deaktiviert oder gelöscht. **Benutzer einladen** lädt jemanden ohne Organisation in die Installation ein. Einer Organisation tritt die Person bei, wenn eine Organisation sie einlädt. **Letzte Anmeldung** zeigt, wann sich jeder Benutzer zuletzt angemeldet hat, mit welcher Methode auch immer; das Einschalten der Zwei-Faktor-Authentifizierung zählt nicht als Anmeldung. Bei jemandem, der sich nicht mehr angemeldet hat, seit die Installation das festhält, steht **Nie**.

**Zwei-Faktor** zeigt, wer eine Authenticator-App nutzt. Instanz-Admins tragen das Abzeichen **Instanz-Admin**, und **Verwaltet von** nennt die Organisation, die ein Konto verwaltet ([verwaltete Konten](../self-hosting/single-sign-on-accounts.md#verwaltete-konten)). Wählen Sie einen Benutzer, um sein Sheet zu öffnen. Es listet die Organisationen, denen er angehört, mit seiner Rolle in jeder, und hat diese Aktionen:

| Aktion | Wirkung |
| --- | --- |
| Instanz-Admin | Macht den Benutzer zum Instanz-Admin oder nimmt ihm diese Rolle |
| Deaktivieren, Reaktivieren | Sperrt die Anmeldung, beendet seine Sitzungen und deaktiviert seine Schlüssel, oder erlaubt sie wieder |
| Sitzungen beenden | Meldet den Benutzer überall ab und widerruft seine Agenten |
| Zwei-Faktor zurücksetzen | Entfernt Authenticator-App und Wiederherstellungscodes, für jemanden, der beides verloren hat; beendet auch seine Sitzungen und Agenten |
| Benutzer löschen | Entfernt Namen und E-Mail-Adresse und archiviert die Schlüssel. Der Verlauf zeigt einen gelöschten Benutzer |

Kaeso informiert den Benutzer per E-Mail, wenn Sie seine Sitzungen beenden oder seine Zwei-Faktor-Authentifizierung zurücksetzen.

**Einladungen** neben **Benutzer** listet die noch offenen Einladungen zur Installation, mit wer sie geschickt hat und wann sie ablaufen; **Alle** zeigt auch die angenommenen, widerrufenen und abgelaufenen. **Erneut senden** schickt eine Einladung mit einem neuen Link, der 21 Tage gilt, auch nach ihrem Ablauf, und der alte Link funktioniert nicht mehr. **Widerrufen** nimmt eine zurück. Beides braucht **Benutzer verwalten** und erscheint im Audit-Log.

## Organisationen verwalten

**Organisationen** listet jede Organisation mit ihren Mitgliedern, Projekten und ihrem Zustand. **Organisation erstellen** legt eine mit dem Inhaber an, den Sie wählen, oder mit Ihnen als Inhaber, wenn Sie niemanden wählen. **Anmeldung** sagt, ob eine Organisation Single Sign-on, Zwei-Faktor-Authentifizierung oder beides verlangt, und **Single Sign-on** filtert die Liste nach Organisationen mit oder ohne SSO-Verbindung.

Die Seite einer Organisation zeigt ihre Metadaten, Inhaber, Mitglieder und Projekte. Sie zeigt außerdem ihre Anfragen, Token, Kosten und gespeicherten Protokolle der letzten 30 Tage. Dort können Sie die Organisation umbenennen, löschen und wiederherstellen.

Um in eine Organisation zu gelangen, wählen Sie **Inhaber hinzufügen** und einen beliebigen aktiven Benutzer, oder **Mich selbst hinzufügen**. Das Audit-Log der Organisation verzeichnet das. Für eine zur Löschung vorgemerkte Organisation löscht **Jetzt löschen** sie sofort statt nach ihrer Schonfrist.

## Installationseinstellungen ändern

Unter **Allgemein**:

| Einstellung | Auswahl |
| --- | --- |
| Kontoerstellung | **Nur auf Einladung**, **Erlaubte E-Mail-Domains** oder **Alle**. Eingeladene können ihr Konto immer anlegen |
| Organisationserstellung | **Nur Instanz-Admins**, **Benutzer erlaubter Domains** oder **Alle angemeldeten Benutzer** |
| Erlaubte Domains | Die Domains für die beiden Einstellungen darüber. `*.example.com` umfasst Subdomains |
| Single Sign-on für Instanz-Admins | **Keine** oder eine Organisation mit Single Sign-on, deren Anbieter ihre verwalteten Instanz-Admins zur Verwaltung der Instanz anmelden darf ([Instanz-Admins](../self-hosting/single-sign-on-accounts.md#instanz-admins)) |
| Zeitzone | Die Zeitzone der Installation. Die Konsole zeigt jede Zeit darin, für alle, Übersicht und Analytics zählen nach ihren Tagen, Anfrageprotokoll und Audit-Log filtern nach ihren Tagen, und das Update-Fenster richtet sich nach ihr. **Diese Zone verwenden** wechselt zu der Ihres Browsers |
| Wechselkurse holen | Ob die Installation die Referenzkurse der EZB an jedem Arbeitstag holt, der Tag der neuesten und warum der letzte Abruf fehlschlug. Aus behält die vorhandenen Kurse ([Währungen](../concepts/currencies.md)) |
| Geteilte Links | **Geteilte Links erlauben** lässt Organisationen [Nutzung ablesen und teilen](share-usage.md); aus, funktioniert kein Link mehr. **Erstellt mit Kaeso** zeigt ein kleines Zeichen am Fuß geteilter Seiten |
| Löschen von Organisationen | Ob sich Organisationen überhaupt löschen lassen, und die Schonfrist, 1 bis 90 Tage |

Unter **Protokollierung** legt **Aufbewahrung der Anfrageprotokolle** die Standards für neue Organisationen fest und die längste Aufbewahrung, die eine Organisation wählen darf. Wird die längste gesenkt, sinkt jede Organisation darüber auf sie, und ihre älteren Einträge werden sofort gelöscht, wie wenn eine Organisation ihre Aufbewahrung verkürzt.

Kontoerstellung, Organisationserstellung oder die erlaubten Domains zu ändern erfordert eine kürzliche Anmeldung. Single Sign-on für Instanz-Admins zu ändern erfordert eine mit Passwort oder Anmeldelink; ohne sie ändert ein Operator es auf dem Server mit `kaeso-instance sso instance-admins` ([Kaeso-Befehle ausführen](../self-hosting/installation.md#kaeso-befehle-ausführen)). Die Einrichtungsseite setzt die Zeitzone anfangs auf die des ersten Benutzers, und Nutzungsdiagramme zählen weiter nach UTC-Tagen.

Passwörter, Anmeldelinks und E-Mail legt die [Konfiguration](../self-hosting/configuration.md) des Gateways fest. **Allgemein** zeigt, ob Passwörter und Anmeldelinks eingeschaltet sind, und **System** die E-Mail, beide nur zur Ansicht. Single Sign-on richtet jede Organisation auf ihrer Seite **Sicherheit** ein. **Test-E-Mail senden** auf **System** prüft, ob das Gateway E-Mails senden kann.

## Agenten zulassen

Agenten wie Claude Code oder Codex handeln über den [MCP-Server](../api/mcp.md) für ihren Benutzer. Unter **Allgemein** enthält **Agenten** die Agenten-Richtlinie der Instanz:

| Einstellung | Was sie bewirkt |
| --- | --- |
| Agenten zulassen | Standardmäßig an. Ausgeschaltet kann sich kein Agent anmelden, und jeder Agent erhält bei seiner nächsten Anfrage 403 |
| Höchstens auf der Instanz | **Keine**, **Lesen**, **Konfigurieren** oder **Admin**, für die Instanzrechte, die ein Instanz-Admin seinen Agenten geben kann. **Konfigurieren** ist der Standard |

Nur die Konsolensitzung eines Instanz-Admins ändert die Richtlinie; kein Agent kann das. Ein Agent macht nie jemanden zum Instanz-Admin, ändert nie Single Sign-on für Instanz-Admins und löscht nie einen Benutzer oder eine Organisation sofort. [Instanzrechte](../concepts/rights.md#instanzrechte) listet, was jedes Recht erlaubt.

## System prüfen

**System** zeigt Version und Zustand des Gateways und ob PostgreSQL, ClickHouse und Valkey laufen. ClickHouse erscheint als aus, wenn die Installation keine Anfrageprotokolle speichert. Es zeigt außerdem den Puffer der Anfrageprotokolle, den Speicher und wie das Gateway E-Mails sendet. Die Seite aktualisiert sich alle 10 Sekunden.

Stimmt am Server oder an den Speichern des Gateways etwas nicht oder ist eine Einstellung wahrscheinlich ein Versehen, beginnt die Seite mit **Was zu prüfen ist** und sagt, was zu tun ist. Bei mehreren Gateways steht dort, was das antwortende gefunden hat. Das Gateway protokolliert dasselbe als Warnung, `a setting to check`: beim Start, bei der Uhr, sobald es sie falsch findet, bei einem Proxy mit der ersten Anfrage, die über ihn kommt, und bei den Verbindungen einige Minuten später noch einmal, wenn es alle Gateways gezählt hat.

| Einstellung | Wann Kaeso sie nennt |
| --- | --- |
| Uhr des Servers | Die Uhr des Servers weicht mehr als eine Minute von den Servern ab, bei denen Kaeso Modelldaten und Releases abfragt. Codes aus Authenticator-Apps und Single Sign-on können dann fehlschlagen, und Zeiten in Protokollen und Nutzung sind falsch. Schalten Sie die Zeitsynchronisierung (NTP) des Servers ein |
| PostgreSQL | Die Festplatte von PostgreSQL war in den letzten 10 Minuten voll, neue Einträge lassen sich dann nicht speichern. Schaffen Sie Platz oder vergrößern Sie die Festplatte |
| Valkey | Mindestens 95 % des `maxmemory` von Valkey sind belegt. Ist es voll, lehnt Kaeso Anfragen unter einem harten Budget ab, und andere Limits greifen nicht ([Datenbanken](../self-hosting/configuration.md#datenbanken)). Geben Sie ihm mehr Speicher; im Compose-Paket erhöhen Sie `VALKEY_MAXMEMORY` |
| ClickHouse | Die Festplatte von ClickHouse ist voll, Anfrageprotokolle warten deshalb im Speicher des Gateways. Schaffen Sie Platz oder vergrößern Sie die Festplatte |
| `KAESO_CLICKHOUSE_URL` | ClickHouse lehnt den Benutzer oder das Passwort ab, deshalb werden keine Anfrageprotokolle geschrieben |
| `KAESO_TRUSTED_PROXIES` | Eine Adresse in einem privaten Netzwerk leitet Anfragen für andere weiter und steht nicht in der Liste, sodass [erlaubte Netzwerke](api-keys.md#erlaubte-netzwerke) und Limits pro Adresse sie statt des Aufrufers sehen. Ist sie Ihr Proxy, ergänzen Sie seine genaue Adresse ([eigener Reverse Proxy](../self-hosting/domains-and-tls.md#eigenen-reverse-proxy-verwenden)); wenn nicht, lassen Sie die Liste, wie sie ist. Oder die Liste umfasst jede Adresse, sodass ein Aufrufer die Adresse wählen kann, die Kaeso sieht |
| `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`, `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`, `KAESO_WEBHOOKS_ALLOWED_NETWORKS`, `KAESO_GUARDRAILS_ALLOWED_NETWORKS` | Die Liste umfasst jede Adresse, `0.0.0.0/0` oder `::/0` |
| `KAESO_VALKEY_URL` | Valkey hat ein `maxmemory` und darf Schlüssel verdrängen, auch die Zähler der Limits; es braucht `maxmemory-policy noeviction` |
| `KAESO_POSTGRES_POOL_SIZE` | Alle Gateways zusammen dürfen mehr Verbindungen öffnen, als `max_connections` von PostgreSQL erlaubt. Hinter einem Pooler wie PgBouncer, der die Verbindungen des Servers teilt, ist das in Ordnung |
| `KAESO_SMTP_FROM` | E-Mails werden von einer Adresse bei `localhost` gesendet |
| `KAESO_SMTP_TLS` | Das SMTP-Passwort geht unverschlüsselt an einen Server außerhalb dieses Netzwerks |
| `KAESO_MAIL_TRANSPORT` | Passwörter sind aus, und die Installation sendet keine Anmeldelinks |

**Modelldaten** zeigt die Daten von [KPMR](../kpmr/index.md), die in Gebrauch sind: ihre Quelle, wann sie abgerufen wurden, wie viele Modelle sie enthalten, ob sie automatisch synchronisiert werden, und die letzte Synchronisierung mit gegebenenfalls ihrem Fehler. Das Gateway hält die Daten selbst aktuell; nur die [Konfiguration](../self-hosting/configuration.md#kpmr) ändert, wie. **Jetzt synchronisieren** ruft sie sofort ab und sagt, wie viele Preise sich geändert haben; dafür muss die automatische Synchronisierung an sein. Ist KPMR nicht erreichbar, bleiben die aktuellen Daten in Gebrauch.

## Kaeso aktualisieren

Mit dem [Updater](../self-hosting/upgrades.md#der-updater), den das Installationsskript einschaltet, installiert Kaeso neue Releases im Update-Fenster selbst oder dann, wenn Sie auf **Jetzt aktualisieren** klicken. **Updates** beginnt mit der Version der Installation und damit, ob sie aktuell ist. Ist ein Release erschienen, zeigt die Seite den Schritt von Ihrer Version zu dieser, was es bringt und wann es sich installiert; **Release-Notizen** öffnet die Notizen aller Releases seither. Das Gateway sucht alle 5 Minuten nach Releases. Die Seite sagt, wann es zuletzt gesucht hat und wenn eine Suche fehlgeschlagen ist, und **Jetzt prüfen** sucht sofort.

- **Auch Vorabversionen** bietet zusätzlich Release Candidates an. Nur die [Konfiguration](../self-hosting/configuration.md) des Gateways schaltet die Suche ab, für Installationen ohne Internetzugang.
- **Wie Updates installiert werden** wählt **Automatisch**, die Voreinstellung, oder **Von Hand**. Automatisch installieren sich neue Releases im Update-Fenster; von Hand wird nichts installiert, bis Sie auf **Jetzt aktualisieren** klicken. **Automatisch** zu wählen verlangt eine kürzliche Anmeldung.
- **Update-Fenster** legt fest, wann sich Releases automatisch installieren: **Jeden Tag** oder an einem Tag der Woche, zu einer Stunde in der Zeitzone der Installation. Zu Beginn jeden Tag um 03:00. Eine Änderung verlangt bei automatischen Updates eine kürzliche Anmeldung.
- **Jetzt aktualisieren** installiert das neueste Release, nachdem Sie bestätigt haben, in beiden Modi. Es bittet Sie um eine erneute Anmeldung, wenn Ihre letzte nicht kürzlich war. Danach begleitet die Seite jeden Schritt, bis Kaeso wieder läuft; Sie können sie währenddessen verlassen.
- Bei Updates von Hand wartet jedes Release auf Sie, in beiden Modi außerdem eine neue Hauptversion oder ein Release mit Schritten von Hand. Eine Markierung **Neu** neben **Updates** in der Seitenleiste der Einstellungen zeigt das an. Für ein Release, das der Updater nicht installieren kann, zeigt die Seite die Befehle und die Upgrade-Anleitung: die des Installers oder, bei einer Installation aus dem [Helm-Chart](../self-hosting/platforms/kubernetes.md), `helm upgrade`. Ohne Updater wartet so jedes Release.
- Endet ein Update nicht wie geplant, sagt die Seite zuerst, welche Version jetzt läuft, dann, warum das Update endete und was zu tun ist. Solange Updates automatisch installiert werden, überspringt das Update-Fenster dieses Release und installiert das nächste; bei Updates von Hand startet es **Erneut versuchen** noch einmal.

**Bisherige Updates** listet jedes Update mit der Person, die es gestartet hat, oder **Automatisch**, und sagt, was schiefging, wo etwas schiefging. Jedes öffnet die Notizen seines Releases: für die laufende Version und neuere in der Konsole, für ältere auf GitHub.

Am Ende der Seite hat **Für die Entwickler von Kaeso** zwei Schalter. **Anonymer Nutzungsbericht** schaltet den Bericht ein oder aus, den das Gateway einmal am Tag an `update.kaeso.app` sendet. **Ansehen, was drinsteht** zeigt ihn genau so, wie er als Nächstes hinausgehen würde, und wann er es zuletzt tat. Es wird nichts gesendet, bevor ein Instanz-Admin zustimmt: Wenn einer die Konsole zum ersten Mal öffnet, nachdem der Bericht dazugekommen ist, zeigt ein Dialog den Bericht und fragt mit zwei gleichwertigen Antworten, ob er gesendet werden soll. Der Schalter ändert die Antwort jederzeit, und das Audit-Log hält jede fest ([Was Kaeso nach Hause sendet](../self-hosting/usage-report.md)).

**Feedback aus der Konsole** sagt, ob Personen im Kontomenü Feedback senden können; ausgeschaltet blendet es **Feedback senden** für alle aus. **Ansehen, wie es gesendet wird** zeigt den Fingerabdruck des Schlüssels, mit dem die Installation es signiert, und wann zuletzt Feedback hinausging ([Feedback aus der Konsole](../self-hosting/feedback.md)).

**Ankündigungen von Kaeso** unter **Wie und wann** sagt, ob Personen sehen, was die Entwickler von Kaeso ankündigen: ein Fenster mit einem Bild und einem kurzen Text, einmal für jede Person, wenn sie die Konsole öffnet. Ausgeschaltet holt das Gateway keine ([Ankündigungen von Kaeso](../self-hosting/announcements.md)).

Nach einem Update sieht jeder, der die Konsole öffnet, einmal **Neu in Kaeso**. Der Dialog zeigt die neue Version auf ihrem eigenen Artwork, das sich nie ändert, mit ihren Verbesserungen, und **Nächstes** führt durch jedes verpasste Release, durch Vorabversionen nur, wenn die Installation sie bezieht. **Weiter zur Konsole**, Escape oder ein Klick daneben schließt den Dialog. **Release-Notizen** unter **Updates** und die Version unter **Info** am Ende der Einstellungen zeigen die Notizen der laufenden Version erneut; **Neuigkeiten** darin öffnet diesen Dialog wieder.

## Audit-Log lesen

Das **Audit-Log** der Instanz verzeichnet Änderungen an Benutzern, Organisationen und den Einstellungen der Installation, jeweils mit Urheber und Zeitpunkt. Es kennzeichnet Änderungen von Agenten wie das Audit-Log einer Organisation, und der Filter **Agenten** zeigt nur diese ([Audit-Log lesen](organizations-and-projects.md#audit-log-lesen)). **JSON Lines exportieren** lädt die Ereignisse herunter, die die Filter zeigen, eines pro Zeile, das neueste zuerst, und das Log verzeichnet den Export. `instance/audit-log/export` der Platform API tut dasselbe mit dem Recht `instance.audit_log.export`.

Das Blatt eines Benutzers unter **Benutzer** öffnet es mit **Änderungen dieser Person** bei seinen Änderungen und mit **Änderungen an dieser Person** bei den Änderungen an ihm.

## Nächste Schritte

- [Konfiguration](../self-hosting/configuration.md): Legen Sie Anmeldemethoden, E-Mail und andere Einstellungen des Gateways fest.
- [Upgrades](../self-hosting/upgrades.md): Bringen Sie die Installation auf ein neues Release, mit oder ohne Updater.
- [Anmeldung und Single Sign-on](../self-hosting/sign-in.md): Kommen Sie wieder hinein, wenn sich niemand mehr anmelden kann.

---
title: Installation absichern
description: Schützen Sie Hauptschlüssel, Anmeldung, Netzwerk und Anfrageinhalte einer Installation, die Sie betreiben, Punkt für Punkt.
nav: Sicherheit
order: 13
---

Betreiben Sie Kaeso so, dass nur die Personen und Apps es erreichen, die Sie wählen, seine Secrets verschlüsselt bleiben und Sie sehen, was sich geändert hat. Jeder Abschnitt ist ein Punkt zum Prüfen, mit der Seite, die die Einzelheiten hat.

## Hauptschlüssel getrennt aufbewahren

Die Hauptschlüssel verschlüsseln die Secrets, die Kaeso speichert, etwa Anbieter-Schlüssel. Ein Datenbank-Backup kann sie ohne die Hauptschlüssel nicht entschlüsseln. Bewahren Sie deshalb eine Kopie in einem Passwortmanager oder einem Secret-Speicher auf, nie neben den Datenbank-Dumps ([Hauptschlüssel sicher aufbewahren](backups.md#hauptschlüssel-sicher-aufbewahren)).

Rotieren Sie den Hauptschlüssel, wenn jemand geht, der ihn lesen konnte ([Hauptschlüssel rotieren](backups.md#hauptschlüssel-rotieren)).

## Nur HTTPS ausliefern

Caddy bezieht ein Zertifikat für Ihre Domain und liefert die Konsole, die APIs und den MCP-Server über HTTPS aus ([Zertifikat beziehen](domains-and-tls.md#zertifikat-beziehen)). Das Gateway nimmt nur eine öffentliche URL mit `https` an, außer `http` auf einer Loopback-Adresse für die Entwicklung ([Adressen](configuration.md#adressen)).

Hinter einem eigenen Proxy lassen Sie diesen TLS beenden und veröffentlichen Gateway und Konsole nur auf der Loopback-Adresse ([Eigenen Reverse Proxy verwenden](domains-and-tls.md#eigenen-reverse-proxy-verwenden)).

## Interne Ports privat halten

- **Metriken.** Das Gateway liefert Prometheus-Metriken auf Port 9100 aus. Leiten Sie diesen Port nie öffentlich weiter ([Metriken](monitoring.md#metriken)).
- **Client-Adressen.** `KAESO_TRUSTED_PROXIES` listet die Proxys, deren `X-Forwarded-For` das Gateway glaubt. Die Client-Adressen in den Logs, die Drosselung von Anmeldungen und die Drosselung von API-Schlüsseln hängen davon ab. Tragen Sie deshalb nur Ihren eigenen Proxy ein ([Adressen](configuration.md#adressen)).

## Festlegen, wie sich Personen anmelden

- **Je Organisation.** Eine Organisation kann von ihren Mitgliedern Single Sign-on oder Zwei-Faktor-Authentifizierung verlangen ([Single Sign-on oder Zwei-Faktor-Authentifizierung verlangen](../console/single-sign-on.md#single-sign-on-oder-zwei-faktor-authentifizierung-verlangen)).
- **Für die ganze Installation.** Damit sich alle nur über Identitätsanbieter anmelden, schalten Sie Passwörter und Anmeldelinks aus ([Ohne Passwörter und Anmeldelinks betreiben](sign-in.md#ohne-passwörter-und-anmeldelinks-betreiben)).
- **Für Sie selbst.** Schalten Sie für Ihr eigenes Konto die Zwei-Faktor-Authentifizierung ein ([Konto](../console/account.md#zwei-faktor-authentifizierung-einschalten)).
- **Wenn nichts mehr geht.** Ein einmaliger Anmeldelink, auf dem Server ausgegeben, bringt einen Admin wieder hinein, und das Audit-Log hält ihn fest ([Wieder hineinkommen](sign-in.md#wieder-hineinkommen)).

## Schlüsseln nur geben, was sie brauchen

Geben Sie jeder App einen eigenen [API-Schlüssel](../console/api-keys.md), mit Ablaufdatum, den Modellen, die sie braucht, und eigenen Limits. Standardmäßig läuft ein Schlüssel nach 90 Tagen ab, und eine Organisation oder ein Projekt kann eine längste Laufzeit festlegen.

[Erlaubte Netzwerke](../console/api-keys.md#erlaubte-netzwerke) begrenzen, von wo aus Schlüssel funktionieren, für die Organisation, ein Projekt oder einen einzelnen Schlüssel.

## Festlegen, was das Gateway erreichen darf

Die Adressen eigener Anbieter, MCP-Server, Webhooks und Guardrail-Dienste wählen die Admins der Organisationen. Das Gateway prüft jede Verbindung dorthin nach der DNS-Auflösung und lehnt private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen ab, außer eine Einstellung erlaubt ein Netzwerk:

- [Eigene Anbieter](configuration.md#eigene-anbieter)
- [MCP-Server](configuration.md#mcp-server)
- [Webhooks](configuration.md#webhooks)
- [Guardrails](configuration.md#guardrails)

Erlauben Sie ein Netzwerk nur, wenn jeder Admin einer Organisation die Server darin über das Gateway erreichen darf.

## Anfrageinhalte nur so lange wie nötig behalten

Jede Organisation legt fest, ob ihre Anfrageprotokolle die Inhalte von Anfragen und Antworten behalten, und wie lange. Standardmäßig bleiben die Inhalte 30 Tage und der Rest jedes Eintrags 90 Tage ([Aufbewahrung](../console/log-retention.md#aufbewahrung)). Die Installation legt die Standardwerte für neue Organisationen fest und die längste Aufbewahrung, die eine Organisation wählen darf. Prompts, Antworten und Client-Adressen in den Protokollen sind oft personenbezogene Daten ([Personenbezogene Daten in Protokollen](../console/log-retention.md#personenbezogene-daten-in-protokollen)).

## Sagen, dass eine KI antwortet

Kaeso leitet Anfragen an Modelle weiter, die Anbieter bereitstellen, und ist selbst kein KI-Modell. Artikel 50 der KI-Verordnung der EU (Verordnung (EU) 2024/1689) verlangt, dass Menschen erfahren, wenn sie es mit einem KI-System zu tun haben, und dass erzeugte Inhalte gekennzeichnet sind. Diese Pflichten treffen, wer das KI-System anbietet oder betreibt, das Menschen nutzen, etwa eine App, die Sie auf Kaeso aufbauen. Kaeso fügt den Antworten, die es weitergibt, keinen solchen Hinweis und keine Kennzeichnung hinzu, also müssen Ihre Apps das tun.

## Aktuell bleiben und hinschauen

- **Updates.** Sicherheitskorrekturen erscheinen nur im neuesten Release ([Sicherheitsrichtlinie](https://github.com/logicplanes/kaeso/security/policy)). Der Updater installiert neue Releases in Ihrem Update-Fenster oder wenn Sie auf **Jetzt aktualisieren** klicken ([Der Updater](upgrades.md#der-updater)).
- **Audit-Log.** Das Audit-Log der Instanz hält Änderungen an Benutzern, Organisationen und den Einstellungen der Installation fest, jeweils mit der Person, die sie gemacht hat ([Audit-Log lesen](../console/instance-administration.md#audit-log-lesen)).
- **Erratene Schlüssel.** Das Gateway sperrt eine Client-Adresse nach zu vielen fehlgeschlagenen Schlüsselsuchen ([Drosselung von API-Schlüsseln](configuration.md#drosselung-von-api-schlüsseln)).
- **Quantencomputer.** [Post-Quanten-Kryptografie](post-quantum.md) erklärt, was eine Installation vor ihnen schützt und was von anderen abhängt.

## Eine Sicherheitslücke melden

Öffnen Sie für ein Sicherheitsproblem kein öffentliches Issue. Melden Sie es vertraulich über die [private Meldung von Sicherheitslücken auf GitHub](https://github.com/logicplanes/kaeso/security/advisories/new).

## Nächste Schritte

- [Backups und Hauptschlüssel](backups.md): Sichern Sie die Datenbanken und Hauptschlüssel, und rotieren Sie den Hauptschlüssel.
- [Anmeldung und Single Sign-on](sign-in.md): Legen Sie fest, wie sich Personen anmelden, und kommen Sie wieder hinein, wenn nichts mehr geht.
- [Zustand und Metriken](monitoring.md): Prüfen Sie den Zustand, lesen Sie Prometheus-Metriken ab und lesen Sie die Protokolle.

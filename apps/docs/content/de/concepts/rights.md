---
title: Rechte
description: Jedes Recht in Organisationen, Projekten, der Instanz und Konten nachschlagen, wer es hat und nach welchen Regeln es vergeben wird.
order: 4
---

Ein Recht erlaubt eine Art von Aktion und wird als `resource.action` geschrieben, etwa `keys.all.view`. Jede Operation der Platform API unter `orgs/{org}` prüft genau ein Recht, auf der Organisation oder dem Projekt in ihrem Pfad. [Mitglieder und Rollen](../console/members-and-roles.md) zeigt, wie Sie Rollen und Rechte in der Konsole vergeben.

Ihr eigenes Konto in einer Konsolensitzung zu verwalten, braucht kein Recht. Die Instanzverwaltung ist ein Flag an einem Benutzer, keine Rolle: Sie gibt jedes [Instanzrecht](#instanzrechte) und keine Rechte in Organisationen oder Projekten. Agenten brauchen jedes Instanz- und [Kontorecht](#kontorechte) eigens vergeben ([Agenten](#agenten)).

## Hinweise

Die Tabellen unten kennzeichnen manche Rechte mit diesen Hinweisen:

- **Erfordert.** Das Recht lässt sich nur zusammen mit den Rechten vergeben, die es nennt. Jedes Organisationsrecht erfordert zusätzlich `org.view`, jedes Projektrecht `project.view`. Kaeso lehnt eine Änderung ab, die ein Recht ohne das Erforderliche gibt, ändert aber nie bereits gespeicherte Rechte.
- **Sensibel.** Das Recht legt sensible Daten offen oder ist schwer rückgängig zu machen. Vergeben Sie es mit Bedacht.
- **Kürzliche Anmeldung.** Wer das Recht aus einer Konsolensitzung nutzt, muss sich in den letzten 15 Minuten angemeldet haben.
- **Nur Kaeso Cloud.** Das Recht wirkt auf einer selbst gehosteten Installation nicht.

## Rollen

Jedes Mitglied einer Organisation hat eine Organisationsrolle. Jedes Projektmitglied und jedes Dienstkonto hat eine Projektrolle. Über die Rolle hinaus können Sie einzelne Rechte hinzufügen oder entziehen. Eine Änderung an einer Rolle gilt für alle, die sie haben.

Integrierte Rollen sind in jeder Organisation gleich, und niemand kann sie ändern. In der Platform API sind ihre IDs ihre englischen Namen in Kleinbuchstaben.

| Organisationsrolle | Beschreibung |
| --- | --- |
| Inhaber | Hat jedes Recht, jetzt und in künftigen Versionen; nur Inhaber verwalten Inhaber. |
| Admin | Verwaltet die Organisation und jedes Projekt, außer Löschen, Inhaberwechsel und Abrechnung. |
| Abrechnung | Verwaltet die Abrechnung und sieht Nutzung und Kosten aller Projekte. |
| Entwickler | Erstellt Projekte und sieht Nutzung, Kosten, Anbieter-Schlüssel und MCP-Server; arbeitet in zugewiesenen Projekten. |
| Prüfer | Liest für Prüfungen die ganze Organisation samt Audit-Log und allen Projekten, ändert nichts; sieht nie Prompts oder Ausgaben. |
| Mitglied | Sieht die Organisation und ihre Mitglieder; arbeitet in zugewiesenen Projekten. |

| Projektrolle | Beschreibung |
| --- | --- |
| Admin | Verwaltet das Projekt: Mitglieder, Schlüssel, Dienstkonten, Modelle, Tools, Limits, Protokolle und Einstellungen. |
| Entwickler | Ruft Modelle und Tools auf, wählt die Tools des Projekts und liest das Projekt, auch Prompts und Ausgaben. |
| Betrachter | Liest Einstellungen, Modelle, Tools, Limits, Schlüssel, Nutzung und Protokoll-Metadaten des Projekts und nutzt seine Tools. |

### Was jede integrierte Rolle enthält

Eine Organisationsrolle enthält auch Rechte in jedem Projekt, zusätzlich zur eigenen Projektrolle des Mitglieds dort:

| Organisationsrolle | Organisationsrechte | Rechte in jedem Projekt |
| --- | --- | --- |
| Inhaber | Alle, auch die künftiger Versionen | Alle |
| Admin | Alle außer `org.delete`, `org.ownership.transfer` und `billing.manage` | Alle |
| Abrechnung | `org.view`, `members.view`, `projects.view.all`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `usage.share`, `billing.view`, `billing.manage`, `org.limits.view`, `org.limits.manage` | Keine |
| Entwickler | `org.view`, `members.view`, `projects.create`, `provider_credentials.view`, `providers.custom.view`, `mcp_servers.view`, `guardrails.view`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `usage.share`, `org.limits.view` | Keine |
| Prüfer | `org.view`, `members.view`, `projects.view.all`, `provider_credentials.view`, `providers.custom.view`, `mcp_servers.view`, `guardrails.view`, `platform_keys.view`, `webhooks.view`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `billing.view`, `audit_log.view`, `audit_log.export`, `org.limits.view` | Die des Betrachters ohne `tools.use` und `project.audit_log.view` |
| Mitglied | `org.view`, `members.view`, `usage.share` | Keine |

| Projektrolle | Rechte |
| --- | --- |
| Admin | Alle Projektrechte |
| Entwickler | Die des Betrachters und `api.request`, `playground.use`, `keys.own.create`, `keys.own.manage`, `logs.content.view`, `logs.feedback.manage`, `tools.manage`, `sources.manage`, `prompts.manage`, `datasets.view`, `datasets.manage`, `datasets.logs.add`, `evals.view`, `evals.run` |
| Betrachter | `project.view`, `project.members.view`, `service_accounts.view`, `keys.all.view`, `models.view`, `tools.view`, `tools.use`, `limits.view`, `logs.metadata.view`, `sources.view`, `prompts.view`, `usage.view`, `costs.view` |

Zwei Organisationsrechte reichen ebenfalls in jedes Projekt. `projects.view.all` gibt `project.view`, und `projects.archive.any` gibt `project.view` und `project.archive`.

Die Rechte eines Mitglieds in einem Projekt ergeben sich aus drei Quellen: seiner Projektrolle, den Rechten seiner Organisationsrolle in jedem Projekt und dem, was diese beiden Rechte erreichen. Wer einer Organisation beitritt, kommt dadurch in kein Projekt: Er tritt den Projekten bei, die seine Einladung nennt, oder denen, zu denen man ihn später hinzufügt.

### Eigene Rollen

- Mit `roles.manage` kann eine Organisation bis zu 50 eigene Rollen festlegen, für die Organisation oder für Projekte. Organisationsrollen enthalten Organisationsrechte und Rechte in jedem Projekt. Projektrollen enthalten Projektrechte.
- Alle mit `org.view` sehen die eigenen Rollen.
- Ein Name hat 1 bis 50 Zeichen und ist pro Organisation und Geltungsbereich eindeutig, ohne Rücksicht auf Groß- und Kleinschreibung. Er darf weder `custom` noch der Name einer integrierten Rolle dieses Geltungsbereichs sein. Eine Beschreibung hat höchstens 200 Zeichen. Beide sind eine Zeile, ohne unsichtbare Zeichen.
- Eigene Rollen können keine Inhaber machen. Inhaber ist nur die integrierte Rolle, und nur Inhaber haben `org.ownership.transfer`: Keine eigene Rolle und keine einzelne Änderung kann es vergeben.
- Eine Rolle, die ein Mitglied, ein aktives Dienstkonto oder eine offene Einladung hat, können Sie nicht löschen. Ebenso wenig die Rolle, die Personen erhalten, die über Single Sign-on kommen.

## Vergaberegeln

Jede Änderung an Rollen und Rechten folgt diesen Regeln:

1. **Nur vergeben, was Sie selbst haben.** Sie können nur Rechte vergeben, die Sie selbst im selben Bereich haben: Organisationsrechte in der Organisation, Projektrechte in diesem Projekt. Rechte in jedem Projekt können Sie nur vergeben, wenn Sie sie in jedem Projekt haben. Die Regel gilt, wenn Sie:
   - Rolle oder Rechte eines Mitglieds ändern;
   - jemanden einladen oder eine Einladung erneut senden;
   - ein Projektmitglied hinzufügen;
   - ein Dienstkonto oder eine eigene Rolle erstellen oder ändern;
   - die Rolle für Single Sign-on wählen.
2. **Nur auf Gleichgestellte wirken.** Sie können Rolle und Rechte eines Mitglieds nur ändern oder das Mitglied entfernen, wenn Sie jedes Recht haben, das das Mitglied in diesem Geltungsbereich hat. In einem Projekt zählen dazu auch die Rechte, die ihm seine Organisationsrolle dort gibt. Dasselbe gilt, wenn Sie ein Dienstkonto ändern oder archivieren.
3. **Inhaber verwalten Inhaber.** Nur Inhaber machen, ändern, entfernen und laden Inhaber ein, in der Organisation und in jedem ihrer Projekte, und nur ein Inhaber überträgt die Inhaberschaft. Eine Organisation verliert nie ihren letzten Inhaber.
4. **Erforderliche Rechte werden geprüft.** Kaeso prüft, was jedes Recht erfordert, das eine Änderung gibt. Eine Änderung kann kein Recht entfernen, das ein verbleibendes Recht erfordert, auch wenn diesem schon ein anderes seiner erforderlichen Rechte fehlt. Kaeso lehnt eine Änderung an einer eigenen Rolle ab, nach der ein Träger der Rolle ein Recht ohne ein erforderliches hätte. Die eigenen Rechte der Träger ändern sich dabei nie.
5. **Schlüssel haben keine eigenen Rechte.** Ein API-Schlüssel handelt als sein Mitglied oder Dienstkonto in seinem Projekt. Ein Plattform-Schlüssel einer Organisation handelt mit den Rechten der Rolle Admin in seiner Organisation.

Die [Platform API](../api/platform-api.md) beschreibt die Routen für Rechte, Rollen und Vergaben.

## Organisationsrechte

### Organisation

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `org.view` | Organisation ansehen | Die Organisation, ihre Einstellungen und Rollen sehen. |  |
| `org.update` | Organisation bearbeiten | Die Organisation umbenennen und Bild und allgemeine Einstellungen ändern. |  |
| `org.delete` | Organisation löschen | Die Organisation zur Löschung vormerken oder sie in der Wartezeit wiederherstellen. | sensibel; kürzliche Anmeldung |
| `org.ownership.transfer` | Inhaberschaft übertragen | Ein anderes Mitglied an Ihrer Stelle zum Inhaber machen; nur Inhaber haben dieses Recht. | sensibel; kürzliche Anmeldung; erfordert `members.view` |
| `webhooks.view` | Webhooks ansehen | Die Webhooks der Organisation sehen, was sie empfangen und ihre letzten Zustellungen (nie Geheimnisse). |  |
| `webhooks.manage` | Webhooks verwalten | Webhooks hinzufügen, ändern, testen und löschen und ihre Signaturgeheimnisse rotieren. | sensibel; kürzliche Anmeldung; erfordert `webhooks.view` |

### Mitglieder & Zugriff

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `members.view` | Mitglieder ansehen | Mitglieder, ihre Rollen und ihre Rechte sehen. |  |
| `members.invite` | Mitglieder einladen | Personen per E-Mail mit einer Rolle einladen, die Sie selbst vergeben dürften. | erfordert `members.view` |
| `members.invites.revoke` | Einladungen zurückziehen | Offene Einladungen zurückziehen. | erfordert `members.view` |
| `members.remove` | Mitglieder entfernen | Mitglieder aus der Organisation entfernen und ihre Schlüssel darin archivieren. | sensibel; erfordert `members.view` |
| `members.rights.update` | Rollen zuweisen | Organisationsrollen und einzelne Organisationsrechte von Mitgliedern ändern. | erfordert `members.view` |
| `roles.manage` | Rollen verwalten | Eigene Rollen der Organisation erstellen, bearbeiten und löschen. |  |

### Projekte

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `projects.view.all` | Alle Projekte ansehen | Jedes Projekt sehen, auch solche ohne das Mitglied. |  |
| `projects.create` | Projekte erstellen | Projekte erstellen; wer eines erstellt, wird dessen Admin. |  |
| `projects.archive.any` | Beliebige Projekte archivieren | Jedes Projekt samt allen Schlüsseln archivieren. | sensibel; erfordert `projects.view.all` |

### Anbieter

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `provider_credentials.view` | Anbieter-Schlüssel ansehen | Die Anbieter-Schlüssel der Organisation sehen (nur Metadaten, nie Secrets). |  |
| `provider_credentials.create` | Anbieter-Schlüssel hinzufügen | Der Organisation Anbieter-Schlüssel hinzufügen. | kürzliche Anmeldung; erfordert `provider_credentials.view` |
| `provider_credentials.replace` | Anbieter-Schlüssel ändern | Anbieter-Schlüssel ersetzen und umbenennen, je Anbieter den Standard wählen und Schlüssel Projekten zuweisen. | kürzliche Anmeldung; erfordert `provider_credentials.view` |
| `provider_credentials.delete` | Anbieter-Schlüssel löschen | Einen Anbieter-Schlüssel aus der Organisation entfernen. | sensibel; erfordert `provider_credentials.view` |
| `providers.custom.view` | Eigene Anbieter ansehen | Die eigenen Anbieter der Organisation mit ihren Adressen und Formaten sehen. |  |
| `providers.custom.manage` | Eigene Anbieter verwalten | Eigene Anbieter der Organisation hinzufügen, ändern und löschen, also die Endpunkte, die ihre Anfragen und Schlüssel erhalten. | sensibel; kürzliche Anmeldung; erfordert `providers.custom.view` |

### MCP-Server

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `mcp_servers.view` | MCP-Server ansehen | Die MCP-Server der Organisation, ihre Tools und wie Kaeso sich bei ihnen anmeldet, sehen (nie Secrets). |  |
| `mcp_servers.manage` | MCP-Server verwalten | MCP-Server hinzufügen, sich bei ihnen anmelden, sie ändern und löschen und ihre geänderten Tools freigeben. | sensibel; kürzliche Anmeldung; erfordert `mcp_servers.view` |

### Sicherheit

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `security.sso.manage` | SSO verwalten | Den Identitätsanbieter der Organisation einrichten und die Rolle der Personen festlegen, die darüber beitreten. | kürzliche Anmeldung |
| `security.sso.require` | SSO verlangen | Von den Konten, die diese Organisation verwaltet, die Anmeldung nur über ihre SSO verlangen. | sensibel; kürzliche Anmeldung |
| `security.2fa.require` | Zwei-Faktor verlangen | Zwei-Faktor-Authentifizierung für Mitglieder verlangen. | kürzliche Anmeldung |
| `security.key_policy.manage` | Schlüssellaufzeit festlegen | Die maximale Schlüssellaufzeit der Organisation festlegen. |  |
| `security.allowed_networks.manage` | Erlaubte Netzwerke festlegen | Die Netzwerke festlegen, aus denen die API-Schlüssel der Organisation genutzt werden dürfen. | kürzliche Anmeldung |
| `guardrails.view` | Guardrails ansehen | Die Guardrails der Organisation und die Projekte, die sie nutzen, sehen (nie ihre Secrets). |  |
| `guardrails.manage` | Guardrails verwalten | Guardrails hinzufügen, ändern, testen und löschen und die Projekte wählen, die sie nutzen. | sensibel; kürzliche Anmeldung; erfordert `guardrails.view` |

### Schlüssel

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `platform_keys.view` | Plattform-Schlüssel ansehen | Die Plattform-Schlüssel der Organisation sehen (Metadaten). |  |
| `platform_keys.create` | Plattform-Schlüssel erstellen | Plattform-Schlüssel erstellen und rotieren, die alles auf Organisationsebene verwalten. | sensibel; kürzliche Anmeldung; erfordert `platform_keys.view` |
| `platform_keys.revoke` | Plattform-Schlüssel deaktivieren | Plattform-Schlüssel der Organisation deaktivieren, aktivieren oder archivieren. | erfordert `platform_keys.view` |

### Protokolle & Daten

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `logs.settings.manage` | Protokollierung verwalten | Aufbewahrung festlegen und Inhaltsprotokollierung und aufbewahrte Medien der Organisation ein- oder ausschalten. | sensibel; kürzliche Anmeldung |
| `logs.storage.view` | Protokollspeicher ansehen | Sehen, wie viele Protokolleinträge es gibt und wie viel Platz sie belegen. |  |
| `logs.delete` | Protokolle löschen | Protokolle der Organisation für einen Zeitraum löschen. | sensibel; kürzliche Anmeldung; erfordert `logs.storage.view` |

### Nutzung & Abrechnung

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `usage.org.view` | Gesamtnutzung ansehen | Die Nutzung aller Projekte sehen. |  |
| `costs.org.view` | Gesamtkosten ansehen | Die Kosten aller Projekte sehen. | erfordert `usage.org.view` |
| `usage.share` | Nutzung teilen | Schreibgeschützte Links zu sichtbarer Nutzung, Mitgliedsstatistiken und Budgets teilen und die eigenen ändern und widerrufen. |  |
| `usage.share.manage` | Geteilte Links verwalten | Alle geteilten Links sehen, ändern und widerrufen und festlegen, wen Links erreichen dürfen und wie lange. | sensibel; erfordert `usage.share` |
| `billing.view` | Abrechnung ansehen | Tarif, Rechnungen und Zahlungsstatus sehen (Kaeso Cloud). | nur Kaeso Cloud |
| `billing.manage` | Abrechnung verwalten | Tarif und Zahlungsmethode ändern (Kaeso Cloud). | nur Kaeso Cloud; erfordert `billing.view` |

### Audit

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `audit_log.view` | Audit-Log ansehen | Das Audit-Log der Organisation lesen. |  |
| `audit_log.export` | Audit-Log exportieren | Das Audit-Log der Organisation exportieren. | erfordert `audit_log.view` |

### Limits & Budgets

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `org.limits.view` | Organisationslimits ansehen | Die Limits und Budgets der Organisation sehen, die über ihre Projekte zählen. |  |
| `org.limits.manage` | Organisationslimits verwalten | Limits und Budgets der Organisation hinzufügen, ändern und entfernen. | erfordert `org.limits.view` |

## Projektrechte

### Projekt

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `project.view` | Projekt ansehen | Das Projekt und seine Einstellungen sehen. |  |
| `project.update` | Projekt bearbeiten | Das Projekt umbenennen und seine Einstellungen und sein Bild ändern. |  |
| `project.archive` | Projekt archivieren | Dieses Projekt samt allen Schlüsseln archivieren. | sensibel |

### Mitglieder & Zugriff

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `project.members.view` | Mitglieder ansehen | Die Mitglieder des Projekts, ihre Rollen und ihre Rechte sehen. |  |
| `project.members.add` | Mitglieder hinzufügen | Mitglieder der Organisation mit einer Rolle hinzufügen, die Sie selbst vergeben dürften. | erfordert `project.members.view` |
| `project.members.remove` | Mitglieder entfernen | Mitglieder aus dem Projekt entfernen und ihre Schlüssel darin archivieren. | erfordert `project.members.view` |
| `project.members.rights.update` | Rollen zuweisen | Projektrollen und einzelne Projektrechte von Mitgliedern ändern. | erfordert `project.members.view` |
| `service_accounts.view` | Dienstkonten ansehen | Die Dienstkonten des Projekts und ihre Rechte sehen. |  |
| `service_accounts.create` | Dienstkonten erstellen | Dienstkonten mit Rechten erstellen, die Sie selbst haben. | erfordert `service_accounts.view` |
| `service_accounts.rights.update` | Dienstkonten ändern | Dienstkonten umbenennen und ihre Rollen und Rechte ändern. | erfordert `service_accounts.view` |
| `service_accounts.archive` | Dienstkonten archivieren | Dienstkonten samt ihren Schlüsseln archivieren. | erfordert `service_accounts.view` |

### Modellnutzung

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `api.request` | Modelle aufrufen | Die Modelle des Projekts über die Modell-API aufrufen. |  |
| `playground.use` | Playground nutzen | Die Modelle des Projekts im Playground der Konsole aufrufen. |  |

### Schlüssel

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `keys.own.create` | Eigene Schlüssel erstellen | API-Schlüssel für sich selbst erstellen und rotieren. |  |
| `keys.own.manage` | Eigene Schlüssel verwalten | Eigene API-Schlüssel deaktivieren, aktivieren oder archivieren. |  |
| `keys.all.view` | Alle Schlüssel ansehen | Jeden Schlüssel im Projekt sehen (Metadaten). |  |
| `keys.all.manage` | Alle Schlüssel verwalten | Schlüssel aller Personen im Projekt deaktivieren, aktivieren oder archivieren. | erfordert `keys.all.view` |
| `keys.all.create` | Schlüssel für Mitglieder erstellen | Benutzereigene API-Schlüssel für andere berechtigte Mitglieder dieses Projekts bereitstellen. | sensibel; erfordert `project.members.view`, `keys.all.view` |
| `service_accounts.keys.create` | Dienstkonto-Schlüssel erstellen | Schlüssel für die Dienstkonten des Projekts erstellen und rotieren. | erfordert `service_accounts.view` |
| `keys.platform_access.grant` | Plattformzugriff vergeben | Einem neuen Schlüssel Zugriff auf die Platform API geben. | sensibel; kürzliche Anmeldung |
| `security.key_policy.project.manage` | Schlüssellaufzeit festlegen | Die maximale Schlüssellaufzeit des Projekts festlegen. |  |
| `security.allowed_networks.project.manage` | Erlaubte Netzwerke festlegen | Die Netzwerke festlegen, aus denen die API-Schlüssel des Projekts genutzt werden dürfen. | kürzliche Anmeldung |

### Modelle

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `models.view` | Modelle ansehen | Modelle, Aliasse und Routing des Projekts sehen. |  |
| `models.manage` | Modelle verwalten | Modelle und Aliasse hinzufügen, ändern und entfernen. | erfordert `models.view` |
| `prices.manage` | Preise verwalten | Die Preise festlegen, planen und entfernen, die das Projekt für seine Modelle zahlt. | erfordert `models.view` |

### Tools

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `tools.view` | Tools ansehen | Die MCP-Server und Tools des Projekts sowie die mit seinem Portal verbundenen Clients sehen. |  |
| `tools.manage` | Tools verwalten | Server und Tools des Projekts auswählen, festlegen, wer sie nutzen darf, und Clients trennen. | erfordert `tools.view` |
| `tools.use` | Tools nutzen | Die Tools des Projekts über sein MCP-Portal aufrufen. | erfordert `tools.view` |

### Limits & Budgets

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `limits.view` | Limits ansehen | Projekt-, Mitglieds- und Schlüssellimits, Budgets und Modellzugriff sehen. |  |
| `limits.manage` | Limits verwalten | Projekt-, Mitglieds- und Schlüssellimits, Budgets und Modellzugriff ändern. | erfordert `limits.view` |
| `sessions.stop` | Sitzungen stoppen | Agent-Sitzungen des Projekts stoppen, ihre laufenden Anfragen beenden und sie weiterlaufen lassen. | erfordert `logs.metadata.view` |

### Protokolle & Daten

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `logs.metadata.view` | Anfrageprotokolle ansehen | Anfrageprotokolle sehen: Modell, Token, Kosten, Latenz, Status und Schlüssel. |  |
| `logs.content.view` | Prompts und Ausgaben ansehen | Anfrage- und Antwortinhalte in den Protokollen sehen. | sensibel; erfordert `logs.metadata.view` |
| `logs.export` | Protokolle exportieren | Die Anfrageprotokolle des Projekts exportieren. | sensibel; erfordert `logs.metadata.view` |
| `logs.feedback.manage` | Anfragen bewerten | Einer protokollierten Anfrage Feedback-Bewertungen geben und sie entfernen. | erfordert `logs.metadata.view` |
| `logs.content.manage` | Inhaltsprotokollierung schalten | Inhaltsprotokollierung und aufbewahrte Medien für dieses Projekt ein- oder ausschalten. | sensibel |
| `sources.view` | Quellen ansehen | Die Quellen des Projekts sehen, wie jede eingerichtet ist und was sie zuletzt gemeldet hat (nie Schlüssel). |  |
| `sources.manage` | Quellen verwalten | Quellen des Projekts hinzufügen, ändern, deaktivieren und archivieren und ihre Schlüssel ersetzen. | erfordert `sources.view` |

### Prompts & Evals

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `prompts.view` | Prompts ansehen | Die Prompts des Projekts, ihre Versionen und Labels sehen und wie jede Version genutzt wird. |  |
| `prompts.manage` | Prompts verwalten | Prompts und Versionen hinzufügen, Labels verschieben und Prompts archivieren. | erfordert `prompts.view` |
| `datasets.view` | Datensätze ansehen | Die Datensätze des Projekts und ihre Einträge mit Prompts und Antworten sehen und exportieren. | sensibel |
| `datasets.manage` | Datensätze verwalten | Datensätze und ihre Einträge hinzufügen, ändern, hochladen und archivieren. | sensibel; erfordert `datasets.view` |
| `datasets.logs.add` | Protokollierte Anfragen zu Datensätzen hinzufügen | Protokollierte Anfragen und ihre Antworten in die Datensätze des Projekts kopieren. | sensibel; erfordert `datasets.view`, `logs.content.view` |
| `evals.view` | Evals ansehen | Die Evals des Projekts mit Antworten, Bewertungen und Kosten sehen und exportieren. | sensibel; erfordert `datasets.view` |
| `evals.run` | Evals ausführen | Evals starten und abbrechen; sie rufen Modelle als Sie auf und zählen gegen Ihre Limits. | sensibel; erfordert `evals.view`, `datasets.view` |

### Nutzung & Kosten

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `usage.view` | Nutzung ansehen | Die Nutzung des Projekts sehen. |  |
| `costs.view` | Kosten ansehen | Die Kosten des Projekts sehen. | erfordert `usage.view` |

### Audit

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `project.audit_log.view` | Projekt-Audit-Log ansehen | Das Audit-Log der Änderungen in diesem Projekt lesen. |  |

## Instanzrechte

Jede Route unter `instance/*` prüft eines dieser Rechte. Die Konsolensitzung eines Instanz-Admins hat sie alle. Ein Agent braucht jedes davon vergeben, von einem Instanz-Admin, innerhalb der Agenten-Richtlinie der Instanz. Jedes Instanzrecht erfordert zusätzlich `instance.system.view`.

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `instance.system.view` | System ansehen | Das System und seine Modelldaten, die Instanzeinstellungen und den Update-Status sehen. |  |
| `instance.settings.manage` | Instanzeinstellungen ändern | Allgemeine, Mail-, Protokoll-, Zeitzonen- und Kontoeinstellungen ändern, eine Test-E-Mail senden und Modelldaten sofort abrufen. | sensibel |
| `instance.updates.manage` | Updates verwalten | Sofort nach neuen Releases suchen und die Update-Einstellungen ändern, solange Updates von Hand installiert werden. | sensibel |
| `instance.updates.apply` | Updates installieren | Ein Release sofort installieren, automatische Updates einschalten und festlegen, wann sie installiert werden. | sensibel; erfordert `instance.updates.manage` |
| `instance.users.view` | Benutzer ansehen | Jedes Konto der Instanz und seine Organisationen sehen. |  |
| `instance.users.manage` | Benutzer verwalten | Konten einladen, deaktivieren und reaktivieren, ihre Sitzungen beenden und ihre Zwei-Faktor-Authentifizierung zurücksetzen. | sensibel; erfordert `instance.users.view` |
| `instance.orgs.view` | Organisationen ansehen | Jede Organisation mit ihren Mitgliedern, Projekten und ihrer Nutzung sehen. |  |
| `instance.orgs.manage` | Organisationen verwalten | Organisationen erstellen und umbenennen, Inhaber ernennen und ihre Löschung planen oder abbrechen. | sensibel; erfordert `instance.orgs.view` |
| `instance.audit_log.view` | Instanz-Audit-Log ansehen | Das Audit-Log der Instanz lesen. |  |
| `instance.audit_log.export` | Instanz-Audit-Log exportieren | Das Audit-Log der Instanz exportieren. | erfordert `instance.audit_log.view` |

Automatische Updates einzuschalten verlangt `instance.updates.apply` und eine kürzliche Anmeldung. Solange sie eingeschaltet sind, verschiebt ein anderer Release-Kanal oder ein anderes Update-Fenster, was wann installiert wird, und verlangt dasselbe; eine andere Zeitzone verlangt es neben `instance.settings.manage`. Der Wechsel zu Updates von Hand und Änderungen, solange Updates von Hand installiert werden, verlangen nur `instance.updates.manage`.

## Kontorechte

Die Routen unter `me/*`, die ein Agent nutzen kann, prüfen eines dieser Rechte. Eine Konsolensitzung braucht keines davon. Jedes Kontorecht erfordert zusätzlich `account.view`, das jeder Agent hat.

| Recht | Name | Was es erlaubt | Hinweise |
| --- | --- | --- | --- |
| `account.view` | Konto ansehen | Profil, Organisationen, Benachrichtigungseinstellungen und Neuigkeiten sehen. |  |
| `account.update` | Profil bearbeiten | Name, Bild, Sprache und Darstellung ändern. |  |
| `account.keys.view` | Eigene Schlüssel ansehen | Die API-Schlüssel des Kontos in jedem Projekt sehen (Metadaten). |  |
| `account.keys.manage` | Eigene Schlüssel verwalten | Die API-Schlüssel des Kontos deaktivieren, aktivieren oder archivieren. | sensibel; erfordert `account.keys.view` |
| `account.notifications.manage` | Benachrichtigungen ändern | Wählen, welche E-Mails das Konto erhält. |  |
| `account.memberships.leave` | Organisationen verlassen | Organisationen verlassen, denen das Konto angehört. | sensibel |

## Agenten

Ein Agent verbindet sich über den [MCP-Server](../api/mcp.md) und handelt für den Benutzer, der ihn autorisiert hat. Er hat nie ein Recht, das seinem Benutzer fehlt, und der Benutzer wählt, welche seiner Rechte er erhält.

### Vorlagen

Die Konsole bietet vier Vorlagen für einen Agenten. Jede ist ein Ausgangspunkt, und Sie können darüber hinaus einzelne Rechte hinzufügen oder entziehen.

| Vorlage | Organisationsrechte | Projektrechte | Kontorechte | Instanz-Vorlage |
| --- | --- | --- | --- | --- |
| Observer | `org.view`, `members.view`, `projects.view.all`, `mcp_servers.view`, `guardrails.view`, `webhooks.view`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `audit_log.view`, `org.limits.view` | `project.view`, `models.view`, `tools.view`, `limits.view`, `logs.metadata.view`, `prompts.view`, `usage.view`, `costs.view`, `project.audit_log.view` | `account.view` | Lesen |
| Builder | Die der Rolle Entwickler | Die der Rolle Entwickler ohne `logs.content.view`, `tools.use` und die Rechte `datasets.*` und `evals.*`, und `models.manage` | `account.view`, `account.keys.view` | Keine |
| Operator | Die der Rolle Admin, ohne die Rechte, die Agenten nie erhalten | Alle außer `tools.use` | Alle außer `account.keys.manage` und `account.memberships.leave` | Konfigurieren |
| Vollzugriff | Alle außer den Rechten, die Agenten nie erhalten | Alle außer `tools.use` | Alle | Admin |

Builder ist der Standard. Die Instanz-Vorlage gilt nur für Instanz-Admins:

| Instanz-Vorlage | Rechte |
| --- | --- |
| Keine | Keine |
| Lesen | `instance.system.view`, `instance.users.view`, `instance.orgs.view`, `instance.audit_log.view` |
| Konfigurieren | Die von Lesen und `instance.settings.manage`, `instance.updates.manage` |
| Admin | Alle Instanzrechte |

### Wirksame Rechte

Kaeso ermittelt die Rechte eines Agenten bei jeder Anfrage neu, sodass eine Änderung am Benutzer, an einer Rolle oder an einer Richtlinie sofort gilt:

- **In einer Organisation:** die Rechte, die der Agent dort erhalten hat und die sein Benutzer jetzt hat, innerhalb der Agenten-Richtlinie der Organisation. Die Richtlinie nennt eine Vorlage, und Agenten erhalten höchstens die Rechte dieser Vorlage und der Vorlagen davor.
- **In einem Projekt:** die Projektrechte, die der Agent dort erhalten hat, innerhalb derselben Richtlinie, und die, die `projects.view.all` oder `projects.archive.any` erreichen. Nur diese beiden Rechte, wenn der Agent sie selbst hat, reichen in Projekte. Der Benutzer muss jedes davon im Projekt haben.
- **Auf der Instanz:** die Instanzrechte, die der Agent erhalten hat, solange sein Benutzer Instanz-Admin ist, innerhalb der Agenten-Richtlinie der Instanz.
- **Im Konto:** die Kontorechte, die der Agent erhalten hat, und immer `account.view`.

Eine Organisation, die keine Agenten zulässt, ist jedem Agenten verschlossen. Eine Instanz, die keine Agenten zulässt, stoppt sie alle.

### Nie für Agenten

Kein Agent erhält `org.ownership.transfer`, `security.sso.manage`, `security.sso.require`, `webhooks.manage` oder `tools.use`: Ein MCP-Client erreicht die Tools eines Projekts nur über dessen Portal, angemeldet von einer Person, und nur eine Person wählt, wohin die Benachrichtigungen der Organisation gehen. Agenten können auch ihren eigenen Zugriff nicht erweitern, keine anderen Agenten autorisieren und niemandes Agenten verwalten. Die Kontosicherheit berühren sie nie: die E-Mail-Adresse, das Passwort, die Zwei-Faktor-Authentifizierung, Wiederherstellungscodes, Sitzungen, Verknüpfungen mit Single Sign-on und das Löschen des Kontos. [Tools](../api/mcp.md#tools) listet Aktionen, für die kein Agent ein Tool hat.

### Sensible Rechte

Ein Recht, das in den Tabellen oben sensibel ist oder eine kürzliche Anmeldung erfordert, ist für Agenten sensibel, und die Konsole kennzeichnet es mit ⚠. Es einem Agenten zu geben, erfordert eine Anmeldung in den letzten 15 Minuten und eine Bestätigung. Der Agent nutzt es dann ohne eigene kürzliche Anmeldung.

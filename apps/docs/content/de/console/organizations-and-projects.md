---
title: Organisationen und Projekte
description: Erstellen Sie Organisationen und Projekte, verbinden Sie Single Sign-on und verwalten Sie ihre Einstellungen.
order: 20
---

Eine Organisation umfasst Mitglieder, Anbieter-Schlüssel und Projekte. Ein Projekt umfasst einen Modellkatalog, API-Schlüssel, Dienstkonten, Limits und Anfrageprotokolle. Personen gehören einer Organisation mit einer Organisationsrolle an und jedem ihrer Projekte mit einer Projektrolle.

## Organisation erstellen

Öffnen Sie in einer Organisation das Menü oben in der Seitenleiste (auf einem Smartphone: den Namen der Organisation oder des Projekts oben im Menü) und wählen Sie **Organisation erstellen**. Sie werden Inhaber der neuen Organisation, und sie beginnt ohne Projekte. Wer Organisationen erstellen darf, legt die Installation fest ([Instanzeinstellungen](instance-administration.md#installationseinstellungen-ändern)).

Dasselbe Menü listet Ihre Organisationen und wechselt zwischen ihnen. Wer Kaeso oder eine andere Organisation öffnet, sieht die **Übersicht** der Organisation; ein Projekt öffnen Sie dort oder in der Navigation.

## Nutzung ablesen

Die **Übersicht** und die **Analysen** der Organisation und jedes Projekts zeigen Anfragen, Token, Kosten und Fehler über die Zeit. [Nutzung ablesen und teilen](share-usage.md) erklärt jede Ansicht und wie Sie sie mit Personen ohne Konto teilen.

## Organisationseinstellungen ändern

Öffnen Sie in der Seitenleiste die **Organisationseinstellungen** oder auf einem Smartphone im Menü die **Einstellungen**. Dort finden Sie diese Seiten:

| Seite | Inhalt |
| --- | --- |
| Allgemein | Bild, Name, Währung, Zeitzone für Limits und Organisations-ID, **Inhaberschaft übertragen** und das Löschen der Organisation. **Währung** ist die, in der die Organisation Ausgaben, Preise und Budgets zeigt ([Währungen](../concepts/currencies.md)). **Zeitzone für Limits** ist die, in der Tages-, Wochen- und Monatslimits neu beginnen, standardmäßig die der Instanz ([Limits und Budgets](limits-and-budgets.md#fenster)) |
| Mitglieder | Mitglieder, Einladungen und Rollen ([Mitglieder und Rollen](members-and-roles.md)) |
| Sicherheit | Single Sign-on, Provisionierung, die Anforderungen an die Anmeldung, die maximale Schlüssellaufzeit und die Agenten der Mitglieder |
| Guardrails | Dienste und eingebaute Regeln, die Anfragen und Antworten prüfen ([Guardrails](guardrails.md)) |
| Plattform-Schlüssel | Schlüssel für Skripte, die die Organisation verwalten ([Plattform-Schlüssel](api-keys.md#plattform-schlüssel)) |
| Webhooks | Wohin die Benachrichtigungen der Organisation signiert gehen, etwa an Bereitschaftstools und Chat ([Webhooks](webhooks.md)) |
| Geteilte Links | Die schreibgeschützten Links der Organisation und wer sie öffnen darf ([Nutzung ablesen und teilen](share-usage.md)) |
| Protokollierung | Inhaltsprotokollierung, Aufbewahrung, Speicher und das Löschen von Protokollen ([Anfrageprotokolle](log-retention.md#aufbewahrung)), der [Antwort-Cache](response-cache.md) und [gespeicherte Antworten](#gespeicherte-antworten) |
| Audit-Log | Jede Änderung in der Organisation ([Audit-Log](#audit-log-lesen)) |

Ein Bild ist eine PNG-, JPEG- oder WebP-Datei, die die Konsole quadratisch zuschneidet.

## Single Sign-on

Mitglieder können sich über Ihren Identitätsanbieter per OpenID Connect oder SAML 2.0 anmelden, und die Organisation kann das verlangen. [Single Sign-on](single-sign-on.md) zeigt, wie Sie einen Anbieter verbinden, Ihre E-Mail-Domains verifizieren, Mitglieder anlegen lassen und Gruppen Rollen zuordnen.

## Agenten von Mitgliedern zulassen

Mitglieder können Agenten wie Claude Code oder Codex verbinden, die über den [MCP-Server](../api/mcp.md) für sie handeln. Unter **Sicherheit** enthält der Abschnitt **Agenten** die Agenten-Richtlinie der Organisation. Sie entscheidet, ob diese Agenten in der Organisation handeln dürfen und wie weit:

| Einstellung | Was sie bewirkt |
| --- | --- |
| Agenten von Mitgliedern zulassen | Standardmäßig an. Ausgeschaltet erhält jeder Agent in dieser Organisation bei seiner nächsten Anfrage 403 und arbeitet anderswo weiter |
| Höchstens erlaubt | **Observer**, **Builder**, **Operator** oder **Vollzugriff**, jeweils einschließlich der Vorlagen davor. **Vollzugriff** ist der Standard. Ein Agent erhält hier nie mehr, was auch immer sein Mitglied ihm gegeben hat |

Die Richtlinie zu ändern, erfordert **Rollen zuweisen** und eine Konsolensitzung; kein Agent kann sie ändern. [Agenten](../concepts/rights.md#vorlagen) listet, was jede Vorlage enthält.

**Agenten mit Zugang** darunter listet die Agenten, die in der Organisation handeln dürfen, mit ihrem Mitglied, ihrer Modellfamilie und wann sie erstellt und zuletzt genutzt wurden. Sie zu sehen, erfordert **Mitglieder ansehen**. **Zugang schließen** schließt die Organisation für einen Agenten und erfordert **Rollen zuweisen**. Der Agent arbeitet in den anderen Organisationen seines Mitglieds weiter, und sein Mitglied kann ihm diese wieder öffnen.

## Organisation löschen

Wählen Sie unter **Allgemein** neben **Organisation löschen** die Option **Löschen** und bestätigen Sie mit dem Namen der Organisation. Sie brauchen dafür das Recht **Organisation löschen**, das Inhaber haben, und die Installation muss das Löschen erlauben.

1. Alle API-Schlüssel der Organisation hören sofort auf zu funktionieren, und Kaeso informiert die Mitglieder per E-Mail.
2. Während einer Schonfrist von 7 Tagen (sofern die Installation keine andere festlegt) ist die Organisation schreibgeschützt, und jede Seite zeigt einen Hinweis. Ein Inhaber kann noch **Organisation wiederherstellen** wählen.
3. Nach der Schonfrist löscht Kaeso ihre Projekte, Schlüssel, Anbieter-Schlüssel, Einstellungen, Nutzung und Protokolle endgültig. Ist die Schonfrist abgelaufen, lässt sich die Organisation nicht mehr wiederherstellen, auch bevor Kaeso sie ganz gelöscht hat.

## Audit-Log lesen

Das **Audit-Log** der Organisation unter **Organisationseinstellungen** verzeichnet jede Änderung in der Organisation. Das **Audit-Log** eines Projekts in dessen Seitenleiste verzeichnet jede Änderung im Projekt.

Jeder Eintrag zeigt, wann es geschah, wer die Änderung vorgenommen hat, die Aktion und ihr Ziel. Filtern Sie nach Akteur, Aktion, Ziel-ID und Tagen. Wählen Sie einen Eintrag, um IP-Adresse, User-Agent und Anfrage-ID, geänderte Rechte und die Werte vorher und nachher zu sehen. Ein Ziel, das noch existiert, zeigt seinen Namen und öffnet sich mit einem Klick, wenn Sie es sehen dürfen: in einem Projekt ein Mitglied, ein Schlüssel, ein Modell, ein Alias, ein Dienstkonto, ein Limit, eine Tool-Freigabe oder die Einstellungen des Projekts. Ein gelöschtes Ziel behält seinen Namen, ohne Link.

Die Änderung eines Agenten zeigt das Bild des Mitglieds, für das er handelt, mit einem kleinen Bot-Abzeichen unten rechts. Fahren Sie darüber, um Mitglied, Agent und Modellfamilie zu sehen. Der Filter **Agenten** zeigt nur die Änderungen von Agenten, und die Platform API nennt den Agenten in `actor.agent` ([Aktivität und Audit](../api/mcp-protocol.md#aktivität-und-audit)).

Das Blatt eines Mitglieds öffnet das Audit-Log mit **Änderungen dieser Person** bei ihren Änderungen und mit **Änderungen an dieser Person** bei den Änderungen an ihr, für alle, die dieses Log lesen dürfen: unter **Mitglieder** in den **Organisationseinstellungen** das der Organisation, in einem Projekt das des Projekts.

| Aktion | Recht |
| --- | --- |
| Das Audit-Log der Organisation lesen | **Audit-Log ansehen** |
| Es mit den aktuellen Filtern als JSON Lines exportieren | **Audit-Log exportieren** |
| Das Audit-Log eines Projekts lesen | **Projekt-Audit-Log ansehen** |

## Projekt erstellen

Wählen Sie unter **Projekte** **Projekt erstellen** und geben Sie einen Namen ein. Sie werden Admin des Projekts. Dafür brauchen Sie das Recht **Projekte erstellen**.

**Archiviert** listet archivierte Projekte, **Alle** jedes Projekt. Die Suche findet ein Projekt nach seinem Namen, und wer die Nutzung der Organisation sehen darf, sieht bei jedem Projekt seine Anfragen der letzten 30 Tage. Für sie stellt **Sortierung** die Projekte mit den meisten Anfragen nach vorn oder, mit **Gesamtkosten ansehen**, die mit den höchsten Kosten; Projekte ohne Anfragen oder Kosten stehen zuletzt, nach Namen. Die Adresse behält die Reihenfolge, sodass Sie sie teilen können.

Alle Projekte einer Organisation sind gleich. Wer der Organisation beitritt, kommt dadurch in kein Projekt: Eine Einladung nennt die Projekte, denen jemand beitritt, und alle anderen fügen Sie auf der Seite **Mitglieder** eines Projekts hinzu.

## Projekteinstellungen ändern

Die Seite **Einstellungen** eines Projekts enthält diese Einstellungen:

| Einstellung | Wirkung |
| --- | --- |
| Bild, Projektname | Erscheinen in der Seitenleiste und in den Anfrageprotokollen |
| Projekt-ID | Die ID, die die Platform API verwendet |
| Maximale Schlüssellaufzeit | **Schlüssellaufzeit der Organisation verwenden** oder ein kürzeres Maximum für neue Schlüssel dieses Projekts |
| Inhaltsprotokollierung | Ob Anfragen und Antworten mit ihren Protokolleinträgen gespeichert werden. Lässt sich nicht einschalten, solange die Organisation sie ausgeschaltet hat |
| Medien aufbewahren | Ob protokollierte Inhalte ihre Bilder, Audios und Dateien behalten ([Anfrageprotokolle](log-retention.md#medien-in-anfragen-und-antworten)). Lässt sich nicht einschalten, solange die Organisation keine aufbewahrt |
| Wiederholungen | Wie oft, von **Nie** bis 3, eine Anfrage, die ein Modell nennt, oder ein Alias-Schritt ohne eigene Einstellung das Modell nach einer abgebrochenen Verbindung, einem 5xx oder einem überlasteten Anbieter erneut versucht ([Alias-Routen](../concepts/alias-routes.md#fallbacks)) |
| Antwort-Cache | Ob wiederholte identische Anfragen eine gespeicherte Antwort bekommen, und wie lange ([Antwort-Cache](response-cache.md#cache-einschalten)) |
| Gespeicherte Antworten | Ob Responses-Apps den Anbieter ihre Antworten aufbewahren lassen und fortsetzen dürfen ([Gespeicherte Antworten](#gespeicherte-antworten)). Lässt sich nicht einschalten, solange die Organisation es nicht erlaubt |
| Kosten in Antworten | Ob das Nutzungsobjekt einer Antwort die Kosten der Anfrage nennt ([Kosten in Antworten](../api/replies.md#kosten-in-antworten)). Standardmäßig an; aus für Apps, die Felder ablehnen, die die API ihres Anbieters nicht definiert |
| Websuchen unter einem Ausgabenbudget | Auf wie viele Suchen, standardmäßig 5, Kaeso eine Websuche begrenzt, die die App ohne Obergrenze gesendet hat, solange ein Ausgabenbudget gilt, oder **Anfrage ablehnen** ([eine Websuche ohne Obergrenze](../concepts/limits.md#eine-websuche-ohne-obergrenze)). Sichtbar für alle, die Limits sehen; ändern braucht **Limits verwalten** |
| Guardrails | Die Guardrails der Organisation, die die Anfragen dieses Projekts der Reihe nach durchlaufen ([Guardrails](guardrails.md#die-projekte-wählen)) |
| Modellabschaltung | Ob Aliasse am Abschalttag eines Modells zu seinem Ersatz wechseln und ob Anfragen an ein abgeschaltetes Modell den Ersatz bekommen ([Modell-Lebenszyklus](../concepts/model-lifecycle.md)) |
| Projekt archivieren | Archiviert das Projekt mit seinen Schlüsseln und Dienstkonten endgültig. Seine Schlüssel hören sofort auf zu funktionieren |

![Die Seite Einstellungen eines Projekts mit Bild, Name und ID, der Schlüssellaufzeit und den erlaubten Netzwerken](images/project-settings.webp "Die Einstellungen eines Projekts: Die Einstellungen folgen in der Reihenfolge der Tabelle.")

Kaeso archiviert Projekte und löscht sie nie, damit ihre Nutzung und Protokolle erhalten bleiben. Jedes Projekt lässt sich archivieren.

## Gespeicherte Antworten

Eine App im Responses-Format von OpenAI kann OpenAI bitten, eine Antwort aufzubewahren, und die Unterhaltung später mit `previous_response_id` fortsetzen, statt jedes Mal die ganze Unterhaltung zu senden ([Gesprächszustand](https://developers.openai.com/api/docs/guides/migrate-to-responses)). OpenAI bewahrt die Unterhaltung dann 30 Tage auf. Das entscheidet, wo Ihre Daten liegen, deshalb ist es aus, bis beide Schalter an sind:

1. Ein Organisations-Admin öffnet **Organisationseinstellungen**, dann **Protokollierung**, und schaltet **Gespeicherte Antworten** ein. Dafür braucht es das Recht **Organisation bearbeiten**. Ausgeschaltet, endet es in jedem Projekt.
2. Ein Projekt-Admin schaltet **Gespeicherte Antworten** in den **Einstellungen** des Projekts ein.

Dann gilt für Anfragen im Responses-Format an ein Modell von OpenAI mit einem API-Schlüssel von OpenAI:

- Kaeso verzeichnet jede Antwort, die OpenAI für das Projekt aufbewahrt: außer die Anfrage sendet `store: false`, da OpenAI Antworten standardmäßig aufbewahrt. Es speichert nur einen Hash der ID der Antwort, mit dem Projekt, dem Anbieter-Schlüssel und dem Modell.
- `previous_response_id` setzt eine Antwort nur in dem Projekt fort, das sie gespeichert hat, mit dem Anbieter-Schlüssel, der sie gespeichert hat. Ein anderes Projekt bekommt `404`, als gäbe es die Antwort nicht, auch wenn sich beide Projekte den Anbieter-Schlüssel teilen.
- `GET /v1/responses/{response_id}` liest eine gespeicherte Antwort, und `DELETE /v1/responses/{response_id}` löscht sie bei OpenAI, mit denselben Prüfungen.
- Limits reservieren auch die Token der bisherigen Unterhaltung, da OpenAI sie als Eingabe abrechnet, und der Antwort-Cache lässt diese Anfragen durch.

Kaeso lehnt `store: true` und `previous_response_id` mit `400` ab und nennt das Feld, wenn einer der Schalter aus ist, wenn das Modell in einem anderen Format oder bei einem Anbieter aufgerufen wird, der keine Antworten aufbewahrt, oder wenn der Schlüssel des Projekts eine Konto-Anmeldung wie ein ChatGPT-Abo ist; ist ein Schalter aus, sendet Kaeso `store: false`, damit OpenAI standardmäßig nichts aufbewahrt. Ein Alias geht von einem Schritt, der die Antwort nicht fortsetzen kann, zu seinem nächsten Schritt. `conversation`, `background: true` und `item_reference`-Items bleiben überall abgelehnt, außer Verweisen auf Reasoning und Text vor einem Tool-Aufruf, die Kaeso aus dem Aufbewahrten wieder einsetzt ([Formatübersetzung](../concepts/format-translation.md#responses-apps-die-store-anlassen)); `/v1/responses`-Batch-Dateien folgen denselben Regeln und lehnen auch diese ab. Schalten Sie die Schalter aus, bleiben die Antworten, die OpenAI schon aufbewahrt, dort, bis sie ablaufen; löschen Sie sie vorher, wenn nötig.

## Nächste Schritte

- [Single Sign-on](single-sign-on.md): Lassen Sie Mitglieder sich über Ihren Identitätsanbieter anmelden, und verlangen Sie es.
- [Mitglieder und Rollen](members-and-roles.md): Laden Sie Personen ein und geben Sie ihnen Rollen in der Organisation und ihren Projekten.
- [Anbieter-Schlüssel](provider-keys.md): Verbinden Sie die Schlüssel der Modellanbieter, mit denen Ihre Projekte Modelle aufrufen.
- [Protokolle aufbewahren, exportieren und löschen](log-retention.md): Legen Sie fest, was die Organisation aufbewahrt und wie lange.

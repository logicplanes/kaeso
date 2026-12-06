---
title: Konzepte
description: Lernen Sie die Begriffe dieser Seiten kennen und erfahren Sie, wie Kaeso mit Anfragen, Formaten und Rechten umgeht.
order: 4
---

Diese Seiten erklären, wie Kaeso arbeitet, damit Sie wissen, was Sie erwartet, bevor Sie sich darauf verlassen. Jede Seite dieser Dokumentation verwendet die Begriffe unten im selben Sinn.

## Begriffe

- **Installation.** Eine Kaeso-Bereitstellung: Gateway, Konsole und ihre Datenbanken unter einer Domain ([Betrieb](../self-hosting/index.md)).
- **Instanz-Admin.** Ein Benutzer, der die Installation betreibt: ihre Benutzer, Organisationen und Einstellungen. Das gibt keine Rechte in Organisationen ([Instanzverwaltung](../console/instance-administration.md)).
- **Organisation.** Enthält Mitglieder, Anbieter-Schlüssel, Plattform-Schlüssel und Projekte ([Organisationen und Projekte](../console/organizations-and-projects.md)).
- **Projekt.** Enthält einen Modellkatalog, API-Schlüssel, Dienstkonten, Limits und Anfrageprotokolle. Die Projekte einer Organisation sind alle gleich, und eine neue Organisation hat keines.
- **Mitglied.** Eine Person in einer Organisation. Ein Mitglied hat eine Organisationsrolle und in jedem seiner Projekte eine Projektrolle.
- **Dienstkonto.** Ein Projektmitglied für Software, etwa ein Deployment oder einen Job. Seine Schlüssel funktionieren weiter, wenn die Personen gehen, die sie erstellt haben.
- **Recht, Rolle.** Ein Recht erlaubt eine Art von Aktion, etwa `keys.all.view`. Eine Rolle ist eine benannte Menge von Rechten ([Rechte](rights.md)).
- **API-Schlüssel.** `sk-kso-…`, der Schlüssel eines Mitglieds oder Dienstkontos in einem Projekt. Mit Inferenzzugriff ruft er Modelle auf, mit Plattformzugriff verwaltet er das Projekt ([API-Schlüssel](../console/api-keys.md)).
- **Plattform-Schlüssel.** `sk-kso-org-…`, ein Schlüssel, der eine ganze Organisation über die Platform API verwaltet. Er ruft nie Modelle auf.
- **Anbieter.** Ein Unternehmen, dessen Modelle Kaeso aufruft, etwa OpenAI, Anthropic oder Groq. Seine ID, etwa `groq`, bezeichnet es in Modellnamen und Einstellungen ([Anbieter](providers.md)).
- **Anbieter-Schlüssel.** Der Schlüssel der Organisation für einen Modellanbieter wie OpenAI oder Anthropic, mit dem Kaeso den Anbieter aufruft. Apps sehen ihn nie ([Anbieter-Schlüssel](../console/provider-keys.md)).
- **Hauptschlüssel.** Der eigene Schlüssel der Installation, der die gespeicherten Secrets verschlüsselt, etwa Anbieter-Schlüssel ([Backups und Hauptschlüssel](../self-hosting/backups.md)).
- **Katalog.** Die Modelle, die ein Projekt aufrufen darf, mit ihren Preisen, Limits und Fähigkeiten. Sie kommen aus [KPMR](../kpmr/index.md), und ein Projekt kann eigene Modelle hinzufügen oder Felder überschreiben ([Modelle und Aliasse](../console/models-and-aliases.md)).
- **KPMR.** Die Kaeso Provider & Model Registry, die jede Installation mit von Logicplanes geprüften Modelldaten versorgt ([KPMR](../kpmr/index.md)).
- **Alias.** Ein eigener Name eines Projekts für ein Modell seines Katalogs, etwa `fast`, mit einer Route, die auf andere Modelle ausweichen kann ([Alias-Routen](alias-routes.md)).
- **Limit.** Eine Anfrage- oder Token-Rate oder ein Token- oder Ausgabenbudget, für ein Projekt, ein Mitglied oder einen Schlüssel. Ein hartes Budget lehnt Anfragen ab, ein weiches warnt nur ([Limits und Budgets](../console/limits-and-budgets.md)).
- **Anfrageprotokoll.** Der Eintrag zu einer Modellanfrage: Status, Token, Kosten, Zeiten und, wo aufbewahrt, ihr Inhalt ([Anfrageprotokolle](../console/request-logs.md)).
- **API-Format.** Die Form einer Anfrage und ihrer Antwort: OpenAI Chat Completions, Responses oder Embeddings, Anthropic Messages, Gemini oder eine Medien-API wie die Images API von OpenAI oder die von ElevenLabs ([APIs nach Anbieter](provider-apis.md)).
- **KPP.** Das Kaeso Provider Protocol, das einzige Format, in das und aus dem das Gateway jedes API-Format übersetzt ([Formatübersetzung](format-translation.md)).
- **Modell-API, Platform API.** Die beiden APIs einer Installation. Apps rufen Modelle über `/v1`, `/v1beta` und `/v2` auf, Konsole und Skripte verwalten die Installation über `/platform/v1` ([API](../api/index.md)).
- **Quelle.** Ein Client, der Anbieter ohne Kaeso aufruft, etwa Claude Code, und seine Anfragen an ein Projekt meldet, wo sie als beobachtet protokolliert und gezählt werden ([Quellen](sources.md)).
- **MCP-Server, MCP-Portal.** Ein MCP-Server bietet Tools an, etwa das Posten auf X. Jedes Projekt hat unter `/mcp/<Projekt-ID>` ein MCP-Portal, das die Tools seiner Server Clients wie claude.ai anbietet ([MCP-Portal](mcp-portal.md)).

## Nächste Schritte

- [Anbieter](providers.md): Sehen Sie, welche Anbieter Kaeso aufruft, wie Sie einen nutzen und worin sie sich unterscheiden.
- [Unterstützte Anbieter](supported-providers.md): Schlagen Sie ID, Formate und Schlüssel jedes Anbieters nach.
- [Hinweise zu Anbietern](provider-notes.md): Lesen Sie, was Sie über manche Anbieter noch wissen sollten, etwa zu Schlüsseln, Regionen und Modellen.
- [APIs nach Anbieter](provider-apis.md): Sehen Sie, welche Modell-APIs jeden Anbieter erreichen, mit seinen Modellen.
- [Ablauf einer Anfrage](request-flow.md): Verfolgen Sie eine Modellanfrage durch das Gateway, und erfahren Sie, welchen Fehler sie erhält und was sie kostet.
- [Alias-Routen](alias-routes.md): Leiten Sie jede Anfrage an einen Alias zum passenden Modell, und weichen Sie aus, wenn eines ausfällt.
- [Formatübersetzung](format-translation.md): Sehen Sie, was erhalten bleibt, wenn eine App das Modell eines anderen Anbieters aufruft.
- [Wie Limits arbeiten](limits.md): Sehen Sie, was eine laufende Anfrage von Budgets und Raten belegt und welche Funktionen ein Ausgabenbudget ablehnt.
- [Rechte](rights.md): Schlagen Sie jedes Recht nach, welche Rollen es haben und nach welchen Regeln Sie es vergeben.
- [Modell-Lebenszyklus](model-lifecycle.md): Sehen Sie, wie Kaeso Projekte vor abgeschalteten Modellen warnt und sie auf den Nachfolger umstellt.
- [Währungen](currencies.md): Zeigen Sie Ausgaben, Preise und Budgets einer Organisation in ihrer eigenen Währung, zu den Tageskursen der EZB.
- [MCP-Portal](mcp-portal.md): Geben Sie KI-Clients die Tools Ihrer MCP-Server, mit Anmeldung, Rechten, Limits und Protokollen von Kaeso.
- [Quellen](sources.md): Zählen und protokollieren Sie die Anfragen, die Coding-Agents und andere Gateways ohne Kaeso an Anbieter senden.

---
title: Prompts
description: Die Prompts eines Projekts in Versionen aufbewahren, die Version labeln, die Apps erhalten, und vergleichen, wie Versionen abschneiden.
order: 11
---

Die Seite **Prompts** eines Projekts bewahrt die Prompts auf, die seine Apps nutzen. Jeder Prompt hat nummerierte Versionen, die sich nie ändern, und Labels wie `production`, die jeweils auf eine Version zeigen. Apps nennen einen Prompt in ihren Anfragen ([Prompts in Anfragen](../api/prompts.md)), daher ändert ein verschobenes Label, was sie erhalten, ohne Deployment.

Sie brauchen das Recht **Prompts ansehen**, um die Seite zu sehen, und **Prompts verwalten**, um Prompts zu ändern. Die Rolle Betrachter hat das erste, die Rollen Entwickler und Admin haben beide.

## Einen Prompt hinzufügen

1. Öffnen Sie die Seite **Prompts** des Projekts und wählen Sie **Prompt erstellen**.
2. Geben Sie einen Namen aus Kleinbuchstaben, Ziffern und einzelnen Bindestrichen ein, etwa `support-reply`. Apps verwenden diesen Namen, daher ist er unter den nicht archivierten Prompts des Projekts eindeutig.
3. Schreiben Sie die Nachrichten seiner ersten Version. Systemnachrichten kommen zuerst, dann Nachrichten von Nutzer und Assistent, und der Text kann Variablen enthalten, geschrieben als `{{name}}`.
4. Geben Sie Variablen einen Standardwert, wenn Anfragen sie weglassen dürfen. Eine Variable ohne Standardwert braucht in jeder Anfrage einen Wert.
5. Wählen Sie optional unter **Modell und Einstellungen** ein Modell, eine Temperatur, die höchsten Ausgabe-Tokens und einen Reasoning-Aufwand. Die eigenen Einstellungen einer Anfrage gewinnen gegen diese.
6. Lassen Sie **Als production labeln** an, damit Apps diese Version erhalten, und wählen Sie **Prompt erstellen**.

## Versionen hinzufügen und Labels verschieben

Öffnen Sie einen Prompt, um seine Versionen zu sehen. **Version** wählt die angezeigte, mit ihren Nachrichten, Variablen, Einstellungen und dem, was sich geändert hat.

- **Neue Version** beginnt mit der angezeigten Version und fügt die nächste hinzu. Versionen ändern sich nie, eine Änderung ist daher immer eine neue Version. **Als production labeln** verschiebt `production` auf sie.
- **v3 labeln** lässt ein Label auf die angezeigte Version zeigen, etwa `staging` für eine Version im Test. Ein Label, das anderswohin zeigt, wandert hierher.
- Die Schaltfläche neben einem Label entfernt es. Anfragen, die ein entferntes Label nennen, werden abgelehnt.

Anfragen ohne Version erhalten `production`. `latest` bezeichnet immer die neueste Version und lässt sich nicht setzen. Apps, die sich nie ändern dürfen, legen eine Nummer fest, etwa `support-reply@3`.

Ein Prompt hat bis zu 1.000 Versionen und 20 Labels, ein Projekt bis zu 500 Prompts.

## Versionen vergleichen

**Nutzung, letzte 30 Tage** zeigt jede Version, die Anfragen bedient hat: ihre Anzahl, wie viele fehlschlugen, ihre Kosten und ihre mittlere Dauer. Dazu zeigt sie den Mittelwert jeder [Feedback-Bewertung](request-logs.md#eine-anfrage-bewerten), die die Anfragen erhielten, etwa `helpful 0,82 (14)`. Vergleichen Sie die Bewertungen einer neuen Version mit denen der alten, bevor Sie `production` auf sie verschieben.

Das Anfrageprotokoll nennt Prompt und Version jeder Anfrage, die es gefüllt hat, und seine Filter **Prompt** und **Prompt-Version** finden sie ([Anfrageprotokolle](request-logs.md)).

## Prompts in MCP-Clients nutzen

Clients, die mit dem MCP-Portal des Projekts verbunden sind, etwa Claude Code, bekommen jeden Prompt mit einem Label `production` als MCP-Prompt: einen Befehl, der die Nachrichten der Version ausfüllt, mit ihren Variablen als Argumenten. Nur Personen und Schlüssel, die Prompts ansehen dürfen, sehen sie ([MCP-Portal-API](../api/mcp-portal.md#prompts)).

## Einen Prompt archivieren

**Prompt archivieren** stoppt ihn endgültig: Anfragen, die ihn nennen, werden abgelehnt, und sein Name wird frei für einen neuen Prompt. Seine Versionen und ihre Nutzung bleiben unter **Archiviert** lesbar. Das Audit-Protokoll hält jede Änderung an Prompts, Versionen und Labels fest.

## Nächste Schritte

- [Prompts in Anfragen](../api/prompts.md): Einen Prompt, eine Version und ihre Variablen in einer Modellanfrage nennen.
- [Anfrageprotokolle](request-logs.md): Die Anfragen eines Prompts finden und bewerten.
- [Mitglieder und Rollen](members-and-roles.md): Personen die Rechte geben, Prompts anzusehen und zu verwalten.

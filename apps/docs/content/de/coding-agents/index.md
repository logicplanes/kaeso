---
title: Coding-Agents
nav: Übersicht
description: Binden Sie Claude Code, Codex, Grok Build (früher Cursor), OpenCode, Gemini CLI und andere Coding-Agents an Ihre Installation an.
order: 2
---

Richten Sie Ihren Coding-Agent mit zwei Einstellungen auf Kaeso aus: der Basis-URL und einem Kaeso-API-Schlüssel. Seine Anfragen erscheinen dann in den Anfrageprotokollen und zählen gegen die Limits und Budgets des Schlüssels.

Für Claude Code, Codex, OpenCode und Gemini CLI erledigt das ein Befehl. `kaeso setup` gibt jedem Tool einen eigenen Schlüssel und schreibt seine Einstellungen, und `kaeso setup --undo` stellt sie wieder her ([Coding-Tools anbinden](../cli/setup.md)):

```bash
kaeso setup --instance kaeso.example.com
```

Der Befehl `kaeso` läuft auf Ihrem Computer und wird [mit einer Zeile installiert](../cli/install.md), ohne Server und ohne Docker.

Jedes Tool spricht ein API-Format, und Kaeso übersetzt es für das Modell, das Sie wählen:

| Tool | Spricht | Basis-URL |
| --- | --- | --- |
| [Claude Code](claude-code.md) | Anthropic Messages | `https://kaeso.example.com` |
| [Codex](codex.md) | OpenAI Responses | `https://kaeso.example.com/v1` |
| [Desktop-App von Grok Build (früher Cursor)](grok-build.md#desktop-app-einrichten) | Chat Completions | `https://kaeso.example.com/v1` |
| [Grok Build TUI](grok-build.md#tui-einrichten) | Messages, Responses oder Chat Completions | `https://kaeso.example.com/v1` |
| [OpenCode](opencode.md) | Chat Completions | `https://kaeso.example.com/v1` |
| [Gemini CLI](gemini-cli.md) | Gemini API | `https://kaeso.example.com` |
| [Qwen Code](other-tools.md#qwen-code) | Chat Completions | `https://kaeso.example.com/v1` |

## Einen Schlüssel pro Tool erstellen

Geben Sie jeder Person und jedem Tool einen eigenen [API-Schlüssel](../console/api-keys.md), damit Nutzung und Limits getrennt bleiben. Im Katalog des Projekts, zu dem der Schlüssel gehört, muss jedes Modell stehen, das das Tool anfragt. `kaeso setup` legt diese Schlüssel für Sie an, benannt nach dem Tool und dem Rechner.

## Was Kaeso speichert

Jede Anfrage nennt ihr Tool und dessen Version, aus ihrem User-Agent. Das Anfrageprotokoll speichert außerdem, was das Tool über seine Arbeit sagt, und zeigt es zusammen ([Einer Sitzung folgen](../console/request-logs.md#einer-sitzung-folgen)):

- **Sitzung, Prompt und Agent.** Claude Code, Codex und OpenCode nennen ihre Sitzung, Claude Code und Codex auch den Nutzer-Prompt und den Agent, der jede Anfrage gesendet hat.
- **Repository und Branch.** Claude Code und OpenCode senden sie, sobald `kaeso setup` sie eingerichtet hat, und Codex nennt sein Repository. Kaeso speichert ein Repository als Host und Pfad ohne Zugangsdaten, und von einem lokalen Pfad nur den Namen des letzten Ordners.
- **Jedes andere Tool** kann die Header `kaeso-session-id`, `kaeso-prompt-id`, `kaeso-agent-id`, `kaeso-parent-agent-id`, `kaeso-agent-type`, `kaeso-request-class`, `kaeso-repository` und `kaeso-branch` senden. Kaeso gibt sie nie an den Anbieter weiter.

[Quellen](../sources/index.md) melden außerdem die Sitzungen von Claude Code, Codex, Gemini CLI und Grok Build.

## Budgetwarnungen

Wenn ein [Limit oder Budget](../console/limits-and-budgets.md) eine Anfrage ablehnt, nennt der Fehler das Limit und wann es zurückgesetzt wird, im Format, das das Tool spricht. Davor tragen die Antworten die Header, die jedes Format für Ratenlimits nutzt, mit den Zahlen des Limits mit dem wenigsten Rest: `anthropic-ratelimit-*` für Anthropic Messages und `x-ratelimit-*` für OpenAI. Nur ein Schlüssel mit dem Recht, Limits zu sehen, bekommt sie, und Ausgaben nur mit dem Recht, Kosten zu sehen.

Was die Tools damit tun, unterscheidet sich: Codex warnt, wenn ein Budget knapp wird, Claude Code zeigt das Budget von Kaeso in der Statuszeile, die `kaeso setup` einrichtet, und OpenCode zeigt nur die Ablehnung. Die Seite jedes Tools sagt, was es zeigt.

## Modelllisten

Die Modelllisten, `GET /v1/models` und die Listen von Anthropic und Gemini, enthalten die Modelle, die der Schlüssel aufrufen darf. Ein abgeschaltetes Modell fehlt, es sei denn, das Projekt beantwortet seine Anfragen mit dem Nachfolger ([Modelle auflisten](../api/model-api.md#modelle-auflisten)). Ein Tool, das seine Modellauswahl aus der Liste füllt, bietet nur Modelle an, die antworten.

## Nächste Schritte

- [Claude Code](claude-code.md): Binden Sie Claude Code an und sehen Sie, was es zeigt, wenn ein Budget aufgebraucht ist.
- [Codex](codex.md): Binden Sie Codex an, geben Sie anderen Modellen sein Bearbeitungstool und sehen Sie seine Budgetwarnungen.
- [Grok Build](grok-build.md): Binden Sie die Desktop-App von Grok Build (früher Cursor) und ihre TUI an.
- [OpenCode](opencode.md): Binden Sie OpenCode mit den Modellen Ihres Projekts an.
- [Gemini CLI](gemini-cli.md): Binden Sie Gemini CLI mit einem Schlüssel statt eines Google-Kontos an.
- [Andere Tools](other-tools.md): Binden Sie Qwen Code, Aider, Cline und jedes Tool mit einer Basis-URL für OpenAI oder Anthropic an.
- [Open WebUI](open-webui.md): Binden Sie Open WebUI an und ordnen Sie die Chats jeder Person ihr zu.
- [MCP-Server](../api/mcp.md): Lassen Sie ein Coding-Tool Ihre Installation verwalten, mit den Rechten, die Sie wählen.

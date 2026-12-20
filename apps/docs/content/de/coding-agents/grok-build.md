---
title: Grok Build (früher Cursor) anbinden
nav: Grok Build
description: Binden Sie die Desktop-App von Grok Build (früher Cursor) und die Grok Build TUI an Ihre Installation an.
order: 3
---

Grok Build (früher Cursor) erreicht Kaeso aus seiner Desktop-App als OpenAI-Endpunkt und aus seiner Terminal-App, der Grok Build TUI, im Format Ihrer Wahl. `kaeso setup` richtet keine von beiden ein; beide nehmen die Basis-URL und einen Kaeso-API-Schlüssel in ihren eigenen Einstellungen.

## Desktop-App einrichten

Die Desktop-App von Grok Build (früher Cursor) ruft Kaeso als OpenAI-Endpunkt auf, in den Tarifen von Grok Build, die eigene API-Schlüssel annehmen ([Bring your own API key](https://grok.com/help/models-and-usage/api-keys)). Grok Build sendet jede Anfrage von seinen eigenen Servern, daher muss Ihre Installation unter der Adresse, die Sie eintragen, aus dem Internet erreichbar sein.

1. Öffnen Sie **Grok Build Settings** › **Models**. Das Agents Window hat eigene Einstellungen: Öffnen Sie sie mit dem Zahnrad unten links, dann **Models** › **API Keys**.
2. Tragen Sie einen Kaeso-API-Schlüssel als OpenAI-API-Schlüssel ein und `https://kaeso.example.com/v1` unter **Override OpenAI Base URL**.
3. Wählen Sie unter **Add or search model** den Eintrag **Add Custom Model**, und fügen Sie jedes Modell einzeln mit seinem Namen in Ihrem Projekt hinzu.

Grok Build sendet jede Anfrage als Chat Completions, und Kaeso übersetzt sie für den Anbieter des Modells.

Die Namen von Claude- und Gemini-Modellen, etwa `claude-opus-5-5`, sendet Grok Build an seine eigenen Schlüssel für Anthropic und Google statt an Ihre Basis-URL. Geben Sie einem solchen Modell einen [Alias](../console/aliases.md#alias-erstellen), etwa `opus-5.5`, und fügen Sie den Alias hinzu. Sendet Grok Build den Alias als Anzeigenamen, `Opus 5.5`, findet Kaeso ihn auch so ([Namen, wie Apps sie zeigen](../console/aliases.md#namen-wie-apps-sie-zeigen)).

## TUI einrichten

Die Grok Build TUI (`grok`) spricht Anthropic Messages, OpenAI Responses und Chat Completions, eines je Anbieter ([Einstellungen von Grok Build](https://docs.grok.com/build/settings)). Tragen Sie Kaeso in `~/.grok/config.toml` als Anbieter ein, und ein Modell für jedes Modell Ihres Projekts, das Sie nutzen möchten:

```toml
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.claude-sonnet]
model = "claude-sonnet-5-5"
model_provider = "kaeso"

[models]
default = "claude-sonnet"
session_summary = "claude-sonnet"
```

- **Eine Basis-URL für jedes Format.** Kaeso übersetzt zwischen ihnen, also funktioniert `messages` für jedes Modell. Tragen Sie einen zweiten Anbieter mit `responses` für GPT- und Grok-Modelle ein, wenn Sie deren eigenes Format möchten.
- **Sitzungstitel.** Setzen Sie auch `session_summary`. Sonst schreibt die TUI Sitzungstitel mit ihrem eigenen Grok-Modell, das Ihr Projekt womöglich nicht hat.
- **Reasoning-Aufwand.** Damit die TUI einen sendet, etwa mit `--reasoning-effort`, geben Sie dem Modell seine Stufen mit `reasoning_efforts = ["low", "medium", "high"]`. Ohne sie sendet die TUI keinen.

## Was Kaeso speichert

Jede Anfrage nennt Grok Build über ihren User-Agent. Eine [Quelle](../sources/grok.md) kann außerdem die Anfragen der Grok Build TUI, ihre Kosten und ihre MCP-Tool-Aufrufe zählen.

Lehnt ein Limit eine Anfrage ab, nennt der Fehler das Limit und wann es zurückgesetzt wird.

## Nächste Schritte

- [Coding-Tools anbinden](../cli/setup.md): Sehen Sie jede Datei, die `kaeso setup` schreibt, und machen Sie es rückgängig.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld ein Tool verbrauchen kann.
- [Aliasse und Modellnamen](../console/aliases.md): Geben Sie einem Claude- oder Gemini-Modell einen Namen, den die Desktop-App an Ihre Installation sendet.

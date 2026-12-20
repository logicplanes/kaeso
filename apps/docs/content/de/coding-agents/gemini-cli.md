---
title: Gemini CLI anbinden
nav: Gemini CLI
description: Binden Sie Gemini CLI mit einem Schlüssel statt eines Google-Kontos an Ihre Installation an.
order: 5
---

Gemini CLI spricht die Gemini API, und Kaeso beantwortet es mit jedem Modell Ihres Projekts. Ein Befehl bindet es an:

```bash
kaeso setup gemini-cli --instance kaeso.example.com
```

## Mit einem Befehl einrichten

`kaeso setup gemini-cli` legt einen Schlüssel für Gemini CLI an und schreibt `GOOGLE_GEMINI_BASE_URL` und `GEMINI_API_KEY` in `~/.gemini/.env`, die nur Sie lesen können, und die Anmeldung mit API-Schlüssel in `~/.gemini/settings.json` ([Coding-Tools anbinden](../cli/setup.md)). Gemini CLI hat keine Einstellungen eines Repositorys. `kaeso setup --undo` stellt die Dateien wieder her.

## Von Hand einrichten

Gemini CLI spricht die Gemini API. Weisen Sie es zuerst in `~/.gemini/settings.json` an, sich mit einem Schlüssel statt mit einem Google-Konto anzumelden ([Authentifizierung](https://geminicli.com/docs/get-started/authentication)); sonst gewinnt eine gespeicherte Google-Anmeldung:

```json
{ "security": { "auth": { "selectedType": "gemini-api-key" } } }
```

Setzen Sie dann die Basis-URL ohne Version, da Gemini CLI `/v1beta` selbst anhängt, und wählen Sie das Modell mit `-m`:

```bash
export GOOGLE_GEMINI_BASE_URL=https://kaeso.example.com
export GEMINI_API_KEY=sk-kso-…
gemini -m claude-sonnet-5-5
```

Gemini CLI sendet `topK` mit jeder Anfrage. Modelle ohne Top-k-Sampling, etwa GPT und DeepSeek, bekommen die Anfrage ohne es, und der Header `kaeso-left-out` der Antwort nennt es.

## Was Kaeso speichert

Jede Anfrage nennt Gemini CLI und seine Version über ihren User-Agent. Gemini CLI sendet keine Sitzung, kein Repository und keinen Branch. Eine [Quelle](../sources/gemini-cli.md) kann außerdem seine Anfragen und MCP-Tool-Aufrufe zählen.

Lehnt ein Limit eine Anfrage ab, nennt der Fehler das Limit und wann es zurückgesetzt wird.

## Nächste Schritte

- [Coding-Tools anbinden](../cli/setup.md): Sehen Sie jede Datei, die `kaeso setup` schreibt, und machen Sie es rückgängig.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld ein Tool verbrauchen kann.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn Gemini CLI das Modell eines anderen Anbieters aufruft.

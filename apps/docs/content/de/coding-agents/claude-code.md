---
title: Claude Code anbinden
nav: Claude Code
description: Binden Sie Claude Code an Ihre Installation an, mit jedem Modell Ihres Projekts dahinter.
order: 1
---

Claude Code spricht Anthropic Messages, und Kaeso beantwortet es mit jedem Modell Ihres Projekts. Ein Befehl bindet es an:

```bash
kaeso setup claude-code --instance kaeso.example.com
```

## Mit einem Befehl einrichten

`kaeso setup claude-code` legt einen Schlüssel für Claude Code an und schreibt `~/.claude/settings.json`: die Basis-URL, die Modellerkennung, einen Schlüsselbefehl, den Repository-Helper und eine Statuszeile mit dem Budget von Kaeso ([Coding-Tools anbinden](../cli/setup.md)). Claude Code fragt `kaeso setup key claude-code` nach seinem Schlüssel, sodass der Schlüssel im Anmeldespeicher Ihres Systems bleibt. `kaeso setup --undo` stellt die Datei wieder her.

## Von Hand einrichten

Richten Sie Claude Code in `~/.claude/settings.json` auf Ihre Installation aus:

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://kaeso.example.com",
    "ANTHROPIC_AUTH_TOKEN": "sk-kso-…",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "claude-opus-5-5",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "claude-sonnet-5-5",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "claude-haiku-4-5",
    "CLAUDE_CODE_GATEWAY_HINT_HEADERS": "1"
  }
}
```

- `ANTHROPIC_AUTH_TOKEN` sendet den Schlüssel als Bearer-Token, das Kaeso annimmt. Claude Code überspringt dann seine eigene Anmeldung.
- Die drei Modellvariablen legen fest, was die Auswahl `opus`, `sonnet` und `haiku` aufruft. Claude Code nutzt das Haiku-Modell auch für Hintergrundaufgaben, daher müssen alle drei im Katalog des Projekts stehen.
- Eine Modellvariable kann auch einen Alias des Projekts oder ein OpenAI-Modell nennen. Kaeso übersetzt die Anfragen.
- `CLAUDE_CODE_GATEWAY_HINT_HEADERS` sendet zusätzlich den Nutzer-Prompt und die Art jeder Anfrage, damit das Anfrageprotokoll eine Sitzung nach Prompt aufteilen kann ([einer Sitzung folgen](../console/request-logs.md#einer-sitzung-folgen)). Claude Code ab 2.1.283 sendet beides.

> [!WARNING]
> Legen Sie den Schlüssel in Ihren Benutzereinstellungen oder Ihrem Shell-Profil ab. Die Einstellungsdatei eines Projekts wird committet, und jeder, der das Repository lesen kann, könnte den Schlüssel nutzen.

## Andere Modelle hinter Claude Code

- **Vorabversions-Felder.** Mit einem OpenAI-Modell sendet Claude Code mitunter Vorabversions-Felder von Anthropic, die Kaeso nicht übersetzen kann, und Kaeso antwortet mit einem Fehler, der sie nennt. Bei Kontextbearbeitung und Aufgabenbudgets nennt der Fehler auch den Beta-Wert, und Claude Code sendet die Anfrage ohne ihn erneut. Für die anderen Felder fügen Sie `"CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS": "1"` zu `env` hinzu, um sie wegzulassen.
- **Websuche.** `WebSearch` in Claude Code nutzt die Websuche von GPT- und Grok-Modellen. Modelle, die über Chat Completions bereitgestellt werden, etwa Mistral, haben keine Websuche und antworten daher, ohne zu suchen.
- **Kosten.** Claude Code berechnet Token mit seiner eigenen Tabelle von Claude-Preisen, daher sind `/cost` und `total_cost_usd` für andere Modelle falsch. Wo Anfrageprotokolle aktiv sind, zeigen sie die Kosten, die Kaeso aus den Preisen des Modells ermittelt ([Anfrageprotokolle](../console/request-logs.md)).

## Was Kaeso speichert

Claude Code nennt seine Sitzung und seine Subagents in den Headern `x-claude-code-session-id` und `x-claude-code-agent-id` jeder Anfrage, und ist `CLAUDE_CODE_GATEWAY_HINT_HEADERS` auf `1` gesetzt, auch den Nutzer-Prompt und die Art jeder Anfrage. Das Anfrageprotokoll zeigt die Prompts und Agents einer Sitzung auf einer Zeitachse ([Einer Sitzung folgen](../console/request-logs.md#einer-sitzung-folgen)).

Mit `kaeso setup` sendet Claude Code außerdem das Repository und den Branch, in denen es arbeitet. Seine Einstellung `customHeadersHelper` ruft alle fünf Minuten `kaeso setup headers --parent` auf, sodass der Branch `git checkout` folgt. Claude Code liest diese Einstellung nur aus Ihren eigenen und den Administratoreinstellungen.

## Budgetwarnungen

Claude Code zeigt eine Ablehnung durch ein Kaeso-Limit, wie sie kommt, mit dem Limit und wann es zurückgesetzt wird, und wiederholt sie nicht:

```text
API Error: Request rejected (429) · Budget used up: this key's daily request budget of 20 requests; it resets at …
```

Claude Code liest Nutzungs-Header nur für sein eigenes Abo und Gateway-Anmeldungen, nie mit einem API-Schlüssel oder `apiKeyHelper`. Das Budget von Kaeso erscheint stattdessen in seiner Statuszeile: `kaeso setup` richtet eine ein, die etwa `Kaeso · 78 % von $50 heute · neu ab 00:00` zeigt, bei 75 % gelb und bei 95 % rot wird und eine Statuszeile, die Sie schon haben, behält; das Budget erscheint dahinter, wenn Sie im Terminal zustimmen oder `--chain-status-line` angeben ([Budget in der Statuszeile von Claude Code](../cli/setup.md#budget-in-der-statuszeile-von-claude-code)).

## Modellliste

Ist `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` auf `1` gesetzt, wie es `kaeso setup` tut, füllt Claude Code seine Auswahl `/model` aus der Modellliste Ihrer Installation. Sie bietet die Modelle des Projekts an, die der Schlüssel aufrufen darf, ohne abgeschaltete ([Modelllisten](index.md#modelllisten)).

## Nächste Schritte

- [Coding-Tools anbinden](../cli/setup.md): Sehen Sie jede Datei, die `kaeso setup` schreibt, und machen Sie es rückgängig.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld Claude Code verbrauchen kann.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn Claude Code das Modell eines anderen Anbieters aufruft.

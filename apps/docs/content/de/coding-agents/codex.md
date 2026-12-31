---
title: Codex anbinden
nav: Codex
description: Binden Sie Codex an Ihre Installation an, geben Sie anderen Modellen sein Bearbeitungstool und sehen Sie seine Budgetwarnungen.
order: 2
---

Codex spricht OpenAI Responses, und Kaeso beantwortet es mit jedem Modell Ihres Projekts, auch mit Claude-Modellen. Ein Befehl bindet es an:

```bash
kaeso setup codex --instance kaeso.example.com
```

## Mit einem Befehl einrichten

`kaeso setup codex` legt einen Schlüssel für Codex an und schreibt `~/.codex/config.toml`: `model_provider = "kaeso"` und einen Anbieter `[model_providers.kaeso]`, der `kaeso setup key codex` nach seinem Schlüssel fragt, sodass der Schlüssel im Anmeldespeicher Ihres Systems bleibt ([Coding-Tools anbinden](../cli/setup.md)). `--no-web-search` schaltet außerdem die Websuche von Codex aus; solange ein Ausgabenbudget gilt, begrenzt Kaeso eine Suche, die Codex ohne Obergrenze sendet, auf die Einstellung des Projekts ([eine Websuche ohne Obergrenze](../concepts/limits.md#eine-websuche-ohne-obergrenze)). `kaeso setup --undo` stellt die Datei wieder her.

## Von Hand einrichten

Tragen Sie Kaeso in `~/.codex/config.toml` als Modellanbieter ein:

```toml
model = "gpt-5-mini"
model_provider = "kaeso"

[model_providers.kaeso]
name = "Kaeso"
base_url = "https://kaeso.example.com/v1"
env_key = "KAESO_API_KEY"
wire_api = "responses"
```

`model` kann jedes Modell im Katalog des Projekts nennen, auch ein Claude-Modell oder einen Alias. Codex liest den Schlüssel aus der Umgebung. Setzen Sie ihn also, bevor Sie Codex starten:

```bash
export KAESO_API_KEY=sk-kso-…
codex
```

Codex sendet bei jedem Zug Teile, die nur OpenAI kennt. Kaeso übersetzt sie für andere Modelle: Es macht aus den Tool-Gruppen und MCP-Tools von Codex einfache Tools und aus seiner Websuche die eigene Websuche des Modells. Ein Thread kann das Modell wechseln, und der Verlauf der Tools eines GPT-Modells bleibt erhalten.

> [!NOTE]
> Kaeso speichert keine Antworten zwischen Zügen. Eine Anfrage, die den Anbieter bittet, eine Antwort zu speichern oder fortzusetzen (`store: true`, `previous_response_id`), lehnt Kaeso mit einem Fehler ab, der das sagt. Ein Projekt kann stattdessen [beim Anbieter gespeicherte Antworten](../console/organizations-and-projects.md#gespeicherte-antworten) erlauben.

## Das Modell in einem Thread wechseln

Sie können das Modell mitten in einem Thread wechseln, von GPT zu Kimi, Claude oder Grok und zurück. Zwei Dinge bleiben bei den Modellen von OpenAI, weil OpenAI sie verschlüsselt:

- **Eine Zusammenfassung von OpenAI.** Hat Codex einen Thread bei OpenAI selbst zusammenfassen lassen, erfährt ein anderes Modell, dass ein früherer Teil fehlt. Soll der Thread woanders weitergehen, wechseln Sie zuerst das Modell und lassen ihn dann zusammenfassen. So schreibt das neue Modell eine Zusammenfassung, die jedes Modell lesen kann.
- **Die Nachrichten eines GPT-Modells an seine Subagenten.** Startet ein GPT-Modell einen Subagenten auf einem anderen Modell, kann dieses seine Aufgabe nicht lesen, und Kaeso lehnt die Anfrage ab. Lassen Sie solche Subagenten auch auf GPT-Modellen laufen, oder lassen Sie Codex die Aufgaben im Klartext weitergeben. Die Einstellung gilt für neue Threads:

  ```toml
  [features.multi_agent_v2]
  non_code_mode_only = false
  ```

  Hat ein Subagent seine Aufgabe erledigt, geht sein Thread mit jedem Modell weiter.

Lehnt Kaeso eine Anfrage mit `compaction_trigger` ab, hält Codex Ihren Anbieter wegen seines `name` oder einer Einstellung für OpenAI. Lassen Sie das Modell die Zusammenfassungen schreiben:

```toml
[model_providers.kaeso.capabilities]
remote_compaction = "unsupported"
```

## Anderen Modellen das Bearbeitungstool geben

Codex kennt nur seinen eigenen Katalog von OpenAI-Modellen. Für jedes andere Modell warnt es, dass die Metadaten des Modells fehlen, und lässt `apply_patch` weg, sein Tool zum Bearbeiten. Das Modell bearbeitet Dateien dann über Shell-Befehle.

Damit das Modell `apply_patch` bekommt, beschreiben Sie es in einer eigenen Katalogdatei und nennen die Datei in `~/.codex/config.toml` ([Konfigurationsreferenz von Codex](https://learn.chatgpt.com/docs/config-file/config-reference)):

```toml
model_catalog_json = "/home/you/.codex/kaeso-models.json"
```

Die Datei ersetzt den Katalog von Codex. Führen Sie darum jedes Modell auf, das Sie nutzen, jedes in dieser Form:

```json
{
  "models": [
    {
      "slug": "claude-sonnet-5-5",
      "display_name": "claude-sonnet-5-5",
      "description": "Claude Sonnet 5.5 through Kaeso",
      "default_reasoning_level": "medium",
      "supported_reasoning_levels": [
        { "effort": "low", "description": "low" },
        { "effort": "medium", "description": "medium" },
        { "effort": "high", "description": "high" }
      ],
      "shell_type": "shell_command",
      "visibility": "list",
      "supported_in_api": true,
      "priority": 0,
      "base_instructions": "",
      "supports_reasoning_summaries": true,
      "default_reasoning_summary": "auto",
      "support_verbosity": false,
      "apply_patch_tool_type": "freeform",
      "truncation_policy": { "mode": "bytes", "limit": 10000 },
      "context_window": 200000,
      "max_context_window": 200000,
      "effective_context_window_percent": 95,
      "supports_parallel_tool_calls": true,
      "experimental_supported_tools": [],
      "input_modalities": ["text", "image"]
    }
  ]
}
```

Codex sendet `apply_patch` dann als Freiform-Tool. Kaeso gibt es dem Modell als Funktions-Tool und reicht die Aufrufe des Modells als Freiform-Aufrufe an Codex zurück ([Freiform-Tools](../development/kpp/cross-format.md#freiform-tools)).

## Websuche in Codex

Modelle ohne Websuche, etwa Mistral, bekommen die Anfrage ohne sie. Claude und Grok suchen nur live, während der Standard von Codex, `web_search = "cached"`, OpenAIs Cache von Seiten verlangt. Mit diesem Standard bekommen auch sie keine Websuche. Setzen Sie `web_search = "live"`, damit sie suchen können.

## Was Kaeso speichert

Codex nennt seine Sitzung in `session-id`, den Thread jedes Subagents in `thread-id` und den Zug des Nutzers, den Namen des Agents und die Art der Anfrage in `x-codex-turn-metadata`. Seine Züge erscheinen im Anfrageprotokoll als Nutzer-Prompts ([Einer Sitzung folgen](../console/request-logs.md#einer-sitzung-folgen)).

Ist der Anbieter-Schlüssel ein [ChatGPT-Konto](../console/provider-keys.md#mit-einem-chatgpt-konto-anmelden), findet OpenAI die zwischengespeicherte Eingabe einer Unterhaltung über ihre Sitzung. Kaeso sendet eine, die es aus der `session-id` von Codex ableitet, und reicht den `x-codex-turn-state` weiter, mit dem OpenAI die Anfragen eines Zugs zusammenhält. Codex erhält ihn versiegelt, und er gilt nur für denselben Kaeso-Schlüssel und dasselbe Konto. Einzustellen ist dafür nichts.

Dieselben Metadaten nennen das Repository, in dem Codex arbeitet, über sein Remote `origin`, sodass Kaeso es ohne jede Einstellung speichert. Einen Branch sendet Codex nicht.

## Budgetwarnungen

Codex liest die Nutzungs-Header, die Kaeso mit jeder Antwort sendet: `x-codex-primary-*` für das am meisten genutzte Budget und `x-codex-secondary-*` für die am meisten genutzte Rate. Es zeigt sie unter seinem Prompt und warnt bei 75, 90 und 95 % Nutzung:

```text
Heads up, you have less than 25% of your daily limit left
```

Lehnt ein Budget eine Anfrage ab, zeigen Codex 0.178 und neuer die Meldung von Kaeso, die das Limit und den Zeitpunkt nennt, zu dem es zurückgesetzt wird. Codex sendet keine Obergrenze für die Ausgabe, daher wird eine Anfrage auch abgelehnt, sobald der Rest eines Ausgabenbudgets unter dem liegt, was das Modell höchstens kosten könnte.

## Nächste Schritte

- [Coding-Tools anbinden](../cli/setup.md): Sehen Sie jede Datei, die `kaeso setup` schreibt, und machen Sie es rückgängig.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld Codex verbrauchen kann.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn Codex das Modell eines anderen Anbieters aufruft.

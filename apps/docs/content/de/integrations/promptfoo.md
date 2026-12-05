---
title: Promptfoo
description: Vergleichen Sie die Modelle Ihres Projekts in Promptfoo-Evaluierungen.
---

[Promptfoo](https://www.promptfoo.dev/docs/intro/) ruft Kaeso über seinen OpenAI-Anbieter auf. Führen Sie jedes Modell, das Sie vergleichen möchten, als Anbieter mit der Basis-URL von Kaeso auf, und Promptfoo liest den Schlüssel aus `KAESO_API_KEY`:

```yaml
prompts:
  - "Answer in one short sentence: {{question}}"
providers:
  - id: openai:chat:claude-haiku-4-5
    config:
      apiBaseUrl: https://kaeso.example.com/v1
      apiKeyEnvar: KAESO_API_KEY
  - id: openai:chat:gpt-5-mini
    config:
      apiBaseUrl: https://kaeso.example.com/v1
      apiKeyEnvar: KAESO_API_KEY
tests:
  - vars:
      question: What is the capital of France?
    assert:
      - type: icontains
        value: Paris
```

Speichern Sie die Datei als `promptfooconfig.yaml`, und starten Sie die Evaluierung:

```bash
npx promptfoo@latest eval
```

Promptfoo gibt eine Tabelle mit der Antwort jedes Modells aus und zeigt, ob sie bestanden hat. `npx promptfoo@latest view` öffnet die Ergebnisse im Browser.

## Modelle verschiedener Anbieter vergleichen

Der Teil nach `openai:chat:` ist der Name des Modells in Ihrem Projekt: ein Alias, `provider/model` oder die ID des Modells. Kaeso stellt jedes Modell im Format von OpenAI bereit, sodass eine Konfiguration Modelle verschiedener Anbieter nebeneinander vergleicht. Mit einem [Alias](../concepts/alias-routes.md) testen Sie eine Route so, wie Ihre Apps sie aufrufen.

## Anfragen der Evaluierung markieren

Fügen Sie der `config` jedes Anbieters einen Header `kaeso-tags` hinzu, um die Anfragen einer Evaluierung vom Verkehr Ihrer Apps zu unterscheiden:

```yaml
config:
  apiBaseUrl: https://kaeso.example.com/v1
  apiKeyEnvar: KAESO_API_KEY
  headers:
    kaeso-tags: eval-capitals
```

Die [Anfrageprotokolle](../console/request-logs.md#anfrage-finden) finden die Anfragen der Evaluierung dann mit dem Filter **Tag**. Ein Tag hat 1 bis 64 Kleinbuchstaben, Ziffern, `.`, `_`, `:` und `-`. Jedes andere Tag lehnt Kaeso mit 400 ab, und Promptfoo zeigt diesen Fehler bei jedem Test.

## Nächste Schritte

- [Modelle und Aliasse](../console/models-and-aliases.md): Nehmen Sie die Modelle, die Sie vergleichen möchten, in den Katalog des Projekts auf.
- [Evals](../console/evals.md): Bewerten Sie Modelle stattdessen in Kaeso mit einem Datensatz.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viel ein Schlüssel für Evaluierungen ausgeben kann.

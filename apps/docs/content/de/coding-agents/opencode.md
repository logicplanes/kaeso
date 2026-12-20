---
title: OpenCode anbinden
nav: OpenCode
description: Binden Sie OpenCode mit den Modellen Ihres Projekts an Ihre Installation an.
order: 4
---

OpenCode nimmt Kaeso als OpenAI-kompatiblen Anbieter, mit den Modellen Ihres Projekts. Ein Befehl bindet es an:

```bash
kaeso setup opencode --instance kaeso.example.com
```

## Mit einem Befehl einrichten

`kaeso setup opencode` legt einen Schlüssel für OpenCode an und schreibt `~/.config/opencode/opencode.json`: einen Anbieter `kaeso` mit den Chat-Modellen des Projekts und den Schlüssel, über `{file:…}` aus einer Datei gelesen, die nur Sie lesen können ([Coding-Tools anbinden](../cli/setup.md)). Es nutzt die Form `provider` mit `npm` und `options`, die OpenCode 1 und 2 beide lesen. Daneben schreibt es das Plugin `plugin/kaeso-repository.js`, das Ihr Repository und Ihren Branch nennt. `kaeso setup --undo` stellt die Dateien wieder her.

## Von Hand einrichten

[OpenCode](https://opencode.ai/docs/providers/) nimmt Kaeso als Anbieter. Das Beispiel nutzt die eigene Form von OpenCode 2, `providers` mit `package` und `settings`, die auch Entscheidungsmodelle kennzeichnet. Führen Sie Chat-Modelle mit einem leeren Eintrag auf. Entscheidungsmodelle ruft OpenCode im System-One-Format auf, das Kaeso unter `/v1/systemone` bedient, daher kennzeichnen Sie jedes [Entscheidungsmodell](../api/decisions.md) mit `type: "decision"`:

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": {
        "claude-sonnet-5-5": {},
        "jev-latest": {
          "type": "decision",
          "compatibility": { "mediaInput": "assets" },
        },
      },
    },
  },
}
```

Der Schlüssel des Modells ist sein Name in Ihrem Kaeso-Projekt. Mit `mediaInput: "assets"` sendet OpenCode Bilder als System-One-Assets, die Form, die Kaeso liest; Kaeso legt sie dorthin, wo der Anbieter des Modells sie erwartet.

## Was Kaeso speichert

OpenCode nennt seine Sitzung in `x-opencode-session-id`. Die Sitzung eines Subagents nennt außerdem die Sitzung, die ihn gestartet hat, in `x-opencode-parent-session-id`, sodass die Anfragen eines Subagents als Agent dieser Sitzung erscheinen ([Einer Sitzung folgen](../console/request-logs.md#einer-sitzung-folgen)).

OpenCode 1 lädt das Plugin, das `kaeso setup` schreibt. Es ruft `kaeso setup headers` höchstens einmal pro Minute auf und fügt Repository und Branch nur Anfragen an den Anbieter `kaeso` hinzu. OpenCode 2 lädt es nicht.

## Budgetwarnungen

OpenCode zeigt eine Ablehnung durch ein Kaeso-Limit mit ihrer Meldung, die das Limit und den Zeitpunkt nennt, zu dem es zurückgesetzt wird:

```text
Error: Budget used up: this key's daily request budget of 20 requests; it resets at …
```

OpenCode zeigt keine Limit-Header und warnt daher nicht vor der Ablehnung.

## Modellliste

OpenCode listet die Modelle seiner Einstellungen, nicht die Modellliste Ihrer Installation. `kaeso setup` schreibt die Chat-Modelle des Projekts, die der Schlüssel aufrufen darf, und macht das erste zum Modell von OpenCode, wenn Sie keins gewählt haben. Rufen Sie es erneut auf, nachdem sich die Modelle des Projekts geändert haben.

## Nächste Schritte

- [Coding-Tools anbinden](../cli/setup.md): Sehen Sie jede Datei, die `kaeso setup` schreibt, und machen Sie es rückgängig.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld ein Tool verbrauchen kann.
- [Decisions-API](../api/decisions.md): Sehen Sie, wie Kaeso Entscheidungsmodelle im Format System One bereitstellt.

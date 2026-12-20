---
title: Erste Schritte
description: Installieren Sie Kaeso und senden Sie Ihre erste Anfrage, oder verbinden Sie sich mit einem Kaeso, das Ihr Team schon betreibt.
order: 1
---

Kaeso läuft auf einem Server, und Apps und Coding-Tools rufen es mit einem Kaeso-API-Schlüssel auf. Wo Sie beginnen, hängt davon ab, ob Sie Kaeso selbst betreiben.

## Kaeso selbst betreiben

Folgen Sie dem [Schnellstart](quick-start.md). Er installiert Kaeso mit einem Befehl auf einem Server, verbindet Ihren ersten Anbieter und endet mit einer Anfrage, die Kaeso beantwortet. Zum Ausprobieren können Sie Kaeso auch auf Ihrem eigenen Rechner installieren.

## Ein Kaeso nutzen, das Ihr Team betreibt

Sie brauchen drei Dinge, von der Person, die es betreibt, oder von der Seite **API-Schlüssel** Ihres Projekts, wenn Ihre Rolle sie öffnen darf:

- Die Adresse der Installation, etwa `https://kaeso.example.com`.
- Einen API-Schlüssel für Ihr Projekt, `sk-kso-…`.
- Den Namen eines Modells in diesem Projekt, etwa `claude-haiku-4-5`.

Übernehmen Sie den Schlüssel in Ihre Shell, und folgen Sie dann [Coding-Agents](../coding-agents/index.md) oder [Modelle aufrufen](calling-models.md):

```bash
export KAESO_API_KEY=sk-kso-…
```

## Von einem anderen Gateway umsteigen

Apps, die heute LiteLLM oder Helicone aufrufen, wechseln mit einer neuen Basis-URL und einem neuen Schlüssel. Die Anleitungen ordnen jeder Einstellung und jedem Header die Entsprechung in Kaeso zu.

## Nächste Schritte

- [Schnellstart](quick-start.md): Installieren Sie Kaeso, verbinden Sie einen Anbieter, und senden Sie Ihre erste Anfrage aus Code oder Ihrem Coding-Tool.
- [Coding-Agents](../coding-agents/index.md): Richten Sie Claude Code, Codex, Grok Build (früher Cursor), OpenCode und andere Tools auf Kaeso aus.
- [Modelle aufrufen](calling-models.md): Rufen Sie jedes Modell Ihres Projekts mit dem SDK von OpenAI, Anthropic oder Google Gen AI auf, oder mit curl.
- [Von LiteLLM umsteigen](from-litellm.md): Übertragen Sie Modelle, Schlüssel, Budgets und Routing eines LiteLLM-Proxys auf Kaeso.
- [Von Helicone umsteigen](from-helicone.md): Stellen Sie Apps vom Gateway von Helicone um, und finden Sie zu jedem Header die Entsprechung.

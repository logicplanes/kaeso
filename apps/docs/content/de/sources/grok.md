---
title: Grok Build TUI
description: Zählen Sie Anfragen und MCP-Tool-Aufrufe der Grok Build TUI, der Terminal-App von Grok Build (früher Cursor), mit Tokens und Kosten.
order: 5
---

Die Grok Build TUI, der Befehl `grok`, ist die Terminal-App von Grok Build (früher Cursor) und tritt an die Stelle der Grok CLI und der Cursor CLI. Sie kann OpenTelemetry-Ereignisse zu jeder Modellanfrage und jedem Tool-Aufruf an einen eigenen Collector senden. An eine Kaeso-Quelle gesendet, werden daraus beobachtete Anfragen und MCP-Tool-Aufrufe im Projekt, während die TUI die Anbieter ihrer Modelle weiter direkt aufruft. Die Desktop-App von Grok Build sendet diese Ereignisse nicht.

[Fügen Sie eine Quelle](index.md#quelle-hinzufügen) der Art **Grok Build TUI** hinzu und setzen Sie dann diese Variablen in der Shell, aus der Sie `grok` starten, mit der Adresse Ihrer Installation und dem Schlüssel der Quelle:

```sh
export GROK_EXTERNAL_OTEL=1
export OTEL_LOGS_EXPORTER=otlp
export OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf
export OTEL_EXPORTER_OTLP_ENDPOINT=https://kaeso.example.com/ingest/otlp
export OTEL_EXPORTER_OTLP_HEADERS="Authorization=Bearer sk-kso-src-…"
export OTEL_LOG_TOOL_DETAILS=1
```

Starten Sie `grok` und senden Sie einen Prompt. Nach wenigen Sekunden zeigt die Quelle **Verbunden**, und die Anfrage erscheint in den Anfrageprotokollen des Projekts. Es kann bis zu 30 Sekunden dauern, wenn die TUI xAI beim Start nicht erreicht.

## Wohin die Einstellungen gehören

Die TUI sendet nichts, solange nicht sowohl `GROK_EXTERNAL_OTEL=1` als auch ein Exporter gesetzt sind, hier `OTEL_LOGS_EXPORTER=otlp`. Die Header des Collectors liest es nur aus der Umgebung, nie aus seiner Konfigurationsdatei, setzen Sie also mindestens `OTEL_EXPORTER_OTLP_HEADERS` in der Shell. Belassen Sie das Protokoll bei `http/protobuf`: Kaeso nimmt kein gRPC an. Metriken bringen nichts, lassen Sie `OTEL_METRICS_EXPORTER` also ungesetzt.

Mit `OTEL_LOG_TOOL_DETAILS=1` nennt die TUI die MCP-Server und Tools, die sie aufruft; ohne die Variable ist jeder MCP-Aufruf `mcp_tool` ohne benannten Server.

## Prompts behalten

Die TUI lässt Ihre Prompts, ihre Antworten und die Inhalte der Tool-Aufrufe aus ihren Ereignissen heraus. Um sie zu behalten, schalten Sie **Prompts und Antworten behalten** für die Quelle ein und ergänzen Sie zwei Variablen:

```sh
export OTEL_LOG_USER_PROMPTS=1
export OTEL_LOG_TOOL_CONTENT=1
```

Die erste sendet Ihre Prompts und die Antworten der TUI, die zweite Eingabe und Ausgabe jedes Tool-Aufrufs. Die Antworten bleiben aus, wenn `OTEL_LOG_ASSISTANT_RESPONSES=0` gesetzt ist oder eine verwaltete Konfiguration sie abschaltet. Kaeso verwirft Inhalte, die eine Quelle sendet, solange sie keine Inhalte behält.

## Was Kaeso liest

| Ereignis der Grok Build TUI | In Kaeso |
| --- | --- |
| `grok_code.api_request` | Eine Anfrage: Modell, Tokens mit Cache-Lese- und -Schreibvorgängen, Reasoning und die von xAI gemeldeten Kosten |
| `grok_code.api_error` | Eine fehlgeschlagene Anfrage; ein Ratenlimit ist eine 429 |
| `grok_code.user_prompt`, `grok_code.assistant_response` | Der Prompt des Turns, mit seiner ersten Anfrage, und seine Antwort, mit seiner letzten |
| `grok_code.tool_result` eines MCP-Tools | Ein Tool-Aufruf mit Server, Tool, Dauer und Ergebnis |

Die TUI zählt den ganzen Prompt als Eingabe, gecachte Tokens eingeschlossen, und gibt die Ausgabezählung der API weiter, die sie aufgerufen hat. Über die Responses-API, den Standard für Grok-Modelle, enthält diese Zählung das Reasoning; eine Ausgabezählung, die kleiner ist als das Reasoning, enthält es nicht, also addiert Kaeso beide. Kaeso führt Eingabe, Cache und Reasoning als eigene Zählungen.

Die Anfragen der TUI zählen zu xAI, mit dem Preis aus dem Katalog des Projekts oder aus KPMR. Ein Modell, das xAI nicht anbietet, etwa ein Claude-Modell, zählt zu dem Anbieter, der es im Katalog des Projekts bepreist. Ohne Preis dort zählt es zu seinem Hersteller oder einzigen Anbieter in KPMR. Eine Anfrage ohne Preis zählt weiter zu xAI, mit den Kosten, die die TUI gemeldet hat.

Sind Sie mit einem Konto angemeldet, das eine E-Mail-Adresse hat, nennt jedes Ereignis sie, sodass bei einer Quelle, die Mitglieder per E-Mail zuordnet, die Anfrage für dieses Mitglied zählt.

## Nächste Schritte

- [Quellen](../concepts/sources.md): Wie Kaeso beobachtete Anfragen zählt und wem sie gehören.
- [Claude Code](claude-code.md): Zählen Sie die Anfragen und MCP-Tool-Aufrufe von Claude Code.

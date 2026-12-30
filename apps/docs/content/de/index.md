---
title: Was ist Kaeso
description: Kaeso ist ein Open-Source-KI-Gateway, das Sie auf Ihren eigenen Servern betreiben – zwischen Ihren Apps und jedem Modellanbieter.
---

Kaeso ist ein Gateway zwischen Ihren Apps und Modellanbietern wie OpenAI, Anthropic und Groq. Sie betreiben es auf Ihrem eigenen Server. Ihre Apps und Coding-Tools behalten die SDKs, die sie schon nutzen, und ändern zwei Einstellungen: die Basis-URL und den Schlüssel.

So ruft eine App mit dem OpenAI SDK über Kaeso Claude auf:

```bash tab="curl"
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

response = client.responses.create(
    model="claude-haiku-4-5",
    input="Write a haiku about gateways.",
)
print(response.output_text)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const response = await client.responses.create({
  model: "claude-haiku-4-5",
  input: "Write a haiku about gateways.",
});
console.log(response.output_text);
```

Diese Dokumentation beschreibt Kaeso {{version}}.

## Ihr Einstieg

- [Schnellstart](get-started/quick-start.md): Installieren Sie Kaeso auf einem Server, und senden Sie Ihre erste Anfrage darüber.
- [Coding-Agents](coding-agents/index.md): Richten Sie Claude Code, Codex, Grok Build (früher Cursor) oder OpenCode auf Kaeso aus.
- [Modelle aufrufen](get-started/calling-models.md): Rufen Sie jedes Modell aus Ihrem Code mit dem SDK von OpenAI, Anthropic oder Google Gen AI auf.
- [Betrieb](self-hosting/index.md): Betreiben Sie Kaeso produktiv, mit Anmeldung, Backups, Updates und Monitoring.

Läuft für Sie schon ein Kaeso, etwa auf dem Server Ihres Teams? Dann brauchen Sie auf Ihrem Computer nur den [Befehl `kaeso`](cli/install.md). Er wird mit einer Zeile installiert, ohne Server und ohne Docker.

## Was Kaeso Ihnen abnimmt

- **Eine API für alle Anbieter.** Jedes Chat-Modell antwortet in den Formaten von OpenAI, Anthropic und Gemini; ein OpenAI SDK spricht also auch mit Claude ([Formatübersetzung](concepts/format-translation.md)).
- **Ihre Anbieter-Schlüssel bleiben auf Ihrem Server.** Apps erhalten Kaeso-Schlüssel (`sk-kso-…`), die Sie begrenzen, befristen und deaktivieren können ([API-Schlüssel](console/api-keys.md)).
- **Ausgaben im Griff.** Raten und Budgets für eine Organisation, ein Projekt, ein Mitglied oder einen einzelnen Schlüssel ([Limits und Budgets](console/limits-and-budgets.md)).
- **Jede Anfrage protokolliert.** Status, Token, Kosten und Zeiten jeder Anfrage, und ihr Inhalt, wo Sie ihn behalten ([Anfrageprotokolle](console/request-logs.md)).
- **Namen, die Modelle überdauern.** Ein Alias wie `fast` zeigt auf die Modelle dahinter, mit Fallbacks und Aufteilungen ([Alias-Routen](concepts/alias-routes.md)).
- **Sicherheitsprüfungen.** Guardrails prüfen Anfragen, bevor ein Modell sie erhält, und Antworten, bevor Ihre Apps sie erhalten ([Guardrails](console/guardrails.md)).

Kaeso liefert außerdem Bilder, Videos, Sprache und Transkription, verwaltet versionierte Prompts und Evals und bietet KI-Clients die Tools Ihrer MCP-Server an. Die Seitenleiste listet jede Anleitung.

## Wie die Teile zusammenspielen

```mermaid
flowchart TD
  accTitle: Wie die Teile zusammenspielen
  accDescr: Ihre Apps rufen die Modell-API des Gateways unter /v1 auf, und Menschen nutzen die Konsole, die die Platform API des Gateways unter /platform/v1 aufruft. Das Gateway speichert seine Daten in PostgreSQL, ClickHouse und Valkey Ihrer Installation und ruft die Modellanbieter mit Ihren Anbieter-Schlüsseln auf.
  people([Menschen im Browser]):::outside
  apps([Ihre Apps]):::outside
  subgraph install [Ihre Kaeso-Installation]
    console[Konsole]
    stores[(Daten)]
    gateway[Gateway]:::accent
  end
  providers([Modellanbieter]):::outside
  people --> console
  apps -- Modell-API, /v1 --> gateway
  console --> gateway
  stores <--> gateway
  gateway --> providers
```

- **Das Gateway** ist der Server, den Ihre Apps aufrufen. Er stellt die Modell-API unter `/v1`, `/v1beta` und `/v2` bereit und die Platform API unter `/platform/v1`.
- **Die Konsole** ist die Weboberfläche, unter derselben Domain. Sie nutzt nur die Platform API; ein Skript kann also alles, was die Konsole kann.
- **Die Datenbanken** bleiben auf Ihrer Installation: PostgreSQL hält die Daten und die Nutzung von Kaeso, ClickHouse die Anfrageprotokolle und Valkey die Zähler.

Der [Ablauf einer Anfrage](concepts/request-flow.md) verfolgt eine Anfrage durch das Gateway. Kaeso steht unter der MIT-Lizenz und liegt vollständig in einem Repository: [logicplanes/kaeso](https://github.com/logicplanes/kaeso).

## Nächste Schritte

- [Erste Schritte](get-started/index.md): Installieren Sie Kaeso, oder verbinden Sie sich mit einer Installation Ihres Teams.
- [Anleitungen](console/index.md): Verbinden Sie Anbieter, fügen Sie Modelle hinzu, vergeben Sie Schlüssel und setzen Sie Limits.
- [Integrationen](integrations/index.md): Verbinden Sie Chat-Apps, Agent-Frameworks und Evaluierungstools mit Ihrer Installation.
- [Kaeso-CLI](cli/index.md): Verwalten Sie alle Ihre Instanzen mit einem Befehl, als Mensch oder als Agent.
- [Quellen verbinden](sources/index.md): Protokollieren Sie die Anfragen, die Coding-Tools ohne Kaeso an Anbieter senden.
- [Konzepte](concepts/index.md): Erfahren Sie, wie Kaeso Anbieter, Anfragen, Formate und Rechte behandelt.
- [API](api/index.md): Schlagen Sie die Modell-API, die Platform API und den MCP-Server nach.
- [Betrieb](self-hosting/index.md): Planen, konfigurieren, aktualisieren, sichern und überwachen Sie eine Installation.
- [KPMR](kpmr/index.md): Sehen Sie, woher Preise, Limits und Fähigkeiten der Modelle kommen.
- [Entwicklung](development/index.md): Bauen, testen und ändern Sie Kaeso selbst.

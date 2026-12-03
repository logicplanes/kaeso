---
title: Einführung
description: Kaeso ist ein Open-Source-KI-Gateway, das Sie auf Ihren eigenen Servern betreiben.
---

Kaeso ist ein Gateway, das Sie zwischen Ihren Apps und Modellanbietern wie OpenAI, Anthropic und Groq betreiben. Ihre Apps behalten die offiziellen SDKs, die sie schon nutzen, und ändern zwei Einstellungen: die Basis-URL und den Schlüssel. Kaeso prüft jede Anfrage gegen Ihre Schlüssel, Modelle und Limits, ruft den Anbieter mit Ihrem Anbieter-Schlüssel auf und protokolliert, was jede Anfrage gekostet hat.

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

## Was Kaeso Ihnen bietet

- **Eine API für alle Anbieter.** Kaeso bedient OpenAI Chat Completions, Responses und Embeddings, Anthropic Messages, die Gemini API und die ElevenLabs API, dazu das Format von Cohere für [Reranking](api/rerank.md) und drei Formate für [Entscheidungen](api/decisions.md). Jedes Chat-Format kann jedes Chat-Modell in Ihrem Katalog aufrufen, gleich welcher [Anbieter](concepts/providers.md) es bedient; ein OpenAI SDK spricht also auch mit Claude.
- **Medien.** Bilder, Videos, Sprache, Transkription, Soundeffekte und Musik über OpenAIs [Images](api/images.md)-, [Audio](api/audio.md)- und [Videos](api/videos.md)-API und die [ElevenLabs API](api/elevenlabs.md), bei jedem Anbieter, der sie anbietet.
- **Anbieter-Schlüssel, die bei Ihnen bleiben.** Apps erhalten Kaeso-API-Schlüssel (`sk-kso-…`), die Sie begrenzen, befristen und deaktivieren können. Ihre Anbieter-Schlüssel sind mit einem Hauptschlüssel verschlüsselt, den nur Ihre Installation kennt.
- **Organisationen und Projekte.** Mitglieder, Rollen, Rechte und Dienstkonten sowie ein Modellkatalog in jedem Projekt, mit Preisen und Fähigkeiten aus [KPMR](kpmr/index.md).
- **Aliasse und Routen.** Ein Alias nennt die Modelle dahinter, mit Fallbacks, Bedingungen und gewichteten Aufteilungen ([Alias-Routen](concepts/alias-routes.md)).
- **Limits und Budgets.** Anfrage- und Token-Raten sowie Token-, Ausgaben- und Anfragebudgets pro Stunde, Tag, Woche, Monat oder in einem rollierenden Fenster, für die Organisation, ein Projekt, ein Mitglied oder einen einzelnen Schlüssel ([Limits und Budgets](console/limits-and-budgets.md)).
- **Guardrails.** Eingebaute Regeln und Dienste von Ihnen prüfen jede Anfrage mit Text, bevor ein Modell sie erhält, und Antworten, bevor Apps sie erhalten ([Guardrails](console/guardrails.md)).
- **Anfrageprotokolle.** Status, Token, Kosten und Zeiten jeder Anfrage, die gerade laufenden Anfragen, die Bewertungen von Apps und Menschen, und der Inhalt, wo Sie ihn behalten möchten ([Anfrageprotokolle](console/request-logs.md)).
- **Prompts, Datensätze und Evals.** Versionierte Prompts, die Anfragen über ihren Namen einsetzen, Datensätze aus Testanfragen und Evals, die Modelle und Prompt-Versionen daran bewerten ([Prompts](console/prompts.md), [Evals](console/evals.md)).
- **Ein MCP-Portal.** Jedes Projekt bietet die Tools Ihrer MCP-Server claude.ai, ChatGPT, Grok Build (früher Cursor) und jedem MCP-Client an, hinter einer Anmeldung ([MCP-Portal](concepts/mcp-portal.md)).
- **Eine Konsole.** Eine Weboberfläche für all das, mit einem [Playground](console/playground.md), der bis zu vier Modelle nebeneinander vergleicht, auf Englisch, Deutsch und vereinfachtem Chinesisch.

## Wie die Teile zusammenspielen

```mermaid
flowchart TD
  accTitle: Wie die Teile zusammenspielen
  accDescr: Ihre Apps rufen die Modell-API des Gateways unter /v1 auf, und Menschen nutzen die Konsole, die die Platform API des Gateways unter /platform/v1 aufruft. Das Gateway speichert seine Daten in PostgreSQL, ClickHouse und Valkey Ihrer Installation und ruft die Modellanbieter mit Ihren Anbieter-Schlüsseln auf.
  apps[Ihre Apps]:::outside
  people[Menschen im Browser]:::outside
  subgraph install [Ihre Kaeso-Installation]
    console[Konsole]
    gateway[Gateway]:::accent
    stores[(PostgreSQL, ClickHouse<br>und Valkey)]
  end
  providers[Modellanbieter]:::outside
  people --> console
  apps -- Modell-API, /v1 --> gateway
  console -- Platform API, /platform/v1 --> gateway
  gateway --> stores
  gateway -- Ihre Anbieter-Schlüssel --> providers
```

| Teil | Was es ist |
| --- | --- |
| Gateway | Der Server, den Ihre Apps aufrufen. Er stellt die Modell-API unter `/v1`, `/v1beta` und `/v2` und die Platform API unter `/platform/v1` bereit. Seine Daten und die Nutzung speichert er in PostgreSQL, Anfrageprotokolle in ClickHouse, das eine Installation ausschalten kann, und Zähler in Valkey. |
| Konsole | Die Weboberfläche, unter der Domain des Gateways ausgeliefert. Sie nutzt nur die Platform API; ein Skript kann also alles, was die Konsole kann. |
| KPP | Das Kaeso Provider Protocol: ein kanonisches Format für Modellanfragen, mit einem Codec, der jedes API-Format in beide Richtungen übersetzt. |

Der [Ablauf einer Anfrage](concepts/request-flow.md) verfolgt eine Anfrage durch das Gateway. Die [Formatübersetzung](concepts/format-translation.md) erklärt, was KPP zwischen Formaten überträgt und was es ablehnt.

Kaeso steht unter der MIT-Lizenz. Gateway, KPP, Konsole, UI-Bibliothek und diese Dokumentation liegen in einem Repository: [logicplanes/kaeso](https://github.com/logicplanes/kaeso).

## Nächste Schritte

- [Schnellstart](get-started/quick-start.md): Installieren Sie Kaeso auf einem Server, und senden Sie Ihre erste Anfrage.
- [Modelle aufrufen](get-started/calling-models.md): Rufen Sie Modelle aus Ihrem Code mit den SDKs von OpenAI, Anthropic und Google Gen AI auf.
- [Coding-Tools](get-started/coding-tools.md): Richten Sie Claude Code oder Codex auf Ihre Installation aus.
- [Konzepte](concepts/index.md): Erfahren Sie, wie Kaeso Anbieter, Anfragen, Formate und Rechte behandelt.
- [Die Konsole verwenden](console/index.md): Finden Sie sich in der Konsole zurecht.
- [API](api/index.md): Schlagen Sie die Modell-API und die Platform API nach.
- [Selbst hosten](self-hosting/index.md): Planen, betreiben und aktualisieren Sie eine Installation.
- [KPMR](kpmr/index.md): Sehen Sie, woher die Modelldaten kommen, wie eine Installation sie aktuell hält und wie Sie die Registry selbst nutzen.
- [Entwicklung](development/index.md): Bauen, testen und ändern Sie Kaeso selbst.

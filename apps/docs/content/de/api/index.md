---
title: API
description: Modelle aus Ihren Apps aufrufen und Ihre Installation über HTTP verwalten.
order: 5
---

Jede Installation stellt auf ihrer Domain zwei APIs bereit. Apps rufen Modelle über die Modell-API unter `/v1`, `/v1beta` und `/v2` mit einem API-Schlüssel auf, und Skripte verwalten die Installation über die Platform API unter `/platform/v1`. Agenten erreichen die Platform API über den MCP-Server unter `/mcp`, und Clients rufen die Tools eines Projekts über sein MCP-Portal unter `/mcp/<Projekt-ID>` auf. [APIs nach Anbieter](../concepts/provider-apis.md) zeigt, welche Anbieter jede Modell-API erreicht.

## Nächste Schritte

- [Modell-API](model-api.md): Modelle mit den SDKs von OpenAI, Anthropic und Google Gen AI aufrufen und Endpunkte, Header und Modellnamen nachschlagen.
- [Kosten, Header und Feedback](replies.md): Sehen Sie, was Kaeso jeder Antwort mitgibt, ihre Kosten und Header, und senden Sie Feedback-Bewertungen.
- [Echtzeit-Sitzungen](realtime.md): Sprechen Sie per WebSocket mit den Echtzeitmodellen von OpenAI, mit Limits, Protokollen und Kosten.
- [Prompts in Anfragen](prompts.md): Einen Prompt aus der Bibliothek des Projekts per Namen in jede Modellanfrage einfüllen.
- [Bilder-API](images.md): Bilder mit der Images API von OpenAI bei jedem Anbieter erzeugen und bearbeiten, der Bilder macht.
- [Audio-API](audio.md): Sprache erzeugen und Audio transkribieren oder übersetzen, mit der Audio-API von OpenAI bei jedem Anbieter, der sie anbietet.
- [Videos-API](videos.md): Videos mit der Videos API von OpenAI bei jedem Anbieter machen, der Videos macht.
- [Batches-API](batches.md): Viele Anfragen günstiger ausführen, mit OpenAIs Batch- und Files-APIs.
- [Message-Batches-API](message-batches.md): Viele Messages-Anfragen zum halben Preis ausführen, mit Anthropics Message-Batches-API.
- [Decisions-API](decisions.md): Entscheidungsmodellen typisierte Fragen im Entscheidungsformat von OpenAI, TypeSafe oder Gemini stellen.
- [Rerank-API](rerank.md): Dokumente im Rerank-Format von Cohere danach ordnen, wie gut sie eine Anfrage beantworten.
- [ElevenLabs-API](elevenlabs.md): Sprache, Klänge, Musik und Transkription von ElevenLabs mit den offiziellen SDKs von ElevenLabs aufrufen.
- [Fehler](errors.md): Nachlesen, was eine fehlgeschlagene Modellanfrage in jedem Format zurückgibt und warum sie fehlschlug.
- [Platform API](platform-api.md): Authentifizierung, Konventionen, Fehler und Routen zum Verwalten einer Installation nachschlagen.
- [Mit der Platform API automatisieren](automation.md): Ein Projekt, ein Modell und den Schlüssel einer App per Skript einrichten.
- [MCP-Server](mcp.md): Coding-Agenten verbinden, festlegen, was sie dürfen, und ihre Tools und Anmeldung nachschlagen.
- [MCP-Protokoll, Tokens und Richtlinien](mcp-protocol.md): Protokoll, Fehler, Tokens und OAuth-Endpunkte des MCP-Servers und die Richtlinien für Agenten nachschlagen.
- [MCP-Portal-API](mcp-portal.md): Rufen Sie die Tools eines Projekts über MCP auf, und schlagen Sie Anmeldung, Versionen und Fehler des Portals nach.
- [SCIM-Bereitstellung](scim.md): Lassen Sie Ihren Identitätsanbieter Mitglieder über SCIM 2.0 hinzufügen und entfernen.

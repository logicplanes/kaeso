---
title: LibreChat
description: Bieten Sie die Modelle Ihres Projekts in LibreChat als eigenen Endpunkt an.
---

[LibreChat](https://www.librechat.ai/docs) nimmt Kaeso als eigenen Endpunkt in seiner `librechat.yaml` an. Legen Sie den Schlüssel als `KAESO_API_KEY` in der `.env` von LibreChat ab, und fügen Sie dann den Endpunkt hinzu:

```yaml
version: 1.3.19
cache: true
endpoints:
  custom:
    - name: "Kaeso"
      apiKey: "${KAESO_API_KEY}"
      baseURL: "https://kaeso.example.com/v1"
      models:
        default: ["claude-haiku-4-5"]
        fetch: true
      titleConvo: true
      titleModel: "claude-haiku-4-5"
      modelDisplayLabel: "Kaeso"
```

Starten Sie LibreChat neu. **Kaeso** erscheint im Modellmenü mit jedem Modell, das der Schlüssel aufrufen darf. Antworten werden gestreamt, während das Modell schreibt, und LibreChat benennt jede Unterhaltung mit `titleModel`. Mit Docker binden Sie die Datei ein, wie es die [Anleitung von LibreChat](https://www.librechat.ai/docs/configuration/librechat_yaml) beschreibt.

## Modelle auswählen

`fetch: true` listet die Modelle aus [`GET /v1/models`](../api/model-api.md#modelle-auflisten) von Kaeso: die Katalogmodelle, die der Schlüssel aufrufen darf, dann die Aliasse des Projekts. `default` ist die Liste, die LibreChat zeigt, wenn es sie nicht abrufen kann.

Um weniger Modelle anzubieten, beschränken Sie den Schlüssel beim [Erstellen](../console/api-keys.md#schlüssel-erstellen) auf diese Modelle. Oder setzen Sie `fetch: false` und führen Sie die Modelle in `default` auf.

## Einen Chat in den Protokollen finden

Jede Nachricht ist eine Anfrage in den [Anfrageprotokollen](../console/request-logs.md) Ihres Projekts, mit Modell, Token und Kosten. Auch die Titel, die LibreChat anfordert, sind Anfragen, mit `titleModel` als Modell. Geben Sie LibreChat einen eigenen Schlüssel, damit seine Nutzung und seine Limits von Ihren anderen Apps getrennt bleiben.

## Nächste Schritte

- [API-Schlüssel](../console/api-keys.md): Erstellen Sie einen Schlüssel für LibreChat, und beschränken Sie ihn auf die angebotenen Modelle.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viel LibreChat ausgeben kann.
- [Alias-Routen](../concepts/alias-routes.md): Bieten Sie einen Modellnamen an, der auf ein anderes Modell ausweicht, wenn das erste ausfällt.

---
title: Schnellstart
description: Installieren Sie Kaeso, verbinden Sie einen Anbieter, und senden Sie Ihre erste Anfrage aus Code oder Ihrem Coding-Tool.
order: 1
steps: true
---

Installieren Sie Kaeso auf einem Server, verbinden Sie einen Modellanbieter wie OpenAI oder Anthropic, und senden Sie Ihre erste Anfrage darüber, mit curl, einem SDK oder Ihrem Coding-Tool.

Um ein Kaeso zu nutzen, das bereits läuft, installieren Sie auf Ihrem Computer nur den [Befehl `kaeso`](../cli/install.md).

## Bevor Sie beginnen

- Ein Server mit 2 vCPUs, 4 GB Arbeitsspeicher und 20 GB Festplatte, mit Docker Engine und Docker Compose 2.24 oder neuer ([Anforderungen](../self-hosting/requirements.md)). Unter Linux bietet das Installationsskript an, Docker zu installieren, wenn es fehlt.
- Eine Domain wie `kaeso.example.com`, deren DNS-Eintrag auf den Server zeigt, mit den Ports 80 und 443 offen zum Internet.
- Ein API-Schlüssel eines [Modellanbieters, den Kaeso aufruft](../concepts/supported-providers.md), etwa OpenAI oder Anthropic.

> [!TIP]
> Um Kaeso auf Ihrem eigenen Rechner auszuprobieren, installieren Sie es mit `--domain localhost` und öffnen `https://localhost`. [Auf dem eigenen Rechner ausprobieren](../self-hosting/installation.md#auf-dem-eigenen-rechner-ausprobieren) zeigt, wie curl und die SDKs seinem Zertifikat vertrauen.

## Kaeso installieren

Führen Sie das Installationsskript auf dem Server aus:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain kaeso.example.com
```

Das Skript legt einen Ordner `kaeso` an, schreibt Ihre Einstellungen und einen Hauptschlüssel hinein und startet alle Dienste. Der erste Start dauert ein bis zwei Minuten, während die Images geladen werden. Zum Schluss gibt es einen Einrichtungslink aus. [Das Installationsskript](../self-hosting/installation.md#das-installationsskript) erklärt jeden Schritt und seine Optionen.

> [!IMPORTANT]
> Bewahren Sie eine Kopie von `kaeso/master-keys` sicher auf, getrennt von Ihren Datenbank-Backups. Ohne sie kann Kaeso die gespeicherten Anbieter-Schlüssel nicht entschlüsseln, und Sie müssen sie neu eingeben.

## Ihr Konto anlegen

Öffnen Sie den Einrichtungslink. Geben Sie Ihren Namen, Ihre E-Mail-Adresse, ein Passwort mit 12 bis 128 Zeichen und einen Namen für Ihre Organisation ein, und wählen Sie dann **Kaeso einrichten**.

Kaeso öffnet die **Übersicht** Ihrer Organisation. Sie sind Inhaber der Organisation und Instanz-Admin der Installation.

Der Link funktioniert einmal, innerhalb von 24 Stunden. Einen neuen geben Sie im Ordner `kaeso` aus:

```bash
docker compose exec gateway kaeso-instance setup-link
```

## Einen Anbieter verbinden

Kaeso ruft Anbieter mit den Anbieter-Schlüsseln Ihrer Organisation auf:

1. Öffnen Sie in der Seitenleiste oder auf einem Smartphone im Menü **Anbieter**, und wählen Sie **Anbieter-Schlüssel hinzufügen**.
2. Wählen Sie den Anbieter, und fügen Sie seinen Schlüssel ein.
3. Benennen Sie ihn, etwa `Production`, und wählen Sie **Schlüssel hinzufügen**.

Der erste Schlüssel eines Anbieters wird dessen Standard, den jedes Projekt nutzt. Kaeso zeigt den Schlüssel nie wieder an ([Anbieter-Schlüssel](../console/provider-keys.md)).

## Ein Projekt erstellen

Modelle, API-Schlüssel und Anfrageprotokolle gehören zu einem Projekt:

1. Wählen Sie in der **Übersicht** der Organisation **Projekt erstellen**.
2. Benennen Sie es nach seinem Zweck, etwa `Support bot`, und wählen Sie **Projekt erstellen**.

Kaeso öffnet das neue Projekt, mit Ihnen als Admin.

## Ein Modell hinzufügen

Eine Anfrage kann nur ein Modell aus dem Katalog des Projekts nennen:

1. Wählen Sie im Projekt **Modelle**, dann **Modelle hinzufügen**.
2. Wählen Sie den Anbieter, und suchen Sie nach einem Modell, etwa `claude-haiku-4-5` von Anthropic oder `gpt-5-mini` von OpenAI.
3. Fügen Sie es hinzu.

Das Modell bringt seine Preise, Limits und Fähigkeiten aus [KPMR](../kpmr/index.md) mit ([Modelle und Aliasse](../console/models-and-aliases.md)).

## Einen API-Schlüssel erstellen

Apps und Tools senden mit jeder Anfrage einen Kaeso-API-Schlüssel:

1. Wählen Sie im Projekt **API-Schlüssel**, dann **Schlüssel erstellen**.
2. Benennen Sie den Schlüssel nach der App, die ihn nutzen wird, etwa `support-bot`.
3. Behalten Sie die Laufzeit von 90 Tagen und den Zugriff **Modelle** bei, und erstellen Sie den Schlüssel.

Kopieren Sie den Schlüssel sofort: Kaeso zeigt ihn nur einmal an und speichert nur einen Hash davon. Übernehmen Sie ihn in Ihre Shell:

```bash
export KAESO_API_KEY=sk-kso-…
```

## Die erste Anfrage senden

Rufen Sie das Modell mit curl auf, oder mit dem OpenAI SDK für Python (`pip install openai`) oder TypeScript (`npm install openai`). Das OpenAI SDK ruft das Claude-Modell auf, das Sie hinzugefügt haben, und Kaeso übersetzt Anfrage und Antwort:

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

Die SDKs geben das Haiku des Modells aus, curl die ganze Antwort als JSON, mit dem Haiku in `output`. Haben Sie ein anderes Modell hinzugefügt, verwenden Sie dessen ID. Öffnen Sie im Projekt **Anfrageprotokolle**: Dort steht die Anfrage mit Status, Token, Kosten und Zeiten.

## Ihr Coding-Tool verbinden

Coding-Tools rufen Kaeso auf wie jede App. Claude Code nimmt seine Einstellungen aus der Umgebung; Codex liest `~/.codex/config.toml`, die Grok Build TUI `~/.grok/config.toml` und OpenCode `~/.config/opencode/opencode.json`. Alle lesen den Schlüssel aus `KAESO_API_KEY`:

```bash tab="Claude Code"
export ANTHROPIC_BASE_URL=https://kaeso.example.com
export ANTHROPIC_AUTH_TOKEN=$KAESO_API_KEY
export ANTHROPIC_MODEL=claude-haiku-4-5
export ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-haiku-4-5
```

```toml tab="Codex"
model = "claude-haiku-4-5"
model_provider = "kaeso"

[model_providers.kaeso]
name = "Kaeso"
base_url = "https://kaeso.example.com/v1"
env_key = "KAESO_API_KEY"
wire_api = "responses"
```

```toml tab="Grok Build"
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.haiku]
model = "claude-haiku-4-5"
model_provider = "kaeso"

[models]
default = "haiku"
session_summary = "haiku"
```

```json tab="OpenCode"
{
  "$schema": "https://opencode.ai/config.json",
  "model": "kaeso/claude-haiku-4-5",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": { "claude-haiku-4-5": {} }
    }
  }
}
```

Starten Sie das Tool mit `claude`, `codex`, `grok` oder `opencode`, und stellen Sie ihm eine Frage. Seine Anfragen erscheinen in den **Anfrageprotokollen** wie alle anderen. Codex warnt, dass ihm für Modelle außerhalb seines eigenen Katalogs Metadaten fehlen, und funktioniert trotzdem ([Codex](../coding-agents/codex.md)). Die Desktop-App von Grok Build nimmt Schlüssel und Basis-URL stattdessen in ihren Einstellungen auf ([Desktop-App von Grok Build](../coding-agents/grok-build.md#desktop-app-einrichten)).

## Nächste Schritte

- [Coding-Agents](../coding-agents/index.md): Wählen Sie Modelle je Tool, und richten Sie Gemini CLI, die Desktop-App von Grok Build und weitere ein.
- [Modelle aufrufen](calling-models.md): Nutzen Sie das SDK von Anthropic oder Google Gen AI, streamen Sie Antworten, und finden Sie eine Anfrage in den Protokollen.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viel ein Schlüssel oder ein Projekt ausgeben darf.
- [Betrieb](../self-hosting/index.md): Planen Sie Anmeldung, Backups, Updates und Monitoring.

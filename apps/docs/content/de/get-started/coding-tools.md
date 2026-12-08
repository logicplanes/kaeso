---
title: Coding-Tools
description: Richten Sie Claude Code, Codex, Grok Build (früher Cursor), OpenCode, Gemini CLI und andere Coding-Tools auf Ihre Installation aus.
order: 2
---

Richten Sie Ihr Coding-Tool mit zwei Einstellungen auf Kaeso aus: der Basis-URL und einem Kaeso-API-Schlüssel. Seine Anfragen erscheinen dann in den Anfrageprotokollen und zählen gegen die Limits und Budgets des Schlüssels.

Jedes Tool spricht ein API-Format, und Kaeso übersetzt es für das Modell, das Sie wählen:

| Tool | Spricht | Basis-URL |
| --- | --- | --- |
| [Claude Code](#claude-code-einrichten) | Anthropic Messages | `https://kaeso.example.com` |
| [Codex](#codex-einrichten) | OpenAI Responses | `https://kaeso.example.com/v1` |
| [Desktop-App von Grok Build](#grok-build-desktop-app-einrichten) | Chat Completions | `https://kaeso.example.com/v1` |
| [Grok Build TUI](#grok-build-tui-einrichten) | Messages, Responses oder Chat Completions | `https://kaeso.example.com/v1` |
| [OpenCode](#opencode-einrichten) | Chat Completions | `https://kaeso.example.com/v1` |
| [Gemini CLI](#gemini-cli-einrichten) | Gemini API | `https://kaeso.example.com` |
| [Qwen Code](#qwen-code-einrichten) | Chat Completions | `https://kaeso.example.com/v1` |

## Einen Schlüssel pro Tool erstellen

Geben Sie jeder Person und jedem Tool einen eigenen [API-Schlüssel](../console/api-keys.md), damit Nutzung und Limits getrennt bleiben. Im Katalog des Projekts, zu dem der Schlüssel gehört, muss jedes Modell stehen, das das Tool anfragt.

## Claude Code einrichten

Richten Sie Claude Code in `~/.claude/settings.json` auf Ihre Installation aus:

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://kaeso.example.com",
    "ANTHROPIC_AUTH_TOKEN": "sk-kso-…",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "claude-opus-5-5",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "claude-sonnet-5-5",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "claude-haiku-4-5",
    "CLAUDE_CODE_GATEWAY_HINT_HEADERS": "1"
  }
}
```

- `ANTHROPIC_AUTH_TOKEN` sendet den Schlüssel als Bearer-Token, das Kaeso annimmt. Claude Code überspringt dann seine eigene Anmeldung.
- Die drei Modellvariablen legen fest, was die Auswahl `opus`, `sonnet` und `haiku` aufruft. Claude Code nutzt das Haiku-Modell auch für Hintergrundaufgaben, daher müssen alle drei im Katalog des Projekts stehen.
- Eine Modellvariable kann auch einen Alias des Projekts oder ein OpenAI-Modell nennen. Kaeso übersetzt die Anfragen.
- `CLAUDE_CODE_GATEWAY_HINT_HEADERS` sendet zusätzlich den Nutzer-Prompt und die Art jeder Anfrage, damit das Anfrageprotokoll eine Sitzung nach Prompt aufteilen kann ([einer Sitzung folgen](../console/request-logs.md#einer-sitzung-folgen)). Claude Code ab 2.1.283 sendet beides.

> [!WARNING]
> Legen Sie den Schlüssel in Ihren Benutzereinstellungen oder Ihrem Shell-Profil ab. Die Einstellungsdatei eines Projekts wird committet, und jeder, der das Repository lesen kann, könnte den Schlüssel nutzen.

Was Sie mit anderen Modellen hinter Claude Code wissen sollten:

- **Vorabversions-Felder.** Mit einem OpenAI-Modell sendet Claude Code mitunter Vorabversions-Felder von Anthropic, die Kaeso nicht übersetzen kann, und Kaeso antwortet mit einem Fehler, der sie nennt. Bei Kontextbearbeitung und Aufgabenbudgets nennt der Fehler auch den Beta-Wert, und Claude Code sendet die Anfrage ohne ihn erneut. Für die anderen Felder fügen Sie `"CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS": "1"` zu `env` hinzu, um sie wegzulassen.
- **Websuche.** `WebSearch` in Claude Code nutzt die Websuche von GPT- und Grok-Modellen. Modelle, die über Chat Completions bereitgestellt werden, etwa Mistral, haben keine Websuche und antworten daher, ohne zu suchen.
- **Kosten.** Claude Code berechnet Token mit seiner eigenen Tabelle von Claude-Preisen, daher sind `/cost` und `total_cost_usd` für andere Modelle falsch. Wo Anfrageprotokolle aktiv sind, zeigen sie die Kosten, die Kaeso aus den Preisen des Modells ermittelt ([Anfrageprotokolle](../console/request-logs.md)).

## Codex einrichten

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
> Kaeso speichert keine Antworten zwischen Zügen. Eine Anfrage, die den Anbieter bittet, eine Antwort zu speichern oder fortzusetzen (`store: true`, `previous_response_id`), lehnt Kaeso mit einem Fehler ab, der das sagt, außer das Projekt erlaubt [beim Anbieter gespeicherte Antworten](../console/organizations-and-projects.md#gespeicherte-antworten).

### Anderen Modellen das Bearbeitungstool geben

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

### Websuche in Codex

Modelle ohne Websuche, etwa Mistral, bekommen die Anfrage ohne sie. Claude und Grok suchen nur live, während der Standard von Codex, `web_search = "cached"`, OpenAIs Cache von Seiten verlangt. Mit diesem Standard bekommen auch sie keine Websuche. Setzen Sie `web_search = "live"`, damit sie suchen können.

## Grok Build Desktop-App einrichten

Die Desktop-App von Grok Build (früher Cursor) ruft Kaeso als OpenAI-Endpunkt auf, in den Tarifen von Grok Build, die eigene API-Schlüssel annehmen ([Bring your own API key](https://grok.com/help/models-and-usage/api-keys)). Grok Build sendet jede Anfrage von seinen eigenen Servern, daher muss Ihre Installation unter der Adresse, die Sie eintragen, aus dem Internet erreichbar sein.

1. Öffnen Sie **Grok Build Settings** › **Models**. Das Agents Window hat eigene Einstellungen: Öffnen Sie sie mit dem Zahnrad unten links, dann **Models** › **API Keys**.
2. Tragen Sie einen Kaeso-API-Schlüssel als OpenAI-API-Schlüssel ein und `https://kaeso.example.com/v1` unter **Override OpenAI Base URL**.
3. Wählen Sie unter **Add or search model** den Eintrag **Add Custom Model**, und fügen Sie jedes Modell einzeln mit seinem Namen in Ihrem Projekt hinzu.

Grok Build sendet jede Anfrage als Chat Completions, und Kaeso übersetzt sie für den Anbieter des Modells.

Die Namen von Claude- und Gemini-Modellen, etwa `claude-opus-5-5`, sendet Grok Build an seine eigenen Schlüssel für Anthropic und Google statt an Ihre Basis-URL. Geben Sie einem solchen Modell einen [Alias](../console/aliases.md#alias-erstellen), etwa `opus-5.5`, und fügen Sie den Alias hinzu. Sendet Grok Build den Alias als Anzeigenamen, `Opus 5.5`, findet Kaeso ihn auch so ([Namen, wie Apps sie zeigen](../console/aliases.md#namen-wie-apps-sie-zeigen)).

## Grok Build TUI einrichten

Die Grok Build TUI (`grok`) spricht Anthropic Messages, OpenAI Responses und Chat Completions, eines je Anbieter ([Einstellungen von Grok Build](https://docs.grok.com/build/settings)). Tragen Sie Kaeso in `~/.grok/config.toml` als Anbieter ein, und ein Modell für jedes Modell Ihres Projekts, das Sie nutzen möchten:

```toml
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.claude-sonnet]
model = "claude-sonnet-5-5"
model_provider = "kaeso"

[models]
default = "claude-sonnet"
session_summary = "claude-sonnet"
```

- **Eine Basis-URL für jedes Format.** Kaeso übersetzt zwischen ihnen, also funktioniert `messages` für jedes Modell. Tragen Sie einen zweiten Anbieter mit `responses` für GPT- und Grok-Modelle ein, wenn Sie deren eigenes Format möchten.
- **Sitzungstitel.** Setzen Sie auch `session_summary`. Sonst schreibt die TUI Sitzungstitel mit ihrem eigenen Grok-Modell, das Ihr Projekt womöglich nicht hat.
- **Reasoning-Aufwand.** Damit die TUI einen sendet, etwa mit `--reasoning-effort`, geben Sie dem Modell seine Stufen mit `reasoning_efforts = ["low", "medium", "high"]`. Ohne sie sendet die TUI keinen.

## OpenCode einrichten

[OpenCode](https://opencode.ai/docs/providers/) nimmt Kaeso als Anbieter. Führen Sie Chat-Modelle mit einem leeren Eintrag auf. Entscheidungsmodelle ruft OpenCode im System-One-Format auf, das Kaeso unter `/v1/systemone` bedient, daher kennzeichnen Sie jedes [Entscheidungsmodell](../api/decisions.md) mit `type: "decision"`:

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

## Gemini CLI einrichten

Gemini CLI spricht die Gemini API. Weisen Sie es zuerst in `~/.gemini/settings.json` an, sich mit einem Schlüssel statt mit einem Google-Konto anzumelden ([Authentifizierung](https://geminicli.com/docs/get-started/authentication)); sonst gewinnt eine gespeicherte Google-Anmeldung:

```json
{ "security": { "auth": { "selectedType": "gemini-api-key" } } }
```

Setzen Sie dann die Basis-URL ohne Version, da Gemini CLI `/v1beta` selbst anhängt, und wählen Sie das Modell mit `-m`:

```bash
export GOOGLE_GEMINI_BASE_URL=https://kaeso.example.com
export GEMINI_API_KEY=sk-kso-…
gemini -m claude-sonnet-5-5
```

Gemini CLI sendet `topK` mit jeder Anfrage. Modelle ohne Top-k-Sampling, etwa GPT und DeepSeek, bekommen die Anfrage ohne es, und der Header `kaeso-left-out` der Antwort nennt es.

## Qwen Code einrichten

[Qwen Code](https://github.com/QwenLM/qwen-code) spricht OpenAI Chat Completions. Wählen Sie OpenAI als Anmeldung und das Modell mit `-m`:

```bash
export OPENAI_BASE_URL=https://kaeso.example.com/v1
export OPENAI_API_KEY=sk-kso-…
qwen --auth-type openai -m claude-sonnet-5-5
```

## Andere Tools einrichten

Jedes Tool, in dem Sie eine Basis-URL für OpenAI oder Anthropic setzen können, funktioniert genauso:

| Das Tool spricht | Basis-URL | Den Schlüssel senden als |
| --- | --- | --- |
| OpenAI Chat Completions oder Responses | `https://kaeso.example.com/v1` | API-Schlüssel oder Bearer-Token |
| Anthropic Messages | `https://kaeso.example.com` | API-Schlüssel (`x-api-key`) oder Bearer-Token |

Manche Tools brauchen mehr als die Basis-URL.

### Aider

Starten Sie [Aider](https://aider.chat/docs/llms/openai-compat.html) mit `--model openai/<model>` und `OPENAI_API_BASE=https://kaeso.example.com/v1` oder mit `--model anthropic/<model>` und `ANTHROPIC_API_BASE=https://kaeso.example.com`. Fügen Sie `--no-show-model-warnings` für Modelle hinzu, die Aider nicht kennt; seine Token-Zahlen sind eigene Schätzungen.

Bevor Sie einen Chat auf ein Claude-Modell umstellen, führen Sie `/clear` aus. Aider sendet das lesbare Reasoning von Modellen wie DeepSeek als Text zurück, und Claude kann so ein Gespräch ablehnen.

### Cline

Führen Sie `cline auth` aus, wählen Sie **Bring your own provider** und dann **OpenAI Compatible**, und geben Sie `https://kaeso.example.com/v1` als Basis-URL, den API-Schlüssel und das Modell ein ([Cline CLI](https://docs.cline.bot/cline-cli/overview)). Cline nimmt eine Basis-URL nur für seinen OpenAI-kompatiblen Anbieter an, also laufen auch Claude-Modelle über Chat Completions.

In einem Skript macht `cline auth -p openai -k <key> -b https://kaeso.example.com/v1 -m <model>` dasselbe. Andere Benutzer des Rechners können den Schlüssel in der Prozessliste lesen, solange es läuft.

### Continue

Fügen Sie ein Modell mit `provider: openai` und `apiBase: https://kaeso.example.com/v1` hinzu oder mit `provider: anthropic` und `apiBase: https://kaeso.example.com/v1/` ([Anbieter in Continue](https://docs.continue.dev/customize/model-providers/top-level/openai)).

### Crush

Fügen Sie einen Anbieter mit `type: "openai-compat"` und `base_url: "https://kaeso.example.com/v1"` hinzu oder mit `type: "anthropic"` und `https://kaeso.example.com` ([eigene Anbieter in Crush](https://github.com/charmbracelet/crush#custom-providers)). Geben Sie jedem Modell ein `context_window` und ein `default_max_tokens`.

### GitHub Copilot CLI

Setzen Sie `COPILOT_PROVIDER_BASE_URL=https://kaeso.example.com/v1`, `COPILOT_PROVIDER_API_KEY` und `COPILOT_MODEL` ([Modelle in der Copilot CLI](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-llm-models)). Für Anthropic Messages kommt `COPILOT_PROVIDER_TYPE=anthropic` mit `https://kaeso.example.com` dazu, für OpenAI Responses `COPILOT_PROVIDER_WIRE_API=responses`. `COPILOT_OFFLINE=true` überspringt die Anmeldung bei GitHub.

### Goose

Setzen Sie `OPENAI_HOST=https://kaeso.example.com` ohne `/v1`: [Goose](https://goose-docs.ai/docs/getting-started/providers/) hängt `v1/chat/completions` selbst an. Für Anthropic Messages setzen Sie stattdessen `ANTHROPIC_HOST`.

Um eine Sitzung mit einem anderen Modell fortzusetzen, übergeben Sie `--provider` und `--model` an `goose run --resume`. Sonst behält die Sitzung ihr Modell.

### Kilo Code

Fügen Sie in `~/.config/kilo/kilo.json` einen Anbieter mit `npm: "@ai-sdk/openai-compatible"` und `options.baseURL: "https://kaeso.example.com/v1"` hinzu, oder `@ai-sdk/anthropic` mit derselben Basis-URL ([Kilo Code](https://kilo.ai/docs)). Sein Dialog **Custom provider** listet die Modelle Ihres Projekts, sobald Sie Basis-URL und Schlüssel eingeben.

### Open WebUI

Setzen Sie `OPENAI_API_BASE_URL=https://kaeso.example.com/v1` und `OPENAI_API_KEY` ([Einstellungen von Open WebUI](https://docs.openwebui.com/reference/env-configuration)).

Für seine Dokumentsuche über Kaeso setzen Sie außerdem `RAG_EMBEDDING_ENGINE=openai`, `RAG_OPENAI_API_BASE_URL=https://kaeso.example.com/v1` und `RAG_OPENAI_API_KEY`; die Werte der Chat-Verbindung übernimmt es nicht. Nennen Sie ein Embedding-Modell des Projekts in `RAG_EMBEDDING_MODEL`.

Damit Kaeso Chats einzelnen Personen zuordnet, leiten Sie deren OAuth-Zugriffstoken aus Open WebUI weiter. Verwenden Sie für beide Dienste denselben OIDC-Aussteller und eine eigene API-Zielgruppe für Kaeso.

1. Öffnen Sie im Projekt **API-Schlüssel** und dann **Identitätsanbieter-Token**. Wählen Sie **Tokeneintrag hinzufügen**, geben Sie einen Namen und die genaue API-Zielgruppe ein und kopieren Sie den Wert für den Projekt-Header. Legen Sie gemeinsame Modellbeschränkungen oder Limits fest und schalten Sie **Token annehmen** ein.
2. Wählen Sie in den [Verbindungseinstellungen von Open WebUI](https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible/) **OAuth** und ergänzen Sie den Header `x-kaeso-project`. Alternativ setzen Sie die Umgebungsvariablen. Ersetzen Sie `<project-id>` und `<kaeso-api-scope>` durch Ihre Werte.

```dotenv
OPENAI_API_BASE_URL=https://kaeso.example.com/v1
OPENAI_API_KEY=
OPENAI_API_CONFIGS={"0":{"enable":true,"auth_type":"system_oauth","headers":{"x-kaeso-project":"<project-id>"}}}
OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>
```

3. Melden Sie sich vor dem ersten Chat einmal per SSO bei Kaeso an. Kaeso gleicht Aussteller und Subjekt des Tokens mit dem verknüpften Konto ab. Jede Person benötigt im Projekt das Recht **Modelle aufrufen**. Entfernte Mitglieder verlieren den Zugriff auch mit einem noch gültigen Token.

Open WebUI ruft die Modelle mit dem Token der jeweiligen Person ab. Sichtbar sind die Modelle, die Projekt, Mitglied und Eintrag zulassen. Auch Titel, Tags und Folgefragen zählen zum Verbrauch dieser Person. Wählen Sie in Open WebUI ein günstiges **Task Model**, wenn diese Aufgaben ein teures Modell nutzen.

Fordern Sie `offline_access` an, wenn Ihr Anbieter darüber Aktualisierungstoken ausgibt. Ohne ein solches Token müssen sich Personen nach Ablauf erneut anmelden. Open WebUI kann fünf Minuten vor Ablauf aktualisieren. Eine Laufzeit von 15 Minuten vermeidet daher eine Aktualisierung bei jeder Anfrage. API-Schlüssel-Aufrufe von Open WebUI benötigen eine gespeicherte OAuth-Sitzung der Person und hängen von der Open-WebUI-Version ab.

- Microsoft Entra ID gibt Zugriffstoken für einen bereitgestellten API-Bereich aus. Fordern Sie für die API-Registrierung v2-Zugriffstoken an und verwenden Sie den genauen mandantenspezifischen Aussteller. Entra-Subjekte können sich zwischen App-Registrierungen unterscheiden. Das Token benötigt denselben Wert in `sub` wie die Kaeso-Anmeldung.
- Okta, Auth0, Keycloak und Authentik benötigen eine API oder Ressource mit der Zielgruppe des Eintrags. Konfigurieren Sie für Zugriff und Anmeldung dasselbe Subjekt.
- Googles undurchsichtige Zugriffstoken und ausschließlich über SAML angebundene Organisationen unterstützen diese Einrichtung nicht.

Verwenden Sie das Token für Modelllisten, Chat Completions, Embeddings und zustandslose Responses mit `store: false`. Verwenden Sie für die Platform API, das MCP-Portal und gespeicherte Modellaufträge einen Kaeso-API-Schlüssel.

## Nächste Schritte

- [API-Schlüssel](../console/api-keys.md): Beschränken Sie den Schlüssel eines Tools auf die Modelle, die es braucht, oder geben Sie ihm ein Ablaufdatum.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld ein Tool verbrauchen kann.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn ein Tool das Modell eines anderen Anbieters aufruft.
- [MCP-Server](../api/mcp.md): Lassen Sie ein Coding-Tool Ihre Installation verwalten, mit den Rechten, die Sie wählen.

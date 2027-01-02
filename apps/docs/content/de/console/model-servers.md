---
title: Selbst betriebene Modellserver
description: Was Kaeso über Ollama, vLLM, llama.cpp, LM Studio und andere Inferenzserver weiß, und wie Sie einen neben dem Gateway erreichen.
order: 19
---

Fügen Sie Ihren eigenen Inferenzserver, etwa Ollama, vLLM oder llama.cpp, als [eigenen Anbieter](custom-providers.md) hinzu. Diese Seite listet die Server, die Kaeso kennt, mit ihren Ports und Schlüsseln, und zeigt, wie Sie einen Server auf dem Rechner des Gateways erreichen.

## Server-Software

Kaeso weiß, wie die Inferenz-Server unten von dem Format abweichen, das sie sprechen. Ein eigener Anbieter, der seinen **Server** nennt, erhält diese Anpassungen bei jeder Anfrage:

- `developer`-Nachrichten kommen als `system`-Nachrichten an, denn die Chat-Vorlage eines Modells kennt oft nur `system`. Die Vorlagen von Qwen verwerfen eine `developer`-Nachricht kommentarlos.
- Das Ausgabelimit einer App geht als `max_tokens`, das jeder von ihnen liest; Ollama ignoriert `max_completion_tokens`.
- Die ID des Endnutzers bleibt draußen, ebenso ein Prompt-Cache-Schlüssel von Codex, den diese Server nicht nutzen.
- Das Reasoning eines Modells, in dem Feld, in das die Software es schreibt, erreicht Apps in jedem Format: Claude Code sieht es als Thinking-Blöcke, und Kaeso schickt es in späteren Runden im selben Feld zurück.
- Reasoning, das ein anderer Anbieter für seine eigenen Modelle verschlüsselt hat, bleibt weg, etwa das von OpenAI in einem Codex-Thread, der mit einem GPT-Modell begann; eine lesbare Zusammenfassung davon kommt trotzdem an. vLLM lehnt jede Anfrage mit verschlüsseltem Reasoning ab und bekommt daher keines.
- Ein Prompt, der länger ist als der Kontext des Modells, erreicht Apps als zu langer Prompt, sodass Claude Code das Gespräch komprimiert und eine [Alias-Route](../concepts/alias-routes.md) auf ein Modell mit größerem Kontext ausweichen kann. Kaeso kennt die Meldung von vLLM, SGLang, llama.cpp, LMDeploy und den Servern, die auf ihnen aufbauen.

| Server | Erkannt an | Lauscht auf | Hinweise |
| --- | --- | --- | --- |
| [Docker Model Runner](https://docs.docker.com/ai/model-runner/) | Besitzer `docker` | `12434`, unter `/engines` | Geben Sie die Basis-URL mit `/engines` an, etwa `http://host.docker.internal:12434/engines`. |
| [Jan](https://jan.ai) | Besitzer `llama.cpp`, `mlx` oder `remote` | `1337` | Schalten Sie den lokalen API-Server in den Einstellungen von Jan ein; für jede Adresse außer `127.0.0.1` braucht er einen Schlüssel. |
| [KoboldCpp](https://github.com/LostRuins/koboldcpp) | Besitzer `koboldcpp` | `5001` | `--password` setzt einen Schlüssel. |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | Header `server: llama.cpp`, Besitzer `llamacpp` | `9931` seit v0.7.0, `8080` in llamafile | `--host 0.0.0.0` für andere Rechner, `--api-key` für einen Schlüssel. Reasoning ist standardmäßig an. |
| [LM Studio](https://lmstudio.ai) | Besitzer `organization_owner` | `1234` | Schalten Sie **Serve on Local Network** für andere Rechner ein und **Require Authentication** für einen Schlüssel. |
| [LMDeploy](https://github.com/InternLM/lmdeploy) | Besitzer `lmdeploy` | `23333` | `--api-keys` setzt Schlüssel, `--reasoning-parser` und `--tool-call-parser` schalten Reasoning und Tools ein. |
| [LocalAI](https://localai.io) | `/version` | `8080` | `LOCALAI_API_KEY` setzt einen Schlüssel. |
| [MLX LM](https://github.com/ml-explore/mlx-lm) | nicht erkennbar | `8080` | `mlx_lm.server` bietet nur Chat Completions. |
| [NVIDIA NIM](https://developer.nvidia.com/nim) | nicht erkennbar | `8000` | Wählen Sie es von Hand. Die gehostete API von NVIDIA ist der eingebaute Anbieter [NVIDIA](../concepts/supported-providers.md). |
| [Ollama](https://ollama.com) | `/api/version` | `11434` | `OLLAMA_HOST=0.0.0.0` für andere Rechner. Ollama nimmt keinen Schlüssel, wählen Sie also **Kein Schlüssel**. Kaeso lehnt `logit_bias` ab, das Ollama ignoriert. |
| [SGLang](https://www.sglang.io) | Besitzer `sglang` | `30000` | `--api-key` setzt einen Schlüssel, `--reasoning-parser` und `--tool-call-parser` schalten Reasoning und Tools ein. |
| [TabbyAPI](https://github.com/theroyallab/tabbyAPI) | Besitzer `tabbyAPI` | `5000` | Braucht einen Schlüssel aus `api_tokens.yml`, außer `disable_auth` ist gesetzt. |
| [Text Generation Inference](https://huggingface.co/docs/text-generation-inference) | `/info` | `3000`, `80` in seinem Image | Nur Chat Completions, ohne Reasoning. Kaeso lehnt `logit_bias` ab, das es ignoriert. Hugging Face entwickelt es nicht mehr weiter. |
| [vLLM](https://vllm.ai) | Besitzer `vllm` | `8000` | `--api-key` setzt einen Schlüssel, `--reasoning-parser` schaltet Reasoning ein, `--enable-auto-tool-choice --tool-call-parser <parser>` schaltet Tools ein. Nimmt Videos als `video_url`. |
| [Xinference](https://xinference.co) | Besitzer `xinference` | `9997` | Verlangt einen Schlüssel, außer `XINFERENCE_AUTH_ADVANCED=false`. |

Ein Server, der sich nicht erkennen lässt, oder einer hinter einem Proxy erhält seine Software, wenn Sie sie im ersten Schritt oder unter **Bearbeiten** wählen. Andere Software ändert, wie Kaeso mit dem Server spricht, nie, wohin es Anfragen sendet.

### Einen Server auf dem Rechner des Gateways erreichen

Das Gateway läuft in einem Container, in dem `localhost` und `127.0.0.1` der Container selbst sind. Der Computer, auf dem es läuft, heißt dort `host.docker.internal`:

| Server | Basis-URL |
| --- | --- |
| LM Studio | `http://host.docker.internal:1234` |
| Ollama | `http://host.docker.internal:11434` |

Geben Sie stattdessen `localhost` ein, nennt Kaeso die Adresse, die funktioniert. Darf es diese schon erreichen, trägt **http://host.docker.internal:1234 verwenden** unter dem Feld sie ein und erkennt die Einstellungen.

#### Auf dem eigenen Computer

Ein Kaeso, das die Kaeso-App oder `kaeso up` installiert hat, erreicht keinen Server auf Ihrem Computer, bis Sie es erlauben. In der App steht der Schalter beim Einrichten unter **Optionen** und später im Menü der Installation ([auf dem Mac](desktop-app.md#kaeso-auf-diesem-mac-verwalten), [unter Windows und Linux](desktop-app-windows-linux.md#eine-installation-auf-diesem-computer-verwalten)). `kaeso up` fragt beim ersten Start danach; später erledigt es dieser Befehl:

```bash
kaeso local servers on
```

Er erlaubt eigenen Anbietern und MCP-Servern die eine Adresse Ihres Computers und startet das Gateway neu. `kaeso local servers off` beendet das, und `kaeso local servers` zeigt, was eingestellt ist ([lokale Installationen](../cli/local.md#server-auf-ihrem-computer-erreichen)).

> [!WARNING]
> Die Admins dieses Kaeso können dann jeden Server auf Ihrem Computer erreichen, auch solche, die nur auf `127.0.0.1` lauschen.

Mit Docker Engine unter Linux bleibt ein Server unerreichbar, der nur auf `127.0.0.1` lauscht. Lassen Sie ihn auf mehr lauschen, etwa mit `OLLAMA_HOST=0.0.0.0` bei Ollama oder **Serve on Local Network** in LM Studio. Dann erreichen ihn auch andere Rechner in Ihrem Netz, sofern keine Firewall sie aufhält. Ein Rootless-Docker führt erst zu Ihrem Computer, wenn [seine eigenen Einstellungen es erlauben](../cli/local.md#rootless-docker).

#### Auf einem Server

Der Server muss auf mehr als der Loopback-Adresse lauschen. Docker Desktop kennt den Namen `host.docker.internal`; unter Linux fügen Sie ihn dem Gateway in `compose.override.yaml` hinzu:

```yaml title="compose.override.yaml"
services:
  gateway:
    extra_hosts:
      - host.docker.internal:host-gateway
    environment:
      KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS: 172.17.0.1/32
```

Die Adresse gehört zu einem privaten Netz, also muss die Installation sie erlauben ([Adressen, die Kaeso erreicht](custom-providers.md#adressen-die-kaeso-erreicht)). Dieser Befehl gibt die Adresse aus, die `host.docker.internal` für das Gateway hat:

```bash
docker run --rm --add-host host.docker.internal:host-gateway alpine getent hosts host.docker.internal
```

Tragen Sie diese Adresse mit `/32` in `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` ein und übernehmen Sie die Änderung mit `docker compose up -d --wait`.

## Nächste Schritte

- [Eigene Anbieter](custom-providers.md): Fügen Sie den Server als Anbieter hinzu, wählen Sie sein Format und fügen Sie seine Modelle hinzu.
- [Modelle und Aliasse](models-and-aliases.md): Geben Sie den Modellen des Servers eigene Preise und Limits.
- [Konfiguration](../self-hosting/configuration.md#eigene-anbieter): Erlauben Sie das private Netzwerk, in dem der Server läuft.

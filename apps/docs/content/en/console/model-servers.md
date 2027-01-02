---
title: Self-hosted model servers
description: What Kaeso knows about Ollama, vLLM, llama.cpp, LM Studio and other inference servers, and how to reach one beside the gateway.
order: 19
---

Add your own inference server, such as Ollama, vLLM or llama.cpp, as a [custom provider](custom-providers.md). This page lists the servers Kaeso knows, with their ports and keys, and shows how to reach a server that runs on the gateway's machine.

## Server software

Kaeso knows how the inference servers below differ from the format they speak. A custom provider that names its **Server** gets these differences on every request:

- `developer` messages arrive as `system` messages, because a model's chat template often knows only `system`. Qwen's templates drop a `developer` message without a word.
- An app's output limit goes as `max_tokens`, which every one of them reads; Ollama ignores `max_completion_tokens`.
- The end user's id stays out, and so does a Codex prompt cache key, which these servers don't use.
- A model's thinking, in the field the software writes it to, reaches apps in every format: Claude Code sees it as thinking blocks, and Kaeso sends it back on later turns in the same field.
- Reasoning another provider encrypted for its own models stays out, such as OpenAI's in a Codex thread that began on a GPT model; a readable summary of it still goes. vLLM refuses a request with any encrypted reasoning, so it gets none.
- A prompt longer than the model's context reaches apps as a prompt that is too long, so Claude Code compacts the conversation and an [alias route](../concepts/alias-routes.md) can fall back to a model with a larger context. Kaeso knows the message of vLLM, SGLang, llama.cpp, LMDeploy and the servers built on them.

| Server | Detected by | Listens on | Notes |
| --- | --- | --- | --- |
| [Docker Model Runner](https://docs.docker.com/ai/model-runner/) | owner `docker` | `12434`, under `/engines` | Give the base URL with `/engines`, such as `http://host.docker.internal:12434/engines`. |
| [Jan](https://jan.ai) | owner `llama.cpp`, `mlx` or `remote` | `1337` | Turn on the local API server in Jan's settings; it needs a key for any address but `127.0.0.1`. |
| [KoboldCpp](https://github.com/LostRuins/koboldcpp) | owner `koboldcpp` | `5001` | `--password` sets a key. |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | `server: llama.cpp` header, owner `llamacpp` | `9931` since v0.7.0, `8080` in llamafile | `--host 0.0.0.0` for other machines, `--api-key` for a key. Thinking is on by default. |
| [LM Studio](https://lmstudio.ai) | owner `organization_owner` | `1234` | Turn on **Serve on Local Network** for other machines, and **Require Authentication** for a key. |
| [LMDeploy](https://github.com/InternLM/lmdeploy) | owner `lmdeploy` | `23333` | `--api-keys` sets keys, `--reasoning-parser` and `--tool-call-parser` turn on thinking and tools. |
| [LocalAI](https://localai.io) | `/version` | `8080` | `LOCALAI_API_KEY` sets a key. |
| [MLX LM](https://github.com/ml-explore/mlx-lm) | can't be | `8080` | `mlx_lm.server` serves Chat Completions only. |
| [NVIDIA NIM](https://developer.nvidia.com/nim) | can't be | `8000` | Choose it by hand. NVIDIA's hosted API is the built-in [NVIDIA](../concepts/supported-providers.md) provider. |
| [Ollama](https://ollama.com) | `/api/version` | `11434` | `OLLAMA_HOST=0.0.0.0` for other machines. Ollama takes no key, so choose **No key**. Kaeso refuses `logit_bias`, which Ollama ignores. |
| [SGLang](https://www.sglang.io) | owner `sglang` | `30000` | `--api-key` sets a key, `--reasoning-parser` and `--tool-call-parser` turn on thinking and tools. |
| [TabbyAPI](https://github.com/theroyallab/tabbyAPI) | owner `tabbyAPI` | `5000` | Needs a key from `api_tokens.yml` unless `disable_auth` is set. |
| [Text Generation Inference](https://huggingface.co/docs/text-generation-inference) | `/info` | `3000`, `80` in its image | Chat Completions only, without thinking. Kaeso refuses `logit_bias`, which it ignores. Hugging Face no longer develops it. |
| [vLLM](https://vllm.ai) | owner `vllm` | `8000` | `--api-key` sets a key, `--reasoning-parser` turns on thinking, `--enable-auto-tool-choice --tool-call-parser <parser>` turns on tools. Takes videos as `video_url`. |
| [Xinference](https://xinference.co) | owner `xinference` | `9997` | Asks for a key unless `XINFERENCE_AUTH_ADVANCED=false`. |

A server that can't be detected, or one behind a proxy, gets its software when you choose it in the first step or under **Edit**. Choosing other software changes how Kaeso talks to the server, never where it sends requests.

### Reach a server on the gateway's machine

The gateway runs in a container, where `localhost` and `127.0.0.1` are the container itself. The computer it runs on is `host.docker.internal` there:

| Server | Base URL |
| --- | --- |
| LM Studio | `http://host.docker.internal:1234` |
| Ollama | `http://host.docker.internal:11434` |

Enter `localhost` instead, and Kaeso says which address works. When it may reach that address already, **Use http://host.docker.internal:1234** under the field fills it in and detects the settings.

#### On your own computer

A Kaeso that the Kaeso app or `kaeso up` installed reaches no server on your computer until you allow it. In the app, **Options** has the switch when you set Kaeso up, and its menu has it later ([on a Mac](desktop-app.md#manage-the-kaeso-on-this-mac), [on Windows and Linux](desktop-app-windows-linux.md#look-after-an-install-on-this-computer)). `kaeso up` asks at the first start; later, this command does it:

```bash
kaeso local servers on
```

It allows your computer's one address for custom providers and MCP servers and restarts the gateway. `kaeso local servers off` ends that, and `kaeso local servers` shows what is set ([local installs](../cli/local.md#reach-servers-on-your-computer)).

> [!WARNING]
> The admins of this Kaeso can then reach every server on your computer, also those that listen only on `127.0.0.1`.

With Docker Engine on Linux, a server that listens only on `127.0.0.1` stays out of reach. Have it listen on more, such as with `OLLAMA_HOST=0.0.0.0` for Ollama or **Serve on Local Network** in LM Studio. Other machines on your network can then reach it too, unless a firewall stops them. A rootless Docker leads to your computer only once [its own settings allow it](../cli/local.md#rootless-docker).

#### On a server

The server must listen on more than the loopback address. Docker Desktop knows the name `host.docker.internal`; on Linux, add it to the gateway in `compose.override.yaml`:

```yaml title="compose.override.yaml"
services:
  gateway:
    extra_hosts:
      - host.docker.internal:host-gateway
    environment:
      KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS: 172.17.0.1/32
```

The address belongs to a private network, so the install must allow it ([addresses Kaeso reaches](custom-providers.md#addresses-kaeso-reaches)). This command prints the address `host.docker.internal` has for the gateway:

```bash
docker run --rm --add-host host.docker.internal:host-gateway alpine getent hosts host.docker.internal
```

List that address with `/32` in `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`, then apply the change with `docker compose up -d --wait`.

## Next steps

- [Custom providers](custom-providers.md): Add the server as a provider, pick its format and add its models.
- [Models and aliases](models-and-aliases.md): Give the server's models prices and limits of your own.
- [Configuration](../self-hosting/configuration.md#custom-providers): Allow the private network the server runs in.

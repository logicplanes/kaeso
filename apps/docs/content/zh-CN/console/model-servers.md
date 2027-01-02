---
title: 自托管模型服务器
description: Kaeso 对 Ollama、vLLM、llama.cpp、LM Studio 等推理服务器的了解，以及如何访问网关所在机器上的服务器。
order: 19
---

把您自己的推理服务器（例如 Ollama、vLLM 或 llama.cpp）添加为[自定义服务商](custom-providers.md)。本页列出 Kaeso 了解的服务器及其端口和密钥，并说明如何访问运行在网关所在机器上的服务器。

## 服务器软件

Kaeso 知道下列推理服务器与其所用格式之间的差异。指定了**服务器**的自定义服务商会在每个请求中得到这些调整：

- `developer` 消息会作为 `system` 消息送达，因为模型的聊天模板通常只认识 `system`。Qwen 的模板会悄无声息地丢弃 `developer` 消息。
- 应用的输出上限以 `max_tokens` 发送，这些服务器都会读取它；Ollama 会忽略 `max_completion_tokens`。
- 终端用户的 ID 不会发送，Codex 的提示缓存键也不会发送，这些服务器不使用它们。
- 模型的思考内容，无论软件把它写在哪个字段，都能到达任何格式的应用：Claude Code 会把它显示为思考块，Kaeso 在后续轮次中也会以同一字段发回。
- 其他服务商为自家模型加密的推理不会发送，例如以 GPT 模型开始的 Codex 会话中 OpenAI 的推理；其可读摘要仍会发送。vLLM 会拒绝带有任何加密推理的请求，因此不会收到加密推理。
- 超出模型上下文的提示会以“提示过长”到达应用，因此 Claude Code 会压缩对话，[别名路由](../concepts/alias-routes.md)也可以回退到上下文更大的模型。Kaeso 认得 vLLM、SGLang、llama.cpp、LMDeploy 以及基于它们的服务器的这条消息。

| 服务器 | 识别依据 | 监听端口 | 说明 |
| --- | --- | --- | --- |
| [Docker Model Runner](https://docs.docker.com/ai/model-runner/) | 所有者 `docker` | `12434`，位于 `/engines` 下 | 基础 URL 需带 `/engines`，例如 `http://host.docker.internal:12434/engines`。 |
| [Jan](https://jan.ai) | 所有者 `llama.cpp`、`mlx` 或 `remote` | `1337` | 在 Jan 的设置中开启本地 API 服务器；除 `127.0.0.1` 外的任何地址都需要密钥。 |
| [KoboldCpp](https://github.com/LostRuins/koboldcpp) | 所有者 `koboldcpp` | `5001` | `--password` 设置密钥。 |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | `server: llama.cpp` 响应头，所有者 `llamacpp` | 自 v0.7.0 起为 `9931`，llamafile 中为 `8080` | `--host 0.0.0.0` 供其他机器访问，`--api-key` 设置密钥。思考默认开启。 |
| [LM Studio](https://lmstudio.ai) | 所有者 `organization_owner` | `1234` | 开启 **Serve on Local Network** 供其他机器访问，开启 **Require Authentication** 以使用密钥。 |
| [LMDeploy](https://github.com/InternLM/lmdeploy) | 所有者 `lmdeploy` | `23333` | `--api-keys` 设置密钥，`--reasoning-parser` 和 `--tool-call-parser` 开启思考和工具。 |
| [LocalAI](https://localai.io) | `/version` | `8080` | `LOCALAI_API_KEY` 设置密钥。 |
| [MLX LM](https://github.com/ml-explore/mlx-lm) | 无法识别 | `8080` | `mlx_lm.server` 只提供 Chat Completions。 |
| [NVIDIA NIM](https://developer.nvidia.com/nim) | 无法识别 | `8000` | 请手动选择。NVIDIA 托管的 API 是内置的 [NVIDIA](../concepts/supported-providers.md) 服务商。 |
| [Ollama](https://ollama.com) | `/api/version` | `11434` | `OLLAMA_HOST=0.0.0.0` 供其他机器访问。Ollama 不使用密钥，请选择**不使用密钥**。Kaeso 会拒绝 Ollama 忽略的 `logit_bias`。 |
| [SGLang](https://www.sglang.io) | 所有者 `sglang` | `30000` | `--api-key` 设置密钥，`--reasoning-parser` 和 `--tool-call-parser` 开启思考和工具。 |
| [TabbyAPI](https://github.com/theroyallab/tabbyAPI) | 所有者 `tabbyAPI` | `5000` | 除非设置了 `disable_auth`，否则需要 `api_tokens.yml` 中的密钥。 |
| [Text Generation Inference](https://huggingface.co/docs/text-generation-inference) | `/info` | `3000`，其镜像中为 `80` | 只提供 Chat Completions，不含思考内容。Kaeso 会拒绝它忽略的 `logit_bias`。Hugging Face 已不再开发它。 |
| [vLLM](https://vllm.ai) | 所有者 `vllm` | `8000` | `--api-key` 设置密钥，`--reasoning-parser` 开启思考，`--enable-auto-tool-choice --tool-call-parser <parser>` 开启工具。接受以 `video_url` 发送的视频。 |
| [Xinference](https://xinference.co) | 所有者 `xinference` | `9997` | 除非设置 `XINFERENCE_AUTH_ADVANCED=false`，否则需要密钥。 |

无法识别的服务器，或位于代理之后的服务器，可以在第一步或在**编辑**中选择其软件。选择其他软件只会改变 Kaeso 与服务器通信的方式，不会改变请求发往何处。

### 访问网关所在机器上的服务器

网关运行在容器中，在容器里 `localhost` 和 `127.0.0.1` 指的是容器本身。网关所在的电脑在容器里叫 `host.docker.internal`：

| 服务器 | 基础 URL |
| --- | --- |
| LM Studio | `http://host.docker.internal:1234` |
| Ollama | `http://host.docker.internal:11434` |

如果输入的是 `localhost`，Kaeso 会说明哪个地址可用。如果它已经可以访问该地址，点击输入框下方的**使用 http://host.docker.internal:1234** 即可填入并检测设置。

#### 在您自己的电脑上

由 Kaeso 应用或 `kaeso up` 安装的 Kaeso 在您允许之前无法访问这台电脑上的任何服务器。在应用中，设置 Kaeso 时可在**选项**中开启，之后可在其菜单中开启（[Mac](desktop-app.md#管理此-mac-上的-kaeso)、[Windows 和 Linux](desktop-app-windows-linux.md#管理此电脑上的部署)）。`kaeso up` 会在首次启动时询问；之后可使用此命令：

```bash
kaeso local servers on
```

它为自定义服务商和 MCP 服务器允许这台电脑的那一个地址，并重启网关。`kaeso local servers off` 取消允许，`kaeso local servers` 显示当前设置（[本地安装](../cli/local.md#访问您电脑上的服务器)）。

> [!WARNING]
> 此 Kaeso 的管理员届时可以访问您电脑上的所有服务器，包括仅监听 `127.0.0.1` 的服务器。

在使用 Docker Engine 的 Linux 上，仅监听 `127.0.0.1` 的服务器仍无法访问。请让它监听更多地址，例如为 Ollama 设置 `OLLAMA_HOST=0.0.0.0`，或在 LM Studio 中开启 **Serve on Local Network**。这样一来，您网络中的其他机器也能访问它，除非有防火墙阻止。rootless Docker 需要先[在其自身的设置中允许](../cli/local.md#rootless-docker)，才能通向您的电脑。

#### 在服务器上

该服务器必须监听回环地址以外的地址。Docker Desktop 认得 `host.docker.internal` 这个名称；在 Linux 上，请在 `compose.override.yaml` 中为网关添加它：

```yaml title="compose.override.yaml"
services:
  gateway:
    extra_hosts:
      - host.docker.internal:host-gateway
    environment:
      KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS: 172.17.0.1/32
```

该地址属于私有网络，因此安装必须允许它（[Kaeso 可访问的地址](custom-providers.md#kaeso-可访问的地址)）。下面的命令会输出 `host.docker.internal` 对网关而言的地址：

```bash
docker run --rm --add-host host.docker.internal:host-gateway alpine getent hosts host.docker.internal
```

把该地址加上 `/32` 填入 `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`，然后用 `docker compose up -d --wait` 应用更改。

## 下一步

- [自定义服务商](custom-providers.md)：把服务器添加为服务商，选择其格式并添加其模型。
- [模型和别名](models-and-aliases.md)：为服务器的模型设置您自己的价格和限制。
- [配置](../self-hosting/configuration.md#自定义服务商)：允许服务器所在的私有网络。

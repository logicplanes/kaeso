---
title: 支持的服务商
description: 查阅 Kaeso 调用的每个服务商，包括其 ID、调用格式、主机以及密钥的获取位置。
order: 2
---

Kaeso 内置了以下服务商，按名称排列。如何使用服务商以及它们之间的差异，见[服务商](providers.md)。每个服务商提供哪些 API，见[各服务商的 API](provider-apis.md)。关于部分服务商的其他须知事项，见[服务商补充说明](provider-notes.md)。组织还可以添加使用其中某种格式的自有服务器（[自定义服务商](../console/custom-providers.md)）。

## 各列说明

- **服务商。** 控制台显示的名称（链接到该服务商在 [KPMR](../kpmr/index.md) 中的模型和价格），后跟 ID。ID 用于在模型名称（如 `groq/llama-3.3-70b-versatile`）和[设置](../self-hosting/configuration.md#服务商设置)中指定服务商。
- **格式。** Kaeso 调用该服务商所用的 API 格式。服务商无法为其计数的聊天模型，由 Kaeso 估算计数，音频和视频除外（[服务商之间的差异](providers.md#服务商之间的差异)）。模型使用第一种格式，除非其**发送格式**指定了另一种（[模型的参数](../console/models-and-aliases.md#更改模型的参数)）。未指定时，Anthropic 应用的请求按原样发往 DeepSeek、Moonshot（K3 模型）、QwenCloud（Qwen 模型）、Baidu Qianfan、DeepInfra、OpenRouter、Hugging Face、Ollama Cloud、Tencent TokenHub、Fireworks AI、SambaNova、Vercel、Hetzner、DigitalOcean（Claude 模型）和 OrcaRouter（Claude 模型及其路由器）的 Messages API（[原生 Messages API](../development/kpp/anthropic-messages-providers.md#原生-messages-api)）。**Embeddings** 和 **Gemini Embeddings** 表示该服务商提供嵌入模型，可用于 `/v1/embeddings`。**Cohere Rerank**、**Jina Rerank** 和 **Voyage Rerank** 表示它提供重排序模型，可用于 `/v1/rerank`。**Token 计数**表示它可以为 `/v1/messages/count_tokens` 和 `/v1/responses/input_tokens` 计算 Token 数。决策通过每个服务商自己的决策 API 发送，[各服务商的 API](provider-apis.md) 列出了它们。
- **主机。** 服务商默认基础 URL 的主机，实例必须能够访问它。如果您[设置了基础 URL](../self-hosting/configuration.md#服务商设置)，则以该地址为准。
- **密钥。** 在哪里创建密钥，以及密钥的开头（[服务商密钥](../console/provider-keys.md)）。

## 服务商列表

| 服务商 | 格式 | 主机 | 密钥 |
| --- | --- | --- | --- |
| [Amazon Bedrock](https://kpmr.kaeso.app/zh-CN/providers/amazon-bedrock) `amazon-bedrock` | Chat Completions、Messages、Converse | `bedrock-runtime.us-east-1.amazonaws.com` | [console.aws.amazon.com](https://console.aws.amazon.com/bedrock/)，无固定前缀 |
| [Anthropic](https://kpmr.kaeso.app/zh-CN/providers/anthropic) `anthropic` | Messages、Token 计数 | `api.anthropic.com` | [platform.claude.com](https://platform.claude.com/settings/keys)，`sk-ant-` |
| [AssemblyAI](https://kpmr.kaeso.app/zh-CN/providers/assemblyai) `assemblyai` | AssemblyAI | `sync.assemblyai.com` | [www.assemblyai.com](https://www.assemblyai.com/dashboard/home)，无固定前缀 |
| [Azure](https://kpmr.kaeso.app/zh-CN/providers/azure) `azure` | Chat Completions、Responses、Embeddings | `{resource}.openai.azure.com` | [portal.azure.com](https://portal.azure.com/)，无固定前缀 |
| [Baidu Qianfan](https://kpmr.kaeso.app/zh-CN/providers/qianfan) `qianfan` | Chat Completions、Messages、Embeddings | `qianfan.baidubce.com` | [console.bce.baidu.com](https://console.bce.baidu.com/iam/#/iam/apikey/list)，无固定前缀 |
| [Baseten](https://kpmr.kaeso.app/zh-CN/providers/baseten) `baseten` | Chat Completions | `inference.baseten.co` | [app.baseten.co](https://app.baseten.co/settings/api_keys)，无固定前缀 |
| [Cartesia](https://kpmr.kaeso.app/zh-CN/providers/cartesia) `cartesia` | Cartesia | `api.cartesia.ai` | [play.cartesia.ai](https://play.cartesia.ai/keys)，`sk_car_` |
| [Cerebras](https://kpmr.kaeso.app/zh-CN/providers/cerebras) `cerebras` | Chat Completions | `api.cerebras.ai` | [cloud.cerebras.ai](https://cloud.cerebras.ai)，`csk-` |
| [Cloudflare AI Gateway](https://kpmr.kaeso.app/zh-CN/providers/cloudflare-ai-gateway) `cloudflare-ai-gateway` | Chat Completions、Responses、Messages、Embeddings | `api.cloudflare.com` | [dash.cloudflare.com](https://dash.cloudflare.com/profile/api-tokens)，无固定前缀 |
| [Cohere](https://kpmr.kaeso.app/zh-CN/providers/cohere) `cohere` | Chat Completions、Embeddings、Cohere Rerank | `api.cohere.ai` | [dashboard.cohere.com](https://dashboard.cohere.com/api-keys)，无固定前缀 |
| [Deepgram](https://kpmr.kaeso.app/zh-CN/providers/deepgram) `deepgram` | Deepgram | `api.deepgram.com` | [console.deepgram.com](https://console.deepgram.com)，无固定前缀 |
| [DeepInfra](https://kpmr.kaeso.app/zh-CN/providers/deepinfra) `deepinfra` | Chat Completions、Messages、Embeddings | `api.deepinfra.com` | [deepinfra.com](https://deepinfra.com/dash/keys)，无固定前缀 |
| [DeepSeek](https://kpmr.kaeso.app/zh-CN/providers/deepseek) `deepseek` | Chat Completions、Messages | `api.deepseek.com` | [platform.deepseek.com](https://platform.deepseek.com/api_keys)，`sk-` |
| [DigitalOcean](https://kpmr.kaeso.app/zh-CN/providers/digitalocean) `digitalocean` | Chat Completions、Responses、Messages、Embeddings | `inference.do-ai.run` | [cloud.digitalocean.com](https://cloud.digitalocean.com/model-studio/manage-keys)，`doo_v1_` |
| [ElevenLabs](https://kpmr.kaeso.app/zh-CN/providers/elevenlabs) `elevenlabs` | ElevenLabs | `api.elevenlabs.io` | [elevenlabs.io](https://elevenlabs.io/app/settings/api-keys)，`sk_` |
| [fal](https://kpmr.kaeso.app/zh-CN/providers/fal) `fal` | fal | `queue.fal.run` | [fal.ai](https://fal.ai/dashboard/keys)，无固定前缀 |
| [Fireworks AI](https://kpmr.kaeso.app/zh-CN/providers/fireworks-ai) `fireworks-ai` | Chat Completions、Messages、Embeddings | `api.fireworks.ai` | [app.fireworks.ai](https://app.fireworks.ai/settings/users/api-keys)，`fw_` |
| [Gemini Enterprise Agent Platform](https://kpmr.kaeso.app/zh-CN/providers/gemini-agent-platform) `gemini-agent-platform` | Gemini API、Messages、Chat Completions、Token 计数 | `aiplatform.googleapis.com` | [console.cloud.google.com](https://console.cloud.google.com/agent-platform/studio/settings/api-keys)，无固定前缀 |
| [Google AI Studio](https://kpmr.kaeso.app/zh-CN/providers/google) `google` | Gemini API、Gemini Embeddings、Token 计数 | `generativelanguage.googleapis.com` | [aistudio.google.com](https://aistudio.google.com/apikey)，无固定前缀 |
| [Groq](https://kpmr.kaeso.app/zh-CN/providers/groq) `groq` | Chat Completions | `api.groq.com` | [console.groq.com](https://console.groq.com/keys)，`gsk_` |
| [Hetzner](https://kpmr.kaeso.app/zh-CN/providers/hetzner) `hetzner` | Chat Completions、Responses、Messages、Embeddings、Token 计数 | `inference.hetzner.com` | [console.hetzner.com](https://console.hetzner.com/create/inference-token)，`hit_` |
| [Hugging Face](https://kpmr.kaeso.app/zh-CN/providers/huggingface) `huggingface` | Chat Completions、Messages | `router.huggingface.co` | [huggingface.co](https://huggingface.co/settings/tokens)，`hf_` |
| [IONOS AI Model Hub](https://kpmr.kaeso.app/zh-CN/providers/ionos) `ionos` | Chat Completions、Embeddings | `openai.inference.de-txl.ionos.com` | [dcd.ionos.com](https://dcd.ionos.com)，无固定前缀 |
| [Jina AI](https://kpmr.kaeso.app/zh-CN/providers/jina) `jina` | Embeddings、Jina Rerank | `api.jina.ai` | [jina.ai](https://jina.ai/api-dashboard/key-manager)，`jina_` |
| [MiniMax](https://kpmr.kaeso.app/zh-CN/providers/minimax) `minimax` | Messages | `api.minimax.io` | [platform.minimax.io](https://platform.minimax.io/user-center/basic-information/interface-key)，`sk-api-` |
| [Mistral](https://kpmr.kaeso.app/zh-CN/providers/mistral) `mistral` | Chat Completions、Embeddings | `api.mistral.ai` | [console.mistral.ai](https://console.mistral.ai/api-keys)，无固定前缀 |
| [Moonshot](https://kpmr.kaeso.app/zh-CN/providers/moonshotai) `moonshotai` | Chat Completions、Messages | `api.moonshot.ai` | [platform.kimi.ai](https://platform.kimi.ai/console/api-keys)，`sk-` |
| [Nebius Token Factory](https://kpmr.kaeso.app/zh-CN/providers/nebius) `nebius` | Chat Completions、Embeddings | `api.tokenfactory.nebius.com` | [tokenfactory.nebius.com](https://tokenfactory.nebius.com/project/api-keys)，无固定前缀 |
| [Novita AI](https://kpmr.kaeso.app/zh-CN/providers/novita-ai) `novita-ai` | Chat Completions、Embeddings | `api.novita.ai` | [novita.ai](https://novita.ai/settings/key-management)，`sk_` |
| [NVIDIA](https://kpmr.kaeso.app/zh-CN/providers/nvidia) `nvidia` | Chat Completions、Embeddings | `integrate.api.nvidia.com` | [build.nvidia.com](https://build.nvidia.com/settings/api-keys)，`nvapi-` |
| [Ollama Cloud](https://kpmr.kaeso.app/zh-CN/providers/ollama-cloud) `ollama-cloud` | Chat Completions、Messages | `ollama.com` | [ollama.com](https://ollama.com/settings/keys)，无固定前缀 |
| [OpenAI](https://kpmr.kaeso.app/zh-CN/providers/openai) `openai` | Responses、Chat Completions、Embeddings、Token 计数 | `api.openai.com` | [platform.openai.com](https://platform.openai.com/api-keys)，`sk-` |
| [OpenRouter](https://kpmr.kaeso.app/zh-CN/providers/openrouter) `openrouter` | Chat Completions、Messages、Embeddings | `openrouter.ai` | [openrouter.ai](https://openrouter.ai/settings/keys)，`sk-or-v1-` |
| [OrcaRouter](https://kpmr.kaeso.app/zh-CN/providers/orcarouter) `orcarouter` | Chat Completions、Responses、Messages、Embeddings | `api.orcarouter.ai` | [www.orcarouter.ai](https://www.orcarouter.ai/console)，`sk-orca-` |
| [OVHcloud AI Endpoints](https://kpmr.kaeso.app/zh-CN/providers/ovhcloud) `ovhcloud` | Chat Completions、Embeddings | `oai.endpoints.kepler.ai.cloud.ovh.net` | [www.ovh.com](https://www.ovh.com/manager/#/public-cloud/)，无固定前缀 |
| [Perplexity](https://kpmr.kaeso.app/zh-CN/providers/perplexity) `perplexity` | Chat Completions | `api.perplexity.ai` | [console.perplexity.ai](https://console.perplexity.ai/project/keys)，`pplx-` |
| [QwenCloud](https://kpmr.kaeso.app/zh-CN/providers/alibaba) `alibaba` | Chat Completions、Messages、Embeddings | `ap-southeast-1.maas.qwencloudapi.com` | [home.qwencloud.com](https://home.qwencloud.com/api-keys)，`sk-` |
| [Replicate](https://kpmr.kaeso.app/zh-CN/providers/replicate) `replicate` | Replicate | `api.replicate.com` | [replicate.com](https://replicate.com/account/api-tokens)，`r8_` |
| [SambaNova](https://kpmr.kaeso.app/zh-CN/providers/sambanova) `sambanova` | Chat Completions、Messages、Token 计数 | `api.sambanova.ai` | [cloud.sambanova.ai](https://cloud.sambanova.ai/apis)，无固定前缀 |
| [Scaleway](https://kpmr.kaeso.app/zh-CN/providers/scaleway) `scaleway` | Chat Completions、Embeddings | `api.scaleway.ai` | [console.scaleway.com](https://console.scaleway.com/iam/api-keys)，无固定前缀 |
| [SiliconFlow](https://kpmr.kaeso.app/zh-CN/providers/siliconflow) `siliconflow` | Chat Completions、Embeddings | `api.siliconflow.com` | [cloud.siliconflow.com](https://cloud.siliconflow.com/account/ak)，`sk-` |
| [SpaceX](https://kpmr.kaeso.app/zh-CN/providers/xai) `xai` | Responses、Chat Completions | `api.x.ai` | [console.x.ai](https://console.x.ai/team/default/api-keys)，`xai-` |
| [Standard Compute](https://kpmr.kaeso.app/zh-CN/providers/standardcompute) `standardcompute` | Chat Completions | `api.stdcmpt.com` | [standardcompute.com](https://standardcompute.com/dashboard/api-keys)，无固定前缀 |
| [StepFun](https://kpmr.kaeso.app/zh-CN/providers/stepfun-ai) `stepfun-ai` | Chat Completions | `api.stepfun.ai` | [platform.stepfun.ai](https://platform.stepfun.ai/interface-key)，无固定前缀 |
| [Tencent TokenHub](https://kpmr.kaeso.app/zh-CN/providers/tencent-tokenhub) `tencent-tokenhub` | Chat Completions、Messages、Embeddings | `tokenhub.tencentmaas.com` | [console.cloud.tencent.com](https://console.cloud.tencent.com/tokenhub/apikey)，无固定前缀 |
| [Together AI](https://kpmr.kaeso.app/zh-CN/providers/togetherai) `togetherai` | Chat Completions、Embeddings | `api.together.ai` | [api.together.ai](https://api.together.ai/settings/projects/~current/api-keys)，`tgp_v1_` |
| [TypeSafe](https://kpmr.kaeso.app/zh-CN/providers/typesafe) `typesafe` | System One | `api.typesafe.ai` | [console.typesafe.ai](https://console.typesafe.ai/keys)，无固定前缀 |
| [Upstage](https://kpmr.kaeso.app/zh-CN/providers/upstage) `upstage` | Chat Completions、Embeddings | `api.upstage.ai` | [console.upstage.ai](https://console.upstage.ai/api-keys)，无固定前缀 |
| [Venice](https://kpmr.kaeso.app/zh-CN/providers/venice) `venice` | Chat Completions、Embeddings | `api.venice.ai` | [venice.ai](https://venice.ai/settings/api)，无固定前缀 |
| [Vercel](https://kpmr.kaeso.app/zh-CN/providers/vercel) `vercel` | Chat Completions、Responses、Messages、Embeddings | `ai-gateway.vercel.sh` | [vercel.com](https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys)，`vck_` |
| [Volcengine Ark](https://kpmr.kaeso.app/zh-CN/providers/volcengine) `volcengine` | Chat Completions | `ark.cn-beijing.volces.com` | [ark.volcengine.com](https://ark.volcengine.com/region:cn-beijing/apiKey)，无固定前缀 |
| [Voyage AI](https://kpmr.kaeso.app/zh-CN/providers/voyage) `voyage` | Embeddings、Voyage Rerank | `ai.mongodb.com` | [www.mongodb.com](https://www.mongodb.com/docs/voyageai/management/api-keys/)，无固定前缀 |
| [Z.ai](https://kpmr.kaeso.app/zh-CN/providers/zai) `zai` | Messages | `api.z.ai` | [z.ai](https://z.ai/manage-apikey/apikey-list)，无固定前缀 |

## 商标

所有商标和标志均归其各自所有者所有。Kaeso 是一个独立项目，与这些服务商及其所提供模型的开发公司均无关联，也未获得其认可或赞助。

控制台以文字列出每个服务商的名称，并在许多名称旁以小底块显示其标志，仅用于说明密钥、模型或请求属于谁的服务。每个标志都是其所有者自己的文件，未作改动。Kaeso 未显示标志时，底块中是 Kaeso 自己的图标。Docker 要求其标志周围留出的空间超过列表所能提供的空间，因此列表中的 Docker Model Runner 显示服务商图标。在关于单个模型的行中，底块代表开发该模型的公司：Amazon Bedrock 上的 GPT 模型即 Amazon Bedrock 上的 OpenAI 模型。

OVHcloud 的名称和标志归 OVH SAS 所有。它们不在 Kaeso 的许可证范围内，只能作为未经修改的 Kaeso 副本的一部分原样再分发。

[NOTICE.md](https://github.com/logicplanes/kaeso/blob/dev/NOTICE.md#the-marks-kaeso-shows) 列出了每个标志及其所有者和来源。如果其中有您的标志，而您不希望它显示在这里，请[写信至 mail@logicplanes.com](https://github.com/logicplanes/kaeso/blob/dev/NOTICE.md#if-a-mark-is-yours)，我们会将其移除。

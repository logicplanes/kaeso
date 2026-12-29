---
title: Supported providers
description: Look up every provider Kaeso calls, with its id, formats, host and where its keys come from.
order: 2
---

Kaeso has the providers below built in, listed by name. [Providers](providers.md) explains how to use one and what differs between them, [APIs by provider](provider-apis.md) shows which APIs each one serves, and [provider notes](provider-notes.md) has what else to know about some of them. An organization can also add a server of its own that speaks one of these formats ([custom providers](../console/custom-providers.md)).

## Columns

- **Provider.** The name the console shows, linked to the provider's models and prices in [KPMR](../kpmr/index.md), then the id. The id names the provider in model names, such as `groq/llama-3.3-70b-versatile`, and in [settings](../self-hosting/configuration.md#provider-settings).
- **Formats.** The API formats Kaeso calls the provider with. For a chat model its provider can't count, Kaeso estimates the count, apart from audio and video ([what differs between providers](providers.md#what-differs-between-providers)). A model uses the first one unless its **Sends as** value names another ([a model's values](../console/models-and-aliases.md#change-a-models-values)). Without one, an Anthropic app's request goes as it came, untranslated, to the Messages API of DeepSeek, Moonshot (K3 models), QwenCloud (Qwen models), Baidu Qianfan, DeepInfra, OpenRouter, Hugging Face, Ollama Cloud, Tencent TokenHub, Fireworks AI, SambaNova, Vercel, Hetzner, DigitalOcean (Claude models) and OrcaRouter (Claude models and its routers) ([native Messages APIs](../development/kpp/anthropic-messages-providers.md#native-messages-apis)). **Embeddings** and **Gemini Embeddings** mean the provider has embeddings models, which serve `/v1/embeddings`. **Cohere Rerank**, **Jina Rerank** and **Voyage Rerank** mean it has rerank models, which serve `/v1/rerank`. **Token counts** means it counts tokens for `/v1/messages/count_tokens` and `/v1/responses/input_tokens`. Decisions go through each provider's own decisions API, which [APIs by provider](provider-apis.md) lists.
- **Host.** The host of the provider's default base URL, which the install must reach. A [base URL you set](../self-hosting/configuration.md#provider-settings) replaces it.
- **Key.** Where you create a key, and how the key starts ([provider keys](../console/provider-keys.md)).

## Providers

| Provider | Formats | Host | Key |
| --- | --- | --- | --- |
| [Amazon Bedrock](https://kpmr.kaeso.app/providers/amazon-bedrock) `amazon-bedrock` | Chat Completions, Messages, Converse | `bedrock-runtime.us-east-1.amazonaws.com` | [console.aws.amazon.com](https://console.aws.amazon.com/bedrock/), no fixed prefix |
| [Anthropic](https://kpmr.kaeso.app/providers/anthropic) `anthropic` | Messages, token counts | `api.anthropic.com` | [platform.claude.com](https://platform.claude.com/settings/keys), `sk-ant-` |
| [AssemblyAI](https://kpmr.kaeso.app/providers/assemblyai) `assemblyai` | AssemblyAI | `sync.assemblyai.com` | [www.assemblyai.com](https://www.assemblyai.com/dashboard/home), no fixed prefix |
| [Azure](https://kpmr.kaeso.app/providers/azure) `azure` | Chat Completions, Responses, Embeddings | `{resource}.openai.azure.com` | [portal.azure.com](https://portal.azure.com/), no fixed prefix |
| [Baidu Qianfan](https://kpmr.kaeso.app/providers/qianfan) `qianfan` | Chat Completions, Messages, Embeddings | `qianfan.baidubce.com` | [console.bce.baidu.com](https://console.bce.baidu.com/iam/#/iam/apikey/list), no fixed prefix |
| [Baseten](https://kpmr.kaeso.app/providers/baseten) `baseten` | Chat Completions | `inference.baseten.co` | [app.baseten.co](https://app.baseten.co/settings/api_keys), no fixed prefix |
| [Cartesia](https://kpmr.kaeso.app/providers/cartesia) `cartesia` | Cartesia | `api.cartesia.ai` | [play.cartesia.ai](https://play.cartesia.ai/keys), `sk_car_` |
| [Cerebras](https://kpmr.kaeso.app/providers/cerebras) `cerebras` | Chat Completions | `api.cerebras.ai` | [cloud.cerebras.ai](https://cloud.cerebras.ai), `csk-` |
| [Cloudflare AI Gateway](https://kpmr.kaeso.app/providers/cloudflare-ai-gateway) `cloudflare-ai-gateway` | Chat Completions, Responses, Messages, Embeddings | `api.cloudflare.com` | [dash.cloudflare.com](https://dash.cloudflare.com/profile/api-tokens), no fixed prefix |
| [Cohere](https://kpmr.kaeso.app/providers/cohere) `cohere` | Chat Completions, Embeddings, Cohere Rerank | `api.cohere.ai` | [dashboard.cohere.com](https://dashboard.cohere.com/api-keys), no fixed prefix |
| [Deepgram](https://kpmr.kaeso.app/providers/deepgram) `deepgram` | Deepgram | `api.deepgram.com` | [console.deepgram.com](https://console.deepgram.com), no fixed prefix |
| [DeepInfra](https://kpmr.kaeso.app/providers/deepinfra) `deepinfra` | Chat Completions, Messages, Embeddings | `api.deepinfra.com` | [deepinfra.com](https://deepinfra.com/dash/keys), no fixed prefix |
| [DeepSeek](https://kpmr.kaeso.app/providers/deepseek) `deepseek` | Chat Completions, Messages | `api.deepseek.com` | [platform.deepseek.com](https://platform.deepseek.com/api_keys), `sk-` |
| [DigitalOcean](https://kpmr.kaeso.app/providers/digitalocean) `digitalocean` | Chat Completions, Responses, Messages, Embeddings | `inference.do-ai.run` | [cloud.digitalocean.com](https://cloud.digitalocean.com/model-studio/manage-keys), `doo_v1_` |
| [ElevenLabs](https://kpmr.kaeso.app/providers/elevenlabs) `elevenlabs` | ElevenLabs | `api.elevenlabs.io` | [elevenlabs.io](https://elevenlabs.io/app/settings/api-keys), `sk_` |
| [fal](https://kpmr.kaeso.app/providers/fal) `fal` | fal | `queue.fal.run` | [fal.ai](https://fal.ai/dashboard/keys), no fixed prefix |
| [Fireworks AI](https://kpmr.kaeso.app/providers/fireworks-ai) `fireworks-ai` | Chat Completions, Messages, Embeddings | `api.fireworks.ai` | [app.fireworks.ai](https://app.fireworks.ai/settings/users/api-keys), `fw_` |
| [Gemini Enterprise Agent Platform](https://kpmr.kaeso.app/providers/gemini-agent-platform) `gemini-agent-platform` | Gemini API, Messages, Chat Completions, token counts | `aiplatform.googleapis.com` | [console.cloud.google.com](https://console.cloud.google.com/agent-platform/studio/settings/api-keys), no fixed prefix |
| [Google AI Studio](https://kpmr.kaeso.app/providers/google) `google` | Gemini API, Gemini Embeddings, token counts | `generativelanguage.googleapis.com` | [aistudio.google.com](https://aistudio.google.com/apikey), no fixed prefix |
| [Groq](https://kpmr.kaeso.app/providers/groq) `groq` | Chat Completions | `api.groq.com` | [console.groq.com](https://console.groq.com/keys), `gsk_` |
| [Hetzner](https://kpmr.kaeso.app/providers/hetzner) `hetzner` | Chat Completions, Responses, Messages, Embeddings, token counts | `inference.hetzner.com` | [console.hetzner.com](https://console.hetzner.com/create/inference-token), `hit_` |
| [Hugging Face](https://kpmr.kaeso.app/providers/huggingface) `huggingface` | Chat Completions, Messages | `router.huggingface.co` | [huggingface.co](https://huggingface.co/settings/tokens), `hf_` |
| [IONOS AI Model Hub](https://kpmr.kaeso.app/providers/ionos) `ionos` | Chat Completions, Embeddings | `openai.inference.de-txl.ionos.com` | [dcd.ionos.com](https://dcd.ionos.com), no fixed prefix |
| [Jina AI](https://kpmr.kaeso.app/providers/jina) `jina` | Embeddings, Jina Rerank | `api.jina.ai` | [jina.ai](https://jina.ai/api-dashboard/key-manager), `jina_` |
| [MiniMax](https://kpmr.kaeso.app/providers/minimax) `minimax` | Messages | `api.minimax.io` | [platform.minimax.io](https://platform.minimax.io/user-center/basic-information/interface-key), `sk-api-` |
| [Mistral](https://kpmr.kaeso.app/providers/mistral) `mistral` | Chat Completions, Embeddings | `api.mistral.ai` | [console.mistral.ai](https://console.mistral.ai/api-keys), no fixed prefix |
| [Moonshot](https://kpmr.kaeso.app/providers/moonshotai) `moonshotai` | Chat Completions, Messages | `api.moonshot.ai` | [platform.kimi.ai](https://platform.kimi.ai/console/api-keys), `sk-` |
| [Nebius Token Factory](https://kpmr.kaeso.app/providers/nebius) `nebius` | Chat Completions, Embeddings | `api.tokenfactory.nebius.com` | [tokenfactory.nebius.com](https://tokenfactory.nebius.com/project/api-keys), no fixed prefix |
| [Novita AI](https://kpmr.kaeso.app/providers/novita-ai) `novita-ai` | Chat Completions, Embeddings | `api.novita.ai` | [novita.ai](https://novita.ai/settings/key-management), `sk_` |
| [NVIDIA](https://kpmr.kaeso.app/providers/nvidia) `nvidia` | Chat Completions, Embeddings | `integrate.api.nvidia.com` | [build.nvidia.com](https://build.nvidia.com/settings/api-keys), `nvapi-` |
| [Ollama Cloud](https://kpmr.kaeso.app/providers/ollama-cloud) `ollama-cloud` | Chat Completions, Messages | `ollama.com` | [ollama.com](https://ollama.com/settings/keys), no fixed prefix |
| [OpenAI](https://kpmr.kaeso.app/providers/openai) `openai` | Responses, Chat Completions, Embeddings, token counts | `api.openai.com` | [platform.openai.com](https://platform.openai.com/api-keys), `sk-` |
| [OpenRouter](https://kpmr.kaeso.app/providers/openrouter) `openrouter` | Chat Completions, Messages, Embeddings | `openrouter.ai` | [openrouter.ai](https://openrouter.ai/settings/keys), `sk-or-v1-` |
| [OrcaRouter](https://kpmr.kaeso.app/providers/orcarouter) `orcarouter` | Chat Completions, Responses, Messages, Embeddings | `api.orcarouter.ai` | [www.orcarouter.ai](https://www.orcarouter.ai/console), `sk-orca-` |
| [OVHcloud AI Endpoints](https://kpmr.kaeso.app/providers/ovhcloud) `ovhcloud` | Chat Completions, Embeddings | `oai.endpoints.kepler.ai.cloud.ovh.net` | [www.ovh.com](https://www.ovh.com/manager/#/public-cloud/), no fixed prefix |
| [Perplexity](https://kpmr.kaeso.app/providers/perplexity) `perplexity` | Chat Completions | `api.perplexity.ai` | [console.perplexity.ai](https://console.perplexity.ai/project/keys), `pplx-` |
| [QwenCloud](https://kpmr.kaeso.app/providers/alibaba) `alibaba` | Chat Completions, Messages, Embeddings | `ap-southeast-1.maas.qwencloudapi.com` | [home.qwencloud.com](https://home.qwencloud.com/api-keys), `sk-` |
| [Replicate](https://kpmr.kaeso.app/providers/replicate) `replicate` | Replicate | `api.replicate.com` | [replicate.com](https://replicate.com/account/api-tokens), `r8_` |
| [SambaNova](https://kpmr.kaeso.app/providers/sambanova) `sambanova` | Chat Completions, Messages, token counts | `api.sambanova.ai` | [cloud.sambanova.ai](https://cloud.sambanova.ai/apis), no fixed prefix |
| [Scaleway](https://kpmr.kaeso.app/providers/scaleway) `scaleway` | Chat Completions, Embeddings | `api.scaleway.ai` | [console.scaleway.com](https://console.scaleway.com/iam/api-keys), no fixed prefix |
| [SiliconFlow](https://kpmr.kaeso.app/providers/siliconflow) `siliconflow` | Chat Completions, Embeddings | `api.siliconflow.com` | [cloud.siliconflow.com](https://cloud.siliconflow.com/account/ak), `sk-` |
| [SpaceX](https://kpmr.kaeso.app/providers/xai) `xai` | Responses, Chat Completions | `api.x.ai` | [console.x.ai](https://console.x.ai/team/default/api-keys), `xai-` |
| [Standard Compute](https://kpmr.kaeso.app/providers/standardcompute) `standardcompute` | Chat Completions | `api.stdcmpt.com` | [standardcompute.com](https://standardcompute.com/dashboard/api-keys), no fixed prefix |
| [StepFun](https://kpmr.kaeso.app/providers/stepfun-ai) `stepfun-ai` | Chat Completions | `api.stepfun.ai` | [platform.stepfun.ai](https://platform.stepfun.ai/interface-key), no fixed prefix |
| [Tencent TokenHub](https://kpmr.kaeso.app/providers/tencent-tokenhub) `tencent-tokenhub` | Chat Completions, Messages, Embeddings | `tokenhub.tencentmaas.com` | [console.cloud.tencent.com](https://console.cloud.tencent.com/tokenhub/apikey), no fixed prefix |
| [Together AI](https://kpmr.kaeso.app/providers/togetherai) `togetherai` | Chat Completions, Embeddings | `api.together.ai` | [api.together.ai](https://api.together.ai/settings/projects/~current/api-keys), `tgp_v1_` |
| [TypeSafe](https://kpmr.kaeso.app/providers/typesafe) `typesafe` | System One | `api.typesafe.ai` | [console.typesafe.ai](https://console.typesafe.ai/keys), no fixed prefix |
| [Upstage](https://kpmr.kaeso.app/providers/upstage) `upstage` | Chat Completions, Embeddings | `api.upstage.ai` | [console.upstage.ai](https://console.upstage.ai/api-keys), no fixed prefix |
| [Venice](https://kpmr.kaeso.app/providers/venice) `venice` | Chat Completions, Embeddings | `api.venice.ai` | [venice.ai](https://venice.ai/settings/api), no fixed prefix |
| [Vercel](https://kpmr.kaeso.app/providers/vercel) `vercel` | Chat Completions, Responses, Messages, Embeddings | `ai-gateway.vercel.sh` | [vercel.com](https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys), `vck_` |
| [Volcengine Ark](https://kpmr.kaeso.app/providers/volcengine) `volcengine` | Chat Completions | `ark.cn-beijing.volces.com` | [ark.volcengine.com](https://ark.volcengine.com/region:cn-beijing/apiKey), no fixed prefix |
| [Voyage AI](https://kpmr.kaeso.app/providers/voyage) `voyage` | Embeddings, Voyage Rerank | `ai.mongodb.com` | [www.mongodb.com](https://www.mongodb.com/docs/voyageai/management/api-keys/), no fixed prefix |
| [Z.ai](https://kpmr.kaeso.app/providers/zai) `zai` | Messages | `api.z.ai` | [z.ai](https://z.ai/manage-apikey/apikey-list), no fixed prefix |

## Trademarks

All trademarks and logos belong to their owners. Kaeso is an independent project, not affiliated with, endorsed or sponsored by any of these providers or by the companies whose models they serve.

The console names every provider in words, and shows the logo of many of them as a small tile beside the name, only to say whose service a key, a model or a request belongs to. Each logo is its owner's own file, unchanged. Where Kaeso shows none, the tile has an icon of Kaeso's own. Docker asks for more room around its symbol than a list has, so lists show the provider icon for Docker Model Runner. In a row about one model, the tile stands for the company that made the model: a GPT model on Amazon Bedrock is an OpenAI model on Amazon Bedrock.

The OVHcloud name and logo belong to OVH SAS. They are not covered by Kaeso's license and may only be passed on unchanged as part of unmodified copies of Kaeso.

[NOTICE.md](https://github.com/logicplanes/kaeso/blob/dev/NOTICE.md#the-marks-kaeso-shows) lists every logo with its owner and its source. If one is yours and you don't want it shown here, [write to mail@logicplanes.com](https://github.com/logicplanes/kaeso/blob/dev/NOTICE.md#if-a-mark-is-yours): it is taken out.

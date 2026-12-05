---
title: Supported providers
description: Look up every provider Kaeso calls, with its id, formats, host and where its keys come from.
order: 2
---

Kaeso has the providers below built in, listed by name. [Providers](providers.md) explains how to use one and what differs between them, [APIs by provider](provider-apis.md) shows which APIs each one serves, and [provider notes](provider-notes.md) has what else to know about some of them. An organization can also add a server of its own that speaks one of these formats ([custom providers](../console/custom-providers.md)).

## Columns

- **Provider.** The name the console shows, then the id. The id names the provider in model names, such as `groq/llama-3.3-70b-versatile`, and in [settings](../self-hosting/configuration.md#provider-settings).
- **Formats.** The API formats Kaeso calls the provider with. For a chat model its provider can't count, Kaeso estimates the count, apart from audio and video ([what differs between providers](providers.md#what-differs-between-providers)). A model uses the first one unless its **Sends as** value names another ([a model's values](../console/models-and-aliases.md#change-a-models-values)). Without one, an Anthropic app's request goes as it came, untranslated, to the Messages API of DeepSeek, Moonshot (K3 models), QwenCloud (Qwen models), Baidu Qianfan, DeepInfra, OpenRouter, Hugging Face, Ollama Cloud, Tencent TokenHub, Fireworks AI, SambaNova and Vercel ([native Messages APIs](../development/kpp/anthropic-messages-providers.md#native-messages-apis)). **Embeddings** and **Gemini Embeddings** mean the provider has embeddings models, which serve `/v1/embeddings`. **Cohere Rerank**, **Jina Rerank** and **Voyage Rerank** mean it has rerank models, which serve `/v1/rerank`. **Token counts** means it counts tokens for `/v1/messages/count_tokens` and `/v1/responses/input_tokens`. Decisions go through each provider's own decisions API, which [APIs by provider](provider-apis.md) lists.
- **Host.** The host of the provider's default base URL, which the install must reach. A [base URL you set](../self-hosting/configuration.md#provider-settings) replaces it.
- **Key.** Where you create a key, and how the key starts ([provider keys](../console/provider-keys.md)).

## Providers

| Provider | Formats | Host | Key |
| --- | --- | --- | --- |
| Amazon Bedrock `amazon-bedrock` | Chat Completions, Messages, Converse | `bedrock-runtime.us-east-1.amazonaws.com` | [console.aws.amazon.com](https://console.aws.amazon.com/bedrock/), no fixed prefix |
| Anthropic `anthropic` | Messages, token counts | `api.anthropic.com` | [platform.claude.com](https://platform.claude.com/settings/keys), `sk-ant-` |
| AssemblyAI `assemblyai` | AssemblyAI | `sync.assemblyai.com` | [www.assemblyai.com](https://www.assemblyai.com/dashboard/home), no fixed prefix |
| Azure `azure` | Chat Completions, Responses, Embeddings | `{resource}.openai.azure.com` | [portal.azure.com](https://portal.azure.com/), no fixed prefix |
| Baidu Qianfan `qianfan` | Chat Completions, Messages, Embeddings | `qianfan.baidubce.com` | [console.bce.baidu.com](https://console.bce.baidu.com/iam/#/iam/apikey/list), no fixed prefix |
| Baseten `baseten` | Chat Completions | `inference.baseten.co` | [app.baseten.co](https://app.baseten.co/settings/api_keys), no fixed prefix |
| Cartesia `cartesia` | Cartesia | `api.cartesia.ai` | [play.cartesia.ai](https://play.cartesia.ai/keys), `sk_car_` |
| Cerebras `cerebras` | Chat Completions | `api.cerebras.ai` | [cloud.cerebras.ai](https://cloud.cerebras.ai), `csk-` |
| Cloudflare AI Gateway `cloudflare-ai-gateway` | Chat Completions, Responses, Messages, Embeddings | `api.cloudflare.com` | [dash.cloudflare.com](https://dash.cloudflare.com/profile/api-tokens), no fixed prefix |
| Cohere `cohere` | Chat Completions, Embeddings, Cohere Rerank | `api.cohere.ai` | [dashboard.cohere.com](https://dashboard.cohere.com/api-keys), no fixed prefix |
| Deepgram `deepgram` | Deepgram | `api.deepgram.com` | [console.deepgram.com](https://console.deepgram.com), no fixed prefix |
| DeepInfra `deepinfra` | Chat Completions, Messages, Embeddings | `api.deepinfra.com` | [deepinfra.com](https://deepinfra.com/dash/keys), no fixed prefix |
| DeepSeek `deepseek` | Chat Completions, Messages | `api.deepseek.com` | [platform.deepseek.com](https://platform.deepseek.com/api_keys), `sk-` |
| ElevenLabs `elevenlabs` | ElevenLabs | `api.elevenlabs.io` | [elevenlabs.io](https://elevenlabs.io/app/settings/api-keys), `sk_` |
| fal `fal` | fal | `queue.fal.run` | [fal.ai](https://fal.ai/dashboard/keys), no fixed prefix |
| Fireworks AI `fireworks-ai` | Chat Completions, Messages, Embeddings | `api.fireworks.ai` | [app.fireworks.ai](https://app.fireworks.ai/settings/users/api-keys), `fw_` |
| Gemini Enterprise Agent Platform `gemini-agent-platform` | Gemini API, Messages, Chat Completions, token counts | `aiplatform.googleapis.com` | [console.cloud.google.com](https://console.cloud.google.com/agent-platform/studio/settings/api-keys), no fixed prefix |
| Google AI Studio `google` | Gemini API, Gemini Embeddings, token counts | `generativelanguage.googleapis.com` | [aistudio.google.com](https://aistudio.google.com/apikey), no fixed prefix |
| Groq `groq` | Chat Completions | `api.groq.com` | [console.groq.com](https://console.groq.com/keys), `gsk_` |
| Hugging Face `huggingface` | Chat Completions, Messages | `router.huggingface.co` | [huggingface.co](https://huggingface.co/settings/tokens), `hf_` |
| IONOS AI Model Hub `ionos` | Chat Completions, Embeddings | `openai.inference.de-txl.ionos.com` | [dcd.ionos.com](https://dcd.ionos.com), no fixed prefix |
| Jina AI `jina` | Embeddings, Jina Rerank | `api.jina.ai` | [jina.ai](https://jina.ai/api-dashboard/key-manager), `jina_` |
| MiniMax `minimax` | Messages | `api.minimax.io` | [platform.minimax.io](https://platform.minimax.io/user-center/basic-information/interface-key), `sk-api-` |
| Mistral `mistral` | Chat Completions, Embeddings | `api.mistral.ai` | [console.mistral.ai](https://console.mistral.ai/api-keys), no fixed prefix |
| Moonshot `moonshotai` | Chat Completions, Messages | `api.moonshot.ai` | [platform.kimi.ai](https://platform.kimi.ai/console/api-keys), `sk-` |
| Nebius Token Factory `nebius` | Chat Completions, Embeddings | `api.tokenfactory.nebius.com` | [tokenfactory.nebius.com](https://tokenfactory.nebius.com/project/api-keys), no fixed prefix |
| Novita AI `novita-ai` | Chat Completions, Embeddings | `api.novita.ai` | [novita.ai](https://novita.ai/settings/key-management), `sk_` |
| NVIDIA `nvidia` | Chat Completions, Embeddings | `integrate.api.nvidia.com` | [build.nvidia.com](https://build.nvidia.com/settings/api-keys), `nvapi-` |
| Ollama Cloud `ollama-cloud` | Chat Completions, Messages | `ollama.com` | [ollama.com](https://ollama.com/settings/keys), no fixed prefix |
| OpenAI `openai` | Responses, Chat Completions, Embeddings, token counts | `api.openai.com` | [platform.openai.com](https://platform.openai.com/api-keys), `sk-` |
| OpenRouter `openrouter` | Chat Completions, Messages, Embeddings | `openrouter.ai` | [openrouter.ai](https://openrouter.ai/settings/keys), `sk-or-v1-` |
| OVHcloud AI Endpoints `ovhcloud` | Chat Completions, Embeddings | `oai.endpoints.kepler.ai.cloud.ovh.net` | [www.ovh.com](https://www.ovh.com/manager/#/public-cloud/), no fixed prefix |
| Perplexity `perplexity` | Chat Completions | `api.perplexity.ai` | [console.perplexity.ai](https://console.perplexity.ai/project/keys), `pplx-` |
| QwenCloud `alibaba` | Chat Completions, Messages, Embeddings | `ap-southeast-1.maas.qwencloudapi.com` | [home.qwencloud.com](https://home.qwencloud.com/api-keys), `sk-` |
| Replicate `replicate` | Replicate | `api.replicate.com` | [replicate.com](https://replicate.com/account/api-tokens), `r8_` |
| SambaNova `sambanova` | Chat Completions, Messages, token counts | `api.sambanova.ai` | [cloud.sambanova.ai](https://cloud.sambanova.ai/apis), no fixed prefix |
| Scaleway `scaleway` | Chat Completions, Embeddings | `api.scaleway.ai` | [console.scaleway.com](https://console.scaleway.com/iam/api-keys), no fixed prefix |
| SiliconFlow `siliconflow` | Chat Completions, Embeddings | `api.siliconflow.com` | [cloud.siliconflow.com](https://cloud.siliconflow.com/account/ak), `sk-` |
| SpaceX `xai` | Responses, Chat Completions | `api.x.ai` | [console.x.ai](https://console.x.ai/team/default/api-keys), `xai-` |
| Standard Compute `standardcompute` | Chat Completions | `api.stdcmpt.com` | [standardcompute.com](https://standardcompute.com/dashboard/api-keys), no fixed prefix |
| StepFun `stepfun-ai` | Chat Completions | `api.stepfun.ai` | [platform.stepfun.ai](https://platform.stepfun.ai/interface-key), no fixed prefix |
| Tencent TokenHub `tencent-tokenhub` | Chat Completions, Messages, Embeddings | `tokenhub.tencentmaas.com` | [console.cloud.tencent.com](https://console.cloud.tencent.com/tokenhub/apikey), no fixed prefix |
| Together AI `togetherai` | Chat Completions, Embeddings | `api.together.ai` | [api.together.ai](https://api.together.ai/settings/projects/~current/api-keys), `tgp_v1_` |
| TypeSafe `typesafe` | System One | `api.typesafe.ai` | [console.typesafe.ai](https://console.typesafe.ai/keys), no fixed prefix |
| Upstage `upstage` | Chat Completions, Embeddings | `api.upstage.ai` | [console.upstage.ai](https://console.upstage.ai/api-keys), no fixed prefix |
| Venice `venice` | Chat Completions, Embeddings | `api.venice.ai` | [venice.ai](https://venice.ai/settings/api), no fixed prefix |
| Vercel `vercel` | Chat Completions, Responses, Messages, Embeddings | `ai-gateway.vercel.sh` | [vercel.com](https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys), `vck_` |
| Volcengine Ark `volcengine` | Chat Completions | `ark.cn-beijing.volces.com` | [ark.volcengine.com](https://ark.volcengine.com/region:cn-beijing/apiKey), no fixed prefix |
| Voyage AI `voyage` | Embeddings, Voyage Rerank | `ai.mongodb.com` | [www.mongodb.com](https://www.mongodb.com/docs/voyageai/management/api-keys/), no fixed prefix |
| Z.ai `zai` | Messages | `api.z.ai` | [z.ai](https://z.ai/manage-apikey/apikey-list), no fixed prefix |

## Trademarks

All trademarks and logos belong to their owners. Kaeso is not affiliated with, endorsed or sponsored by any of these providers or by the companies whose models they serve. The console shows a provider's mark only to identify the provider a key, model or request belongs to, and in a row about one model the mark of the company that made it, read from the model's id, so a GPT model on Amazon Bedrock shows OpenAI's mark. Anthropic, Cerebras, Cohere, Google, Groq, Z.ai, MiniMax, Standard Compute, Cloudflare, TypeSafe, DeepInfra, Upstage, IONOS, Novita AI, Volcengine, OVHcloud, StepFun, Tencent, Microsoft and QwenCloud's owner Alibaba Cloud restrict the use of their logos in their terms, as do many model makers; Kaeso shows their marks only for this purpose, in the owner's shapes and colours, adjusting a colour only as far as it needs to stay visible on Kaeso's light and dark backgrounds. Mistral's brand page asks not to recolour its icon or frame it, and PixVerse's not to change its gradient; Kaeso shows both in their own colours, on the same neutral tile as every other mark. AWS's [trademark guidelines](https://aws.amazon.com/trademark-guidelines/) allow its marks in plain text only, fal's [terms](https://fal.ai/legal/terms-of-service) forbid using its logos without its written permission, and Baidu's [terms](https://cloud.baidu.com/doc/Agreements/s/Pjwvy1utr) forbid copying its logos without its permission, so Amazon Bedrock, fal and Baidu Qianfan, and Amazon's and Baidu's own models, show the provider icon instead of a mark, as does a custom provider that runs other server software or a proxy. [NOTICE.md](https://github.com/logicplanes/kaeso/blob/dev/NOTICE.md#trademarks) lists the source of every mark.

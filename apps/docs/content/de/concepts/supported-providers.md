---
title: Unterstützte Anbieter
description: Jeden Anbieter von Kaeso nachschlagen, mit ID, Formaten, Host und der Herkunft seiner Schlüssel.
order: 2
---

Diese Anbieter sind in Kaeso eingebaut, nach Namen sortiert. Unter [Anbieter](providers.md) steht, wie Sie einen davon nutzen und worin sie sich unterscheiden, [APIs nach Anbieter](provider-apis.md) zeigt, welche APIs jeder bedient, und unter [Hinweise zu Anbietern](provider-notes.md) steht, was Sie über manche noch wissen sollten. Eine Organisation kann außerdem einen eigenen Server hinzufügen, der eines dieser Formate spricht ([Eigene Anbieter](../console/custom-providers.md)).

## Spalten

- **Anbieter.** Der Name, den die Konsole zeigt, dann die ID. Die ID bezeichnet den Anbieter in Modellnamen wie `groq/llama-3.3-70b-versatile` und in [Einstellungen](../self-hosting/configuration.md#anbietereinstellungen).
- **Formate.** Die API-Formate, in denen Kaeso den Anbieter aufruft. Für ein Chat-Modell, das sein Anbieter nicht zählen kann, schätzt Kaeso die Zählung, außer für Audio und Video ([Worin sich Anbieter unterscheiden](providers.md#worin-sich-anbieter-unterscheiden)). Ein Modell nutzt das erste, außer sein Wert **Sendet als** nennt ein anderes ([Werte eines Modells](../console/models-and-aliases.md#werte-eines-modells-ändern)). Ohne einen solchen Wert geht die Anfrage einer Anthropic-App so, wie sie kam, unübersetzt an die Messages-API von DeepSeek, Moonshot (K3-Modelle), QwenCloud (Qwen-Modelle), Baidu Qianfan, DeepInfra, OpenRouter, Hugging Face, Ollama Cloud, Tencent TokenHub, Fireworks AI, SambaNova und Vercel ([native Messages-APIs](../development/kpp/anthropic-messages-providers.md#native-messages-apis)). **Embeddings** und **Gemini Embeddings** heißen, dass der Anbieter Embeddings-Modelle hat, die `/v1/embeddings` bedienen. **Cohere Rerank**, **Jina Rerank** und **Voyage Rerank** heißen, dass er Rerank-Modelle hat, die `/v1/rerank` bedienen. **Token-Zählung** heißt, dass er Token für `/v1/messages/count_tokens` und `/v1/responses/input_tokens` zählt. Entscheidungen laufen über die eigene Decisions-API jedes Anbieters, die [APIs nach Anbieter](provider-apis.md) auflistet.
- **Host.** Der Host der Standard-Basis-URL des Anbieters, den die Installation erreichen muss. Eine [Basis-URL, die Sie setzen](../self-hosting/configuration.md#anbietereinstellungen), ersetzt ihn.
- **Schlüssel.** Wo Sie einen Schlüssel erstellen und womit er beginnt ([Anbieter-Schlüssel](../console/provider-keys.md)).

## Anbieter

| Anbieter | Formate | Host | Schlüssel |
| --- | --- | --- | --- |
| Amazon Bedrock `amazon-bedrock` | Chat Completions, Messages, Converse | `bedrock-runtime.us-east-1.amazonaws.com` | [console.aws.amazon.com](https://console.aws.amazon.com/bedrock/), kein festes Präfix |
| Anthropic `anthropic` | Messages, Token-Zählung | `api.anthropic.com` | [platform.claude.com](https://platform.claude.com/settings/keys), `sk-ant-` |
| AssemblyAI `assemblyai` | AssemblyAI | `sync.assemblyai.com` | [www.assemblyai.com](https://www.assemblyai.com/dashboard/home), kein festes Präfix |
| Azure `azure` | Chat Completions, Responses, Embeddings | `{resource}.openai.azure.com` | [portal.azure.com](https://portal.azure.com/), kein festes Präfix |
| Baidu Qianfan `qianfan` | Chat Completions, Messages, Embeddings | `qianfan.baidubce.com` | [console.bce.baidu.com](https://console.bce.baidu.com/iam/#/iam/apikey/list), kein festes Präfix |
| Baseten `baseten` | Chat Completions | `inference.baseten.co` | [app.baseten.co](https://app.baseten.co/settings/api_keys), kein festes Präfix |
| Cartesia `cartesia` | Cartesia | `api.cartesia.ai` | [play.cartesia.ai](https://play.cartesia.ai/keys), `sk_car_` |
| Cerebras `cerebras` | Chat Completions | `api.cerebras.ai` | [cloud.cerebras.ai](https://cloud.cerebras.ai), `csk-` |
| Cloudflare AI Gateway `cloudflare-ai-gateway` | Chat Completions, Responses, Messages, Embeddings | `api.cloudflare.com` | [dash.cloudflare.com](https://dash.cloudflare.com/profile/api-tokens), kein festes Präfix |
| Cohere `cohere` | Chat Completions, Embeddings, Cohere Rerank | `api.cohere.ai` | [dashboard.cohere.com](https://dashboard.cohere.com/api-keys), kein festes Präfix |
| Deepgram `deepgram` | Deepgram | `api.deepgram.com` | [console.deepgram.com](https://console.deepgram.com), kein festes Präfix |
| DeepInfra `deepinfra` | Chat Completions, Messages, Embeddings | `api.deepinfra.com` | [deepinfra.com](https://deepinfra.com/dash/keys), kein festes Präfix |
| DeepSeek `deepseek` | Chat Completions, Messages | `api.deepseek.com` | [platform.deepseek.com](https://platform.deepseek.com/api_keys), `sk-` |
| ElevenLabs `elevenlabs` | ElevenLabs | `api.elevenlabs.io` | [elevenlabs.io](https://elevenlabs.io/app/settings/api-keys), `sk_` |
| fal `fal` | fal | `queue.fal.run` | [fal.ai](https://fal.ai/dashboard/keys), kein festes Präfix |
| Fireworks AI `fireworks-ai` | Chat Completions, Messages, Embeddings | `api.fireworks.ai` | [app.fireworks.ai](https://app.fireworks.ai/settings/users/api-keys), `fw_` |
| Gemini Enterprise Agent Platform `gemini-agent-platform` | Gemini API, Messages, Chat Completions, Token-Zählung | `aiplatform.googleapis.com` | [console.cloud.google.com](https://console.cloud.google.com/agent-platform/studio/settings/api-keys), kein festes Präfix |
| Google AI Studio `google` | Gemini API, Gemini Embeddings, Token-Zählung | `generativelanguage.googleapis.com` | [aistudio.google.com](https://aistudio.google.com/apikey), kein festes Präfix |
| Groq `groq` | Chat Completions | `api.groq.com` | [console.groq.com](https://console.groq.com/keys), `gsk_` |
| Hugging Face `huggingface` | Chat Completions, Messages | `router.huggingface.co` | [huggingface.co](https://huggingface.co/settings/tokens), `hf_` |
| IONOS AI Model Hub `ionos` | Chat Completions, Embeddings | `openai.inference.de-txl.ionos.com` | [dcd.ionos.com](https://dcd.ionos.com), kein festes Präfix |
| Jina AI `jina` | Embeddings, Jina Rerank | `api.jina.ai` | [jina.ai](https://jina.ai/api-dashboard/key-manager), `jina_` |
| MiniMax `minimax` | Messages | `api.minimax.io` | [platform.minimax.io](https://platform.minimax.io/user-center/basic-information/interface-key), `sk-api-` |
| Mistral `mistral` | Chat Completions, Embeddings | `api.mistral.ai` | [console.mistral.ai](https://console.mistral.ai/api-keys), kein festes Präfix |
| Moonshot `moonshotai` | Chat Completions, Messages | `api.moonshot.ai` | [platform.kimi.ai](https://platform.kimi.ai/console/api-keys), `sk-` |
| Nebius Token Factory `nebius` | Chat Completions, Embeddings | `api.tokenfactory.nebius.com` | [tokenfactory.nebius.com](https://tokenfactory.nebius.com/project/api-keys), kein festes Präfix |
| Novita AI `novita-ai` | Chat Completions, Embeddings | `api.novita.ai` | [novita.ai](https://novita.ai/settings/key-management), `sk_` |
| NVIDIA `nvidia` | Chat Completions, Embeddings | `integrate.api.nvidia.com` | [build.nvidia.com](https://build.nvidia.com/settings/api-keys), `nvapi-` |
| Ollama Cloud `ollama-cloud` | Chat Completions, Messages | `ollama.com` | [ollama.com](https://ollama.com/settings/keys), kein festes Präfix |
| OpenAI `openai` | Responses, Chat Completions, Embeddings, Token-Zählung | `api.openai.com` | [platform.openai.com](https://platform.openai.com/api-keys), `sk-` |
| OpenRouter `openrouter` | Chat Completions, Messages, Embeddings | `openrouter.ai` | [openrouter.ai](https://openrouter.ai/settings/keys), `sk-or-v1-` |
| OVHcloud AI Endpoints `ovhcloud` | Chat Completions, Embeddings | `oai.endpoints.kepler.ai.cloud.ovh.net` | [www.ovh.com](https://www.ovh.com/manager/#/public-cloud/), kein festes Präfix |
| Perplexity `perplexity` | Chat Completions | `api.perplexity.ai` | [console.perplexity.ai](https://console.perplexity.ai/project/keys), `pplx-` |
| QwenCloud `alibaba` | Chat Completions, Messages, Embeddings | `ap-southeast-1.maas.qwencloudapi.com` | [home.qwencloud.com](https://home.qwencloud.com/api-keys), `sk-` |
| Replicate `replicate` | Replicate | `api.replicate.com` | [replicate.com](https://replicate.com/account/api-tokens), `r8_` |
| SambaNova `sambanova` | Chat Completions, Messages, Token-Zählung | `api.sambanova.ai` | [cloud.sambanova.ai](https://cloud.sambanova.ai/apis), kein festes Präfix |
| Scaleway `scaleway` | Chat Completions, Embeddings | `api.scaleway.ai` | [console.scaleway.com](https://console.scaleway.com/iam/api-keys), kein festes Präfix |
| SiliconFlow `siliconflow` | Chat Completions, Embeddings | `api.siliconflow.com` | [cloud.siliconflow.com](https://cloud.siliconflow.com/account/ak), `sk-` |
| SpaceX `xai` | Responses, Chat Completions | `api.x.ai` | [console.x.ai](https://console.x.ai/team/default/api-keys), `xai-` |
| Standard Compute `standardcompute` | Chat Completions | `api.stdcmpt.com` | [standardcompute.com](https://standardcompute.com/dashboard/api-keys), kein festes Präfix |
| StepFun `stepfun-ai` | Chat Completions | `api.stepfun.ai` | [platform.stepfun.ai](https://platform.stepfun.ai/interface-key), kein festes Präfix |
| Tencent TokenHub `tencent-tokenhub` | Chat Completions, Messages, Embeddings | `tokenhub.tencentmaas.com` | [console.cloud.tencent.com](https://console.cloud.tencent.com/tokenhub/apikey), kein festes Präfix |
| Together AI `togetherai` | Chat Completions, Embeddings | `api.together.ai` | [api.together.ai](https://api.together.ai/settings/projects/~current/api-keys), `tgp_v1_` |
| TypeSafe `typesafe` | System One | `api.typesafe.ai` | [console.typesafe.ai](https://console.typesafe.ai/keys), kein festes Präfix |
| Upstage `upstage` | Chat Completions, Embeddings | `api.upstage.ai` | [console.upstage.ai](https://console.upstage.ai/api-keys), kein festes Präfix |
| Venice `venice` | Chat Completions, Embeddings | `api.venice.ai` | [venice.ai](https://venice.ai/settings/api), kein festes Präfix |
| Vercel `vercel` | Chat Completions, Responses, Messages, Embeddings | `ai-gateway.vercel.sh` | [vercel.com](https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys), `vck_` |
| Volcengine Ark `volcengine` | Chat Completions | `ark.cn-beijing.volces.com` | [ark.volcengine.com](https://ark.volcengine.com/region:cn-beijing/apiKey), kein festes Präfix |
| Voyage AI `voyage` | Embeddings, Voyage Rerank | `ai.mongodb.com` | [www.mongodb.com](https://www.mongodb.com/docs/voyageai/management/api-keys/), kein festes Präfix |
| Z.ai `zai` | Messages | `api.z.ai` | [z.ai](https://z.ai/manage-apikey/apikey-list), kein festes Präfix |

## Marken

Alle Marken und Logos gehören ihren Inhabern. Kaeso ist mit keinem dieser Anbieter und keinem der Unternehmen, deren Modelle sie anbieten, verbunden und wird von keinem unterstützt oder gesponsert. Die Konsole zeigt das Zeichen eines Anbieters nur, um den Anbieter zu nennen, zu dem ein Schlüssel, ein Modell oder eine Anfrage gehört, und in einer Zeile zu einem Modell das Zeichen des Unternehmens, das es entwickelt hat, gelesen aus der ID des Modells; ein GPT-Modell bei Amazon Bedrock zeigt also das Zeichen von OpenAI. Anthropic, Cerebras, Cohere, Google, Groq, Z.ai, MiniMax, Standard Compute, Cloudflare, TypeSafe, DeepInfra, Upstage, IONOS, Novita AI, Volcengine, OVHcloud, StepFun, Tencent, Microsoft und Alibaba Cloud, dem QwenCloud gehört, beschränken in ihren Bedingungen die Verwendung ihrer Logos, ebenso viele Modellhersteller; Kaeso zeigt ihre Zeichen nur zu diesem Zweck, in den Formen und Farben ihrer Inhaber, und passt eine Farbe nur so weit an, wie es nötig ist, damit sie auf Kaesos hellem und dunklem Hintergrund sichtbar bleibt. Mistral bittet auf seiner Markenseite, sein Symbol nicht umzufärben und nicht zu rahmen, PixVerse, seinen Verlauf nicht zu ändern; Kaeso zeigt beide in ihren eigenen Farben auf derselben neutralen Kachel wie jedes andere Zeichen. Die [Markenrichtlinien](https://aws.amazon.com/trademark-guidelines/) von AWS erlauben seine Marken nur als reinen Text, die [Bedingungen](https://fal.ai/legal/terms-of-service) von fal verbieten, seine Logos ohne seine schriftliche Erlaubnis zu verwenden, und die [Bedingungen](https://cloud.baidu.com/doc/Agreements/s/Pjwvy1utr) von Baidu verbieten, seine Logos ohne seine Erlaubnis zu kopieren; daher zeigen Amazon Bedrock, fal und Baidu Qianfan sowie die eigenen Modelle von Amazon und Baidu statt eines Zeichens das Anbietersymbol, wie ein eigener Anbieter, der andere Serversoftware oder einen Proxy betreibt. [NOTICE.md](https://github.com/logicplanes/kaeso/blob/dev/NOTICE.md#trademarks) nennt die Quelle jedes Zeichens.

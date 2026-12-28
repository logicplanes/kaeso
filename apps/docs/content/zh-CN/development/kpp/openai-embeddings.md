---
title: OpenAI Embeddings
description: OpenAI Embeddings 格式的每个字段如何映射到 KPP 以及如何映射回来。
order: 8
---

在这里查阅 OpenAI Embeddings 格式的任意字段：它在 KPP 中的位置，以及映射的来源。修改编解码器读写该字段的方式之前，先查看这里。

- **编解码器：**`kaeso_codecs::openai_embeddings::OpenAiEmbeddings`（`crates/kaeso-codecs/src/openai_embeddings/`）
- **端点：**`POST /v1/embeddings`，以及所有 OpenAI 编解码器共用的[模型端点](#模型)
- **Fixture：**`crates/kaeso-codecs/fixtures/openai_embeddings/`

**来源。** OpenAI OpenAPI 规范的提交 `e95c0fe615f45a19e8878af923a729948445a6bd`（`CreateEmbeddingRequest`、`CreateEmbeddingResponse`、`Embedding`、`ErrorResponse`）、[创建接口参考](https://developers.openai.com/api/reference/resources/embeddings/methods/create)和[错误码指南](https://developers.openai.com/api/docs/guides/error-codes)。

## 表格的读法

- **类型化**：一个类型化的 KPP 字段。
- **extras**：`Extras::fields`，绑定到 `openai_embeddings`；其他方言会拒绝它们（[Extras](cross-format.md#extras)）。
- **形式标记**：编解码器私有的 `Extras::form` 标记；`verbatim` 保留已声明键的 `null` 写法。

## 请求：`CreateEmbeddingRequest`

| 线路字段 | KPP | 说明 |
|---|---|---|
| `model` | `EmbedRequest.model`（类型化） | 必填。 |
| `input` 字符串 | `input = [EmbedInput::Text]`（类型化） | 单个文本的规范写法。 |
| `input` 字符串数组 | 每个字符串一个 `EmbedInput::Text`（类型化） | 只有一个元素的数组：形式标记 `input: "array"`。 |
| `input` Token ID 数组 | `input = [EmbedInput::Tokens]`（类型化） | 单个 Token 数组的规范写法。 |
| `input` Token ID 数组的数组 | 每个数组一个 `EmbedInput::Tokens`（类型化） | 只有一个元素的数组：形式标记 `input: "nested"`。 |
| `input` 空数组 | `input = []` | 对 API 无效（`minItems: 1`）；网关在解码后运行的 `EmbedRequest::validate()` 会以 `InvalidRequest` 拒绝它。 |
| `input` 其他任何结构（不是 `u32` 的数字、混合数组） | `InvalidRequest` | |
| `encoding_format` 为 `float`、`base64` 或缺失 | `encoding` 为 `Float`、`Base64` 或 `Float`（类型化） | 显式的 `float`：形式标记 `encoding_format: "float"`。其他值：`InvalidRequest`，因为 KPP 中没有存放它们的位置。 |
| `dimensions` | `dimensions`（类型化） | |
| `user` | `user`（类型化） | |
| `null` 值 | 形式标记（`verbatim`） | |
| 未知键 | extras | 以 `header:` 开头或含有 `.` 的键无法携带：`InvalidRequest`（`` the field `…` has a name Kaeso cannot carry; remove it ``）。 |
| 请求头 `openai-beta` | extras `header:openai-beta` | 只转发给 Embeddings。 |

规范允许 1 到 2,048 个输入，每个输入最多 8,192 个 Token。编解码器不强制执行这些限制，超出时由服务商返回它自己的 400。

`decode_request` 会拒绝生成请求和 Token 计数请求（`generation request`）。`check()` 同样拒绝它们，还会拒绝混合文本输入与 Token 输入的请求（`mixed text and token inputs`），以及 `cross::check_foreign` 拒绝的一切内容，例如其他方言的 extras（[请求](cross-format.md#请求)）。

## 回复：`CreateEmbeddingResponse`

| 线路字段 | KPP | 说明 |
|---|---|---|
| `object`（`list`） | 无 | 其他值：形式标记 `object`。 |
| `model` | `EmbedResponse.model`（类型化） | |
| `data[].index` | `Embedding.index`（类型化） | |
| `data[].embedding` 数字数组 | `EmbeddingVector::Float`（类型化；`f64`，原样写回） | |
| `data[].embedding` 字符串 | `EmbeddingVector::Base64`（类型化；按收到的原样） | 服务商以另一种编码回复时，回复会转换为应用的 `encoding_format`（取自 `EncodeCtx::request`）：浮点数变为小端 `f32` 的 base64，base64 则变为以最短 `f32` 形式写出的浮点数。字节数不是 `f32` 整数倍的 base64 无法转换：`ProviderError`。`EncodeCtx` 中没有应用的请求时，向量保持收到时的样子。 |
| `data[].object`（`embedding`） | 无 | 其他值：该嵌入向量上的形式标记 `object`。未知键：该嵌入向量的 extras。 |
| `usage.prompt_tokens` | `usage.input_tokens`（类型化） | 用量对象保留在 `usage.raw` 中。 |
| `usage.total_tokens` | 推导得出 | 写为 `prompt_tokens`，因为嵌入没有输出 Token；本方言的原始用量对象优先。 |
| `usage` 为 `null` | 形式标记（`verbatim`） | |
| 没有 `usage` | 形式标记 `no_usage` | 服务商没有发送用量对象时，不会凭空生成一个。 |
| 未知键 | extras | 以 `header:` 开头或含有 `.` 的键无法携带：`ProviderError`。 |

生成请求的回复无法以这种格式写出，服务商的回复也只有在嵌入请求时才会被读取（两者都是 `Unsupported`，`generation response`）。

## 流式

该端点不支持流式。流编码器对每个事件都返回 `Unsupported`（`streaming`）；流解码器报告一个带 `Unsupported`（`streaming`）的 `StreamEvent::Error`，之后不再产生任何内容。

## 错误

错误使用 OpenAI 的错误结构 `{"error": {message, type, param, code, misalignment}}`。存在 `misalignment` 时，它会连同整个错误体保留在 `KppError.raw` 中，并原样再次发送给 OpenAI Embeddings 和 Responses 应用。解码和编码遵循与 [OpenAI Responses 的错误](openai-responses.md#错误errorresponse)相同的表格，其实现也与 Responses 编解码器共用。在这里解码的错误带有来源 `openai_embeddings`。

## 模型

`GET /v1/models` 和 `GET /v1/models/{model}` 在每个 OpenAI API 中都使用同一种结构。本编解码器使用 [OpenAI 模型列表](openai-models.md)所述的共用实现对其编码和解码，fixture 位于 `fixtures/openai_chat/models/`。解码出的 extras 带有来源 `openai_embeddings`。

## 使用此格式的服务商

提供 Embeddings 的其他服务商（OpenAI 以外）会录制到 `fixtures/openai_embeddings/providers/<id>/`（[fixture](fixtures.md)）。

### Together AI

来源：Together AI 的 [OpenAI 兼容性说明](https://docs.together.ai/docs/inference/openai-compatibility)（`embeddings.create` 对应 `POST /v1/embeddings`）和 [Serverless 模型](https://docs.together.ai/docs/serverless-models)（2026-10-19 阅读），以及 `fixtures/openai_embeddings/providers/togetherai/`。Together AI 只在专用端点上提供嵌入模型；没有专用端点的密钥会收到 400 `model_not_available`。其回复没有 `usage`，本编解码器本来就能读取这种回复。

### OpenRouter

来源：OpenRouter 的 [Embeddings 参考](https://openrouter.ai/docs/api_reference/embeddings)（2026-10-19 阅读），以及 `fixtures/openai_embeddings/providers/openrouter/` 中使用 `nvidia/nemotron-3-embed-1b:free` 的实时录制。回复中的 `model` 是实际提供服务的模型，而不是请求的 ID；`usage.cost`、`usage.is_byok`、`usage.cost_details` 以及顶层的 `provider` 和 `id` 保留在 extras 中，原样往返。上游服务商的错误以 400 返回，其 `message` 以文本形式包含该服务商的错误体。

### OrcaRouter

来源：OrcaRouter 的 [OpenAI 兼容性](https://docs.orcarouter.ai/native-formats/openai-compat.md)页面，读取于 2026-12-28。`POST /v1/embeddings` 提供 OpenAI 和 Google 的嵌入模型，ID 形如 `openai/text-embedding-3-small`。没有录制回复，因为这些模型都不免费。它们的回复从不包含 `cost_usd`，因此 Kaeso 按目录定价。

### Mistral

来源：Mistral 的 [API 参考](https://docs.mistral.ai/api/)（`EmbeddingRequest`、`EmbeddingResponse`，2026-10-19 查阅），以及 `fixtures/openai_embeddings/providers/mistral/` 中使用 `mistral-embed` 的实时录制。Mistral 接受 `encoding_format: base64`，但以浮点数回答；对于要求 base64 的应用，编解码器会把它们编码为 base64。Mistral 对 OpenAI 的 `dimensions` 和以 token ID 作为输入返回 422，对 `mistral-embed` 上的 `output_dimension` 返回 400。这些错误响应体没有 `error` 对象：响应体以字符串给出消息时，应用收到带有 Mistral 消息的 OpenAI 错误，否则收到引用整个响应体的 OpenAI 错误。

### Vercel

来源：Vercel 的 [嵌入](https://vercel.com/docs/ai-gateway/sdks-and-apis/openai-chat-completions/embeddings) 页面（2026-10-29 阅读），以及 `fixtures/openai_embeddings/providers/vercel/` 中使用 `google/gemini-embedding-001` 和 `dimensions: 8` 的实时录制。当 KPMR 给某个 Vercel 模型的类型为 `embedding`（Vercel 的模型列表也是如此）时，它就是嵌入模型。回复中的 `providerMetadata`（路由和费用）保留在 extras 中，原样往返。免费套餐账户无权调用某些嵌入模型，例如 `openai/text-embedding-3-small`，它们返回 403。

### Cohere

来源：Cohere 的 [Compatibility API](https://docs.cohere.com/docs/compatibility-api) 页面（2026-10-30 查阅），以及 `fixtures/openai_embeddings/providers/cohere/` 中使用 `embed-english-light-v3.0` 和 `embed-v4.0` 的实时录制。Cohere 接受 `encoding_format` 为 `float` 和 `base64`，并按要求的格式回答。其页面称不支持 `dimensions`，但 `embed-v4.0` 会遵循它（`responses/recorded-embed-dimensions`，256 个浮点数）；v3 模型以 400 拒绝。以 token ID 作为输入会被 422 拒绝。Cohere 的错误响应体为 `{"id", "message"}`，因此应用会收到带有 Cohere 消息的 OpenAI 错误。KPMR 未列出 Cohere 的 Embed 模型，因此需要将它们添加为以 Embeddings 发送的自定义模型。

### QwenCloud

来源：阿里云百炼（现为 QwenCloud）的 [Embedding](https://www.alibabacloud.com/help/en/model-studio/embedding) 页面（2026-10-30 查阅），以及 `fixtures/openai_embeddings/providers/alibaba/` 中在国际站（新加坡）地域使用 `text-embedding-v4` 和 `text-embedding-v3` 的实时录制。QwenCloud 接受 `encoding_format` 为 `float` 和 `base64`，并按要求的格式回答；`dimensions` 可取每个模型列出的尺寸（`responses/recorded-embed-dimensions`，256 个浮点数），其他尺寸返回 400 并列出可用尺寸。一个批次最多 10 条输入；11 条返回 400（`errors/recorded-embed-batch-eleven`）。以 token ID 作为输入返回 400，生成模型返回 404。回答带有顶层 `id`，保留在扩展字段中。KPMR 未列出 QwenCloud 的嵌入模型，因此需要将它们添加为以 Embeddings 发送的自定义模型。

### Azure

来源：Azure 的[嵌入指南](https://learn.microsoft.com/en-us/azure/foundry/openai/how-to/embeddings)及其 v1 OpenAPI 文档（`CreateEmbeddingRequest`），2026-11-14 读取，以及 `fixtures/openai_embeddings/providers/azure/`，其中有指南中的请求，错误使用编造的密钥实时获得。嵌入请求发往每个密钥的 `{endpoint}/openai/v1/embeddings`，使用 OpenAI 的请求体（`input`、`model`、`dimensions`、`encoding_format`、`user`）；`model` 是部署名称，模型有 `upstream_model` 时使用它。指南中的回复经过删节，因此没有据此构建回复 fixture。

### DeepInfra

来源：DeepInfra 的 [OpenAPI document](https://api.deepinfra.com/openapi.json)（`OpenAIEmbeddingsIn`）及其[嵌入指南](https://docs.deepinfra.com/apis/embeddings.md)（2026-11-14 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/deepinfra/`，其中的错误是在没有有效密钥的情况下实时返回的。DeepInfra 的嵌入模型（例如 `BAAI/bge-m3` 和 `Qwen/Qwen3-Embedding-8B`）接受 `encoding_format` 和不小于 32 的 `dimensions`，超出模型维度的部分以零填充。DeepInfra 自己的 `input_type` 和 `task` 保留在 extras 中，其多模态模型的内容部分列表会按 OpenAI Embeddings 应用写入的原样发送。

### DigitalOcean

来源：DigitalOcean 在 `18ce775` 的 [OpenAPI 文档](https://github.com/digitalocean/openapi)（`embeddings_request.yml`）及其[嵌入指南](https://docs.digitalocean.com/products/inference/how-to/generate-vector-embeddings/)，2026-12-16 阅读；以及实时录制的 `fixtures/openai_embeddings/providers/digitalocean/`。模型是知识库所用的嵌入模型，例如 `qwen3-embedding-0.6b`、`bge-m3` 和 `e5-large-v2`，接受 `input`、`encoding_format` 和 `user`。文档称会拒绝未知字段，但 DigitalOcean 实际上默默接受，并对 `dimensions: 256` 返回全部 1,024 个值，因此配置拒绝 `dimensions`（`without_dimensions()`）。

### Fireworks AI

来源：Fireworks 的 [create embeddings](https://docs.fireworks.ai/api-reference/creates-an-embedding-vector-representing-the-input-text) 参考和[嵌入指南](https://docs.fireworks.ai/guides/querying-embeddings-models)（2026-11-09 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/fireworks-ai/`，其中的错误是在没有有效密钥的情况下实时返回的。无服务器模型为 `qwen3-embedding-8b`（`fireworks/qwen3-embedding-8b`）以及使用 Hugging Face ID 的较旧模型，例如 `nomic-ai/nomic-embed-text-v1.5`；只有可调整大小的模型接受 `dimensions`。Fireworks 自己的 `prompt_template`、`normalize` 和 `return_logits` 保留为请求的 extras。它的 schema 没有 `encoding_format`，因此当应用要求 base64 时，由编解码器把浮点数编码为 base64。

### Hetzner

来源：Hetzner 的[嵌入指南](https://docs.hetzner.com/ai/inference-api/api-usage/embeddings/)，2026-12-23 阅读；以及实时录制的 `fixtures/openai_embeddings/providers/hetzner/`。`BAAI/bge-m3` 接受一个或多个文本或 Token ID，以及 `encoding_format`。它的 1,024 个维度是固定的：`dimensions` 会得到说明这一点的 400（`errors/recorded-dimensions`），因此按应用写入的原样发送。超过 8,192 个 Token 的文本会得到 vLLM 的上下文窗口错误，在此使用聊天模型则会得到纯文本 `route not found`。

### Nebius Token Factory

来源：Nebius 的 [create embeddings](https://docs.tokenfactory.nebius.com/api-reference/inference/create-embeddings) 参考（2026-11-09 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/nebius/`，其中的错误是在没有有效密钥的情况下实时返回的。Nebius 的嵌入模型是 `Qwen/Qwen3-Embedding-8B`。它接受 `encoding_format` 和 `dimensions`，每个回复都带有 `service_tier`，保留在 extras 中。

### Novita AI

来源：Novita AI 的[创建嵌入](https://docs.novita.ai/api-reference/model-apis-llm-create-embeddings.md)参考（2026-11-14 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/novita-ai/`，其中的错误是在没有密钥的情况下实时返回的。它的嵌入模型 `baai/bge-m3` 和 `qwen/qwen3-embedding-8b` 接受 `input`、`model` 和 `encoding_format`（`float` 或 `base64`）；参考中没有 `dimensions`，因此 Kaeso 会拒绝它（`without_dimensions()`），而不是返回模型完整维度的向量。Novita AI 的错误使用它自己的 `{"code", "reason", "message", "metadata"}` 形式，并以 OpenAI 的形式、带 Novita AI 的消息到达应用。

### Scaleway

来源：Scaleway 的 [Generative APIs reference](https://www.scaleway.com/en/developers/api/generative-apis/)（`CreateEmbeddingResponse`，2026-11-09 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/scaleway/`，其中的错误是在没有有效密钥的情况下实时返回的。无服务器模型为 `bge-multilingual-gemma2` 和 `qwen3-embedding-8b`。回复中额外的 `id`、`created` 和 `usage.completion_tokens: 0` 保留在 extras 中。`dimensions` 只接受模型的最大尺寸，其他值由 Scaleway 自行响应。

### NVIDIA

来源：NVIDIA 的嵌入参考，例如 [`nvidia/nv-embedqa-e5-v5`](https://docs.api.nvidia.com/nim/reference/nvidia-nv-embedqa-e5-v5-infer)（2026-11-10 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/nvidia/`，其中的错误是在没有有效密钥的情况下实时返回的。它的模型包括 `nvidia/nemotron-3.5-embed-1b` 和 `nvidia/nv-embedqa-e5-v5`。请求接受 `input_type`（`query` 或 `passage`，检索模型必须提供）和 `truncate`（`NONE`、`START` 或 `END`）；两者都保留在 extras 中并按原样发送。NVIDIA 的错误是问题文档，应用会以 OpenAI 的形式收到，消息中包含 NVIDIA 的原始内容。

### SiliconFlow

来源：SiliconFlow 的 [create embeddings](https://docs.siliconflow.com/en/api-reference/embeddings/create-embeddings) 参考（2026-11-10 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/siliconflow/`，其中的错误是在没有有效密钥的情况下实时返回的。它的模型包括 `Qwen/Qwen3-Embedding-8B`、`-4B` 和 `-0.6B` 以及 `BAAI/bge-m3`。只有 Qwen3 模型接受 `dimensions`，一个请求最多包含 32 个字符串。回复带有 `usage.completion_tokens: 0`，保留在 extras 中。SiliconFlow 的错误没有 `error` 对象；应用会以 OpenAI 的形式收到，并带有 SiliconFlow 的消息。

### Cloudflare AI Gateway

来源：Workers AI 的 [OpenAI compatibility](https://developers.cloudflare.com/workers-ai/configuration/open-ai-compatibility/) 页面和[模型页面](https://developers.cloudflare.com/workers-ai/models/)（2026-11-14 阅读），其中只有请求示例而没有回复，以及实时录制的 `fixtures/openai_embeddings/providers/cloudflare-ai-gateway/`。Kaeso 把请求发送到 `/client/v4/accounts/{account_id}/ai/v1/embeddings`，以密钥的账户替代 `/v1`，密钥指定了网关时附带其网关头。回复包含 `object`、`data` 和 `model`，没有 `usage`，因此 Kaeso 会估算请求的 Token 数。Workers AI 会忽略 `dimensions` 并返回模型的完整维度，因此该服务商的嵌入配置会拒绝它（`without_dimensions()`）；它对 `encoding_format: "base64"` 返回浮点数，编解码器会按应用要求的编码交给应用。`@cf/google/embeddinggemma-2` 即使带有 `input`，该路径也返回 400，因此 Kaeso 从 KPMR 读取的目录中不包含它。

### Upstage

来源：Upstage 的 [embeddings 参考](https://console.upstage.ai/api/embeddings) 和 [embeddings 指南](https://console.upstage.ai/docs/capabilities/embed)（2026-11-14 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/upstage/`，其中的错误是在没有有效密钥的情况下实时返回的。它的模型是 `solar-embedding-2-query` 和 `solar-embedding-2-passage`，以及 Solar Embedding 1 的别名 `embedding-query` 和 `embedding-passage`（于 2026-12-31 停用）。查询和段落是不同的模型，向量为 1,024 维且已归一化。一个请求最多包含 100 个字符串。参考没有记录 `dimensions`、`encoding_format` 或 `user`；由于每个向量都是模型的完整维度，Kaeso 拒绝 `dimensions`（`without_dimensions()`）。

### IONOS AI Model Hub

来源：IONOS 的 [create embeddings](https://docs.ionos.com/cloud/api-reference/ai/ai-model-hub/embeddings/create-embeddings) 参考和 [BGE M3](https://docs.ionos.com/cloud/ai/ai-model-hub/models/embedding-models/bge-m3) 模型页面（2026-11-14 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/ionos/`，其中的错误是在没有有效令牌的情况下实时返回的。IONOS 的嵌入模型（例如 `BAAI/bge-m3` 和 `Qwen/Qwen3-VL-Embedding-8B`）接受 `encoding_format`、取决于模型的 `dimensions`（模型不支持时 IONOS 自己返回 400）和 `user`。错误采用 IONOS 自己的 `messages` 格式，应用会以 OpenAI 的格式收到 IONOS 的消息。

### OVHcloud AI Endpoints

来源：`bge-m3` 的 [OpenAPI document](https://oai.endpoints.kepler.ai.cloud.ovh.net/doc/bge-m3/openapi.json)（`EmbeddingParameters`），2026-11-14 阅读，以及不带密钥实时录制的 `fixtures/openai_embeddings/providers/ovhcloud/`，其中的错误使用虚构的密钥。OVHcloud 的嵌入模型是 `bge-m3`、`Qwen3-Embedding-8B` 和 `bge-multilingual-gemma2`，OVHcloud 将于 2027-01-21 停用后者。它们接受 `encoding_format` 为 `float` 或 `base64`；`Qwen3-Embedding-8B` 接受 32 到 4096 的 `dimensions`（`responses/recorded-qwen3-dims`，每个 32 个值），维度固定的 `bge-m3` 对它返回 400（`errors/recorded-bge-m3-dimensions`），因此该字段按原样发送。回复不带 `id`。错误的密钥会收到仅含 `message` 的 403，Kaeso 将其报告为密钥被拒绝。

### Tencent TokenHub

来源：TokenHub 的[向量模型](https://cloud.tencent.com/document/product/1823/133515)页面（2026-11-14 阅读），以及据此构建的 `fixtures/openai_embeddings/providers/tencent-tokenhub/`，其中的错误是在没有有效密钥的情况下实时返回的。它的文本模型 `kinfra-text-embedding-0.6b`（1024 维）和 `kinfra-text-embedding-4b`（2560 维）通过 `/v1/embeddings` 提供，每条文本最多 2000 个字符；维度固定，因此该服务商的嵌入配置拒绝 `dimensions`（`without_dimensions()`），页面只记录了 `float` 向量。回复额外带有包含文本、图片和视频 Token 的 `usage.prompt_tokens_details`，保留在原始用量中。多模态的 `kinfra-vl-embedding-*` 在 `/v1/embeddings/multimodal` 为所有输入返回一个向量，不被使用。

### Venice

来源：Venice 的 [OpenAPI document](https://docs.venice.ai/swagger.yaml) 和[嵌入指南](https://docs.venice.ai/guides/features/embeddings)（2026-11-14 阅读），以及 `fixtures/openai_embeddings/providers/venice/`：另一个项目录制的测试所公开的回复（向量截取为前三个值），以及在没有有效密钥的情况下实时返回的密钥错误。Venice 的九个嵌入模型通过 `/v1/embeddings` 提供。`dimensions` 只对接受自定义维度的模型有效，例如 `text-embedding-qwen3-8b` 和 `text-embedding-3-large`；对其他模型，Venice 会自己拒绝它，就像拒绝它不认识的字段和作为输入的 Token 数组一样。错误以 `{"error": "<文本>"}` 返回，并以 OpenAI 的格式、按状态码对应的类型到达应用。


### Jina AI

来源：Jina AI 的 [OpenAPI 文档](https://api.jina.ai/openapi.json)（`info.version` `2026.10.13.1624`：`EmbeddingsV3Request`、`EmbeddingsV5Request`、`EmbeddingResponse`、`ErrorResponse`）和 [API 参考](https://docs.jina.ai/api.md)（2026-11-14 阅读），以及 `fixtures/openai_embeddings/providers/jina/`：来自该文档示例的请求、根据其 schema 构建的回复、实际返回的密钥被拒绝错误，以及公开的模型列表。Jina AI 的配置（`EmbeddingsProfile::JINA`）将 `encoding_format` 写为 `embedding_type`（`with_encoding_as`），并拒绝同时设置两者的应用；它还拒绝 `user`（`without_user()`）和作为输入的 token ID（`without_token_inputs()`），Jina 的任何 schema 都没有它们；Jina 先校验密钥再校验请求体，因此无法录制它自己是否会拒绝它们。`dimensions` 保持原名。`task`、`normalized`、`truncate`、`late_chunking` 以及 Jina schema 中的其他字段是 extras，按原样发送。Jina 的对象输入（例如 `{"image"}`）不是有效的 OpenAI 输入，会被此编解码器拒绝。编解码器读取 `usage.prompt_tokens`；对于文本，它等于 `total_tokens`。错误以 `{"detail", "code", "request_id"}` 返回；编解码器将 `detail` 读作消息，并在错误码比状态码说明更多时由 `code` 决定类型，因此 `AUTHZ_INSUFFICIENT_BALANCE`（403）是计费错误。模型列表的 ID 带有 `jina-ai/` 前缀，而请求中不带，因此该列表是不完整的。

### Voyage AI

来源：MongoDB 关于 Atlas Embedding and Reranking API 的 [OpenAPI 文档](https://www.mongodb.com/docs/api/doc/atlas-embedding-and-reranking-api.json)（版本 1.1，`/embeddings`）和 Voyage AI 的[错误码](https://docs.voyageai.com/docs/error-codes)（2026-11-14 阅读），以及 `fixtures/openai_embeddings/providers/voyage/`：Anthropic [嵌入指南](https://platform.claude.com/docs/en/build-with-claude/embeddings)公开的请求和回复（向量截取为所示的两个值）、根据 schema 构建的 base64 回复，以及在没有有效密钥时实际返回的错误。Voyage AI 会以 400 拒绝它不认识的任何字段，因此它的配置（`EmbeddingsProfile::VOYAGE`）将 `dimensions` 写为 `output_dimension`，并拒绝 256、512、1024 和 2048 以外的尺寸（`with_dimensions_as`），拒绝 `user`（`without_user()`）和作为输入的 token ID（`without_token_inputs()`），并且不发送 `encoding_format: "float"`，因为 Voyage AI 只接受 `base64`，默认返回浮点数（`without_float_encoding()`）。`input_type`、`truncation` 和 `output_dtype` 是 extras，按原样发送。回复只包含 `usage.total_tokens`，编解码器将其读作输入 token，OpenAI 应用同时以 `prompt_tokens` 收到它。错误以 `{"detail": "<文本>"}` 返回，并以 OpenAI 的格式和该文本到达应用。Voyage AI base64 向量的字节序没有记载；它们按 Voyage AI 发送的原样传递。

### Baidu Qianfan

来源：千帆的[向量](https://cloud.baidu.com/doc/qianfan-api/s/qmwbl45cf)参考（2026-11-14 阅读），以及 `fixtures/openai_embeddings/providers/qianfan/`：参考文档中的请求和回复（省略其中被删节的向量值）以及实际返回的密钥被拒绝错误。千帆在服务商的 API 根路径下提供 `/v2/embeddings`，只返回 `float` 向量；其模型尺寸固定，因此该配置拒绝 `dimensions`（`without_dimensions()`）。回复额外带有 `id` 和 `created`，作为 extras 往返。

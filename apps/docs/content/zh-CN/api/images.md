---
title: 图片 API
description: 通过 Kaeso 使用 OpenAI 的 Images API 生成和编辑图片，适用于所有能生成图片的服务商。
order: 5
---

应用通过 Kaeso，使用 OpenAI 的 Images API 和 OpenAI 官方 SDK 生成和编辑图片。Kaeso 按模型所属服务商自己的形式发送每个请求，回复以 OpenAI 的形式返回。

```bash tab="curl"
curl https://kaeso.example.com/v1/images/generations \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "gpt-image-2", "prompt": "A lighthouse at dusk, watercolor", "size": "1024x1024"}'
```

```python tab="Python"
import base64
import os
from openai import OpenAI

client = OpenAI(base_url="https://kaeso.example.com/v1", api_key=os.environ["KAESO_API_KEY"])

image = client.images.generate(
    model="gpt-image-2",
    prompt="A lighthouse at dusk, watercolor",
    size="1024x1024",
)
with open("lighthouse.png", "wb") as f:
    f.write(base64.b64decode(image.data[0].b64_json))
```

```ts tab="TypeScript"
import { writeFile } from "node:fs/promises";
import OpenAI from "openai";

const client = new OpenAI({ baseURL: "https://kaeso.example.com/v1", apiKey: process.env.KAESO_API_KEY });

const image = await client.images.generate({
  model: "gpt-image-2",
  prompt: "A lighthouse at dusk, watercolor",
  size: "1024x1024",
});
await writeFile("lighthouse.png", Buffer.from(image.data[0].b64_json!, "base64"));
```

先把图片模型加入项目的目录（[模型和别名](../console/models-and-aliases.md)）。与其他端点一样，任何[模型名称](model-api.md#模型名称)或别名都可以使用。

## 端点

| 方法和路径 | 作用 |
| --- | --- |
| `POST /v1/images/generations` | 根据提示词生成图片（`client.images.generate`） |
| `POST /v1/images/edits` | 根据给定图片和提示词生成图片，可以是上传（`multipart/form-data`），也可以是带 `image_url` 或 `file_id` 组成的 `images` 的 JSON（`client.images.edit`） |
| `POST /v1/images/variations` | 对所有模型都返回 400：OpenAI 已停用变体，其他服务商也不提供。请改为把图片连同提示词发送到 `/v1/images/edits`。 |

错误使用 OpenAI 的错误格式。最大请求体（包括上传文件）为 `body_limits.images`，默认 64 MiB（[配置](../self-hosting/configuration.md)）。

## 编辑图片

上传要修改的图片；如果服务商接受遮罩，再上传一张遮罩，其透明区域标出要修改的部分：

```python tab="Python"
image = client.images.edit(
    model="gpt-image-2",
    image=[open("room.png", "rb")],
    mask=open("mask.png", "rb"),
    prompt="Add a reading lamp next to the sofa",
)
```

```ts tab="TypeScript"
import { createReadStream } from "node:fs";

const image = await client.images.edit({
  model: "gpt-image-2",
  image: [createReadStream("room.png")],
  mask: createReadStream("mask.png"),
  prompt: "Add a reading lamp next to the sofa",
});
```

Kaeso 把上传文件以上传形式发送给 OpenAI，对只接受 JSON 编辑的服务商则以带 data URL 的 JSON 发送。Kaeso 从不转换或缩放图片。

## 流式接收部分图片

设置 `stream: true` 后，OpenAI 会在绘制过程中发送部分图片，最多 `partial_images` 张（0 到 3），然后发送完成的图片：

```python
stream = client.images.generate(model="gpt-image-2", prompt="A red fox", stream=True, partial_images=2)
for event in stream:
    print(event.type)
```

不支持图片流式的服务商会收到完整请求。Kaeso 把它们的回复写成每张图片一个 `image_generation.completed` 事件，与 OpenAI 在 `partial_images` 为 0 时的做法相同。向这类服务商请求部分图片会得到 400，`param` 为 `partial_images`。

## 服务商

2026-11-08 查阅了每个内置服务商关于图片生成的文档。服务商以各自的形式提供下列模型。对模型所属服务商不接受的参数，Kaeso 会在发送任何内容之前拒绝，并在 `param` 中写明该参数。

| 服务商 | 生成 | 编辑 | 模型 | 来源 |
| --- | --- | --- | --- | --- |
| OpenAI | 支持，可流式 | 上传或 JSON，支持遮罩 | `gpt-image-2.6-sunburst`、`gpt-image-2.6-flare`、`gpt-image-2.5-sunburst`、`gpt-image-2.5-flare`、`gpt-image-2`、`gpt-image-1.5`、`gpt-image-1-mini`、`chatgpt-image-latest` | [Image generation](https://developers.openai.com/api/docs/guides/image-generation) |
| SpaceX | 支持 | 最多 5 张图片，不支持遮罩 | `grok-imagine-image-2.0`、`grok-imagine-image` | [Images](https://docs.x.ai/developers/rest-api-reference/inference/images) |
| Google AI Studio | 支持 | 提示词中的图片，不支持遮罩 | `gemini-nano-banana-2.1`、`gemini-3.1-flash-image`、`gemini-3.1-flash-lite-image`、`gemini-3-pro-image`、`gemini-2.5-flash-image` | [Image generation](https://aistudio.google.com/docs/image-generation) |
| Gemini Enterprise Agent Platform | 支持 | 提示词中的图片，不支持遮罩 | 相同的 Gemini 图片模型 | [Image generation](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/capabilities/image-generation) |
| OpenRouter | 支持，OpenAI 的模型可流式 | 作为参考图片 | 其图片目录，例如 `openai/gpt-image-2` 和 `google/gemini-3.1-flash-image` | [Image generation](https://openrouter.ai/docs/guides/overview/multimodal/image-generation) |
| Vercel | 支持 | 上传或 JSON，模型接受时支持遮罩 | 其图片模型，例如 `openai/gpt-image-2` 和 `bfl/flux-2-pro` | [Image generation](https://vercel.com/docs/ai-gateway/capabilities/image-generation/openai) |
| DigitalOcean | 支持 | 不支持 | `stable-diffusion-3.5-large`、`openai-gpt-image-2` | [Generate images](https://docs.digitalocean.com/products/inference/how-to/generate-images-from-text-prompts/) |
| Together AI | 支持 | 通过链接提供一张图片 | 其图片模型，例如 `black-forest-labs/FLUX.2-pro` | [Create image](https://docs.together.ai/reference/post-images-generations) |
| QwenCloud | 支持，`wan2.6-image` 除外 | Qwen-Image 2.1 最多 10 张，其他 Qwen-Image 模型 3 张，Wan 2.7 为 9 张，Wan 2.6 为 1 到 4 张，Z-Image 和 Wan 文生图模型不支持；不支持遮罩 | OpenAI 兼容模式：`qwen-image-3.0-pro`、`qwen-image-3.0`、`qwen-image-2.1-pro`；DashScope：`qwen-image-2.1-turbo`、`qwen-image-2.0-pro`、`qwen-image-2.0`、`wan2.7-image-pro`、`wan2.7-image`、`wan2.6-image`、`wan2.6-t2i`、`wan2.5-t2i-preview`、`wan2.2-t2i-plus`、`wan2.2-t2i-flash`、`wan2.1-t2i-plus`、`wan2.1-t2i-turbo`、`z-image-turbo` | [OpenAI-compatible text-to-image](https://docs.qwencloud.com/api-reference/image-generation/qwen-text-to-image-openai), [Qwen-Image](https://docs.qwencloud.com/api-reference/image-generation/qwen-text-to-image), [Wan 2.7 Image](https://docs.qwencloud.com/api-reference/image-generation/wan27-image-gen-edit/synchronous), [Wan 2.6 Image](https://docs.qwencloud.com/api-reference/image-generation/wan26-image-gen-edit/synchronous), [Wan text-to-image](https://docs.qwencloud.com/api-reference/image-generation/wan-text-to-image-v2/synchronous), [Z-Image](https://docs.qwencloud.com/api-reference/image-generation/z-image) |
| Z.ai | 支持，每次请求一张图片 | 不支持 | `glm-image` | [Generate image](https://docs.z.ai/api-reference/image/generate-image) |
| MiniMax | 支持 | 不支持 | `image-01` | [Text to image](https://platform.minimax.io/docs/api-reference/image-generation-t2i) |
| Mistral | 不支持：图片只作为其智能体的工具提供 | 不支持 | — | [Image generation tool](https://docs.mistral.ai/studio/agents/agent-tools/image_generation) |
| ElevenLabs | 支持，每个请求一张图片；Kaeso 等待生成完成（`/v1/flows/image`） | 按模型最多 5、10 或 14 张图片，以上传或素材形式；GPT Image 支持蒙版 | `gpt-image-2.5-sunburst`、`gpt-image-2.5-flare`、`gpt-image-2`、`gpt-image-1.5`、`gpt-image-1`、`gemini-3.1-flash-image`、`gemini-3.1-flash-lite-image`、`gemini-3-pro-image`、`gemini-2.5-flash-image`、`bytedance-seedream-5-pro`、`bytedance-seedream-5-lite` | [图片和视频指南](https://elevenlabs.io/docs/eleven-api/guides/cookbooks/image-and-video) |
| fal | 支持，FLUX 每次 1 到 4 张，Seedream 1 到 6 张；Kaeso 等待队列完成 | `bytedance/seedream/v5.5/edit` 最多 10 张图片，上传或链接；不支持蒙版 | `fal-ai/flux/dev`、`fal-ai/flux/schnell`、`fal-ai/flux-pro/v1.1`、`bytedance/seedream/v5.5/text-to-image`、`bytedance/seedream/v5.5/edit` | [Queue API](https://fal.ai/docs/documentation/model-apis/inference/queue)、每个模型的 OpenAPI 文档 |
| Replicate | 支持，FLUX.1 上 1 到 4 张，Seedream 4.5 上最多 15 张，其他模型一张；Kaeso 等待 prediction 完成 | Seedream 4.5 和 Nano Banana Pro 上最多 14 张图片，上传或链接；不支持蒙版 | `black-forest-labs/flux-schnell`、`black-forest-labs/flux-dev`、`black-forest-labs/flux-1.1-pro`、`bytedance/seedream-4.5`、`google/nano-banana-pro` | [HTTP API](https://replicate.com/docs/reference/http)，各模型的 schema |
| Anthropic、DeepSeek、Groq、Cohere、Ollama Cloud、Moonshot、Cerebras | 服务商不提供 | — | — | 各服务商的 API 参考 |
| Fireworks AI、Nebius Token Factory、SambaNova、Scaleway、Hugging Face、NVIDIA、Baseten、SiliconFlow | 不通过 Kaeso 提供 | — | — | [支持的服务商](../concepts/supported-providers.md) |

Google 已停用 Imagen，因此 Kaeso 只调用 Gemini 图片模型。只有 Google 尺寸表中列出的尺寸才能传给它们，例如 `1024x1024`（`1K` 下的 `1:1`）。其他尺寸请发送 `aspect_ratio` 和 `resolution`。

fal 以其存储上的链接回答，链接至少保留 7 天；对于 `response_format: "b64_json"`，Kaeso 请求 fal 返回 data URI（`sync_mode`），因此无需下载。FLUX.1 的安全检查器会用一张黑色图片回答被标记的图片，Kaeso 将其转为内容过滤错误。

SpaceX 用 `aspect_ratio` 和 `resolution` 代替 `size`。Z.ai 只返回链接，30 天后过期，因此在那里 `response_format: "b64_json"` 会得到 400。QwenCloud 也返回链接，有效期 24 小时。对于 `b64_json`，Kaeso 只通过 https 从 QwenCloud 的结果主机（`dashscope-*.aliyuncs.com`）下载这些链接，不带服务商密钥，不跟随重定向，并受服务商回复上限和请求超时的限制。Gemini 和 OpenRouter 只返回 base64，因此在它们那里 `response_format: "url"` 会得到 400。

QwenCloud 的 OpenAI 兼容模式只提供 Qwen-Image 3.0 和 2.1 Pro，因此它的其他图片模型发往它自己的 DashScope API，该 API 在 Wan 上接收 `resolution`（`1K`、`2K`、`4K`）。它的 2.6 之前的 Wan 文生图模型只以任务方式生成图片：Kaeso 启动任务，并在请求的超时内等待图片，因此应用在同一个请求中拿到图片。Qwen-Image 3.0 按 QwenCloud 报告的档位 `1K` 或 `2K` 计费；应用发送 `prompt_extend: true` 时，Z-Image 按每张图片两倍的价格计费，与 QwenCloud 的计费一致。除非应用发送 `watermark: true`，它的模型都不加水印。

Replicate 以 `replicate.delivery` 上的链接回复，并在 prediction 结束一小时后删除，与 OpenAI 自己的图片链接一小时后过期相同。对于 `b64_json`，Kaeso 只通过 https 从 `replicate.delivery` 及其子域下载，与 QwenCloud 相同。FLUX.1 用 `aspect_ratio` 代替 `size`，Nano Banana Pro 用 `aspect_ratio` 和 `resolution`（`1K`、`2K` 或价格更高的 `4K`）；FLUX1.1 [pro] 和 Seedream 4.5 也接受 `size`。

OpenAI 的 Images API 只接受 API 密钥。如果项目的 OpenAI 密钥是 [ChatGPT 账户](../console/provider-keys.md#使用-chatgpt-账户登录)，Kaeso 会在发送任何内容之前返回 400：“A ChatGPT account can't make images. Use an API key for OpenAI in this project instead.”。

[OpenAI Images 映射](../development/kpp/openai-images.md)列出了每个参数以及各服务商如何接收它；[DashScope](../development/kpp/dashscope.md) 列出了 QwenCloud 自己的 API。

## 费用和日志

当服务商报告图片 Token 时（如 OpenAI 和 Google），Kaeso 按 KPMR 中模型的图片价格计费。其余部分按 Token 价格计费。按图片或按百万像素计费的服务商使用 KPMR 中的按单位价格。价格可能取决于图片风格，例如 Recraft 的 `vector_illustration`，Kaeso 从 `style` 或 Vercel 的 `providerOptions.<provider>.style` 读取；也可能取决于图片的像素数，例如 Seedream 5.0 Pro 在 2.61 百万像素以内的价格。

当请求没有指明价格所依据的尺寸、质量、分辨率或风格时，按所列最低价格计费。那是服务商的默认档。尺寸未知的图片按没有像素上限的价格计费。KPMR 标记为估算的价格在模型详情中显示为估算。支出预算会在发送前为每个请求预留最贵的情况。

请求日志显示端点（例如 `images/edits`）、发送和生成的图片数量，以及尺寸和质量。除非组织和项目都[保留媒体](../console/log-retention.md#请求和回复中的媒体)，否则上传内容只记录其字段，每张图片只记录媒体类型和大小，模型生成的图片也是如此。

## Responses 中 OpenAI 的图片工具

Responses 应用可以给 OpenAI 模型提供 `image_generation` 工具。Kaeso 在应用和 OpenAI 之间原样传递该工具、其 `image_generation_call` 项及其流式事件。其他服务商无法运行 OpenAI 的工具，因此带该工具发送给其他服务商的请求会得到 400。

## 后续步骤

- [试验场](../console/playground.md)：在编写代码之前，先在控制台中试用图片模型。
- [模型 API](model-api.md)：查阅每个端点、请求头和模型名称。
- [请求日志](../console/request-logs.md)：查找图片请求及其费用。
- [支持的服务商](../concepts/supported-providers.md)：了解 Kaeso 调用哪些服务商以及如何添加它们的密钥。

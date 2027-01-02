---
title: 自定义服务商
description: 将您自己的服务器，例如自托管的 vLLM 或内部代理，添加为组织的服务商。
order: 18
---

自定义服务商是组织自行添加的服务器，例如自托管的 vLLM、Ollama、LM Studio、TGI 或 SGLang，或者内部代理。Kaeso 以它已支持翻译的 API 格式调用该服务器。应用调用其模型的方式与调用任何[支持的服务商](../concepts/supported-providers.md)相同，可使用任意格式，并遵循相同的规则。

## 添加自定义服务商

1. 在**服务商**页面上打开**自定义服务商**，选择**添加自定义服务商**。
2. 选择服务器运行的软件，例如 **vLLM**、**Ollama** 或 **LM Studio**（[服务器软件](model-servers.md#服务器软件)），或选择**其他服务器或代理**。
3. 填写服务器的**基础 URL**，例如 `https://vllm.example.com/v1`，以及它的 **API 密钥**。服务器不使用密钥时，请将密钥留空。
4. 选择**检测设置**。Kaeso 会向服务器询问如何调用它（[Kaeso 检测的内容](#kaeso-检测的内容)）。
5. 检查 Kaeso 检测到的内容：**名称**、**ID**、**基础 URL**、**服务器**、**API 格式**和**其他 API 格式**、它是否**同时提供嵌入**或**支持 Token 计数**，以及它接收**密钥**的方式。修改不正确的内容。
6. 选择**添加自定义服务商**。Kaeso 会先向服务器核实您修改过的设置，然后添加该服务商，并将密钥保存为它的服务商密钥。

如果没有**添加服务商密钥**权限，Kaeso 只用该密钥检测设置；拥有该权限的人可以在**服务商密钥**中添加它（[服务商密钥](provider-keys.md)）。最后将该服务商的模型添加到项目中（[添加其模型](#添加其模型)）。

**ID** 以服务器的主机名为起点；对于 `localhost`、`10.0.0.5` 或 `host.docker.internal` 这类地址，则以其软件名称为起点，并在您修改之前跟随名称生成。模型名称以它开头，例如 `research-vllm/llama-3.3-70b`，且它不可更改。ID 由小写字母和数字组成，中间用单个连字符分隔，最多 40 个字符。它不能是内置服务商的 ID，也不能是 [KPMR](../kpmr/index.md) 中列出的服务商的 ID，因为 Kaeso 将来可能内置该服务商。每个组织的 ID 相互独立，因此两个组织都可以有 `research-vllm`。

与所有服务商一样，Kaeso 会在基础 URL 后加上格式的路径，例如 `/v1/chat/completions`。因此它会去掉末尾的 `/v1` 或粘贴进来的端点，例如 `/v1/chat/completions`，并为没有协议的地址补上 `https://`。`/v1` 之前的路径会保留：`https://proxy.example.com/llm/v1` 接收的请求地址为 `https://proxy.example.com/llm/v1/chat/completions`。API 不在 `/v1` 之下的服务器暂时无法添加；只有[决策](#决策)可以使用自己的路径。

## Kaeso 检测的内容

Kaeso 使用不产生费用的请求来查找设置。它查询服务器的模型列表 `GET /v1/models`，分别以 `Authorization: Bearer` 和 `x-api-key` 发送密钥。然后它向每种格式的路径发送空的请求体，服务器会在生成或计费之前拒绝这类请求。

| 设置 | Kaeso 如何检测 |
| --- | --- |
| 密钥 | 模型列表接受的方式；Anthropic 形式的列表优先使用 `x-api-key`。没有密钥时为**不使用密钥**。 |
| API 格式 | 列表的形式以及有响应的路径：`/v1/chat/completions`、`/v1/responses` 或 `/v1/messages`。提供 Chat Completions 的服务器会使用它，即使它也提供 Responses。以 Anthropic 形式列出模型的服务器使用 Messages。如果 Chat Completions 的路径有响应，且它的 OpenAI 形式列表在 `supported_endpoint_types` 中表明部分模型只接受 Chat Completions、没有模型只接受 Messages，则使用 Chat Completions。 |
| 其他 API 格式 | 其余路径中哪些以同一密钥有响应。如果其中一些拒绝 `x-api-key`，而接受 `Authorization: Bearer` 的更多，则 Kaeso 对所有格式都使用后者。 |
| 同时提供嵌入 | `/v1/embeddings` 是否有响应。 |
| 支持 Token 计数 | 对于 Responses 和 Messages，`/v1/responses/input_tokens` 或 `/v1/messages/count_tokens` 是否有响应。 |
| 服务器 | 仅限**其他服务器或代理**：模型列表给出的所有者，例如 `vllm` 或 `sglang`；`server` 响应头，例如 llama.cpp 的；或对软件自身端点发送的免费 GET 请求：Ollama 为 `/api/version`，Text Generation Inference 为 `/info`，LocalAI 为 `/version`。没有匹配时为**其他服务器或代理**。 |
| 模型 | 列表给出的 ID，以及列表提供的上下文窗口和输出上限。 |

没有模型列表的服务器，Kaeso 会通过有响应的路径来识别。如果 Kaeso 无法连接服务器、服务器拒绝了密钥，或它的响应不属于 Kaeso 支持的任何格式，对话框会在需要修改的字段旁说明原因，且不会添加任何内容。

## 选择格式

Kaeso 会选择它检测到的格式。如需修改，请选择您的服务器所使用的格式：

| 您的服务器 | API 格式 |
| --- | --- |
| vLLM、Ollama、LM Studio、TGI、SGLang 以及大多数 OpenAI 兼容服务器 | OpenAI Chat Completions |
| 提供 OpenAI `POST /v1/responses` 的服务器或代理 | OpenAI Responses |
| 提供 Anthropic `POST /v1/messages` 的服务器或代理 | Anthropic Messages |

服务器可以支持不止一种格式（[提供多种格式的网关](#提供多种格式的网关)）。除格式外，您还需指定它提供的其他功能：

- **同时提供嵌入。** 当服务器以 OpenAI 的格式响应 `POST /v1/embeddings` 时开启。它的嵌入模型随后为 `/v1/embeddings` 提供服务。
- **支持 Token 计数。** 只有 Responses 和 Messages 提供 Token 计数端点，即 `/v1/responses/input_tokens` 和 `/v1/messages/count_tokens`。仅当您的服务器能响应该端点时才保持开启。提供多种格式时，每种格式都有自己的开关。关闭时，Kaeso 会以自己的估算回答其模型的计数请求（[Token 计数](../concepts/providers.md)）。

对于**其他服务器或代理**，Kaeso 使用原样的格式通信。它知道每个内置服务商与其格式的差异，例如 Mistral 拒绝哪些字段，但无法得知您的服务器的差异。您的服务器不接受的字段，会以您的服务器自己的错误返回。对于 Kaeso 了解的软件，它会像对内置服务商一样调整请求（[服务器软件](model-servers.md#服务器软件)）。格式无法承载的字段，Kaeso 会像对任何服务商一样拒绝（[Kaeso 拒绝的内容](../concepts/format-translation.md#kaeso-拒绝的内容)）。

### 提供多种格式的网关

网关通常支持不止一种格式，例如以 Anthropic Messages 提供 Claude 模型，以 OpenAI Chat Completions 提供其余模型。请在**其他 API 格式**下勾选其余格式。所有格式共用基础 URL 和密钥发送方式，因此如果服务器对其中一种格式以不同方式接收密钥，则需要为该格式另外添加一个自定义服务商。

每个模型在**发送格式**下指定 Kaeso 以哪种格式发送它，与应用使用的格式无关。您添加的模型默认使用服务商的 **API 格式**。如果服务商的列表在 `supported_endpoint_types` 中说明了模型接受哪些格式，则默认使用其中一种：Claude 模型使用 Anthropic Messages，其余模型使用服务商所具有的第一种。

选择另一种 **API 格式**时，所有项目中以旧格式发送的模型都会改用新格式，审计日志会记录其数量。如果新格式之前已在**其他 API 格式**下勾选，则旧格式会取代它的位置，模型不会改动。

要关闭**其他 API 格式**中的某一种，请先更改以该格式发送的模型；在此之前，Kaeso 会拒绝更改，并指出其中一个模型。

## 媒体 API

自定义服务商还可以在其基础 URL 上提供 OpenAI 的媒体 API。打开服务器会应答的每一项；之后 Kaeso 会把该 API 中发给这个服务商模型的请求，以 OpenAI 自己的格式发到那里：

| 开关 | 您的服务器应答 | 应用调用 |
| --- | --- | --- |
| **提供图片** | `POST /v1/images/generations` 和 `/v1/images/edits` | [Images API](../api/images.md) |
| **提供语音** | `POST /v1/audio/speech` | [Audio API](../api/audio.md) 的语音 |
| **提供转写** | `POST /v1/audio/transcriptions` 和 `/v1/audio/translations` | Audio API 的转写和翻译 |
| **提供视频** | `/v1/videos` 下 OpenAI 的 Videos API | [Videos API](../api/videos.md) |

为 Kaeso 认识的服务器软件新建服务商时，会默认打开该软件文档所列的 API：LocalAI 为图片、语音和转写，Xinference 为图片、语音和转写，vLLM 为转写。检测从不尝试这些 API，因为一次测试请求就会生成图片或声音。某个 API 关闭时，Kaeso 会以 400 拒绝该服务商的模型用于此 API，并说明需由管理员打开。自定义服务商的媒体模型需要填写其模态和按单位计的价格，例如按图片或按每分钟音频（[添加其模型](#添加其模型)）。

## 决策

自定义服务商也可以做决策：回答是非题、选择题和评分题（[决策 API](../api/decisions.md)）。检测从不开启决策，因为要查明这一点就得提出一个问题，而托管服务器会为此计费。请开启**提供决策**，并说明您的服务器如何接收决策请求：

- **决策格式。** **System One**，即 TypeSafe 的格式，包含 `state` 和 `questions` 映射；或 **OpenAI Decisions**，包含 `input` 和 `questions` 列表。
- **决策路径。** Kaeso 在基础 URL 下发送决策请求的位置。初始为 `/v1/systemone` 或 `/v1/decisions`，可以使用任意路径，例如 `/decisions/v1/systemone`。
- **图片。** 仅适用于 System One：**放在 assets 映射中**，与 TypeSafe 相同；**放在 state 中**，作为图片部分，与 OpenRouter 和 Perplexity 相同；**放在 images 列表中**，即顶层由 data URL 组成的 `images` 列表，与 Cloudflare、vLLM 和 llama.cpp 相同；或**不支持图片**，带图片的请求会在发送任何内容之前被拒绝。OpenAI Decisions 有自己放置图片的位置。

之后，应用可以用三种格式中的任意一种调用该服务商的决策模型，地址为 `/v1/decisions`、`/v1/systemone` 或 `/v1beta/decisions`，Kaeso 会按您选择的格式写出每个请求。添加此类模型时，在**输出**下选择**决策**，并填写其输入和输入价格（[决策模型](models-and-aliases.md#决策模型)）。在决策关闭期间，此类模型无法添加，发往它的请求会返回 400：“The custom provider `…` has no Decisions API turned on; an org admin turns it on under Providers.”

| 服务器 | 决策格式 | 决策路径 | 图片 |
| --- | --- | --- | --- |
| vLLM 0.32 或更高版本 | System One | `/v1/systemone` | 放在 images 列表中 |
| llama.cpp | System One | `/v1/systemone` | 放在 images 列表中 |
| Ollama 0.35 或更高版本 | System One | `/v1/systemone` | 不支持图片 |
| LM Studio 0.4.26 或更高版本 | System One，或 `/v1/decisions` 上的 OpenAI Decisions | `/v1/systemone` | 不支持图片 |
| Nace（Drex） | System One | `/v1/systemone` | 放在 assets 映射中 |
| Liquid | System One | `/decisions/v1/systemone` | 放在 images 列表中 |
| Inception（Mercury Decide） | System One | `/v1/decisions` | 不支持图片 |

标为**不支持图片**的行表示 Kaeso 尚不知道该服务器在何处接收图片；带图片的请求会被拒绝，而不是发送到服务器会丢弃图片的位置。Microsoft Foundry 在 `/providers/microsoft/v1/systemone` 以 System One 提供 Microsoft-Decision-1，模型 ID 为部署名称，不支持图片。它只接受 `api-key` 请求头中的密钥或 Microsoft Entra ID 令牌，而自定义服务商目前两者都无法发送，因此暂时无法添加 Foundry。

## 服务器软件

指定了 **服务器** 的自定义服务商（例如 Ollama、vLLM 或 llama.cpp）会在每个请求上自动处理该软件的差异。[自托管模型服务器](model-servers.md)列出 Kaeso 了解的服务器、它们的端口和密钥，以及如何访问网关所在机器上的服务器。

## Kaeso 无法得知的内容

KPMR 不了解您的服务器，而模型列表只给出模型的少数几项值。添加模型时，Kaeso 会填入它能找到的内容，其余由您提供：

- **价格。** 输入和输出价格；如果服务器会报告缓存的 Token，还需填写缓存价格；如果模型会搜索网页，还需填写每次网页搜索价格。对于指定了[服务器软件](model-servers.md#服务器软件)的服务商，价格从 `0` 开始，因为这些软件不按 Token 收费；如需按硬件成本计入预算，请设置您自己的价格。如果网关在其模型列表中给出价格，Kaeso 会填入这些价格（[列表中的价格](#列表中的价格)）。它从不填入 KPMR 中的价格，因为那属于其他服务商。Kaeso 按这些价格对每个请求计费，并据此执行预算（[限额和预算](limits-and-budgets.md)）。对于不按 Token 付费的服务器，请填写 `0`。
- **限制。** 上下文窗口和输出上限，取自模型列表，否则取自 KPMR 中的同名模型。模型列表中的输出上限采用 OpenRouter 的写法（`max_completion_tokens`，也可位于 `top_provider` 下）。上下文窗口可以是 OpenRouter 和 LM Studio 的写法（`context_length`）、vLLM、SGLang 和 TabbyAPI 的写法（`max_model_len`）、llama.cpp 的写法（`meta.n_ctx`，即服务器运行时的上下文）或 Docker Model Runner 的写法（`dmr.context_window`）。Kaeso 将其用于预算，并用于补全 Messages 所要求的输出上限。
- **能力。** 输入、输出、工具调用、推理、结构化输出、温度和推理强度等级，取自 KPMR 中的同名模型。请求需要模型不具备的能力时，Kaeso 会在调用您的服务器之前拒绝它。

这些值会保持您设置的样子，之后不会自动更新。

### 列表中的价格

Kaeso 只读取一种形式的价格，即 [OpenRouter 模型列表](https://openrouter.ai/docs/api-reference/models/get-models)的形式，OrcaRouter 等网关也使用它：`pricing.prompt` 和 `pricing.completion` 为十进制文本，单位是每 Token 美元。同时读取缓存价格、`web_search` 中以美元计的每次网页搜索价格，以及 `overrides` 或 `tiers` 中长提示词的更高价格。对话框会在每个采用的值下方注明它来自服务商的列表。添加模型前，您可以更改其中任何一个。

单位错误的价格会导致错误的账单，因此只要单位存疑，Kaeso 就不采用任何价格：

- 价格是数字而非文本，条目注明了单位或美元以外的货币，或价格为 `-1`，即表示价格会变化。
- 列表中有模型的价格将超过每百万 Token 1,000 美元。这说明列表使用了其他单位，其中的价格一概不采用。
- 价格比 KPMR 中同一模型的价格高出或低于 50 倍以上，或者在 KPMR 中收费的模型价格为 `0`。如果 KPMR 已知的大多数模型都是如此，则列表中的价格一概不采用。
- 该模型有不为 0 的按请求价格。

如果每次网页搜索价格不是文本、为 `0` 或 `-1`，或高于 1 美元（即每千次搜索的价格），则只略去这一项。

有些列表还包含其他价格，例如模型生成的图片或按一天中的时段计价。Kaeso 会列出它无法计入的价格。

## 添加其模型

在项目的**模型**页面上选择**添加模型**。自定义服务商与内置服务商一起出现在服务商列表中。选择您的服务商后，对话框会使用项目的密钥查询服务器的模型列表 `GET /v1/models`，并列出服务器给出但目录中尚未包含的 ID。

选择一个 ID，或选择**输入模型 ID**，然后检查模型的各项值。Kaeso 会填入列表给出的限制，以及 KPMR 以相同名称收录的模型的各项值，比较时忽略大小写和 `/` 前的所有者：`meta-llama/Llama-3.3-70B-Instruct` 会采用 `meta-llama/llama-3.3-70b-instruct` 的值。请检查价格；如果列表没有给出，则由您填写。对于指定了服务器软件的服务商，价格从 `0` 开始。如果列表查询失败，对话框会说明原因，由您手动输入 ID。添加模型需要项目中的**管理模型**权限（[模型和别名](models-and-aliases.md)）。

之后，应用以模型名称调用该模型，名称前加上服务商的 ID：

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "research-vllm/llama-3.3-70b",
    "messages": [{"role": "user", "content": "Write a haiku about gateways."}]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)
completion = client.chat.completions.create(
    model="research-vllm/llama-3.3-70b",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});
const completion = await client.chat.completions.create({
  model: "research-vllm/llama-3.3-70b",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

回复的 `kaeso-provider` 响应头、请求日志和用量都以 ID 标识该服务商。实例的指标将所有自定义服务商统计为 `custom`。

### 添加嵌入模型

**同时提供嵌入**的服务商用它的嵌入模型响应 `/v1/embeddings`。像添加其他模型一样添加一个，并把它的**输出**设为**嵌入**、**发送格式**设为 **OpenAI Embeddings**。它需要输入、上下文和输入价格，不需要输出上限；把输出价格设为 `0`。通过 [Platform API](../api/platform-api.md)，同一个模型是这样的：

```bash
curl -s "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/models" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{
    "provider": "research-vllm",
    "model_id": "bge-m3",
    "custom": true,
    "overrides": {
      "input_modalities": ["text"],
      "output_modalities": ["embedding"],
      "context_limit": 8192,
      "input_price": "0",
      "output_price": "0",
      "egress_dialect": "openai_embeddings"
    }
  }'
```

## Kaeso 可访问的地址

Kaeso 会在 DNS 解析之后检查每一次连接自定义服务商的地址，而不只是在添加时检查。它会拒绝私有、环回、链路本地和云元数据地址，例如 `10.0.0.5`、`127.0.0.1` 和 `169.254.169.254`，除非实例允许该网络。明文 `http` 只能访问实例允许的网络。Kaeso 不会跟随自定义服务商的重定向，并且不通过代理调用它。

添加位于此类地址的服务商会失败，提示“`base_url` 指向此实例不允许的地址。”对于 `localhost` 和 `host.docker.internal`，Kaeso 会说明什么地址可用（[访问网关所在机器上的服务器](model-servers.md#访问网关所在机器上的服务器)）。如果某个地址之后不再被允许，发往它的请求会以 502 失败：“The custom provider `…` is at an address this install does not allow; ask its operator.”运维人员通过 `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` 允许网络（[配置](../self-hosting/configuration.md#自定义服务商)）。

> [!WARNING]
> 能够管理自定义服务商的人，决定了 Kaeso 将服务商密钥和应用的提示词发往何处。请只把此权限授予您能放心交付这两者的人。

## 修改或删除自定义服务商

选择一个服务商即可打开其侧滑面板：其服务器、基础 URL、各 API 格式、密钥的发送方式、其他提供的功能，以及它有多少个密钥和模型。服务商的菜单中有**编辑**和**删除**。编辑可以修改 ID 之外的所有内容。新的基础 URL、密钥方式或格式会将其模型的[可用性](models-and-aliases.md#可用性)重置为**未检查**。要让服务商改为**不使用密钥**，请先删除它的密钥。

删除服务商也会删除它的服务商密钥，以及它在每个项目目录中的模型及其别名。此后对这些模型的请求都会失败。对话框会说明将删除多少个项目中的多少个密钥和模型，审计日志会保留被删除的内容。

## 改用内置服务商

Kaeso 有时会为您以自定义服务商方式调用的服务新增内置服务商，例如 Hetzner 和 OrcaRouter。两者可以并行运行，因此您可以逐步切换，不会丢失任何内容：

1. 让应用通过[别名](aliases.md)或带服务商前缀的名称指定模型，例如 `my-hetzner/zai-org/GLM-5.3`。当两个服务商有相同 ID 的模型时，只写模型 ID 的请求会以 400 失败。
2. 在**服务商**页面为内置服务商添加密钥。您目前使用的密钥可以继续使用。
3. 在每个项目中[添加内置服务商的模型](models-and-aliases.md#添加模型)。它们的价格、限制和推理强度来自 [KPMR](../kpmr/index.md)，您无需再手动填写；如果您设置过自己的价格，例如折扣价，请重新设置。
4. 在所有指定了旧模型或自定义服务商的地方加入新模型：密钥、成员、[组](groups.md)和服务账号的模型访问权限，以及[限制和预算](limits-and-budgets.md)。只指定了自定义服务商的限制会在您删除它时一并删除。
5. 将别名改为指向新模型，或者先把新模型放在第一位，并保留旧模型作为回退，直到您确认无误。在名称中写明服务商的应用需将 `my-hetzner/…` 改为 `hetzner/…`。
6. 当[请求日志](request-logs.md)中不再有发往自定义服务商的请求时，将其删除。

如果您已将 OrcaRouter 添加为自定义服务商，例如 ID 为 `orca-router`，可以按同样的步骤切换，并继续使用现有密钥。内置服务商会以适合每个模型的格式发送请求，因此一个服务商就能取代您可能为两种格式分别添加的两个服务商。

此前的请求、用量和费用仍保留自定义服务商的名称。内置服务商会拒绝其 API 接受但不处理的字段，而自定义服务商会原样传递；[服务商补充说明](../concepts/provider-notes.md)列出了这些字段。

## Kaeso 新增同 ID 服务商时

Kaeso 的后续版本可能会内置一个与您组织已用 ID 相同的服务商。在您的组织内，您的自定义服务商保留该 ID：它的密钥和请求仍然发往您的服务器，绝不会发给新的服务商。列表会将其标记为**替代**，并附上内置服务商的名称。

如果您想改用内置服务商，请删除您的自定义服务商，然后为内置服务商添加密钥和模型。

## 权限

| 操作 | 权限 |
| --- | --- |
| 查看自定义服务商及其基础 URL | **查看自定义服务商** |
| 添加、编辑和删除自定义服务商 | **管理自定义服务商**，需要近期登录 |

所有者和管理员拥有这两项权限，开发者和审计员可以查看。组织中的每个人都能在服务商列表中看到自定义服务商的名称，但看不到其基础 URL。如果实例关闭了自定义服务商，组织仍会保留它们，但对其模型的请求会失败，提示“Custom providers are turned off on this install, so `…` cannot be called.”

## 下一步

- [服务商密钥](provider-keys.md)：添加您的自定义服务商所需的密钥。
- [模型和别名](models-and-aliases.md)：将它的模型连同价格和限制添加到项目中。
- [配置](../self-hosting/configuration.md#自定义服务商)：允许自定义服务商访问的网络。

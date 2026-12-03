---
title: 请求中的提示词
description: 按名称、版本或标签以及变量，把项目库中的提示词填入模型请求。
order: 1
---

项目在控制台的**提示词**页面按版本保存其提示词（见[提示词](../console/prompts.md)）。应用在模型请求中只需指定提示词，无需发送其文本，Kaeso 会填入请求所要的版本。之后要改变应用得到的内容，只需新建版本并移动标签，无需重新部署。

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -H "kaeso-prompt: support-reply" \
  -H 'kaeso-prompt-variables: {"company": "Acme"}' \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [{"role": "user", "content": "Where is my parcel?"}]
  }'
```

```python tab="Python"
import json
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

reply = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Where is my parcel?"}],
    extra_headers={
        "kaeso-prompt": "support-reply",
        "kaeso-prompt-variables": json.dumps({"company": "Acme"}),
    },
)
print(reply.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const reply = await client.chat.completions.create(
  {
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Where is my parcel?" }],
  },
  {
    headers: {
      "kaeso-prompt": "support-reply",
      "kaeso-prompt-variables": JSON.stringify({ company: "Acme" }),
    },
  },
);
console.log(reply.choices[0].message.content);
```

这些请求头适用于所有格式：Chat Completions、Responses、Anthropic Messages 和 Gemini，也可配合 Anthropic 和 Google Gen AI 的 SDK 使用。项目中任何可以调用模型的密钥都可以使用项目的提示词。

## 指定版本

`kaeso-prompt` 接受提示词的名称或其 ID `prompt_…`，并可在 `@` 之后指定版本：

| 请求头的值 | 版本 |
| --- | --- |
| `support-reply` | 标记为 `production` 的版本 |
| `support-reply@3` | 版本 3，永不改变 |
| `support-reply@staging` | 标记为 `staging` 的版本 |
| `support-reply@latest` | 最新版本 |

未指定版本的请求需要一个 `production` 标签；没有该标签时，Kaeso 会拒绝请求。移动标签后，下一个请求得到的内容随之改变，安装中的所有网关同时生效。

## 变量

提示词的文本可以包含写作 `{{name}}` 的变量。`kaeso-prompt-variables` 以由字符串组成的 JSON 对象给出它们的值。在版本中有默认值的变量可以省略。请求头的值只能包含 ASCII，因此其他字符请写成 `\u` 转义；Python 的 `json.dumps` 会自动这样做。

Kaeso 只在文本中一次性替换变量。包含 `{{…}}` 的值会保持原样，因此来自用户的值无法触及其他变量。

## OpenAI Responses

Responses 请求也可以像 OpenAI 的提示词那样，在 `prompt` 字段中指定提示词：

```python tab="Python"
reply = client.responses.create(
    prompt={
        "id": "support-reply",
        "version": "staging",
        "variables": {"company": "Acme"},
    },
    input="Where is my parcel?",
)
```

```ts tab="TypeScript"
const reply = await client.responses.create({
  prompt: { id: "support-reply", version: "staging", variables: { company: "Acme" } },
  input: "Where is my parcel?",
});
```

当 `id` 是项目某个提示词的名称或 ID 时，Kaeso 会填入它，并在发出的请求中去掉 `prompt`。`version` 是版本号或标签，省略时表示 `production`。请求可以省略 `model`，此时使用版本中指定的模型。其他 `id`，例如 OpenAI 自己的 `pmpt_…`，仍照常发给服务商。同时在 `prompt` 和 `kaeso-prompt` 中指定提示词会被拒绝。

## Kaeso 如何填入

Kaeso 在其他任何环节读取请求之前，把提示词填入解码后的请求。模型选择、[防护规则](../console/guardrails.md)、[限额](../console/limits-and-budgets.md)、[响应缓存](../console/response-cache.md)和费用看到的都是填入后的请求。

- 版本的系统消息放在请求自身的系统文本之前，其他消息放在请求的消息之前。
- 请求自身的设置优先。只有请求未设置时，才使用版本中的温度、top P、最大输出令牌数和推理强度。
- 版本中的模型只对未指定 `model` 的 Responses 请求生效。
- 提示词只包含文本。图片和文件应放在请求中。

[请求日志](../console/request-logs.md)按应用发送时的样子保存请求，并在旁边列出提示词和版本。其**提示词**筛选可找出某个提示词的请求，导出中包含 `prompt` 和 `prompt_version` 两列。

提示词只用于生成文本的请求及其令牌计数。批处理和实时会话不使用提示词。

## 错误

Kaeso 会在任何内容到达服务商之前，以应用的格式用状态 400 拒绝以下请求。`param` 指出相应的请求头或字段。

| 问题 | `param` |
| --- | --- |
| `kaeso-prompt` 不是名称、`name@3` 或 `name@label` | `kaeso-prompt` |
| 项目中没有该名称的提示词，或它已归档 | `kaeso-prompt` |
| 版本或标签不存在，或提示词还没有版本 | `kaeso-prompt` 或 `prompt.version` |
| 变量不是由字符串组成的 JSON 对象 | `kaeso-prompt-variables` 或 `prompt.variables` |
| 没有默认值的变量未获得值 | `kaeso-prompt-variables.<name>` 或 `prompt.variables.<name>` |
| 某个值指向版本中不存在的变量 | `kaeso-prompt-variables.<name>` 或 `prompt.variables.<name>` |
| 某个值超过 64 KiB | `kaeso-prompt-variables.<name>` 或 `prompt.variables.<name>` |
| 有 `kaeso-prompt-variables` 却没有 `kaeso-prompt` | `kaeso-prompt-variables` |
| 在不生成文本的请求中使用提示词，例如嵌入 | `kaeso-prompt` |

## 下一步

- [提示词](../console/prompts.md)：添加提示词和版本、移动标签，并比较各版本的表现。
- [模型 API](model-api.md)：查阅端点、请求头和模型名称。
- [请求日志](../console/request-logs.md)：找出某个提示词的请求并为其评分。

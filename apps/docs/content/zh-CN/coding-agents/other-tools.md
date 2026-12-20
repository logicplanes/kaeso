---
title: 其他工具
description: 将 Qwen Code、Aider、Cline、Continue、Crush、Copilot CLI、Goose、Kilo Code 和其他工具连接到您的实例。
order: 6
---

可以设置 OpenAI 或 Anthropic 基础 URL 的任何工具都能这样接入：

| 工具使用的格式 | 基础 URL | 密钥的发送方式 |
| --- | --- | --- |
| OpenAI Chat Completions 或 Responses | `https://kaeso.example.com/v1` | API 密钥或 Bearer 令牌 |
| Anthropic Messages | `https://kaeso.example.com` | API 密钥（`x-api-key`）或 Bearer 令牌 |

有些工具需要的不只是基础 URL。当限额拒绝请求时，每个工具都会收到注明限额及其重置时间的错误。

## Qwen Code

[Qwen Code](https://github.com/QwenLM/qwen-code) 使用 OpenAI Chat Completions。选择 OpenAI 作为登录方式，并用 `-m` 选择模型：

```bash
export OPENAI_BASE_URL=https://kaeso.example.com/v1
export OPENAI_API_KEY=sk-kso-…
qwen --auth-type openai -m claude-sonnet-5-5
```

## Aider

用 `--model openai/<model>` 加 `OPENAI_API_BASE=https://kaeso.example.com/v1`，或用 `--model anthropic/<model>` 加 `ANTHROPIC_API_BASE=https://kaeso.example.com` 运行 [Aider](https://aider.chat/docs/llms/openai-compat.html)。对 Aider 不认识的模型加上 `--no-show-model-warnings`；它的 token 数是自己的估算。

把对话切换到 Claude 模型之前，请运行 `/clear`。Aider 会把 DeepSeek 等模型的可读推理作为文本发回，Claude 可能会拒绝这样的对话。

## Cline

运行 `cline auth`，选择 **Bring your own provider**，再选择 **OpenAI Compatible**，然后输入基础 URL `https://kaeso.example.com/v1`、API 密钥和模型（[Cline CLI](https://docs.cline.bot/cline-cli/overview)）。Cline 只为其 OpenAI 兼容服务商接受基础 URL，所以 Claude 模型也通过 Chat Completions 调用。

在脚本中，`cline auth -p openai -k <key> -b https://kaeso.example.com/v1 -m <model>` 效果相同。它运行期间，这台机器的其他用户可以在进程列表中看到密钥。

## Continue

添加一个模型，使用 `provider: openai` 加 `apiBase: https://kaeso.example.com/v1`，或 `provider: anthropic` 加 `apiBase: https://kaeso.example.com/v1/`（[Continue 服务商](https://docs.continue.dev/customize/model-providers/top-level/openai)）。

## Crush

添加一个服务商，使用 `type: "openai-compat"` 加 `base_url: "https://kaeso.example.com/v1"`，或 `type: "anthropic"` 加 `https://kaeso.example.com`（[Crush 自定义服务商](https://github.com/charmbracelet/crush#custom-providers)）。为每个模型设置 `context_window` 和 `default_max_tokens`。

## GitHub Copilot CLI

设置 `COPILOT_PROVIDER_BASE_URL=https://kaeso.example.com/v1`、`COPILOT_PROVIDER_API_KEY` 和 `COPILOT_MODEL`（[Copilot CLI 模型](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-llm-models)）。使用 Anthropic Messages 时，再设置 `COPILOT_PROVIDER_TYPE=anthropic` 并使用 `https://kaeso.example.com`；使用 OpenAI Responses 时设置 `COPILOT_PROVIDER_WIRE_API=responses`。`COPILOT_OFFLINE=true` 会跳过 GitHub 登录。

## Goose

设置 `OPENAI_HOST=https://kaeso.example.com`，不带 `/v1`：[Goose](https://goose-docs.ai/docs/getting-started/providers/) 会自己加上 `v1/chat/completions`。使用 Anthropic Messages 时改为设置 `ANTHROPIC_HOST`。

要用另一个模型继续会话，请给 `goose run --resume` 传入 `--provider` 和 `--model`。否则会话保留原来的模型。

## Kilo Code

在 `~/.config/kilo/kilo.json` 中添加一个服务商，使用 `npm: "@ai-sdk/openai-compatible"` 和 `options.baseURL: "https://kaeso.example.com/v1"`，或使用相同基础 URL 的 `@ai-sdk/anthropic`（[Kilo Code](https://kilo.ai/docs)）。填入基础 URL 和密钥后，它的 **Custom provider** 对话框会列出项目中的模型。

## 下一步

- [API 密钥](../console/api-keys.md)：把工具的密钥限制在它需要的模型内，或为它设置过期日期。
- [限额和预算](../console/limits-and-budgets.md)：限制工具可以消耗的 Token 数量或金额。
- [格式转换](../concepts/format-translation.md)：了解工具调用其他服务商的模型时哪些内容会保留。

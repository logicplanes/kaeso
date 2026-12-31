---
title: 连接 Codex
nav: Codex
description: 将 Codex 连接到您的实例，让其他模型使用它的编辑工具，并了解它的预算提醒。
order: 2
---

Codex 使用 OpenAI Responses 格式，Kaeso 可以用项目中的任意模型（包括 Claude 模型）应答它。一条命令即可连接：

```bash
kaeso setup codex --instance kaeso.example.com
```

## 用一条命令设置

`kaeso setup codex` 会为 Codex 创建密钥并写入 `~/.codex/config.toml`：`model_provider = "kaeso"`，以及一个通过 `kaeso setup key codex` 获取密钥的 `[model_providers.kaeso]` 服务商，因此密钥保存在系统的凭据存储中（[连接编程工具](../cli/setup.md)）。`--no-web-search` 还会关闭 Codex 的网页搜索；有支出预算时，Codex 未设上限的网页搜索会由 Kaeso 按项目设置限定次数（[没有次数上限的网页搜索](../concepts/limits.md#没有次数上限的网页搜索)）。`kaeso setup --undo` 会将该文件恢复原样。

## 手动设置

在 `~/.codex/config.toml` 中把 Kaeso 添加为模型服务商：

```toml
model = "gpt-5-mini"
model_provider = "kaeso"

[model_providers.kaeso]
name = "Kaeso"
base_url = "https://kaeso.example.com/v1"
env_key = "KAESO_API_KEY"
wire_api = "responses"
```

`model` 可以填写项目目录中的任意模型，包括 Claude 模型或别名。Codex 从环境变量中读取密钥，因此请在启动 Codex 之前设置它：

```bash
export KAESO_API_KEY=sk-kso-…
codex
```

Codex 每一轮都会发送只有 OpenAI 认识的部分。Kaeso 会为其他模型转换它们：把 Codex 的工具分组和 MCP 工具变为普通工具，把它的网页搜索变为模型自己的网页搜索。线程可以切换模型，GPT 模型的工具历史会一并保留。

> [!NOTE]
> Kaeso 不会在轮次之间保存响应。如果请求要求服务商保存或延续某个响应（`store: true`、`previous_response_id`），Kaeso 会拒绝它，并在错误中说明原因。项目也可以改为允许[在服务商处存储回复](../console/organizations-and-projects.md#存储的回复)。

## 在线程中切换模型

您可以在线程中途切换模型，从 GPT 换到 Kimi、Claude 或 Grok，再换回来。有两样内容只属于 OpenAI 的模型，因为 OpenAI 对它们加密：

- **由 OpenAI 生成的摘要。** 如果 Codex 直接在 OpenAI 处压缩了线程，其他模型只会得知较早的部分缺失。如果线程要在别处继续，请先切换模型，再压缩线程，这样新模型写出的摘要所有模型都能读取。
- **GPT 模型发给其子智能体的消息。** 如果 GPT 模型在其他模型上启动子智能体，该模型无法读取任务，Kaeso 会拒绝请求。请让这类子智能体也使用 GPT 模型，或让 Codex 以明文传递任务。此设置对新线程生效：

  ```toml
  [features.multi_agent_v2]
  non_code_mode_only = false
  ```

  子智能体完成任务后，其线程可以用任何模型继续。

如果 Kaeso 拒绝了带 `compaction_trigger` 的请求，说明 Codex 因 `name` 或某项设置把您的服务商当成了 OpenAI。请让模型来写摘要：

```toml
[model_providers.kaeso.capabilities]
remote_compaction = "unsupported"
```

## 让其他模型使用编辑工具

Codex 只认识它自己目录中的 OpenAI 模型。对其他任何模型，它都会提示缺少该模型的元数据，并省略它的编辑工具 `apply_patch`，模型只能通过 shell 命令编辑文件。

要让模型获得 `apply_patch`，请在您自己的目录文件中描述该模型，并在 `~/.codex/config.toml` 中指定该文件（参见 [Codex 配置参考](https://learn.chatgpt.com/docs/config-file/config-reference)）：

```toml
model_catalog_json = "/home/you/.codex/kaeso-models.json"
```

该文件会替换 Codex 的目录，所以请列出您使用的每个模型，每个都采用以下结构：

```json
{
  "models": [
    {
      "slug": "claude-sonnet-5-5",
      "display_name": "claude-sonnet-5-5",
      "description": "Claude Sonnet 5.5 through Kaeso",
      "default_reasoning_level": "medium",
      "supported_reasoning_levels": [
        { "effort": "low", "description": "low" },
        { "effort": "medium", "description": "medium" },
        { "effort": "high", "description": "high" }
      ],
      "shell_type": "shell_command",
      "visibility": "list",
      "supported_in_api": true,
      "priority": 0,
      "base_instructions": "",
      "supports_reasoning_summaries": true,
      "default_reasoning_summary": "auto",
      "support_verbosity": false,
      "apply_patch_tool_type": "freeform",
      "truncation_policy": { "mode": "bytes", "limit": 10000 },
      "context_window": 200000,
      "max_context_window": 200000,
      "effective_context_window_percent": 95,
      "supports_parallel_tool_calls": true,
      "experimental_supported_tools": [],
      "input_modalities": ["text", "image"]
    }
  ]
}
```

这样 Codex 会把 `apply_patch` 作为自由格式工具发送。Kaeso 把它作为函数工具交给模型，并把模型的调用作为自由格式调用交还给 Codex（参见[自由格式工具](../development/kpp/cross-format.md#自由格式工具)）。

## Codex 中的网页搜索

没有网页搜索的模型（例如 Mistral）收到的请求不含网页搜索。Claude 和 Grok 只做实时搜索，而 Codex 的默认值 `web_search = "cached"` 要求使用 OpenAI 的页面缓存，因此使用该默认值时它们也没有网页搜索。设置 `web_search = "live"` 即可让它们搜索。

## Kaeso 记录的内容

Codex 在 `session-id` 中指明会话，在 `thread-id` 中指明每个子智能体的线程，并在 `x-codex-turn-metadata` 中指明用户的轮次、智能体名称和请求类型。它的轮次会在请求日志中显示为用户提示词（[跟踪会话](../console/request-logs.md#跟踪会话)）。

当服务商密钥是 [ChatGPT 账户](../console/provider-keys.md#使用-chatgpt-账户登录)时，OpenAI 通过会话找到对话中已缓存的输入。Kaeso 会发送一个由 Codex 的 `session-id` 派生的会话值，并传递 OpenAI 用来把同一轮次的请求保持在一起的 `x-codex-turn-state`。Codex 收到的是密封后的值，它只对同一个 Kaeso 密钥和同一个账户有效。无需任何设置。

同一份元数据还会按 `origin` 远程仓库指明 Codex 所在的仓库，因此 Kaeso 无需任何设置即可记录。Codex 不发送分支。

## 预算提醒

Codex 会读取 Kaeso 在每个响应中发送的用量请求头：`x-codex-primary-*` 对应用量最高的预算，`x-codex-secondary-*` 对应用量最高的速率。它会在提示符下方显示这些信息，并在用量达到 75%、90% 和 95% 时提醒：

```text
Heads up, you have less than 25% of your daily limit left
```

当预算拒绝请求时，Codex 0.178 及更高版本会显示 Kaeso 的消息，其中注明限额及其重置时间。Codex 不发送输出上限，因此一旦支出预算的剩余额度低于模型可能产生的最高费用，请求也会被拒绝。

## 下一步

- [连接编程工具](../cli/setup.md)：查看 `kaeso setup` 写入的每个文件，并撤销这些更改。
- [限额和预算](../console/limits-and-budgets.md)：限制 Codex 可以消耗的 Token 数量或金额。
- [格式转换](../concepts/format-translation.md)：了解 Codex 调用其他服务商的模型时哪些内容会保留。

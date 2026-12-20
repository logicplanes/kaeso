---
title: 编程工具
description: 让 Claude Code、Codex、Grok Build（原 Cursor）、OpenCode、Gemini CLI 和其他编程工具使用您的实例。
order: 2
---

只需两项设置，就能让编程工具使用 Kaeso：基础 URL 和一个 Kaeso API 密钥。之后，它的请求会出现在请求日志中，并计入该密钥的限额和预算。

对于 Claude Code、Codex、OpenCode 和 Gemini CLI，一条命令即可完成：`kaeso setup` 为每个工具创建专属密钥并写入其设置，`kaeso setup --undo` 可恢复原样（[连接编程工具](../cli/setup.md)）。

每个工具使用一种 API 格式，Kaeso 会针对您选择的模型进行转换：

| 工具 | 使用的格式 | 基础 URL |
| --- | --- | --- |
| [Claude Code](#设置-claude-code) | Anthropic Messages | `https://kaeso.example.com` |
| [Codex](#设置-codex) | OpenAI Responses | `https://kaeso.example.com/v1` |
| [Grok Build 桌面应用](#设置-grok-build-桌面应用) | Chat Completions | `https://kaeso.example.com/v1` |
| [Grok Build TUI](#设置-grok-build-tui) | Messages、Responses 或 Chat Completions | `https://kaeso.example.com/v1` |
| [OpenCode](#设置-opencode) | Chat Completions | `https://kaeso.example.com/v1` |
| [Gemini CLI](#设置-gemini-cli) | Gemini API | `https://kaeso.example.com` |
| [Qwen Code](#设置-qwen-code) | Chat Completions | `https://kaeso.example.com/v1` |

## 为每个工具创建密钥

为每个人和每个工具分别创建 [API 密钥](../console/api-keys.md)，让各自的用量和限额互不影响。密钥所属项目的目录中，必须包含工具会请求的每个模型。

## 设置 Claude Code

在 `~/.claude/settings.json` 中把 Claude Code 指向您的实例：

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://kaeso.example.com",
    "ANTHROPIC_AUTH_TOKEN": "sk-kso-…",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "claude-opus-5-5",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "claude-sonnet-5-5",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "claude-haiku-4-5",
    "CLAUDE_CODE_GATEWAY_HINT_HEADERS": "1"
  }
}
```

- `ANTHROPIC_AUTH_TOKEN` 以 Bearer 令牌发送密钥，Kaeso 接受这种方式。Claude Code 随后会跳过自己的登录。
- 三个模型变量决定 `opus`、`sonnet` 和 `haiku` 选项调用哪个模型。Claude Code 还会用 Haiku 模型执行后台任务，因此这三个模型都必须在项目目录中。
- 模型变量也可以填写项目的别名或 OpenAI 模型，Kaeso 会转换请求。
- `CLAUDE_CODE_GATEWAY_HINT_HEADERS` 还会发送每个请求的用户提示词和类型，让请求日志能按提示词拆分会话（见[跟踪会话](../console/request-logs.md#跟踪会话)）。Claude Code 2.1.283 及更高版本会同时发送这两项。

> [!WARNING]
> 请把密钥放在用户设置或 shell 配置文件中。项目的设置文件会被提交，能读取该仓库的任何人都可能使用这个密钥。

Claude Code 背后是其他模型时，需要注意：

- **预发布字段。** 背后是 OpenAI 模型时，Claude Code 可能会发送 Kaeso 无法转换的 Anthropic 预发布字段，Kaeso 会返回一个指出这些字段的错误。对于上下文编辑和任务预算，错误还会写出对应的 beta 值，Claude Code 随后会不带它重新发送请求。对于其他字段，在 `env` 中加入 `"CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS": "1"` 即可不发送它们。
- **网页搜索。** Claude Code 的 `WebSearch` 会使用 GPT 和 Grok 模型自带的网页搜索。通过 Chat Completions 提供的模型（例如 Mistral）没有网页搜索，因此它们会在不搜索的情况下回答。
- **费用。** Claude Code 用它自己的 Claude 价格表计算 token 费用，因此对其他模型而言，它的 `/cost` 和 `total_cost_usd` 并不准确。开启请求日志时，日志会显示 Kaeso 根据模型价格算出的费用（[请求日志](../console/request-logs.md)）。

## 设置 Codex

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

### 让其他模型使用编辑工具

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

### Codex 中的网页搜索

没有网页搜索的模型（例如 Mistral）收到的请求不含网页搜索。Claude 和 Grok 只做实时搜索，而 Codex 的默认值 `web_search = "cached"` 要求使用 OpenAI 的页面缓存，因此使用该默认值时它们也没有网页搜索。设置 `web_search = "live"` 即可让它们搜索。

## 设置 Grok Build 桌面应用

在允许使用自有 API 密钥的 Grok Build 套餐中，Grok Build 桌面应用（原 Cursor）可以把 Kaeso 作为 OpenAI 端点调用（见 [Bring your own API key](https://grok.com/help/models-and-usage/api-keys)）。Grok Build 从它自己的服务器发送每个请求，因此您的实例必须能在您填写的地址上从互联网访问。

1. 打开 **Grok Build Settings** › **Models**。Agents Window 有自己的设置：点击其左下角的齿轮打开，然后进入 **Models** › **API Keys**。
2. 将 Kaeso API 密钥填为 OpenAI API 密钥，并在 **Override OpenAI Base URL** 中填写 `https://kaeso.example.com/v1`。
3. 在 **Add or search model** 中选择 **Add Custom Model**，按模型在项目中的名称逐个添加。

Grok Build 把每个请求都作为 Chat Completions 发送，Kaeso 会为模型的服务商转换它。

Claude 和 Gemini 模型的名称（例如 `claude-opus-5-5`）会被 Grok Build 发给它自己的 Anthropic 和 Google 密钥，而不是您的基础 URL。请为这类模型创建[别名](../console/aliases.md#创建别名)，例如 `opus-5.5`，并添加该别名。Grok Build 以显示名称 `Opus 5.5` 发送该别名时，Kaeso 同样能找到它（见[应用显示的名称](../console/aliases.md#应用显示的名称)）。

## 设置 Grok Build TUI

Grok Build TUI（`grok`）支持 Anthropic Messages、OpenAI Responses 和 Chat Completions，每个服务商使用其中一种（参见 [Grok Build 设置](https://docs.grok.com/build/settings)）。在 `~/.grok/config.toml` 中把 Kaeso 添加为服务商，并为您要使用的每个项目模型添加一个模型：

```toml
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.claude-sonnet]
model = "claude-sonnet-5-5"
model_provider = "kaeso"

[models]
default = "claude-sonnet"
session_summary = "claude-sonnet"
```

- **所有格式使用同一个基础 URL。** Kaeso 会在它们之间转换，所以 `messages` 适用于所有模型。如果您希望 GPT 和 Grok 模型使用它们自己的格式，再添加一个使用 `responses` 的服务商。
- **会话标题。** 也请设置 `session_summary`。否则 TUI 会用它自己的 Grok 模型生成会话标题，而您的项目中可能没有该模型。
- **推理强度。** 要发送推理强度（例如使用 `--reasoning-effort`），请用 `reasoning_efforts = ["low", "medium", "high"]` 为模型列出它的级别。没有这项时，TUI 不发送推理强度。

## 设置 OpenCode

[OpenCode](https://opencode.ai/docs/providers/) 可以把 Kaeso 作为服务商。用空条目列出聊天模型。OpenCode 以 System One 格式调用决策模型，Kaeso 在 `/v1/systemone` 提供该格式，因此请用 `type: "decision"` 标记每个[决策模型](../api/decisions.md)：

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": {
        "claude-sonnet-5-5": {},
        "jev-latest": {
          "type": "decision",
          "compatibility": { "mediaInput": "assets" },
        },
      },
    },
  },
}
```

模型的键是它在 Kaeso 项目中的名称。`mediaInput: "assets"` 让 OpenCode 以 System One 资源的形式发送图片，这是 Kaeso 读取的形式；Kaeso 会把图片放到模型服务商要求的位置。

## 设置 Gemini CLI

Gemini CLI 使用 Gemini API。先在 `~/.gemini/settings.json` 中让它用密钥登录，而不是用 Google 账号（[身份验证](https://geminicli.com/docs/get-started/authentication)）；否则已保存的 Google 登录会优先：

```json
{ "security": { "auth": { "selectedType": "gemini-api-key" } } }
```

然后设置不带版本的基础 URL（Gemini CLI 会自己加上 `/v1beta`），并用 `-m` 选择模型：

```bash
export GOOGLE_GEMINI_BASE_URL=https://kaeso.example.com
export GEMINI_API_KEY=sk-kso-…
gemini -m claude-sonnet-5-5
```

Gemini CLI 在每个请求中都发送 `topK`。没有 top-k 采样的模型（例如 GPT 和 DeepSeek）收到的请求不含它，回复的 `kaeso-left-out` 响应头会注明。

## 设置 Qwen Code

[Qwen Code](https://github.com/QwenLM/qwen-code) 使用 OpenAI Chat Completions。选择 OpenAI 作为登录方式，并用 `-m` 选择模型：

```bash
export OPENAI_BASE_URL=https://kaeso.example.com/v1
export OPENAI_API_KEY=sk-kso-…
qwen --auth-type openai -m claude-sonnet-5-5
```

## 设置其他工具

任何可以设置 OpenAI 或 Anthropic 基础 URL 的工具，都可以用同样的方式接入：

| 工具使用的格式 | 基础 URL | 密钥的发送方式 |
| --- | --- | --- |
| OpenAI Chat Completions 或 Responses | `https://kaeso.example.com/v1` | API 密钥或 Bearer 令牌 |
| Anthropic Messages | `https://kaeso.example.com` | API 密钥（`x-api-key`）或 Bearer 令牌 |

有些工具需要的不只是基础 URL。

### Aider

用 `--model openai/<model>` 加 `OPENAI_API_BASE=https://kaeso.example.com/v1`，或用 `--model anthropic/<model>` 加 `ANTHROPIC_API_BASE=https://kaeso.example.com` 运行 [Aider](https://aider.chat/docs/llms/openai-compat.html)。对 Aider 不认识的模型加上 `--no-show-model-warnings`；它的 token 数是自己的估算。

把对话切换到 Claude 模型之前，请运行 `/clear`。Aider 会把 DeepSeek 等模型的可读推理作为文本发回，Claude 可能会拒绝这样的对话。

### Cline

运行 `cline auth`，选择 **Bring your own provider**，再选择 **OpenAI Compatible**，然后输入基础 URL `https://kaeso.example.com/v1`、API 密钥和模型（[Cline CLI](https://docs.cline.bot/cline-cli/overview)）。Cline 只为其 OpenAI 兼容服务商接受基础 URL，所以 Claude 模型也通过 Chat Completions 调用。

在脚本中，`cline auth -p openai -k <key> -b https://kaeso.example.com/v1 -m <model>` 效果相同。它运行期间，这台机器的其他用户可以在进程列表中看到密钥。

### Continue

添加一个模型，使用 `provider: openai` 加 `apiBase: https://kaeso.example.com/v1`，或 `provider: anthropic` 加 `apiBase: https://kaeso.example.com/v1/`（[Continue 服务商](https://docs.continue.dev/customize/model-providers/top-level/openai)）。

### Crush

添加一个服务商，使用 `type: "openai-compat"` 加 `base_url: "https://kaeso.example.com/v1"`，或 `type: "anthropic"` 加 `https://kaeso.example.com`（[Crush 自定义服务商](https://github.com/charmbracelet/crush#custom-providers)）。为每个模型设置 `context_window` 和 `default_max_tokens`。

### GitHub Copilot CLI

设置 `COPILOT_PROVIDER_BASE_URL=https://kaeso.example.com/v1`、`COPILOT_PROVIDER_API_KEY` 和 `COPILOT_MODEL`（[Copilot CLI 模型](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-llm-models)）。使用 Anthropic Messages 时，再设置 `COPILOT_PROVIDER_TYPE=anthropic` 并使用 `https://kaeso.example.com`；使用 OpenAI Responses 时设置 `COPILOT_PROVIDER_WIRE_API=responses`。`COPILOT_OFFLINE=true` 会跳过 GitHub 登录。

### Goose

设置 `OPENAI_HOST=https://kaeso.example.com`，不带 `/v1`：[Goose](https://goose-docs.ai/docs/getting-started/providers/) 会自己加上 `v1/chat/completions`。使用 Anthropic Messages 时改为设置 `ANTHROPIC_HOST`。

要用另一个模型继续会话，请给 `goose run --resume` 传入 `--provider` 和 `--model`。否则会话保留原来的模型。

### Kilo Code

在 `~/.config/kilo/kilo.json` 中添加一个服务商，使用 `npm: "@ai-sdk/openai-compatible"` 和 `options.baseURL: "https://kaeso.example.com/v1"`，或使用相同基础 URL 的 `@ai-sdk/anthropic`（[Kilo Code](https://kilo.ai/docs)）。填入基础 URL 和密钥后，它的 **Custom provider** 对话框会列出项目中的模型。

### Open WebUI

设置 `OPENAI_API_BASE_URL=https://kaeso.example.com/v1` 和 `OPENAI_API_KEY`（[Open WebUI 设置](https://docs.openwebui.com/reference/env-configuration)）。

若要通过 Kaeso 进行文档搜索，还要设置 `RAG_EMBEDDING_ENGINE=openai`、`RAG_OPENAI_API_BASE_URL=https://kaeso.example.com/v1` 和 `RAG_OPENAI_API_KEY`；它不沿用聊天连接的设置。在 `RAG_EMBEDDING_MODEL` 中填写项目的一个嵌入模型。

#### 按成员归属聊天

使用一个密钥时，Open WebUI 中的每次聊天都计入密钥所有者。Open WebUI 也可以改为发送每个人登录时获得的访问令牌，Kaeso 随后把每个请求作为该成员的请求来记录、限制和计费。Kaeso 自行检查令牌的签名、签发方、受众和有效期，不会为每个请求调用你的提供商。两个应用都必须通过组织的 OIDC 提供商登录。

1. 在 Kaeso 中打开项目的 **API 密钥**，选择 **身份提供商令牌**，然后选择 **添加令牌条目**。输入名称（如 `open-webui`）以及提供商为 Kaeso 写入访问令牌的受众。条目上的限额和模型限制作用于整个 Open WebUI，并叠加在每个成员自己的限制之上。
2. 在 Open WebUI 中，将连接的身份验证设为 **OAuth**，并添加 `x-kaeso-project` 请求头，值为条目显示的项目 ID。可以在[连接设置](https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible/)中设置，也可以在环境变量中设置：

```dotenv
OPENAI_API_BASE_URL=https://kaeso.example.com/v1
OPENAI_API_KEY=
OPENAI_API_CONFIGS={"0":{"enable":true,"auth_type":"system_oauth","headers":{"x-kaeso-project":"<project-id>"}}}
OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>
BYPASS_MODEL_ACCESS_CONTROL=true
```

3. 每个人都要通过 SSO 登录 Kaeso 一次，让 Kaeso 知道令牌属于谁，并且需要在项目中拥有 **调用模型** 权限。离开项目或组织的人会立即被拒绝，即使其令牌仍然有效。被提供商停用的人在当前令牌过期前仍可使用，除非 SCIM 将其从 Kaeso 中移除。

Open WebUI 默认只向管理员显示连接中的模型，直到管理员共享这些模型。Kaeso 会按每个人自己的权限检查每个请求，因此设置 `BYPASS_MODEL_ACCESS_CONTROL=true` 可以把这项检查交给 Kaeso。这样所有人都能看到模型，而 Kaeso 只响应项目、其成员身份和条目允许的请求。标题、标签和后续建议使用同一令牌，并计入该成员；在 Open WebUI 中设置较便宜的 **Task Model** 可以降低这部分成本。

令牌可以调用密钥能调用的所有模型 API，并经过相同的检查（[Model API](../api/model-api.md)）。如 Open WebUI 那样不发送 `store` 时，Responses API 不会在提供商处保存任何内容。Platform API 和 MCP 门户只接受 Kaeso API 密钥。

如果提供商需要 `offline_access` 才签发刷新令牌，请请求该范围；否则令牌过期后需要重新登录。Open WebUI 会在令牌过期前五分钟内续期，因此 15 分钟或更长的有效期可以避免每个请求都续期。提供商无法访问时，Kaeso 仍会接受由过去一小时内获取的密钥签名的令牌。

条目会接受每一个带有其受众、且来自可调用模型的成员的有效令牌。可以把范围收窄到指定的应用：

- **客户端 ID：** 在条目中列出可以发送令牌的应用的客户端 ID，例如 Open WebUI 的客户端 ID。Kaeso 会将它们与令牌的 `azp`、`appid`、`client_id` 或 `cid` 声明比较，并拒绝签发给其他应用或未指明应用的令牌。
- **允许的网络：** 在条目的侧滑面板中列出令牌可以来自的网络，例如 Open WebUI 服务器的地址。浏览器或其他机器发送的令牌会被拒绝。该列表必须位于项目和组织的[允许的网络](../console/api-keys.md#允许的网络)之内。
- **Kaeso 专用的受众：** 有些受众出现在每个应用的令牌中，例如 Keycloak 的 `account`、Okta 的 `api://default` 或签发者自身的 URL。Kaeso 只在同时列出客户端 ID 时接受这样的受众。

对于无法验证的令牌，无论原因是什么，Kaeso 都返回同一条消息。有效的令牌会得知是成员没有访问权限、应用未列出，还是地址不被允许，这样成员就知道该找谁。

访问令牌必须带有条目的受众，并且 `sub` 必须与该成员登录 Kaeso 时相同：

- **Microsoft Entra ID** 会为每个应用注册给同一个人分配不同的 `sub`。在 Kaeso 用于登录的应用注册中选择 **公开 API**，添加 `access_as_user` 等范围，并在清单中将 `requestedAccessTokenVersion` 设为 2（旧版清单中为 `accessTokenAcceptedVersion`）。为 Open WebUI 的应用注册授予该权限，在 `OAUTH_SCOPES` 中加入 `api://<kaeso-client-id>/access_as_user`，并使用 Kaeso 的应用程序（客户端）ID 作为条目的受众。
- **Keycloak：** 在 Open WebUI 客户端的某个客户端范围中添加受众为条目受众的 **Audience** 映射器，并请求该范围。
- **Auth0：** 创建一个标识符为条目受众的 API，并在 Open WebUI 中将 `OAUTH_AUDIENCE` 设为该值。
- **Okta** 在访问令牌的 `sub` 中写入登录名，而在 ID 令牌的 `sub` 中写入用户 ID，因此它的令牌无法匹配 Kaeso 账号。
- Google 签发的访问令牌 Kaeso 无法检查，仅通过 SAML 登录的组织没有 OIDC 签发方，因此两者都不能使用令牌条目。

## 下一步

- [API 密钥](../console/api-keys.md)：把工具的密钥限制在它需要的模型内，或为它设置过期日期。
- [限额和预算](../console/limits-and-budgets.md)：限制工具可以消耗的 Token 数量或金额。
- [格式转换](../concepts/format-translation.md)：了解工具调用其他服务商的模型时，哪些内容能够保留。
- [MCP 服务器](../api/mcp.md)：让编程工具按您选择的权限管理实例。

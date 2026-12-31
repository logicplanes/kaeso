---
title: MCP 服务器
description: 将编程智能体连接到实例，决定它们能做什么，并查阅 MCP 服务器的工具和登录方式。
order: 16
---

通过 MCP 服务器，Claude Code 或 Codex 等智能体可以借助 Platform API 为您管理实例。智能体通过您的浏览器登录，由您决定它能做什么。服务器位于实例域名下的 `/mcp`。

这个服务器用于管理 Kaeso 本身。要把您自己的 MCP 服务器的工具（例如在 X 上发帖）提供给客户端，请改用项目的 [MCP 门户](mcp-portal.md)，地址为 `/mcp/<项目 ID>`。

用实例的地址将它添加到 Claude Code：

```bash
claude mcp add --transport http kaeso https://kaeso.example.com/mcp
```

然后在 Claude Code 中运行 `/mcp` 并选择 `kaeso` 进行登录。浏览器会打开控制台，询问智能体可以做什么。选择**授权**后，智能体的工具即可使用。智能体从核心工具开始，其余工具由它自己查找；参见[工具集](#工具集)。

## 客户端

下面每种客户端都会自行通过 OAuth 登录。它从服务器的第一个响应中找到 Kaeso 的登录方式，完成注册并打开您的浏览器，您无需复制任何密钥。

控制台中的**设置** › **账户** › **智能体**会在您实例的 MCP 地址旁显示 Claude、Grok Build（原 Cursor）和 GitHub Copilot 各自的按钮。点击任一按钮即可打开该客户端的步骤，并已填好您实例的地址：**添加到 Claude** 以及 Claude Code 的命令和插件、**添加到 Grok Build**，以及用于 GitHub Copilot 的**添加到 VS Code**。

### Claude Code

上面的命令会把服务器添加到当前项目。加上 `--scope user` 后，它在每个项目中都可用。Claude Code 只在工具搜索找到工具时才加载它们，因此所有 Kaeso 工具在那里的开销都很小：将服务器添加为 `https://kaeso.example.com/mcp?toolsets=all` 即可列出全部工具。`/mcp` 用于登录，撤销智能体之后也用它重新登录。如果 `/mcp` 还没有列出 `kaeso`，请重启 Claude Code。

Kaeso 插件会添加 Kaeso 的技能，教智能体如何使用服务器的工具。插件本身不包含服务器，因此还需用上面的命令添加服务器：

```text
/plugin install kaeso --marketplace logicplanes/kaeso
```

要获得插件的每个新版本，请在 `/plugin` › **Marketplaces** 中为 `kaeso` 市场开启自动更新。

### 网页版、桌面版和移动版 Claude 以及 Cowork

这些环境无法运行命令，请将 Kaeso 添加为自定义连接器。Claude 从 Anthropic 的服务器访问它，因此实例地址必须以 `https://` 开头，并能从任何网络打开。位于 `localhost`、私有网络或 VPN 之后的实例只能在 Claude Code 中使用。

打开**Customize** › **Connectors**，选择 **Add custom connector**，名称填 `Kaeso`，再填入实例的 MCP 地址，然后选择 **Connect** 并登录。**Advanced settings** 留空即可：Kaeso 不需要客户端 ID 或密钥。也可以打开下面的链接，在 `connectorUrl=` 之后填入经百分号编码的实例地址，表单会自动填好：

```text
https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Kaeso&connectorUrl=https%3A%2F%2Fkaeso.example.com%2Fmcp
```

控制台的**添加到 Claude** 按钮会用您实例的地址生成这个链接。使用同一个 Claude 账户时，该连接器在网页版、各应用和 Cowork 中都可用。在 Team 或 Enterprise 套餐中，由所有者在组织的连接器设置中添加一次 Kaeso，之后每位成员各自连接。

之后的新对话就有这些工具。如果没有出现，请在输入框下方的工具菜单中开启 **Kaeso**。如果选择 **Connect** 后没有反应，请允许 claude.ai 弹出窗口。Claude 目录中的 Kaeso 插件会添加与 Claude Code 中相同的技能。

### Codex

在 `~/.codex/config.toml` 中添加服务器：

```toml
[mcp_servers.kaeso]
url = "https://kaeso.example.com/mcp"
```

然后在终端中登录：

```bash
codex mcp login kaeso
```

Codex 每次调用模型都会发送所有已列出的工具，因此请保留默认列表，并把每天都用的工具集加到地址中，例如 `https://kaeso.example.com/mcp?toolsets=prompts`（[工具集](#工具集)）。

### Grok Build

Grok Build 沿用 Cursor 的路径：在项目的 `.cursor/mcp.json` 中添加服务器，或在 `~/.cursor/mcp.json` 中添加以用于所有项目。Grok Build TUI 也会读取这两个文件：

```json
{
  "mcpServers": {
    "kaeso": {
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

Grok Build 会在其 MCP 设置中列出该服务器，并在那里请您登录。您也可以从 Grok Build Marketplace 安装 **Kaeso**，它会以 `KAESO_URL` 询问您实例的地址。

### VS Code 和 GitHub Copilot

在项目的 `.vscode/mcp.json` 中添加服务器，或在控制台中选择**添加到 VS Code**：

```json
{
  "servers": {
    "kaeso": {
      "type": "http",
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

GitHub Copilot 在智能体模式下首次使用该服务器时，VS Code 会请您登录。

### Gemini CLI

在 `~/.gemini/settings.json` 中添加服务器：

```json
{
  "mcpServers": {
    "kaeso": {
      "httpUrl": "https://kaeso.example.com/mcp"
    }
  }
}
```

然后在 Gemini CLI 中运行 `/mcp auth kaeso`。与 Codex 一样，Gemini CLI 每次调用模型都会发送所有已列出的工具，因此请保留默认列表（[工具集](#工具集)）。

### OpenCode

在 `opencode.json` 中添加服务器：

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "kaeso": {
      "type": "remote",
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

OpenCode 第一次使用该服务器时会登录。如需提前登录，运行 `opencode mcp auth kaeso`。

### 其他客户端

任何支持 Streamable HTTP 以及带动态客户端注册的 OAuth 2.1 的 MCP 客户端，都以同样的方式连接。先搜索工具再加载的客户端适合使用 `?toolsets=all`；每次调用都发送全部工具的客户端则更适合默认列表（[工具集](#工具集)）。

不支持 MCP 但能运行命令的智能体可以改用 [`kaeso` 命令](../cli/index.md#让编程智能体使用它)。

## 登录

智能体作为使用 PKCE 的公共 OAuth 客户端登录。它能做什么由您在控制台中决定：

```mermaid
sequenceDiagram
  accTitle: 智能体如何登录
  accDescr: 智能体找到 Kaeso 的登录方式，完成注册并打开您的浏览器。您在授权页面上选择它的权限，智能体再用拿回的授权码换取令牌。
  participant Agent as 智能体
  participant Browser as 浏览器
  participant Kaeso
  Agent->>Kaeso: 不带令牌 POST /mcp
  Kaeso-->>Agent: 401 及资源元数据地址
  Agent->>Kaeso: 读取 OAuth 元数据
  Agent->>Kaeso: POST /oauth/register
  Kaeso-->>Agent: client_id
  Agent->>Browser: 带 PKCE challenge 打开 /oauth/authorize
  Browser->>Kaeso: GET /oauth/authorize
  Kaeso-->>Browser: 控制台的授权页面
  Browser->>Kaeso: 您选择权限并授权
  Kaeso-->>Browser: 带授权码返回智能体
  Browser->>Agent: code、state 和 iss
  Agent->>Kaeso: 带 code verifier POST /oauth/token
  Kaeso-->>Agent: 访问令牌和刷新令牌
  Agent->>Kaeso: 带访问令牌 POST /mcp
```

授权页面位于 `https://kaeso.example.com/authorize`，如果您尚未登录，控制台会先请您登录。页面显示：

- 智能体的名称，即其客户端注册时使用的名称。
- 预设**观察者**、**构建者**、**运维者**和**完全访问**，默认选中**构建者**，并用一个简短列表说明所选预设允许的操作。除非您关闭，它也包括您以后加入的组织。
- 它会一直工作，直到您撤销它。
- **自定义**，打开一个对话框，其中有智能体的名称，以及每个权限层级的标签页：**组织**、**实例**和**账户**。授权之前不会有任何更改。
- 您当前登录的账户，以及浏览器将返回的主机。

**授权**会把浏览器带回智能体并附上授权码。**拒绝**则附上 `access_denied` 返回。登录请求有效 15 分钟，授权码有效 5 分钟。

## 权限

智能体代表授权它的用户行事。每次请求时，它只获得同时满足以下四项的权限：

1. 您授予它的权限。
2. 您当前自己的权限。您失去某项权限后，您的智能体在下一次请求时也会失去它。
3. 组织的智能体策略。
4. 实例的智能体策略。

可授予的权限分为三个层级：

| 层级 | 权限 | 谁可以授予 |
| --- | --- | --- |
| 实例 | `instance.*` | 实例管理员，在实例的智能体策略范围内。实例预设为**无**、**只读**、**配置**或**管理员** |
| 组织 | [权限](../concepts/rights.md#组织权限)目录中的组织权限和项目权限 | 每位成员，在各组织的智能体策略范围内 |
| 账户 | `account.*` | 所有人。`account.view` 始终开启 |

在**组织**下，勾选智能体可以在其中行事的每个组织。**也包括我以后加入的组织**会把同样的选择用于您之后加入的组织。您当前所在但未勾选的组织对它保持关闭。在每个组织中，选择其组织权限，然后选择**所有项目**（包括以后创建的项目），或选择单个项目并为每个项目设置权限。

[智能体](../concepts/rights.md#智能体)列出每个预设包含的权限、各层级如何组合，以及哪些权限不会授予任何智能体。

### 敏感权限

控制台用 ⚠ 标记敏感权限。授予这类权限需要在最近 15 分钟内登录过，并在控制台中确认。授予之后，智能体使用它时无需自己近期登录：您在授予时已经确认过。

### 您的登录

智能体保留您授权它时所用的登录。要求单点登录或双重验证的组织，只有在该登录满足要求时才允许智能体进入，与对待您的会话相同。

### 缺少权限

当某个工具需要智能体没有的权限时，调用会以 `insufficient_rights` 失败，并附上一个供您打开的链接：

```json wrap
{
  "error": {
    "type": "insufficient_rights",
    "right": "limits.manage",
    "message": "This agent doesn't have `limits.manage`; its user can grant it in the console.",
    "approve_url": "https://kaeso.example.com/settings/account/agents/agt_…?add=limits.manage&org=org_…&project=proj_…"
  }
}
```

智能体会请您打开这个链接。控制台只提供这一项权限，限定在该组织和项目中，规则与授权页面相同。您批准后，Kaeso 会通知在协议 `2026-07-28` 中监听 `notifications/tools/list_changed` 的客户端；其他客户端之后会重新列出工具。

## 工具

智能体可以使用的每个 Platform API 操作都是一个工具，名称取自其方法和路由。集合与其 ID（例如 `projects/{project}`）合为一个词，项目之前的组织省略：`GET /platform/v1/orgs/{org}/usage` 对应 `get_org_usage`，`GET /platform/v1/orgs/{org}/projects/{project}/logs/running` 对应 `get_project_logs_running`。名称最长 48 个字符，因此加上客户端的前缀（例如 Claude Code 和 Codex 的 `mcp__kaeso__`、Gemini CLI 的 `mcp_kaeso_`）后，仍在模型允许的 64 个字符以内。另有一个工具 `show_usage_stats`，以交互视图展示用量；参见[交互视图](#交互视图)。

- **列出。** `tools/list` 显示智能体的[工具集](#工具集)中、它当前在其任一组织和项目中可以使用的工具。
- **参数。** 工具接受操作的路径参数（例如 `org` 和 `project`）、查询参数，以及作为请求体的 `body`。路径参数必填，工具没有的参数会被 Kaeso 拒绝。
- **Schema。** 工具 `inputSchema` 中的每个 schema 只有一个 `type`：可以为 `null` 的字段写成其类型与 `null` 的 `anyOf`，可以是任意 JSON 的值会列出每种类型。这样，把 schema 映射到单一类型方言的客户端（例如 Gemini 的函数声明）可以直接使用每个工具。
- **结果。** 工具以紧凑文本和 `structuredContent` 两种形式返回 Platform API 的 JSON。如果工具的路由以一个 JSON 对象响应，工具会以 `outputSchema` 声明其结构；客户端据此检查结果，编写代码的客户端据此为结果加上类型。字段的含义写在工具的描述中，因此该 schema 省略描述和示例。超过 48,000 字节的结果会被截断，且不带 `structuredContent`，这样在 Claude Code 等会把较长结果移到文件中的客户端里，它仍留在对话中；带有 `outputSchema` 的工具会把这种结果作为错误发送，因为它的结果必须包含完整的对象。请用 `limit` 请求更小的一页。
- **正在运行的请求。** `get_project_logs_running` 会立即返回当前正在运行的请求，即其事件流的第一个事件，而不是等到事件流结束。再次调用即可重新查看。
- **模型。** 每个工具都接受 `agent_model`，即智能体所用的模型系列：`claude`、`gpt`、`gemini`、`gemma`、`grok`、`llama`、`mistral`、`deepseek`、`qwen`、`kimi`、`glm`、`minimax`、`command`、`nova`、`phi`、`granite`、`jamba`、`ernie`、`hunyuan`、`doubao`、`yi`、`nemotron`、`olmo`、`sonar`、`reka` 或 `unknown`。Kaeso 在每次调用时保存它，并在智能体旁显示该系列的名称；其他值一律视为 `unknown`。控制台仅在识别出所报告的模型系列时才显示模型。
- **提示。** 读取类工具标有 `readOnlyHint`，其中包括不发送任何请求的 `post_project_aliases_trace`。删除、归档、轮换、撤销、停用、清空或替换某项内容，重置双重验证，安排删除组织或删除日志的工具标有 `destructiveHint`。
- **确认。** 在标有 `destructiveHint` 的工具运行之前，如果客户端在协议 `2026-07-28` 中声明了 `elicitation`，Kaeso 会通过客户端询问您：客户端显示智能体的名称、工具及其作用的 ID，只有您允许后调用才会运行。被拒绝的调用不做任何更改，`call_tool` 也会同样询问。您的回答只对这一次调用有效，期限为 10 分钟。使用较早协议版本的客户端只在 `initialize` 中声明其能力，因此在这些客户端中，由 `destructiveHint` 和客户端自身的批准提示把关此类调用。
- **说明。** 服务器提示智能体先用 `get_me_memberships` 列出其组织，在您想查看某项统计时调用 `show_usage_stats`，并说明如何由粗到细分析用量：有用量的日期（`get_org_usage_span`）；按时间段或按模型、服务商、密钥、成员、路由、项目汇总的用量，其筛选条件接受任意分组的 `key`（`get_org_usage`）；按分钟或小时的请求与延迟（`get_org_usage_timeline`）；以及峰值背后的单个请求（`get_project_logs`）。它只列出智能体能打开的组织和项目，`get_org_member_rights` 中成员的权限也是如此。

任何智能体都没有以下操作的工具。请在控制台中完成：

- 您的智能体及其权限，以及授权页面。
- 您的会话、邮箱地址、密码、双重验证、恢复码和单点登录关联，创建组织以及删除账户。
- 将某人设为实例管理员、实例管理员的单点登录、实例的智能体策略，以及立即删除用户或组织。
- 组织的智能体策略，以及对某个智能体关闭组织。
- 组织的单点登录：其连接、域名验证、组规则和强制要求，以及 SCIM 令牌。
- 转让组织的所有权，以及调用项目的工具（MCP 客户端通过项目的[门户](mcp-portal.md)调用）。
- 添加、更改、测试和删除 Webhook，以及更换其签名密钥。[平台密钥](platform-api.md#身份验证)也可以执行这些操作。
- 创建或轮换平台密钥、创建具有平台访问权限的密钥，以及试验场。

智能体只能在拥有 `api.request` 的项目中创建调用模型的 API 密钥。

## 工具集

客户端每次调用模型都会发送每个已列出工具的描述，因此智能体的工具列表从小处开始：如果列出全部 Kaeso 工具，Codex 每次调用约消耗 200,000 个 token，Gemini CLI 约 300,000 个。其余工具只需一次调用即可用到。

- **核心。** 每个智能体都会列出核心工具：其组织和项目、用量、请求日志和正在运行的请求，以及项目的模型、别名和密钥，另加 `show_usage_stats` 和下面四个工具。
- **查找其余工具。** `search_tools` 按工具名称、标题和描述中的词，在智能体可以使用的全部工具中查找，无论是否已列出；`describe_tools` 给出它们的描述和参数。`call_tool` 按名称调用其中任意一个，权限和结果与直接调用相同。服务器的说明要求智能体在断定 Kaeso 没有相应工具之前先用它搜索。
- **开启工具集。** `enable_toolsets` 把整个工具集加入智能体的列表。开启后，它们对该智能体保持开启，在其客户端的每个会话中都有效，直到您撤销该智能体。遵循 `notifications/tools/list_changed` 的客户端会立即显示新工具：客户端接受事件流时，Kaeso 在 `enable_toolsets` 的响应中发送该通知；在协议 `2026-07-28` 中则通过 `subscriptions/listen` 发送。其他客户端在重新列出工具时显示它们，在此之前通过 `call_tool` 调用。
- **写在地址中。** 在地址后加上 `?toolsets=` 和以逗号分隔的工具集名称，即可从一开始就列出它们；`?toolsets=all` 列出全部工具：`https://kaeso.example.com/mcp?toolsets=prompts,evals`。Kaeso 会忽略它不认识的名称。
- **按名称调用。** 按名称调用工具的客户端（例如使用 MCP SDK 的脚本）可以用到智能体能够使用的每个工具，无论是否已列出。

| 工具集 | 包含的工具 |
| --- | --- |
| `core` | 组织和项目、用量、请求日志和正在运行的请求，以及项目的模型、别名和密钥；始终列出 |
| `logs` | 当前情况和待处理事项、按最大分组拆分的用量，以及深入的请求日志：错误、客户端会话、导出、工具调用、反馈、日志设置和删除 |
| `models` | 项目的模型和模型系列、项目为其支付的价格、模型目录、弃用和生命周期 |
| `aliases` | 别名路由：创建、修改、删除和追踪 |
| `keys` | API 密钥、服务账号、来源、密钥策略和平台密钥 |
| `limits` | 组织和项目的限额与预算，以及 Kaeso 为没有次数上限的网页搜索设置的搜索次数 |
| `guardrails` | 护栏及其检查的项目 |
| `caching` | 响应缓存和存储的响应 |
| `prompts` | 提示词库：提示词、版本、标签和用量 |
| `evals` | 数据集和评测 |
| `mcp` | MCP 服务器及其工具，以及项目的 MCP 门户和工具访问权限 |
| `members` | 组织和项目的成员、邀请、组、角色、权限和智能体 |
| `providers` | 服务商密钥和自定义服务商 |
| `settings` | 组织、项目和账户设置：安全、Webhook、共享链接、审计日志、头像、归档 |
| `instance` | 实例，供实例管理员使用：用户、组织、设置、审计日志和更新 |

## 交互视图

在支持 [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) 的客户端中（例如网页版和桌面版 Claude），询问本周花了多少钱时，Kaeso 的用量视图会在对话中打开；客户端有侧边栏时则在对话旁打开。视图显示该期间的合计、一张图表，以及排名靠前的模型、服务商或密钥，并带有 Kaeso 文字标识和 **在 Kaeso 中打开**，可在控制台中打开同一页面。

背后的工具是 `show_usage_stats`。所有参数都是可选的：

| 参数 | 取值 | 默认值 |
| --- | --- | --- |
| `metric` | `requests`、`tokens`、`cost`、`latency` 或 `errors`：图表显示的内容 | `requests` |
| `range` | `24h`、`7d` 或 `30d`，截至当前 | `7d` |
| `group_by` | `model`、`provider` 或 `key`：细分的依据 | `model` |
| `org` | 组织；您属于多个组织时必填 | 您唯一的组织 |
| `project` | 组织中的单个项目，而不是全部项目 | 全部项目 |

- **数据。** 该工具读取与控制台概览相同的用量：7 天和 30 天读取每日用量，24 小时和延迟读取按小时汇总的请求日志。延迟取最慢一小时的第 95 百分位，以及中位小时的第 50 百分位。
- **权限。** 组织需要 `usage.org.view`，项目需要 `usage.view`；只有拥有 `costs.org.view` 或 `costs.view` 时才显示费用。缺少权限时，调用会以 `insufficient_rights` 及其批准链接失败，视图会通过 **在 Kaeso 中批准** 显示该链接。
- **操作。** 在视图中选择指标、期间或细分方式时，视图会通过客户端以智能体的权限再次调用该工具。视图按客户端的语言以英语、德语或简体中文显示，并跟随其浅色或深色主题。
- **不支持 MCP Apps 时。** 不显示视图的客户端（例如 Claude Code）会收到一段简短的文字摘要，并以 `structuredContent` 收到相同的数据。

该工具通过 `_meta.ui.resourceUri` 关联其视图，视图是类型为 `text/html;profile=mcp-app` 的资源 `ui://kaeso/stats`，通过 `resources/read` 获取。`initialize` 和 `server/discover` 的能力声明将 MCP Apps 声明为扩展 `io.modelcontextprotocol/ui`。视图是网关随二进制文件一起提供的单个 HTML 文档：不从别处加载任何内容，不包含令牌，并请求该扩展允许的最严格策略，不允许任何外部连接、脚本、样式、字体、图片或框架。它自身的 `Content-Security-Policy` 只允许其唯一的内联脚本，因此没有任何代码能执行 `eval`。视图把来自 Kaeso 的每个值都作为文本显示。

## 协议、令牌和策略

客户端开发者和管理员可以在 [MCP 协议、令牌和策略](mcp-protocol.md)中找到其余内容：传输方式、版本和错误，访问令牌、刷新令牌和 OAuth 端点，限制每个智能体的策略，Kaeso 对智能体调用和更改的记录，以及管理智能体的 Platform API 路由。

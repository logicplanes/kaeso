---
title: MCP 门户 API
description: 通过 MCP 调用项目的工具并使用其提示词，并查阅门户的登录方式、版本和错误。
order: 18
---

每个项目的 MCP 门户位于实例域名下的 `/mcp/<项目 ID>`。任何 MCP 客户端都可以用具有**工具**能力的 API 密钥调用它，或以个人身份通过 OAuth 登录。下面的示例使用 `KAESO_API_KEY` 中的密钥和 `KAESO_PROJECT` 中的项目 ID 列出项目的工具：

```bash tab="curl"
curl "https://kaeso.example.com/mcp/$KAESO_PROJECT" \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -H "MCP-Protocol-Version: 2025-11-25" \
  -d '{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}'
```

```python tab="Python"
import asyncio
import os

from mcp import ClientSession
from mcp.client.streamable_http import streamablehttp_client

URL = f"https://kaeso.example.com/mcp/{os.environ['KAESO_PROJECT']}"


async def main():
    headers = {"Authorization": f"Bearer {os.environ['KAESO_API_KEY']}"}
    async with streamablehttp_client(URL, headers=headers) as (read, write, _):
        async with ClientSession(read, write) as session:
            await session.initialize()
            listed = await session.list_tools()
            print([tool.name for tool in listed.tools])


asyncio.run(main())
```

```ts tab="TypeScript"
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";

const url = new URL(`https://kaeso.example.com/mcp/${process.env.KAESO_PROJECT}`);
const transport = new StreamableHTTPClientTransport(url, {
  requestInit: { headers: { Authorization: `Bearer ${process.env.KAESO_API_KEY}` } },
});
const client = new Client({ name: "my-agent", version: "1.0.0" });
await client.connect(transport);
const { tools } = await client.listTools();
console.log(tools.map((tool) => tool.name));
```

## 登录

| 调用方 | 登录方式 |
| --- | --- |
| 您自己的应用或智能体 | 项目中具有**工具**能力的 API 密钥，作为 `Authorization: Bearer sk-kso-…` 发送 |
| claude.ai、ChatGPT 或 Grok Build（原 Cursor）等客户端 | 以个人身份进行 OAuth：客户端从门户的第一个回答中找到登录方式，由本人在同意页面上允许它 |

没有有效登录的请求会收到 401，并带有 `WWW-Authenticate: Bearer resource_metadata="…"`。`/.well-known/oauth-protected-resource/mcp/<项目 ID>` 的元数据把 Kaeso 列为授权服务器，范围为 `tools`。客户端用客户端 ID 元数据文档表明身份，或自行注册。它们的令牌只在签发它们的门户有效，**工具**下的**断开连接**会立即使其失效。

无论哪种方式，调用都以个人或服务账号的身份运行：密钥的所有者，或允许该客户端的人。他们需要项目中的 `tools.use`，其工具访问权限决定他们能看到哪些工具（见[工具](../console/tools.md#决定谁可以调用哪个工具)）。两者都只能在组织和项目的[允许的网络](../console/api-keys.md#允许的网络)之内使用，密钥还必须在其自身的列表之内；来自其他地方的调用，门户会以写明调用方地址的 403 `permission_denied` 拒绝。

## 版本和方法

门户通过 Streamable HTTP 使用 MCP 版本 `2025-03-26`、`2025-06-18`、`2025-11-25` 和 `2026-07-28`。版本 `2026-07-28` 是无状态的：每个请求都要发送 `MCP-Protocol-Version`、`Mcp-Method`，`tools/call`、`resources/read` 和 `prompts/get` 还要发送 `Mcp-Name`，并在 `_meta` 中写明版本，与 [MCP 服务器](mcp-protocol.md#协议)相同。`server/discover` 会列出门户支持的版本。较早的版本以 `initialize` 开始，没有该请求头的请求按 `2025-03-26` 处理。

| 方法 | 作用 |
| --- | --- |
| `server/discover` | 门户的版本、能力和服务器信息 |
| `initialize`、`ping` | `2026-07-28` 之前版本的版本协商，以及存活检查 |
| `tools/list` | 您可以调用的工具。名称由服务器的简称、两个下划线和工具名组成，例如 `x__create_post` |
| `tools/call` | 用工具的 `arguments` 调用一个工具。服务器的流式回答会以事件形式传递 |
| `resources/list`、`resources/read` | 您可以调用的工具的 [MCP Apps 视图](#mcp-apps-视图)和[服务器的资源](#服务器的提示词和资源)，以及其中之一 |
| `resources/templates/list` | 服务器的资源模板 |
| `prompts/list`、`prompts/get` | 项目的[提示词](#提示词)和服务器自己的提示词，以及填入参数后的某个提示词 |

通知会收到 202，没有正文。其他方法会收到 `-32601`，在版本 `2026-07-28` 中状态码为 HTTP 404。缺少请求头或请求头与请求不符时，会收到 HTTP 400 和 `-32020`；门户不支持的版本会收到 `-32022`。

## MCP Apps 视图

使用 [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) 构建的服务器会为部分工具指定交互视图，Claude 等客户端会在对话中显示这些视图。门户会传递这些视图，因此它们通过 Kaeso 使用时与直接连接服务器时一样：

- Kaeso 在登录服务器和列出工具时告诉服务器其客户端可以显示视图（`io.modelcontextprotocol/ui` 扩展），因此只向这类客户端列出视图的服务器也会向门户列出视图。
- 工具的 `_meta` 按服务器列出的样子传给客户端，视图的 `ui://` 地址会像工具名称一样加上服务器的简称：服务器 `x` 的 `ui://board/today` 变为 `ui://x/board/today`。`resources/list` 列出您可以调用的工具的视图，`resources/read` 用 Kaeso 的登录从服务器获取某个视图，并原样传递其 HTML 和 `_meta`（其中包括视图的内容安全策略）。您不能调用、已关闭或正在等待审核的工具的视图会被视为不存在：返回 `-32002`，在版本 `2026-07-28` 中返回 `-32602`，与 [MCP 服务器](mcp-protocol.md#错误)相同。
- 视图会用服务器自己的名称调用其服务器的工具。只有一个带视图的服务器有该名称的工具时，门户会把该名称视为这个工具，调用会经过与其他调用相同的检查、限额和日志。

每次客户端读取视图时，视图的 HTML 都来自服务器；对已变更工具的审核涵盖其定义，而不涵盖其视图。

## 提示词

门户把项目自己的[提示词](../console/prompts.md)作为 MCP 提示词提供，Claude Code 等客户端会把它们作为命令提供。门户列出未归档且带有 `production` 标签的提示词，仅提供给在项目中拥有 `prompts.view` 的调用方。对其他调用方，列表为空，每个名称都视为不存在。

- **参数。** `production` 版本的每个变量都是一个参数。没有默认值的参数为必填；其他参数的说明会写出其默认值。
- **消息。** `prompts/get` 按请求中 `kaeso-prompt-variables` 的方式填入参数，并返回该版本的消息。MCP 提示词只包含用户和助手消息，因此系统消息会作为用户消息出现在原来的位置。
- **版本。** 移动 `production` 后，下一次 `prompts/get` 得到的内容随之改变。版本的模型和设置不包含在内：客户端会把消息发送给它自己的模型。
- **错误。** 名称不存在、缺少参数或参数未知，或值不是字符串时，返回 `-32602`，并说明需要修改什么。

## 服务器的提示词和资源

门户还会把项目 MCP 服务器的提示词和资源转发给可以调用该服务器某个已开启工具的调用方：决定其工具的开关和工具访问权限，同样决定这些内容。Kaeso 以调用方的身份询问每个服务器，使用服务器的共享登录或调用方自己的登录，并略过 10 秒内没有返回列表的服务器。

- **提示词。** 服务器的提示词与其工具一样以句柄开头命名：服务器 `x` 的 `draft_post` 是 `x__draft_post`，列在项目自己的提示词之后。`prompts/get` 把参数交给服务器，并原样返回其回答，包括拒绝。如果项目提示词同名，`prompts/get` 得到的是项目的提示词。
- **资源。** 资源的 URI 与视图一样，在其协议名之后加上服务器的句柄：服务器 `x` 的 `file:///notes/today.md` 是 `file://x//notes/today.md`，其模板 `notes://topics/{topic}` 是 `notes://x/topics/{topic}`。`resources/read` 读取服务器自己的 URI，并把回答中的每个 URI 换回门户中的名称。服务器的 `ui://` 资源是 MCP Apps 视图，只会作为您可以调用的工具的视图提供。
- **不记录，不审核。** 这些回答不在请求日志中，已更改工具的审核也不涵盖它们：与视图的 HTML 一样，客户端每次询问时它们都来自服务器。

## 错误

| 发生了什么 | 客户端收到什么 | 记录为 |
| --- | --- | --- |
| 门户中没有该工具 | JSON-RPC 错误 `-32602`，提示重新列出工具 | 不记录 |
| 工具已关闭，或您的工具访问权限不包含它 | JSON-RPC 错误 `-32602`，说明该怎么做 | `tool_off`、`denied` |
| 工具在等待管理员审核 | JSON-RPC 错误 `-32602` | `tool_changed` |
| 达到工具调用速率 | 带 `Retry-After` 的 HTTP 429 和 JSON-RPC 错误 `-32000` | `limited` |
| Kaeso 无法登录服务器，或无法访问它 | `isError: true` 的工具结果，附 Kaeso 的消息 | `upstream_auth`、`upstream_unreachable` |
| 服务器回答太慢、内容太多，或返回 HTTP 或协议错误 | `isError: true` 的工具结果，附 Kaeso 的消息 | `timeout`、`too_large`、`upstream_error` |
| 工具本身失败 | 服务器自己的 `isError: true` 结果，原样传递 | `upstream_error` |

门户等待回答的时间为 `mcp_portal.call_timeout`，默认 60 秒，最多传递 `mcp_portal.response_limit`，默认 4 MiB（见[配置](../self-hosting/configuration.md)）。每次调用都会出现在[请求日志](../console/request-logs.md)的**工具**下。

## 下一步

- [MCP 门户](../concepts/mcp-portal.md)：了解服务器、项目、连接和审核如何配合。
- [工具](../console/tools.md)：在控制台中开启工具并连接客户端。
- [MCP 服务器](mcp.md)：从编程智能体管理实例本身。

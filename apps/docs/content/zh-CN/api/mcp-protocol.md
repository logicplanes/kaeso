---
title: MCP 协议、令牌和策略
description: MCP 服务器的协议和错误、令牌和 OAuth 端点、限制智能体的策略，以及 Kaeso 记录的内容。
order: 17
---

本页是为 Kaeso 构建 MCP 客户端和管控智能体的参考：服务器如何使用 MCP、它返回的错误、令牌和 OAuth 端点、限制每个智能体的两项策略、Kaeso 对智能体操作的记录，以及控制台用来管理智能体的路由。连接客户端、登录和选择权限的步骤见 [MCP 服务器](mcp.md)。

## 协议

- **地址。** `POST https://kaeso.example.com/mcp`。
- **传输。** Streamable HTTP，每个请求一条 JSON-RPC 消息，以 JSON 响应。当 `enable_toolsets` 改变了列表且客户端接受 `text/event-stream` 时，它以事件流响应，先发送 `notifications/tools/list_changed`。在 `2026-07-28` 中，`subscriptions/listen` 以该智能体的 `notifications/tools/list_changed` 事件流响应，30 分钟后结束。`GET` 和 `DELETE` 返回 405 和 `Allow: POST`。
- **协议版本。** `2026-07-28`、`2025-11-25`、`2025-06-18` 和 `2025-03-26`。版本 `2026-07-28` 是无状态的：每个请求都要发送 `MCP-Protocol-Version`、`Mcp-Method`，`tools/call` 和 `resources/read` 还要发送 `Mcp-Name`，并在 `_meta` 中写明版本。较早的版本以 `initialize` 开始：如果 Kaeso 支持客户端请求的版本，就返回该版本，否则返回 `2025-11-25`。在 `2026-07-28` 中，每个结果都在 `_meta` 中以 `io.modelcontextprotocol/serverInfo` 写明服务器。
- **方法。** `server/discover`、`initialize`、`ping`、`tools/list`、`tools/call`、`resources/list`、`resources/templates/list`、`resources/read`，以及 `2026-07-28` 中的 `subscriptions/listen`。通知返回 202。
- **身份验证。** `Authorization: Bearer kso_at_…`。
- **`Origin`。** 可选。如果发送，必须是实例的源或 `KAESO_CORS_ALLOWED_ORIGINS` 中的一个。
- **请求体。** 最大为 `KAESO_BODY_LIMITS_PLATFORM_API`，默认 1 MiB。

## 错误

| 状态码 | 何时 |
| --- | --- |
| 400 | 请求体不是 JSON（`-32700`）或包含批处理（`-32600`），`MCP-Protocol-Version` 指定了 Kaeso 不支持的版本（`-32022`，`data.supported` 列出支持的版本），或请求头与请求不一致（`-32020`）。 |
| 404 | 版本 `2026-07-28` 中的未知方法（`-32601`）。 |
| 401 | 没有令牌，或令牌已结束。`WWW-Authenticate` 包含 `Bearer resource_metadata="https://kaeso.example.com/.well-known/oauth-protected-resource/mcp"`，令牌已结束时还带 `error="invalid_token"`。 |
| 403 | 实例不允许智能体，或 `Origin` 指向其他站点。 |
| 405 | 对 `/mcp` 使用 `GET` 或 `DELETE`。 |
| 413 | 请求体过大。 |
| 429 | 来自您地址的未知令牌过多（[API 密钥限流](../self-hosting/configuration.md#api-密钥限流)）。`Retry-After` 说明何时可以重试。 |
| 503 | Kaeso 无法访问其数据库。 |

在较早的版本中，未知方法返回状态 200 和 JSON-RPC 错误 `-32601`，未知工具返回 `-32602`。未知资源返回 `-32002`，版本 `2026-07-28` 中返回 `-32602`。失败的工具调用返回 200，带 `isError: true` 和文本 `<type>: <message>`。类型是 Platform API 的[错误类型](platform-api.md#错误)，缺少权限时为 `insufficient_rights`（[缺少权限](mcp.md#缺少权限)）。

## 令牌

| 令牌 | 前缀 | 有效期 |
| --- | --- | --- |
| 访问令牌 | `kso_at_` | 1 小时 |
| 刷新令牌 | `kso_rt_` | 直到智能体被撤销或 90 天未使用。每次使用都会换成新的 |
| 授权码 | `kso_ac_` | 5 分钟，只能使用一次 |

刷新令牌或授权码被第二次使用时，整个登录随之结束，因为其中之一必定已经泄露。由此登录得到的所有令牌都会失效，智能体必须重新连接。

智能体会一直工作，直到您撤销它，或它 90 天没有请求。停用其用户也会使它停止，为实例关闭智能体同样如此。凡是结束其用户所有会话的操作也会撤销它：重置密码或双重身份验证，或由实例管理员结束会话。凡是因登录不再有效而结束批准它的会话的操作，也会撤销它：更换或断开为该会话登录的身份提供商、取消账户与该身份提供商的关联、通过 SCIM 将账户从该身份提供商的组织中移除，或在它是通过密码或登录链接登录后批准时，对该账户要求单点登录。连接到项目门户的客户端也会以同样的方式结束。

## OAuth 端点

Kaeso 自己就是授权服务器。其颁发者是实例的公共 URL，例如 `https://kaeso.example.com`（[`KAESO_PUBLIC_URL`](../self-hosting/configuration.md#监听)）。

- `GET /.well-known/oauth-protected-resource/mcp`：资源元数据：`/mcp` 的地址、作为其授权服务器的 Kaeso，以及 scope `kaeso`。也可通过 `/.well-known/oauth-protected-resource` 获取。
- `GET /.well-known/oauth-protected-resource/mcp/{project}`：项目的 MCP 门户作为独立资源 `/mcp/proj_…`，scope 为 `tools`。
- `GET /.well-known/oauth-authorization-server`：授权服务器元数据：下列端点、唯一的 PKCE 方法 `S256`、仅限公共客户端（`none`）、客户端 ID 元数据文档，以及每次重定向中的 `iss`（RFC 9207）。
- `POST /oauth/register`：注册客户端（RFC 7591），带 1 到 10 个重定向 URI，并返回其 `client_id`（`cli_…`）。重定向 URI 使用 HTTPS、任意端口的回环地址或私有 scheme。
- `GET /oauth/authorize`：接受 `response_type=code`、`client_id`、`redirect_uri`、`state` 以及带 `code_challenge_method=S256` 的 `code_challenge`。如果发送 `resource`，它是 `/mcp` 的地址（`scope` 为 `kaeso`），或项目的门户（`scope` 为 `tools`）；`state` 最多 2000 个字符。有人授权过该客户端的智能体之后，被拒绝的请求才会带着 `error` 返回环回地址或私有方案的重定向 URI；在此之前，以及对 HTTPS 地址，改由控制台显示错误。
- `POST /oauth/token`：表单编码。`grant_type=authorization_code` 带 `code`、`client_id`、`code_verifier`，以及 OAuth 2.0 要求的 `redirect_uri`（发送时必须与授权时的一致；遵循 OAuth 2.1 的客户端会省略它）；或 `grant_type=refresh_token` 带 `refresh_token` 和 `client_id`；或 `grant_type=urn:ietf:params:oauth:grant-type:device_code` 带 `device_code` 和 `client_id`。
- `POST /oauth/device_authorization`：表单编码的 `client_id`，以及按需发送的 `scope` 和 `resource`（RFC 8628），供 [Kaeso CLI](../cli/index.md) 等没有浏览器的智能体使用。响应包含 `device_code`、由八个字母组成的 `user_code`（例如 `BCDF-GHJK`）、作为 `verification_uri` 的控制台 `/device` 页面、900 秒的 `expires_in` 和 5 秒的 `interval`。您在 `/device` 输入验证码后进入授权页面。在您决定之前，令牌端点返回 `authorization_pending`；客户端询问得比间隔更频繁时返回 `slow_down`。之后它返回一次令牌，或返回 `access_denied`。已过期的验证码得到 `expired_token`。
- `POST /oauth/revoke`：表单编码的 `token`。结束该令牌所属的登录；对未知令牌也返回 200。

按照 RFC 8252 的规定，回环重定向 URI 每次登录都可以换端口。其主机和路径必须与注册时一致。

客户端也可以不注册，而是把其客户端 ID 元数据文档的 HTTPS 地址用作 `client_id`，claude.ai 就是这样做的。无论 `mcp_servers.allowed_networks` 开放了哪些网络，Kaeso 都只从公共地址获取该文档（最多 5 KiB），并保留 10 分钟。文档必须把该地址写作 `client_id`，列出其重定向 URI，且不要求客户端认证；授权页面会显示文档所在的主机。

智能体在重启后会保留其 `client_id`，但 Kaeso 会删除从未完成登录的注册，新数据库中也没有任何注册。当智能体使用 Kaeso 不认识的 `client_id` 和回环重定向 URI 登录时，Kaeso 会以该 ID 将其重新注册为“MCP client”，登录继续进行。您可以在授权页面上为它改名。对于其他重定向 URI，控制台会提示它不认识该智能体。

任何人都可以注册客户端并发起登录，因此 Kaeso 对两者都有限制。每个地址每小时最多注册 20 个客户端，每 15 分钟最多发起 30 次登录、发送 120 次令牌请求和 30 次撤销请求。对设备验证码的询问单独计数，每 15 分钟最多 900 次；每个账户每 15 分钟最多输入 10 个设备验证码。超出后，端点返回 429，带 `temporarily_unavailable` 和 `Retry-After`；`/oauth/authorize` 则打开控制台，请您稍后再试。Kaeso 最多保留 1000 个尚未完成登录的注册，最旧的先删除；每个客户端只保留最新的 20 个登录请求。未知的访问令牌计入 [API 密钥限流](../self-hosting/configuration.md#api-密钥限流)。

## 策略

两项策略限制每个智能体，任何智能体都无法更改它们：

| 策略 | 设置 | 默认值 | 由谁更改 |
| --- | --- | --- | --- |
| 实例的策略 | 是否允许智能体登录，以及实例管理员的智能体在实例上最多可拥有的权限 | 开启，**配置** | 实例管理员（[实例管理](../console/instance-administration.md#允许智能体)） |
| 组织的策略 | 是否允许成员的智能体在组织中行事，以及它们在其中最多可拥有的权限 | 开启，**完全访问** | 拥有**更改成员角色**的成员（[组织和项目](../console/organizations-and-projects.md#允许成员的智能体)） |

收紧策略后，每个智能体在下一次请求时即受影响。为实例关闭智能体后，每个智能体都会收到 403。为某个组织关闭智能体后，智能体在该组织中收到 403，在其他地方照常工作。

组织和项目的[允许的网络](../console/api-keys.md#允许的网络)同样约束智能体：在设有列表的组织或项目中，智能体的调用只有来自列表内的地址才能通过，否则会收到写明该地址的 403 `permission_denied`。智能体的其他组织不受影响。

## 活动和审计

Kaeso 将智能体的每次工具调用保留 90 天：工具、目标、结果、时间和 IP 地址。您可以在**设置** › **账户** › **智能体**下该智能体的页面中查看（[管理您的智能体](../console/account.md#管理您的智能体)）。

智能体所做的更改和其他更改一样写入审计日志，操作者类型为 `agent`。`actor.id` 是它所代表的用户，`actor.agent` 以 `id`、`name` 和 `model` 标明该智能体。`by_agents=true` 只列出智能体所做的更改，适用于实例、组织和项目的审计日志。

| 操作 | 记录时机 |
| --- | --- |
| `agent.authorize` | 您授权一个智能体 |
| `agent.update` | 您重命名智能体 |
| `agent.rights_update` | 您更改智能体的权限 |
| `agent.revoke` | 您撤销一个智能体 |
| `agent.org_access_revoke` | 组织管理员对某个智能体关闭组织 |
| `instance.agents_policy` | 实例管理员更改实例的智能体策略 |
| `security.agents_policy` | 组织更改其智能体策略 |

## Platform API 路由

控制台通过以下路由管理智能体，它们在 [`openapi.json`](platform-api.md#openapi-文档) 中带有 `agents` 标签。`me` 下的路由需要控制台会话。

| 路由 | 访问 | 作用 |
| --- | --- | --- |
| `GET me/agents`、`GET me/agents/{agent}` | 会话 | 您的智能体，最新的在前，包括模型系列、客户端、权限（`grant`，限于当前会话可打开的组织和区域）、创建时间和上次使用时间 |
| `PATCH me/agents/{agent}` | 会话 | 更改 `name` |
| `PUT me/agents/{agent}/rights` | 会话 | 在当前会话可打开的组织和区域内替换智能体的权限；未打开的部分保持原有权限。授予它原本没有的敏感权限需要[近期登录](platform-api.md#近期登录) |
| `DELETE me/agents/{agent}` | 会话 | 撤销智能体。其令牌立即失效 |
| `GET me/agents/{agent}/activity` | 会话 | 其工具调用，最新的在前，当前会话可打开的组织和区域之外的 ID 置为 `null` |
| `GET me/agents/catalogue` | 会话 | 按层级列出可授予智能体的每项权限、各预设及其上限、实例预设、不会授予智能体的权限以及模型系列 |
| `GET me/agents/grantable` | 会话 | 当前会话在每个已打开的组织和项目中可以授予智能体的权限 |
| `POST me/agent-requests/view`、`…/approve`、`…/deny` | 会话 | 授权页面。每个都接受页面 `#request=` 中的 `request` |
| `GET orgs/{org}/agents` | `members.view` | 可以在组织中行事的成员智能体 |
| `DELETE orgs/{org}/agents/{agent}` | `members.rights.update`，会话 | 对该智能体关闭组织。其成员可以重新开放 |
| `GET orgs/{org}/security/agents` | `org.view` | 组织的智能体策略，`{"allowed": true, "max": "full"}` |
| `PUT orgs/{org}/security/agents` | `members.rights.update`，会话 | 设置该策略。`max` 为 `observer`、`builder`、`operator` 或 `full` |
| `GET instance/settings/agents` | `instance.system.view` | 实例的智能体策略，`{"allowed": true, "max": "configure"}` |
| `PUT instance/settings/agents` | 实例管理员，会话 | 设置该策略。`max` 为 `none`、`read`、`configure` 或 `admin` |

智能体的权限是一个 `grant`，在读取或设置它的每个路由中都相同：

```json
{
  "preset": "builder",
  "customized": false,
  "instance": [],
  "account": ["account.view", "account.keys.view"],
  "orgs": [
    {
      "org": "org_…",
      "included": true,
      "rights": ["org.view", "usage.org.view"],
      "projects": {
        "all": true,
        "rights": ["project.view", "models.view"],
        "selected": []
      }
    }
  ],
  "future_orgs": null
}
```

- `orgs` 为用户的每个组织各有一项。未列出的组织，或带 `"included": false` 的组织，对智能体关闭。
- 当 `"all": false` 时，`selected` 以 `{"project": "proj_…", "rights": […]}` 列出项目，其他项目保持关闭。
- `future_orgs` 为 `null`，或为用户以后加入的组织设置 `{"rights": […], "project_rights": […]}`。响应会把智能体由此进入的组织列为已包含，并在用户和该组织策略允许的范围内带上这些权限，因此原样保存后它仍保持开放。
- `customized` 表示选择预设后权限是否改动过。改动过时，控制台会显示它最初基于的预设。

## 下一步

- [MCP 服务器](mcp.md)：连接客户端、登录，并决定智能体能做什么。
- [Platform API](platform-api.md)：使用平台密钥调用每个工具背后的路由。
- [MCP 门户 API](mcp-portal.md)：为客户端提供项目自有 MCP 服务器的工具。

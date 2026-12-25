---
title: Open WebUI
description: 将 Open WebUI 连接到您的实例，并把每个人的聊天归属到其本人。
order: 7
---

Open WebUI 把 Kaeso 当作 OpenAI 端点访问，可以所有人共用一个密钥，也可以使用每个人自己的登录。

## 连接 Open WebUI

设置 `OPENAI_API_BASE_URL=https://kaeso.example.com/v1` 和 `OPENAI_API_KEY`（[Open WebUI 设置](https://docs.openwebui.com/reference/env-configuration)）。

若要通过 Kaeso 进行文档搜索，还要设置 `RAG_EMBEDDING_ENGINE=openai`、`RAG_OPENAI_API_BASE_URL=https://kaeso.example.com/v1` 和 `RAG_OPENAI_API_KEY`；它不沿用聊天连接的设置。在 `RAG_EMBEDDING_MODEL` 中填写项目的一个嵌入模型。

## 按成员归属聊天

使用一个密钥时，Open WebUI 中的每次聊天都计入密钥所有者。Open WebUI 也可以改为发送每个人登录时获得的访问令牌，Kaeso 随后把每个请求作为该成员的请求来记录、限制和计费。Kaeso 自行检查令牌的签名、签发方、受众和有效期，不会为每个请求调用您的提供商。两个应用都必须通过组织的 OIDC 提供商登录。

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

令牌可以调用密钥能调用的所有模型 API，并经过相同的检查（[Model API](../api/model-api.md)）。如 Open WebUI 那样不发送 `store` 时，Responses API 不会在服务商处保存任何内容。Platform API 和 MCP 门户只接受 Kaeso API 密钥。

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

- [API 密钥](../console/api-keys.md)：把 Open WebUI 的密钥限制在它需要的模型内，或为它设置过期日期。
- [限额和预算](../console/limits-and-budgets.md)：限制每个人可以消耗的 Token 数量或金额。

---
title: 概念
description: 了解本文档使用的术语，以及 Kaeso 如何处理请求、格式和权限。
order: 4
---

这些页面说明 Kaeso 的工作方式，让您在依赖它之前就知道会发生什么。本文档的所有页面都按同一含义使用下面这些术语。

## 术语

- **实例。** 一套 Kaeso 部署：网关、控制台及其数据库，使用同一个域名（[运维](../self-hosting/index.md)）。
- **实例管理员。** 负责运行这个实例的用户，管理其用户、组织和设置。实例管理员在组织内没有任何权限（[实例管理](../console/instance-administration.md)）。
- **组织。** 包含成员、服务商密钥、平台密钥和项目（[组织和项目](../console/organizations-and-projects.md)）。
- **项目。** 包含模型目录、API 密钥、服务账号、限额和请求日志。组织中的所有项目地位相同，新组织中还没有项目。
- **成员。** 组织中的一个人。成员拥有一个组织角色，并在其所在的每个项目中拥有一个项目角色。
- **服务账号。** 供软件使用的项目成员，例如部署或任务。创建密钥的人离开后，它的密钥仍然有效。
- **权限、角色。** 一项权限允许一类操作，例如 `keys.all.view`。角色是一组有名称的权限（[权限](rights.md)）。
- **API 密钥。** `sk-kso-…`，属于某个项目中一名成员或一个服务账号的密钥。勾选**模型**时它调用模型，勾选**平台 API** 时它管理该项目（[API 密钥](../console/api-keys.md)）。
- **平台密钥。** `sk-kso-org-…`，通过 Platform API 管理整个组织的密钥。它从不调用模型。
- **服务商。** Kaeso 调用其模型的公司，例如 OpenAI、Anthropic 或 Groq。它的 ID（如 `groq`）在模型名称和设置中指代该服务商（[服务商](providers.md)）。
- **服务商密钥。** 组织用于某个模型服务商（如 OpenAI 或 Anthropic）的密钥，Kaeso 用它调用服务商。应用永远看不到它（[服务商密钥](../console/provider-keys.md)）。
- **主密钥。** 实例自己的密钥，用于加密它存储的机密信息，例如服务商密钥（[备份和主密钥](../self-hosting/backups.md)）。
- **目录。** 项目可以调用的模型及其价格、限制和能力。它们来自 [KPMR](../kpmr/index.md)，项目也可以添加自定义模型或覆盖字段（[模型和别名](../console/models-and-aliases.md)）。
- **KPMR。** Kaeso Provider & Model Registry，为每个实例提供经 Logicplanes 审核的模型数据（[KPMR](../kpmr/index.md)）。
- **别名。** 项目为其目录中的模型起的名称，例如 `fast`，其路由可以回退到其他模型（[别名路由](alias-routes.md)）。
- **限额。** 针对项目、成员或密钥的请求速率或 Token 速率，或 Token 预算或支出预算。硬性预算会拒绝请求，软性预算只发出提醒（[限额和预算](../console/limits-and-budgets.md)）。
- **请求日志。** 一个模型请求的记录：状态、Token、费用、耗时，以及在保留时的内容（[请求日志](../console/request-logs.md)）。
- **API 格式。** 请求及其回复的形式：OpenAI Chat Completions、Responses 或 Embeddings，Anthropic Messages，Gemini，或 OpenAI 的 Images API、ElevenLabs 的 API 等媒体 API（[各服务商的 API](provider-apis.md)）。
- **KPP。** Kaeso Provider Protocol，一种统一格式：网关把每种 API 格式转换为它，再从它转换回去（[格式转换](format-translation.md)）。
- **模型 API、Platform API。** 实例的两个 API。应用在 `/v1`、`/v1beta` 和 `/v2` 上调用模型，控制台和脚本在 `/platform/v1` 上管理实例（[API](../api/index.md)）。
- **来源。** 绕过 Kaeso 调用服务商的客户端（例如 Claude Code），它把请求上报给项目，在项目中作为已观测请求被记录和统计（[来源](sources.md)）。
- **MCP 服务器、MCP 门户。** MCP 服务器提供工具，例如在 X 上发帖。每个项目都在 `/mcp/<项目 ID>` 有一个 MCP 门户，把其服务器的工具提供给 claude.ai 等客户端（[MCP 门户](mcp-portal.md)）。

## 下一步

- [服务商](providers.md)：了解 Kaeso 调用哪些服务商、如何使用其中一个，以及它们之间的差异。
- [支持的服务商](supported-providers.md)：查阅每个服务商的 ID、格式和密钥。
- [服务商补充说明](provider-notes.md)：了解部分服务商的其他须知事项，例如密钥、地域和模型。
- [各服务商的 API](provider-apis.md)：查看每个服务商能通过哪些模型 API 调用，以及对应的模型。
- [请求流程](request-flow.md)：跟随一个模型请求走过网关，了解它会得到哪种错误以及如何计费。
- [别名路由](alias-routes.md)：把每个指向别名的请求送到合适的模型，并在某个模型失败时回退。
- [格式转换](format-translation.md)：了解应用调用其他服务商的模型时，哪些内容能够保留。
- [限额如何运作](limits.md)：了解进行中的请求会占用多少预算和速率，以及支出预算会拒绝哪些功能。
- [权限](rights.md)：查阅每项权限、哪些角色拥有它，以及授予它的规则。
- [模型生命周期](model-lifecycle.md)：了解 Kaeso 如何提醒项目哪些模型即将停用，并把它们切换到替代模型。
- [货币](currencies.md)：按欧洲央行每日汇率，以组织自己的货币显示其支出、价格和预算。
- [MCP 门户](mcp-portal.md)：把 MCP 服务器的工具提供给 AI 客户端，并使用 Kaeso 的登录、权限、限额和日志。
- [来源](sources.md)：统计并记录编程代理和其他网关绕过 Kaeso 直接发往服务商的请求。

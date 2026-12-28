---
title: 权限
description: 查阅组织、项目、实例和账户中的每项权限、谁拥有它，以及授予权限的规则。
order: 4
---

一项权限允许一类操作，写作 `resource.action`，例如 `keys.all.view`。`orgs/{org}` 下的每个 Platform API 操作都只检查一项权限，检查对象为其路径中的组织或项目。[成员和角色](../console/members-and-roles.md)介绍如何在控制台中授予角色和权限。

在控制台会话中管理自己的账户不需要任何权限。实例管理是用户上的一个标记，而不是角色：它授予每项[实例权限](#实例权限)，但不授予组织或项目中的任何权限。智能体需要单独获得每项实例权限和[账户权限](#账户权限)（[智能体](#智能体)）。

## 说明

下面的表格用以下说明标注部分权限：

- **需要。** 该权限只能与它列出的权限一起授予。每项组织权限都还需要 `org.view`，每项项目权限都还需要 `project.view`。授予某项权限却缺少其所需权限的更改会被 Kaeso 拒绝，但已存储的权限从不会因此改变。
- **敏感。** 该权限会暴露敏感数据或难以撤销。请谨慎授予。
- **需近期登录。** 通过控制台会话使用该权限时，需要在过去 15 分钟内登录过。
- **仅限 Kaeso Cloud。** 该权限在自托管实例上不起作用。

## 角色

每位组织成员有一个组织角色。每位项目成员和每个服务账号有一个项目角色。在角色之上，还可以单独添加或移除权限。更改一个角色会影响所有持有该角色的人。

内置角色在每个组织中都相同，任何人都无法更改。在 Platform API 中，其 ID 为其英文名称的小写形式。

| 组织角色 | 描述 |
| --- | --- |
| 所有者 | 拥有所有权限，包括未来版本新增的权限；只有所有者可以管理所有者。 |
| 管理员 | 管理组织和所有项目，但不能删除组织、转让所有权或更改账单。 |
| 财务 | 管理账单，并查看所有项目的用量和费用。 |
| 开发者 | 创建项目，查看用量、费用、服务商密钥和 MCP 服务器；在被添加的项目中工作。 |
| 审计员 | 查看整个组织以供审查，包括审计日志和所有项目，但不做任何更改；看不到提示词或输出。 |
| 成员 | 查看组织及其成员；在被添加的项目中工作。 |

| 项目角色 | 描述 |
| --- | --- |
| 管理员 | 管理项目：成员、密钥、服务账号、模型、工具、限额、日志和设置。 |
| 开发者 | 调用模型和工具，选择项目的工具，并可查看项目，包括提示词和输出。 |
| 查看者 | 查看项目的设置、模型、工具、限额、密钥、用量和日志元数据，并使用其工具。 |

### 每个内置角色拥有的权限

组织角色还拥有在所有项目中的权限，叠加在成员在各项目中自身的项目角色之上：

| 组织角色 | 组织权限 | 在所有项目中的权限 |
| --- | --- | --- |
| 所有者 | 全部，包括未来版本新增的权限 | 全部 |
| 管理员 | 除 `org.delete`、`org.ownership.transfer` 和 `billing.manage` 之外的全部 | 全部 |
| 财务 | `org.view`、`members.view`、`projects.view.all`、`logs.storage.view`、`usage.org.view`、`costs.org.view`、`usage.share`、`billing.view`、`billing.manage`、`org.limits.view`、`org.limits.manage` | 无 |
| 开发者 | `org.view`、`members.view`、`projects.create`、`provider_credentials.view`、`providers.custom.view`、`mcp_servers.view`、`guardrails.view`、`logs.storage.view`、`usage.org.view`、`costs.org.view`、`usage.share`、`org.limits.view` | 无 |
| 审计员 | `org.view`、`members.view`、`projects.view.all`、`provider_credentials.view`、`providers.custom.view`、`mcp_servers.view`、`guardrails.view`、`platform_keys.view`、`webhooks.view`、`logs.storage.view`、`usage.org.view`、`costs.org.view`、`billing.view`、`audit_log.view`、`audit_log.export`、`org.limits.view` | 查看者的权限去掉 `tools.use`，以及 `project.audit_log.view` |
| 成员 | `org.view`、`members.view`、`usage.share` | 无 |

| 项目角色 | 权限 |
| --- | --- |
| 管理员 | 所有项目权限 |
| 开发者 | 查看者的权限，以及 `api.request`、`playground.use`、`keys.own.create`、`keys.own.manage`、`logs.content.view`、`logs.feedback.manage`、`tools.manage`、`sources.manage`、`prompts.manage`、`datasets.view`、`datasets.manage`、`datasets.logs.add`、`evals.view`、`evals.run` |
| 查看者 | `project.view`、`project.members.view`、`service_accounts.view`、`keys.all.view`、`models.view`、`tools.view`、`tools.use`、`limits.view`、`logs.metadata.view`、`sources.view`、`prompts.view`、`usage.view`、`costs.view` |

有两项组织权限还会延伸到每个项目中。`projects.view.all` 授予 `project.view`，`projects.archive.any` 授予 `project.view` 和 `project.archive`。

成员在某个项目中的权限来自三部分：其项目角色的权限、其组织角色在所有项目中的权限，以及这两项权限所延伸的权限。加入组织不会让成员加入任何项目：他们加入邀请中指定的项目，或之后被添加到的项目。

### 自定义角色

- 拥有 `roles.manage` 时，组织最多可以定义 50 个自定义角色，范围为组织或项目。组织角色包含组织权限和在所有项目中的权限。项目角色包含项目权限。
- 拥有 `org.view` 的任何人都可以看到自定义角色。
- 名称为 1 到 50 个字符，在同一组织和范围内唯一，不区分大小写。名称不能是 `custom`，也不能与该范围内置角色的名称相同。描述最多 200 个字符。两者都只能是一行，不能包含不可见字符。
- 自定义角色无法设置所有者。所有者只能是内置角色，且只有所有者拥有 `org.ownership.transfer`：任何自定义角色或单独更改都无法授予它。
- 成员、有效的服务账号或待处理的邀请所持有的角色无法删除。通过单点登录加入的人员所获得的角色也无法删除。

## 授权规则

每次更改角色和权限都遵循以下规则：

1. **只授予自己拥有的权限。** 您只能在同一范围内授予自己拥有的权限：组织中的组织权限，该项目中的项目权限。只有在所有项目中都拥有某些权限时，才能授予在所有项目中的这些权限。以下操作都适用此规则：
   - 更改成员的角色或权限；
   - 发出邀请或重新发送邀请；
   - 添加项目成员；
   - 创建或更改服务账号或自定义角色；
   - 选择单点登录角色。
2. **只对同级者操作。** 只有当您拥有成员在该范围内的所有权限时，才能更改该成员的角色和权限，或将其移除。在项目中，这也包括成员的组织角色在该项目中赋予的权限。更改或归档服务账号时同样如此。
3. **所有者管理所有者。** 只有所有者才能设置、更改、移除和邀请所有者，在组织及其每个项目中都是如此；也只有所有者才能转让所有权。组织永远不会失去最后一位所有者。
4. **检查所需权限。** Kaeso 会检查更改所授予的每项权限需要什么。更改不能移除某项保留权限所需的权限，即使该保留权限已缺少它所需的另一项权限。如果更改自定义角色后，某个持有者会拥有一项权限却缺少它所需的权限，Kaeso 会拒绝该更改。持有者自己的权限永远不会因此改变。
5. **密钥没有自己的权限。** API 密钥在其项目中以其成员或服务账号的身份行事。组织的平台密钥在其组织中以管理员角色的权限行事。

[Platform API](../api/platform-api.md) 介绍了权限、角色和授权的路由。

## 组织权限

### 组织

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `org.view` | 查看组织 | 查看组织及其设置和角色。 |  |
| `org.update` | 编辑组织 | 重命名组织，并更改其图片和常规设置。 |  |
| `org.delete` | 删除组织 | 计划删除组织，或在等待期间将其恢复。 | 敏感；需近期登录 |
| `org.ownership.transfer` | 转让所有权 | 让另一位成员代替您成为所有者；仅所有者拥有此权限。 | 敏感；需近期登录；需要 `members.view` |
| `webhooks.view` | 查看 Webhook | 查看组织的 Webhook、它们接收的内容以及最近的投递（从不显示机密）。 |  |
| `webhooks.manage` | 管理 Webhook | 添加、更改、测试和删除 Webhook，并轮换其签名密钥。 | 敏感；需近期登录；需要 `webhooks.view` |

### 成员与访问

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `members.view` | 查看成员 | 查看成员及其角色和权限。 |  |
| `members.invite` | 邀请成员 | 通过邮件邀请他人，并授予您自己可授予的角色。 | 需要 `members.view` |
| `members.invites.revoke` | 取消邀请 | 取消待处理的邀请。 | 需要 `members.view` |
| `members.remove` | 移除成员 | 将成员移出组织，并归档其在组织中的密钥。 | 敏感；需要 `members.view` |
| `members.rights.update` | 更改成员角色 | 更改成员的组织角色和单项组织权限。 | 需要 `members.view` |
| `roles.manage` | 管理角色 | 创建、编辑和删除组织的自定义角色。 |  |

### 项目

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `projects.view.all` | 查看所有项目 | 查看所有项目，包括该成员未加入的项目。 |  |
| `projects.create` | 创建项目 | 创建项目，创建者成为项目管理员。 |  |
| `projects.archive.any` | 归档任意项目 | 归档任意项目及其所有密钥。 | 敏感；需要 `projects.view.all` |

### 服务商

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `provider_credentials.view` | 查看服务商密钥 | 查看组织的服务商密钥（仅元数据，绝不含密钥内容）。 |  |
| `provider_credentials.create` | 添加服务商密钥 | 为组织添加服务商密钥。 | 需近期登录；需要 `provider_credentials.view` |
| `provider_credentials.replace` | 更改服务商密钥 | 替换和重命名服务商密钥，选择各服务商的默认密钥，并将密钥分配给项目。 | 需近期登录；需要 `provider_credentials.view` |
| `provider_credentials.delete` | 删除服务商密钥 | 从组织中移除服务商密钥。 | 敏感；需要 `provider_credentials.view` |
| `providers.custom.view` | 查看自定义服务商 | 查看组织的自定义服务商及其地址和格式。 |  |
| `providers.custom.manage` | 管理自定义服务商 | 添加、修改和删除组织的自定义服务商，即接收其请求和密钥的端点。 | 敏感；近期登录；需要 `providers.custom.view` |

### MCP 服务器

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `mcp_servers.view` | 查看 MCP 服务器 | 查看组织的 MCP 服务器、其工具以及 Kaeso 登录它们的方式（不含任何机密）。 |  |
| `mcp_servers.manage` | 管理 MCP 服务器 | 添加、登录、修改和删除 MCP 服务器，并批准其已更改的工具。 | 敏感；近期登录；需要 `mcp_servers.view` |

### 安全

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `security.sso.manage` | 管理 SSO | 配置组织的身份提供商，以及经由它加入的人员的角色。 | 需近期登录 |
| `security.sso.require` | 要求 SSO | 要求此组织管理的账户只能通过其 SSO 登录。 | 敏感；需近期登录 |
| `security.2fa.require` | 要求双重验证 | 要求成员使用双重验证。 | 需近期登录 |
| `security.key_policy.manage` | 设置密钥有效期 | 设置组织的密钥最长有效期。 |  |
| `security.allowed_networks.manage` | 设置允许的网络 | 设置可以使用组织 API 密钥的网络。 | 需近期登录 |
| `guardrails.view` | 查看防护规则 | 查看组织的防护规则以及使用它们的项目（不含其机密）。 |  |
| `guardrails.manage` | 管理防护规则 | 添加、更改、测试和删除防护规则，并选择使用它们的项目。 | 敏感；近期登录；需要 `guardrails.view` |

### 密钥

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `platform_keys.view` | 查看平台密钥 | 查看组织的平台密钥（元数据）。 |  |
| `platform_keys.create` | 创建平台密钥 | 创建和轮换可管理组织级一切内容的组织平台密钥。 | 敏感；需近期登录；需要 `platform_keys.view` |
| `platform_keys.revoke` | 停用平台密钥 | 停用、启用或归档组织平台密钥。 | 需要 `platform_keys.view` |

### 日志与数据

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `logs.settings.manage` | 管理日志设置 | 设置日志保留期，并为组织开启或关闭内容日志和媒体保留。 | 敏感；需近期登录 |
| `logs.storage.view` | 查看日志存储 | 查看日志条目的数量及其占用的空间。 |  |
| `logs.delete` | 删除日志 | 删除组织在某一时间范围内的日志。 | 敏感；需近期登录；需要 `logs.storage.view` |

### 用量与账单

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `usage.org.view` | 查看组织用量 | 查看所有项目的用量。 |  |
| `costs.org.view` | 查看组织费用 | 查看所有项目的费用。 | 需要 `usage.org.view` |
| `usage.share` | 分享用量 | 分享自己可见的用量、成员统计和预算的只读链接，并更改和撤销自己的链接。 |  |
| `usage.share.manage` | 管理共享链接 | 查看、更改并撤销所有人的共享链接，并决定链接可以面向谁、有效多久。 | 敏感；需要 `usage.share` |
| `billing.view` | 查看账单 | 查看套餐、发票和付款状态（Kaeso Cloud）。 | 仅限 Kaeso Cloud |
| `billing.manage` | 管理账单 | 更改套餐和付款方式（Kaeso Cloud）。 | 仅限 Kaeso Cloud；需要 `billing.view` |

### 审计

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `audit_log.view` | 查看审计日志 | 查看组织的审计日志。 |  |
| `audit_log.export` | 导出审计日志 | 导出组织的审计日志。 | 需要 `audit_log.view` |

### 限额与预算

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `org.limits.view` | 查看组织限额 | 查看组织的限额和预算，它们跨组织的项目计算。 |  |
| `org.limits.manage` | 管理组织限额 | 添加、更改和移除组织的限额和预算。 | 需要 `org.limits.view` |

## 项目权限

### 项目

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `project.view` | 查看项目 | 查看项目及其设置。 |  |
| `project.update` | 编辑项目 | 重命名项目，并更改其设置和图片。 |  |
| `project.archive` | 归档项目 | 归档此项目及其所有密钥。 | 敏感 |

### 成员与访问

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `project.members.view` | 查看成员 | 查看项目成员及其角色和权限。 |  |
| `project.members.add` | 添加成员 | 将组织成员添加到项目，并授予您自己可授予的角色。 | 需要 `project.members.view` |
| `project.members.remove` | 移除成员 | 将成员移出项目，并归档其在项目中的密钥。 | 需要 `project.members.view` |
| `project.members.rights.update` | 更改成员角色 | 更改成员的项目角色和单项项目权限。 | 需要 `project.members.view` |
| `service_accounts.view` | 查看服务账号 | 查看项目的服务账号及其权限。 |  |
| `service_accounts.create` | 创建服务账号 | 创建服务账号，并授予您自己持有的权限。 | 需要 `service_accounts.view` |
| `service_accounts.rights.update` | 更改服务账号 | 重命名服务账号，并更改其角色和权限。 | 需要 `service_accounts.view` |
| `service_accounts.archive` | 归档服务账号 | 归档服务账号及其密钥。 | 需要 `service_accounts.view` |

### 模型调用

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `api.request` | 调用模型 | 通过模型 API 调用项目的模型。 |  |
| `playground.use` | 使用试验场 | 在控制台试验场中调用项目的模型。 |  |

### 密钥

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `keys.own.create` | 创建自己的密钥 | 为自己创建和轮换 API 密钥。 |  |
| `keys.own.manage` | 管理自己的密钥 | 停用、启用或归档自己的 API 密钥。 |  |
| `keys.all.view` | 查看所有密钥 | 查看项目中的所有密钥（元数据）。 |  |
| `keys.all.manage` | 管理所有密钥 | 停用、启用或归档项目中任何人的密钥。 | 需要 `keys.all.view` |
| `keys.all.create` | 为成员创建密钥 | 为此项目中其他符合条件的成员预置归其本人所有的 API 密钥。 | 敏感；需要 `project.members.view`、`keys.all.view` |
| `service_accounts.keys.create` | 创建服务账号密钥 | 为项目的服务账号创建和轮换密钥。 | 需要 `service_accounts.view` |
| `keys.platform_access.grant` | 授予密钥平台访问权限 | 授予新密钥访问 Platform API 的权限。 | 敏感；需近期登录 |
| `security.key_policy.project.manage` | 设置密钥有效期 | 设置项目的密钥最长有效期。 |  |
| `security.allowed_networks.project.manage` | 设置允许的网络 | 设置可以使用项目 API 密钥的网络。 | 需近期登录 |

### 模型

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `models.view` | 查看模型 | 查看项目的模型、别名和路由。 |  |
| `models.manage` | 管理模型 | 添加、更改和移除模型及别名。 | 需要 `models.view` |
| `prices.manage` | 管理价格 | 设置、安排和移除项目为其模型支付的价格。 | 需要 `models.view` |

### 工具

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `tools.view` | 查看工具 | 查看项目的 MCP 服务器和工具，以及连接到其门户的客户端。 |  |
| `tools.manage` | 管理工具 | 选择项目的服务器和工具、谁可以使用它们，并断开客户端。 | 需要 `tools.view` |
| `tools.use` | 使用工具 | 通过项目的 MCP 门户调用项目的工具。 | 需要 `tools.view` |

### 限额与预算

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `limits.view` | 查看限额 | 查看项目、成员和密钥的限额、预算及模型访问权限。 |  |
| `limits.manage` | 管理限额 | 更改项目、成员和密钥的限额、预算及模型访问权限。 | 需要 `limits.view` |
| `sessions.stop` | 停止会话 | 停止项目的智能体会话并结束其正在运行的请求，也可让其继续。 | 需要 `logs.metadata.view` |

### 日志与数据

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `logs.metadata.view` | 查看请求日志 | 查看请求日志：模型、Token、费用、延迟、状态和密钥。 |  |
| `logs.content.view` | 查看提示词和输出 | 查看日志中的请求和响应正文。 | 敏感；需要 `logs.metadata.view` |
| `logs.export` | 导出日志 | 导出项目的请求日志。 | 敏感；需要 `logs.metadata.view` |
| `logs.feedback.manage` | 为请求评分 | 为已记录的请求添加和移除反馈评分。 | 需要 `logs.metadata.view` |
| `logs.content.manage` | 切换内容日志 | 为此项目开启或关闭内容日志和媒体保留。 | 敏感 |
| `sources.view` | 查看来源 | 查看项目的来源、每个来源的设置以及它最近上报的内容（从不显示密钥）。 |  |
| `sources.manage` | 管理来源 | 添加、更改、停用和归档项目的来源，并更换它们的密钥。 | 需要 `sources.view` |

### 提示词与评估

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `prompts.view` | 查看提示词 | 查看项目的提示词、其版本和标签，以及每个版本的使用情况。 |  |
| `prompts.manage` | 管理提示词 | 添加提示词和版本、移动标签并归档提示词。 | 需要 `prompts.view` |
| `datasets.view` | 查看数据集 | 查看项目的数据集及其条目（包含提示词和回复），并导出它们。 | 敏感 |
| `datasets.manage` | 管理数据集 | 添加、更改、上传和归档数据集及其条目。 | 敏感；需要 `datasets.view` |
| `datasets.logs.add` | 将记录的请求添加到数据集 | 将记录的请求及其回复复制到项目的数据集中。 | 敏感；需要 `datasets.view`、`logs.content.view` |
| `evals.view` | 查看评估 | 查看项目的评估及其回复、分数和费用，并导出它们。 | 敏感；需要 `datasets.view` |
| `evals.run` | 运行评估 | 启动和取消评估；评估会以您的身份调用模型并计入您的限额。 | 敏感；需要 `evals.view`、`datasets.view` |

### 用量与费用

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `usage.view` | 查看用量 | 查看项目的用量。 |  |
| `costs.view` | 查看费用 | 查看项目的费用。 | 需要 `usage.view` |

### 审计

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `project.audit_log.view` | 查看项目审计日志 | 查看此项目中变更的审计日志。 |  |

## 实例权限

`instance/*` 下的每个路由都检查其中一项权限。实例管理员的控制台会话拥有全部这些权限。智能体需要由实例管理员在实例的智能体策略范围内逐项授予。每项实例权限都还需要 `instance.system.view`。

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `instance.system.view` | 查看系统 | 查看系统及其模型数据、实例设置和更新状态。 |  |
| `instance.settings.manage` | 更改实例设置 | 更改常规、邮件、日志、时区和账户设置，发送测试邮件，并立即获取模型数据。 | 敏感 |
| `instance.updates.manage` | 管理更新 | 立即检查新版本，并在手动更新时更改更新设置。 | 敏感 |
| `instance.updates.apply` | 安装更新 | 立即安装一个版本，开启自动更新，并选择其安装时间。 | 敏感；需要 `instance.updates.manage` |
| `instance.users.view` | 查看用户 | 查看实例的每个账户及其所在组织。 |  |
| `instance.users.manage` | 管理用户 | 邀请、停用和重新启用账户，结束其会话并重置其双重验证。 | 敏感；需要 `instance.users.view` |
| `instance.orgs.view` | 查看组织 | 查看每个组织及其成员、项目和用量。 |  |
| `instance.orgs.manage` | 管理组织 | 创建和重命名组织、任命所有者，以及计划或取消其删除。 | 敏感；需要 `instance.orgs.view` |
| `instance.audit_log.view` | 查看实例审计日志 | 查看实例的审计日志。 |  |
| `instance.audit_log.export` | 导出实例审计日志 | 导出实例的审计日志。 | 需要 `instance.audit_log.view` |

开启自动更新需要 `instance.updates.apply` 和近期登录。自动更新开启时，更改发布渠道或更新窗口会改变安装的内容和时间，因此同样需要它们；更改时区则除了 `instance.settings.manage` 之外也需要它们。切换到手动更新，以及在手动更新时更改设置，只需要 `instance.updates.manage`。

## 账户权限

智能体可以使用的 `me/*` 路由都检查其中一项权限。控制台会话不需要这些权限。每项账户权限都还需要 `account.view`，每个智能体都拥有它。

| 权限 | 名称 | 允许的操作 | 备注 |
| --- | --- | --- | --- |
| `account.view` | 查看账户 | 查看个人资料、组织、通知设置和新功能介绍。 |  |
| `account.update` | 编辑个人资料 | 更改名称、头像、语言和外观。 |  |
| `account.keys.view` | 查看个人密钥 | 查看账户在每个项目中的 API 密钥（元数据）。 |  |
| `account.keys.manage` | 管理个人密钥 | 停用、启用或归档账户的 API 密钥。 | 敏感；需要 `account.keys.view` |
| `account.notifications.manage` | 更改通知 | 选择账户接收哪些邮件。 |  |
| `account.memberships.leave` | 退出组织 | 退出账户所属的组织。 | 敏感 |

## 智能体

智能体通过 [MCP 服务器](../api/mcp.md)连接，代表授权它的用户行事。它永远不会拥有其用户没有的权限，由用户选择授予它自己的哪些权限。

### 预设

控制台为智能体提供四个预设。每个预设只是起点，您可以在其基础上添加或移除单项权限。

| 预设 | 组织权限 | 项目权限 | 账户权限 | 实例预设 |
| --- | --- | --- | --- | --- |
| 观察者 | `org.view`、`members.view`、`projects.view.all`、`mcp_servers.view`、`guardrails.view`、`webhooks.view`、`logs.storage.view`、`usage.org.view`、`costs.org.view`、`audit_log.view`、`org.limits.view` | `project.view`、`models.view`、`tools.view`、`limits.view`、`logs.metadata.view`、`prompts.view`、`usage.view`、`costs.view`、`project.audit_log.view` | `account.view` | 只读 |
| 构建者 | 开发者角色的权限 | 开发者角色的权限去掉 `logs.content.view`、`tools.use`、`datasets.*` 和 `evals.*` 权限，再加上 `models.manage` | `account.view`、`account.keys.view` | 无 |
| 运维者 | 管理员角色的权限，去掉不会授予智能体的权限 | 除 `tools.use` 外的全部 | 除 `account.keys.manage` 和 `account.memberships.leave` 外的全部 | 配置 |
| 完全访问 | 除不会授予智能体的权限外的全部 | 除 `tools.use` 外的全部 | 全部 | 管理员 |

默认预设是构建者。实例预设只适用于实例管理员：

| 实例预设 | 权限 |
| --- | --- |
| 无 | 无 |
| 只读 | `instance.system.view`、`instance.users.view`、`instance.orgs.view`、`instance.audit_log.view` |
| 配置 | 只读的权限，再加上 `instance.settings.manage`、`instance.updates.manage` |
| 管理员 | 全部实例权限 |

### 有效权限

Kaeso 在每次请求时重新计算智能体的权限，因此对用户、角色或策略的更改会立即生效：

- **在组织中：** 智能体在该组织获得的、其用户当前拥有的权限，并受组织智能体策略的限制。策略指定一个预设，智能体最多获得该预设及其之前各预设的权限。
- **在项目中：** 智能体在该项目获得的项目权限，受同一策略限制，再加上 `projects.view.all` 或 `projects.archive.any` 所覆盖的权限。只有智能体自己拥有这两项权限时，它们才会延伸到项目中。用户必须在该项目中拥有其中的每一项权限。
- **在实例上：** 智能体获得的实例权限，前提是其用户仍是实例管理员，并受实例智能体策略的限制。
- **在账户中：** 智能体获得的账户权限，以及始终拥有的 `account.view`。

不允许智能体的组织对所有智能体关闭。不允许智能体的实例会使所有智能体停止工作。

### 不会授予智能体的权限

任何智能体都不会获得 `org.ownership.transfer`、`security.sso.manage`、`security.sso.require`、`webhooks.manage` 或 `tools.use`：MCP 客户端只能通过项目的门户、由某个人登录后才能使用项目的工具，而组织的通知发往何处也只能由人来决定。智能体也不能扩大自己的访问权限、授权其他智能体或管理任何人的智能体。它们从不触及账户安全：邮箱地址、密码、双重验证、恢复码、会话、单点登录关联以及删除账户。[工具](../api/mcp.md#工具)列出智能体没有对应工具的操作。

### 敏感权限

在上面的表格中标为敏感或需近期登录的权限，对智能体而言都是敏感权限，控制台会用 ⚠ 标记。将其授予智能体需要在最近 15 分钟内登录过并进行确认。之后智能体使用它时无需自己近期登录。

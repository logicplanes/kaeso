---
title: 用 Platform API 实现自动化
nav: 自动化
description: 通过脚本为应用设置项目、模型和密钥，并读取其用量和日志。
order: 15
---

通过脚本设置应用所需的一切：项目、服务商密钥、模型，以及应用自己的 API 密钥。这些请求使用平台密钥，它在整个组织中以管理员角色的权限行事。

## 准备工作

- 一个平台密钥，在组织设置的**平台密钥**中创建，放在环境变量 `KAESO_PLATFORM_KEY` 中（[平台密钥](../console/api-keys.md#平台密钥)）。
- 组织的 ID `org_…`，可从控制台的地址中找到。
- 放在 `ANTHROPIC_API_KEY` 中的 Anthropic API 密钥；组织已有时可省略。
- `curl` 和 `jq`。

把组织的地址存入一个变量，用您组织的 ID 替换 `org_…`：

```bash
ORG_URL=https://kaeso.example.com/platform/v1/orgs/org_…
```

## 创建项目

创建项目并保存其 ID：

```bash
PROJECT=$(curl -s "$ORG_URL/projects" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"name": "Support bot"}' | jq -r .id)
```

`PROJECT` 现在保存着新项目的 ID `proj_…`。

## 添加服务商密钥

添加组织的 Anthropic 密钥。组织已有时，跳过此步。

```bash
curl -s "$ORG_URL/credentials" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d "$(jq -n --arg secret "$ANTHROPIC_API_KEY" \
    '{provider: "anthropic", name: "Production", secret: $secret}')"
```

某个服务商的第一个密钥会成为它的默认密钥；除非为项目另行分配，每个项目都使用它。响应只显示密钥的最后四个字符，Kaeso 不会再次显示密钥本身。

## 添加模型

把 Claude Haiku 添加到项目的目录：

```bash
curl -s "$ORG_URL/projects/$PROJECT/models" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"provider": "anthropic", "model_id": "claude-haiku-4-5"}'
```

Kaeso 从 [KPMR](../kpmr/index.md) 获取模型的价格、限制和能力，并在响应中显示。

## 创建应用的密钥

为应用创建一个具有开发者角色的服务账号，使它的密钥不依赖于某个人。然后为它创建一个 90 天后过期的密钥：

```bash
ACCOUNT=$(curl -s "$ORG_URL/projects/$PROJECT/service-accounts" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"name": "support-bot", "role": "developer"}' | jq -r .id)

KAESO_API_KEY=$(
  curl -s "$ORG_URL/projects/$PROJECT/service-accounts/$ACCOUNT/keys" \
    -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
    -H "content-type: application/json" \
    -d '{"name": "support-bot", "expires_in_days": 90}' | jq -r .secret
)
```

`KAESO_API_KEY` 现在保存着应用的密钥 `sk-kso-…`。Kaeso 只显示一次密钥本身，请把它存放到应用读取的位置。

## 调用模型

像应用那样，用新密钥发送一个请求：

```bash
curl https://kaeso.example.com/v1/messages \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "max_tokens": 1024,
    "messages": [
      {"role": "user", "content": "Write a haiku about gateways."}
    ]
  }'
```

响应是来自 Claude 的 Messages 回复。应用如何在代码中设置 SDK，见[模型 API](model-api.md)。

## 读取用量和日志

按模型读取项目的用量，以及它最新的十个请求：

```bash
curl -s "$ORG_URL/projects/$PROJECT/usage?group_by=model" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
curl -s "$ORG_URL/projects/$PROJECT/logs?limit=10" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
```

请求会在几秒内出现在日志中。调用方拥有 `costs.view` 权限时，用量中包含费用。用量接受以下查询参数：

- `group_by`：`day`（默认）、`week`、`month`、`model`、`provider`、`key`、`member`、`route`、`billed_to` 或 `source`，组织的用量还可按 `project` 分组。路由的键形如 `<应用格式>:<服务商格式>:<服务商>`，例如 `openai_responses:anthropic_messages:anthropic`。`billed_to` 按付费的服务商密钥分组，即请求最后一次发送时所用的密钥；未发送给任何服务商的请求，其键为 `none`。`billed_to=<key>` 可像下面的筛选条件一样按它筛选。`source` 区分网关自己的请求（`gateway`）和各个[来源](../concepts/sources.md)上报的请求（来源的 `src_…` ID）；按 `key` 分组时，来源的请求记为 `source:<id>`，按密钥筛选时不包含它们。
- `from` 和 `to`：日期，例如 `2026-08-15`。按天分组时，两者最多相隔 400 天。
- `time_zone`：按哪个时区的天、周、月和小时计算，`UTC`（默认）或 `instance`（实例的时区，控制台即如此请求）。响应在 `time_zone` 中给出所用时区：更新到此版本或更改实例时区后的几分钟内，日期仍在统计，`instance` 会返回原来的日期。如果存在更早的用量，`usage/span` 和 `usage/split` 还会在 `time_zone_since` 中给出按该时区统计的第一天。
- `model`、`provider`、`key`、`member`、`route` 和 `source`：只看一个分组的用量，写法与该分组返回的 `key` 相同，例如 `model=openai/gpt-5` 或 `key=playground`。筛选条件可以相互组合，也可以与任意 `group_by` 组合：`group_by=day&model=openai/gpt-5&key=key_…` 即一个模型经由一个密钥的每日用量。组织的用量还接受 `project`。
- `usage/split` 将一段时间拆分为最大的分组，并将每个分组与上一时段比较：`by=project`，每个分组还可用 `then=model` 继续拆分。`step` 为 `day`（默认，最多相隔 400 天）、`week` 或 `month`（两者可追溯到最早的用量），或 `hour`（最近 95 天内最多 7 天）。`top` 和 `then_top`（1 到 500，默认 7）决定列出多少个，`also` 指定一个无论多小都要列出的分组，`top_by` 决定按什么排序：`requests`（默认）、`tokens`、`errors`，或在有权查看费用时用 `cost`。其余全部归入 `other`，因此各分组及其变化相加始终等于 `total`。每个分组在本时段和上一时段的每一步都有数值，并附有整个时段的美元费用（`cost_usd`）、价格未知的请求数（`unpriced`）和媒体用量（`media`）。按小时、天和周时，上一时段恰好在若干整周之前，因此周一与周一相比；按月时则是若干个月前的相同日期。`before_counted` 说明当时是否已有计数。按 `client`、`repository`、`branch`、`alias` 和 `error_kind` 拆分时读取请求日志，最多 90 天；`times=true` 为每个分组补充响应用时的中位数和第 95 百分位数。
- `overview` 与 `usage` 并列，说明当前情况。`today` 包含当天每一刻钟的用量；平常的一天（最近四周同一星期几的中位数，不足两个时取最近七天）及其到此刻为止的用量；每个项目（对于单个项目则是每个模型）各小时的用量；以及最近一小时的响应用时。`month` 包含每天的数据、预计的月底结果和预算。`needs` 按紧急程度列出需要处理的事项：被拒绝的服务商密钥、即将用完的预算、即将停用的模型、等待决定的新模型和已更改的工具、需要登录的 MCP 服务器、即将过期的 API 密钥、被 Kaeso 关闭的 Webhook，以及失败远多于平常的时段。调用者无权查看的部分为 `null` 或不列出，`needs.missing` 说明哪些内容未能读取。`today` 是实例时区（由 `time_zone` 给出）的一天，从 `starts_at` 到 `ends_at`；`month` 的日期同样如此。
- `usage/span` 返回有用量的第一天和最后一天，便于按周或按月读取较长的时间段。
- `usage/timeline` 按 `step=minute`（最多 2 天）或 `step=hour`（最多 62 天）读取请求日志，范围从 `from` 到 `to`，时间采用 RFC 3339；不指定时读取最近一天。指定 `time_zone=instance` 时，每小时从实例时钟的整点开始计算，例如在印度对应 UTC 的半点。它需要开启请求日志。它接受相同的筛选条件以及 `failed`。指定 `group_by` 时，每个时间步按模型、服务商、密钥、成员、路由、错误类型（`error_kind`）、别名（`alias`，直接指定模型的请求为空）、端点（`endpoint`）、HTTP 状态（`status`）、响应缓存结果（`response_cache`：`hit`、`miss` 或 `bypass`，缓存关闭时为空）、客户端应用（`client`，没有 User-Agent 时为空）、来源（`source`）或（组织级）项目各有一个条目，`top` 只保留请求最多的 1 到 50 个分组。每个条目包含其请求耗时的中位数、第 95 百分位和最大值（`duration_p50_ms`、`duration_p95_ms`、`duration_max_ms`；没有任何请求有已知耗时时为 `null`，例如来源不发送耗时的已观测请求），以及到服务商首字节时间的中位数和第 95 百分位（`ttfb_p50_ms`、`ttfb_p95_ms`），单位为毫秒。按别名、端点、状态和响应缓存分组只在这里提供，`usage` 中没有；要查看某个条目的请求，请用 `status` 或 `response_cache` 筛选请求日志。完成的视频任务或图像生成会把其费用和 Token 计入结束时所在的条目，但不算作一个单独的请求，也没有耗时。`usage` 则把它们计入任务启动的那一天，即任务所占用预算的那一天。

每行用量都有 `cache_hit_rate`，即其输入中从缓存读取的占比，取值 0 到 1。没有输入的行以及嵌入的路由（从不缓存）为 `null`。按 `model` 分组时，行的 `name` 是该模型在 [KPMR](../kpmr/index.md) 中的名称，例如 `Gemini 4 Carbon`；KPMR 不认识的模型为 `null`。

日志接受 `ingress_dialect` 和 `egress_dialect` 以选择一条路由，例如 `logs?ingress_dialect=openai_responses&egress_dialect=anthropic_messages`；`source_id` 只看某个来源上报的请求（工具调用也接受它；也可以像用量那样写成 `key=source:<id>`）；`min_duration_ms` 可用来查找慢请求，例如超过某个条目 `duration_p95_ms` 的请求。日志导出接受相同的筛选条件。

在地址后加上日志条目的 ID 即可读取单个请求，例如 `logs/req_…`。项目记录内容时，条目中包含请求的内容。

## 轮换应用的密钥

在应用的密钥过期前替换它，或在密钥泄露时立即替换。轮换会创建一个名称、访问权限、模型和限额都相同的新密钥，旧密钥在 `grace_hours`（0、1、24 或 168）内继续可用。先查出密钥的 ID，再以 24 小时的宽限期轮换它：

```bash
KEY=$(curl -s "$ORG_URL/projects/$PROJECT/keys?service_account=$ACCOUNT" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" | jq -r '.data[0].id')

KEY_URL="$ORG_URL/projects/$PROJECT/service-accounts/$ACCOUNT/keys/$KEY"
KAESO_API_KEY=$(
  curl -s "$KEY_URL/rotate" \
    -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
    -H "content-type: application/json" \
    -d '{"grace_hours": 24, "expires_in_days": 90}' | jq -r .secret
)
```

`KAESO_API_KEY` 现在保存的是新密钥。请在 24 小时内把它存到应用读取的位置，之后旧密钥会过期。新密钥的 `rotated_from` 和旧密钥的 `replaced_by` 将两者关联起来，请求日志和用量则保留各个密钥自己的 ID。

## 改用项目密钥

具有平台访问权限的 API 密钥在其所属项目内同样适用，并以其成员或服务账号的权限行事。以 `Authorization: Bearer sk-kso-…` 发送。它可以凭 `models.manage` 添加模型，凭 `usage.view` 和 `logs.metadata.view` 读取用量和日志。

创建项目和添加服务商密钥属于组织权限，项目密钥永远不会拥有。属于成员的密钥可以用 `POST orgs/{org}/projects/{project}/keys` 为该成员创建更多密钥，但不超出其自身限制：不能创建具有其缺少的工具、其不可使用的模型或更晚过期时间的密钥；其自身受限额约束时不能创建任何密钥；也不能轮换其他密钥。凭 `limits.manage` 或 `tools.manage`，它只能以不放宽自身、也不让任何对象比自身更宽松的方式更改模型列表、工具列表和限额：不能为自身、其成员或其他密钥设置更宽的列表；不能提高、放宽或删除约束自身的限额；其自身受限额约束时，也不能对其他成员或密钥这样做。如何为密钥授予平台访问权限，见 [API 密钥](../console/api-keys.md)。

## 改用会话

用密码登录，把会话 Cookie 保存在文件中，并在每个更改内容的请求中发送 `Origin`：

```bash
JAR=$(mktemp)

curl -s -c "$JAR" https://kaeso.example.com/platform/v1/auth/password \
  -H "Origin: https://kaeso.example.com" \
  -H "content-type: application/json" \
  -d '{
    "email": "owner@example.com",
    "password": "correct horse battery staple"
  }'
```

之后，上面的请求改用 `-b "$JAR" -H "Origin: https://kaeso.example.com"` 代替 `Authorization` 请求头即可。会话以您自己的权限行事，并可用 `POST orgs/{org}/projects/{project}/keys` 为您自己的用户创建密钥。

开启双重验证时，`auth/password` 返回 202 和一个 `challenge`。以 `{"challenge": "…", "code": "123456"}` 的形式发送到 `POST auth/totp`，也可以用 `recovery_code` 代替 `code`。只有在实例开启密码登录时（默认开启），才能用密码登录。在新实例中，第一个用户通过 `kaeso-instance setup-link` 输出的设置链接注册（[安装](../self-hosting/installation.md)）。

## 下一步

- [Platform API](platform-api.md)：查阅每个路由、约定、错误和权限。
- [API 密钥](../console/api-keys.md)：把密钥限制在应用所需的模型和速率内。
- [限额和预算](../console/limits-and-budgets.md)：限制项目的请求数、Token 数和支出。

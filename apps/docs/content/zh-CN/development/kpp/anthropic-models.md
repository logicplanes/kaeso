---
title: Anthropic 模型列表
nav: Anthropic 模型
description: Anthropic 模型列表如何映射到 KPP 并映射回来。
order: 4
---

[Anthropic Messages](anthropic-messages.md) 编解码器以 Anthropic 的结构提供 `GET /v1/models` 和 `GET /v1/models/{model_id}`。应用的请求带有 `anthropic-version` 时被视为 Anthropic 请求（`dispatch::models_dialect`，见[模型列表](codec-design.md#模型列表)）。

- **代码：**`anthropic_messages/models.rs`
- **Fixture：**`crates/kaeso-codecs/fixtures/anthropic_messages/models/`
- **来源：**[列出模型](https://platform.claude.com/docs/en/api/models/list.md)和[获取模型](https://platform.claude.com/docs/en/api/models/retrieve.md)页面，SDK 的 `types/model_info.py`、`model_list_params.py`、`model_capabilities.py` 和 `model_line.py`，以及规范中的 `ModelInfo` 和 `ListResponse_ModelInfo_`

规范中的结构没有 `lifecycle`、`deprecated_at`、`retires_at` 和 `line`，也没有 `lifecycle` 查询参数。以文档和 SDK 为准。编码器原本会填入默认值的每个字段都按可选字段解码，并记录其缺失（形式标记 `none`），因此两种结构都能往返。

## 查询参数

`decode_models_query` 将查询字符串转换为 `ModelsQuery`。

| 参数 | KPP | 说明 |
|---|---|---|
| `limit` | `limit` | 只能是数字（不带符号），1 到 1000，只出现一次；其他情况 → `InvalidRequest`（参数 `limit`）。缺失时，网关会把文档规定的默认值 20 传给 `ModelList::page`。 |
| `after_id`、`before_id` | `after_id`、`before_id` | 非空，各出现一次；两者同时出现 → `InvalidRequest`（参数 `before_id`）。不在经过过滤和去重的列表中的 ID → `ModelList::page` 返回 `InvalidRequest`（参数 `after_id` 或 `before_id`），而不是返回一个空页，那样会悄无声息地结束应用的分页；被 `lifecycle` 过滤掉的游标也视为未知。 |
| `lifecycle[]`（SDK 发送的形式：`Querystring(array_format="brackets")`）、`lifecycle`（重复出现） | `lifecycle` | `active`、`deprecated`、`retired`；最多 3 个值（`maxItems: 3`）。其他任何值，包括逗号分隔的 `active,deprecated` → `InvalidRequest`（参数 `lifecycle`）。空列表 → `ModelList::page` 的默认值（`active` 和 `deprecated`）。 |
| 任何其他参数（例如 `client.beta.models` 发送的 `beta=true`） | extras `query.<name>` | 一个字符串，重复出现时为字符串数组。 |

名称和值都会进行百分号解码（`+` 表示空格）；转义格式错误或结果不是 UTF-8 → `InvalidRequest`。路径段 `{model_id}` 同样以百分号编码的形式到达；由网关的路由器解码，因为编解码器从不接触路径。请求头（`anthropic-beta`、`anthropic-workspace-id`）不属于查询。

## 模型信息

线路上的 `ModelInfo` 与 KPP 中的 `kaeso_kpp::ModelInfo`。

| 线路字段 | KPP | KPP 没有值时编码为 |
|---|---|---|
| `id` | `id` | （必需） |
| `type`（`"model"`） | 形式标记 `type`，仅在不同时 | `"model"` |
| `display_name` | `display_name` | `id` |
| `created_at`（RFC 3339） | `created_at`（Unix 秒） | `"1970-01-01T00:00:00Z"`：文档说明，如果发布日期未知，`created_at` 可能被设为纪元时间 |
| `lifecycle` | `lifecycle`（文档未列出的值为 `Other(s)`） | `"active"`（文档规定的默认值） |
| `deprecated_at`、`retires_at`（RFC 3339 或 `null`） | `deprecated_at`、`retires_at` | `null` |
| `max_input_tokens`、`max_tokens`（或 `null`） | `context_window`、`max_output_tokens` | `null` |
| `capabilities`（`ModelCapabilities` 或 `null`） | extras 字段 `capabilities` | `null` |
| `line`（`ModelLine` 或 `null`） | extras 字段 `line` | `null` |
| 未知键 | extras 字段 | |

`capabilities` 和 `line` 放在 extras 中，而不是类型化的 KPP 字段。`ModelCapabilities` 是一棵庞大且增长迅速的 Anthropic 功能名称树（批处理、引用、推理强度级别、思考类型、服务器工具、上下文管理策略），在其他方言中没有对应项。`line` 是 Anthropic 的产品系列（`opus`、`sonnet` 等），文档明确说不要从 `id` 推断。KPP 只会为 Anthropic 应用透传它们，而 extras 已经逐字节地做到了这一点。

**日期。** RFC 3339 的 `date-time` 会转换为 Unix 秒（应用时区偏移，截去秒的小数部分，`T` 和 `Z` 大小写均可），并写回为 `YYYY-MM-DDTHH:MM:SSZ`。如果收到的写法无法以这种方式还原（`.117Z`、`-07:00`、`t`），就保存在形式标记 `spelling` 中，只要它仍表示同一秒，就会再次写出。无法解析的日期和 1970 年之前的日期 → `ProviderError`。任何一分钟内都接受 `:60` 秒；它被视为下一分钟的第一秒，并保留其写法。`9999-12-31T23:59:59Z` 之后的 KPP 时间无法用年份为四位数的 RFC 3339 表示；当兼容 OpenAI 的 `created` 以毫秒为单位时就会出现这种情况。此时 `created_at` 取纪元时间，即文档规定的未知值，`deprecated_at` 和 `retires_at` 取 `null`。

**缺失或 `null`。** 收到时缺失的字段，或在上述默认值为某个值的地方收到 `null` 的字段，会记录在形式标记 `none` 中并以同样的方式写出。这样，没有 `lifecycle` 的较旧规范结构也能往返。Anthropic 模型上缺失的 `capabilities` 和 `line` 仍保持缺失。

## 模型列表

线路上的 `ListResponse[ModelInfo]` 与 KPP 中的 `ModelList`。

| 线路字段 | KPP | 编码为 |
|---|---|---|
| `data` | `models` | |
| `has_more` | `has_more` | 未设置时为 `false`（缺失或 `null` 记录在形式标记 `none` 中） |
| `first_id`、`last_id` | 由 `models` 推导 | 第一个和最后一个模型 ID，空页时为 `null`。收到的值若与推导出的值不同（文档示例发送的是占位符 `"first_id"` 和 `"last_id"`），会连同收到它时对应的 ID 一起保存在形式标记 `first_id` 或 `last_id` 中，并且只有当页面仍以该模型开头或结尾时才会再次写出。 |
| 未知键 | extras 字段 | |

对 Anthropic 应用有损的部分：`owned_by`（OpenAI）在这里没有对应字段，来自其他方言的 extras 会被省略（[回复](cross-format.md#回复)）。来自其他方言的模型会得到上述默认值（`display_name` 为 ID，`lifecycle: "active"`，`capabilities: null`，`line`、`max_*` 和日期为 `null`）。

在出站一侧，以下函数构建请求并读取响应：

- `encode_model_request` 构建带 `anthropic-version: 2023-06-01`、不带请求体的 `GET /v1/models/{model_id}`。这个请求也能解析 `claude-sonnet-4-5` 这样的别名（[获取模型](https://platform.claude.com/docs/en/api/models/retrieve.md)页面）。
- `encode_models_request` 构建带同一请求头的 `GET /v1/models`，附带查询中的 `limit`、`after_id`、`before_id` 和 `lifecycle[]`，每个值都经过百分号编码。其他参数为 `Unsupported`。
- `decode_models` 和 `decode_model` 接收服务商的响应。非 2xx 状态码交给 `decode_error`。

解码出的 extras 带有来源 `anthropic_messages`，但没有服务商，因为这些函数不接收 `EgressCtx`。ID 为 `.` 或 `..` 时结果为 `InvalidRequest`，因为 URL 解析器即使在百分号编码后也会去掉这样的路径段。

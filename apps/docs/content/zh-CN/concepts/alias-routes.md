---
title: 别名路由
description: 把每个指向别名的请求送到合适的模型，并在某个模型失败时回退。
order: 3
---

别名带有一条路由：应用把别名作为 `model` 发送时，请求要经过的步骤。路由可以在某个模型失败时回退到另一个模型，根据请求的内容分支，并按权重在多个模型之间分流。它还可以选择当前最便宜、最快或最空闲的模型，或者询问决策模型这是哪类请求（例如简单或复杂），再把请求交给负责这一类的模型。

```mermaid
flowchart TD
  accTitle: 一条别名路由
  accDescr: 发往别名 fast、且请求头 x-plan 为 paid 的请求交给 Claude Sonnet，Sonnet 失败时回退到 GPT-5。其他请求按调用方分流，90% 交给 Claude Haiku，10% 交给 GPT-5 mini。
  start([fast]) --> plan{x-plan 为 paid}
  plan -->|满足| sonnet[anthropic/claude-sonnet-5-5]
  sonnet -.->|回退| gpt[openai/gpt-5]
  plan -->|否则| split{按调用方分流}
  split -->|90%| haiku[anthropic/claude-haiku-4-5]
  split -->|10%| mini[openai/gpt-5-mini]
```

## 步骤

路由是由五类步骤组成的树。只含一个模型的路由，就是别名一直以来的样子。

| 步骤 | 作用 |
| --- | --- |
| 模型 | 调用项目目录中的一个模型。模型因该步骤列出的原因失败时，由其回退步骤（任意类型）接手 |
| 条件 | 规则对请求成立时走 `then`，否则走 `else`。`all` 要求每条规则都成立，`any` 只需一条 |
| 分流 | 把每个请求送进 2 到 8 个分支之一，各分支权重为 1% 到 99%，合计 100% |
| 最优 | 按 `cost`、`latency`、`throughput` 或 `least_busy` 把每个请求送进 2 到 8 个分支中最优的一个，然后是次优的分支，最后是它的回退 |
| 分类 | 询问决策模型 2 到 8 个类别中哪一个符合请求，并走该类别的分支，否则走 `else` |

一条路由最多有 32 个步骤，最多嵌套 12 层。保存时，路由中的每个模型都必须在项目的目录中。

## 条件

一个条件有 1 到 10 条规则。每条规则读取请求的一项信息：

| 字段 | 成立的情形 |
| --- | --- |
| `header` | 请求头 `equals`、`not_equals` 或 `contains` 某个值，或为 `present`、`absent`。名称为小写，值按原样精确比较，最多 200 个字符。同一请求头发送两次时，只要其中一个值匹配，`equals` 和 `contains` 即成立 |
| `format` | 应用的 API 格式 `in` 或 `not_in` 一个列表：`openai_chat`、`openai_responses`、`anthropic_messages`、`openai_embeddings`、`gemini`、`gemini_embeddings`、`openai_decisions`、`system_one`、`gemini_decisions` |
| `feature` | 请求使用或不使用 `images`、`pdfs`、`tools`、`reasoning`、`structured_output`（JSON schema）或 `streaming` |
| `input_tokens` | 输入 Token 数 `at_least` 或 `below` 某个值，按每 4 字节一个 Token 从请求大小估算 |
| `key`、`member`、`service_account` | 发送请求的 API 密钥、成员或服务账号 `in` 或 `not_in` 一个最多 100 项的列表 |

路由无法读取 `authorization`、`proxy-authorization`、`cookie`、`x-api-key`、`x-goog-api-key` 和 `api-key`，因为它们携带凭据。要按您自己的用户路由，请从应用发送 `x-plan` 这样的请求头。浏览器应用只有在实例将其列入 `KAESO_CORS_ALLOWED_HEADERS` 后才能发送它（[浏览器应用](../self-hosting/configuration.md#浏览器应用)）。

## 分流

分流为每个请求抽取一个数，并走权重覆盖该数的分支：

- `by: request` 为每个请求重新抽取，依据其请求 ID。
- `by: caller` 让每个调用方固定在一个分支上：先看 API 密钥，其次是成员，再次是服务账号。可用于 A/B 测试，让一个应用始终看到同一个模型。只要分流在路由中的位置不变，调整权重只会移动那些抽取值越过新边界的调用方。
- `by: header` 让 `header` 所指请求头的每个值固定在一个分支上，例如携带您自己用户 ID 的 `x-user-id`，这样同一个 API 密钥背后的每个用户都始终看到同一个模型。没有该请求头的请求每次重新抽取。

## 最优

最优步骤按 `by` 比较各分支，先尝试最优的分支，再尝试次优的。分支的数值取请求在该分支中到达的第一个模型的数值。

| `by` | 最优分支 | 数值 |
| --- | --- | --- |
| `cost` | 对该请求最便宜 | 按目录价格计算请求的输入 token，以及路由中各模型近期写出的输出量，输出量不超过请求的输出上限 |
| `latency` | 响应最快 | 流式请求到首个 token 的时间，其他请求到完整回复的时间，单位为毫秒 |
| `throughput` | 每秒输出最多 | 每秒输出 token：流式请求从首个 token 起算，其他请求按完整回复计算 |
| `least_busy` | 进行中的请求最少 | 接收该请求的网关正在发往该模型的请求数 |

`latency`、`throughput` 以及 `cost` 计入的输出量都是最近约十分钟的平均值，较早的请求权重较低。Kaeso 按组织、服务商和模型保存它们，并通过 Valkey 在安装的所有网关之间共享。每个网关每秒写入两次其请求测得的数据，其请求在半秒内共用它读到的数值，因此选择最多比另一个网关最新的请求晚一秒。发往其项目中某条路由所比较的模型的每个请求都会计入，直接指定该模型的请求也算。每次测量都从 Kaeso 发出得到应答的那次尝试时算起，因此之前失败的步骤不计入。流式请求和其他请求分开测量，因为它们等待的内容不同。

近期请求少于 5 个的分支不参与比较；约 5% 的请求会先尝试它，让新模型得到测量。因此每分钟只有几个请求时，步骤大多保持路由中的顺序。在路由中的任一模型应答之前，`cost` 只计算输入。数值相同或没有数值的分支保持路由中的顺序。

`least_busy` 按网关各自统计请求，包括所有路由的请求和直接指定该模型的请求。多个网关位于均匀分配请求的负载均衡器之后时，每个网关的数值会跟随整个安装的负载。

分支因步骤的 `fall_back_on` 列出的原因失败时，请求尝试次优的分支，最后一个分支之后是步骤的 `fallback`。分支中的模型会先按其自身回退列出的原因尝试该回退；它不接手的失败仍会转到下一个分支。超出其服务商或模型的[限额或预算](../console/limits-and-budgets.md)的分支会在发送任何内容之前以 `limited` 失败。密钥无权使用其模型的分支排在最后，且不显示数值。无法读取测量值时，步骤按路由中的顺序走各分支；请求绝不会因此失败。

这个步骤把每个请求发往对它费用最低的模型：

```json
{
  "type": "best",
  "by": "cost",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

这个步骤把请求发往近期响应最快的模型，两个都失败时发往第三个模型：

```json
{
  "type": "best",
  "by": "latency",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ],
  "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz3" }
}
```

这个步骤优先选择输出更快的模型，例如用于较长的回复：

```json
{
  "type": "best",
  "by": "throughput",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

这个步骤按两个模型各自正在处理的请求数分配请求：

```json
{
  "type": "best",
  "by": "least_busy",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

## 分类

分类步骤就请求向[决策模型](../api/decisions.md)提一个选择题：它的哪个类别最符合。请求走模型所选类别的分支。没有类别足够确定地符合时，或者模型无法及时作答时，请求都走 `else`，因此路由绝不会因为分类步骤而失败。

```mermaid
flowchart TD
  accTitle: 按难度划分的路由
  accDescr: 发往别名 smart 的请求先到分类步骤，由它询问决策模型请求是简单还是复杂。简单的请求交给小模型，复杂的交给强模型，模型无法足够确定归类的请求走 else，也交给强模型。
  start([smart]) --> classify{分类：simple 或 complex}
  classify -->|simple| small[openai/gpt-5-mini]
  classify -->|complex| strong[anthropic/claude-sonnet-5-5]
  classify -.->|否则| fallback[anthropic/claude-sonnet-5-5]
```

```json
{
  "type": "classify",
  "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz9",
  "branches": [
    {
      "label": "simple",
      "description": "Short questions, small edits and lookups that a small model answers well.",
      "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" }
    },
    {
      "label": "complex",
      "description": "Reasoning over several steps, code across files, analysis or long writing.",
      "min_probability": 60,
      "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    }
  ],
  "else": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" },
  "timeout_ms": 1500
}
```

| 字段 | 内容 |
| --- | --- |
| `model` | 决策模型：项目目录中能回答选择题的模型。控制台只提供这类模型 |
| `question` | 向模型提出的问题，最多 500 个字符。默认为 `Which of these describes the request best?` |
| `branches` | 2 到 8 个类别。`label` 最多 32 个小写字母、数字、`-` 和 `_`，且不能是 `else`。它的 `description` 最多 300 个字符，告诉模型哪些请求属于此类。`min_probability` 为 1% 到 99%，让类别更严格：模型把握低于它的请求走 `else` |
| `else` | 所有未被任何类别接走的请求所走的步骤 |
| `reads` | 读取用户的 `last_message`（默认）、`first_message` 或 `all_messages` |
| `system` | 模型是否同时读取请求的系统提示词；默认 `false` |
| `max_input_tokens` | 模型最多读取的文本，100 到 32,000 个 token，按每 token 4 字节估算；默认 2,000。更长的文本保留开头四分之一和结尾 |
| `timeout_ms` | 请求等待类别的时间，100 到 10,000 毫秒；默认 1,500。更短的 `kaeso-timeout` 会缩短它 |

模型只读取用户写的内容：用户消息的文本，不含工具结果，也不含客户端整体包在自有标签中的块，例如 `<system-reminder>…</system-reminder>`。根据应用与别名的交互方式选择读取内容。智能体每次请求都会发送完整对话，因此 `last_message` 为当前的提问归类，`first_message` 则让整个任务保持同一类别。

分类步骤位于所有模型之前：放在回退或 `best` 步骤中时，它会在模型已经应答之后才为请求归类，因此这样的路由会被拒绝。一条路由最多有 4 个分类步骤，一个请求最多经过其中 2 个，因此最多等待两个类别。条件和分流先做决定，所以请求只会询问它在路由中实际经过的分类步骤。

### 请求何时走 else

| 原因 | 何时 |
| --- | --- |
| `unsure` | 模型所选类别的概率低于其 `min_probability` |
| `refused` | 模型拒绝作答 |
| `timeout` | `timeout_ms` 内没有得到类别 |
| `failed` | 决策模型失败（例如返回 5xx），或其回答无法读取 |
| `limited` | 计入该决策模型的[限额或预算](../console/limits-and-budgets.md)，或服务商的速率限制 |
| `held` | 决策模型刚刚失败，正被暂时跳过，与模型步骤相同（[被跳过的步骤](#被跳过的步骤)） |
| `skipped` | 密钥无权使用该决策模型 |
| `no_text` | 请求中没有用户的文本，例如嵌入或重排请求；不会提问 |
| `token_count` | token 计数沿用先前请求得到的类别，从不为此提问 |
| `removed` | 决策模型已从目录中移除 |

实时会话在打开时没有文本，因此在每个分类步骤都走 `else`。

### 类别的费用和缓存

- 每个类别都是以调用方身份（同一个密钥、成员或服务账号）发给决策模型的独立请求。它计入所有计算该模型的限额和预算（包括请求数限额），费用按模型价格计算。请求日志以来源 `route` 显示它，并链接到它所归类的请求。应用发送了 `kaeso-log-content: off` 时，类别请求同样不保留内容。
- 文本相同的请求，在模型、问题和类别都相同的步骤上，会沿用先前请求得到的类别；类别保存在 Valkey 中，对安装中的每个网关都有效。沿用的类别不产生费用，也不计入任何限额。它保留一小时，或按 `KAESO_ROUTES_CLASSIFY_CACHE_TTL` 设定的时长；`0s` 关闭此缓存（[配置](../self-hosting/configuration.md)）。
- 护栏和[响应缓存](../console/response-cache.md)检查的是请求本身，而不是关于它的提问。

## 回退

模型步骤失败时，如果该步骤的 `fall_back_on` 列出了失败原因，Kaeso 会转到其回退步骤。其他失败以及最后一个步骤的失败，会像没有路由时一样返回给应用。

- `unavailable`：无法连接服务商、服务商超时、过载或返回 5xx；服务商拒绝项目的服务商密钥或不提供该模型；项目没有对应的服务商密钥。
- `limited`：服务商的速率限制或配额（429），或统计该步骤模型或服务商的 Kaeso [限额或预算](../console/limits-and-budgets.md)：429，或支出预算无法为请求计价时的 403。Kaeso 完全无法检查限额时（503），任何步骤都不会回退。
- `unsupported`：模型无法接受请求用到的内容，例如图片、PDF、工具或 JSON schema。Kaeso 在发送任何内容之前就能从目录得知。推理强度也算在内：模型列出了推理强度等级，但通过 Amazon Bedrock 的 Converse 回答，而 Kaeso 尚不能向其发送推理强度，并且请求之后能回退到的某个模型接受它。否则该步骤会在没有推理强度的情况下回答，没有推理强度等级的模型始终如此。如果步骤去掉的只是说明如何处理请求的设置（例如 Codex 的 `service_tier`），则不会因此回退：它以其服务商的标准价格回答。[`kaeso-left-out`](../api/replies.md#kaeso-left-out) 会列出步骤去掉的内容。
- `rejected`：服务商拒绝请求本身：400 或 413，例如上下文过长或内容被过滤；或者服务商仍提供该模型，却对请求所指的内容（例如文件）返回 404。

步骤若未列出其他原因，会在 `unavailable`、`limited` 和 `unsupported` 时回退。只有当回退模型能接受第一个模型拒绝的内容时，才加上 `rejected`，例如上下文更长的模型。

步骤的 `timeout_seconds`（1 到 3600）是 Kaeso 等待模型第一个字节、以及等待非流式回复的时长，超时后该步骤以 `unavailable` 失败。不设时使用模型自身的超时。请求可以用请求头 `kaeso-timeout`（单位为秒）为其到达的每个步骤缩短超时，例如最多等待 20 秒的交互式应用；更长的值不起作用（[超时](../api/model-api.md#超时)）。

步骤的 `retries`（0 到 3）是在服务商无法连接、连接中断、返回 5xx 或过载时，Kaeso 在该步骤失败或回退之前重试其模型的次数。每次重试前等待 0.25 到 2 秒；如果服务商的 `Retry-After` 不超过 5 秒，则按其等待，更长则不再重试。超时、速率限制或被拒绝的请求从不重试：超时的请求服务商可能仍在处理并计费。各次尝试共享该步骤的超时，流一旦开始便不再重试。未设置 `retries` 时，适用项目的**重试**设置（未设置时为 0），与直接指定模型的请求相同（[项目设置](../console/organizations-and-projects.md#更改项目设置)）。

流在带有输出后才算已应答。在此之前就失败的流（例如账户已达其套餐上限）会像以该错误应答的步骤一样回退。流带有输出后就不再回退：之后中断的流以错误事件结束，与没有路由时相同。

### 被跳过的步骤

- **密钥无权使用的模型。** Kaeso 跳过该步骤且不提及它，受限的密钥因此无法了解路由。找不到可用步骤的请求会得到 404，与未知模型相同。
- **刚刚失败过的模型。** 步骤因持续存在的原因失败后，后续请求会暂时跳过它，直接进入下一个步骤。拒绝项目密钥或余额用尽的服务商会被跳过 5 分钟，连同它的所有模型；余额用尽时，其免费模型（所有价格均为 `0`）仍可使用，而用完自身额度的免费模型只有它自己被跳过。套餐已达用量上限的账户（例如 ChatGPT 账户）会连同其所有模型按服务商所说的时长被跳过，至少 5 分钟，最长一周。服务商未给出时长时（例如 OpenAI 对 ChatGPT 套餐就不给出），账户先被跳过 5 分钟，此后每连续再次达到上限，跳过时长变为上一次的三倍，最长 2 小时；账户一旦应答，就重新从 5 分钟开始。服务商不向该密钥提供的模型会被跳过 5 分钟。速率限制按其 `Retry-After` 持续，最长 5 分钟。无法连接或过载的模型、超时或 5xx 应答持续 30 秒。只有当步骤的 `fall_back_on` 包含该原因、且后面有能应答的步骤时，Kaeso 才会跳过它；否则会再次尝试。模型一旦应答，等待即结束。一个安装中的所有网关通过 Valkey 共享这些信息：一个网关看到某步骤失败，所有网关都会跳过它；最先看到它应答的网关会为所有网关解除跳过。
- **已从目录中移除的模型。** Kaeso 跳过该步骤。移除模型会删除只路由到它的别名；同时使用其他模型的路由保留该步骤，别名的 `models` 列表中它没有 `target`。没有其他步骤可用时，请求得到 404：``The alias `fast` has no model left for this request; ask a project admin.`` 别名仍可重命名；要更改其路由，请先替换或删除该步骤。

## 限额、费用和缓存

- 请求尝试的每个步骤都计入其模型的限额，包括请求速率。失败的步骤会在下一步申请之前，归还它占用的预算额度。同一步骤的重试只计一次。
- 用量和费用以应答步骤为准，按其模型的价格计算。失败的步骤在 Kaeso 中不产生费用。不过，如果服务商在步骤超时前已处理请求，仍可能收费。
- [响应缓存](../console/response-cache.md)会针对每个步骤的模型查询，因此任一步骤的缓存回复都可以应答。
- 分类步骤的类别是发给其决策模型的独立请求，有自己的用量和费用（[类别的费用和缓存](#类别的费用和缓存)）。

## 应用和日志看到的内容

- `kaeso-model` 和 `kaeso-provider` 给出应答的步骤，或最后失败的步骤。
- `kaeso-route` 按顺序列出请求到达的每个步骤：它在路由中的路径（与试运行的命名相同）、模型和状态，失败时还有耗时（毫秒）：`"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`。密钥无权使用的步骤带 `skipped`，不带模型；因刚刚失败而被跳过的步骤带 `skipped` 和它的模型（[响应头](../api/replies.md#响应头)）。因重试模型或尝试了项目在该服务商下多个密钥（见[选择项目使用的密钥](../console/provider-keys.md#选择项目使用的密钥)）而多次发送请求的步骤带有 `tries`，即发送请求的次数，例如 `status=200;tries=2`。
- 请求到达的分类步骤会在 `kaeso-route` 中它所引向的步骤之前加入自己的一项：`"route";classify;model="openai/gpt-6-luna";label="complex";p=91;dur=212`。其中写明决策模型、类别、模型给出的概率（百分比）以及请求等待的毫秒数。沿用的类别带 `cached`。没有得到类别而走 `else` 的请求会写明原因，例如 `label="else";else="timeout"`。
- 请求到达的最优步骤会在 `kaeso-route` 中它所引向的步骤之前加入自己的一项，例如 `"route";by=latency;branch=1;b0=812;b1=304`。其中写明比较依据、先尝试的分支（从 0 起）和每个分支的数值。延迟的单位是毫秒，吞吐量是每秒 token，费用是十亿分之一美元；`explored` 表示该分支是为测量而尝试的。密钥无权使用的分支没有数值；若密钥的所有者无权查看项目费用，`cost` 步骤的所有分支也都没有数值。
- [请求日志](../console/request-logs.md)把别名记为请求的模型（应用发送规范化前的写法时，例如用 `Opus 5.5` 表示 `opus-5.5`，则记录应用发送的名称），并列出先尝试或跳过的步骤，以及每个步骤的状态、错误和耗时。它还显示每个最优步骤的选择和各分支的数值，以及每个分类步骤的类别和它发出的决策请求。用 `route_label` 可按类别筛选日志。步骤重试的尝试也会列出，标为已重试，且在其筛选中不算作回退。
- `/v1/models` 按主模型的信息列出别名：条件取 `then` 一侧，分流取权重最大的分支，最优步骤取第一个分支。密钥无权使用该模型时，别名显示它可用的第一个其他模型。
- `kaeso_alias_fallbacks_total{provider, reason}` 统计发生回退或被跳过的步骤（[健康状态和指标](../self-hosting/monitoring.md)）。
- `kaeso_upstream_retries_total{provider, outcome}` 统计步骤重新发送的请求，按某次尝试得到应答（`answered`）或每次尝试都失败（`gave_up`）区分。
- `kaeso_route_classifications_total{outcome}` 统计分类步骤给出的类别，按 `label`、`cached` 或请求走 `else` 的原因区分；`kaeso_route_classify_duration_seconds` 是它们等待类别的时长。

## 测试路由

试运行让一个请求经过路由，但不调用任何模型，也不记录日志：它显示每个条件及其中成立的规则、每个分流抽到的数字和所走的分支，以及请求会依次尝试的每个模型。对每个最优步骤，它显示数值和尝试各分支的顺序；它的 `rankings` 包含每个最优步骤的数值，请求未到达的也包括在内。试运行不询问决策模型：在 `labels` 中按路径为每个分类步骤指定要走的类别，例如 `"labels": { "route": "complex" }`；未列出的步骤走 `else`。路由无需先保存。在控制台中使用别名的**测试**标签页（[模型和别名](../console/aliases.md#测试路由)）；用脚本时，把路由和请求的特征发送到 Platform API：

```bash
curl -X POST "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/aliases/trace" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "alias": "alias_01k7a3f8m2xq4v9c5r6t8w0yz3",
    "route": {
      "type": "model",
      "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1",
      "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    },
    "request": {
      "headers": [{ "name": "x-plan", "value": "enterprise" }],
      "format": "openai_chat",
      "input_tokens": 1200
    }
  }'
```

带上 `alias` 时，按调用方和按请求头的分流会像该别名的请求一样抽取。按请求抽取的分流用 `seed` 代替请求 ID，因此相同的 `seed` 抽到相同的分支。智能体也能以只读工具的形式获得同样的试运行（[MCP](../api/mcp.md)）。

要通过路由（无论是否已保存）发送真实请求，请在 [Playground](../console/playground.md) 的请求中带上路由 `route`、它所编辑的别名 `alias` 和请求头 `headers`。请求以您的身份运行，计费并以来源 `playground` 记录，其 `kaeso-route` 响应头显示它尝试过的每个步骤，以及每个分类步骤给出的类别。

## 设置路由

在控制台中，可在别名页面上构建路由（[模型和别名](../console/aliases.md#创建别名)）。用脚本时，通过 [Platform API](../api/platform-api.md) 创建或修改别名，把路由作为 `route` 发送。下面的别名先尝试 Claude Sonnet，在 Sonnet 不可用或受速率限制时改用 GPT-5：

```bash
curl -X PATCH "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/aliases/$ALIAS" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "route": {
      "type": "model",
      "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1",
      "fall_back_on": ["unavailable", "limited"],
      "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    }
  }'
```

请求会立即使用新路由。Kaeso 拒绝的路由会在错误的 `param` 中指出字段，例如 `route.fallback.model`；试运行会拒绝同样的路由。

## 后续步骤

- [模型和别名](../console/models-and-aliases.md)：把模型加入目录，并为它们设置别名。
- [请求流程](request-flow.md)：了解请求经过的每项检查，以及会得到哪种错误。
- [限额和预算](../console/limits-and-budgets.md)：为模型设置上限，让超出的请求转到回退步骤。

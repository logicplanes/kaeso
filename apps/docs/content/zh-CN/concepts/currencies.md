---
title: 货币
description: Kaeso 以美元计算，组织如何以自己的货币显示支出、价格和预算。
order: 5
---

每个组织都有一种货币，在所有者或管理员设置其他货币之前为美元。控制台以它显示组织的每个金额：支出、模型价格和支出预算。在底层，Kaeso 以美元存储和计算每个价格和每笔费用，使限额、日志和 Platform API 保持精确且可以相加；在您查看和输入金额的地方，它按欧洲中央银行的每日汇率换算。

```mermaid
flowchart LR
  accTitle: 组织的货币在哪里起作用
  accDescr: 网关获取欧洲央行每个工作日发布一次的参考汇率。请求以美元计费和存储，组织以自己的货币查看支出、价格和预算。
  ecb[欧洲央行参考汇率]:::outside --> gateway[网关]:::accent
  gateway --> stored[以 USD 存储的支出]
  stored --> shown[以组织货币显示的支出、价格和预算]
```

## 选择组织的货币

在**设置** › 您的组织 › **常规**中，**货币**列出美元以及实例有汇率的每种货币，并附上名称。更改它需要**编辑组织**权限，并会写入审计日志；所有成员会立即看到新货币。没有汇率的实例只提供美元，并说明原因。

## 汇率从何而来

汇率是欧洲中央银行的[欧元外汇参考汇率](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html)，约 30 种货币对欧元的汇率。欧洲央行在每个工作日欧洲中部时间 16:00 左右发布。

- **每日获取。** 网关在后台获取汇率，每六小时再检查一次；获取失败会在 15 分钟后重试。请求从不等待获取。
- **首次获取。** 没有汇率的实例会获取最近 90 天的汇率，使近期支出按各自日期的汇率换算。
- **美元汇率。** 每美元汇率是同一天的交叉汇率：欧洲央行该货币的汇率除以其美元汇率，保留 12 位小数。
- **保留的汇率。** 获取失败时，Kaeso 保留已有汇率，控制台显示其日期。欧洲央行不再列出的货币保留其最后一个汇率。

实例管理员可在[实例管理](../console/instance-administration.md#更改实例设置)的**获取汇率**中关闭获取；已获取的汇率保留。运维人员可用 `exchange_rates.url` 指向镜像（[配置](../self-hosting/configuration.md#汇率)）。

## 支出

分析、概览、细分、请求日志、Playground、共享链接以及每周和每月的费用邮件都以组织的货币显示支出，例如 `€12.40`。

- **每天的汇率。** 支出按发生当天的汇率换算，周末或节假日使用前一个工作日的汇率；合计是各天金额之和。早于最早汇率的日期使用最新汇率，分析中的列表会说明使用了哪些汇率。
- **您语言的格式。** 符号、其位置和分隔符遵循您的语言，例如英语中为 `€12.40`，德语中为 `12,40 €`。
- **下载。** 细分的 CSV 和请求日志的 CSV 导出包含以组织货币计的费用（以其代码命名），旁边是供记账用的美元费用。

跨组织的实例页面保持为美元。

## 价格

KPMR 提供的价格以美元计；控制台按最新汇率以组织的货币显示。

在您手动设置价格的地方，即项目[自己的价格](#项目价格)和自定义模型，编辑器从组织的货币开始，**货币**也接受任何有汇率的其他货币。价格按输入保存，并按最新汇率以美元计费，因此在 1 欧元兑 1.1014 美元时，每百万 Token €2.50 的价格为 $2.7535；换算后的价格保留九位小数。输入某种货币时需要它的汇率；如果之后缺少该汇率，按这些价格的请求会显示未知费用，而不是错误的费用。

## 项目价格

项目可以支付自己的价格，而不是 KPMR 的价格：与服务商协商的折扣或承诺用量合同、内部分摊费率、自行托管的模型每 Token 的成本，或经销商的加价。它们位于**模型** › **价格**（[价格](../console/models-and-aliases.md#价格)），在 Platform API 中位于 `…/projects/{project}/prices`，也可以通过 `kaeso price` 管理（[命令](../cli/reference.md#kaeso-price)）。

- **按模型。** KPMR 知道的该模型的任何价格：输入、输出、缓存读取和写入、推理、音频和图片 Token、长提示词，以及按图片、秒、字符、视频、搜索或重排序查询计的价格。项目未设置的价格沿用 KPMR 的价格，除非项目自己的 Token 价格关闭了 KPMR 的这些价格（见下文）。
- **按百分比**，即 KPMR 价格的百分比，适用于一个模型或某个服务商的所有模型，例如 80 表示八折。先用模型自己的价格，其次是它的百分比，最后是其服务商的百分比。
- **从某个开始时间起**：立即，或最多五年后的某一天，例如合同的第一天。计划的价格在生效前可以取消。
- **附带备注**，例如“合同 2027”。

顺序为**项目价格 › KPMR 的目录**。项目设置的价格如果不含长提示词、图片、音频、推理或按单位价格，就会关闭 KPMR 的这些价格，使协商的价格适用于所有提示词。只有 KPMR 的每次网页搜索价格会保留，因为服务商在 Token 之外另行收取搜索费用；反过来，项目自己的每次网页搜索价格也不会关闭 KPMR 的其他价格。OpenRouter 报告的费用以及服务商为视频任务报告的费用，就是这些请求的 KPMR 价格：百分比适用于它们，项目自己的 Token 价格不会取代它们。

所有计算请求费用的地方都使用项目的价格：`kaeso-cost` 头和 `usage.cost`、请求日志及其导出、分析、支出预算以及进行中的请求所占用的额度（[限额的工作方式](limits.md)）、预算提醒、`best: cheapest` 路由步骤、Playground、评估，以及按服务商的批处理比例计算的批处理。KPMR 无法定价的模型，一旦项目为它设置价格就有了价格，因此支出预算会放行它。

有些回复会说明服务商按不同于价目表的费率计费。这时 Kaeso 会在项目支付的价格上乘以相应倍数，网页搜索除外：

| 回复中的说明 | Kaeso 的计费 |
| --- | --- |
| Anthropic 的 `speed: "fast"`（[快速模式](https://platform.claude.com/docs/en/about-claude/pricing#fast-mode-pricing)） | 价格的 2 倍 |
| Anthropic 的 `inference_geo: "us"`（[数据驻留](https://platform.claude.com/docs/en/about-claude/pricing#data-residency-pricing)） | 价格的 1.1 倍 |
| OpenAI 的 `service_tier: "flex"`（[Flex 处理](https://developers.openai.com/api/docs/guides/flex-processing)） | 价格的一半 |
| Google AI Studio 的 `serviceTier: "flex"`（[Flex 推理](https://ai.google.dev/gemini-api/docs/flex-inference)） | 价格的一半 |
| Google AI Studio 的 `serviceTier: "priority"`（[Priority 推理](https://ai.google.dev/gemini-api/docs/priority-inference)） | 价格的 1.8 倍 |
| OpenAI 其他有单独价格的 `service_tier`，例如 `fast` 或 `priority`，或由另一个模型回答的 Anthropic advisor 工具 | 目录价格，并标记为**未知**：服务商收费更高，而 KPMR 没有列出其价格 |

Claude 执行的压缩（compaction）算作单独的一次调用，按其自身提示词长度对应的价格计费。

历史保持不变。请求按 Kaeso 接受它时生效的价格计费，即使价格在请求运行期间发生变化也是如此，已记录的请求不会重新计费。请求日志为每个请求记录其价格来源（`kpmr`、`project`、`provider` 或 `source`）、项目的价格版本以及计费所用的 Token 价格。KPMR 的价格变化绝不会改变项目的价格；**价格**会显示自项目设置价格以来 KPMR 的价格何时发生了变化。

设置、计划和移除价格需要**管理价格**（`prices.manage`）权限，项目管理员拥有该权限；可以通过自定义角色把它授予负责计费的人员（[权限](rights.md)）。每次更改都会连同旧价格和新价格写入审计日志。项目的价格只属于该项目：其他项目或组织都无法读取。

## 支出预算

支出预算以组织的货币设置、显示和保存。Kaeso 按最新汇率以美元检查它，因此一旦本月支出达到当天 €40 的价值，€40 的预算就会拒绝请求。更改组织的货币会按最新汇率将其项目的每个支出预算换算到分，并把每一项写入审计日志。预算提醒及其邮件以预算的货币表示。

## 在 Platform API 中

`GET /platform/v1/orgs/{org}` 返回 `currency`，`PATCH` 设置它。用量和时间线端点、请求日志和共享链接以美元给出每个 `cost`，以组织的 `currency` 给出 `converted_cost`。支出预算的 `amount` 和 `used` 以其 `currency` 计，请求日志的 `min_cost` 筛选接受以组织货币计的金额。`GET /platform/v1/me/exchange-rates` 列出汇率（[Platform API](../api/platform-api.md)）。请求日志将费用保留到美元小数点后 12 位，用量保留到 9 位，预算则将每个请求向上取整到第 9 位，因此它们的总和可能每个请求相差十亿分之一美元。

## 后续步骤

- [组织和项目](../console/organizations-and-projects.md#更改组织设置)：设置组织的货币。
- [模型和别名](../console/models-and-aliases.md)：覆盖模型的价格。
- [限额和预算](../console/limits-and-budgets.md)：以组织的货币设置支出预算。

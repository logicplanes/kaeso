---
title: 编写文档
description: 本站每个页面都要遵守的规则，从页面该不该存在，到最后一个代码块。
order: 7
---

本站的每个页面都是 `apps/docs/content` 中的一个 Markdown 文件，每种语言一个文件夹（`en`、`de`、`zh-CN`），各文件夹中的文件名相同。文档只保存在这里；代码中的 README 保持简短，并链接到这里。如果使用、运行或集成 Kaeso 的人会注意到某个变更，它的拉取请求就要同时更新这些页面。

本页的规则具有约束力。新增或修改页面的拉取请求必须遵守它们，评审时按[检查清单](#合并之前)逐项核对。

## 每个页面都要做到的事

读者带着目标而来，先浏览，再细读。每个页面都要帮读者达成目标：

1. **开头说明读者能达成什么。** 第一句话点明结果，例如“在服务器上安装 Kaeso，并通过它发送第一个请求。”背景信息放在后面，能省则省。
2. **任务写成编号步骤。** 每一步只做一件事，并给出命令、代码或点击路径，结尾说明成功后读者会看到什么。可运行的示例放在所有选项之前。
3. **概念先用平实的话讲清楚。** 先用一两句话说明它是什么、对读者有什么意义，然后给出图示或示例，最后才是细节。
4. **参考页面便于快速查找。** 读者可以按名称找到条目：在 **本页内容** 中、在搜索中，或用浏览器的查找功能。每个条目的第一句话说明它的作用。
5. **表格只放简短的事实。** 如果每一行都需要说明，请改用[参数条目](#参数条目)或分组的小节。
6. **每段只讲一个意思**，使用主动语态，直接面向读者。
7. **结尾指明下一步去哪里。** 快速开始、指南和概览页以[下一步](#下一步)结尾。
8. **产品使用现在的名称。** Cursor 现在是 Grok Build（原 Cursor），其终端应用是 Grok Build TUI（[已更名的产品](translations.md#已更名的产品)）。
9. **三种语言内容一致。** 修改英文页面时，要在同一个拉取请求中同步修改德语和中文页面（[翻译](#翻译)）。

## 编辑页面

**在 GitHub 上：** 选择任意页面底部的**在 GitHub 上编辑**，或打开 `apps/docs/content` 中的文件，然后针对 `dev` 提出修改。GitHub 渲染页面的效果与本站基本一致，页面之间的链接在那里同样有效。

**在本机上：**

```bash
pnpm build:packages
pnpm --filter kaeso-docs dev
```

站点运行在 http://localhost:4480 上，保存后自动重新加载；终端会指出需要修复的问题。`KAESO_DOCS_PORT` 可以指定其他端口。

| 命令 | 作用 |
| --- | --- |
| `pnpm --filter kaeso-docs check:content` | 不构建站点，检查每个页面的 frontmatter、链接、锚点、图片和地址，以及每种语言是否拥有相同的页面和相同的 `order` |
| `pnpm --filter kaeso-docs build` | 把站点构建到 `apps/docs/dist`，然后检查 `apps/docs/scripts/budget.ts` 中的打包预算 |
| `pnpm --filter kaeso-docs preview` | 像静态托管那样提供构建结果 |

站点自身的代码像其他包一样经过测试（[测试](testing.md#文档站点)）。

## 页面是否值得存在

页面之所以存在，是因为真实的读者要打开它完成一件事。新增页面之前，以及每次修改页面时，回答四个问题：

1. **谁会读？** 说出读者是谁：在应用中调用模型的人、运行实例的人、使用控制台的人，或修改 Kaeso 代码的人。
2. **它服务于什么任务？** 读者读完后能做成或决定一件具体的事。“了解内部如何运作”只对马上要修改那部分代码的贡献者才算任务。
3. **别处是否已经写过？** 一个主题只有一个页面。两个页面有重叠时，由其中一个讲解，另一个链接过去。
4. **在另一个页面上写一段是否就够了？** 不到约 150 字的页面，或只罗列链接的页面，应并入读者来自的那个页面，成为其中一节。

只要有一个问题回答不了，页面就应删除或合并，而不是精简。只有 CI 才关心的数字和清单，例如打包预算或覆盖率阈值，留在执行它们的代码或配置中。文档只写出检查它们的命令。

删除页面时，在三种语言中都删除它。在同一个提交中修改所有指向它的链接，改为指向最相关的页面；构建会指出遗漏的链接。

## 页面类型

每个页面都属于五种类型之一。动笔之前先选定类型：类型决定页面的结构，混合两种类型的页面要拆开。

| 类型 | 读者想要 | 示例 |
| --- | --- | --- |
| 快速开始 | 从头到尾得到第一个可用的结果 | [快速开始](../get-started/quick-start.md) |
| 指南 | 完成一项自己已经知道需要做的任务 | [调用模型](../get-started/calling-models.md) |
| 概念 | 在依赖某个机制之前理解它如何运作 | [请求流程](../concepts/request-flow.md) |
| 参考 | 查找一个确切的事实：端点、设置或错误 | [模型 API](../api/model-api.md) |
| 故障排除 | 修复出了问题的地方 | [故障排除](../self-hosting/troubleshooting.md) |

指南说明如何完成任务，每个选项都链接到参考页面。参考页面列出每个选项，不讲故事。同一张表格绝不同时出现在两类页面上。

文件夹的 `index.md` 是概览页：用一两句话说明本部分涵盖什么，然后是本部分每个页面都依赖的内容，例如术语。它以[下一步](#下一步)结尾，列出本部分的页面，每项配一句话。

### 快速开始

~~~markdown
---
title: Quick start
description: Install Kaeso with Docker Compose, connect a provider and send your first request.
steps: true
---

Install Kaeso on a server, connect a provider and send your first request through it.

## Before you begin

- A server with Docker Engine and Docker Compose 2.24 or newer.
- An API key from OpenAI or Anthropic.

## Start Kaeso

Start every service and wait until each one is healthy:

```bash
docker compose up -d --wait
```

The command returns once the gateway, the console and the databases are healthy.

## Next steps

- [Calling models](calling-models.md): Call models from your app with the OpenAI and Anthropic SDKs.
~~~

- 一条路走到底，中途没有分支。选项和替代方案放在步骤所链接的指南中。
- 每一步是一个以动词开头的 `##` 标题。标题下先用一句话说明这一步做什么，接着是一条命令或一个代码组。最后一句话说明成功后读者会看到什么。
- frontmatter 中的 `steps: true` 会让网站为步骤编号：除列出准备事项的第一节和结尾的下一步之外，每个 `##` 小节都有编号。标题本身不写编号。只有一条步骤路径的指南也使用它。
- 如果读者在同一步骤中使用不同的工具，这一步只放一个[代码组](#代码组)，每个工具一个标签页，而不是每个工具一个小节。
- 最多十步。最后一步证明一切正常，例如第一个请求及其回复。

### 指南

~~~markdown
---
title: Stream replies
description: Show a model's reply as it is written, with the OpenAI and Anthropic SDKs.
---

Ask for a stream and Kaeso sends the reply as server-sent events, in the format of the app's SDK.

```python tab="Python"
…
```

## Handle a stream that fails

…

## Next steps

- [Model API](../api/model-api.md#streaming): Keepalives, failures and disconnects in detail.
~~~

- 第一屏就展示完成的任务：一两句话，然后是一个可运行的示例。
- 各节是读者需要的变体，每节一个以动词开头的 `##` 标题。
- 指南用不到的选项，链接到其参考页面，不在这里解释。

### 概念

~~~markdown
---
title: Request flow
description: The steps a model request takes through the gateway, from the key to the reply.
---

Every model request passes the same checks in the same order. Knowing them tells you which error a request gets and when it is charged.

```mermaid
flowchart TD
  accTitle: Request flow
  accDescr: A request is authenticated, its model resolved, its limits checked, and then it is sent to the provider.
  key[Check the key] --> model[Resolve the model] --> limits[Check the limits] --> provider[Call the provider]
```

## Check the key

…
~~~

- 先用一两句话说明这对读者为什么重要，然后是一张图示或一个简短的示例。
- 标题是名词或短语，按事情发生的顺序排列。
- 需要说明理由时用段落；概念页面很少用表格。

### 参考

~~~markdown
---
title: Model API
description: The endpoints apps call, how they authenticate and how they name models.
---

Call the model API with the OpenAI or Anthropic SDK you already use, at your install's address.

```bash tab="curl"
…
```

```python tab="Python"
…
```

```ts tab="TypeScript"
…
```

## Endpoints

| Method and path | Format |
| --- | --- |
| `POST /v1/chat/completions` | OpenAI Chat Completions |
~~~

- API 参考页面先给出一个最小的、可运行的请求[代码组](#代码示例)，然后才是事实。
- 可以在几列之间对比的简短事实（例如端点及其格式）放在表格中。每项都需要说明的设置、字段、请求头、命令和错误写成[参数条目](#参数条目)，按 `###` 标题分组。
- 标题给事物命名（`## 端点`、`### 列出模型`），从不写任务。

### 故障排除

~~~markdown
---
title: Troubleshooting
description: Common problems with an install and how to fix them.
---

Find the message or the symptom you see, then follow its fix.

## Requests fail with 401

The key is wrong, expired or disabled.

1. Open **API keys** in the project and find the key by its last characters.
2. If it shows **Expired** or **Disabled**, create a new key.
~~~

- 每个问题一个 `##` 小节。标题是读者遇到的症状，或确切的报错信息。
- 下面先用一句话说明原因，再用编号步骤给出解决办法。
- 按读者遇到的频率排列问题。

## 语气

像一位乐于助人的同事在白板前讲解那样写：直接、用词平实、没有废话。

- **直接对读者说话。** 指令以动词开头：“创建密钥”，而不是“密钥会被创建”。需要称呼读者时用“您”，但大多数句子不需要称呼。
- **主动语态，现在时。** 写“Kaeso 返回 404”，不写“将会返回 404”。说清楚是谁在做：Kaeso、网关、控制台、应用，或读者。
- **先写读者需要的内容**，再写理由。答案或操作放在段落的开头，也放在句子的开头。
- **一句话一个意思。** 句子尽量短，超过约 50 个字就拆开。不要用分号串联分句；每段最多一个分号。
- **段落要短。** 最多四句。列举四件或更多事情的段落改成列表。
- **用词平实。** 写“使用”，不写“进行使用”；不用“只需”“轻松”“请注意”“基本上”“非常”。
- **不做宣传，不含糊其辞。** 不用“强大”“无缝”“极速”“一流”。“可能”只用于真正的不确定；限制直接作为事实写出。
- **不用感叹号**，不开玩笑，不用“我们”。
- **同一事物始终用同一个词。** 使用[术语表](translations.md#术语表)中的术语和控制台自己的标签。
- **标题**不加结尾标点。表示任务的标题以动词开头（“创建密钥”）；表示事物的标题是名词（“模型名称”）。
- **按代码的实际行为描述 Kaeso。** 设置以网关的配置为准，界面标签以控制台的英文目录为准，行为以网关、KPP 和控制台为准。绝不记录不存在的功能，也不记录计划：计划放到 issue 中。

来自 Kaeso 自己的页面：

| 不要写 | 而要写 |
| --- | --- |
| 一个 Compose 文件即可运行整个实例：网关、控制台、PostgreSQL、ClickHouse、Valkey，以及 Caddy。本页从一台空服务器开始，一直到发出第一个请求。 | 在服务器上安装 Kaeso，连接服务商，并通过它发送第一个请求。 |
| 只要 Caddy 开始提供服务就算健康，它会在后台为新域名申请证书，所以在拿到证书之前 HTTPS 请求仍可能失败；`docker compose logs caddy` 会显示它何时拿到证书，或为什么拿不到。 | Caddy 获取证书期间，HTTPS 请求可能会失败一分钟左右。运行 `docker compose logs caddy` 查看证书何时就绪。 |
| 它的**模型**和**限额**可以随时在那里修改。 | 在那里随时修改它的**模型**和**限额**。 |
| `/v1/embeddings` 只调用嵌入模型，而嵌入模型只有 OpenAI 提供，嵌入模型也不服务于其他端点；混用两者的请求会以 400 被拒绝。 | `/v1/embeddings` 只服务嵌入模型，嵌入模型也不服务于其他端点。混用两者的请求，Kaeso 返回 400。 |
| 没有会话的人打开控制台页面时，会进入登录页，并把该页面放在 `next` 中，登录后再回到该页面。 | 未登录时打开控制台页面，控制台会先要求登录，然后带您回到该页面。 |

## 突出显示

格式表示某样东西是什么，而不是它有多重要。

| 格式 | 用于 | 示例 |
| --- | --- | --- |
| **粗体** | 控制台标签，与控制台显示的完全一致，用 › 连接 | **设置** › **实例** › **更新** |
| **粗体**加句号 | 列表项开头的名称，当列表逐一说明几个有名称的事物时 | **保活。** 15 秒后… |
| `代码` | 读者输入的或代码中命名的一切：命令、路径、文件名、设置、字段、请求头、模型 ID、值、带路径的 HTTP 方法 | `KAESO_DOMAIN`、`POST /v1/messages`、`claude-haiku-4-5` |
| 引号 | 控制台显示的消息，原样引用 | “邀请已撤销” |
| 链接 | 另一个页面或标题，用读者在那里能找到的内容命名 | [速率限制](../console/limits-and-budgets.md) |

- 正文中不用粗体表示强调。如果某句话真的那么重要，就把它写成[提示块](#提示块)，或作为所在小节的第一句。
- 不用斜体、下划线或大写来强调。
- 状态码、数字和单位用普通文本：404、15 秒、4 GB。
- 标题中不放链接，也不加格式；只有参考页面上命名字段的标题可以用代码格式。

## 代码示例

读者先复制代码，后读文字，所以代码必须原样可用。

- **以可运行的示例开头。** 每个 API 页面，以及每个讲应用调用 Kaeso 的指南，都要在第一屏展示一个能运行的最小请求：紧跟在引言之后、第一个 `##` 标题之前。
- **粘贴即可运行。** 读者只需修改占位符：地址 `kaeso.example.com`、环境变量 `KAESO_API_KEY` 中的密钥，以及模型 `claude-haiku-4-5` 或 `gpt-5-mini`。在网站上，**复制页面**旁的**您的地址**接收读者自己的地址，并在每个示例中用它替换 `kaeso.example.com`，因此占位符必须始终照此写出。无法避免写出字面密钥时，写作 `sk-kso-…`。同一页面使用同一个提示：“Write a haiku about gateways.”
- **其他名称也使用保留域名。** 读者的地址写作 `owner@example.com`。不属于 Kaeso 的一切，例如身份提供商或 SMTP 服务器，使用 `example.com` 或 `.example` 下的其他名称，例如 `login.example.com` 或 `smtp.example.com`。绝不出现真实的主机、密钥或人员。
- **保持最小。** 只包含示例需要的字段。指南中的代码块少于 25 行；更长的代码链接到 GitHub 上的文件。
- **密钥来自环境变量。** 代码读取 `KAESO_API_KEY`：Python 中是 `os.environ["KAESO_API_KEY"]`，TypeScript 中是 `process.env.KAESO_API_KEY`，curl 中是 `$KAESO_API_KEY`。绝不把密钥写进 SDK 代码。
- **使用官方 SDK。** Python 使用 `openai` 和 `anthropic` 的同步客户端；TypeScript 使用 `openai` 和 `@anthropic-ai/sdk`，以 ES 模块和顶层 `await` 编写。OpenAI SDK 的基础 URL 是 `https://kaeso.example.com/v1`，Anthropic SDK 的是 `https://kaeso.example.com`。读者的应用用 `pip install openai anthropic` 和 `npm install openai @anthropic-ai/sdk` 安装它们；在本仓库中工作的命令使用 pnpm。
- **展示回复。** 读者需要了解回复的结构时，在请求之后放一个 `json` 代码块，前面用一句话引出。把较长的回复删减到关键字段。
- **没有注释，没有提示符。** 代码块中从不包含注释；在代码块前面的句子中解释命令。Shell 代码块只写命令，不加 `$` 提示符，以便复制后直接运行。
- **一个代码块，一个用途。** 读者要运行的命令和要阅读的输出放在不同的代码块中。
- **每行放得下。** 桌面端一行代码大约显示 78 个字符。较长的命令用 `\` 在下一行继续，请求体的每个字段各占一行，其他代码按其格式化工具在这个宽度下的结果排版。代码在手机上会换行，`markdown` 或 `text` 代码块在任何宽度下都会换行，所以其中的正文可以写长。无法拆分、否则会改变所展示内容的行（例如回复中的错误消息）放在标记了 `wrap` 的代码块中（```` ```json wrap ````），它同样在任何宽度下都会换行。

### 代码组

凡是应用会调用 Kaeso 的地方，都用一个代码组展示同一请求的 curl、Python 和 TypeScript 写法：连续的围栏代码块，每个都带一个命名它的 `tab`。本站把它们显示为标签页，并在每个页面上记住读者的选择；GitHub 则依次显示它们。

~~~markdown
```bash tab="curl"
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

response = client.responses.create(
    model="claude-haiku-4-5",
    input="Write a haiku about gateways.",
)
print(response.output_text)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const response = await client.responses.create({
  model: "claude-haiku-4-5",
  input: "Write a haiku about gateways.",
});
console.log(response.output_text);
```
~~~

- 标签页依次为 `curl`、`Python` 和 `TypeScript`，顺序和拼写都不能变，因为记住的选择以名称为准。只有当某种语言无法完成该调用时才省略它的标签页。
- 每个标签页做同一件事。一个代码组至少有两个代码块，代码块之间只能有空行。
- 页面同时涉及两种格式时，两个 SDK 都要展示：OpenAI SDK 一个代码组，Anthropic SDK 一个代码组，每个前面用一句话点明是哪个 SDK。
- 编程工具有自己的标签页：`Claude Code`、`Codex`、`Grok Build` 和 `OpenCode`，按此顺序排列，每个标签页放该工具的设置文件或命令。工具和编程语言从不放在同一个代码组中。
- 单条命令、配置文件或回复用不带 `tab` 的普通代码块。

## 提示块

使用 GitHub 的提示语法，第一行只写类型：

```markdown
> [!WARNING]
> Everyone who uses a page can read the key it holds.
```

| 类型 | 用于 |
| --- | --- |
| `NOTE` | 读者可能忽略、但会改变其理解的内容 |
| `TIP` | 读者可以跳过的捷径或更好的做法 |
| `IMPORTANT` | 读者必须做到、否则任务无法成功的事，例如保留主密钥的副本 |
| `WARNING` | 会丢失数据、泄露机密或无法撤销的操作，并说明应当怎么做 |

- 每个 `##` 小节最多一个提示块，每页最多三个。大多数小节一个都不需要。
- 一到三句话，最多约 80 个字。更长的内容自成一节。
- 提示块直接说事。不要以“请注意”开头，也不要重复它的类型。
- 把它放在相关步骤的旁边，绝不放在页面开头。
- 不使用 `CAUTION`：改写为 `WARNING`。

## 列表、表格和段落

- **编号列表**用于读者按顺序执行的步骤。每步一个操作，以动词开头。
- **项目符号列表**用于三个或更多并列的条目。条目要么都是完整句子，要么都是短语，不要混用。
- **表格**用于读者跨列对比的简短事实，例如端点及其格式。最多四列；第一列是事物名称，其他单元格只放一个值或几个词。只有最后一列可以写句子，最多两句。
- **参数条目**用于替代每行都需要说明的表格，例如设置、请求字段、命令或错误码（[参数条目](#参数条目)）。
- **分组**用于替代过长的表格：超过约 15 行时，按读者要做的事把各行分到 `###` 标题下。
- **段落**用于理由、取舍和事物之间的联系。
- 每个列表、表格和代码块前面都用一句话引出，以冒号或句号结尾。

## 参数条目

参考页面把设置、请求字段、命令和错误码写成条目，而不是表格行。条目在任何宽度下都易于阅读，有自己的锚点，浏览器的查找功能和站点搜索都能找到它。

~~~markdown
### Listening

#### `KAESO_LISTEN`

`listen` · text · default `0.0.0.0:8080`

The address of the model API, the Platform API and the health checks.
~~~

- 标题是 `####`，只写名称，用代码格式。它的锚点就是 GitHub 生成的名称，例如 `#kaeso_listen`，其他页面可以直接链接到该条目。
- 标题下面一行列出简短的事实，用 ` · ` 分隔：先是另一个名称（例如 TOML 键），然后是类型，再是默认值或“必填”，最后是允许的范围。不适用的项省略。
- 接着写一到三句话：先说明它的作用，再说明何时需要修改。更长的解释放在指南中，由条目链接过去。
- 按读者要做的事把条目分组到 `###` 标题下，例如“监听”或“电子邮件”，顺序与读者用到它们的顺序一致。
- [配置](../self-hosting/configuration.md)页面上的设置与网关代码保持一致：如果某种语言中缺少某项设置的条目，或者条目的键、类型或默认值与网关不同，`scripts/settings-reference.test.mjs` 就会失败。

## 链接

通过文件链接到其他页面，路径相对于当前页面，与 GitHub 解析链接的方式完全一致：

```markdown
See [rate limits](limits-and-budgets.md#rates) and [the API](../api/index.md).
```

- **链接文字说明读者在那里能找到什么**：“[API 密钥](../console/api-keys.md)介绍了如何限制密钥”，绝不写“点击[这里](../console/api-keys.md)”。同一小节中不要两次链接同一页面。
- **用链接代替重复。** 另一个页面已经讲解的主题，用一句话加一个链接代替解释。
- 锚点就是 GitHub 生成的标题锚点：小写，去掉标点，空格变为连字符。同一页面中的标题写作 `[budgets](#budgets)`。
- 链接到不存在的页面或标题会导致构建失败，并给出文件和链接。
- 不支持引用式链接（`[text][ref]`），它们会显示为文本；直接写内联链接。
- 其他网站只接受 `http`、`https` 和 `mailto` 地址。仓库中不是页面的文件，链接到 GitHub（`https://github.com/logicplanes/kaeso/blob/dev/<path>`），或作为代码写出：`crates/kaeso-mail`。

## 下一步

快速开始、指南和概览页以 `## 下一步` 结尾：一个列表，每项都是一个页面链接，后跟冒号和一句话。本站把它显示为一组链接卡片。

```markdown
## 下一步

- [调用模型](calling-models.md)：用 OpenAI 和 Anthropic 的 SDK 从应用中调用模型。
- [API 密钥](../console/api-keys.md)：把密钥限制在应用需要的模型和速率之内。
```

- 两到四项，最可能的下一项任务排在最前。概览页则列出它通向的每个页面或部分，不限数量。
- 链接文字是页面标题；后面的句子说明读者在那里能做什么。
- 这种形式只用于链接列表。以链接开头、接着写成句子的列表项也会变成卡片，因此这类句子要以文字开头。
- 参考页面和故障排除页面没有“下一步”。

## 篇幅

| 部分 | 预算 |
| --- | --- |
| 标题 | 英文最多 6 个词 |
| 描述 | 一句话，最多 140 个字符 |
| 引言 | 第一个示例或标题之前的一到三句话 |
| 段落 | 最多四句 |
| 句子 | 英文尽量少于 20 个词，超过 30 个词就拆开 |
| 快速开始 | 最多 10 步，英文最多 1,200 词 |
| 指南或概念 | 英文最多 1,500 词；超出就拆分 |
| 参考 | 事实有多少就写多少；英文超过 3,000 词的页面按主题拆分 |
| 标题层级 | 只用 `##` 和 `###`；`####` 只用于参考页面上的条目 |

预算以英文页面为准，译文逐句跟随英文。

## 页面格式

```markdown
---
title: API keys
description: Create keys for apps and scripts, and keep them under control.
order: 5
---

Every request to the model API carries an API key.

## Create a key
```

| 字段 | 必填 | 含义 |
| --- | --- | --- |
| `title` | 是 | 页面标题，也是它在侧边栏、搜索和浏览器标签页中的名称 |
| `description` | 是 | 标题下方的一句话，最多 140 个字符；也是搜索引擎和链接预览显示的描述。它说明读者能做什么，而不是页面里有什么 |
| `order` | 否 | 一个整数，在所在文件夹中越小越靠前。没有该字段或数值相同的页面按文件名排列 |
| `nav` | 否 | 侧边栏中使用的较短标签 |

其他任何字段都会报错。页面标题是页面中唯一的 `#` 标题，因此正文标题从 `##` 开始。为了在 GitHub 上便于阅读，页面仍可以 `# ` 加上完全相同的标题开头；本站只会显示一次。**本页内容**列出 `##` 和 `###` 标题。

## 页面的位置

| 文件 | 地址 | 在侧边栏中 |
| --- | --- | --- |
| `content/en/index.md` | `/` | “简介”，排在最前 |
| `content/en/console/index.md` | `/console` | 用它的 `title` 命名分组，用它的 `order` 确定分组位置，并显示为“概览” |
| `content/en/console/api-keys.md` | `/console/api-keys` | 在该分组中 |
| `content/de/console/api-keys.md` | `/de/console/api-keys` | 同一页面的德语版本 |
| `content/zh-CN/console/api-keys.md` | `/zh-CN/console/api-keys` | 同一页面的简体中文版本 |

文件名就是地址：小写，单词之间用连字符连接（`provider-keys.md`）。重命名或移动文件会改变它在每种语言中的地址，所有指向它的链接都必须随之修改；构建会指出没有更新的链接。

旧地址不会保留，也不会跳转到新页面。请在同一个提交中修改所有指向该页面的链接，三种语言都要改。

分组中的子文件夹需要一个 `index.md`，文件夹最多嵌套三层。名称以 `_` 开头的文件和文件夹不会发布。

## 图片

把图片放在页面旁边，或旁边的 `images/` 文件夹中，并写上说明图片内容的替代文本：

```markdown
![包含一个密钥的 API 密钥页面](images/api-keys.png)
```

支持 PNG、JPEG、GIF、WebP、AVIF 和 SVG。来自其他网站的图片不会显示，没有替代文本的图片会导致构建失败。选择在浅色和深色背景下都清晰的图片；SVG 可以用 `@media (prefers-color-scheme: dark)` 自行切换颜色。

单独占一行的图片会显示为插图。它的标题，即文件后引号中的文字，会成为图注：

```markdown
![包含一个密钥的 API 密钥页面](images/api-keys.webp "API 密钥：项目的每个密钥。")
```

截图要再添加一个名称以 `.dark` 结尾的文件，例如在 `api-keys.webp` 旁边放 `api-keys.dark.webp`。网站在深色主题下显示它。两个文件的尺寸必须相同。不是 SVG 的插图按一半尺寸显示，所以截图时每个点要用两个像素。

控制台的截图显示开发环境的示例数据，绝不显示含真实数据的安装。控制台运行时（见[本地设置](local-setup.md)），这条命令会重新截取全部截图，涵盖每种语言以及浅色和深色：

```sh
pnpm --filter kaeso-docs screenshots
```

截图所示的页面发生变化时，请重新截取。截图中的界面使用页面的语言。

链接 `content/` 中的任何其他文件都会发布该文件。只有当读者仅凭界面标签找不到方向时，才添加截图。图片从不用来展示图示：图示要写成 [Mermaid 代码块](#图示)。

## 图示

系统、架构、请求或数据流、时序、状态和生命周期的每一张图示都写成 Mermaid 代码块。构建时会以 Kaeso 自己的样式把它绘制成浅色和深色两张图片，并跟随网站的主题切换；读者不会收到任何 Mermaid 代码。图示从不在代码块中用框线字符或箭头画出，也从不以截图或图片展示：代码块中用 `─`、`│`、`└`、`▶` 或 `→` 等字符画图会导致构建失败。

~~~markdown
```mermaid
sequenceDiagram
  accTitle: 请求流程
  accDescr: 应用把请求发送给网关，网关把它转发给服务商，并以应用的格式返回回复。
  participant App as 应用
  participant Gateway as 网关
  participant Provider as 服务商
  App->>Gateway: 应用格式的请求
  Gateway->>Provider: 服务商格式的请求
  Provider-->>Gateway: 回复
  Gateway-->>App: 应用格式的回复
```
~~~

- 选择合适的类型：`flowchart` 表示各部分及其连接，`sequenceDiagram` 表示参与方之间的请求和回复，`stateDiagram-v2` 表示生命周期。`flowchart TD`（从上到下）在手机上也易于阅读。网站会像代码块一样把图示居中放在底板上；比内容栏更宽的图示会在其中滚动。
- `accTitle:` 用几个词为图示命名，必须填写，并作为图注显示在图示下方。`accDescr:` 用一两句话说明它展示了什么；屏幕阅读器会朗读两者，搜索也能连同图示的标签找到它们。
- 标签要简短，使用页面的语言；代码中的名称保持原样。`<br>` 可以把标签分成两行。
- 用 `:::accent` 标出图示所讲的 Kaeso 部分，例如 `gateway[Gateway]:::accent`；用 `:::outside` 标出安装之外的参与方，例如应用和服务商。网站会把前者画成墨色，把后者画成虚线框。比手机屏幕更宽的图会从墨色部分开始显示。`subgraph` 会画出一条边界，例如运行 Kaeso 的服务器。它的标题位于左上角；如果那里有线条穿过，标题会沿上边缘右移，或移到底部。
- 只在图示确实有帮助时才画；简短的列表或表格往往更清楚。
- 不写 `%%` 注释、`%%{init}`，也不写 `classDef`、`class` 或 `style` 行：网站会根据 Kaeso 的设计令牌设置颜色、字体和圆角。

绘制结果提交在 `apps/docs/diagrams/` 中。`pnpm --filter kaeso-docs diagrams` 用 Chromium 绘制新增和修改过的图示，并删除不再被任何页面使用的图示；开发服务器和 `pnpm build` 也会随时补画缺失的图示。图示在绘制后被修改时，`check:content` 会失败；无法解析的图示会连同文件和行号一起报错。

## 其他语法

页面使用 GitHub 风格的 Markdown：**粗体**、_斜体_、~~删除线~~、`代码`、列表、任务列表、表格（`--:` 列右对齐，用于数字）、引用、分隔线和围栏代码块。代码块注明语言，也可以注明文件：

~~~markdown
```ts title="support-bot/src/client.ts"
export const client = new OpenAI({ baseURL: "https://kaeso.example.com/v1" });
```
~~~

所有常用语言都会高亮，包括 TypeScript（`ts`）、TSX、JavaScript、JSON、Bash（`bash`、`sh`）、Python、YAML、TOML、Rust、Go、SQL、Dockerfile、HTML、CSS、Markdown 和 diff；本站不认识的语言显示为纯文本。原始 HTML 不会渲染，而是显示为文本。唯一的例外是表格单元格中的 `<br>`，它会在单元格内另起一行；这样的单元格中不超过 30 个字符的代码不会断行。本身含有代码块的 Markdown 示例用 `~~~markdown` 围起来，这样注释检查才能把两者区分开。

当前版本写作 `\{{version}}`。构建会在正文、代码和 frontmatter 中把它替换为该版本的版本号，因此任何页面都不会落后于下一次发布。在前面加一个反斜杠则保留这些字符本身，就像本页这样。

## 翻译

修改英文页面时，要在同一个拉取请求中同时修改 `content/de` 和 `content/zh-CN`。本页的每条规则都适用于三种语言。

- **结构相同：** 相同的文件名、相同的 `order`、顺序相同的相同标题、相同的提示块，以及逐字节相同的代码块。翻译标题、描述、正文、表格和提示块。
- **链接**保留其文件；锚点改为译文页面自己的标题锚点。
- **保持不变：** 代码、命令、设置（`KAESO_*`）、路径、字段名、权限（`keys.all.view`）、产品名称、模型 ID 和代码组的标签页名称。
- **控制台标签**使用控制台自己的译文，见 `apps/console/src/i18n/locales/de` 和 `apps/console/src/i18n/locales/zh-CN`。
- **自然地表达**，不要逐字翻译，并保留每个事实和数字。译文读起来应当像是先用这种语言写成的。

写作风格和术语表见[翻译](translations.md#写作风格)。在页面上：

| | 德语 | 简体中文 |
| --- | --- | --- |
| 读者 | 英文用“you”的地方用„Sie“，绝不用 „du“。不要为了回避称呼而把句子改成被动语态 | 中性表达；必须称呼读者时用“您” |
| 正文中的指令 | 命令式：„Legen Sie einen Schlüssel an.“ | 动词在前：“创建一个密钥。” |
| 任务标题 | 不定式，动词在后：„Schlüssel erstellen“ | 动词在前：“创建密钥” |
| 描述 | 一句话 | 一句话，以“。”结尾 |
| 下一步 | `[Titel](seite.md): Ein Satz.` | `[标题](page.md)：一句话。` |

站点自身的文字，例如**在 GitHub 上编辑**或搜索，位于 `apps/docs/src/i18n/messages/en.ts`、`de.ts` 和 `zh-CN.ts` 中，并带有类型，缺少翻译会导致类型检查失败。

## README 中的图形

`.github/assets` 中的标志、图表和部署按钮都是成对的 SVG 文件，一个用于浅色页面，一个用于深色页面。GitHub 根据设备的主题或在 GitHub 上设置的模式选择文件。如果有人为白天选择了深色主题，或者切换主题后没有重新加载页面，GitHub 就会选错。因此每个文件还带有一个 `<style>`，当所在页面使用另一种主题时，它会用另一个文件的颜色来绘制。

重新绘制时，请让两个文件除颜色外保持一致，并保留 `<style>` 及其替换的每一种颜色。如果一对文件不匹配，`node --test scripts/readme-pictures.test.mjs` 会失败。更改按钮后，请在 `packages/ui/brand-assets.json` 中填入新的 SHA-256 哈希值。

## README 中的录屏

README 顶部有一段控制台的短录屏，分浅色和深色两个版本：`.github/assets/demo-light.gif` 和 `.github/assets/demo-dark.gif`，GitHub 会按读者的主题显示对应的一个。`apps/console/scripts/demo.mjs` 用 Playwright 在开发栈及其种子组织上录制这两个版本，画面里只有模拟服务商、它的占位密钥和种子数据里虚构的人员。画面从头到尾保持不变，是一个显示完整控制台的窗口：

- 从**概览**开始。
- 在**服务商**页面连接一个 Anthropic 密钥。
- 打开**请求日志**，开启**实时**，再从位于日志前几行下方的终端发送一个请求。
- 请求出现在日志中，并显示它的 token 数和费用，同时回答出现在终端里。

录屏展示控制台的原貌：控制台在哪里显示其他公司的标志，录屏里就在哪里显示。OVHcloud、HeyGen、Retell AI、Pika 和 Moark 的标志不得出现在录屏中；如果服务商选择窗口显示其中任何一个，脚本就会中止。

录制前，脚本先通过 Platform API 创建一个 API 密钥，并修改示例数据：种子数据中发往 Anthropic 的请求改为发往 Google、Mistral、DeepSeek 和 OpenAI 的模型，这样 Anthropic 对这个组织来说就是新接入的。请在录制之前截取文档的截图，或在录制后重新填充种子数据。

重新录制时，先准备一个刚填充过种子数据的栈并运行控制台，并事先安装 `ffmpeg`，例如用 `brew install ffmpeg`：

```bash
pnpm stack:down
pnpm stack:up
pnpm seed
pnpm dev
```

然后在第二个终端里运行：

```bash
pnpm demo
```

脚本以 1.5 的设备缩放比例录制一个 1,120 × 824 的窗口，因此 GIF 为 1,680 × 1,236 像素。录制时页面的运行速度是 GIF 播放速度的十分之一，因此每秒 33 帧中的每一帧都是单独截取的画面，对话框和指针的移动与屏幕上一样。录制前它会先把每个页面打开一次，这样就不必等待加载。密钥已添加的提示，以及一个侧边栏淡入另一个侧边栏的瞬间，都会略去。它在日志的显示选项中隐藏状态和耗时，让费用在侧边栏旁也有位置。脚本把两个 GIF 写入 `.github/assets`，并输出它们的大小和时长。每个 GIF 时长约十秒。任何一个大于 2.5 MB，或者达到或超过 11 秒时，脚本都会失败：后者说明电脑繁忙，录屏在某处停住了，这时请重新录制。之后请把它们新的 SHA-256 哈希值填入 `packages/ui/brand-assets.json` 的 `readme-demo-recording` 条目。

在已经录制过的栈上也能再次运行。这时它会先删除 Anthropic 密钥，归档自己的密钥，并从日志中移除之前的请求。README 链接的是 `dev` 上的 GIF，因此新的录屏在其拉取请求合并后才会显示。早期版本的 README 链接的也是这两个文件，因此请保留它们的文件名。

## 合并之前

逐一检查拉取请求新增或修改的每个页面：

- [ ] 页面值得存在：有明确的读者和任务，没有别的页面讲同样的内容。
- [ ] 它属于一种页面类型，并具有该类型的结构。
- [ ] 英文标题最多 6 个词，描述是一句说明读者能做什么的话。
- [ ] 第一屏告诉读者能得到什么；API 页面或应用指南在那里给出可运行的请求。
- [ ] 代码组依次带有 `curl`、`Python` 和 `TypeScript` 标签页，每个示例只需修改占位符即可运行。
- [ ] 句子直接面向读者，使用主动语态和现在时，没有过长的句子。
- [ ] 粗体只标记控制台标签和被说明的名称；读者要输入的一切都用代码格式。
- [ ] 表格只放简短的事实；每项都有说明的设置、字段、命令和错误写成参数条目。
- [ ] 每节最多一个提示块，每页最多三个，每个都很简短。
- [ ] 快速开始和指南以两到四个链接的“下一步”结尾，概览页则每个页面一个链接；每个链接配一句话。
- [ ] 每一句陈述都与 `dev` 上的代码一致，版本号写作 `\{{version}}`。
- [ ] 德语和中文页面表达相同的内容，行文自然，标题、提示块和代码都相同。
- [ ] `pnpm --filter kaeso-docs check:content` 通过。下一次发布会为站点地图[标注页面日期](architecture/docs-site.md#日期)，因此请不要改动 `lastmod.json`。
- [ ] 您已在站点上以浅色和深色、桌面宽度和 375 px 宽度阅读过该页面。

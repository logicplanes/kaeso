---
title: 跨格式的 Codex 对话
nav: Codex
description: Codex 对话中只有 OpenAI Responses API 能读取的 item，其他服务商会收到什么。
order: 3
---

Codex 对话包含只有 OpenAI 的 Responses API 能读取的 item。OpenAI 收到原样内容。本页说明其他所有服务商在每种格式下会收到什么来代替它们，使线程可以从 GPT 模型切换到任何其他模型，再切换回来。

## 工具历史

在 GPT 模型上开始或调用过自由格式工具的 Codex 线程包含只有 OpenAI Responses 才有的项。线程在其他格式上继续时，这些项变为普通的工具调用和结果，因此模型保留历史；其他 Responses 服务商也会这样收到其中一部分，见表格下方：

| Responses 项 | KPP |
| --- | --- |
| `custom_tool_call`（自由格式工具，例如 Codex 的 `apply_patch`） | 以该工具命名的 `Block::ToolCall`（带 `namespace` 时为 `<namespace>__<name>`），其 `input` 文本作为参数 `input` |
| `custom_tool_call_output` | `Block::ToolResult`，按 `function_call_output` 的方式读取 |
| `local_shell_call` | 名为 `local_shell` 的 `Block::ToolCall`，其 `action` 对象作为参数；没有 `call_id` 时使用其 `id` |
| `local_shell_call_output` | 对应其 `id` 所指调用的 `Block::ToolResult`；Codex 改为发送 `function_call_output` |

转换后的调用并入相邻的助手轮次，转换后的结果并入相邻的用户轮次，与 `function_call` 和 `function_call_output` 项相同。并行调用仍是一个轮次，其结果紧随其后，这是 Chat Completions 的要求。

OpenAI 原样收到这些项。没有自由格式工具的 Responses 服务商（如 SpaceX）在原位置收到 `function_call` 和 `function_call_output` 项，代替 `custom_tool_call` 和 `custom_tool_call_output`，调用由自由格式工具变成的函数工具；这些项的 `id` 和 `status` 描述的是自定义项，因此省略。SpaceX 以 422 拒绝没有 `id` 的 `custom_tool_call`，而 Kaeso 从不发送自己的 `ctc_kaeso_…` ID（`openai_responses/providers/xai/requests/codex-freeform-after-apply-patch.json`）。SpaceX 接受的是 `shell_call` 项，因此 `local_shell_call` 和 `local_shell_call_output` 按上文作为工具调用和结果发给它。发给 SpaceX 时会省略 GPT 的推理项，因为 SpaceX 无法解密 OpenAI 的 `encrypted_content`，会拒绝该请求（参见 [SpaceX](openai-responses-providers.md#spacex)）。不符合上述形状的项仍是未知块，并像未知块一样被拒绝。

## 对话中的工具

对于在 Codex 目录中设置了 `use_responses_lite` 的模型（例如 GPT-6 系列），Codex 不发送 `tools`。它的工具放在对话开头的 `additional_tools` 输入 item 中，按命名空间分组，不属于任何命名空间的工具放在命名空间 `functions` 中。之后的 item 只包含有变化的工具。只有 OpenAI 能读取这些 item，并原样收到它们。对于其他所有服务商，Kaeso 在每种格式下都把它们从对话中取出：

- **没有 `tools`。** item 中的工具成为请求的工具，处理方式与在 `tools` 中发送的工具相同：[命名空间](cross-format.md#工具命名空间)被展开，[自由格式工具](cross-format.md#自由格式工具)变为函数，托管的网页搜索遵循服务商的规则。`functions` 中的工具保留不带前缀的名称，因为 Codex 期望对它们的调用不带命名空间。无论是完整回复还是流式回复，调用都以 Codex 的名称返回。`kaeso-adapted` 列出每个 item，例如 `additional tools at_…`。
- **有 `tools`，来自 Codex。** 线程已切换到另一个模型：`tools` 列出 Codex 现在运行的所有工具（也可能是空列表），带有命名空间 `functions` 的 item 则是之前模型的工具列表。这些 item 会被省略，`kaeso-left-out` 以 `additional_tools` 列出它们。之前对其中工具的调用仍保留在对话中（[Codex 工具历史](#工具历史)）。
- **`tools` 中最多只有网页搜索，来自 Codex。** Codex 内置的 Bedrock 和 Google 服务商把当前列表保留在对话中，因此 item 中的工具与没有 `tools` 时一样有效。只有当第一个 item 之前有 `developer` 消息，或最后一个 item 之后有带 `<model_switch>` 的消息时，线程才算切换到了另一个模型。
- **有 `tools`，来自其他应用。** item 中的工具加入 `tools` 中的工具，`kaeso-adapted` 列出每个 item。
- **每个名称只有一个工具。** 请求自己的定义优先于 item 的定义，较晚的 item 优先于较早的 item。请求自己的工具在前，随后按对话顺序排列 item 中的工具，因此不断增长的对话其开头仍能命中提示缓存。

如果 item 的 `tools` 无法读取，请求会被拒绝并带有 `param: "input"`；OpenAI 除外，由它自行判断。Fixtures：`openai_responses/requests/codex-additional-tools.json`，以及切换到另一个模型之后的 `codex-additional-tools-model-switch.json`。

对于同样的模型，无论服务商叫什么名称，Codex 都会用 `reasoning.context: "all_turns"` 要求模型重新看到自己之前的全部推理。从 GPT-5.6 起，模型默认就会这样做。OpenAI、自定义服务商，以及其他 Responses 服务商处的 OpenAI 模型会原样收到该设置。网关的模型在目录中没有系列时，以其 ID 为准，例如 `gpt-5.6-luna`。对于其他所有模型以及其他所有格式，它会被省略，并在 `kaeso-left-out` 中列出。

## 智能体消息

Codex 运行子智能体时，智能体之间用 `agent_message` 输入 item 通信：根智能体交给子智能体的任务（`NEW_TASK`），以及各智能体的回复，带有 `author` 和 `recipient` 路径，例如 `/root/request_path`。只有 OpenAI 能读取它们。其他所有服务商在每种格式下都把它们作为消息收到：

- **角色。** Codex 保留智能体收到的消息；分叉出的子智能体还保留其父智能体在分叉前收到的消息，因此每条都成为 `user` 消息。较旧的版本（例如 0.165）还保留根智能体写给子智能体的消息：如果后面有一条智能体消息是发给某条消息的作者的，该消息就成为 `assistant` 消息。
- **文本。** 消息的 `input_text` 和 `output_text` 部分，以及 Codex 写入任务明文的 `encrypted_content` 部分。Codex 自己的头部（`Message Type: …`、`Sender: …`）保留在开头；没有头部时，文本以 `Message from <author> to <recipient>:` 开头。
- **省略。** item 的 `id`，只有 OpenAI 能解析。每条消息都在回复的 `kaeso-adapted` 头部中列出，例如 `agent message amsg_…`。

GPT 模型写入 Codex 标记为 `encrypted: true` 的参数的内容由 OpenAI 加密，即 `spawn_agent`、`send_message` 和 `followup_task` 的 `message`。这样的 `encrypted_content` 是一段连续的 base64，只有 OpenAI 能读取。在其他服务商处：

- **智能体尚未完成的任务**为 `Unsupported`，因为模型会在不知道任务内容的情况下工作。错误信息会说明解决办法。模型处理任务（`NEW_TASK`）之后，一旦出现新的用户消息或新任务，该任务即告结束。
- **其他加密消息**（例如已结束的任务或子智能体的 `MESSAGE`）保留 Codex 的头部，正文由一条说明代替：只有 OpenAI 的模型能读取它。`kaeso-left-out` 列出该消息。

其他类型的部分为 `Unsupported`。

OpenAI 的 API 密钥原样收到这些项。ChatGPT 套餐的路由会拒绝它们，因此当服务商密钥是 ChatGPT 账户时，每一项都在原位置变成该路由接受的项：

- **可读文本**成为一条消息，同上。
- **密文**保持加密。OpenAI 也能在对 Codex 某个 `collaboration` 工具的调用参数中读取它，因此它作为一次 `send_message` 调用的 `message` 发送，其 `call_id` 由该项的 `id` 生成；随后是该调用的输出 `Delivered.`，以及一条带有 Codex 头部、指向该调用的 `user` 消息。智能体自己写的消息只有调用及其输出。
- **每一轮的字节都相同。** 转换后的项不依赖时间或请求，因此对话的开头会留在提示词缓存中。

Fixtures：`openai_responses/providers/xai/requests/codex-multi-agent.json`（子智能体的第一次请求）和 `codex-multi-agent-root.json`（根智能体之后的一轮），含密文的有 `openai_responses/requests/codex-subagent-encrypted-task.json`、`codex-root-agent-messages.json` 和 `codex-subagent-model-switch.json`。

## 外部文本

Codex 把它不信任的文本（例如线程的目标 `goal_objective`、已批准的计划、来自另一个线程的消息或钩子的输出）写成不回应任何调用的 `function_call_output`：带有 `name` 和 `namespace`，但没有 `call_id`。OpenAI 的 Responses API 接受该 item，并原样收到它。SpaceX 以 422 拒绝，Azure 的 API 文档要求 `call_id`，其他格式也没有这样的结果，因此其他所有服务商都把它作为一条 `user` 消息收到：

- **文本。** `<external_goal_objective>…</external_goal_objective>`，与 Codex 自己为不支持这类 item 的模型所写的相同，因此文本仍标明来自外部。没有可用名称时，标签为 `external_untrusted_content`。由多个部分组成的输出在标签之间保留各部分，包括图像。
- **位置。** item 原来的位置。如果位于调用与其结果之间，则移到最后一个待返回的结果之后，因为服务商要求结果紧跟调用。智能体收到的消息同样移动；它自己写的消息则放在调用之前，使对话仍以结果结尾。
- **运行中脚本的通知。** Codex 的 `exec` 所运行的脚本可以在运行期间发出通知：对已有结果的调用再发送一个名为 `exec` 的 `custom_tool_call_output`。其他服务商对每次调用只接受一个结果，因此通知也变为一条消息：`<external_exec>…</external_exec>`。
- **省略。** `id`、`namespace` 以及描述该 item 的其他字段。每个 item 都列在 `kaeso-adapted` 中，例如 `tool output fco_…`。

MCP 服务器和钩子可以写出只有 OpenAI 的模型能读取的输出，即 `encrypted_content` 部分。对其他所有服务商，该部分由一条说明代替，调用结果中的也是如此，`kaeso-left-out` 列出该输出。Fixture：`openai_responses/requests` 中的 `codex-encrypted-results.json`、 `codex-goal*.json`、`codex-tool-output-parts.json` 和 `codex-hook-encrypted.json`。

## 工具搜索

工具很多时，例如接入多个 MCP 服务器时，Codex 只列出一部分，并加上 OpenAI 的 `tool_search` 工具，带 `execution: "client"`：其余工具由 Codex 自己搜索，并在 `tool_search_output` item 中返回结果。OpenAI 收到原样内容。其他所有服务商，无论哪种格式，都把它当作普通工具收到：

- **工具本身**变为名为 `tool_search` 的函数，保留自己的说明和参数。`kaeso-adapted` 以路径列出它，例如 `tools[3]`。
- **对话中的搜索**变为一次调用及其结果，结果列出找到的工具名称。
- **找到的工具**按 [`additional_tools` item](#对话中的工具) 的规则加入请求的工具，每个名称只出现一次。如果请求中没有 `tool_search` 工具，它们不会加入，因为此时 `tools` 已列出 Codex 运行的全部工具。
- **回复。** 对 `tool_search` 的调用以 `tool_search_call` item 返回，其 `arguments` 是对象，`id` 以 `tsc_` 开头。流式回复在调用完整后一次性发送该 item。

没有工具搜索的服务商无法稍后加载工具，因此会立即收到带 `defer_loading: true` 的函数工具，但不带该字段，`kaeso-left-out` 会列出它。由 OpenAI 自己运行的 `tool_search` 连同其调用和输出一起省略。如果另有函数工具也叫 `tool_search`，与 Codex 的工具并存时为 `Unsupported`。Fixture：`openai_responses/requests/codex-tool-search.json`。

## 压缩过的对话与生成的图片

OpenAI 会用 `compaction` 或 `context_compaction` item（旧版 Codex 中为 `compaction_summary`）替换长对话的开头，并把生成的图片留作 `image_generation_call`。OpenAI 收到这些 item 的原样内容，自定义服务商也是如此，因为它可能是 OpenAI 前面的代理（`ResponsesProfile::openai_items`）。其他所有服务商，无论哪种格式，在原位置收到：

- **加密的摘要**只有 OpenAI 能读取，因此变为一条 `user` 消息，说明对话较早的部分缺失。`kaeso-left-out` 列出该 item 的类型。SpaceX 会收回它自己的摘要。
- **可读的摘要**变为一条包含其文本的 `user` 消息，并在 `kaeso-adapted` 中列出，例如 `compaction cmp_…`。
- **没有摘要的 item** 被省略。
- **生成的图片**变为助手的一行文字，附上图片描述：`[Generated an image: …]`，不含图片。SpaceX 收到原样的 item。

`compaction_trigger` 要求服务商生成这样的摘要。当 Codex 的服务商名为 `OpenAI`，或设置了 `remote_compaction = "v2"` 时，Codex 会发送它。只有 OpenAI 能响应，因此在其他服务商处为 `Unsupported`，错误信息会指出需要修改的设置。Fixture：`openai_responses/requests/codex-compacted.json`。

## 以 OpenAI 为名的 Codex

Codex 根据服务商的名称决定发送什么。如果服务商名为 `OpenAI`（`openai_base_url` 指向网关时也是如此），无论由哪个模型回答，Codex 都会在每次请求中写入只供 OpenAI 使用的内容。OpenAI 原样收到这些内容；自定义服务商可能是 OpenAI 前面的代理，因此也原样收到。其他所有服务商，无论哪种格式，收到的请求都与 Codex 在其他名称下写出的相同：

- **Codex 对 item 的记录** `internal_chat_message_metadata_passthrough` 包含所属轮次、时间和各部分的种类。它会被省略，并且没有头部列出它，因为只有 Codex 会读取它。
- **`stream_options.reasoning_summary_delivery`** 决定推理摘要何时到达，会被省略并在 `kaeso-left-out` 中列出。
- **加密的 token**，即消息或调用的 `encrypted_content`，会连同请求它们的 `include` 值 `output.encrypted_content` 一起省略，两者各列出一次。文本和参数就在旁边。其他 Responses 服务商会收回它自己的 token，除非它们像 OpenAI 的那样以 `gAAAAA` 开头。
- **加密的参数**由 `encrypted_function_args` 列出，会变为一条说明：只有 OpenAI 的模型能读取它们。`kaeso-left-out` 列出该调用，例如 `tool call call_…`。
- **更改后的推理强度。** Codex 把线程最初的推理强度保留在 `reasoning.effort` 中，之后的每次更改则作为 `configuration_update` item 写入对话。最后一个 item 的强度成为请求的强度，并像其他强度一样按模型支持的等级调整。ChatGPT 套餐也是如此，因为其路由会拒绝该 item。如果套餐的模型不认识这样的强度，Kaeso 会使用项目的下一个密钥。

无论服务商叫什么名字，Codex 的 persistent 模式都会发送推理强度 `disabled`，它并不表示“不思考”（那是 `none`，前提是模型支持）：除自定义服务商的模型外，Kaeso 对所有模型都省略它，并在 `kaeso-left-out` 中列出，因此模型以其默认强度回答。

Fixtures：`openai_responses/requests/codex-named-openai.json` 和 `codex-named-openai-gpt.json`。

## 只属于 Responses API 的设置

无论由哪个模型回答，Codex 可以发送的某些设置都是为 OpenAI 准备的。所有 Responses API 服务商都原样收到它们。在其他所有格式中，请求会去掉这些设置后继续发送，`kaeso-left-out` 会逐一列出：

- **`service_tier`** 在设置 `service_tier = "flex"` 时为 `flex`，对任何模型都是如此；在 Codex 的快速模式下为 `priority`，但仅限于 Codex 模型目录中的条目列出该层级的模型。模型以其服务商的标准速度和标准价格回答，因此快速模式在那里不会更快，`flex` 也不会更便宜。对于自己也有这类层级的服务商（例如 Groq 的 `flex`），Kaeso 同样不会转发它，因为它们的价格不同。Codex 从不发送的 `default` 仍为 `Unsupported`（[中性值](sampling.md#中性值)）。
- **`prompt_cache_options`** 规定 OpenAI 保留提示缓存多久。对 Claude 不会省略，而是决定其缓存的保留时间（[缓存提示](cross-format.md#缓存提示)）。
- **`access_programs`** 列出用户选择的 OpenAI 计划。默认情况下，Codex 只把它发给 ID 为 `openai` 的服务商。
- **`request_country`** 只在使用 ChatGPT 登录时发送，且只发给名为 `OpenAI`、没有自己密钥的服务商。

对于 OpenAI 自己通过 Chat Completions 提供的模型（例如 `gpt-5-search-api`），Kaeso 仍会拒绝这些设置（`Unsupported`）：如果在那里省略，它们就会在发往其目标服务商的途中丢失。

在 Amazon Bedrock 上通过 Converse 回答的模型也不会收到推理强度（[没有推理强度等级的模型](reasoning.md#没有推理强度等级的模型)）。只要之后有模型接受该推理强度，别名路由就会为它回退，但不会因为省略上述设置而回退。

## 每次只调用一个工具

对于目录中没有的模型，Codex 会发送 `parallel_tool_calls: false`。Gemini、Amazon Bedrock 以及配置文件拒绝该字段的 Chat Completions 服务商没有这种设置。因此，Responses 格式的请求会在系统提示词末尾加上一句话，要求每次只调用一个工具，`kaeso-adapted` 会列出 `parallel_tool_calls`。没有工具的请求会省略该字段，并在 `kaeso-left-out` 中列出。来自其他格式的应用时，`false` 在这些服务商处仍为 `Unsupported`，因为服务商无法保证。

## ChatGPT 账户的提示缓存

OpenAI 为 ChatGPT 账户提供的路由通过 Codex 发送的两个请求头让对话保持使用同一个提示缓存，而不是通过 `prompt_cache_key`（[openai/codex#44862](https://github.com/openai/codex/pull/44862)）。网关只为 ChatGPT 账户发送它们：

- `session-id`：一个 UUID，使用安装的密钥，由调用方、项目、服务商密钥以及标识对话的值派生。标识对话的值依次为 Codex 自己的 `session-id`、请求的 `prompt_cache_key`（`openai_responses::prompt_cache_key`）以及其他应用的客户端会话。账户的令牌更新或网关重启时，同一对话的值保持不变；密钥被替换后会得到另一个值。
- `x-codex-turn-state`：该路由的回复给出的值。Responses 应用收到的是为同一调用方、项目和服务商密钥密封后的值。应用发回时，网关会将其打开，并省略任何无法打开的内容。如果密封后的值会超过 2 KiB，则不会给出，因为 Kaeso 前面的代理会限制回复标头的大小。

调用方是 Kaeso 密钥的所有者，即一名成员或一个服务账号。用同一个密钥为多人提供服务的应用算作一个调用方，因此其用户的相同标识指的是同一个对话。

该路由会把它所依据的会话写在回复的 `prompt_cache_key` 中，错误信息也可能引用这两个值。网关在回复到达时就将两者移除（`openai_responses::AnswerFilter`），早于防护、响应缓存、请求日志、跟踪和应用收到回复。如果引用的 `x-codex-turn-state` 以 JSON 转义写成，或少于 16 个字符，网关无法识别。该字段的值是应用发送的 `prompt_cache_key`；如果应用没有发送，则省略该字段，流式回复和完整回复都是如此。在流中，网关会检查每个事件，只有以 `.delta` 结尾的事件（例如 `response.output_text.delta`）除外：它们分段传送输出，按收到的原样通过。

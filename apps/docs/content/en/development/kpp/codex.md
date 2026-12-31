---
title: Codex conversations across formats
nav: Codex
description: What other providers get of the items in a Codex conversation that only OpenAI's Responses API reads.
order: 3
---

A Codex conversation holds items that only OpenAI's Responses API reads. OpenAI gets them as sent. This page describes what every other provider gets in their place, in every format, so that a thread can move from a GPT model to any other model and back.

## Tool history

A Codex thread that started on a GPT model, or that called a freeform tool, holds items only OpenAI Responses has. When the thread continues in another format, they become ordinary tool calls and results, so the model keeps the history; other Responses providers get some of them this way, as described below the table:

| Responses item | KPP |
| --- | --- |
| `custom_tool_call` (a freeform tool, such as Codex's `apply_patch`) | `Block::ToolCall` named as the tool (`<namespace>__<name>` with a `namespace`), its `input` text as the argument `input` |
| `custom_tool_call_output` | `Block::ToolResult`, read like a `function_call_output` |
| `local_shell_call` | `Block::ToolCall` named `local_shell`, its `action` object as the arguments; without a `call_id` its `id` stands for it |
| `local_shell_call_output` | `Block::ToolResult` for the call its `id` names; Codex sends a `function_call_output` instead |

A converted call joins the assistant turn next to it, and a converted result the user turn next to it, as `function_call` and `function_call_output` items do. Parallel calls stay one turn, and their results follow it directly, as Chat Completions requires.

OpenAI gets the items as sent. Responses providers without freeform tools, such as SpaceX, get `custom_tool_call` and `custom_tool_call_output` as `function_call` and `function_call_output` items in the same place, which call the function tool the freeform tool became; the items' `id` and `status` describe the custom items and are left out. SpaceX refuses a `custom_tool_call` without an `id` with a 422, and Kaeso never sends its own `ctc_kaeso_…` ids (`openai_responses/providers/xai/requests/codex-freeform-after-apply-patch.json`). SpaceX gets `local_shell_call` and `local_shell_call_output` as tool calls and results, as above, because it takes `shell_call` items instead. GPT's reasoning items are left out for SpaceX, which can't decrypt OpenAI's `encrypted_content` and would refuse the request ([SpaceX](openai-responses-providers.md#spacex)). An item that doesn't have the shape above stays an unknown block and is refused like one.

## Tools in the conversation

For models whose entry in Codex's catalogue sets `use_responses_lite`, such as the GPT-6 models, Codex sends no `tools`. Its tools stand in an `additional_tools` input item at the start of the conversation, grouped in namespaces, and those outside any namespace in the namespace `functions`. A later item holds only the tools that changed. Only OpenAI reads these items, and gets them as sent. For every other provider, in every format, Kaeso takes them out of the conversation:

- **Without `tools`.** The items' tools become the request's tools and are treated like tools sent in `tools`: [namespaces](cross-format.md#tool-namespaces) are flattened, [freeform tools](cross-format.md#freeform-tools) become functions, and a hosted web search follows the provider's rules. A tool in `functions` keeps its bare name, because Codex expects calls to it without a namespace. Calls come back under Codex's names, whole and streamed. `kaeso-adapted` names each item, such as `additional tools at_…`.
- **With `tools`, from Codex.** The thread has moved to another model: `tools` lists every tool Codex runs now, an empty list included, and an item with the namespace `functions` is the former model's list. The items are left out, and `kaeso-left-out` names them as `additional_tools`. Earlier calls to their tools stay in the conversation ([Codex tool history](#tool-history)).
- **With `tools` that hold at most a web search, from Codex.** Codex's built-in Bedrock and Google providers keep the current list in the conversation, so the items' tools count as without `tools`. The thread has moved to another model only if a `developer` message comes before the first item, or one with `<model_switch>` after the last.
- **With `tools`, from another app.** The items' tools join those in `tools`, and `kaeso-adapted` names each item.
- **One tool for each name.** The request's own definition is used before an item's, and a later item's before an earlier one's. The request's own tools come first, then the items' in the order of the conversation, so a growing conversation keeps its beginning in the prompt cache.

An item whose `tools` can't be read is refused with `param: "input"`, except by OpenAI, which judges it itself. Fixtures: `openai_responses/requests/codex-additional-tools.json` and, after a switch to another model, `codex-additional-tools-model-switch.json`.

For the same models Codex asks with `reasoning.context: "all_turns"`, under any name of its provider, that the model sees all its earlier reasoning again. Models from GPT-5.6 on do so by themselves. OpenAI, custom providers and OpenAI's models at other Responses providers get the setting as sent. A gateway's model without a family in the catalogue goes by its id there, such as `gpt-5.6-luna`. For every other model, and in every other format, it is left out and named in `kaeso-left-out`.

## Agent messages

When Codex runs subagents, the agents write to each other with `agent_message` input items: the root agent's task to a subagent (`NEW_TASK`) and each agent's answers, with an `author` and a `recipient` path such as `/root/request_path`. Only OpenAI reads them. Every other provider, in every format, gets each as a message:

- **Role.** Codex keeps the messages an agent received, and a forked subagent also those its parent received before the fork, so each is a `user` message. Older versions, such as 0.165, also kept what the root agent wrote to a subagent: a message whose author a later agent message is addressed to is an `assistant` message.
- **Text.** The message's `input_text` and `output_text` parts, and its `encrypted_content` parts, which Codex fills with the task's plain text. Codex's own header (`Message Type: …`, `Sender: …`) stays at the start; without one, the text starts with `Message from <author> to <recipient>:`.
- **Left out.** The item's `id`, which only OpenAI can resolve. Each message is named in the reply's `kaeso-adapted` header, such as `agent message amsg_…`.

OpenAI encrypts what a GPT model writes into the parameters Codex marks `encrypted: true`, the `message` of `spawn_agent`, `send_message` and `followup_task`. Such an `encrypted_content`, one unbroken run of base64, can be read only at OpenAI. Everywhere else:

- **A task the agent still has to do or is working on** is `Unsupported`, because the model would work without knowing its task. The error names the ways out. A task (`NEW_TASK`) is over once a new user message or task follows what a model made of it.
- **Any other encrypted message**, such as a finished task or a `MESSAGE` from a subagent, keeps Codex's header, and a note stands for its text: that only OpenAI's models can read it. `kaeso-left-out` names the message.

A part of another type is `Unsupported`.

An OpenAI API key gets the items as sent. The route of a ChatGPT plan refuses them, so for a provider key that is a ChatGPT account each becomes items that route takes, in the same place:

- **Readable text** is a message, as above.
- **Ciphertext** stays encrypted. OpenAI also reads it in the arguments of a call to one of Codex's `collaboration` tools, so it goes as the `message` of a `send_message` call with a `call_id` made from the item's `id`, followed by the call's output, `Delivered.`, and a `user` message with Codex's header that points to the call. A message the agent wrote itself is the call and its output only.
- **The same bytes on every turn.** Nothing in the converted items depends on the time or the request, so the prompt cache keeps the conversation's beginning.

Fixtures: `openai_responses/providers/xai/requests/codex-multi-agent.json` (a subagent's first request) and `codex-multi-agent-root.json` (the root agent's later turn), and with ciphertext `openai_responses/requests/codex-subagent-encrypted-task.json`, `codex-root-agent-messages.json` and `codex-subagent-model-switch.json`.

## Text from outside

Codex writes text it doesn't trust, such as a thread's goal (`goal_objective`), an approved plan, a message from another thread or a hook's output, as a `function_call_output` that answers no call: it has a `name` and a `namespace`, but no `call_id`. OpenAI's Responses API takes the item and gets it as sent. SpaceX refuses it with a 422, Azure's API document requires `call_id`, and no other format has such a result, so every other provider gets each as a `user` message:

- **Text.** `<external_goal_objective>…</external_goal_objective>`, the words Codex itself uses for models without these items, so the text stays marked as coming from outside. Without a usable name the tag is `external_untrusted_content`. An output in parts keeps them between the tags, images included.
- **Place.** Where the item stood. Between a call and its result, it goes behind the last open result, because providers want results right after their calls. A message the agent received moves the same way; one it wrote itself goes before the calls, so the conversation still ends with their results.
- **Reports of a running script.** A script that Codex's `exec` runs can report while it works, with a further `custom_tool_call_output` for a call that has its result, named `exec`. Other providers take one result for each call, so a report is a message as well, `<external_exec>…</external_exec>`.
- **Left out.** The item's `id`, `namespace` and other fields that describe it. Each item is named in `kaeso-adapted`, such as `tool output fco_…`.

MCP servers and hooks can write an output only OpenAI's models read, an `encrypted_content` part. For every other provider a note stands in the part's place, here and in the results of calls, and `kaeso-left-out` names the output. Fixtures: `codex-encrypted-results.json`, `codex-goal.json`, `codex-goal-between-results.json`, `codex-tool-output-parts.json` and `codex-hook-encrypted.json` in `openai_responses/requests`.

## Tool search

With many tools, such as those of several MCP servers, Codex lists only some and adds OpenAI's `tool_search` tool with `execution: "client"`: Codex searches the rest itself and returns what it finds in a `tool_search_output` item. OpenAI gets all of it as sent. Every other provider, in every format, gets it as an ordinary tool:

- **The tool** becomes a function named `tool_search` with its own description and parameters. `kaeso-adapted` names it by its path, such as `tools[3]`.
- **The search in the conversation** becomes a call and its result, which lists the names of the tools found.
- **The tools found** join the request's tools by the rules for [`additional_tools` items](#tools-in-the-conversation), each name once. Without a `tool_search` tool in the request they stay out, because `tools` then lists every tool Codex runs.
- **Replies.** A call of `tool_search` comes back as a `tool_search_call` item with an object as its `arguments` and an `id` starting with `tsc_`. A stream sends the item whole once the call is complete.

A provider without tool search can't load tools later. It gets function tools with `defer_loading: true` at once, without the field, which `kaeso-left-out` names. A `tool_search` that OpenAI runs itself is left out with its calls and outputs. A function tool that is also named `tool_search` is `Unsupported` beside Codex's. Fixture: `openai_responses/requests/codex-tool-search.json`.

## Compacted conversations and generated images

OpenAI replaces the start of a long conversation with a `compaction` or `context_compaction` item (`compaction_summary` in older versions of Codex), and leaves a generated image as an `image_generation_call`. OpenAI gets these items as sent, and so do custom providers, which can be a proxy in front of OpenAI (`ResponsesProfile::openai_items`). Every other provider, in every format, gets this in their place:

- **An encrypted summary**, which only OpenAI can read, becomes a `user` message that says that an earlier part of the conversation is missing. `kaeso-left-out` names the item's type. SpaceX gets its own summaries back.
- **A readable summary** becomes a `user` message with its text, named in `kaeso-adapted`, such as `compaction cmp_…`.
- **An item without a summary** is left out.
- **A generated image** becomes a line of the assistant's with its description, `[Generated an image: …]`, without the image. SpaceX gets the item as sent.

A `compaction_trigger` asks the provider for such a summary. Codex sends it when its provider is named `OpenAI` or has `remote_compaction = "v2"`. Only OpenAI can answer it, so it is `Unsupported` everywhere else, with a message that names the setting to change. Fixture: `openai_responses/requests/codex-compacted.json`.

## Codex under the name OpenAI

Codex decides by the name of its provider what it sends. If the provider is called `OpenAI`, as it still is when `openai_base_url` points at a gateway, Codex writes things for OpenAI alone into every request, whatever model answers. OpenAI gets them as sent, and so do custom providers, which can be a proxy in front of it. Every other provider, in every format, gets the request as Codex writes it under any other name:

- **Codex's record of an item**, `internal_chat_message_metadata_passthrough`, holds its turn, its time and the kinds of its parts. It is left out, and no header names it, because only Codex reads it.
- **`stream_options.reasoning_summary_delivery`**, which decides when the summaries of the reasoning come, is left out and named in `kaeso-left-out`.
- **Encrypted tokens**, the `encrypted_content` of a message or a call, are left out with the `include` that asks for them, `output.encrypted_content`, and each is named once. The text and the arguments stand beside them. Another Responses provider gets back tokens of its own, unless they start with `gAAAAA` as OpenAI's do.
- **Encrypted arguments**, which `encrypted_function_args` names, become a note that only OpenAI's models can read them, and `kaeso-left-out` names the call, such as `tool call call_…`.
- **A changed effort.** Codex keeps the thread's first effort in `reasoning.effort` and writes each later one into the conversation, as a `configuration_update` item. The effort of the last one becomes the request's and is fitted to the model's levels like any other. This also holds for a ChatGPT plan, whose route refuses the item. If the plan's model knows no such effort, the project's next key is asked.

Under any name of the provider, Codex's persistent mode sends the effort `disabled`, which doesn't mean "don't think" (that is `none`, where a model can): Kaeso leaves it out for every model but a custom provider's and names it in `kaeso-left-out`, so the model answers at its default effort.

Fixtures: `openai_responses/requests/codex-named-openai.json` and `codex-named-openai-gpt.json`.

## Settings that stay with the Responses API

Some settings Codex can send are meant for OpenAI, whatever model answers. Every provider of the Responses API gets them as sent. In every other format the request goes without them, and `kaeso-left-out` names each:

- **`service_tier`** is `flex` with `service_tier = "flex"`, whatever the model, and `priority` in Codex's fast mode, only for a model whose entry in Codex's model catalogue lists that tier. The model answers at its provider's standard speed and price, so fast mode isn't faster there and `flex` isn't cheaper. Kaeso doesn't pass it on to providers with such tiers of their own either, such as Groq's `flex`, because their prices differ. `default`, which Codex never sends, stays `Unsupported` ([neutral values](sampling.md#neutral-values)).
- **`prompt_cache_options`** says how long OpenAI keeps the prompt cache. Claude's cache follows it instead of losing it ([cache hints](cross-format.md#cache-hints)).
- **`access_programs`** names programs of OpenAI's that a person chose. By default, Codex sends it only to the provider with the id `openai`.
- **`request_country`** goes only with a ChatGPT sign-in, to a provider named `OpenAI` that has no key of its own.

Towards OpenAI itself, Kaeso still refuses them (`Unsupported`) for a model it calls through Chat Completions, such as `gpt-5-search-api`: left out there, they would be lost on the way to the provider they are meant for.

A model on Amazon Bedrock that answers through Converse also gets no effort ([models without effort levels](reasoning.md#models-without-effort-levels)). An alias route falls back for that effort while a later model takes it, but not for a setting above that is left out.

## One tool call at a time

Codex sends `parallel_tool_calls: false` for every model its catalogue doesn't list. Gemini, Amazon Bedrock and the Chat Completions providers whose profile refuses the field have no such setting. A request in the Responses format therefore gets a sentence at the end of the system prompt that asks for one call at a time, and `kaeso-adapted` names `parallel_tool_calls`. A request without tools goes without the field, and `kaeso-left-out` names it. From an app in another format, `false` stays `Unsupported` there, because the provider can't promise it.

## Prompt cache on a ChatGPT account

OpenAI's route for a ChatGPT account keeps a conversation on its prompt cache by two headers that Codex sends, not by `prompt_cache_key` ([openai/codex#44862](https://github.com/openai/codex/pull/44862)). The gateway sends both only for a ChatGPT account:

- `session-id`: a UUID derived with the install's key from the caller, the project, the provider key and what names the conversation. That is Codex's own `session-id`, else the request's `prompt_cache_key` (`openai_responses::prompt_cache_key`), else the client session of any other app. The same conversation keeps its value when the account's token is renewed and when the gateway restarts, and a replaced key gets another.
- `x-codex-turn-state`: what a reply of the route hands out. A Responses app gets it sealed for the same caller, project and provider key. The gateway opens it when the app sends it back, and leaves out anything that doesn't open. A state that would be longer than 2 KiB sealed isn't handed out, because proxies before Kaeso limit the headers of a reply.

The caller is who the Kaeso key belongs to, a member or a service account. An app that serves many people with one key is one caller, so equal ids of its people name one conversation.

The route names the session it went by as the reply's `prompt_cache_key`, and an error can quote either value. The gateway takes both out as the answer comes in (`openai_responses::AnswerFilter`), before a guardrail, the response cache, the request log, a trace or the app gets it. It doesn't recognize a quoted turn state that is written with JSON escapes or has fewer than 16 characters. In the field stands the `prompt_cache_key` the app sent, or the field is left out when it sent none, in streams and whole replies alike. In a stream it looks at every event except those that end in `.delta`, such as `response.output_text.delta`: they carry the output in pieces and pass as they came.

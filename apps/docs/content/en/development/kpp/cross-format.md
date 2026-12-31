---
title: Crossing formats
description: The rules the codecs follow when a request or reply moves from one API format to another, and the reasons for them.
order: 2
---

An app may speak one API format while the provider speaks another. These are the rules the codecs follow then, with the reason for each. A request that stays in its own format is reproduced exactly, and none of these rules apply.

| Data from another format | In a request | In a reply |
| --- | --- | --- |
| Extras fields | `Unsupported`, unless [allowlisted](#extras), [neutral](sampling.md#neutral-values) or a Chat message's [participant name](openai-chat.md#participant-names) | Left out |
| Unknown blocks, tools and tool choices | `Unsupported`, except [tool namespaces](#tool-namespaces), [tool search](#tool-search), [hosted web search](hosted-web-search.md) and [Codex tool history](#codex-tool-history) | Unknown blocks left out, except web searches |
| Citations | `Unsupported` | Left out |
| Provider file ids | `Unsupported` unless the target provider issued them | — |
| Readable reasoning | Dropped; the [reasoning blob](reasoning.md#reasoning-blobs) restores it at its origin | Shown in the app's reasoning shape where it has one |
| Opaque reasoning | Replayed only to the dialect and provider that issued it | Wrapped in a reasoning blob |
| Cache hints | Dropped where the target caches by itself | — |
| Audio and video | Sent where the target's format and provider take them, otherwise `Unsupported` ([audio and video](media.md#audio-and-video)) | Left out where the app's format can't carry them |
| Audio and image output | Asked for where the target writes it, otherwise `Unsupported` ([audio and image replies](media.md#audio-and-image-replies)) | Audio for Chat and Gemini apps, images for Gemini apps; left out elsewhere |
| Sampling settings the target lacks | `Unsupported`, except a penalty of 0 ([neutral values](sampling.md#neutral-values)) | — |
| Stop reasons the app's format lacks | — | The closest one it has |
| Thinking off for a model that always reasons | The model's lowest effort level, named in `kaeso-adapted` ([models that always reason](reasoning.md#models-that-always-reason)) | — |
| Decision requests and answers | Mapped or refused as [decisions across formats](decisions-across-formats.md) describes | Mapped the same way |

## Requests

`cross::check_foreign` walks a request and refuses with `Unsupported` what the target can't use:

- **Extras fields from another dialect**, unless the field is on the [allowlist](#extras) or crosses by its value (`cross::is_droppable_value`). Extras that hold fields but no origin are refused with `InvalidRequest` instead, because nobody could write them back.
- **Unknown blocks, tools and tool choices from another dialect.** An unknown block without a `type` but with a `role` holds a whole message, such as an OpenAI Chat `function` message. The refusal names it `` `<role>` message `` and adds the hint "Remove the message, or send the request to a model served through its original format."
- **Provider file ids** the target provider can't resolve ([files](#files)).
- **Citations from another dialect:** no target documents what citations in earlier turns do, and the formats don't map.

Not refused, because the encoders drop them instead: reasoning blocks the target can't replay ([reasoning](reasoning.md)), and cache hints where the target caches by itself ([cache hints](#cache-hints)).

`check()` also refuses what a target can't express at all. Anthropic needs `max_tokens`, so a generation request without `sampling.max_output_tokens` is `InvalidRequest` for it, naming the app's own field for the limit, rather than getting an invented value.

A refusal names the field the app sent, never the target's. It names it in `param` and, for the output limit, in the message too. `cross::app_field` reads the request's origin and, for OpenAI Chat, which of `max_completion_tokens` and `max_tokens` it carried; it picks `max_completion_tokens` when the app sent both. The names follow the app's format:

| Refused setting | From Anthropic | From Chat | From Responses |
| --- | --- | --- | --- |
| An output limit below 16, for OpenAI Responses | `max_tokens` | `max_completion_tokens` or `max_tokens` | |
| A missing output limit, for Anthropic | | `max_completion_tokens` | `max_output_tokens` |
| Stop sequences | `stop_sequences` | `stop` | |
| The output format | `output_config.format` | `response_format` | `text.format` |
| The reasoning effort | `output_config.effort` | `reasoning_effort` | `reasoning.effort` |
| Other reasoning settings | `thinking` | `reasoning_effort` | `reasoning` |

A request built in code, without an origin, gets the target's names. Content is named by its place in KPP (`messages[i].blocks[j]`, `system[i]`, `tools[i]`).

OpenAI Chat's deprecated function calling round-trips within Chat and crosses to no other dialect. Legacy calls have no call ids, so they are no KPP tool calls:

- the top-level `functions` and `function_call` are extras of the request. A refusal reads, for example, `` `functions` comes from an OpenAI Chat Completions request and has no equivalent in Anthropic Messages. Remove it, or send the request to a model served through its original format. ``;
- an assistant message's `function_call` is an extra of the message, refused as `messages[i].function_call`;
- a `function` message becomes a user message holding one unknown block, refused as `` `function` message ``.

## Replies

Replies flow from one provider to one app, and refusing a finished, paid-for reply would be worse than showing less of it. Data of another dialect is therefore, in this order of preference (`cross::reply_policy`, `cross::reasoning_reply_policy`):

1. **Mapped** where the app's dialect can represent it. Reasoning of another dialect becomes an OpenAI Responses reasoning item or an Anthropic `thinking` block. The original block is wrapped in a [reasoning blob](reasoning.md#reasoning-blobs) that the app sends back unchanged.
2. **Left out** where it can't. In streams, [keepalive](#keepalives) frames replace it, so the connection never goes silent. This covers reasoning for OpenAI Chat apps (the gateway [keeps it](reasoning.md#reasoning-kept-by-the-gateway) between turns), unknown blocks and stream extras from another dialect, foreign citations and extras.

The gateway logs the KPP reply in full, so nothing is lost from Kaeso's records. The request side refuses foreign server tools, citations and similar features. So unknown blocks, citations and extras reach another dialect only when the provider sends something the request didn't ask for.

Stop reasons the app's format doesn't have are mapped to the closest one it has; each dialect's mapping page lists them. An output that broke off or doesn't fit its schema is never told as finished, because the app must neither use its text nor run its tool calls (`cross::stopped_broken`): Claude's `schema_enforcement_failed`, Gemini's `MALFORMED_FUNCTION_CALL`, `MALFORMED_RESPONSE`, `UNEXPECTED_TOOL_CALL`, `TOO_MANY_TOOL_CALLS` and `MISSING_THOUGHT_SIGNATURE`, and Converse's `malformed_tool_use` and `malformed_model_output`. OpenAI apps read it as an answer cut off at the output limit, as in [Anthropic's own OpenAI compatibility](https://platform.claude.com/docs/en/build-with-claude/structured-outputs/troubleshooting).

## Extras

Extras captured from dialect A are written back only to dialect A. Another dialect's `check()` refuses them with `Unsupported`, naming the field. A field on the allowlist below is dropped instead. The allowlist holds only fields known not to change what the model writes, such as beta headers and resolution hints.

An entry is allowed only when the field is known to have no effect on the model's output. Every entry needs a one-line reason and the fixture that shows a real client sending it.

Entries are scoped (`cross::EXTRAS_ALLOWLIST`): a key is only allowlisted where it sits. The scopes are `request`, `message`, `tool`, `output`, `reasoning`, and the block kinds `text`, `image`, `document`, `audio`, `video`, `tool_call`, `tool_result` and `refusal`. Headers are request-scoped keys `header:<name>`.

Fixture paths in these tables are relative to `crates/kaeso-codecs/fixtures/`.

### Allowlist

| Key | Scope and origin | Reason | Fixture / client |
| --- | --- | --- | --- |
| `header:anthropic-beta` | request, from `anthropic_messages` | Beta headers only switch on provider features. A feature a request actually uses appears as a body field or block, which is checked on its own. | Claude Code sends `claude-code-20250219,interleaved-thinking-…` and further betas on every request; `anthropic_messages/requests/claude-code-mid-conversation-system.headers.json`, `anthropic_messages/requests/thinking-interleaved-tools.headers.json` |
| `header:anthropic-version` | request, from `anthropic_messages` | API versioning of the Anthropic wire format; meaningless elsewhere. A value equal to the pinned version is not stored at all ([the Anthropic version](anthropic-messages.md#the-anthropic-version)). | Anthropic SDKs |
| `header:openai-beta` | request, from `openai_chat`, `openai_responses`, `openai_embeddings`, `openai_decisions` | As `anthropic-beta`. | Codex sends `OpenAI-Beta: responses=experimental` |
| `cache_control` | request, from `anthropic_messages` | Top-level automatic prompt caching. Cache hints are hints ([cache hints](#cache-hints)). | `anthropic_messages/requests/system-string-multi-turn.json`, `explicit-nulls.json` |
| `eager_input_streaming` | tool, from `anthropic_messages` | Only decides whether Claude streams the tool's arguments as it writes them (fine-grained tool streaming); the arguments are the same, and other formats stream as they do. Kaeso sets it itself on the tools of streamed requests from other formats ([Messages providers](anthropic-messages-providers.md)). | Claude Code sends it on the tools of MCP servers that connect during a session; `anthropic_messages/requests/claude-code-inline-tools.json` |
| `display` (`thinking.display`) | reasoning, from `anthropic_messages` | Only controls whether thinking text is returned (`summarized` or `omitted`). OpenAI Responses gets `reasoning.summary: "auto"` instead unless it is `omitted` ([readable reasoning and summaries](reasoning.md#readable-reasoning-and-summaries)). | `anthropic_messages/requests/thinking-display-omitted.json`, `thinking-adaptive-effort.json` |
| `image_url.detail` | image, from `openai_chat` | Image resolution hint (`low`, `high`, `auto`): it changes image token cost, not what is asked. It reaches OpenAI Responses as `detail`; targets without it choose their own resolution. | `openai_chat/requests/image-base64-detail.json` |
| `image_url.dimensions` | image, from `openai_chat` | Grok Build (formerly Cursor) records an attached image's size there, such as `{"width": 0, "height": 0}`. The model sees the image itself. | `openai_chat/requests/grok-build-image-attachment.json` |
| `file.filename` | document, from `openai_chat` | The file name OpenAI requires next to inline `file_data`. Metadata, no instruction. | `openai_chat/requests/file-pdf-data.json` |
| `prompt_cache_key` | request, from `openai_chat` | Routes requests to a prompt cache. Sent on to OpenAI Responses, whose providers route by it too, and dropped elsewhere ([cache hints](#cache-hints)). | `openai_chat/requests/all-params-sdk.json` |
| `prompt_cache_key` | request, from `openai_responses` | Routes requests to a prompt cache. Sent on to Chat Completions and dropped elsewhere ([cache hints](#cache-hints)). A Chat Completions provider whose profile has `without_cache_key()`, such as Groq, doesn't get it; it is named in `kaeso-left-out` ([provider profiles](openai-chat-providers.md#provider-profiles)). | `openai_responses/requests/sampling-and-ids.json` |
| `model_id` | assistant messages only, from `openai_chat` | The model that wrote a replayed assistant message, which the Grok Build TUI (formerly Grok CLI) records in its own history. Bookkeeping the model never reads; a logged request body keeps it. It is the one key of `cross::CHAT_ASSISTANT_BOOKKEEPING`, which Chat providers get only with `with_message_bookkeeping()` ([Chat providers](openai-chat-providers.md)); on any other message, a request to another format is refused; Chat providers get it as sent. | The Grok Build TUI sends it on every replayed assistant message; `openai_chat/requests/grok-cli-model-id.json` |
| `client_metadata` | request, from `openai_responses` | Request metadata: turn and thread ids, W3C trace context and `x-codex-turn-metadata`. It never reaches the model, and a logged request body keeps it. | Codex sends it on every turn; `openai_responses/requests/codex-namespace-tools.json` |
| `detail` (on `input_image`; Responses keeps `auto` as a form marker) | image, from `openai_responses`, `openai_decisions` | Image resolution hint, as Chat's `image_url.detail`, which it reaches Chat Completions as, except `original`, which Chat doesn't take. `input_file.detail` (PDF rendering) is **not** allowlisted. | `openai_responses/requests/image-base64-file-id.json` |
| `response`, `responseJsonSchema` | tool, from `gemini` | Describe the value the app's function returns, which the app reads, not the model; the model calls the function without them. Left out and named in `kaeso-left-out` as the app spelled it, such as google-genai's `tools[0].functionDeclarations[0].response_json_schema`. | google-genai declares every Python function it calls automatically with `response_json_schema` (`gemini/requests/sdk-automatic-function-calling.json`), and one built with `from_callable_with_api_option` with `response` (`gemini/requests/sdk-function-response-schema.json`) |
| `resolution` | image, video, from `gemini_decisions` | Resolution hint, as `detail`; `low` and `high` cross to OpenAI Decisions as `detail` ([decisions](decisions-across-formats.md)). | `gemini_decisions/requests/image.json` |
| `prompt_cache_key`, `prompt_cache_options`, `safety_identifier` | request, from `openai_decisions` | Hints, typed as `DecideRequest.cache` and `user` ([decisions](decisions-across-formats.md)); the entries cover forms KPP doesn't type. | `openai_decisions/requests/cache.json` |
| `phase` (on assistant messages: `commentary`, `final_answer`) | message, from `openai_responses` | Marks an assistant message as a preamble or the final answer, so OpenAI can tell them apart when the turn is replayed. The text is the same either way, and other formats have no such mark. | Codex sends GPT-6's messages back with it; a thread that switches to another model carries them; `openai_responses/requests/codex-model-switch.json` |

### Conditional entries

These fields cross only with the values below (`cross::is_droppable_value`, and the per-message rule in `cross::check_foreign`); any other value stays `Unsupported`.

| Key | Scope and origin | Condition and reason | Fixture / client |
| --- | --- | --- | --- |
| `context_management` | request, from `anthropic_messages` | Holds only `edits`, with at least one edit, and every edit is `clear_thinking_*`. Thinking-block clearing only decides which earlier Anthropic `thinking` blocks the model sees, and those never reach another dialect ([reasoning](reasoning.md)). | Claude Code 2.1.296 sends `{"edits": [{"type": "clear_thinking_20251015", "keep": "all"}]}` on every request; `anthropic_messages/requests/claude-code-mid-conversation-system.json` |
| `text.verbosity` | request, from `openai_responses` | `low` or `high` (`medium` is a form marker). An output length hint ([field classes](index.md#field-classes)): a Chat Completions target whose profile takes `verbosity` gets it there ([provider profiles](openai-chat-providers.md#provider-profiles)); Anthropic and other Chat Completions targets have no equivalent, so it is left out and named in `kaeso-left-out`. | Codex sends `low` for GPT models and keeps it when a thread switches models; `openai_responses/requests/multi-turn-roles.json` |
| `output_config` | message (`role: "system"`), from `anthropic_messages` | `{}`, or only `effort` equal to the request's `output_config.effort`. Repeating the request's effort changes nothing. | Claude Code 2.1.296 repeats the request's effort on its mid-conversation system message; same fixture |
| `prompt_cache_retention`, `prompt_cache_options` | request, from `openai_chat` and `openai_responses` | Only towards Anthropic, where they set how long the cache is kept ([cache hints](#cache-hints)); every other target still refuses them. | `openai_chat/requests/prompt-cache-breakpoint.json`, `openai_responses/requests/item-reference-breakpoint.json` |
| `providerOptions` | image, from `openai_chat` | Only `{"cursor": …}`: Grok Build records an attached image's media type there for its own backend, which the data URL carries too. Options for anything else stay `Unsupported`. | `openai_chat/requests/grok-build-image-attachment.json` |

## Tool namespaces

An OpenAI Responses `namespace` tool groups function tools under a name. Codex groups its own tools and each MCP server's tools this way, and sends a call to one of them as a `function_call` with `namespace`. OpenAI gets namespaces as they are. Every other target gets plain function tools: Anthropic, Chat Completions, and SpaceX's Responses, which refuses namespaces with a 422.

- **Tools.** Each tool of a namespace becomes a function tool named `<namespace>__<name>`, such as `mcp__docs__search`. The namespace's description leads the own description of its first tool only, separated by a blank line; the other tools keep their own. Repeated on every tool, it would multiply the prompt by the size of MCP servers with hundreds of tools.
- **Calls in the conversation.** A `function_call` with `namespace` gets the same name, and its `namespace` is removed.
- **Replies.** A Responses reply or stream maps a call named like a flattened tool back to `name` and `namespace`. The names come from the app's request (`EncodeCtx::request`), so a call the app didn't namespace keeps its name.
- **Name limits.** A flattened name that breaks the target's tool-name rules is then rewritten like any other tool name and mapped back.
- **Refused.** A namespace with keys other than `type`, `name`, `description` and `tools`, a tool in it that is not a function, a field on such a tool that only Responses knows, such as `defer_loading`, and a flattened name that another tool already has.

`ResponsesProfile::tool_namespaces` says whether a Responses target takes namespaces; only `ResponsesProfile::OPENAI` does. `EgressCtx::with_tool_namespaces` overrides it for one request.

## Freeform tools

An OpenAI Responses `custom` tool takes free text instead of JSON arguments, in an optional `format`: a Lark or regular-expression `grammar`, or `text`. Codex sends its `apply_patch` tool this way when its model catalog says `apply_patch_tool_type: "freeform"`. OpenAI gets these tools as they are. Every other target gets a function tool instead: Anthropic, Chat Completions, Gemini, Amazon Bedrock, and Responses providers such as SpaceX, which answers `custom` with a 422.

- **Tools.** The function keeps the tool's name and takes one string argument, `input`. Its description is the tool's own, then a sentence that asks for the whole text in `input`, then the grammar, so the model still knows the syntax. The provider doesn't enforce the grammar.
- **Choices.** `tool_choice: {type: "custom", name}` forces the function of that name.
- **Calls in the conversation.** A `custom_tool_call` becomes a call with the argument `input`, for Responses providers a `function_call` item ([Codex tool history](#codex-tool-history)).
- **Replies.** A Responses reply or stream turns a call of such a function back into a `custom_tool_call` item with the `input` text and an `id` starting with `ctc_`. A stream sends the input whole once the call is complete: one `response.custom_tool_call_input.delta`, then `.done`. Arguments without a single `input` string become the input as written.
- **Refused.** A custom tool with keys other than `type`, `name`, `description` and `format`, such as `defer_loading`, and a custom `tool_choice` with keys other than `type` and `name`.

Each tool is named in the reply's `kaeso-adapted` header by its path, such as `tools[1]`. `ResponsesProfile::custom_tools` says whether a Responses target takes freeform tools; only `ResponsesProfile::OPENAI` does. The item and event shapes follow `ResponseCustomToolCall` and `ResponseCustomToolCallInputDeltaEvent` in the OpenAI SDKs. Fixture: `openai_responses/requests/codex-freeform-apply-patch.json`.

## Union tool schemas

Anthropic, DeepSeek and SpaceX take a function tool's parameters only with an object at the root of the schema. Some apps put a `oneOf`, `anyOf` or `allOf` there: Codex Desktop's `automation_update` tool (in the `mcp__codex_app` namespace), MCP tools built from Zod's `z.union` or `z.discriminatedUnion`, and Pydantic models with a `Union` root. For these targets Kaeso merges such a root into one object schema. The tool keeps its name, and the model's calls go back to the app as the model wrote them; the app checks the arguments against its own schema.

| Target | Root it takes | Source |
| --- | --- | --- |
| Anthropic | An object with `type: "object"` and without `oneOf`, `anyOf` or `allOf` at the root | The [Messages API reference](https://platform.claude.com/docs/en/api/messages/create) gives `input_schema` the `type` `"object"`; Anthropic answers any of the three at the root with a 400, `input_schema does not support oneOf, allOf, or anyOf at the top level` (seen live from Codex Desktop on 2026-10-26). |
| SpaceX, Responses and Chat Completions (`ToolSchemaRoot::ObjectUnions`) | An object, or a `oneOf` or `anyOf` whose every branch is an inline object; `allOf` only on an object root | xAI's [function calling guide](https://docs.x.ai/docs/guides/function-calling), Tool Schema Reference, read 2026-10-26. Checked live through a Kaeso gateway on 2026-10-26: `$ref` branches, a `string` branch and an `allOf` root with neither `type: "object"` nor `properties` are refused with `invalid_client_tool_schema`; a union of inline objects is accepted, and SpaceX counts a schema with `properties` and no `type` as an object, at the root and in a branch. |
| DeepSeek, Chat Completions (`ToolSchemaRoot::TypedObjectUnions`) | As SpaceX, with `type: "object"` at the root | Checked live through a Kaeso gateway on 2026-11-02: DeepSeek answers a root without `type`, such as `{}`, `{"properties": …}` or a bare `oneOf` or `allOf`, with 400 `schema must be a JSON Schema of 'type: "object"', got 'type: null'`, and takes the same roots with `type: "object"` beside them. |
| OpenAI and the other Chat Completions providers | As sent | OpenAI and Mistral answer Codex Desktop's `automation_update` as sent (seen live on 2026-10-26), so their profiles keep `ToolSchemaRoot::AsSent`. |

For Anthropic and DeepSeek, a root without `type`, such as `{}` or one with only `properties`, also gets `type: "object"`, first; Anthropic answers it with `input_schema.type: Field required`. A tool's arguments are an object in every format, so the schema still takes exactly what it took, and the tool isn't named in `kaeso-adapted`.

The merge:

- **Variants.** Each branch of a root `oneOf` or `anyOf` is a variant. A `$ref` that points into the schema's `$defs` or `definitions` is resolved, a branch that is itself a union adds its own branches, and the root's own keywords and each `allOf` part apply to every variant.
- **Exact parts.** The root, its `allOf` parts and a branch must all hold for the same arguments, so they combine exactly: a property defined in two of them becomes an `allOf` of both definitions, their `required` lists add up, and a part with `additionalProperties: false` keeps out the properties it doesn't list. Their `description`, `title` and `$comment` are joined, and their `examples` listed together. `unevaluatedProperties: false` closes the object it stands in the same way, over every property defined inside it, unless `$schema` names draft 7 or earlier, which ignore that keyword. Keywords next to a `$ref` follow the draft that `$schema` names: draft 7 and earlier ignore them, 2019-09 and later apply them.
- **Properties.** The merged object has every variant's properties. A property that differs between variants becomes an `anyOf` of its forms, except that `enum` and `const` values of the same property become one `enum`, such as `mode`, when their annotations, such as `description`, agree, including annotations next to a `$ref`. A property that only some variants define keeps their definitions, even where another variant would accept it only because that variant leaves extra properties open, so every call that follows the merged schema still fits a variant.
- **`required`.** The properties every variant requires; `allOf` parts add theirs.
- **`additionalProperties`** and other keywords stay when every variant has the same value, such as `additionalProperties: false`. The root's `$defs`, `definitions`, `$schema`, `title` and `description` stay as they are, so references inside properties still resolve.
- **Description.** With more than one variant, the tool's description ends with a list of them, so the model still knows which fields go together: `1. mode "view": requires mode, id.` A keyword that only some variants have, which the merged object therefore can't carry, is named in its variant's line, such as `; with minProperties 1`, and a branch's own `description` ends its line. The merged object accepts every combination; the app's own schema still decides which arguments it takes.
- **Unchanged.** Unions inside properties, a root union that the target takes, and the arguments of tool calls.
- **Refused.** A root union without branches, which no arguments fit, a root union with a branch that is not an object, such as `{"type": "string"}`, a `$ref` that doesn't point into the schema's `$defs` or `definitions`, `$dynamicRef` and `$recursiveRef`, which resolve by where they stand, an `$id` below the root, which sets the base of relative references, a local `$ref` the merge would move or change, such as one into a branch's own `$defs` or to `#`, parts that can't be combined exactly, such as two different `minProperties` or `additionalProperties: false` against a property another part requires or another part's `patternProperties`, `unevaluatedProperties` next to `patternProperties` or a conditional, keywords other than annotations next to a `$ref` when `$schema` names no draft, a root that combines into more than 64 variants, and one whose merge would expand more than 4096 schemas, counting each `$ref` it follows (each definition is expanded once and remembered), are `Unsupported`. The message names the tool, and `param` is its path in the request.

Each merged tool is named in the reply's `kaeso-adapted` header by its path in the request, such as `tools[0].tools[3]` for the fourth tool of the first namespace ([response headers](../../api/replies.md#response-headers)), and in the gateway's log. A logged request body keeps the app's schema. `ToolSchemaRoot` on `ChatProfile` and `ResponsesProfile` says what a provider takes; Anthropic Messages always gets one object. Fixture: `openai_responses/requests/codex-desktop-root-union.json`.

## Tool search

Anthropic's tool search loads tools on demand. A tool with `defer_loading: true` stays out of the model's context until a search returns a `tool_reference` block that names it, and from then on the model sees its definition in every turn ([tool search tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool)). Claude Code searches with its own `ToolSearch` tool: every session starts with a deferred `DeferredToolPlaceholder`, and once `ToolSearch` finds a tool, each later request sends that tool deferred and a `tool_result` with its `tool_reference`. Other formats have no deferred tools, so Kaeso does for them what Anthropic does:

- **Tools.** A tool with `defer_loading: true` is left out until a `tool_reference` in the conversation names it, and then sent as an ordinary function tool. A deferred tool that `tool_choice` forces is sent too: Claude accepts forcing it before a search, and other formats can force only a tool they were sent. `defer_loading: false`, the default, is left out.
- **References.** A `tool_reference` block in a `tool_result` becomes a text block with the tool's name, so the model reads which tool the search loaded.
- **Refused as Anthropic refuses them**, with `InvalidRequest` and Anthropic's message: a reference to a tool the request doesn't send, and a request whose tools are all deferred.
- **Refused** with `Unsupported`: a `defer_loading` that isn't a boolean, and a `tool_reference` outside a `tool_result` or with a field Kaeso doesn't know.

Anthropic models get deferred tools and references as sent. The `advanced-tool-use-2025-11-20` beta that turns tool search on is part of the `anthropic-beta` header, which other formats don't get ([allowlist](#allowlist)).

## Inline tools

Anthropic's inline tools change the tool list in the middle of a conversation: a `role: "system"` message carries `tool_addition` and `tool_removal` blocks, which offer a tool to the model or withdraw it from that point onward, while `tools` stays as sent and the prompt cache holds ([mid-conversation tool changes](https://platform.claude.com/docs/en/build-with-claude/mid-conversation-system-messages#mid-conversation-tool-changes)). A `tool_addition` names a declared tool with a `tool_reference`, which also surfaces a deferred one, or defines a new tool by value with a `tool_definition`. Claude Code sends the tools of an MCP server that connects during a session this way, defined by value, and withdraws them again when the server goes. Other formats take one tool list per request, so Kaeso sends them the tools offered at the end of the conversation:

- **Definitions** become ordinary tools; one with the name of a declared tool replaces it in its place, and a new name goes to the end of the list. A definition with `defer_loading: true` stays out until a `tool_reference` offers it ([tool search](#tool-search)). The block's `cache_control` is the tool's cache hint.
- **References** offer the named tool, deferred or withdrawn earlier, and a `tool_removal` withdraws it, also when a later search would load it. The blocks leave the system message; a message with nothing else left is left out, one with text keeps the text ([system messages](#system-messages)).
- **Named in `kaeso-adapted`** by the block's path, such as `messages[4].blocks[1]`, so the app can see that the model got a tool list Kaeso built ([response headers](../../api/replies.md#response-headers)). A logged request body keeps the blocks.
- **Refused as Anthropic refuses them**, with `InvalidRequest`: a reference to a tool neither `tools` nor an earlier definition names, and a `tool_removal` that carries a definition.
- **Refused** with `Unsupported`: a block or reference with a field Kaeso doesn't know, the MCP connector's `mcp_tool_reference` and `mcp_toolset_reference`, which have no equivalent in other formats, and a definition of a server tool, which is refused as the same tool in `tools` would be.

Anthropic models get the blocks as sent, together with the `inline-tools-2026-09-15` beta in `anthropic-beta`. Fixture: `anthropic_messages/requests/claude-code-inline-tools.json`.

## Tools left out

These tools are left out of a request instead of refused (`cross::TOOLS_LEFT_OUT`). Each only offers the model something it may use, and an app such as Codex adds it to every request with no switch per model: refusing it would make every model without it unusable from that app. The model answers as it would without the tool. Every tool left out is named in the reply's `kaeso-left-out` header ([response headers](../../api/replies.md#response-headers)) and in the gateway's log, and a logged request body keeps the app's tools.

| Tool | From | To | When |
| --- | --- | --- | --- |
| `web_search` | `openai_responses` | `openai_chat` | always: Chat Completions has no hosted search |
| `web_search` | `openai_responses` | `anthropic_messages` | `external_web_access: false`: Claude always searches live |
| `web_search` | `openai_responses` | `openai_responses` | `external_web_access: false`, for a provider whose profile has `WebSearchTool::Xai`: SpaceX always searches live |
| `web_search` | `openai_responses` | `openai_responses` | always, for a provider whose profile has `without_hosted_tools()`, such as Hetzner; the versions of Anthropic's search too |
| `web_search` | `openai_responses` | `anthropic_messages` | always, for a provider whose profile has `without_server_tools()`, such as Hetzner; the versions of Anthropic's search too |
| `web_search_20250305` | `anthropic_messages` | `openai_chat` | always: Chat Completions has no hosted search |
| `web_search_20260209` | `anthropic_messages` | `openai_chat` | always: Chat Completions has no hosted search |
| `web_search_20260318` | `anthropic_messages` | `openai_chat` | always: Chat Completions has no hosted search |
| `web_search` | `openai_responses` | `gemini` | always: Gemini's `googleSearch` tool takes none of the search's settings and answers with grounding metadata instead of search calls |
| `web_search_20250305` | `anthropic_messages` | `gemini` | always: as above |
| `web_search_20260209` | `anthropic_messages` | `gemini` | always: as above |
| `web_search_20260318` | `anthropic_messages` | `gemini` | always: as above |

A `tool_choice` that asks for a tool left out, itself or in `allowed_tools`, is `Unsupported`. When every tool is left out, `tool_choice: "auto"` or `"none"` and `parallel_tool_calls` go with them and are named in `kaeso-left-out`, because providers refuse them without tools; `tool_choice: "required"` or a named tool is `Unsupported`, since no tool would be left to call. Only OpenAI's Responses API takes a `tool_choice` in a request the app sent without tools, such as a Codex helper call; for every other provider, `auto` and `none` are left out the same way, and a forced tool is an `invalid_request`.

Claude's searches reach a Responses app as `web_search_call` items. A `server_tool_use` block named `web_search` becomes an item with the id `ws_kaeso_…` and `action: {type: search, query}`. Its status is `completed` once the matching `web_search_tool_result` arrives, `failed` when that result is an error, and `in_progress` when the reply ends before it, as with `pause_turn`. Streams send `response.output_item.added`, `response.web_search_call.in_progress`, `.searching`, `.completed` and `response.output_item.done`. The results themselves and the citations of the answer are left out, like other data the app's format can't show.

`web_search_call` items an app sends back are dropped for Anthropic and Chat Completions. Anthropic replays a search only with its encrypted results, which these items don't carry, and Chat Completions has no such item. The answer that used them stays in the conversation. Items with Kaeso's `ws_kaeso_` ids are dropped for every Responses target as well, because no Responses provider issued them. Each item dropped is named in `kaeso-left-out` by its type and id, such as `web_search_call ws_67c9…`.

A Responses model's searches reach an Anthropic app as Claude's do. Each `web_search_call` item that searched and completed or failed becomes a `server_tool_use` block named `web_search`, with the id `srvtoolu_kaeso_…` and `input: {query}`, followed by a `web_search_tool_result`. A completed search lists its sources as `web_search_result` entries: `title` repeats the `url` and `encrypted_content` is empty, because Responses reports only the address, and `page_age` is `null`. A failed search becomes the error `unavailable`.

Streams send a search once its item is done: the `server_tool_use` start, one `input_json_delta` with the query, and the result. Items still in progress when the reply ends, items that open or search a page (`open_page`, `find_in_page`) and the answer's `url_citation` annotations are left out, like other data the app's format can't show. `usage.server_tool_use.web_search_requests` counts the completed searches, since a failed search isn't billed.

`server_tool_use` blocks named `web_search` and their `web_search_tool_result` blocks are dropped when an app sends them to another format, with the `web_search_result_location` citations that point into them, as `web_search_call` items are for Anthropic. The answer that used them stays. Claude gets its own blocks back unchanged; blocks with Kaeso's `srvtoolu_kaeso_` ids are dropped for Claude too, because Claude can't replay a result without its encrypted content. Each dropped block is named in `kaeso-left-out` by its type and id, such as `server_tool_use srvtoolu_01…`, and dropped citations by their block, such as `messages[1].blocks[2].citations`.

## Codex tool history

A Codex thread that started on a GPT model, or that called a freeform tool, holds items only OpenAI Responses has. When the thread continues in another format, they become ordinary tool calls and results, so the model keeps the history; other Responses providers get some of them this way, as described below the table:

| Responses item | KPP |
| --- | --- |
| `custom_tool_call` (a freeform tool, such as Codex's `apply_patch`) | `Block::ToolCall` named as the tool (`<namespace>__<name>` with a `namespace`), its `input` text as the argument `input` |
| `custom_tool_call_output` | `Block::ToolResult`, read like a `function_call_output` |
| `local_shell_call` | `Block::ToolCall` named `local_shell`, its `action` object as the arguments |
| `local_shell_call_output` | `Block::ToolResult` for the call its `id` names; Codex sends a `function_call_output` instead |

A converted call joins the assistant turn next to it, and a converted result the user turn next to it, as `function_call` and `function_call_output` items do. Parallel calls stay one turn, and their results follow it directly, as Chat Completions requires.

OpenAI gets the items as sent. Responses providers without freeform tools, such as SpaceX, get `custom_tool_call` and `custom_tool_call_output` as `function_call` and `function_call_output` items in the same place, which call the function tool the freeform tool became; the items' `id` and `status` describe the custom items and are left out. SpaceX refuses a `custom_tool_call` without an `id` with a 422, and Kaeso never sends its own `ctc_kaeso_…` ids (`openai_responses/providers/xai/requests/codex-freeform-after-apply-patch.json`). SpaceX gets `local_shell_call` and `local_shell_call_output` as tool calls and results, as above, because it takes `shell_call` items instead. GPT's reasoning items are left out for SpaceX, which can't decrypt OpenAI's `encrypted_content` and would refuse the request ([SpaceX](openai-responses-providers.md#spacex)). An item that doesn't have the shape above stays an unknown block and is refused like one.

## Codex agent messages

When Codex runs subagents, the agents write to each other with `agent_message` input items: the root agent's task to a subagent (`NEW_TASK`) and each agent's answers, with an `author` and a `recipient` path such as `/root/request_path`. Only OpenAI reads them. Every other provider, in every format, gets each as a message:

- **Role.** Codex keeps the messages an agent received, and a forked subagent also those its parent received before the fork, so each is a `user` message. Older versions, such as 0.165, also kept what the root agent wrote to a subagent: a message whose author a later agent message is addressed to is an `assistant` message.
- **Text.** The message's `input_text` and `output_text` parts, and its `encrypted_content` parts, which Codex fills with the task's plain text. Codex's own header (`Message Type: …`, `Sender: …`) stays at the start; without one, the text starts with `Message from <author> to <recipient>:`.
- **Left out.** The item's `id`, which only OpenAI can resolve. Each message is named in the reply's `kaeso-adapted` header, such as `agent message amsg_…`.

An `encrypted_content` that is ciphertext, one unbroken run of base64, can be read only at OpenAI, so it is `Unsupported` everywhere else, as is a part of another type. OpenAI encrypts what a GPT model writes into the parameters Codex marks `encrypted: true`, the `message` of `spawn_agent`, `send_message` and `followup_task`.

An OpenAI API key gets the items as sent. The route of a ChatGPT plan refuses them, so for a provider key that is a ChatGPT account each becomes items that route takes, in the same place:

- **Readable text** is a message, as above.
- **Ciphertext** stays encrypted. OpenAI also reads it in the arguments of a call to one of Codex's `collaboration` tools, so it goes as the `message` of a `send_message` call with a `call_id` made from the item's `id`, followed by the call's output, `Delivered.`, and a `user` message with Codex's header that points to the call. A message the agent wrote itself is the call and its output only.
- **The same bytes on every turn.** Nothing in the converted items depends on the time or the request, so the prompt cache keeps the conversation's beginning.

Fixtures: `openai_responses/providers/xai/requests/codex-multi-agent.json` (a subagent's first request) and `codex-multi-agent-root.json` (the root agent's later turn), and with ciphertext `openai_responses/requests/codex-subagent-encrypted-task.json` and `codex-root-agent-messages.json`.

## Codex text from outside

Codex writes text it doesn't trust, such as a thread's goal (`goal_objective`), an approved plan, a message from another thread or a hook's output, as a `function_call_output` that answers no call: it has a `name` and a `namespace`, but no `call_id`. OpenAI's Responses API takes the item and gets it as sent. SpaceX refuses it with a 422, Azure's API document requires `call_id`, and no other format has such a result, so every other provider gets each as a `user` message:

- **Text.** `<external_goal_objective>…</external_goal_objective>`, the words Codex itself uses for models without these items, so the text stays marked as coming from outside. Without a usable name the tag is `external_untrusted_content`. An output in parts keeps them between the tags, images included.
- **Place.** Where the item stood. Between a call and its result, it goes behind the last open result, because providers want results right after their calls. A message the agent received moves the same way; one it wrote itself goes before the calls, so the conversation still ends with their results.
- **Left out.** The item's `id`, `namespace` and other fields that describe it. Each item is named in `kaeso-adapted`, such as `tool output fco_…`.

An output with `encrypted_content`, such as a memory hook's, can be read only at OpenAI and is `Unsupported` everywhere else. Fixtures: `codex-goal.json`, `codex-goal-between-results.json`, `codex-tool-output-parts.json` and `codex-hook-encrypted.json` in `openai_responses/requests`.

## Strict tools

A function tool from Chat Completions, Anthropic or Gemini is non-strict unless it says otherwise, while Responses tries strict mode for a tool without `strict`, which makes every argument required ([function calling](https://developers.openai.com/api/docs/guides/function-calling#strict-mode)). The Responses encoder therefore sends a tool from another dialect without `strict` with `strict: false`, so the model can leave optional arguments out.

## Tool call arguments

A tool call's arguments are a JSON object in every format. Chat Completions and Responses carry them as a string, so a call can arrive with text that is not one. Kaeso treats such text the same way on every route:

- **Blank arguments.** A call to a tool without parameters, such as Codex's `get_goal`, has `{}` as its arguments. Claude streams such a call without argument text, so Chat Completions and Responses apps get `"{}"` for it when the block stops, because `arguments` holds the call's arguments as JSON (`ChatCompletionMessageToolCall`, `FunctionToolCall`). Blank `arguments` that an app sends back are read as `{}`; a provider of the app's own format gets them back as they were sent. Fixtures: `anthropic_messages/streams/tools-no-input.sse`, `openai_responses/requests/codex-desktop-blank-arguments.json`.
- **Other values in the conversation, for Anthropic.** `tool_use.input` must be an object, and Anthropic refuses the whole request when one in its history isn't. A call from another format whose arguments are something else therefore becomes an object: text that is not JSON, such as arguments cut off by an output limit, becomes `{"input": "<the text>"}`, as a [freeform tool's input](#codex-tool-history) does; an array, a number or a boolean becomes `{"input": <the value>}`; and `null` becomes `{}`. The model sees what it wrote and the tool result that followed. Each such call is named in `kaeso-adapted` as `tool call` and its id, such as `tool call call_abc`. Chat Completions and Responses providers get the arguments as sent. An Anthropic app's own `tool_use` with an `input` that is not an object stays `Unsupported`.
- **Replies.** A reply to an Anthropic app with a tool call whose arguments are not an object is refused, because the app would run the tool with arguments the model never wrote ([Anthropic replies](anthropic-messages.md#replies)).

## Empty content

A message can say nothing: `null` or `""` as its content, an empty text part, or `content: []` from Chat Completions. OpenAI's schema wants at least one part (`minItems: 1`), and OpenAI refuses `[]`. Grok Build (formerly Cursor) still replays a turn with only tool calls as `content: []`.

- **`[]` from Chat Completions.** On an assistant message it is no content, as `null` is. On any other message it is one empty text block, as `""` is. Chat providers get `null` or `""` instead, since OpenAI refuses `[]`. A provider whose profile has `with_empty_content_arrays()` gets `[]` back.
- **A message with nothing in it.** An assistant message without content, tool calls, a legacy `function_call`, a refusal, audio or replayed reasoning is refused as for `null` ("Message N has no content.").
- **Empty text.** Anthropic, Bedrock and Gemini get none where they refuse it, and no message left empty by that ([Anthropic](anthropic-messages.md#requests-from-other-dialects), [Bedrock](bedrock-converse.md#request), [Gemini](gemini.md#requests-from-other-dialects)).

## Usage

`Usage::input_tokens` excludes cache reads and cache writes, which are fields of their own. This matches the prices in the KPMR catalogue, so a cost is the sum of each count times its price. The provider's raw usage object is always kept.

## Cost in usage

`kaeso_codecs::Cost` is what a gateway charged: the US dollar amount as a decimal string (`Amount`), whether a part had no price (`partial`), and the amount in another currency (`LocalCost`). It is not part of KPP's `Usage`, because no provider's reply says it: a decoder never fills it, and a `cost` a provider such as OpenRouter writes stays in `usage.raw`.

An encoder gets the cost from `EncodeCtx::pricer`, a `Pricer` it calls with the usage the reply ends with. With a pricer, every encoder removes the cost members a provider wrote from every usage object. It writes the pricer's cost into the last one only: the reply's usage or the usage a stream ends with. A provider's stream of the same dialect that it forwards gets it too. Running usage, such as Chat Completions usage before the `finish_reason` or Gemini's on earlier chunks, gets no cost. Without a pricer, usage is written as it came. The amount goes out as a JSON number only with at most 15 significant digits, which a double holds exactly; a longer one is left out.

| Wire | KPP |
|---|---|
| `cost` | `Cost::usd`, as a JSON number, following OpenRouter's [usage accounting](https://openrouter.ai/docs/cookbook/administration/usage-accounting) |
| `cost_partial` (Gemini: `costPartial`) | `Cost::partial`; written only when `true` |
| `cost_currency`, `cost_in_currency` (Gemini: `costCurrency`, `costInCurrency`) | `Cost::local`; written only when set |

## System messages

A system message after the start of a conversation is kept as a `Role::System` message.

- **To Anthropic, from Anthropic Messages:** sent unchanged; the API judges their placement and which models support them. Claude Code sends such messages on every request.
- **To Anthropic, from other dialects:** the text joins the next user turn, after its tool results, or the last user turn when none follows. Codex sends such messages when a thread switches models (`<model_switch>`) or modes (`<collaboration_mode>`). Anthropic takes a system message only right after a user turn and right before an assistant turn, and not on every model ([mid-conversation system messages](https://platform.claude.com/docs/en/build-with-claude/mid-conversation-system-messages)), while OpenAI apps place them anywhere, usually before the turn they introduce. The fields of the message go through the same check as any message's. Leading ones, before any user or assistant message, join the system prompt; the decoders already make most of them the system prompt. Before a final assistant message, which Anthropic continues as a prefill, the text joins the last user turn instead.
- **To Gemini, from every other dialect:** as to Anthropic from other dialects, because Gemini takes system text only in `systemInstruction`. Anthropic Messages' own system messages join the next user turn too.
- **To OpenAI:** later `system` or `developer` messages. For Chat Completions, one between an assistant message's tool calls and their results, including one between two of the results, moves after the last result, because Mistral refuses a system message there (`Unexpected role 'tool' after role 'system'`). A Chat Completions provider whose profile has `leading_system_only()`, such as Cerebras, gets their text in the next user turn instead, as Anthropic does, because Qwen's chat template there refuses a system message after the first turn ([provider profiles](openai-chat-providers.md#provider-profiles)).

## Keepalives

A provider can stream for minutes without producing anything the app's format can show: Claude's thinking for an OpenAI Chat app, Anthropic `ping` events, another dialect's unknown blocks, or an OpenAI reasoning model that sends nothing while it reasons. Proxies with idle timeouts (nginx and AWS ALB after 60 seconds, Cloudflare after 100) would cut the connection, and the time to first byte would equal the whole thinking time. So a live stream never goes silent because of translation: every stream encoder has a keepalive frame that is valid in its dialect and ignored by the official SDKs.

| Dialect | Keepalive frame | Why the SDKs ignore it |
| --- | --- | --- |
| OpenAI Chat Completions and Responses | The SSE comment line `: keepalive`, without a blank line: the next event's blank line ends it | Lines starting with a colon are comments in the SSE specification, and SSE parsers skip them. A blank line after it would make an empty event, which older openai-go readers, such as v1.8.2 in mods, fail on |
| Anthropic Messages | `event: ping` with `data: {"type": "ping"}`, exactly as Anthropic sends it | The Anthropic SDKs skip ping events |
| Gemini API | Two newlines (`\n\n`) | The Python, Go (`google.golang.org/genai`) and JS (`@google/genai`) SDKs all skip empty `\n\n`-delimited chunks, while a comment breaks Python and a single newline breaks Go |

Frames reach the wire in two ways:

- **In band.** An encoder adds the frame to what `StreamEncoder::encode` returns when an event from another dialect produced no bytes. A pacer limits this without a clock. Hidden text, such as thinking the app can't see or buffered tool arguments, earns a frame once `kaeso_codecs::HIDDEN_TEXT_PER_KEEPALIVE` bytes, 1,024, have built up. One larger event earns one frame. Another dialect's extra event, such as Anthropic's `ping`, counts the same way by its size. So a provider's own keepalive, a few dozen bytes, earns no frame by itself; the gateway's interval covers the silence around it. Anything the encoder writes resets the count. Events of the app's own dialect never earn frames, so a same-dialect replay stays exact.
- **Driven by the gateway.** `StreamEncoder::keepalive` returns the frame on demand, for upstream silence the encoder can't see. The gateway writes it when it has written nothing to the app for `KAESO_STREAMS_KEEPALIVE_INTERVAL`, 15 seconds by default.

The request log counts both kinds in `stream_progress.keepalives`. A provider's own keepalive that an app of the same dialect gets replayed, such as Anthropic's `ping`, is one of the provider's events and isn't counted.

The OpenAI Chat encoder also sends its role chunk as soon as the response starts, rather than with the first text. That way the app hears from the stream while the model thinks.

## Structured output

Structured output going to Anthropic uses Anthropic's native structured outputs, never an emulation through a forced tool.

- Anthropic has no JSON mode, and its structured outputs can't express an open object, since every object needs `additionalProperties: false`. The output format `json_object` therefore goes as one sentence at the end of the system prompt, "Answer with one JSON object and nothing else: no code fence, no text before or after it." `kaeso-adapted` names the app's field. Like OpenAI's JSON mode it promises no schema; unlike it, the model isn't held to JSON token by token.
- Anthropic's output format is a schema alone: a schema's `name` is dropped, its `description` leads the schema's own, and `strict: false` is served strictly. A schema from another format is rewritten into the subset Claude takes, as Anthropic's SDKs do ([requests from other dialects](anthropic-messages.md#requests-from-other-dialects)).
- Schemas going to OpenAI from Anthropic get the name `response`, because OpenAI requires one.
- Gemini gets a schema as `responseJsonSchema` and `json_object` as `responseMimeType: "application/json"` alone; as for Anthropic, a schema's `name` is dropped, its `description` leads the schema's own, and `strict: false` is served strictly.
- Amazon Bedrock Converse gets `json_object` the same way, as a sentence in the system prompt; schemas are `Unsupported`.
- A model whose catalogue entry says it has no structured output (`false`), such as `deepseek-flash`, can't enforce a schema. Where its provider has a JSON mode ([`json_mode()`](openai-chat-providers.md#provider-profiles)), the gateway sends `response_format: {"type": "json_object"}` and one sentence at the end of the system prompt: "Answer with one JSON object that matches this JSON schema, and nothing else: …", followed by the schema's `description`. `kaeso-adapted` names the app's field. The reply is JSON, the schema is instructed, not enforced, and Kaeso doesn't check the reply against it. The schema's root must be an object, also through a local `$ref` or in every branch of an `anyOf` or `oneOf`. Finding the root's type follows at most 256 references and branches, a shared definition each time it's reached; past that the schema is refused. Elsewhere such a schema is refused. A model whose entry doesn't say (`null`) gets the schema as sent.

## Stateful Responses features

`conversation` and `background: true` need state at OpenAI, and the codec refuses them with `Unsupported`.

`store` and `previous_response_id` decode as extras fields of the Responses dialect. The OpenAI Responses encoder writes them back; every other dialect refuses them by name, as any foreign extras field ([extras](#extras)). The gateway decides before encoding whether a request may keep or continue a response: the target's `ResponsesProfile::stores_responses`, an API key, the project's settings and who stored the response (`services::stored_responses`). `openai_responses::stored_state` reads both fields.

## Reply ids

A reply keeps the provider's id as it is, whatever the app's format. A Claude reply reaches an OpenAI Chat Completions or Responses app with its Anthropic id (`msg_…`). An OpenAI reply reaches an Anthropic Messages app with OpenAI's id (`chatcmpl-…` or `resp_…`). Streams carry the same id.

The codecs never make up an id in the app's own pattern. The provider's id names the reply at the provider, and apps treat reply ids as opaque strings. Responses output items are an exception, because other formats don't have them ([Responses storage and ids](#responses-storage-and-ids)). So is a Responses stream without a start event, which gets the id `resp_kaeso_<created_at>` ([OpenAI Responses](openai-responses.md)).

## Responses storage and ids

- **`store: false`.** Requests from other dialects encoded for OpenAI Responses carry `"store": false`: Kaeso is stateless, and without it OpenAI would store every translated conversation. Requests decoded from Responses keep the app's spelling, so an absent `store` still means OpenAI stores the response.
- **Item ids.** Responses output items need ids, which replies from other dialects don't have. Kaeso gives them ids starting with `msg_kaeso_`, `fc_kaeso_` and `rs_kaeso_`. When an app sends them back, the request decoder removes them, so OpenAI never receives an id it did not issue.

## Cache hints

Cache hints are hints, but a target that caches only when asked still gets asked.

- **OpenAI and the other Chat Completions and Responses providers** cache by themselves, so hints from other dialects are dropped for them. OpenAI's own `prompt_cache_breakpoint` decodes to a KPP `CacheHint` and is written back only to the dialect it came from. `prompt_cache_key` follows a request between Chat Completions and Responses, so the provider keeps sending a session to the same cache.
- **Anthropic** caches only up to a `cache_control` breakpoint ([prompt caching](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)). A generation request from another dialect that carries no cache hint gets three:
  - one on the last function tool, so the tool list is read from the cache even when the system prompt changes;
  - one on the last system block, so tools and system prompt are read from the cache even when a turn adds more than the 20 blocks Anthropic looks back from a breakpoint;
  - one on the last content block of the conversation, which moves forward from turn to turn.

  All three sit on blocks rather than using top-level automatic caching, so Anthropic-compatible providers that only know block breakpoints, as Claude Code sends them, take them too.
- **Amazon Bedrock Converse** caches only up to a `cachePoint` block. Each hint becomes one after its block or tool, with its lifetime; a request without hints gets none.
- **The app's own hints win.** A request that carries cache hints keeps only those. Anthropic takes at most 4 breakpoints, so when an app sends more, the earliest are left out. OpenAI's `prompt_cache_options` with `mode: explicit` and no breakpoint caches nothing, as on OpenAI. Token counts get no breakpoints.
- **Lifetime.** Anthropic keeps a cache for 5 minutes or for 1 hour. When the app asks OpenAI to keep it for longer than 5 minutes, with `prompt_cache_retention: "24h"` or a `prompt_cache_options.ttl` such as `30m`, every breakpoint sent to Anthropic asks for `1h`.
- **Each turn repeats the one before.** Turn *n+1* of a conversation encodes to the same tools, system prompt, thinking setting and messages as turn *n*, followed by the new messages; only the conversation breakpoint moves, and Anthropic doesn't count breakpoints as part of the prefix, so every turn reads what the turn before wrote (`crates/kaeso-codecs/tests/prompt_cache.rs`).

## Tool errors

`ToolResult.is_error` is a hint for targets without an error flag, OpenAI Chat and Responses: it is dropped, and the result's content carries the error text. Refusing it would make every failed tool call of an Anthropic-format client such as Claude Code unroutable to OpenAI.

## Files

A provider file id (`file-…`) is usable only within that provider's file store. The two OpenAI generation dialects share one store, and so do the two Gemini dialects, so `cross::check_foreign` takes the target's `Origin`: its dialect and provider. File ids crossing to another provider are `Unsupported`.

---
title: Reasoning across formats
nav: Reasoning
description: How the codecs carry reasoning, its settings and its signatures between the API formats.
order: 3
---

Anthropic signs its thinking blocks, OpenAI encrypts its reasoning items, and Gemini puts thought signatures on the parts of its replies. Opaque reasoning (signatures, encrypted content, item ids) is only ever replayed to a provider that can verify it. That is the dialect and provider that issued it, or for a Claude model's thinking any platform that serves Claude ([signatures across models](#signatures-across-models)).

## Which reasoning is replayed

- **In requests,** readable reasoning text and summaries going to another dialect are dropped as a hint. The [reasoning blob](#reasoning-blobs) next to them restores the original block when the conversation returns to its provider.
- **Without a signature,** an Anthropic `thinking` block read from Anthropic Messages goes back as received, in requests and replies. An absent `signature` stays absent and `signature: ""` stays `""`. A Claude model gets no such block, since Claude refuses them ([thinking Claude refuses](#thinking-claude-refuses)). Unsigned Anthropic reasoning that wasn't read from Anthropic Messages, such as a block built by code, has nothing to replay and is left out.
- **In replies,** reasoning of another dialect is shown in the app's own reasoning shape where it has one. There, the original block travels in a reasoning blob, so it reaches its origin again on the next turn. OpenAI Chat apps have no such shape, so the gateway keeps their reasoning between turns.

## Effort and budget

Reasoning settings convert between an effort and a token budget:

| From | To | Becomes |
| --- | --- | --- |
| Effort `none` | Anthropic | No `thinking`, Anthropic's default; models that think without it still do |
| Effort `low` to `max` | Anthropic model with adaptive thinking | Adaptive thinking with that effort |
| Effort `low` to `max` | Anthropic model without adaptive thinking | `enabled` thinking with a budget from the table below |
| A budget alone | Anthropic | `enabled` thinking with that budget |
| A budget alone | Claude Opus 4.7 and later, which refuse budgets | Adaptive thinking with the effort the budget stands for (the table below), unless the request names an effort; with the effort `none`, thinking off |
| An Anthropic budget | OpenAI | An effort from the table below |
| Anthropic `thinking: {type: "disabled"}` | OpenAI | Effort `none` |
| Effort `minimal` to `high` | Gemini | `thinkingLevel` with that level; `xhigh` and `max` become `XHIGH` for a model that takes it, `HIGH` for the others |
| A budget alone | Gemini | `thinkingBudget` with that budget, which Gemini 3 maps to the nearest level |
| Effort `none`, or thinking off | Gemini | `thinkingBudget: 0` |
| Adaptive thinking without an effort | Gemini | `thinkingBudget: -1`, dynamic thinking |

Both OpenAI dialects document `none` as the lowest value of their shared `ReasoningEffort` enum, so disabled Anthropic thinking has an equivalent, except for a model that always reasons ([models that always reason](#models-that-always-reason)). The effort `minimal` has no row and stays `Unsupported` for Anthropic.

The conversion lives in `kaeso_codecs::cross::reasoning_map`.

| Anthropic `budget_tokens` | OpenAI effort |
| --- | --- |
| below 4,096 | `low` |
| 4,096 to 16,383 | `medium` |
| 16,384 and more | `high` |

An explicit effort in the same request wins over the budget. When the budget becomes an effort the model does not list among its effort levels, the gateway refuses the request before sending it.

The refusal names `thinking.budget_tokens` and the nearest budget that maps to one of the model's levels. When none does, it asks to turn thinking off instead. For example, `mistral-small-latest` takes only `none` and `high`, so it needs a `budget_tokens` of 16,384 or more.

| OpenAI effort | Anthropic `budget_tokens` |
| --- | --- |
| `low` | 2,048 |
| `medium` | 8,192 |
| `high`, `xhigh`, `max` | 24,576 |

This table applies only when the target model has no adaptive thinking (Claude 4.5 and earlier). The gateway says so with `EgressCtx::adaptive_thinking = Some(false)`, from the catalogue's `adaptive_thinking` field; Claude 4.7 and later refuse `enabled` thinking and get adaptive thinking with the effort instead.

The budget is then fitted to Anthropic's rules: at least 1,024 and less than `max_tokens`, so it becomes `max_tokens − 1` when that is smaller. When `max_tokens` is 1,024 or less, no valid budget exists, so `max_tokens` is raised by 1,024 and the budget is 1,024; the app keeps its own `max_tokens` for the answer. `reasoning_map::budget_within` does the fitting and raising, `reasoning_map::fit_budget` only the fitting.

The first source is OpenAI's `ReasoningEffort` enum in the OpenAPI spec: `none`, `minimal`, `low`, `medium`, `high`, `xhigh` and `max`, though not every model supports every value. The second is Anthropic's [extended thinking](https://platform.claude.com/docs/en/build-with-claude/extended-thinking) page. It says that `budget_tokens` is at least 1,024 and less than `max_tokens`. It also says that adaptive thinking doesn't exist on Claude Sonnet 4.5, Opus 4.5, Haiku 4.5 and earlier Claude 4 models.

## Models without effort levels

Claude Code sends `output_config.effort` and adaptive thinking, and Codex sends `reasoning.effort`, on every request, with no switch per model. Refusing them would make every model without effort levels unusable from these apps. So the gateway leaves out, instead of refusing:

- an effort other than `none` for a model whose catalogue entry lists no effort levels or that doesn't reason;
- an effort other than `none` for a model on Amazon Bedrock that answers through [Converse](bedrock-converse.md), whatever levels its catalogue entry lists: each model family takes its effort in a field of its own there, which Kaeso doesn't write yet. The models that list levels, Claude Opus 4.5 and 4.6, Claude Sonnet 4.6 and Amazon Nova 2 Lite, think only when a request turns thinking on, so they answer without thinking. [Claude's effort](https://platform.claude.com/docs/en/build-with-claude/effort) also governs how much Claude writes and how many tools it calls, with or without thinking. Without one these Claude models answer at `high`, so `low` saves nothing. In an alias route the step refuses the effort instead while the request can [fall back](../../concepts/alias-routes.md#fallbacks) to a later model that takes it;
- adaptive thinking for a model that doesn't reason, because adaptive thinking lets a model answer without thinking.

The model answers as it would without the setting. Each setting left out is named in the reply's `kaeso-left-out` header by the app's field, such as `output_config.effort` or `thinking`, and in the gateway's log; a logged request body keeps the app's settings. The gateway does this before encoding, so it applies within a format too.

An effort that a model with effort levels doesn't list becomes the nearest level it lists, such as `low` for `medium` on `kimi-k3` (`low`, `high`, `max`): on a tie the lower level, never `none`, which would turn reasoning off. A model that lists only `none` and `default`, such as Groq's `qwen/qwen3.6-27b`, gets `default`, its provider's own level. Adaptive thinking for a Claude model without it, such as Claude Haiku 4.5, becomes `enabled` thinking with the budget the effort stands for ([effort and budget](#effort-and-budget)), 8,192 tokens without an effort, and thinking off for `none`. The other way round, a thinking budget for Claude Opus 4.7 and later, which refuse budgets, such as a Gemini app's `thinkingBudget`, becomes adaptive thinking with the effort the budget stands for. The catalogue marks these models as taking only the default temperature, since Anthropic took sampling settings and budgets away in the same models; Claude 4.6 still takes budgets. These changes are named in the reply's `kaeso-adapted` header by the app's field, such as `output_config.effort`, `thinking` or `generationConfig.thinkingConfig`. The effort that Claude Code repeats in `output_config` on its mid-conversation system messages follows the request's: it changes with it, and is left out with it as `messages[i].output_config.effort`. The gateway still refuses an effort it doesn't know, and `enabled` thinking and a thinking budget for a model that doesn't reason.

## Models that always reason

Some models always reason and list no `none` among their effort levels, such as GPT-OSS (`low`, `medium`, `high`) and Kimi K3 (`low`, `high`, `max`). Their providers refuse `reasoning_effort: "none"`. When an app turns thinking off, with Anthropic `thinking: {type: "disabled"}` or the effort `none`, the gateway sends the model's lowest effort level instead. That is the least the model thinks, so it is the closest to the app's request.

The reply's `kaeso-adapted` header names the change by the app's field, such as `thinking` or `reasoning_effort`. The gateway does this before encoding, so it applies within a format too. Claude models turn thinking off themselves, and a model that lists `none` gets `none`.

## Readable reasoning and summaries

`reasoning.summary` and `reasoning.include_encrypted` are hints across dialects: they only control which reasoning comes back, so they are dropped where the target has no equivalent. Codex sends both on every request.

OpenAI returns readable reasoning only when the request sets `reasoning.summary`, and Claude Opus 4.7 and later return thinking blocks with empty text unless the request sets `thinking.display: "summarized"`. So, except for token counting:

- a request from another dialect with a reasoning summary (`auto`, `concise`, `detailed`), or a Chat Completions request with OpenRouter's `reasoning` object and without `exclude: true`, and thinking on goes to Anthropic with `display: "summarized"`. So does a Chat Completions request with a `reasoning_effort` other than `none`, but only to a Claude model;
- an Anthropic Messages request with thinking on (`enabled`, `adaptive`, or an effort other than `none`) and a `display` other than `omitted`, or a Chat Completions request with OpenRouter's `reasoning` object and without `exclude: true`, goes to OpenAI Responses with `summary: "auto"`.

The gateway also tells the encoders whether the target model reasons (`EgressCtx::reasoning`, from the catalogue's `reasoning`). With `Some(true)`:

- a summary without an effort, mode or budget (OpenAI `reasoning: {summary: "auto"}`) turns Anthropic thinking on at the model's default depth. That is adaptive thinking without an effort, or the `medium` budget, OpenAI's default effort;
- Anthropic `adaptive` thinking or OpenRouter's `reasoning: {enabled: true}` without an effort counts as reasoning for OpenAI Responses: it asks for `include: ["reasoning.encrypted_content"]` and, unless `exclude: true` or `display: "omitted"`, a summary.

Gemini returns thoughts only with `includeThoughts: true`, which a request from another dialect gets with a reasoning summary, with Anthropic thinking whose `display` isn't `omitted`, or with OpenRouter's `reasoning` object on Chat Completions without `exclude: true` ([Gemini API](gemini.md#thinking)).

Requests without reasoning settings, the effort `none`, and models that don't reason or aren't known never get reasoning switched on. Chat apps without reasoning settings ask for no summaries and see no reasoning in replies. Chat apps that send a `reasoning_effort` other than `none` get Claude's thinking summaries, and other formats' readable reasoning, in `message.reasoning_content` and streamed `delta.reasoning_content`. DeepSeek, vLLM and the Grok Build TUI use that field. Claude bills the same thinking tokens with or without summaries. OpenAI Responses targets get no summary for these apps, since OpenAI refuses summaries to organizations it hasn't verified. Chat apps sending OpenRouter's `reasoning` object without `exclude: true` get readable reasoning in `message.reasoning` and streamed `delta.reasoning`. With `exclude: true`, no summaries are requested and reasoning is hidden from Chat and Responses replies while keeping `reasoning_tokens` in usage.

Providers that serve Chat Completions return readable reasoning in a field of their own, such as DeepSeek's `reasoning_content` or Groq's `reasoning`, without being asked for a summary. Their chat profile names the field (`reasoning_fields`, [provider profiles](openai-chat-providers.md#provider-profiles)), so the reasoning becomes a KPP reasoning block: Anthropic Messages apps get it as a `thinking` block and Responses apps as a reasoning item with a summary, each with the original block in a [reasoning blob](#reasoning-blobs).

## Thinking and sampling

Sampling settings and forced tools are routine in OpenAI apps. So when Kaeso turns thinking on for a request from another dialect, it adjusts what Anthropic forbids next to thinking instead of refusing it:

- `temperature`, `top_p` and `top_k` are left out. Anthropic refuses `temperature` and `top_k` with thinking and limits `top_p` to 0.95 to 1, and Claude Opus 4.7 and later refuse any value that isn't the default.
- `enabled` thinking is not sent with a forced tool (`tool_choice` `required` or a named tool), a combination Anthropic refuses. Where Anthropic accepts forced tools, with adaptive thinking, the reply starts with the tool call and holds no thinking anyway, so nothing is lost. A forced tool with adaptive thinking is sent unchanged.

An Anthropic app's own settings are sent as received.

## Tool turns without thinking

Anthropic refuses a request with `enabled` thinking whose last assistant turn made tool calls without a replayable thinking block first. The block must be signed or redacted, and the refusal says "a final assistant message must start with a thinking block". Such a request goes to Anthropic without `thinking` for that turn. Adaptive thinking is kept, because adaptive models don't need the leading thinking block.

Since reasoning travels with the conversation, this is rare. It still happens in three cases:

- The turn really came from another provider, after a model switch in the middle of a tool loop.
- The app dropped the reasoning item, thinking block or blob.
- The gateway no longer holds a Chat app's reasoning, because it expired or another key sent the turn.

## Reasoning continuity

Without help, every tool-loop turn of an app on another provider's model would lose that model's reasoning. Budget thinking would be switched off on every continuation turn, and adaptive thinking would lose what it reasoned before. `kaeso_codecs::continuity` makes reasoning travel with the conversation, in a blob for Responses and Anthropic apps and in the gateway for Chat apps.

### Reasoning blobs

For OpenAI Responses and Anthropic Messages apps, KPP wraps the whole reasoning block of another dialect into a reasoning blob. That covers its readable text, summaries, signature, encrypted content, redacted data and item id. The blob is `continuity::REASONING_BLOB_PREFIX` (`kpp:reasoning:v1:`) followed by the block's KPP JSON in unpadded base64url, with the form markers removed.

| App | Gets | Carrying the blob in |
| --- | --- | --- |
| OpenAI Responses | A reasoning item with an `rs_kaeso_…` id and the thinking as one summary text, streamed as `response.reasoning_summary_*` events | `encrypted_content` |
| Anthropic Messages | A `thinking` block with the summaries and reasoning text as thinking, paragraphs separated by a blank line | `signature`, streamed as one `signature_delta` when the block stops |

Gemini apps get no blob: the `google-genai` SDK reads `thoughtSignature` as base64, and the prefix isn't base64. Their reasoning is left out as for OpenAI Chat apps.

Both request decoders recognise a blob wherever it sits (`continuity::unwrap_reasoning`) and restore the original block with its origin. The encoders then replay it to its own dialect and provider like any other reasoning.

- **Always sent.** The blob is sent whether or not the app asked for `include: ["reasoning.encrypted_content"]`, and whatever its `store` setting. Kaeso stores nothing, and the SDK agent loops send output items and content blocks back as received. Those loops include openai-agents' `to_input_list()`, Codex, Claude Code and the Anthropic tool runner.
- **The blob wins.** It holds the readable text a second time, because it must restore the block exactly (Anthropic checks thinking text against its signature). Apps may edit or drop the readable copy. When an app sends both back, the blob wins.
- **Never mistaken for provider data.** The prefix contains `:`, which is in neither the base64 alphabet of Anthropic signatures nor the base64url alphabet of OpenAI's encrypted content. A value with the prefix that doesn't decode is kept as the provider's own opaque data, and the provider then refuses it, so nothing is dropped silently.
- **Not encrypted or signed by Kaeso.** It holds what the app already saw, and data only the issuing provider can verify.

Reasoning of the app's own dialect travels in a blob too when someone other than the format's own vendor wrote it ([sealed reasoning](#sealed-reasoning)).

Requests from other dialects ask OpenAI Responses for `include: ["reasoning.encrypted_content"]` when they set an effort other than `none` or a thinking budget. They also ask for it when they turn thinking on for a model the gateway knows reasons ([readable reasoning and summaries](#readable-reasoning-and-summaries)). Otherwise Kaeso can't tell that the model reasons, and OpenAI refuses encrypted reasoning for models that don't. Since these requests carry `store: false` ([Responses storage and ids](cross-format.md#responses-storage-and-ids)), reasoning without encrypted content is not sent to OpenAI, which couldn't resolve its item id.

### Reasoning kept by the gateway

Chat Completions has no field for reasoning, and KPP does not invent one. The reply leaves the reasoning out and the gateway keeps it, keyed by the tool calls it came before. Tool call ids are unique, issued by the provider and sent back by every Chat client, so they key the reasoning without changing the app's format. The gateway does the same for Gemini apps whose model speaks another format (`kaeso_server::services::continuity::applies`), because a Gemini thought part can't carry a [reasoning blob](#reasoning-blobs).

1. After a reply, `continuity::reasoning_for_tool_calls` (a complete reply) or a `continuity::ReasoningCollector` (a stream) returns one `CarriedReasoning` per tool call that replayable reasoning came before: Anthropic signed or redacted thinking, OpenAI encrypted reasoning, or a Gemini thought signature. Reasoning after the last tool call is not kept.
2. The gateway stores the entries in Valkey for `KAESO_CONTINUITY_REASONING_TTL` (an hour by default), encrypted under the master key. It gives them back only to requests with the API key that made the request.
3. On the app's next request, after decoding and before `check` and encoding, `continuity::tool_calls_missing_reasoning` lists the tool call ids to look up. `continuity::restore_reasoning` then puts what was found back into the assistant turns. Reasoning for a turn's first tool call goes at the start of the turn, and reasoning for a later call right after the call before it. Reasoning is restored only into an app's turn with exactly the tool calls of the reply it came from (`CarriedReasoning::turn_calls`), because Anthropic binds thinking to the turn that produced it; an app that merged two replies into one turn gets them without. Turns that already hold reasoning are left alone.

The encoders replay restored blocks to their own provider only. For Anthropic, a request that replays them asks Anthropic to drop a block whose conversation changed instead of refusing the request ([Anthropic Messages](anthropic-messages.md)).

A Responses app that doesn't send `store: false` may point to a reply's reasoning and messages with `item_reference` items instead of sending them back. For such an app the gateway keeps every reasoning block before a tool call (`continuity::items_for_tool_calls`, `ReasoningCollector::every`), the ones its reply carried as reasoning items, signed or not, since DeepSeek, for one, needs its plain reasoning back. It also keeps the text right before each call, one list of parts per message item, as plain text (`CarriedReasoning::messages`), where the project allows responses stored at the provider (`Carry::text`); text after the last call isn't kept. The Responses decoder reads an `item_reference` to a reasoning item as a `Block::Reasoning`, and one to a message as an empty `Block::Text`, that stands for it (`openai_responses::reference`). The gateway puts the text back first (`continuity::resolve_message_references`), before the request's guardrails, which check it as any other text. The references before each call take the text kept right before that call. `continuity::resolve_kept_references` puts the kept reasoning of the turn's tool calls before each call, and each kept message, in order, where its reference stands. It leaves out references to reasoning in turns without tool calls. It names the first reference it has nothing for (`continuity::Unresolved`), which the gateway refuses: reasoning or text that isn't kept, or a message outside a tool turn. A Responses provider that keeps nothing of the request could look reasoning up only by id, so kept reasoning with neither text nor encrypted content answers its reference there but isn't sent.

## Signatures across models

Each reasoning block records where it came from: its dialect, its provider and the model family from the catalogue, such as `claude-opus` or `deepseek-flash` (`Origin::family`). The gateway sets the family from KPMR on every request (`EgressCtx::with_family`). A block then goes back only to a model that can verify it (`cross::reasoning_replayable`):

| Reasoning from | Goes back to |
| --- | --- |
| A Claude model | Every Claude model on every platform: Anthropic, Amazon Bedrock, Google Cloud, or a gateway that serves Claude |
| Another model | Its own provider, and never a Claude model |
| An app, with no recorded origin | Every provider of its dialect |

Anthropic documents that thinking signatures work on every platform that serves Claude. A Claude model drops another Claude model's blocks it can't read without refusing the request. A signature it can't decrypt, though, always gets a 400 ([thinking](https://platform.claude.com/docs/en/build-with-claude/thinking#thinking-encryption)).

### Sealed reasoning

An app sends back what it got, without knowing who wrote it. So raw data in an Anthropic Messages app's `signature` reads as Claude's, and in an OpenAI Responses app's `encrypted_content` as OpenAI's. Reasoning of the app's own dialect that another model wrote therefore reaches the app sealed (`ReplyPolicy::Seal`, `cross::sealed_reasoning`):

- For Anthropic Messages apps, signed thinking of a model that isn't Claude, such as DeepSeek's or Kimi's on their Messages APIs. A model the catalogue gives no family counts as one on every provider that never serves Claude, the [local servers](../../console/model-servers.md) included (`without_claude()`). On a platform that serves Claude and on a custom provider without a server its signature stays as it came, since it may be Claude's.
- For OpenAI Responses apps, reasoning with encrypted content from a provider other than OpenAI, such as xAI's.

A sealed block looks as the provider sent it, except that its signature or encrypted content is a [reasoning blob](#reasoning-blobs). The request decoders restore the original from it, which then goes back only to its own provider, and in OpenAI Responses only to a model of the vendor that wrote it: OpenAI, Anthropic, xAI or any other, by its family in the catalogue. So on one gateway GPT and Grok never get each other's. A model without a family may be any vendor's and gets what its provider's other models wrote, as they get its own. Thinking without a signature has nothing to seal and goes as sent. A stream with sealed reasoning isn't passed through as it came (`passthrough::for_stream`).

An app may move the blob into another format's field. The Grok Build TUI (formerly Cursor's CLI) does: after a switch from Grok to Claude, it sends each Grok reasoning item's `encrypted_content` as a thinking `signature`. Kaeso recognises its blob there, and the reasoning is left out for Claude.

The way back goes the same way: after a switch from Claude to Grok, the TUI sends each Claude thinking `signature` as a reasoning item's `encrypted_content`. A provider whose reasoning reaches apps sealed never wrote raw encrypted content an app sends, so a request to it leaves such an item out instead of getting 400 "Could not decrypt the provided encrypted_content". OpenAI answers 400 `invalid_encrypted_content` to what it can't decrypt, so it gets only what can be its own: a Fernet token or another unbroken run of at least 64 base64 characters. Plain text, as Ollama writes it there, stays out.

What a gateway's GPT model or Grok encrypts can't be told from what OpenAI encrypts, and only the provider that wrote it can read it. A model the catalogue gives no family, such as an Azure deployment with a name of its own or a Grok model added by hand, therefore counts as another model on every Responses provider but OpenAI: its reasoning reaches apps sealed, and unsealed encrypted content isn't sent to it. In a stream, OpenAI's models name that content in `response.output_item.added` already; there it is left out, and only the finished item has the seal. The messages and calls after reasoning left out for such a provider go without their ids: one that keeps responses knows them and may refuse them without the reasoning they followed. Two kinds of provider get along without seals, so their streams pass through as they came:

- **A provider with `without_openai_encrypted_reasoning()`**, that is every [local server](../../console/model-servers.md) and Hetzner, writes nothing that could be taken for OpenAI's. Its own `encrypted_content` stays as it is, such as Ollama's plain text. Of an item another provider encrypted it gets the text or summary, as one part of the item's `content` (`with_readable_reasoning()`). llama.cpp and Jan refuse every item without text there, also one that isn't encrypted, such as Ollama's with only a summary: its summary goes there, and an item without either is left out and named in `kaeso-left-out` (`reasoning_needs_text()`). vLLM refuses any `encrypted_content`, so it gets every such item that way (`without_encrypted_reasoning()`), and so do Hetzner, which answers as vLLM does, and NVIDIA NIM and Docker Model Runner, which may run it.
- **A custom provider without a server** may be OpenAI behind a proxy, so it gets every item as sent. If it isn't, choose its server.

### Thinking Claude refuses

A request to a Claude model also leaves out a `thinking` block:

- without a signature or with `signature: ""`, as the Grok Build TUI sends for DeepSeek's `reasoning_content`;
- whose signature is OpenAI's encrypted reasoning, a Fernet token that starts with `gAAAAA`;
- whose signature consists of hexadecimal digits and hyphens alone, such as vLLM's random ids and MiniMax's hashes. Claude signs with base64 of several hundred bytes.

Kaeso can't tell where any other raw signature came from, so it goes as received, and Claude may refuse it with a 400. Kaeso doesn't send the request again without it, as it never tries a refused request again ([retries](../../api/errors.md#retries)).

Like any reasoning a target can't replay, left-out thinking isn't named in `kaeso-left-out`. A long agent session holds hundreds of thinking blocks, too many to name in a header.

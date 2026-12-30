---
title: Guardrails
description: Have services of your own check requests before a model gets them, and the replies before apps do.
order: 10
---

A guardrail is an HTTP service of your organization that Kaeso asks before a request goes to a model and, if you choose, before the model's reply goes back. It can let the request through, block it or rewrite its text. [Built-in rules](#built-in-rules) do the most common checks inside Kaeso, without a service of yours. Kaeso knows which key, member and project sent each request, and the request log keeps every verdict.

You need `guardrails.view` to see **Settings** › your organization › **Guardrails** (with each address's path and query masked, since an address can hold your service's key) and `guardrails.manage` to see full addresses or change it.

## Add a guardrail

1. Open **Settings** › your organization › **Guardrails** and choose **Add guardrail**.
2. Keep **Your service**, and enter a name and the address Kaeso posts to, such as `https://guardrail.example.com/check`. Apps see the name when the guardrail blocks them.
3. Choose what it checks: **Requests**, **Replies** or both. For replies, choose whether streamed replies go out unchecked (**Stream unchecked**) or wait for the check (**Hold and check**).
4. Set the timeout, 2000 milliseconds unless you change it, at most 10000.
5. Choose what happens when the guardrail can't answer: **Refuse the request** or **Let it through**.
6. Choose **Add guardrail** and copy the signing secret. It is shown once.

An address on a private network works only when the install allows its network in `guardrails.allowed_networks` ([configuration](../self-hosting/configuration.md#guardrails)). Plain `http` works only on those networks, and Kaeso never follows a redirect.

The row menu has **Edit**, **Test**, **New secret** and **Delete**. **New secret** replaces the signing secret at once. **Test** sends a sample prompt for the endpoint you choose, or a prompt and a reply, the way a request would and shows the verdict; nothing of the sample is stored.

## Choose the projects

A guardrail checks nothing until a project uses it. Open the project's **Settings** and, under **Guardrails**, select **Choose guardrails**, or the pencil once it uses some. Tick the guardrails and put them in order: a request passes them from top to bottom, and each one sees the text the one before it left.

Only people with `guardrails.manage` in the organization choose them. A project's own admins see the list but can't take a guardrail off: it is the organization's policy.

## Built-in rules

Built-in rules find secrets and personal data in a request without a service of your own. Choose **Add guardrail**, then **Built-in rules**, name them and choose what each detector does: **Mask** replaces each value with a placeholder such as `[EMAIL_1]`, **Block** refuses the request with 400 and names what it found, never the value, and **Count only** lets it through and counts the values.

| Detector | Finds |
| --- | --- |
| Secrets and API keys | Keys of the providers Kaeso supports and Kaeso's own `sk-kso-…` keys, AWS access key ids, GitHub and GitLab tokens as `[API_KEY_1]`; private key PEM blocks as `[PRIVATE_KEY_1]`; JSON Web Tokens as `[TOKEN_1]` |
| Email addresses | Addresses such as `ada@example.com`, as `[EMAIL_1]` |
| Phone numbers | Numbers in E.164, such as `+4930123456`, as `[PHONE_1]` |
| IBANs | IBANs whose mod-97 check holds, as `[IBAN_1]` |
| Payment card numbers | 13 to 19 digits, also with spaces or hyphens, whose Luhn check holds, as `[CARD_1]` |
| IP addresses | IPv4 and IPv6 addresses, as `[IP_1]` |

The same value gets the same placeholder throughout a request, so the model can still tell two people apart. A request with more than 250,000 different values to mask, in the request or only in its log, is refused as if a rule blocked it, and its log keeps no content. Where the values of two detectors overlap, one that blocks still refuses the request, and one that masks still masks its value inside a value another only counts. In a conversation, the rules read everything [the table below](#what-kaeso-checks) lists for chat, and change only the values they mask; media and tool definitions stay as they are. In other requests they read every text [the request](#the-request) lists; a masked value there reaches the model as its placeholder, so speech says the placeholder and an embedding stands for it.

Add up to 20 custom patterns: a name of lowercase letters, digits and `_`, and a regular expression of at most 500 characters in the syntax of Rust's `regex` crate, which matches in time linear in the text. A match of `order_id` becomes `[ORDER_ID_1]`.

- **Mask in the request log** stores placeholders in the [request log](request-logs.md), also for values the rules only count. The request then goes out unchanged while the log keeps no value. Entries already in the log stay as they were stored; [delete them](log-retention.md#delete-logs) if they hold values they shouldn't.
- **Restore in the reply** puts the original values back where the model's reply names their placeholders, before the reply reaches the app. In a stream, Kaeso holds back at most the length of one placeholder, so one split across two pieces is still found. Streams get their text restored; whole replies also their tool call arguments. Replies without text, such as vectors, scores, images, audio and video, and a batch's output get nothing restored.

**Try rules** checks a sample text before you save the rules; Kaeso stores nothing of it. Names, postal addresses and other free-form personal data need a language model: use [a service of your own](#add-a-guardrail) for them. The inspector shows how many values each kind found, never the values, and `kaeso_masked_values_total{detector, action}` counts them.

## What Kaeso checks

The request phase checks every request that carries text:

| Request | Text Kaeso checks |
| --- | --- |
| Chat: OpenAI Chat Completions and Responses, Anthropic Messages, Gemini and the Playground | The system prompt, the messages, tool results, the arguments of tool calls, citations, and the text in items and fields only one app or provider writes, such as Codex's goals, patches and messages between agents, a search's results or a predicted output |
| Token counts | The same as a chat request |
| Embeddings | Each text input; an input of token ids passes unread |
| Reranking | The query and each document |
| Decisions | The input, and each question's instructions and descriptions |
| Images and video | The prompt and the negative prompt |
| Speech and dialogue | The text to speak, each line of a dialogue and the instructions |
| Sound effects and music | The description |
| OpenAI-format batches | Each line of a batch file, when the file is uploaded |

These pass unchecked:

- Realtime sessions.
- Transcriptions, translations of audio and voice changes.
- Images, audio, video and what documents inside a request hold; a guardrail gets their type and size, and a document's title and context.
- Names, file names, ids and addresses in such items and fields.
- Tool definitions, the schema of a structured reply, and embeddings inputs sent as token ids.
- A model's reasoning, in a request or a reply; a guardrail sees only that it is there.
- Encrypted content, such as encrypted reasoning, search results or the output of a Codex hook. Only its provider can read it.
- Settings and labels beside the messages, such as `metadata`, `user` or a search's location.
- Requests other than chat that hold no text, such as image variations; no guardrail is asked about them.

A batch's output comes back as a file that no guardrail reads. So a project whose guardrails check replies runs no batches in either format: Kaeso refuses the upload of a batch file and the creation of a batch in OpenAI's format, and [Message Batches](../api/message-batches.md) in Anthropic's format. A project that uses any guardrail runs no Message Batches, whose requests aren't checked either.

The reply phase checks chat replies only. A reply to any other request passes unchecked.

The request phase runs once per request, after Kaeso has read it and knows the caller may use the model, and before the [response cache](response-cache.md) and the first step of an [alias route](../concepts/alias-routes.md). A blocked request is never answered from the cache, the cache keys on the text the guardrails left, and every step of a route gets the checked text.

A caller over one of its request rates is refused before Kaeso asks the guardrail. A blocked request reaches no provider and costs nothing, but counts as a request in the log and against the request rates. A blocked reply costs what the provider billed for it.

A batch file's lines are checked when you upload the file, before it goes to the provider. Kaeso first checks that every line is well formed, so a malformed file is refused before any guardrail is asked; then it asks the guardrails about 16 lines at a time. A blocked line refuses the whole file, names the first such line and counts against the request rates. A line a guardrail rewrites is written again from the checked request; the others go out as you wrote them. A batch takes a file only when every request guardrail the project uses now checked it on upload; after you add a guardrail, upload such a file again.

The reply phase runs on a whole reply before Kaeso writes it for the app, including a reply from the response cache. A streamed reply is checked only when the guardrail holds streams: Kaeso then reads the provider's whole stream, checks it and streams it to the app, so the app waits longer for the first token. A stream the provider ends with an error is checked as far as it came. A reply a guardrail rewrites goes out without the probabilities of its tokens (`logprobs`), which spell out the text it had.

## The request

Kaeso posts JSON to the guardrail's address:

```json
{
  "id": "req_01KA2Z8M3C0Y6V1W9T4H5J7Q2E.request",
  "phase": "request",
  "endpoint": "chat",
  "request_id": "req_01KA2Z8M3C0Y6V1W9T4H5J7Q2E",
  "organization": "org_01K9ZB2M7VQ6CG3N8R4T5W1X2Y",
  "project": "proj_01K9ZB3D1F8H2J4K6M8N0P2Q4R",
  "key": "key_01K9ZB4E2G9J3K5M7P9R1T3V5X",
  "member": "usr_01K9ZB1A6C8E0G2J4L6N8Q0S2U",
  "service_account": null,
  "model": "claude-haiku-4-5",
  "format": "anthropic_messages",
  "source": "api",
  "messages": [
    { "role": "system", "content": [{ "type": "text", "text": "Answer in one sentence." }] },
    {
      "role": "user",
      "content": [
        { "type": "text", "text": "What is in this picture?" },
        { "type": "image", "media_type": "image/png", "size": 48213 }
      ]
    }
  ]
}
```

- `phase` is `request` or `reply`. A reply check adds `reply`, one `assistant` message with the reply's parts.
- `endpoint` says what the request asks for: `chat`, `token_count`, `embedding`, `rerank`, `decision`, `image`, `video`, `speech`, `sound_effect` or `music`. A service written before this field existed sees the same messages and parts as before.
- `model` is the name the app sent, an alias included. `format` is the app's format, and `source` is `api`, `playground`, `eval`, `batch` or `test`; a test names no project, and the format most apps send its endpoint in.
- A part is `text`, `refusal`, `tool_call` (with `id`, `name` and `arguments` as JSON text), `tool_result` (with `call_id`, `is_error` and its own `content`), `json`, `reasoning` or `other`. What only one app or provider writes, such as Codex's `agent_message`, a citation or a field Kaeso doesn't know, is a `text` part for each of its texts, after the part it belongs to; texts in fields beside a request's messages, such as a predicted output, come as a last `user` message. Images, audio, video and documents are `image`, `audio`, `video` and `document` with their `media_type` and `size` in bytes, never their bytes.

Requests other than chat arrive as messages too:

| `endpoint` | `messages` |
| --- | --- |
| `embedding` | One `user` message with a `text` part per input; an input of token ids is `other` |
| `rerank` | A `user` message with the query, then a `user` message with a `text` part per document |
| `decision` | The input as a `user` message with a `text` or `json` part, or its own messages; then a `system` message per question with its instructions and descriptions |
| `image`, `video` | One `user` message with the prompt and, when there is one, the negative prompt |
| `speech`, `sound_effect`, `music` | The instructions as a `system` message when there are any, then a `user` message with the text and each line of a dialogue |

## The answer

The guardrail answers with a JSON object and a 2xx status:

```json
{ "action": "allow" }
```

```json
{ "action": "block", "message": "Customer data can't go to a model.", "category": "pii" }
```

```json
{
  "action": "replace",
  "category": "pii",
  "messages": [
    { "role": "system", "content": [{ "type": "text", "text": "Answer in one sentence." }] },
    {
      "role": "user",
      "content": [
        { "type": "text", "text": "What is in this picture?" },
        { "type": "image", "media_type": "image/png", "size": 48213 }
      ]
    }
  ]
}
```

- `category` is optional on every action and is kept in the log, at most 64 characters.
- `message` is optional; Kaeso adds it to the app's error, at most 300 characters.
- `replace` sends back the messages Kaeso sent, with the same roles and parts in the same order. Kaeso takes their text, tool call arguments and tool results, and keeps media, ids and names as they were. For a reply, `messages` holds the one `assistant` message. A held stream can't be rewritten.

Kaeso ignores fields it doesn't know. An answer that isn't one of these, a status other than 2xx, a `replace` of another shape or no answer within the timeout counts as a failure: the guardrail's **When it fails** setting decides.

## Check the signature

Kaeso signs each request like a [Standard Webhooks](https://www.standardwebhooks.com) delivery. The headers `webhook-id`, `webhook-timestamp` and `webhook-signature` carry the delivery's id, the time in Unix seconds and `v1,` followed by the base64 HMAC-SHA256 of `id.timestamp.body`. The key is the signing secret without its `whsec_` prefix, decoded from base64. Any Standard Webhooks library checks it; refuse requests whose timestamp is more than a few minutes old.

## What apps see

A blocked request gets 400 in the app's own format, with the error kind for content filters; Cohere's rerank format writes it as 498, as Cohere does, and ElevenLabs' format as `bad_prompt`. The message names the guardrail and adds its reason, as in "The guardrail `PII check` blocked this request: Customer data can't go to a model." A blocked reply says "blocked the model's reply" instead. Kaeso doesn't fall back to another step of a route, since every step would get the same request.

A guardrail that fails while it refuses requests on failure gets the app a 503, or 500 in the OpenAI formats: "The guardrail `PII check` could not check this request, so Kaeso refused it; try again shortly."

Every checked reply carries `kaeso-guardrails`, a structured-field list with one item per guardrail: its name, `phase`, `action`, `category`, `failure` and `dur` in milliseconds. A batch file's upload doesn't, since its lines can be many.

```http
kaeso-guardrails: "PII check";phase=request;action=replace;category="pii";dur=18
```

The [request log](request-logs.md) shows the same in the inspector under **Guardrails**, and the **Guardrail** filter finds requests a guardrail allowed, blocked or rewrote. `kaeso_guardrail_runs_total{phase, action}` and `kaeso_guardrail_duration_seconds{phase}` count them in the [metrics](../self-hosting/monitoring.md).

## Next steps

- [Request logs](request-logs.md): Find the requests a guardrail blocked or rewrote.
- [Request flow](../concepts/request-flow.md): See where guardrails run among the gateway's checks.
- [Errors](../api/errors.md): Read the errors apps get when a guardrail refuses a request.

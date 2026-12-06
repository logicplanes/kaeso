---
title: Request logs
description: Find any request a project served, see what was sent and returned, export logs, and choose what is kept.
order: 6
---

Find any request a project served, see what it cost and why it failed, and export or delete logs. Kaeso logs every model request: the model, the provider, the status, tokens, cost, timing, the key and who sent it. With content logging on, it also keeps what the app sent and got back, and a request shows up a few seconds after it ends.

> [!NOTE]
> An install can run with request logs off ([choose how to keep request logs](../self-hosting/installation.md#choose-how-to-keep-request-logs)). Its projects have no **Request logs** page, and **Logging** says that logs are off. Usage and costs are counted the same.

## Find a request

Open a project's **Request logs** page. It lists requests newest first, from the last hour, 24 hours, 7 days or 30 days, or a range you choose.

- **Add filter** narrows the list by key, member, model, the model or alias name the app sent (also one that no longer exists), provider, alias, app and provider format, endpoint, status, outcome (**Failed** or **Succeeded**), error kind, streaming, source (the API, the Playground, an [eval](evals.md)'s calls as **Eval**, or **Observed**, the requests that [sources](../sources/index.md) reported), **Reported by** (one source), the [response cache](response-cache.md)'s answer, a duration of at least **Slower than**, and a cost of at least an amount. **Fell back** keeps the requests whose alias route fell back to a later step. Choosing an hour under **Slowest hours** in the overview opens that day's requests at least as slow as the hour's 95th percentile. **Tag** keeps the requests an app tagged with `kaeso-tags` ([Model API](../api/model-api.md)), offering the tags of the requests shown; a tag in a request's **Sent by** section sets it too. **Error message** keeps the requests whose error message contains the text you type, in any case. **Client** keeps the requests from one client app, named from the start of the user agent, such as Codex or the OpenAI Python SDK; a request's **Sent by** section names its client and version. **Guardrail** keeps the requests a [guardrail](guardrails.md) allowed, blocked or rewrote; the inspector lists each guardrail's verdict under **Guardrails**, and for built-in rules how many values each kind found. Built-in rules with **Mask in the request log** keep the values they find out of the stored request and reply ([built-in rules](guardrails.md#built-in-rules)). **Prompt** keeps the requests filled in from one of the project's [prompts](prompts.md), and **Prompt version** one of its versions; a request's **Route** section names the prompt and version and opens it.
- When nothing matches, the empty list says so, and **Clear filters** removes every filter at once; the time range stays.
- **App format** and **Provider format** narrow it to one route, such as OpenAI Responses to Anthropic Messages. Caching, overhead and errors often differ between routes.
- **Live** adds new requests as they arrive, and shows the ones still running ([watch running requests](#watch-running-requests)). Once you have scrolled down, a button says how many are new.
- The display options choose the columns and the density. Besides the ones shown at first, they offer the request id, user agent, client IP, alias, formats (the app's, and the provider's after an arrow when Kaeso translated), the response cache's answer, the number of fallbacks, the provider's request id and the [feedback scores](#score-a-request). The console remembers the choice.
- **Open a request by id** finds the request whose `kaeso-request-id` header your app received.

A request that a source reported, such as one Claude Code sent to Anthropic directly, has the **Observed** tag and names its source where a key would be. Its details say that Kaeso logged and counted it but couldn't route, limit or stop it ([sources](../concepts/sources.md)). Its duration shows a dash when its source sends no timing.

With the outcome set to **Failed**, **Most common errors** above the list shows the period's ten most frequent failures: requests with the same error kind, status, provider and message once its numbers and ids are left out, each with how many requests failed that way and the newest message. Choosing one sets those filters, with the message up to its first number or id.

Reading the logs needs the right **View request logs**.

## Watch running requests

With **Live** on, a request appears the moment it arrives, while it still runs. Its row says **Running** where its status will be, with the time it has run so far, and what it does now: **Starting**, **Waiting for the provider**, **Streaming**, **Thinking**, **Writing a tool call**, **Trying again** or **Falling back**. A stream counts its output tokens as they arrive, with the tokens a second; the input is Kaeso's estimate of what it sent. When the request ends, its row shows its status and duration, then fills in with its log entry in the same place.

- The filters that a request matches before it ends apply, such as key, member, model, provider, endpoint, tag and session. Filters on how a request ended, such as status, cost or duration, show no running requests.
- Choosing a running request opens it with the time, output and tries so far; the rest appears when it ends.
- The page shows the 100 newest running requests, also those on the other gateways of an install that runs several. It stops watching while its tab is in the background.
- A screen reader hears how many requests are running, at most every ten seconds.

The page reads them from `logs/running`, a stream of server-sent events with no content ([Platform API](../api/platform-api.md#routes)).

## Follow a session

A coding tool such as Claude Code sends dozens of requests in one session: main turns, subagent turns, compactions and titles. Kaeso keeps the session, user prompt and agent each request names, so the log shows them together.

- Claude Code names its session and subagents in the `x-claude-code-session-id` and `x-claude-code-agent-id` headers of every request. With `CLAUDE_CODE_GATEWAY_HINT_HEADERS` set to `1`, it also names the user prompt and the kind of each request ([set up Claude Code](../get-started/coding-tools.md#set-up-claude-code)).
- [Sources](../sources/index.md) report the sessions of Claude Code, Codex, Gemini CLI and Grok Build, and the user prompts of all but Codex.
- **Session** keeps one session's requests. It offers the sessions of the requests shown, and a request's **Session** section sets it too. With a session chosen, **User prompt** and **Agent** narrow it further. **Request kind** keeps the main conversation, subagent turns, workflows, compactions or side requests such as titles.
- With a session chosen, a summary above the list shows its cost, its requests with how many prompts and agents they came from, its tokens with the share of input read from the cache, and how long it ran, in the time range. **By prompt** lays its user prompts on one time axis in the order they were typed, then the compactions and side requests of no prompt in one faint row, and **By agent** its main agent with each subagent under the agent that started it, each counting only its own requests. Each row has its requests, tokens, a bar from its first request to the end of its last, its duration, its share of the cost and its cost, so a long or expensive prompt or subagent stands out. Choosing one lists its requests; choosing it again lists the whole session.
- Kaeso keeps the ids as the client sent them. It leaves out a value over 128 characters or with other than printable ASCII, and the request still goes through.

The page reads them from `logs/sessions`, which takes the request log's filters. The usage timeline's `group_by=client_session` splits a project's spend by session ([Platform API](../api/platform-api.md#routes)). The CSV export has the columns `client_session`, `client_prompt`, `client_agent`, `client_parent_agent`, `client_agent_type` and `client_request_class`.

## Find a tool call

**Tools** at the top of the page lists the calls MCP clients made through the project's MCP portal instead: the tool, whether it was called, failed or was refused, the caller, the client and how long the server took. A refused call says why, such as a tool that is off, waits for review or is beyond the caller's access, or a tool call rate. With content logging on, a call also keeps its arguments and its answer, shown only with the right **View prompts and outputs**.

The tool calls a source reported, such as Claude Code's calls to its own MCP servers, are listed too, with the server name the client gave. The tool calls have the same toolbar: **Add filter** narrows them by key, member, **Reported by**, MCP server, tool, status and error kind, **Live** adds new calls as they arrive, and **Open a tool call by id** finds one call. Switching between **Models** and **Tools** keeps the time range, the filters of both and **Live**.

## Read a request

Choose a request to open it:

| Tab | What it shows |
| --- | --- |
| Overview | The outcome, the route with the reasoning effort the request asked for, who sent it, the timing, the stream and the usage. The model, alias, key and sender open their sheet or route editor when you may open it, and the filter button next to them and the status shows only the requests that share that value, with the request still open |
| Request | What the app sent. **Copy as curl** copies a `curl` command that sends it again, with your key read from `KAESO_API_KEY`; it shows for JSON requests whose content and media were kept whole, not for uploads or ElevenLabs calls |
| Reply | What the app got back |
| Raw | The log entry as the Platform API returns it |

**Open in Playground**, at the top of a request sent in the Anthropic Messages, Chat Completions, Responses or Gemini format, tries it again in the [Playground](playground.md): on the model that answered, with the request's system prompt, temperature, top P, maximum tokens and reasoning settings, and its last user message's text in the prompt box. A prompt you haven't sent yet there is replaced only after you confirm, and a system prompt longer than 8,000 characters is left out with a note. It needs the rights to read request content and to use the Playground.

The timing keeps Kaeso's own work apart from the app's and the provider's. **Request upload** is the time the app took to send the request body, from when Kaeso began reading it until all of it had arrived; it grows with the size of the body and the app's connection, not with Kaeso's work. **Kaeso overhead** is Kaeso's own time before it called the provider, without the upload: checking the key, decoding, translating and checking limits. When an alias's route fell back, it leaves out the time the failed steps waited for their providers, which **Tried first** shows. For a stream, **Stream processing** is the time Kaeso spent translating the provider's events for the app, without the waits for either side. A time under a millisecond shows in microseconds, such as 180 µs. The CSV export has all three in microseconds, as `request_upload_us`, `overhead_us` and `stream_processing_us`.

A failed request shows its error kind, such as **Rate limited**, **Context too long**, **Timeout**, **Client disconnected** or **Client stalled**. Where the provider sent a message, it shows that too. A stream that broke off is logged as a failure, with how far it got.

A media request shows what it sent and made, such as the images, the characters spoken or the length of the audio or video ([media in requests and replies](#media-in-requests-and-replies)). When the model has no price for what a request made, such as a video model without a price per clip, its cost shows as **Unknown**, not $0; the export's `cost_known` column says the same. A model whose prices are set to 0, such as a free model, costs a known $0. When a provider bills audio by its length but reports none, Kaeso reads the length from the file's header; the cost then says so, and the export's `cost_basis` is `measured` ([audio](../api/audio.md#costs-and-logs)). A request Kaeso refused before sending it, or that its provider refused or failed, costs $0 and adds nothing to usage, while its log still shows what it asked for. An app that disconnects pays for what its provider was already sent, and a realtime session for what it spoke or heard before it ended. The export's `cost_basis` says what a cost rests on: `none` when nothing was billed (a refused or failed request, a response cache hit, or the start of a job that is billed when it ends), `measured`, `estimated` when Kaeso estimated the tokens, such as after the app went away, or `reported`, the provider's own usage. The inspector shows **Not billed** for `none`. Entries logged before Kaeso wrote `none` and `estimated` say `reported`.

The entry's **Cost** is also what the reply told the app: the `cost` in its last usage and, when it wasn't streamed, the `kaeso-cost` header ([cost in replies](../api/model-api.md#cost-in-replies)). A cost that leaves out a part without a price is marked there with `cost_partial`.

A request to an alias shows the **Alias**. When its route fell back, **Tried first** lists the steps that failed before the model that answered, each with its status and time, and the ones skipped because they had failed moments ago ([alias routes](../concepts/alias-routes.md)). The CSV export has them as `alias` and `fallbacks`. An image request shows **Images**: how many the app sent and the provider made, with the size and quality; the CSV export has them as `media_unit`, `media_input`, `media_output` and `media_detail`. A speech request shows **Speech**, the characters to speak, and a transcription **Audio**, the length of the transcribed audio, each with its format; the CSV's `media_unit` is `character` or `millisecond`. A video is logged twice: its start as `videos` or `videos/remix`, and its end as `videos/completed`, which carries the cost and the starting request's tags, client, alias and model line, so filters by them find it. Both show **Video**, the clips and their length, with the resolution; the CSV's `media_unit` is `video`, and `media_output` holds the milliseconds made. An ElevenLabs image generation is logged twice in the same way: its start as `flows/image` and its end as `flows/image/completed`, which carries the cost. A try that failed for a moment and was made again says **tried again**, also for a request that names a model.

The **Request** and **Reply** tabs need the right **View prompts and outputs**. They tell you when that right is missing, when content wasn't logged, or when it has passed its retention. Kaeso never keeps embedding vectors. For a decision, **Request** lists each question in the order the app asked it, with its instructions and what yes and no, each option or each level means; **Reply** shows each answer under its question with a probability bar for every option or level and the confidence, and marks a refused question. A reply logged in a format this console can't read yet, for example by a newer gateway, is shown as it was stored.

## Media in requests and replies

By default, request logs keep no media. An image, an audio clip, a video or a file inside a request or a reply is logged as its media type, its size and, for an image, its dimensions. The tabs show it as a line such as **Image (PNG, 1,024 × 768, 1.2 MB), not kept**. Media in a tool call's arguments or answer is logged the same way. Inside longer text, such as Markdown or a tool's answer, a `data:` URL gives way to a note like `[kaeso_media: image/png, 1258291 bytes, not_kept]`. A request body that isn't JSON, or is nested more than 128 levels deep, is logged as one file. Base64 counts as a file even when it is wrapped into lines or not quite valid.

Turn on **Keep media** to keep these files with the content: under **Organization settings** › **Logging** for the organization, and in a project's **Settings** for the project. Both must be on, and content logging too. Kaeso then keeps what apps send inline or upload, and the images and speech that models return.

A request keeps at most 10 MiB of media, counted in the order the files appear across the request and its reply. A file that no longer fits shows as **too large to keep**. A streamed image or speech reply is logged the same way as one that arrives whole. Kaeso never keeps the video a video model makes, which the app fetches in a later request, or the audio of a realtime session.

The **Request** and **Reply** tabs show a kept image as a thumbnail that opens larger, play kept audio and video, and offer every file as a download. The console draws or plays only a file whose bytes are a PNG, JPEG, GIF, WebP or AVIF image, or MP3, WAV, Ogg, FLAC, MP4 or WebM audio or video. Anything else, such as an SVG, an HTML page or a PDF, is a download only. Media on the web is shown as a link, and the console never fetches it.

With content logging on, Kaeso logs a transcript's text and the reply of an image or speech request, with its media kept or left out as above.

Content logged before Kaeso left media out keeps the media it was stored with until its content retention ends. To remove it sooner, shorten the **Content** retention or [delete the logs](#delete-logs) of those days.

Kept media counts toward the space under **Storage**, is deleted with the content when its retention ends, and is part of an export with content.

## Check prompt caching

The **Tokens in / out · cached** column ends with the share of each request's input read from the prompt cache, such as `· 0%`. A long prompt that is never cached costs the full input price every time.

Anthropic caches only the parts of a prompt that a request marks with `cache_control`, and Kaeso marks them itself for apps that use OpenAI's formats. A request sent in Anthropic's format without a mark, which read nothing from the cache and wrote nothing to it, shows its share in a warning color. Its **Usage** says **No cache breakpoint**, so a missing mark stands apart from a cache miss. Some Anthropic-compatible providers cache without marks; their requests show no warning once they read or write the cache.

A request's **Usage** also lists **Read from the cache** and, for Anthropic's format, how many **Cache breakpoints** Kaeso sent. The CSV export has that count as `cache_breakpoints`.

In a project with the [response cache](response-cache.md) on, **Usage** also says what the **Response cache** did: answered the request, sent it to the provider, or passed it by. The CSV export has it as `response_cache`.

## Score a request

A request's **Overview** lists its feedback scores under **Feedback**. Each shows its name and value, its comment, and who set it when: the key an app sent it with, or a member or service account. A `true` or `false` score reads **Yes** or **No**. Apps send scores with [`POST /v1/feedback`](../api/model-api.md#feedback-scores). Comments show only with the right **View prompts and outputs**.

1. Open the request and choose **Score request**.
2. Keep the name `score` or enter another.
3. Choose **Yes**, **No** or **Number**, and for a number enter a value from 0 to 1. **Yes** counts as 1 and **No** as 0.
4. Add a comment if you want one, and choose **Save score**.

A score with a name the request already has replaces that score, and the button next to a score removes it. Both need the right **Score requests**, and the audit log records them.

The display options add a **Feedback** column that lists each request's scores. The filter **Feedback** keeps the requests with a score of that name. **Score at least** and **Score at most** keep the requests with a score in that range; with **Feedback** set, only the score of that name counts. Exports hold the scores too: a `feedback` column of `name=score` pairs in CSV, such as `accuracy=0.8, helpful=1`, and a `feedback` list in JSON Lines.

Scores are deleted with their request, by [retention](#retention) and by [deleting logs](#delete-logs).

## Export logs

**Export** downloads the requests that match the current filters:

| Format | Holds |
| --- | --- |
| CSV | Metadata, for spreadsheets. The cost is in `cost_usd`, and in an organization with another currency also in that currency, such as `cost_eur` ([currencies](../concepts/currencies.md)) |
| JSON Lines | Metadata, one request per line |
| JSON Lines with content | Metadata, and the stored requests and replies |

Exporting needs the right **Export logs**, and with content also **View prompts and outputs**.

**Add to dataset** copies the requests that match the filters, up to the newest 1,000, into a [dataset](datasets.md) for evals; the same button in a request's inspector copies that request. It needs the right **Add logged requests to datasets**.

On **Tools**, **Export** downloads the tool calls that match the filters there, in the same three formats; with content, each call carries its stored arguments and result. The file is named `kaeso-tool-calls-…`.

In CSV, Kaeso puts every text value in double quotes. It adds a `'` in front of a value that starts with `=`, `+`, `-`, `@`, a tab or a carriage return. It does the same for a value that holds `;`, `|` or a tab, and after such a separator when one of those characters follows. A spreadsheet then shows the value as text instead of running it as a formula, whichever separator it splits on.

## Retention

Each organization chooses what it keeps, and for how long, under **Organization settings** › **Logging**:

| Setting | Default | What it does |
| --- | --- | --- |
| Log request content | On | Whether request and reply bodies are kept with their log entries |
| Keep media | Off | Whether logged content keeps its images, audio and files, up to 10 MiB a request |
| Metadata retention | 90 days | How long log entries are kept |
| Content retention | 30 days | How long request and reply bodies are kept. Never longer than the metadata |

Shortening a retention deletes older entries at once, after you confirm it, and the entries it keeps then expire by the shorter retention too; lengthening it applies to new ones. The install sets the defaults for new organizations and the longest retention an organization may choose ([instance settings](instance-administration.md#change-install-settings)). Changing these settings, or content logging or kept media for the organization, needs the right **Manage log settings** and a recent sign-in.

A project can turn content logging off for itself in its **Settings**, with the right **Switch content logging**. An app keeps a single request's content out with the header `kaeso-log-content: off` ([model API](../api/model-api.md#keeping-content-out-of-the-log)). It can't turn it on while the organization has it off. The same right switches **Keep media** for the project, which can't be on while the organization keeps none.

## Delete logs

The **Storage** tab, under **Logging**, shows how many entries the organization keeps and the space they take, per project. **Logical size** counts every request's content as it was received; **On disk** counts a long message that a conversation repeats in later requests once, which is how Kaeso stores it, and every request still reads back exactly as it was sent. It and the **Deletions** tab need the right **View log storage**.

1. On the **Deletions** tab, choose **Delete logs**.
2. Choose whole UTC days, and every project or one.
3. Type `delete` to confirm.

Kaeso deletes the logs of those days for good, and keeps the usage and costs. The list shows each deletion as **Queued** or **Done**, and at most 10 deletions wait at a time. It also lists the deletions a shorter retention starts, as **Shorter metadata retention** or **Shorter content retention**. A deletion that failed and waits to run again shows "Retrying:" and the error. Deleting needs the right **Delete logs** and a recent sign-in.

## Next steps

- [Organizations and projects](organizations-and-projects.md): Turn content logging off for a single project.
- [Errors](../api/errors.md): Look up what a failed request returns to the app.
- [Requirements](../self-hosting/requirements.md): Plan the disk space request logs take.

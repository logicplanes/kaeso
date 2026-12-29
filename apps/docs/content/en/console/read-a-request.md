---
title: Read a request
description: Open a logged request to see what it sent and got back, where its time and cost went, and how it used the cache.
order: 7
---

Open a request from a project's **Request logs** to see what the app sent and got back, where the time went and what it cost. Reading content needs the right **View prompts and outputs**.

## Open a request

Choose a request to open it:

| Tab | What it shows |
| --- | --- |
| Overview | The outcome, the route with the reasoning effort the request asked for, who sent it, the timing, the stream and the usage. The model, alias, key and sender open their sheet or route editor when you may open it, and the filter button next to them and the status shows only the requests that share that value, with the request still open |
| Request | What the app sent. **Copy as curl** copies a `curl` command that sends it again, with your key read from `KAESO_API_KEY`; it shows for JSON requests whose content and media were kept whole, not for uploads or ElevenLabs calls |
| Reply | What the app got back |
| Raw | The log entry as the Platform API returns it |

![A request open beside the request log, with its duration, tokens and cost above its timing and route](images/request.webp "An open request: the outcome first, then where the time went and the route it took.")

A router, such as `orcarouter/auto` or `openrouter/auto`, chooses a model for each request. **Model** then shows the router the app asked for, and **Chosen by the router** the model that answered, when the provider names it. When a further model that the request names itself answers, such as one of its `models` list, **Model** shows that one, and **Requested as** the one asked for. **Chosen by the router** also names a model outside the project that OrcaRouter says answered instead. CSV exports have it as `chosen_model`.

**Open in Playground**, at the top of a request sent in the Anthropic Messages, Chat Completions, Responses or Gemini format, tries it again in the [Playground](playground.md). It uses the model that answered and the request's system prompt, temperature, top P, maximum tokens and reasoning settings. The text of its last user message goes into the prompt box.

A prompt you haven't sent yet there is replaced only after you confirm, and a system prompt longer than 8,000 characters is left out with a note. It needs the rights to read request content and to use the Playground. It stays greyed out, with the reason, for a request whose content wasn't logged and for a model you can't use in the Playground.

### Timing

The timing keeps Kaeso's own work apart from the app's and the provider's. **Request upload** is the time the app took to send the request body, from when Kaeso began reading it until all of it had arrived. It grows with the size of the body and the app's connection, not with Kaeso's work.

**Kaeso overhead** is Kaeso's own time before it called the provider, without the upload: checking the key, decoding, translating and checking limits. When an alias's route fell back, it leaves out the time the failed steps waited for their providers, which **Tried first** shows.

For a stream, **Stream processing** is the time Kaeso spent translating the provider's events for the app, without the waits for either side. A time under a millisecond shows in microseconds, such as 180 µs. The CSV export has all three in microseconds, as `request_upload_us`, `overhead_us` and `stream_processing_us`.

### Errors and costs

A failed request shows its error kind, such as **Rate limited**, **Context too long**, **Timeout**, **Client disconnected** or **Client stalled**. Where the provider sent a message, it shows that too. A stream that broke off is logged as a failure, with how far it got.

A media request shows what it sent and made, such as the images, the characters spoken or the length of the audio or video ([media in requests and replies](log-retention.md#media-in-requests-and-replies)). When the model has no price for what a request made, such as a video model without a price per clip, its cost shows as **Unknown**, not $0. When only the price per web search is missing, the entry says so, shows what the tokens cost, such as **At least $0.02**, and leads whoever may set prices to that price. For Anthropic, Google and OpenAI, whose replies can also name a rate Kaeso has no price for, the cost stays **Unknown** and the entry names a web search only as an example. The export's `cost_known` column says the same. A model whose prices are set to 0, such as a free model, costs a known $0.

When a provider bills audio by its length but reports none, Kaeso reads the length from the file's header. The cost then says so, and the export's `cost_basis` is `measured` ([audio](../api/audio.md#costs-and-logs)).

A request Kaeso refused before sending it, or that its provider answered with an error, costs $0, while its log still shows what it asked for. A request that ended early costs what its provider had done by then ([failed streams and disconnects](../concepts/request-flow.md#disconnects)), whether the app left, the provider broke off, a timeout passed or a person stopped the session. So does a reply that a guardrail blocked, and a realtime session costs what it spoke or heard before it ended.

The export's `cost_basis` says what a cost rests on:

- `none`: nothing was billed. That is a request that was refused or answered with an error, a response cache hit, or the start of a job that is billed when it ends.
- `measured`: Kaeso read the length from the file's header.
- `estimated`: Kaeso estimated the tokens, such as after the app went away or the stream broke off.
- `source`: Kaeso has no price that matches. It bills what an observed request's source or a video job's provider said it cost ([videos](../api/videos.md)).
- `reported`: the provider's own usage.

The inspector shows **Not billed** for `none`. Entries logged before Kaeso wrote `none` and `estimated` say `reported`.

The entry's **Cost** is also what the reply told the app: the `cost` in its last usage and, when it wasn't streamed, the `kaeso-cost` header ([cost in replies](../api/replies.md#cost-in-replies)). A cost that leaves out a part without a price is marked there with `cost_partial`.

### Aliases and media

A request to an alias shows the **Alias**. When its route fell back, **Tried first** lists the steps that failed before the model that answered, each with its status and time. It also lists the ones skipped because they had failed moments ago ([alias routes](../concepts/alias-routes.md)). The CSV export has them as `alias` and `fallbacks`.

Each [classify step](../concepts/alias-routes.md#classify) the request passed shows a **Route label**: the label, the decision model, how sure it was and how long the request waited, or why the request took **Else**. **Open the decision request** opens the request the step sent, whose source is **Route** and which links back to the request it labelled. The CSV export has them as `route_labels`, such as `route=complex`, and `routed_for`.

An image request shows **Images**: how many the app sent and the provider made, with the size and quality. The CSV export has them as `media_unit`, `media_input`, `media_output` and `media_detail`. A speech request shows **Speech**, the characters to speak, and a transcription **Audio**, the length of the transcribed audio, each with its format. The CSV's `media_unit` is `character` or `millisecond`.

A rerank request shows **Rerank**, the queries it was billed for; the CSV's `media_unit` is `query`, and `media_input` holds the queries.

A video is logged twice: its start as `videos` or `videos/remix`, and its end as `videos/completed`. The end carries the cost and the starting request's tags, client, alias and model line, so filters by them find it. Both show **Video**, the clips and their length, with the resolution; the CSV's `media_unit` is `video`, and `media_output` holds the milliseconds made. An ElevenLabs image generation is logged twice in the same way: its start as `flows/image` and its end as `flows/image/completed`, which carries the cost.

A try that failed for a moment and was made again says **tried again**, also for a request that names a model.

### Content

The **Request** and **Reply** tabs need the right **View prompts and outputs**. They tell you when that right is missing, when content wasn't logged, or when it has passed its retention. Kaeso never keeps embedding vectors.

For a decision, **Request** lists each question in the order the app asked it, with its instructions and what yes and no, each option or each level means. **Reply** shows each answer under its question, with a probability bar for every option or level and the confidence. It marks a refused question. A reply logged in a format this console can't read yet, for example by a newer gateway, is shown as it was stored.

## Check prompt caching

The **Tokens in / out · cached** column ends with the share of each request's input read from the prompt cache, such as `· 0%`. A long prompt that is never cached costs the full input price every time.

Anthropic caches only the parts of a prompt that a request marks with `cache_control`, and Kaeso marks them itself for apps that use OpenAI's formats. A request sent in Anthropic's format without a mark, which read nothing from the cache and wrote nothing to it, shows its share in a warning color. Its **Usage** says **No cache breakpoint**, so a missing mark stands apart from a cache miss. Some Anthropic-compatible providers cache without marks; their requests show no warning once they read or write the cache.

A request's **Usage** also lists **Read from the cache** and, for Anthropic's format, how many **Cache breakpoints** Kaeso sent. The CSV export has that count as `cache_breakpoints`.

In a project with the [response cache](response-cache.md) on, **Usage** also says what the **Response cache** did: answered the request, sent it to the provider, or passed it by. The CSV export has it as `response_cache`.

## Next steps

- [Request logs](request-logs.md): Find a request, watch the running ones and follow a coding session.
- [Keep, export and delete logs](log-retention.md): Choose what is kept and for how long, export logs and delete them.
- [Errors](../api/errors.md): Look up what a failed request returns to the app.

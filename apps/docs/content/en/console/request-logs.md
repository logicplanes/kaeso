---
title: Request logs
description: Find any request a project served, watch the ones still running, follow a coding session and score replies.
order: 6
---

Find any request a project served, see what it cost and why it failed, and export or delete logs. Kaeso logs every model request: the model, the provider, the status, tokens, cost, timing, the key and who sent it. With content logging on, it also keeps what the app sent and got back, and a request shows up a few seconds after it ends.

> [!NOTE]
> An install can run with request logs off ([choose how to keep request logs](../self-hosting/installation.md#choose-how-to-keep-request-logs)). Its projects have no **Request logs** page, and **Logging** says that logs are off. Usage and costs are counted the same.

## Find a request

Open a project's **Request logs** page. It lists requests newest first, from the last hour, 24 hours, 7 days or 30 days, or a range you choose.

With the right to see usage, a chart above the list shows how many of these requests came when. Choose the number of failed ones to list only those. The chart is hidden for a range over 62 days and while a filter is set that it can't count by.

![The Request logs page of a project, a chart of the requests by day above a table with their time, status, model, duration and tokens](images/request-logs.webp "Request logs: one row per request, newest first.")

- **Add filter** narrows the list by key, member, model, the model or alias name the app sent (also one that no longer exists), provider, alias, app and provider format, endpoint, status, outcome (**Failed** or **Succeeded**), error kind, streaming, source (the API, the Playground, an [eval](evals.md)'s calls as **Eval**, **Observed**, the requests that [sources](../sources/index.md) reported, or **Route**, the decision requests a route's classify step sent), **Reported by** (one source), **Route label** (the label a [classify step](../concepts/alias-routes.md#classify) gave, or **Else**), the [response cache](response-cache.md)'s answer, a duration of at least **Slower than**, and a cost of at least an amount.
  - **Fell back** keeps the requests whose alias route fell back to a later step.
  - Choosing an hour under **Slowest hours** in the overview opens that day's requests at least as slow as the hour's 95th percentile.
  - **Tag** keeps the requests an app tagged with `kaeso-tags` ([Model API](../api/model-api.md)), offering the tags of the requests shown; a tag in a request's **Sent by** section sets it too.
  - **Error message** keeps the requests whose error message contains the text you type, in any case.
  - **Client** keeps the requests from one client app, such as Codex or the OpenAI Python SDK, with those of the period first ([which clients Kaeso names](#see-which-client-sent-a-request)).
  - **Guardrail** keeps the requests a [guardrail](guardrails.md) allowed, blocked or rewrote; the inspector lists each guardrail's verdict under **Guardrails**, and for built-in rules how many values each kind found.
  - Built-in rules with **Mask in the request log** keep the values they find out of the stored request and reply ([built-in rules](guardrails.md#built-in-rules)).
  - **Prompt** keeps the requests filled in from one of the project's [prompts](prompts.md), and **Prompt version** one of its versions; a request's **Route** section names the prompt and version and opens it.
- When nothing matches, the empty list says so, and **Clear filters** removes every filter at once; the time range stays.
- **App format** and **Provider format** narrow it to one route, such as OpenAI Responses to Anthropic Messages. Caching, overhead and errors often differ between routes.
- **Live** adds new requests as they arrive, and shows the ones still running ([watch running requests](#watch-running-requests)). Once you have scrolled down, a button says how many are new.
- The display options choose the columns and the density. Besides the ones shown at first, they offer the request id, user agent, client IP, alias, formats (the app's, and the provider's after an arrow when Kaeso translated), the response cache's answer, the number of fallbacks, the provider's request id and the [feedback scores](#score-a-request). The console remembers the choice; **Reset** brings the first columns back.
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

- Claude Code names its session and subagents in the `x-claude-code-session-id` and `x-claude-code-agent-id` headers of every request. With `CLAUDE_CODE_GATEWAY_HINT_HEADERS` set to `1`, it also names the user prompt and the kind of each request ([set up Claude Code](../coding-agents/claude-code.md)).
- [Sources](../sources/index.md) report the sessions of Claude Code, Codex, Gemini CLI and Grok Build, and the user prompts of all but Codex.
- Codex names its session in `session-id`, each subagent's thread in `thread-id` and the user's turn, the agent's name and the kind of request in `x-codex-turn-metadata`, so its turns show as user prompts.
- OpenCode names its session in `x-opencode-session-id`, and a subagent's session also the one that started it, in `x-opencode-parent-session-id`, so a subagent's requests show as an agent of that session. OpenCode names only the session one level up, so the requests of a subagent's own subagents form a session of their own.
- Any other tool or agent can send `kaeso-session-id`, with `kaeso-prompt-id`, `kaeso-agent-id`, `kaeso-parent-agent-id`, `kaeso-agent-type` and `kaeso-request-class` as it likes. Kaeso never sends these headers on to the provider.
- **Session** keeps one session's requests. It offers the sessions of the requests shown, and a request's **Session** section sets it too. With a session chosen, **User prompt** and **Agent** narrow it further. **Request kind** keeps the main conversation, subagent turns, workflows, compactions or side requests such as titles.
- With a session chosen, a summary above the list names the coding tool that sent it and shows its cost, its requests with how many prompts and agents they came from, its tokens with the share of input read from the cache, and how long it ran, in the time range. **By prompt** lays its user prompts on one time axis in the order they were typed, then the compactions and side requests of no prompt as one thin bar, and **By agent** its main agent with each subagent under the agent that started it, each counting only its own requests. Each row has its requests, tokens, an agent's coding tool where the session has more than one, a bar from its first request to the end of its last, its duration, its share of the cost and its cost, so a long or expensive prompt or subagent stands out. Choosing one lists its requests; choosing it again lists the whole session. **Main agent** and **Without a prompt** list nothing.
- The summary offers **Stop session** to those who may stop sessions ([stop a session](agent-protection.md#stop-a-session)). For a session whose every request a source reports, it says instead that Kaeso sees the session but doesn't carry its requests, so it can't stop it.
- Kaeso keeps the ids as the client sent them. It leaves out a value over 128 characters or with other than printable ASCII, and the request still goes through.

The page reads them from `logs/sessions`, which takes the request log's filters. The usage timeline's `group_by=client_session` splits a project's spend by session ([Platform API](../api/platform-api.md#routes)). The CSV export has the columns `client_session`, `client_prompt`, `client_agent`, `client_parent_agent`, `client_agent_type` and `client_request_class`.

## See which client sent a request

Kaeso names the client behind each request from its user agent, also for requests logged before it knew the client. A request's **Sent by** section shows the client's name and version, with the whole user agent under it to copy.

| Kind | Clients with a name of their own |
| --- | --- |
| Coding tools | Codex in the terminal, an editor and its desktop app, Claude Code, Grok Build (formerly Cursor) and its TUI, GitHub Copilot, OpenCode, Gemini CLI, Antigravity, Qwen Code, Kimi Code CLI, Mistral Vibe, Kilo Code, Roo Code, Cline, Continue, Crush, goose, Zed, Pi, Letta Code and gptme |
| Assistants, automation and gateways | OpenClaw, Hermes Agent, Open WebUI, LobeHub, AnythingLLM, Jan, n8n, LiteLLM, Bifrost and another Kaeso gateway |
| Frameworks | AI SDK, OpenAI Agents SDK, Agent Development Kit, LangChain for Python, JavaScript and Java, Pydantic AI, DSPy, Mastra, Instructor, AutoGen, Semantic Kernel, Microsoft Agent Framework, Spring AI and Fantasy |
| SDKs | OpenAI's and Anthropic's for each language, Google Gen AI, Mistral, Cohere, Ollama and Hugging Face |
| HTTP libraries and tools | curl, Wget, HTTPie, Hurl, Postman, Insomnia, Bruno, Grafana k6, Node.js, Bun, Deno and the common libraries for Python, JavaScript, Go, Java, Ruby and PHP |
| Browsers | Chrome, Safari, Firefox and Edge |

- An app counts before the SDK it is built with, and an SDK before its HTTP library: `Kilo-Code/7.8.32 ai-sdk/provider-utils/4.0.33` is Kilo Code. The version is the one beside that name.
- Any other client shows the name and version its own user agent begins with, such as **MyApp 1.2** for `MyApp/1.2`, in the request, among the running requests and in its session. The **Client** filter and the analytics count these together as **Other client**. Give your own app a user agent like this, and its requests say who sent them.
- **Kaeso** stands for the requests Kaeso sends itself, such as an eval's, and for its own apps.
- A request whose app sent no user agent shows no client; the analytics list it as **No user agent**.
- A request a [source](../sources/index.md) reported gets the same name as one sent through Kaeso.

A user agent is what the app says about itself, and any app can send any text: use [keys](api-keys.md) and members to decide who may do what, never the client.

## See the repository and branch

Kaeso records the repository and branch a coding tool works in with each of its requests, so the log, a session and Analytics show which work the requests were for.

- `kaeso setup` sets up Claude Code and OpenCode 1 to send them, read from the git checkout the tool runs in: Claude Code asks every five minutes, so the branch follows `git checkout`, and OpenCode 1 at most once a minute; OpenCode 2 doesn't load its plugin ([connect coding tools](../cli/setup.md)).
- Codex names the repository in its turn metadata, by its `origin` remote, and no branch.
- Any tool or agent can send them in the `kaeso-repository` and `kaeso-branch` headers, which win over what Codex names. Kaeso never sends them on to the provider.
- Kaeso keeps a repository as the host and path of its remote, such as `git.example.com/acme/shop`, without user name, password, token, port, query or `.git`. Of a local path it keeps only the last folder's name, so no path on a developer's machine is stored. It leaves out a repository with an `@` outside its credentials, where it could hold a token, a branch of more than 200 characters or with a `:`, and either with a line break or characters that hide or reorder text; the request still goes through.
- **Repository** and **Branch** in **Add filter** keep one repository's or branch's requests. A request's **Sent by** section names both, and a session's summary names where it worked.
- In Analytics, **By repository** and **By branch** split a project's usage for periods of up to 62 days, and a row opens its requests.

The usage timeline takes `group_by=repository` and `group_by=branch`, the request log the filters `repository` and `branch`, and the CSV export has the columns `repository` and `branch`.

## Find a tool call

**Tools** at the top of the page lists the calls MCP clients made through the project's MCP portal instead: the tool, whether it was called, failed or was refused, the caller, the client and how long the server took. A refused call says why, such as a tool that is off, waits for review or is beyond the caller's access, or a tool call rate. With content logging on, a call also keeps its arguments and its answer, shown only with the right **View prompts and outputs**.

The tool calls a source reported, such as Claude Code's calls to its own MCP servers, are listed too, with the server name the client gave. The tool calls have the same toolbar: **Add filter** narrows them by key, member, **Reported by**, MCP server, tool, status and error kind, **Live** adds new calls as they arrive, and **Open a tool call by id** finds one call. Switching between **Models** and **Tools** keeps the time range, the filters of both and **Live**.

## Read a request

Choose a request to open it. Its **Overview** shows the outcome, the route, who sent it, the timing and the usage, and **Request** and **Reply** show what the app sent and got back. [Read a request](read-a-request.md) explains every part, from the timing and the cost to media and prompt caching.

## Score a request

A request's **Overview** lists its feedback scores under **Feedback**. Each shows its name and value, its comment, and who set it when: the key an app sent it with, or a member or service account. A `true` or `false` score reads **Yes** or **No**. Apps send scores with [`POST /v1/feedback`](../api/replies.md#feedback-scores). Comments show only with the right **View prompts and outputs**.

1. Open the request and choose **Score request**.
2. Keep the name `score` or enter another.
3. Choose **Yes**, **No** or **Number**, and for a number enter a value from 0 to 1. **Yes** counts as 1 and **No** as 0.
4. Add a comment if you want one, and choose **Save score**.

A score with a name the request already has replaces that score, and the button next to a score removes it. Both need the right **Score requests**, and the audit log records them.

The display options add a **Feedback** column that lists each request's scores. The filter **Feedback** keeps the requests with a score of that name. **Score at least** and **Score at most** keep the requests with a score in that range; with **Feedback** set, only the score of that name counts. Exports hold the scores too: a `feedback` column of `name=score` pairs in CSV, such as `accuracy=0.8, helpful=1`, and a `feedback` list in JSON Lines.

Scores are deleted with their request, by [retention](log-retention.md#retention) and by [deleting logs](log-retention.md#delete-logs).

## Keep, export and delete logs

**Export** downloads the requests that match the current filters, as CSV or JSON Lines; `price_source` and `price_id` say whose price each request cost: KPMR's (`kpmr`), the project's own version (`project`), the provider's reported charge (`provider`) or a source's reported cost (`source`) ([project prices](../concepts/currencies.md#project-prices)). Each organization chooses under **Settings** › your organization › **Logging** whether content and media are kept, and for how long. [Keep, export and delete logs](log-retention.md) covers exports, retention, kept media and deleting logs.

## Next steps

- [Read a request](read-a-request.md): See what a request sent and got back, where its time and cost went, and how it used the cache.
- [Keep, export and delete logs](log-retention.md): Choose what is kept and for how long, export logs and delete them.
- [Errors](../api/errors.md): Look up what a failed request returns to the app.

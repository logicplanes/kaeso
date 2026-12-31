---
title: Limits and budgets
description: Cap the requests, tokens and spending of the organization, a project, a member or a key.
order: 5
---

Cap how many requests and tokens, and how much money, the organization, a project, a member or a single key may use. A request must pass every limit that applies to it: its key's, its owner's, its project's and its organization's.

## Add a limit

1. On a project's **Limits** page, choose **Add limit**.
2. Under **Applies to**, choose the project, a member or service account, or a key.
3. Choose its kind, its amount and period, and what it counts. For a budget, also choose whether it's hard. **More options** sets when it alerts, its window and, for tokens, which tokens it counts. For a limit on some providers or models, the sentence under **Counts requests to** reads the whole limit back, such as "Up to $200.00 a month for requests to Anthropic.", and once the limit can be saved, the dialog shows under the amount what it would have used so far in its window.
4. To give other providers the same kind of limit with amounts of their own, choose **Add another provider** for each. Saving adds one limit per provider.

The page lists every limit with what has been used. **All**, **Project**, **Members** and **Keys** show one level at a time, and **All providers** narrows the list to the limits that count one provider. A member's, service account's or key's limits are also in their sheet.

![The Limits page of a project, listing each limit with who it applies to and a bar of what has been used](images/limits.webp "Limits: every limit of the project with what is used so far.")

Seeing limits needs the right **View limits**, and changing them **Manage limits**.

## Organization limits

An organization's limit counts the requests of every project together, or of the projects you choose, such as $200 a month on Anthropic across all teams.

1. In the organization's settings, open **Limits** and choose **Add limit**.
2. Choose what it limits, what it counts and its amount, as for a project's limit. Its models are a provider's models, such as Claude Opus at Anthropic, whatever each project calls them.
3. Under **Counts requests in**, leave **All projects** to count every project, also those added later, or choose some.

Every limit in a project it counts stays within it: the project's, its members' and its keys'. A higher one is refused, and lowering the organization's limit below one asks you to lower that one first. A project's **Limits** page lists the organization's limits that count it under **Organization**.

Seeing the organization's limits needs **View organization limits**, and changing them **Manage organization limits**. Their alerts go to the organization's owners and admins.

## Group limits

A limit can count one of the organization's [groups](groups.md) instead of the whole organization, such as $50 a month for the contractors, or 20 requests a minute for each of them.

1. In the organization's **Limits**, choose **Add limit**, then under **Applies to** choose **A group** and the group.
2. Leave **Each member on their own** off to count the group's members together, or turn it on so each member has the amount for themselves.
3. Choose what it counts and the projects, as for an organization's limit.

A member's requests count against the limits of every group they are in, beside their project's, their own and their key's; the first one used up refuses. When someone joins or leaves a group, its limits count them from their next request. A group's limit stays within the organization's limits that count its projects. In `kaeso-limits` it reads `group`, or `group_each` for each member's own, such as `"group.spend.month"`. A group's budget alerts the organization's owners and admins; one each member has for themselves sends no alerts. Deleting a group deletes its limits, and the audit log lists them with the deletion. When Kaeso has to count a group's budget again from stored usage, it counts the group's members as they are then.

## Kinds of limits

| Kind | Counts | Period |
| --- | --- | --- |
| Spend budget | The organization's currency, at the prices the project pays ([project prices](../concepts/currencies.md#project-prices)); checked in US dollars at the latest rate ([currencies](../concepts/currencies.md#spend-budgets)) | An hour, a day, a week, a month, in total, the last hours or days, or each agent session |
| Token budget | Tokens: all of them, or only input, output or cached tokens | The same |
| Request budget | Requests that succeed | The same |
| Request rate | Requests | A sliding minute |
| Token rate | Tokens: all of them, or only input, output or cached tokens | A sliding minute |
| Tool call rate | Calls to the project's tools through its MCP portal | A sliding minute |
| Tool call budget | Tool calls the model makes in an agent session's replies | Each agent session |
| Duration | Minutes since an agent session's first request | Each agent session |

A total never resets. A request the [response cache](response-cache.md) answers costs nothing, but counts its request and tokens.

A limit can't be higher than the same limit one level up that counts all of its requests. A key's spend budget stays within its owner's, a member's within the project's, and a project's within the organization's. A key's budget on Claude Opus stays within the project's budget on Anthropic, but not within one on OpenAI.

## Windows

A budget's hours, days, weeks and months are calendar periods in the organization's time zone. It is the instance's until an admin chooses another under **Time zone for limits** in the organization's **General** settings; changing it moves every limit's window. While both zones are the same, a budget's day is the day Overview and Analytics show. Under **More options**, a daily, weekly or monthly budget can start at another hour, a weekly one on another weekday, and a monthly one on another day from 1 to 28, such as Fridays at 09:00 or the 15th of each month.

An hourly or daily budget can also roll: under **More options**, choose **Rolling** and how many of the last hours (up to 720) or days (up to 90) it counts. It counts in whole UTC hours, the current one included, so what an hour used leaves the window once the window has moved past it. A used-up rolling budget says when its oldest use leaves, and its `Retry-After` is the seconds until then.

A new limit, and a counter Kaeso rebuilds, reads what was used from the usage it keeps by the quarter hour for 95 days. A window that reaches back further, or to before the release that keeps usage by the quarter hour, counts the whole days it covers instead.

A window, a start and which tokens a limit counts are set when the limit is added; to change them, remove the limit and add another.

## Agent sessions

A coding agent works in sessions, and a spend, token or request budget with the period **Agent session** counts every session apart: one session that runs away is refused while the others go on, such as "each session may spend at most 5 USD and make 300 tool calls". Two kinds count only per session: a **Tool call budget**, the tool calls the model makes in the session's replies, and a **Duration**, the minutes since the session's first request.

- A session is the id its client sends with each request: Claude Code's `x-claude-code-session-id`, Codex's `session-id`, OpenCode's `x-opencode-session-id`, or `kaeso-session-id` from any other app ([follow a session](request-logs.md#follow-a-session)). Only model requests through the API count; requests without a session id, and those a [source](../sources/index.md) reports, count in no session limit.
- A session belongs to the key and member that sent it: another key or member that names the same id counts apart.
- A session's counters last 7 days after its last request. A key and member start at most 2,000 sessions a UTC day that count on their own; later new sessions that day share one budget.
- A session limit alerts only at the thresholds you give it, none by default, and at most once an hour, whichever session crosses them.
- `kaeso-limits` names a session limit with `session`, such as `"key.spend.session"`, `"project.tool_calls.session"`, or `"project.seconds.session"` for a duration, in seconds.

## What a limit counts

A limit counts every request, or only the requests to the providers and models it names. Under **Counts requests to**, choose any mix of them, such as Anthropic and OpenAI, or Claude Opus and Claude Sonnet, or Anthropic plus `deepseek-flash` at DeepSeek. The sentence under the choice says what the limit counts.

A request counts when its model is named or the provider that serves it is. A provider is a built-in provider or one of the organization's [custom providers](custom-providers.md). The list shows the catalogue's and custom providers, and those with a key if you can see keys; search finds any other, such as ElevenLabs. Naming a provider covers all of its models, so its models leave the choice.

- **Alias routes.** Each step counts against the limits of its own model and provider. When a limit on one provider refuses a step, the route [falls back](../concepts/alias-routes.md) on `limited` to the next step. That step counts against its own provider's limits.
- **Every kind of request.** Chats, embeddings, images, videos, audio, batches and realtime sessions count by the model and provider that serve them. A [source's](../sources/index.md) requests count by the provider it reported.
- **Removed models.** When a model leaves the project, it leaves every limit that names it. A limit that named nothing else goes with it, as does one that named only a deleted custom provider.
- **Archived keys.** When a key is archived, by hand or with its project, its service account or its member, its own limits go with it. The audit log lists each as a removed limit, with what it allowed. Limits set for the project, a member or a service account don't go with a key.
- **Rolling updates.** While gateways of an earlier release still serve, they check a limit that names one model, or no model, as before, and leave a limit that names several models or a provider unchecked.

A tool call rate counts the project's tools, so it names no providers or models.

A token budget or rate counts all of a request's tokens, or under **More options** only its **Input tokens**, its **Output tokens** or its **Cached tokens**, those read from and written to the provider's cache. While a request runs, an output limit holds its output limit, and an input or cache limit what its input may be. A request budget counts the requests that succeed and holds one for each request still running, and a batch's lines while it runs; a video or image generation counts when it starts.

To send requests elsewhere once a limit is used up, have apps call an [alias](../concepts/alias-routes.md) whose later steps use other models: a step a limit refuses falls back on `limited`.

## Hard and soft budgets

A rate always refuses requests above it, and never alerts. A budget is hard while **Refuse requests when used up** is on, as it is for a new limit. A hard budget refuses requests until its period resets. A soft budget lets requests through and only alerts.

Under any spend budget, hard or soft, Kaeso refuses with status 403 a request that uses a feature it can't price, such as a code tool the provider runs ([features a spend budget can't price](../concepts/limits.md#features-a-spend-budget-cant-price)).

Requests that [sources](../sources/index.md) report count toward budgets and alerts like the gateway's own, and a budget shows how much of its use they make up. Kaeso can't refuse them, because they never pass through it, but a hard budget they use up refuses the requests that do.

A budget alerts at up to 10 percentages of its amount, by default at 50, 80 and 100 percent. At each, Kaeso emails the organization's owners and admins and the project's admins. For a key's budget, it also emails the key's owner. Each email names the organization, the project, what the budget applies to, its amount, what was used and when it resets; a hard budget that is used up sends the same facts under **Limit reached**. Anyone can turn the alerts off under **Budget alerts** in their account.

## Change a limit

Editing a limit changes its amount, what it counts and, for a budget, its alerts and whether it's hard. A budget whose providers or models change counts again what its new choice used in the current period. To change its kind, period or window, remove it and add another.

If someone else changed the limit after the page loaded, saving says so and loads the current limit. Make your change again on top of it.

**Copy to…** in the menu of a member's or key's limit makes the same limit for another member, service account or key: you only choose whom, and the kind, amount, period, providers, models and alerts come from the limit you copy. Those that already have a limit of that kind and period for the same providers and models aren't offered, because each may have only one.

**Sort** orders each level by **Level**, the default, or by **Most used**, the fullest limit first and those whose use isn't known last. The page's address keeps the order.

## Agent protection and spikes

[Agent protection](agent-protection.md) brakes a coding agent that loops, keeps failing or stalls, stops a session by hand, and alerts when an organization, project, member or key uses far more in an hour than it usually does.

## Usage spikes

Each quarter hour, Kaeso compares the hour that just ended of every organization, project, member and key with what it usually does in that hour, and the **Usage spikes** notice and the webhook event `usage.spike` tell those who manage the limits there, and the key's owner, when it is far above:

- **The usual hour** is the larger of two medians: the same hour on each of the seven days before, which knows a working day from a night, and the 24 hours before, which knows this week from the ones before, or the same hour a week before, for work that runs on one day a week. One busy day or hour doesn't move a median.
- **A spike** is at least three times the usual and above a floor, by at least the floor: 10 USD of spend, 2 million tokens, 1,000 requests or 100 failed requests in an hour. A project that went from 2 requests to 9 hasn't spiked.
- **One alert per spike.** Spend, tokens and requests rise together and alert once, spend first; failed requests alert apart. While a key or member spikes, its project and organization don't alert for the same rise. A spike that goes on alerts again only after two quiet hours.
- A project or key made less than a day before has no usual yet, so its first busy day is no spike. One made earlier that was quiet all week spikes from nothing.

The notice names how much more than usual, and opens the request log of the last hour, narrowed to the key or member and to failed requests for errors, or the organization's usage for an organization's spike. Spikes read the usage Kaeso keeps by quarter hour anyway; requests pay nothing for them.

## What an app sees

Kaeso answers a refused request with status 429, in the app's own API format, with a message that names the limit. A limit on a provider names the provider, such as "Budget used up: the project's monthly spend budget of 200 USD for Anthropic; it resets at …":

- Over a rate, the message says when to retry, and the `Retry-After` header gives the seconds.
- With a budget used up, the message says when the budget resets, or for a rolling budget when its oldest use leaves the window.
- With a session limit used up, the message names it and says to start a new session, such as "Session limit reached: the project's tool call budget of 300 tool calls per session; start a new session." It has no `Retry-After`: the session can't go on, a new one can.
- Over a tool call rate, an MCP client gets status 429 with `Retry-After` and a JSON-RPC error that says when to retry.

Apps don't have to wait for a 429. Every model API answer carries `kaeso-limits` with how much of each rate and hard budget is left and when it frees up, so a batch job can slow down near a token rate and an agent can stop before a budget runs out, such as `"key.requests.minute";limit=60;remaining=41;reset=17`. An organization's limit reads `org`, such as `"org.spend.month"`. A request budget reads `requests` with its period, such as `"project.requests.day"`, a token limit that counts only some tokens `input_tokens`, `output_tokens` or `cached_tokens`, and a rolling window its length, such as `"key.tokens.24h"` or `"org.spend.7d"`. A limit that names models carries `model`, and one that names providers `provider`. A 429 from Kaeso carries the limit that refused it with `remaining=0`. It is sent only when the key's owner may see the project's limits, and spend only with the right to see costs ([response headers](../api/model-api.md)).

Coding tools that read their provider's limit headers see the same numbers in them: Codex warns at 75, 90 and 95 % of a budget or rate and, from 0.178, shows Kaeso's message when a budget refuses ([rate limit headers](../api/replies.md#rate-limit-headers)).

[How limits work](../concepts/limits.md) explains what a running request holds against a budget, so you can tell when Kaeso refuses one before it starts, and which features a spend budget refuses.

> [!NOTE]
> Kaeso counts limits in Valkey. While Valkey can't be reached, rates and soft budgets let requests through, and hard budgets refuse them with status 503 and `Retry-After: 5`, or 529 in the Anthropic format. The request log shows them as `overloaded`, Kaeso's own refusal, not the provider's error.

## Next steps

- [API keys](api-keys.md): Give each app its own key, so its limits are its own.
- [Request logs](request-logs.md): Find the requests a limit refused.
- [Errors](../api/errors.md): See how a refused request looks in each API format.
- [How limits work](../concepts/limits.md): See what a running request holds and which features a spend budget refuses.

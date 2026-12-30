---
name: kaeso
description: Use when the user asks about their Kaeso AI gateway, such as its organizations, projects, API keys, models, aliases and their routes, provider keys, limits, usage, costs, request logs, running requests, feedback scores, prompts, datasets, evals or audit log, or wants to change any of them.
---

# Working with Kaeso

Kaeso is a self-hosted AI gateway. The `kaeso` MCP server gives you one tool per Platform API operation you are allowed to use, named after its route, such as `get_org_usage` for `GET /orgs/{org}/usage`, and `show_usage_stats`, which draws usage as a view.

If this conversation has no Kaeso tools, tell the user that you can't reach their Kaeso install from here. Don't answer from memory, and don't guess ids, numbers or settings.

## Calling the tools

- Start with `get_me_memberships` to find the user's organizations. Ids look like `org_…` and `proj_…`.
- Every tool takes `agent_model`: the model family you are, such as `claude`, or `unknown` if none in its list fits.
- Your list starts with the core tools. When a tool named here isn't in it, call it with `call_tool` (its `name` and `arguments`), or add its toolset to your list with `enable_toolsets`; `search_tools` finds a tool by words, so look there before you decide Kaeso has no tool for something, and `describe_tools` gives its arguments.
- You act for the user with the rights they gave you. A call that fails with `insufficient_rights` includes an `approve_url`; show it to the user and ask them to open it, then try again.
- Prefer reading before changing. Say what you are about to change, and confirm before anything that deletes, archives or revokes.
- Lists are paged: pass `limit`, and `after` with the `next_cursor` of the previous page.

## Aliases and routes

An alias is a name apps send as `model`; its `route` picks the model that answers. A route is a tree of steps: `model` (with an optional `fallback` and the failures in `fall_back_on` that move on to it), `condition` (rules about headers, the API format, features, input tokens or the caller; `then` and `else`) and `split` (branches by weight, drawn per request, per caller or per value of a header).

- Read the catalogue first (`get_project_models`): a route names models by their `model_…` id.
- Before you save a route, send it with a sample request to `post_project_aliases_trace`. It sends nothing and shows the conditions, the split draws and every model the request would try, in order.
- Saving takes effect at once for every app that sends the alias. To change part of a route, read the alias, change its `route` and send the whole route back with `patch_project_alias`.

## Usage, costs and latency

When the user asks for a statistic to look at, such as how much they spent this week or which model is slowest, call `show_usage_stats` with `metric` (`requests`, `tokens`, `cost`, `latency` or `errors`), `range` (`24h`, `7d` or `30d`) and `group_by` (`model`, `provider` or `key`), and `org` or `project` when there is more than one. Clients that support MCP Apps, such as Claude, show it as an interactive view the user can change themselves; you get a short summary either way, so answer from it instead of repeating the numbers in a table.

For anything else, go from wide to narrow. Each tool has a `get_project_…` twin for one project.

1. `get_org_usage_span` gives the first and last day with usage.
2. `get_org_usage` sums requests, errors, tokens, cost and tool calls by `day`, `week`, `month`, `model`, `provider`, `key`, `member`, `route` or `project`. Its filters (`model`, `provider`, `key`, `member`, `route`, `project`) take a row's `key` as it is, and combine with each other and any grouping: `group_by=day`, `model=openai/gpt-5` and `key=key_…` is the daily usage of one model through one key. `get_org_overview` answers how things are right now and what needs somebody, and `get_org_usage_split` which groups grew or shrank since the period before (`by=project`, `then=model`).
3. `get_org_usage_timeline` reads the request log by `minute` (up to 2 days) or `hour` (up to 62 days), with the same filters plus `failed`. `group_by` (also `error_kind`) gives a bucket per step and group, and `top` keeps the busiest groups. Each bucket has latency percentiles in milliseconds, so it shows when something spiked and which model, key or error drove it.
4. `get_project_logs` lists the single requests behind a bucket: its range as `from` and `to`, then `failed=true` or `min_duration_ms`. There a member is `user` or `service_account`, and `model` is the provider's model id, with `provider` apart.

Days, weeks and months are those of UTC unless you pass `time_zone=instance`: then they are the instance's, as the console and `get_org_overview` count them, so pass it whenever the user speaks of "today" or a date. The answer's `time_zone` says which it was; it is UTC while the instance is still counting its own days. Times and the timeline's buckets are UTC. Costs are USD strings; `null` means you lack the right to see costs, not that nothing was spent. `converted_cost` is the same amount in the organization's `currency`, the one the console shows the user, so quote that. The timeline reaches back only as far as the organization keeps logs; use usage for older periods.

## Running requests, sessions and feedback

- `get_project_logs_running` answers at once with the requests running now: their model, phase, time so far and tokens. Call it again to see what changed; finished requests are in `get_project_logs`.
- `get_project_logs_sessions` sums the requests a client app such as Claude Code tied to a session: one entry per session, or, with `client_session` and `by=prompt` or `by=agent`, one per user prompt or agent of that session, with tokens and cost. The log's `client_session`, `client_prompt` and `client_agent` filters list those requests.
- Apps and members score requests: a number from 0 to 1, or `true` or `false`, under a name such as `helpful`. `get_project_log_feedback` reads a request's scores, and `post_project_log_feedback` sets one, replacing the score of that name. The log's `feedback`, `min_score` and `max_score` filters find scored requests.

## Prompts, datasets and evals

- A project keeps versioned prompts (`get_project_prompts`). Apps name one in a model request with the `kaeso-prompt` header or the Responses `prompt` field, and a request that names no version gets the one labelled `production`.
- To change a prompt, add a version with `post_project_prompt_versions`. Moving `production` with `put_project_prompt_label` changes what every app gets at once, so confirm it with the user first. `get_project_prompt_usage` compares how each version did.
- A dataset holds test requests (`get_project_datasets`); `post_project_dataset_items_from_logs` copies logged requests into one.
- An eval sends every item of a dataset to prompt versions or models and scores each answer. It calls models, which costs money: get the price from `post_project_evals_estimate`, tell the user, and start it with `post_project_evals` only when they agree. Read how it went with `get_project_eval` and each answer with `get_project_eval_results`.

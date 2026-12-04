---
title: Alias routes
description: Send each request that names an alias to the right model, and fall back when one fails.
order: 3
---

An alias holds a route: the steps a request takes when an app sends the alias as `model`. A route can fall back to another model when one fails, branch on what the request asks for, and split traffic between models by weight. It can also choose the model that is cheapest, fastest or least busy right now.

```mermaid
flowchart TD
  accTitle: An alias route
  accDescr: Requests to the alias fast whose x-plan header is paid go to Claude Sonnet, which falls back to GPT-5 when it fails. Every other request is split by caller, 90 percent to Claude Haiku and 10 percent to GPT-5 mini.
  start([fast]) --> plan{x-plan is paid}
  plan -->|Then| sonnet[anthropic/claude-sonnet-5-5]
  sonnet -.->|Fallback| gpt[openai/gpt-5]
  plan -->|Else| split{Split by caller}
  split -->|90%| haiku[anthropic/claude-haiku-4-5]
  split -->|10%| mini[openai/gpt-5-mini]
```

## Steps

A route is a tree of four kinds of steps. A route of one model is the alias as it always was.

| Step | What it does |
| --- | --- |
| Model | Calls a model of the project's catalogue. Its fallback, a step of any kind, takes over when the model fails for a reason the step lists |
| Condition | Takes `then` when its rules hold for the request, otherwise `else`. `all` needs every rule, `any` one of them |
| Split | Sends each request down one of 2 to 8 branches, by weights from 1 to 99 percent that add up to 100 |
| Best | Sends each request down the best of 2 to 8 branches by `cost`, `latency`, `throughput` or `least_busy`, then the next best, then its fallback |

A route has at most 32 steps and is at most 12 steps deep. Every model it names must be in the project's catalogue when you save it.

## Conditions

A condition has 1 to 10 rules. Each rule reads one fact about the request:

| Field | Holds when |
| --- | --- |
| `header` | A request header `equals`, `not_equals` or `contains` a value, or is `present` or `absent`. Names are lowercase, values are compared exactly and have up to 200 characters. A header sent twice holds for `equals` and `contains` when either value does |
| `format` | The app's API format is `in` or `not_in` a list: `openai_chat`, `openai_responses`, `anthropic_messages`, `openai_embeddings`, `gemini`, `gemini_embeddings`, `openai_decisions`, `system_one`, `gemini_decisions` |
| `feature` | The request uses, or doesn't use, `images`, `pdfs`, `tools`, `reasoning`, `structured_output` (a JSON schema) or `streaming` |
| `input_tokens` | The input is `at_least` or `below` a number of tokens, estimated from the request's size at 4 bytes a token |
| `key`, `member`, `service_account` | The API key, the member or the service account that sent the request is `in` or `not_in` a list of up to 100 |

Routes can't read `authorization`, `proxy-authorization`, `cookie`, `x-api-key`, `x-goog-api-key` or `api-key`, since they carry credentials. To route by your own users, send a header such as `x-plan` from your app. A browser app can send it only once the install lists it in `KAESO_CORS_ALLOWED_HEADERS` ([browser apps](../self-hosting/configuration.md#browser-apps)).

## Splits

A split draws a number for each request and takes the branch its weight covers:

- `by: request` draws anew for every request, from its request id.
- `by: caller` keeps each caller on one branch: the API key, or else the member, or else the service account. Use it for A/B tests, so one app sees one model. While the split keeps its place in the route, changing the weights moves only the callers whose draw crosses a new boundary.
- `by: header` keeps each value of the header named in `header` on one branch, such as `x-user-id` with your own user's id, so each of your users sees one model behind one API key. Requests without the header are drawn anew.

## Best

A best step compares its branches by `by` and tries the best one first, then the next best. A branch counts with the number of the first model the request reaches in it.

| `by` | Best branch | Number |
| --- | --- | --- |
| `cost` | The cheapest for this request | The catalogue's prices for the request's input tokens and for the output the route's models wrote lately, at most the request's output limit |
| `latency` | The soonest answer | For a streamed request the time to its first token, for another the time to its whole reply, in milliseconds |
| `throughput` | The most output per second | Output tokens per second: of a stream from its first token, of another request over its whole reply |
| `least_busy` | The fewest requests in flight | The requests the gateway that takes the request is sending to the model now |

`latency`, `throughput` and the output that `cost` counts are averages over about the last ten minutes, in which older requests count less. Kaeso keeps them per organization, provider and model, and shares them between every gateway of an install through Valkey. Each gateway writes what its requests measured twice a second, and its requests share the numbers it read for half a second, so a choice trails another gateway's latest requests by at most a second. Every request to a model that a route of its project compares adds to them, also requests that name the model directly. Each is timed from when Kaeso sent the try that answered, so a step that failed before it doesn't count. Streamed requests and others are measured apart, since they wait for different things.

A branch with fewer than 5 recent requests isn't compared; about 5 percent of requests try it first, so a new model gets measured. At a few requests a minute, a step therefore mostly keeps the route's order. Until one of the route's models has answered, `cost` counts the input alone. Branches with equal numbers, or none, keep the route's order.

`least_busy` counts the requests of each gateway on its own, from every route and from requests that name the model. With several gateways behind a load balancer that spreads requests evenly, each one's count follows the install's.

When a branch fails for a reason the step's `fall_back_on` lists, the request tries the next-best branch, and after the last one the step's `fallback`. A model in a branch tries its own fallback first for the reasons that one lists; a failure it doesn't take still moves on to the next branch. A branch over a [limit or budget](../console/limits-and-budgets.md) of its provider or model fails as `limited` before anything is sent. A branch whose model the key may not use goes last and shows no number. When the measurements can't be read, the step takes its branches in the route's order; a request never fails because of them.

This step sends each request to the model that costs least for it:

```json
{
  "type": "best",
  "by": "cost",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

This one sends requests to the model that answered fastest lately, and to a third model when both fail:

```json
{
  "type": "best",
  "by": "latency",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ],
  "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz3" }
}
```

This one prefers the model that writes faster, such as for long replies:

```json
{
  "type": "best",
  "by": "throughput",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

This one spreads requests over two models by what each is working on:

```json
{
  "type": "best",
  "by": "least_busy",
  "branches": [
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1" } },
    { "step": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" } }
  ]
}
```

## Fallbacks

When a model step fails, Kaeso moves on to its fallback if the step's `fall_back_on` lists the reason. Any other failure, and the last step's failure, goes back to the app as it would without a route.

| Reason | Failures |
| --- | --- |
| `unavailable` | The provider can't be reached, times out, is overloaded or answers 5xx; it refuses the project's provider key or doesn't serve the model; the project has no provider key for it |
| `limited` | The provider's rate limit or quota (429), or a Kaeso [limit or budget](../console/limits-and-budgets.md) that counts the step's model or provider: 429, or 403 for a spend budget that can't price the request. When Kaeso can't check limits at all (503), no step falls back |
| `unsupported` | The model can't take something the request uses, such as images, PDFs, tools or a JSON schema. Kaeso knows this from the catalogue before it sends anything |
| `rejected` | The provider refuses the request itself: 400 or 413, such as a context that is too long or content it filters, or 404 for something the request names, such as a file, while it serves the model |

A step falls back on `unavailable`, `limited` and `unsupported` unless it lists others. Add `rejected` only for a fallback that can take what the first model refused, such as a model with a longer context.

A step's `timeout_seconds`, 1 to 3600, is how long Kaeso waits for the model's first byte, and for a reply that isn't streamed, before the step fails as `unavailable`. Without it, the model's own timeout applies. A request can shorten it for every step it reaches with the header `kaeso-timeout`, in seconds, such as an interactive app that waits 20 seconds at most; a longer value changes nothing ([timeouts](../api/model-api.md#timeouts)).

A step's `retries`, 0 to 3, is how many times Kaeso tries its model again before the step fails or falls back, when the provider couldn't be reached, broke the connection, answered 5xx or was overloaded. Before each try it waits 0.25 to 2 seconds, or the provider's `Retry-After` when that is 5 seconds or less; a longer one ends the tries. A timeout, a rate limit or a refused request is never tried again: the provider may still be working on a request that timed out, and bill it. The tries share the step's timeout, and none starts once the stream has begun. Without `retries`, the project's **Retries** setting applies, 0 unless set, as it does for a request that names a model ([project settings](../console/organizations-and-projects.md#change-project-settings)).

A stream counts as answered once it carries output. One that fails before, such as an account at its plan's limit, falls back like a step that answered with that error. Nothing falls back once the stream has carried output: a stream that breaks off later ends with an error event, as without a route.

### Steps that are skipped

- **A model the key may not use.** Kaeso skips the step without naming it, so a restricted key learns nothing about the route. A request that finds no step it may use gets 404, as for an unknown model.
- **A model that failed moments ago.** When a step fails for a reason that lasts, later requests skip it for a while and go straight to the next step. A provider that refused the project's key or ran out of credit is skipped for 5 minutes, with every model of it. An account whose plan reached its usage limit, such as a ChatGPT account, is skipped with every model of it as long as the provider says, at least 5 minutes and up to a week. When the provider names no time, as OpenAI doesn't for a ChatGPT plan, the account is skipped for 5 minutes, and for three times as long after each further limit in a row, up to 2 hours; an answer from the account starts over at 5 minutes. A model the provider doesn't serve to the key is skipped for 5 minutes. A rate limit lasts as long as its `Retry-After` says, up to 5 minutes. An unreachable or overloaded model, a timeout or a 5xx answer lasts 30 seconds. Kaeso skips a step only when its `fall_back_on` lists the reason and a later step is ready to answer; otherwise it tries the step again. An answer from the model ends the wait. Every gateway of an install shares this through Valkey: a step one gateway saw fail is skipped by all of them, and the first to see it answer releases it for all.
- **A model removed from the catalogue.** Kaeso skips the step. Removing a model deletes the aliases that route only to it; a route that also uses other models keeps it as a step, which the alias's `models` list shows without a `target`. When no other step is left, the request gets 404: ``The alias `fast` has no model left for this request; ask a project admin.`` The alias can still be renamed; to change its route, replace or remove that step first.

## Limits, costs and the cache

- Every step a request tries counts against the limits for its model, request rates included. A step that fails gives back what it held of a budget before the next step asks. A step's retries count once.
- Usage and cost are the answering step's, at its model's prices. Failed steps cost nothing in Kaeso. A provider may still bill a request it worked on before a step timed out.
- The [response cache](../console/response-cache.md) is looked up for each step's model, so a cached reply of any step answers.

## What apps and logs see

- `kaeso-model` and `kaeso-provider` name the step that answered, or the one that failed last.
- `kaeso-route` names every step the request reached, in order, by its path in the route as a trace names it, with its model and status, and its time in milliseconds when it failed: `"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`. A step the key may not use carries `skipped` and no model; a step skipped because it failed moments ago carries `skipped` and its model ([response headers](../api/model-api.md#response-headers)). A step that sent the request more than once, because it tried its model again or tried more than one of the project's keys of its provider ([choose which key a project uses](../console/provider-keys.md#choose-which-key-a-project-uses)), carries `tries` with how many times it sent the request, such as `status=200;tries=2`.
- A best step the request reaches adds its own entry to `kaeso-route`, before the steps it led to, such as `"route";by=latency;branch=1;b0=812;b1=304`. It names what the step compared by, the branch it tried first from 0, and each branch's number. Latency is in milliseconds, throughput in tokens per second, cost in billionths of a US dollar; `explored` marks a branch tried to be measured. A branch the key may not use has no number, and neither has any branch of a `cost` step for a key whose owner may not see the project's costs.
- The [request log](../console/request-logs.md) keeps the alias as the requested model, or the name the app sent when it spelled the alias out (`Opus 5.5` for `opus-5.5`), and lists the steps it tried or skipped first, each with its status, error and time. It also shows what every best step chose, with each branch's number. A try a step made again is listed too, marked as tried again, and doesn't count as a fallback in its filter.
- `/v1/models` lists the alias with the details of its main model: the `then` side of conditions, the heaviest branch of splits and the first branch of best steps. When the key may not use that model, the alias shows the first other model it may use.
- `kaeso_alias_fallbacks_total{provider, reason}` counts the steps that fell back or were skipped ([health and metrics](../self-hosting/monitoring.md)).
- `kaeso_upstream_retries_total{provider, outcome}` counts the requests a step sent again, by whether a try was answered (`answered`) or every try failed (`gave_up`).

## Test a route

A trace sends a request through a route without calling a model or logging anything: it shows each condition with the rules that held, the number each split draws and the branch it takes, and every model the request would try, in order. For each best step it shows the numbers and the order it tries its branches in; its `rankings` hold every best step's numbers, also those the request doesn't reach. The route needn't be saved. In the console, use the alias's **Test** tab ([models and aliases](../console/models-and-aliases.md#test-a-route)); from a script, send the route and the request's facts to the Platform API:

```bash
curl -X POST "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/aliases/trace" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "alias": "alias_01k7a3f8m2xq4v9c5r6t8w0yz3",
    "route": {
      "type": "model",
      "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1",
      "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    },
    "request": {
      "headers": [{ "name": "x-plan", "value": "enterprise" }],
      "format": "openai_chat",
      "input_tokens": 1200
    }
  }'
```

With `alias`, splits by caller and by header draw as they do for that alias's requests. Splits that draw per request use `seed` in place of the request's id, so the same `seed` draws the same branches. Agents get the same trace as a read-only tool ([MCP](../api/mcp.md)).

To send a real request through a route, saved or not, give the [Playground](../console/playground.md)'s request the route as `route`, the alias it edits as `alias` and the headers as `headers`. The request runs as you, is charged and logged with the source `playground`, and its `kaeso-route` header shows each step it tried.

## Set a route

In the console, build the route on the alias's page ([models and aliases](../console/models-and-aliases.md#create-an-alias)). From a script, send it as `route` when you create or change an alias on the [Platform API](../api/platform-api.md). This alias tries Claude Sonnet, and GPT-5 when Sonnet is unavailable or rate limited:

```bash
curl -X PATCH "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/aliases/$ALIAS" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "route": {
      "type": "model",
      "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz1",
      "fall_back_on": ["unavailable", "limited"],
      "fallback": { "type": "model", "model": "model_01k7a3f8m2xq4v9c5r6t8w0yz2" }
    }
  }'
```

Requests take the new route at once. A route Kaeso refuses names the field in the error's `param`, such as `route.fallback.model`; a trace refuses the same routes.

## Next steps

- [Models and aliases](../console/models-and-aliases.md): Add models to the catalogue and give them aliases.
- [Request flow](request-flow.md): See every check a request passes, and which error it gets.
- [Limits and budgets](../console/limits-and-budgets.md): Cap a model, so its requests move on to a fallback.

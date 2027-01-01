---
title: Automate with the Platform API
nav: Automation
description: Set up a project, a model and a key for an app from a script, and read its usage and logs.
order: 15
---

Set up everything an app needs from a script: a project, a provider key, a model and the app's own API key. The requests use a platform key, which acts with the Admin role's rights in the whole organization.

## Before you begin

- A platform key, from **Platform keys** in the organization's settings, in the environment variable `KAESO_PLATFORM_KEY` ([platform keys](../console/api-keys.md#platform-keys)).
- The organization's id, `org_…`, from the console's address.
- An Anthropic API key in `ANTHROPIC_API_KEY`, unless the organization already has one.
- `curl` and `jq`.

Keep the organization's address in a variable, with your organization's id in place of `org_…`:

```bash
ORG_URL=https://kaeso.example.com/platform/v1/orgs/org_…
```

## Create a project

Create the project and keep its id:

```bash
PROJECT=$(curl -s "$ORG_URL/projects" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"name": "Support bot"}' | jq -r .id)
```

`PROJECT` now holds the new project's id, `proj_…`.

## Add a provider key

Add the organization's Anthropic key. Skip this step if the organization already has one.

```bash
curl -s "$ORG_URL/credentials" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d "$(jq -n --arg secret "$ANTHROPIC_API_KEY" \
    '{provider: "anthropic", name: "Production", secret: $secret}')"
```

The first key of a provider becomes its default, which every project uses unless you assign it another. The answer shows only the key's last four characters, and Kaeso never shows the secret again.

## Add a model

Add Claude Haiku to the project's catalogue:

```bash
curl -s "$ORG_URL/projects/$PROJECT/models" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"provider": "anthropic", "model_id": "claude-haiku-4-5"}'
```

Kaeso takes the model's prices, limits and capabilities from [KPMR](../kpmr/index.md), and the answer shows them.

## Create the app's key

Give the app a service account with the Developer role, so its key doesn't depend on a person. Then create a key for it that expires in 90 days:

```bash
ACCOUNT=$(curl -s "$ORG_URL/projects/$PROJECT/service-accounts" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"name": "support-bot", "role": "developer"}' | jq -r .id)

KAESO_API_KEY=$(
  curl -s "$ORG_URL/projects/$PROJECT/service-accounts/$ACCOUNT/keys" \
    -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
    -H "content-type: application/json" \
    -d '{"name": "support-bot", "expires_in_days": 90}' | jq -r .secret
)
```

`KAESO_API_KEY` now holds the app's key, `sk-kso-…`. Kaeso shows a key's secret only once, so store it where the app reads it.

## Call the model

Send a request with the new key, as the app will:

```bash
curl https://kaeso.example.com/v1/messages \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "max_tokens": 1024,
    "messages": [
      {"role": "user", "content": "Write a haiku about gateways."}
    ]
  }'
```

The answer is a Messages reply from Claude. The app's own code sets up its SDK as the [model API](model-api.md) shows.

## Read usage and logs

Read the project's usage by model, and its ten newest requests:

```bash
curl -s "$ORG_URL/projects/$PROJECT/usage?group_by=model" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
curl -s "$ORG_URL/projects/$PROJECT/logs?limit=10" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
```

A request shows in the logs within a few seconds. Usage includes costs when the caller has the right `costs.view`, and takes these query parameters:

- `group_by`: `day` (the default), `week`, `month`, `model`, `provider`, `key`, `member`, `route`, `billed_to` or `source`, and for the organization `project`. A route's key reads `<app format>:<provider format>:<provider>`, such as `openai_responses:anthropic_messages:anthropic`. `billed_to` groups by the provider key that paid, the last one a request was sent with, and its key is `none` for requests no provider was sent; `billed_to=<key>` filters by it like the filters below. `source` tells the gateway's own requests (`gateway`) from those each [source](../concepts/sources.md) reported (its `src_…` id); grouped by `key`, a source's requests are `source:<id>`, and a key filter leaves them out.
- `from` and `to`: days, such as `2026-08-15`. Grouped by day, they are at most 400 days apart.
- `time_zone`: whose days, weeks, months and hours, `UTC` (the default) or `instance` for the instance's time zone, as the console asks. The answer says in `time_zone` which it is: for some minutes after an update to this version or a change of the instance's zone, while the days are being counted, `instance` answers with the days from before. `usage/span` and `usage/split` also name in `time_zone_since` the first day counted in that zone, if there is usage from before.
- `model`, `provider`, `key`, `member`, `route` and `source`: only the usage of one group, written as its grouping's `key`, such as `model=openai/gpt-5` or `key=playground`. Filters combine with each other and with any `group_by`, so `group_by=day&model=openai/gpt-5&key=key_…` is the daily usage of one model through one key. The organization's usage also takes `project`.
- `usage/split` splits a period into its largest groups and compares each with the period before: `by=project` and, for the parts of each group, `then=model`. `step` is `day` (the default, at most 400 days apart), `week` or `month`, both as far back as there is usage, or `hour` (at most 7 of the last 95 days). `top` and `then_top` (1 to 500, by default 7) say how many are listed, `also` names a group to list however small it is, `top_by` by what: `requests` (the default), `tokens`, `errors` or, with the right to see costs, `cost`. Everything else is in `other`, so the groups always add up to `total`, and so do their changes. Each group has a value for every step, now and before, and for the whole period its cost in US dollars (`cost_usd`), its requests without a known price (`unpriced`) and its `media`. By hour, day and week the period before lies whole weeks back, so a Monday stands beside a Monday; by month it is the same days some months earlier. `before_counted` says whether anything was counted then. By `client`, `repository`, `branch`, `alias` and `error_kind` it reads the request log, over at most 90 days, and `times=true` adds the median and the 95th percentile of the answer time to each group.
- `overview`, beside `usage`, answers how things are right now. `today` has the day by quarter of an hour, a usual day (the median of the same weekday in the last four weeks, or of the last seven days while there are fewer than two of those) with what it has used by this time, the hours of each project or, for one project, of each model, and how long answers took in the last hour. `month` has its days, where it will end and its budget. `needs` lists what waits for somebody, the most urgent first: refused provider keys, budgets that run out, models that shut down, new models and changed tools to decide on, MCP servers to sign in to, API keys that expire, webhooks Kaeso turned off and hours with far more failures than usual. A part the caller may not see is `null` or left out, and `needs.missing` names what couldn't be read. `today` is a day of the instance's time zone, which `time_zone` names, from `starts_at` to `ends_at`; the days of `month` are too.
- `usage/span` answers with the first and last day that have usage, so you can read a long period by week or month.
- `usage/timeline` reads the request log by `step=minute` (at most 2 days) or `step=hour` (at most 62 days), from `from` to `to`, times in RFC 3339; without them it reads the last day. With `time_zone=instance` the hours begin when the instance's clocks show a full one, which in India is at half past in UTC. It needs request logs. It takes the same filters and `failed`. With `group_by` it has a bucket per step for each model, provider, key, member, route, error kind (`error_kind`), alias (`alias`, empty for requests that named a model), endpoint (`endpoint`), HTTP status (`status`), response cache result (`response_cache`: `hit`, `miss` or `bypass`, empty where the cache was off), client app (`client`, empty without a user agent), source (`source`) or, for the organization, project, and `top` keeps the 1 to 50 groups with the most requests. Each bucket has the median, 95th percentile and longest time of its requests (`duration_p50_ms`, `duration_p95_ms`, `duration_max_ms`; `null` when none has a known time, such as observed requests whose source sends no timing) and the median and 95th percentile time to the provider's first byte (`ttfb_p50_ms`, `ttfb_p95_ms`), in milliseconds. The alias, endpoint, status and response cache groups exist only here, not in `usage`; to see a bucket's requests, filter the request log by `status` or `response_cache`. A finished video job or image generation adds its cost and tokens to the bucket of its end, but isn't a request of its own there and has no time. `usage` counts them on the day the job started, whose budgets it ran under.

Each usage row has `cache_hit_rate`, the share of its input read from the cache, from 0 to 1. It is `null` for a row without input and for routes of embeddings, which are never cached. By `model`, a row's `name` is the model's name in [KPMR](../kpmr/index.md), such as `Gemini 4 Carbon`, and `null` for a model KPMR doesn't know.

Logs take `ingress_dialect` and `egress_dialect` to select one route, such as `logs?ingress_dialect=openai_responses&egress_dialect=anthropic_messages`, `source_id` for the requests one source reported (tool calls take it too; `key=source:<id>` works as well, as usage names them), and `min_duration_ms` to find slow requests, such as those above a bucket's `duration_p95_ms`. Their export takes the same filters.

Add a log's id to read one request, such as `logs/req_…`. It includes the request's content when the project logs content.

## Rotate the app's key

Replace the app's key before it expires, or at once if it leaked. Rotating creates a new key with the same name, access, models and limits, and keeps the old key working for `grace_hours`: 0, 1, 24 or 168. Look up the key's id, then rotate it with a 24-hour grace period:

```bash
KEY=$(curl -s "$ORG_URL/projects/$PROJECT/keys?service_account=$ACCOUNT" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" | jq -r '.data[0].id')

KEY_URL="$ORG_URL/projects/$PROJECT/service-accounts/$ACCOUNT/keys/$KEY"
KAESO_API_KEY=$(
  curl -s "$KEY_URL/rotate" \
    -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
    -H "content-type: application/json" \
    -d '{"grace_hours": 24, "expires_in_days": 90}' | jq -r .secret
)
```

`KAESO_API_KEY` now holds the new key. Store it where the app reads it within 24 hours; then the old key expires. The new key's `rotated_from` and the old key's `replaced_by` link the two, and request logs and usage keep each key's own id.

## Use a project key instead

An API key with platform access works the same way inside its own project, with its member's or service account's rights. Send it as `Authorization: Bearer sk-kso-…`. It can add models with `models.manage` and read usage and logs with `usage.view` and `logs.metadata.view`.

Creating projects and adding provider keys are organization rights, which a project key never has. A key that belongs to a member can create more keys for that member with `POST orgs/{org}/projects/{project}/keys`, within its own limits: none with Tools it lacks, models it may not use or a later expiry, none at all while limits of its own apply to it, and it rotates no other key. With `limits.manage` or `tools.manage` it changes model lists, Tools lists and limits only so that it never widens its own and leaves nothing looser than itself: no wider list for itself, its member or another key, and no raising, softening or removing a limit that holds it, or one on another member or key while limits of its own hold it. [API keys](../console/api-keys.md) explains how to give a key platform access.

## Use a session instead

Sign in with a password, keep the session cookie in a file, and send `Origin` with every request that changes something:

```bash
JAR=$(mktemp)

curl -s -c "$JAR" https://kaeso.example.com/platform/v1/auth/password \
  -H "Origin: https://kaeso.example.com" \
  -H "content-type: application/json" \
  -d '{
    "email": "owner@example.com",
    "password": "correct horse battery staple"
  }'
```

The requests above then work with `-b "$JAR" -H "Origin: https://kaeso.example.com"` in place of the `Authorization` header. A session acts with your own rights, and creates keys for your own user with `POST orgs/{org}/projects/{project}/keys`.

With two-factor authentication on, `auth/password` answers 202 with a `challenge`. Send it to `POST auth/totp` with `{"challenge": "…", "code": "123456"}`, or with `recovery_code` in place of `code`. Password sign-in works only while it is on for the install, which is the default. On a new install, the first user signs up through the setup link from `kaeso-instance setup-link` ([installation](../self-hosting/installation.md)).

## Next steps

- [Platform API](platform-api.md): Look up every route, the conventions, errors and rights.
- [API keys](../console/api-keys.md): Limit a key to the models and rates an app needs.
- [Limits and budgets](../console/limits-and-budgets.md): Cap a project's requests, tokens and spend.

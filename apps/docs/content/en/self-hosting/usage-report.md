---
title: What Kaeso sends home
description: The anonymous daily usage report, field by field, how an install agrees to it, what is kept and how to turn it off.
order: 19
---

Once a day, the gateway sends `update.kaeso.app` a short anonymous report: which version runs, how it runs and roughly how much it's used. Kaeso's maintainers use it to see which versions are still in use, so they know how long older ones need fixes. It never holds names, addresses or content, and nothing is sent until an instance admin or the configuration agrees to it.

## What the report holds

This is a whole report. The console shows the one your install sends next under **Settings** › **Instance** › **Updates** › **Anonymous usage report**. It carries no identifier: each install sends one report per UTC day, so the reports of a day count the installs, and nothing tells two reports of one install apart from two installs.

```json
{
  "schema": 2,
  "version": "{{version}}",
  "channel": "stable",
  "deploy": "compose",
  "arch": "x86_64",
  "replicas": "1",
  "requests": "1000-9999"
}
```

| Field | Values | What it is |
| --- | --- | --- |
| `schema` | `2` | The report's format. A new field means a new number, and a new notice to instance admins. |
| `version` | Such as `{{version}}` | The Kaeso version the gateway runs. |
| `channel` | `stable`, `prerelease` | The releases the install is offered ([which releases](upgrades.md#which-releases-the-updater-installs)). |
| `deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | How Kaeso runs: `helm` with the Helm chart; a platform, told by a variable it sets in every container; `compose` with the updater set up, as the installer does; `other` for anything else. |
| `arch` | `x86_64`, `aarch64`, `other` | The gateway's CPU architecture. |
| `replicas` | `1`, `2-3`, `4-9`, `10+` | Gateways that ran in the last 15 minutes, as a range ([several gateways](scaling.md)). A gateway that shuts down leaves the count at once. |
| `requests` | `0`, `1-99`, `100-999`, `1000-9999`, `10000-99999`, `100000-999999`, `1000000-9999999`, `10000000+` | Model requests the gateway processed on the previous day (UTC), all organizations together, as a range. Requests that [external sources](../sources/index.md) only report aren't counted. |

For `deploy`, the gateway reads only whether these variables are set, never their values: `K_SERVICE` (Cloud Run), `AWS_EXECUTION_ENV` starting with `AWS_ECS_` (Amazon ECS), `FLY_APP_NAME` (Fly.io), `RENDER` set to `true` (Render), `RAILWAY_SERVICE_ID` (Railway), `CONTAINER_APP_NAME` (Azure Container Apps) and `KUBERNETES_SERVICE_HOST` (other Kubernetes).

## What it never holds

- Any identifier of the install, random or not
- Your domain, public URL, host names or IP addresses
- Names or ids of organizations, projects, users, keys or providers
- Models, prompts, answers, tool calls or any other content
- The exact number of requests, tokens or spend
- The install's time zone, settings or anything about the people who use it

The request carries `User-Agent: kaeso-gateway`, without the version (that's in the report), and nothing else of note: no cookies, no keys. Like every connection, it comes from your server's IP address. `update.kaeso.app` doesn't store it with the report.

## Off until you agree

The report is off on every install, new or upgraded, until someone who runs it agrees:

- **In the console:** an instance admin is asked when they next open the console after a first request went through, once What's new is read. The question shows the exact report and has two answers of the same weight, **Send the report** and **Don't send**. Closing it without an answer sends nothing and asks again next time. The same choice is the **Send the usage report** switch under **Settings** › **Instance** › **Updates** › **Anonymous usage report**.
- **In the configuration,** for installs nobody signs in to: `KAESO_USAGE_REPORT=on` in `.env`, or `usage_report = true` in the TOML file ([configuration](configuration.md#updates)). The configuration decides while it's set, and the console shows its choice without asking.

An answer holds for the report as it is. When a release adds a field, the report gets a new `schema` number, nothing is sent and instance admins are asked again. The instance audit log records every answer with who gave it, when, and for which schema.

The gateway logs one line at start: that the report is off and how to turn it on while nobody has answered, or that it's sent and how to turn it off. It logs one more each time it sends a report.

## When it goes out

- Once per UTC day, at a random time before its last hour, right after a scheduled release check that reached the server, over the same connection. Never while a request is answered.
- The first report goes out at the first release check at least 15 minutes after the gateway started, once an instance admin or the configuration agrees. By then a gateway it replaced, in a restart or an update, is out of the replica count, also one that was stopped without shutting down.
- One attempt a day. A failed report is not tried again until the next day; when the server asks to wait longer, the gateway waits up to a week.
- With [several gateways](scaling.md), one that has run for at least 15 minutes sends it.

## Turn it off

Turning it off is as easy as turning it on, and any of these stops it at once:

- **In the console:** an instance admin turns off **Send the usage report** under **Settings** › **Instance** › **Updates** › **Anonymous usage report**. The instance audit log records the change.
- **In the configuration:** set `KAESO_USAGE_REPORT=off` in `.env`, or `usage_report = false` in the TOML file, then restart the gateway. It overrides the console, and nobody is asked.
- **With update checks off:** `KAESO_UPDATES_CHECK=false` sends neither the check nor the report ([installs without internet access](upgrades.md#installs-without-internet-access)).
- **With a mirror:** when `KAESO_UPDATES_RELEASES_URL` points at your own mirror, the report goes to that mirror's `/v1/reports` instead, and nothing reaches `update.kaeso.app`. With GitHub's API there, no report is sent.

```bash
echo "KAESO_USAGE_REPORT=off" >> .env
docker compose up -d --wait
```

On Kubernetes, set `gateway.env.KAESO_USAGE_REPORT` in the chart's values (`on` or `off`). On a managed platform, add the variable to the gateway's service.

## What update.kaeso.app keeps

The service behind `update.kaeso.app` checks every report against the fields above and refuses anything else. It keeps only counts. It uses the client's IP address only in memory, to limit how many reports one address sends, and never stores it.

| What | For how long |
| --- | --- |
| Per day: how many reports came in (at most one per install), by version and request range, and by channel, `deploy`, `arch` and `replicas`, as counts | 730 days |

The maintainers read these numbers privately. They aren't shared or published, and nothing is combined with other data. Like every request, the report is in the server's access log, with its address, for 14 days. Kaeso's [privacy policy](https://kaeso.app/datenschutz#nutzungsbericht) is the binding description.

## Why ranges, not exact counts

A daily count to the request is unique enough to follow an install from day to day, and how much an install is used is its operator's business. A range answers the question the maintainers have, whether a version still carries real traffic, without either.

## Next steps

- [Feedback from the console](feedback.md): See what people send when they press Send feedback.
- [Upgrades](upgrades.md): Update Kaeso and choose which releases it's offered.
- [Configuration](configuration.md#updates): Set the report and the release check in `.env` or the TOML file.
- [Requirements](requirements.md#network): See every connection an install makes.

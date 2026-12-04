---
title: What Kaeso sends home
description: The anonymous daily usage report, field by field, when it goes out, what is kept and how to turn it off.
order: 8
---

Once a day, the gateway sends `update.kaeso.app` a short anonymous report: which version runs, how it runs and roughly how much it's used. Kaeso's maintainers use it to see which versions are still in use, so they know how long older ones need fixes. It never holds names, addresses or content, and you can turn it off.

## What the report holds

This is a whole report. The console shows the one your install sends next under **Instance** › **Updates** › **Anonymous usage report**.

```json
{
  "schema": 1,
  "install_id": "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f",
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
| `schema` | `1` | The report's format. A new field means a new number, and a new notice to instance admins. |
| `install_id` | 32 hexadecimal characters | 128 random bits, made once and kept in the install's database. It's tied to nothing else in the install, and instance admins replace it at any time. |
| `version` | Such as `{{version}}` | The Kaeso version the gateway runs. |
| `channel` | `stable`, `prerelease` | The releases the install is offered ([which releases](upgrades.md#which-releases-the-updater-installs)). |
| `deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | How Kaeso runs: `helm` with the Helm chart; a platform, told by a variable it sets in every container; `compose` with the updater set up, as the installer does; `other` for anything else. |
| `arch` | `x86_64`, `aarch64`, `other` | The gateway's CPU architecture. |
| `replicas` | `1`, `2-3`, `4-9`, `10+` | Gateways that ran in the last 15 minutes, as a range ([several gateways](scaling.md)). |
| `requests` | `0`, `1-99`, `100-999`, `1000-9999`, `10000-99999`, `100000-999999`, `1000000-9999999`, `10000000+` | Model requests the gateway processed on the previous day (UTC), all organizations together, as a range. Requests that [external sources](../sources/index.md) only report aren't counted. |

For `deploy`, the gateway reads only whether these variables are set, never their values: `K_SERVICE` (Cloud Run), `AWS_EXECUTION_ENV` starting with `AWS_ECS_` (Amazon ECS), `FLY_APP_NAME` (Fly.io), `RENDER` set to `true` (Render), `RAILWAY_SERVICE_ID` (Railway), `CONTAINER_APP_NAME` (Azure Container Apps) and `KUBERNETES_SERVICE_HOST` (other Kubernetes).

## What it never holds

- Your domain, public URL, host names or IP addresses
- Names or ids of organizations, projects, users, keys or providers
- Models, prompts, answers, tool calls or any other content
- The exact number of requests, tokens or spend
- The install's time zone, settings or anything about the people who use it

The request carries the gateway's `User-Agent` (`kaeso-gateway/<version>`) and nothing else of note: no cookies, no keys. Like every connection, it comes from your server's IP address. `update.kaeso.app` doesn't store it with the report.

## When it goes out

- Once every 24 hours plus up to an hour at random, right after a scheduled release check that reached the server, over the same connection. Never while a request is answered.
- The first report waits a week after the install first runs a release that sends it, after an upgrade as after a new install, so you can read the notice and turn it off first. When an instance admin answers the notice in the console and keeps it on, it starts at once.
- One attempt a day. A failed report is not tried again until the next day; when the server asks to wait longer, the gateway waits up to a week.
- With [several gateways](scaling.md), one of them sends it.

The gateway logs one line at start while the report is on, and one each time it sends a report.

## Turn it off

Any of these stops the report:

- **In the console:** an instance admin turns off **Send the usage report** under **Instance** › **Updates** › **Anonymous usage report**. The instance audit log records the change.
- **In the configuration:** set `KAESO_USAGE_REPORT=off` in `.env`, or `usage_report = false` in the TOML file ([configuration](configuration.md#updates)), then restart the gateway. It overrides the console.
- **With update checks off:** `KAESO_UPDATES_CHECK=false` sends neither the check nor the report ([installs without internet access](upgrades.md#installs-without-internet-access)).
- **With a mirror:** when `KAESO_UPDATES_RELEASES_URL` points at your own mirror, the report goes to that mirror's `/v1/reports` instead, and nothing reaches `update.kaeso.app`. With GitHub's API there, no report is sent.

```bash
echo "KAESO_USAGE_REPORT=off" >> .env
docker compose up -d --wait
```

On Kubernetes, set `gateway.env.KAESO_USAGE_REPORT=off` in the chart's values. On a managed platform, add the variable to the gateway's service.

**New install id** in the same place replaces the id. Reports after that can't be linked to earlier ones.

## What update.kaeso.app keeps

The service behind `update.kaeso.app` checks every report against the fields above and refuses anything else. It never reads the client's IP address for a report.

| What | For how long |
| --- | --- |
| Per install: a keyed hash of `install_id`, the first and last day it reported, and its last report's fields | 90 days after its last report |
| Per day: how many installs reported, by version and request range, and by channel, `deploy`, `arch` and `replicas`, as counts | 730 days |

The maintainers read these numbers privately. They aren't shared or published, and nothing is combined with other data. Like every request, the report is in the server's access log, with its address, for 14 days. Kaeso's [privacy policy](https://kaeso.app/datenschutz#nutzungsbericht) is the binding description.

## Why ranges, not exact counts

A daily count to the request is unique enough to follow an install from day to day, even through a new install id, and how much an install is used is its operator's business. A range answers the question the maintainers have, whether a version still carries real traffic, without either.

## Next steps

- [Feedback from the console](feedback.md): See what people send when they press Send feedback.
- [Upgrades](upgrades.md): Update Kaeso and choose which releases it's offered.
- [Configuration](configuration.md#updates): Set the report and the release check in `.env` or the TOML file.
- [Requirements](requirements.md#network): See every connection an install makes.

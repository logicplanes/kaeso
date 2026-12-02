---
title: Render
description: Deploy Kaeso on Render from the blueprint, with Render Postgres and Key Value.
order: 1
---

`render.yaml` at the root of the repository is a [Render Blueprint](https://render.com/docs/infrastructure-as-code). It creates a public edge, a private gateway and console, a Postgres instance and a Key Value instance, all pinned to one release.

## What the blueprint creates

| Service | Type | Image | Plan |
| --- | --- | --- | --- |
| `kaeso-edge` | Web service | The console image, running `kaeso-edge` | 0.5 CPU, 512 MB |
| `kaeso-gateway` | Private service | The gateway image | 2 CPU, 4 GB |
| `kaeso-console` | Private service | The console image | 0.5 CPU, 512 MB |
| `kaeso-valkey` | Key Value | Render's, with `noeviction` | 256 MB |
| `kaeso-postgres` | Postgres | Render's, version 18 | 1 CPU, 2 GB |

Only the edge is public. Render's private network carries requests from the edge to the gateway and the console, and from the gateway to Postgres and Key Value, whose `ipAllowList` is empty. Every service has `autoDeployTrigger: off`, so Render never redeploys on a commit. Change a plan or the region in the blueprint before you create it; Render keeps them from then on.

## Deploy

1. Generate a master key, and keep it in a password manager:

   ```bash
   docker run --rm --log-driver none \
     ghcr.io/logicplanes/kaeso-gateway:{{version}} master-key generate
   ```

2. In Render, create a **Blueprint** from the repository `logicplanes/kaeso`, branch `prod`, which holds the latest release; [Deploy to Render](https://render.com/deploy?repo=https://github.com/logicplanes/kaeso/tree/prod) opens that form with the repository and branch filled in. Render shows the values the blueprint asks for:

   | Value | What to enter |
   | --- | --- |
   | `KAESO_PUBLIC_URL` | `https://` and the edge's address, such as `https://kaeso-edge.onrender.com`, or your domain once it is set up |
   | `KAESO_MASTER_KEYS` | The key from step 1 |
   | `KAESO_SETUP_EMAIL` | Your address; the gateway emails the setup link there |
   | `KAESO_SMTP_HOST`, `KAESO_SMTP_USER`, `KAESO_SMTP_PASSWORD`, `KAESO_SMTP_FROM` | Your SMTP server ([email](../email.md)) |
   | `KAESO_CLICKHOUSE_URL` | A ClickHouse HTTP URL with user and password for request logs, or empty to keep them off |

3. Wait until every service is live. The gateway emails the one-time setup link to `KAESO_SETUP_EMAIL`; open it to create the first user ([the first start](../how-it-works.md#the-first-start)).
4. For your own domain, add it to `kaeso-edge` under **Settings**, point its DNS record where Render says, set `KAESO_PUBLIC_URL` on `kaeso-gateway` to `https://` and the domain, and redeploy the gateway.

The gateway listens on port 8080 and keeps its metrics on its loopback address, since Render takes the one port a private service binds on every interface as its port. Public traffic reaches Cloudflare before Render. The edge reads `CF-Connecting-IP`, which Cloudflare overwrites, rather than the caller-controlled `X-Forwarded-For`; the gateway trusts only the edge.

## Update and roll back

A release changes the image tags in `render.yaml`. On the blueprint's page, **Manual sync** redeploys the services on the new release; the gateway migrates the databases at start, forward only ([upgrades](../upgrades.md)). To roll back, use **Rollback** on each service to its previous deploy; a release whose migrations the earlier version can't run stays, as on any install.

## What this is based on

The blueprint's shape, the service types, the plan names, `fromService` and `fromDatabase` references and `ipAllowList` follow Render's blueprint specification, read on 2026-11-06. On 2026-11-07 the blueprint was created from an empty Render project in Frankfurt. It created all five resources, the setup email arrived, the health and readiness checks passed, and a streamed completion reached the console's request log. The live test also showed that Render appends to the caller's `X-Forwarded-For`; the edge now reads Cloudflare's overwritten `CF-Connecting-IP` instead. That correction passes the local edge integration test and the Render configuration check, but it has not been retested on a live Render deployment ([what was validated](index.md#what-was-validated)).

## Next steps

- [Configuration](../configuration.md): Every setting the gateway reads, and what each one does.
- [Backups and master keys](../backups.md): Back up Postgres on Render and keep the master key outside it.
- [Health and metrics](../monitoring.md): The health checks the edge and the gateway answer.

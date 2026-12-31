---
title: Several gateways
description: Run more than one gateway behind Caddy or a load balancer, and know what they share.
order: 16
---

One gateway serves thousands of connections. When one isn't enough, or one must keep serving while another restarts, run several. They share everything a request depends on, so any gateway can answer any request.

## What gateways share

Every gateway of an install reads the same PostgreSQL, Valkey and ClickHouse, and keeps nothing a request needs to itself:

- **PostgreSQL.** Users, sessions, organizations, projects, keys, catalogues, limits, usage and audit logs; a session signed in on one gateway is valid on every other.
- **Valkey.** Rate, token and budget counters, so a limit holds across all gateways; the [response cache](../console/response-cache.md); reasoning continuity; the shared caches of keys, catalogues and settings, with invalidations every gateway receives within a second; which [alias route](../concepts/alias-routes.md#steps-that-are-skipped) steps just failed, so one gateway's failed call spares the others; the measurements [best steps](../concepts/alias-routes.md#best) compare by. When Valkey loses its data, the gateway that rebuilds a budget's counter first has the others write what they used in the last 10 seconds. It waits up to a second for them. When one doesn't answer or runs an older release, its last seconds are missing at first, and Kaeso raises the counter once, 15 seconds later.
- **PostgreSQL locks.** Background jobs: the KPMR sync, update checks, notifications and cleanups run on one gateway at a time, never once per gateway.
- **PostgreSQL leases.** [Eval](../console/evals.md) calls: the gateway sending one holds it for a minute and renews that while the call runs; when the lease runs out, because that gateway stopped, another sends the call.

Each gateway keeps to itself only what belongs to its process: the request log rows it writes every second, the usage it records every 10 seconds, the best steps' measurements it writes twice a second, its memory budget for translating streams, and its metrics. Each journals the usage it hasn't written yet in a folder of its own in the [usage spool](configuration.md#usage-spool), which the Compose package's gateways share; a gateway that starts writes what stopped or killed ones left there. It also counts the requests it is sending to each model, which `least_busy` best steps compare. Scrape every gateway's `/metrics`; the counters add up ([health and metrics](monitoring.md#metrics)).

> [!IMPORTANT]
> Keep the gateways' clocks in sync, such as with NTP, to well within a minute. A gateway reads another's eval leases by its own clock, so one whose clock runs a minute ahead sends calls that another gateway is still sending.

## When PostgreSQL fails over

Point `KAESO_POSTGRES_URL` at an address that follows the primary, such as a managed database's writer endpoint or a name your failover tool moves. Each gateway then finds the new primary by itself: it replaces connections to a server that stopped answering or takes no writes. Requests that need PostgreSQL get a 503 until the address reaches the new primary.

The gateway checks a pooled PostgreSQL connection before each use, for at most 2 seconds. One that doesn't answer, as after a failover that left the old server's connections hanging, is closed together with every connection opened before it, and the request gets a new connection: it waits those 2 seconds once instead of failing. Connections are replaced after 30 minutes, so a gateway reaches a server's new address. When the connection breaks while a request reads who is signed in or what they may do in an organization, the gateway reads once more on another connection; it never sends a write twice, since PostgreSQL may have carried it out before the answer was lost.

After a failover, the old primary may come back as a standby that answers but takes no writes. The gateway keeps no new connection to a server whose `transaction_read_only` is `on`: a request waits up to 5 seconds for one that takes writes, then gets a 503. The first write PostgreSQL refuses as read-only gets a 503 too. Once a write is refused or a new connection finds the server read-only, the gateway replaces every connection opened before, so the next writes reach the new primary as soon as its address does.

Also set `KAESO_POSTGRES_TCP_KEEPALIVE=10s` and `KAESO_POSTGRES_TCP_USER_TIMEOUT=30s`. Without them, a statement that was running when the old primary's host or network vanished waits for good, since nothing more comes back, not even an error. With them, TCP ends the connection after 30 seconds, and the request gets a 503.

They are off by default because they cost every statement. The gateway then opens each PostgreSQL connection itself and hands it to its database library through a socket in memory. With PostgreSQL on the same host, that measured about 75 to 160 microseconds more a round trip, and half the statements a second under load. A model request rarely reaches PostgreSQL, so the console and background jobs pay most of it. Behind PgBouncer or another proxy, the timeouts see only the proxy, so they end a connection only when the proxy itself vanishes. Both apply on Linux, where Kaeso's images run; a gateway built for macOS or Windows ignores them.

## In the Compose package

Set the number of gateways in `.env` and apply it:

```bash
echo GATEWAY_REPLICAS=2 >> .env
docker compose up -d --wait
```

Compose starts `gateway-1`, `gateway-2` and so on, each with its own memory and process limits ([container limits](configuration.md#container-limits)). Caddy resolves `gateway` through Docker's DNS every second, sends each request to the gateway with the fewest open connections, and sends nothing to a gateway for a second after it failed. `docker compose exec gateway` reaches the first one, which is enough for `kaeso-instance setup-link` and the other commands.

The updater handles every replica. When old and new gateways [can run side by side](upgrades.md#the-updater), it starts the new ones beside the old ones, which hand over once the new ones serve. Otherwise it stops all of them, then starts the new ones one by one and waits for each to be healthy, so no old gateway runs against a database the new one is migrating ([the updater](upgrades.md#the-updater)).

## What it brings

Measured on 2026-11-07 with Docker 29.5 on an Apple M-series Mac, each gateway limited to one CPU, Caddy in front, the mock provider behind, and 64 connections sending chat completions for 20 seconds: non-streamed in three runs (the middle one), streamed in two (the lower one):

| Gateways | Requests per second | Median | 99th percentile | Streams per second | Stream median |
| --- | --- | --- | --- | --- | --- |
| 1 | 7,951 | 7.7 ms | 16.6 ms | 2,614 | 23.9 ms |
| 2 | 11,910 | 5.1 ms | 11.2 ms | 4,561 | 13.8 ms |
| 3 | 16,143 | 3.6 ms | 9.5 ms | 7,355 | 8.3 ms |

Three gateways serve twice the completions of one at half the latency, and 2.8 times the streams, whose translation costs CPU on every event. Completions gain less than the number of gateways because Caddy, the mock provider and the load generator shared the same machine; on separate hosts, or with a CPU each, the gain stays close to it. Long streams that wait on a real provider gain capacity as well: each gateway holds its own `KAESO_SERVER_MAX_CONNECTIONS` ([configuration](configuration.md#settings)).

A gateway that stops or restarts hardly ever costs a request while another serves: when Caddy can't connect to it, it sends the request to another gateway and leaves the first one out for a second. A gateway that is told to stop also answers the requests that have already reached it; only one that arrives in the very moment it closes can fail. When one crashes, the answers it is giving break off. Caddy doesn't send a model request again then, because the provider may already have charged for it.

## On a managed platform

The [platform templates](platforms/index.md) take the number of gateways as `GatewayCount` on AWS and `gateway_min_instances` on Google Cloud and `instance_count` on DigitalOcean; Render and Railway scale a service from their dashboards. The load balancer in front needs nothing sticky, because nothing a request depends on is kept on one gateway.

On Kubernetes, the [Helm chart](platforms/kubernetes.md#scale) takes `gateway.replicaCount`, or scales the gateways on CPU with a HorizontalPodAutoscaler, and keeps one serving through rollouts and node drains.

## Next steps

- [Configuration](configuration.md): `GATEWAY_REPLICAS` and the limits each gateway gets.
- [Health and metrics](monitoring.md): Scrape every gateway and read the counters that add up.
- [Upgrades](upgrades.md): How the updater replaces every replica.

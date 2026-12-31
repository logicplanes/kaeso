---
title: Configuration
description: Every setting of a Kaeso install, where it goes and how the gateway reads it.
order: 6
---

Change how your install runs, from the address it listens on to how it sends email. An install keeps its settings next to `compose.yaml`. The variables in [the first table](#settings-in-env) go in `.env`; every other gateway setting goes in `compose.override.yaml`:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_STREAMS_KEEPALIVE_INTERVAL: 10s
```

Apply a change with `docker compose up -d --wait`. A gateway setting written only in `.env` never reaches the gateway, because Compose passes on only the variables of the first table.

## Settings in .env

`compose.yaml` reads these variables from `.env` and derives the gateway's database URLs, master key file and public URL from them.

| Variable | Required | Sets |
| --- | --- | --- |
| `KAESO_DOMAIN` | yes | The domain Caddy serves and gets a certificate for. The public URL is `https://` and the domain. |
| `POSTGRES_PASSWORD` | yes | The password of PostgreSQL's `kaeso` user, which the gateway signs in as. |
| `POSTGRES_SUPERUSER_PASSWORD` | yes | The password of PostgreSQL's superuser `postgres`. Kaeso never uses it. |
| `CLICKHOUSE_PASSWORD` | yes | The password of ClickHouse's `kaeso` user. Compose checks it even while the bundled ClickHouse is off. |
| `KAESO_CLICKHOUSE_URL` | no | Your own ClickHouse's URL, or empty to turn request logs off ([choose how to keep request logs](installation.md#choose-how-to-keep-request-logs)). |
| `VALKEY_PASSWORD` | yes | The password Valkey requires on every connection. |
| `KAESO_PUBLIC_URL` | no | The public URL, when it isn't `https://` and the domain, such as behind your own proxy. |
| `KAESO_API_URL`, `KAESO_PUBLIC_URL_SERVES_API` | no | The model API's address when it has a hostname of its own, and `false` to serve it only there ([separate hostname](domains-and-tls.md#separate-hostname-for-the-model-api)). |
| `KAESO_SMTP_HOST`, `KAESO_SMTP_PORT`, `KAESO_SMTP_TLS`, `KAESO_SMTP_USER`, `KAESO_SMTP_PASSWORD`, `KAESO_SMTP_FROM` | `KAESO_SMTP_HOST`, unless emails are only logged | How the gateway sends email ([email](#email)). |
| `KAESO_MAIL_TRANSPORT` | no | `log` to only log emails instead of sending them. |
| `KAESO_UPDATER_TOKEN`, `COMPOSE_PROFILES` | no | The token the gateway and the updater share, and `updater` to start the updater ([the updater](upgrades.md#the-updater)). |
| `KAESO_DIR` | with the updater | The install's folder, the only folder the updater's Docker proxy and filter allow bind mounts from. |
| `DOCKER_SOCKET` | no | The path of Docker's socket for the updater, when it isn't `/var/run/docker.sock`. |
| `KAESO_SEARCH_ENGINES` | no | `true` to let search engines and AI crawlers index the sign-in page; `false`, the default, keeps the whole install out of them. Compose passes it to the gateway and the console ([search engines](#search-engines)). |
| `KAESO_TRUSTED_PROXIES` | no | The networks of proxies whose `X-Forwarded-For` the gateway believes, `127.0.0.0/8,::1/128` and `EDGE_SUBNET` by default. Set it to your own proxy's address ([your own reverse proxy](domains-and-tls.md#use-your-own-reverse-proxy)). |
| `EDGE_SUBNET` | no | The subnet of the `edge` network, `172.30.83.0/24` by default, whose `X-Forwarded-For` the gateway believes, and the only range the updater's Docker filter lets a new network take. Change it when the server already uses that range. |
| `GATEWAY_REPLICAS` | no | How many gateways run, `1` by default; Caddy spreads requests over them ([several gateways](scaling.md)). |
| `CADDY_MEMORY`, `GATEWAY_MEMORY`, … and `CADDY_PIDS`, `GATEWAY_PIDS`, …, `VALKEY_MAXMEMORY` | no | The services' memory and process limits, and the memory Valkey keeps its data in ([container limits](#container-limits)). |

Use only letters and digits in the passwords, as `openssl rand -hex` writes them, because they go into connection URLs. PostgreSQL keeps the passwords it had when its volume was created, so changing `POSTGRES_PASSWORD` later locks the gateway out. ClickHouse and Valkey take their password from `.env` at every start.

## Container limits

Every service in `compose.yaml` has a memory limit and a process limit. The defaults suit the [minimum server](requirements.md#server); raise one in `.env` when a service needs more:

| Service | Memory | Processes |
| --- | --- | --- |
| `caddy` | `CADDY_MEMORY`, `512m` | `CADDY_PIDS`, `256` |
| `gateway` | `GATEWAY_MEMORY`, `2g` | `GATEWAY_PIDS`, `1024` |
| `console` | `CONSOLE_MEMORY`, `256m` | `CONSOLE_PIDS`, `128` |
| `postgres` | `POSTGRES_MEMORY`, `2g` | `POSTGRES_PIDS`, `512` |
| `clickhouse` | `CLICKHOUSE_MEMORY`, `4g` | `CLICKHOUSE_PIDS`, `4096` |
| `valkey` | `VALKEY_MEMORY`, `1g` | `VALKEY_PIDS`, `128` |
| `updater` | `UPDATER_MEMORY`, `256m` | `UPDATER_PIDS`, `128` |
| `docker-proxy` | `DOCKER_PROXY_MEMORY`, `128m` | `DOCKER_PROXY_PIDS`, `64` |
| `docker-filter` | `DOCKER_FILTER_MEMORY`, `64m` | `DOCKER_FILTER_PIDS`, `64` |

Memory takes Docker's units, such as `768m` or `3g`. Docker stops and restarts a service that reaches its memory limit. ClickHouse sizes its own memory use to the limit. PostgreSQL gives a quarter of its limit to shared buffers and plans with three quarters as cache.

Valkey keeps its data within `VALKEY_MAXMEMORY`, `512mb` by default, which stays below `VALKEY_MEMORY` so Valkey is never stopped for memory. It never evicts a key to make room, so a rate or budget counter is never dropped without notice.

When Valkey is full, it refuses new keys. Until there is room again, the gateway serves from PostgreSQL instead of its cache. It lets requests under rate limits and soft budgets through, and answers `503` under hard budgets. Most of Valkey's memory holds [reasoning continuity](#reasoning-continuity), which `continuity.reasoning_ttl` bounds.

Docker rotates each service's log at 10 MB and keeps five files.

## How the gateway reads settings

- **Environment variables.** Each setting has one, such as `KAESO_LOG_LEVEL`. An empty variable counts as unset.
- **A TOML file.** `KAESO_CONFIG=/etc/kaeso/kaeso.toml` reads settings from a file, with the TOML keys below; an empty `KAESO_CONFIG` reads none. An environment variable wins over the file, and a key that isn't a setting is an error. [`kaeso.example.toml`](https://github.com/logicplanes/kaeso/releases/latest/download/kaeso.example.toml) sets every setting but the secrets.
- **Secrets from files.** Every secret can instead come from the file named in `<VARIABLE>_FILE`, such as `KAESO_MASTER_KEYS_FILE=/run/secrets/master_keys`. A trailing newline is ignored, and setting both is an error.
- **Checked at startup.** The gateway doesn't start when a setting is missing or invalid. Its message names the setting and never prints a secret. `kaeso-instance config check` runs the same checks without starting it ([the gateway keeps restarting](troubleshooting.md#the-gateway-keeps-restarting)). A `KAESO_` variable that names no setting is ignored, with a warning in the log.

| Type | Values |
| --- | --- |
| text | Text, URLs, addresses (`0.0.0.0:8080`), durations of whole numbers with units (`250ms`, `10s`, `5m`, `24h`, `2d`, or `1h 30m` combined), sizes (`32MiB`, `1MB`, or a number of bytes) and the listed choices |
| bool | `true` or `false`; also `1` and `0`, `yes` and `no`, `on` and `off` |
| integer | A whole number, zero or more |

## Settings

Every gateway setting, grouped by what it controls. Each entry is named by its environment variable, and the line under it gives the TOML key, the type and the default.

### Listening

#### `KAESO_LISTEN`

`listen` · text · default `0.0.0.0:8080`

Address of the model API, the Platform API and the health checks.

#### `KAESO_METRICS_LISTEN`

`metrics_listen` · text · default `127.0.0.1:9100`

Address of the Prometheus metrics. Never route it publicly. The gateway image sets `0.0.0.0:9100`, so a port published from the container reaches it; [health and metrics](monitoring.md#metrics) shows how.

#### `KAESO_PUBLIC_URL`

`public_url` · text · required

The address people and apps use, such as `https://kaeso.example.com`, without a path. It must be `https`, except `http` on a loopback address for development.

#### `KAESO_API_URL`

`api_url` · text

The address apps use for the model API when it has a hostname of its own, such as `https://llm.example.com`; that hostname then serves only `/v1`, `/v1beta` and `/v2`. The rules are those of `KAESO_PUBLIC_URL`, and the hostname must be another one: a different port isn't enough. The public URL itself counts as unset ([separate hostname](domains-and-tls.md#separate-hostname-for-the-model-api)).

#### `KAESO_PUBLIC_URL_SERVES_API`

`public_url_serves_api` · bool · default `true`

Whether the public URL keeps serving the model API beside `KAESO_API_URL`. Off, requests there get status 421 with the address to use, in the format of the API they call. Without a `KAESO_API_URL`, the gateway doesn't start with it off.

#### `KAESO_TRUSTED_PROXIES`

`trusted_proxies` · text · default `127.0.0.0/8,::1/128`

Comma-separated networks of proxies whose `X-Forwarded-For` the gateway believes. `trusted_proxies = ""` in the TOML file trusts none; an empty variable keeps the default.

#### `KAESO_SHUTDOWN_GRACE`

`shutdown_grace` · text · default `30s`

How long requests and streams in flight may run after a shutdown signal. Those still open then end with 503 and are charged and logged. Compose gives the gateway 75 seconds to stop; when you raise this, raise the `gateway` service's `stop_grace_period` in `compose.override.yaml` by as much. On a platform of your own, give it at least 45 seconds more than this: a gateway that is killed earlier can't record what the requests it cut off cost. A gateway that gets the signal while it starts finishes the PostgreSQL migrations it is running and exits.

Realtime sessions have the same time. When another gateway already serves in its place, `SIGUSR1` instead of `SIGTERM` tells a gateway to hand over: it takes no new requests either, but open requests, streams and sessions have 10 minutes, or this setting when it is longer. A `SIGTERM` after that starts the usual time.

#### `KAESO_SERVER_HEADER_READ_TIMEOUT`

`server.header_read_timeout` · text · default `30s`

How long a client may take to send the headers of its first request on a connection; 1s to 10m. It is also how long a connection may stay idle between requests once more than half of [`KAESO_SERVER_MAX_CONNECTIONS`](#kaeso_server_max_connections) are taken. It never cuts off a reply in progress. The AWS template and, with ingress-nginx, the Helm chart raise it above their load balancer's idle timeout.

#### `KAESO_SERVER_IDLE_TIMEOUT`

`server.idle_timeout` · text · default `620s`

How long a connection may stay idle between two requests while at least half of the gateway's connections are free; 1s to 24h. A value below `KAESO_SERVER_HEADER_READ_TIMEOUT` counts as that one. When only `KAESO_SERVER_HEADER_READ_TIMEOUT` is set, idle connections end after that value instead of the default, so whoever set it for another reason and runs behind a load balancer should set this one too.

A proxy or load balancer in front must give up its idle connections first, or it answers a request it just sent on one with 502. The default is longer than nginx (60 seconds), Traefik (90 seconds) and Google Cloud's load balancers (600 seconds) keep theirs. Envoy keeps them for an hour unless told otherwise, as may an ingress built on it: set `3620s` there, or shorten its idle timeout.

#### `KAESO_SERVER_BODY_READ_TIMEOUT`

`server.body_read_timeout` · text · default `30s`

How long the gateway waits for the next part of a request body before it refuses the request with 400; 1s to 10m.

#### `KAESO_SERVER_BODY_READ_DEADLINE`

`server.body_read_deadline` · text · default `60s`

How long the gateway waits for a whole request body, however steadily its parts arrive, before it refuses the request with 400; 1s to 1h. A 32 MiB body, the model API's default limit, arrives in time at 4.5 Mbit/s; raise it for apps on slower links.

#### `KAESO_SERVER_MAX_CONNECTIONS`

`server.max_connections` · integer · default `4096`

Connections the gateway serves at once, from apps or a proxy in front. Up to 4,096 more wait in the operating system's queue until one closes, fewer where `net.core.somaxconn` is lower, as by default before Linux 5.4. To an app that waits, it looks like a slow answer. Beyond them, connecting itself takes seconds, as the client's system tries again. Each open stream also holds a connection to its provider, so at startup the gateway raises its open-file limit as far as the system allows and warns when it stays below twice this number plus 4,352. `kaeso_connections_open` against `kaeso_connections_max` shows how close a gateway is to it ([metrics](monitoring.md#metrics)).

On a loopback `http` address, such as `http://localhost:8080`, the session cookie goes without `Secure` and the `__Host-` prefix, so the console works over plain HTTP on your computer.

### Browser apps

#### `KAESO_CORS_ALLOWED_ORIGINS`

`cors.allowed_origins` · text

Comma-separated origins of web apps that may call the model API from a browser, such as `https://app.example.com,http://localhost:5173`. Only these get CORS headers, only on `/v1`, `/v1beta` and `/v2`, and `*` stops the gateway at startup.

#### `KAESO_CORS_ALLOWED_HEADERS`

`cors.allowed_headers` · text

Comma-separated header names that browser apps on those origins may send beyond the SDKs' own, such as `x-plan` for an [alias route](../concepts/alias-routes.md) that routes on it. Names are lowercased; `*`, a name that isn't a header name, `cookie`, `forwarded` and `x-forwarded-…` stop the gateway at startup.

Without this setting, Kaeso sends no CORS headers. The [model API](../api/model-api.md) explains how a browser app calls Kaeso.

### Databases

#### `KAESO_POSTGRES_URL`

`postgres.url` · text · secret · required

PostgreSQL connection URL.

#### `KAESO_POSTGRES_POOL_SIZE`

`postgres.pool_size` · integer · default `20`

Size of each gateway instance's PostgreSQL connection pool, at least 1. The pool opens a connection when it needs one and closes those it no longer needs within about a minute, down to three. One more connection beside the pool holds the locks of the background jobs, and for a while two do, when it is replaced after 30 minutes. PostgreSQL's `max_connections` must cover both for every instance, and twice during an update whose old and new gateways [run side by side](upgrades.md#what-the-updater-may-do).

#### `KAESO_POSTGRES_TCP_KEEPALIVE`

`postgres.tcp_keepalive` · text · default `0`

How long a PostgreSQL connection may be silent before the gateway sends TCP keepalive probes, then one at each such interval; 1s to 1h, or `0` for none. `10s` suits PostgreSQL that fails over ([several gateways](scaling.md#when-postgresql-fails-over)).

#### `KAESO_POSTGRES_TCP_USER_TIMEOUT`

`postgres.tcp_user_timeout` · text · default `0`

How long data or keepalive probes the gateway sent to PostgreSQL may go unanswered before it closes the connection; 1s to 1h, or `0` for the system's limit, about 15 minutes. A long statement on a server that answers is never cut; `30s` suits PostgreSQL that fails over.

#### `KAESO_CLICKHOUSE_URL`

`clickhouse.url` · text · secret

ClickHouse HTTP URL with user and password, such as `http://kaeso:secret@clickhouse:8123`. Unset or empty turns request logs off.

#### `KAESO_CLICKHOUSE_DATABASE`

`clickhouse.database` · text · default `kaeso`

ClickHouse database for request logs, of letters, digits and `_`. The gateway creates it when it is missing.

#### `KAESO_CLICKHOUSE_READ_TIMEOUT`

`clickhouse.read_timeout` · text · default `120s`

How long a read of the request logs or their analytics waits for ClickHouse before it fails; 1s to 1h. A ClickHouse that stops answering then holds no console request for good. Raise it if long analytics ranges on a large install need more time.

#### `KAESO_VALKEY_URL`

`valkey.url` · text · secret · required

Valkey (or Redis) URL with the password, such as `redis://:secret@valkey:6379`.

#### `KAESO_VALKEY_KEY_PREFIX`

`valkey.key_prefix` · text · default `kaeso:`

Prefix of every Valkey key and channel, to share one Valkey between installs that trust each other.

#### `KAESO_VALKEY_CA`

`valkey.ca` · text

PEM of the authority that signed the Valkey server's certificate, for a `rediss://` URL whose authority is private, as a managed database's often is.

The gateway checks a pooled PostgreSQL connection before each use, for at most 2 seconds. One that doesn't answer, as after a failover that left the old server's connections hanging, is closed together with every connection opened before it, and the request gets a new connection: it waits those 2 seconds once instead of failing. Connections are replaced after 30 minutes, so a gateway reaches a server's new address. When the connection breaks while a request reads who is signed in or what they may do in an organization, the gateway reads once more on another connection; it never sends a write twice, since PostgreSQL may have carried it out before the answer was lost.

After a failover, the old primary may come back as a standby that answers but takes no writes. The gateway keeps no new connection to a server whose `transaction_read_only` is `on`: a request waits up to 5 seconds for one that takes writes, then gets a 503. The first write PostgreSQL refuses as read-only gets a 503 too. Once a write is refused or a new connection finds the server read-only, the gateway replaces every connection opened before, so the next writes reach the new primary as soon as its address does.

A server whose host or network vanishes while a statement runs sends nothing more, not even an error, and by default the statement waits for good. With `KAESO_POSTGRES_TCP_KEEPALIVE` and `KAESO_POSTGRES_TCP_USER_TIMEOUT` set, such as to `10s` and `30s`, TCP ends that connection after the user timeout, and the request gets a 503. Turn both on where PostgreSQL fails over to another host. They are off by default because they cost every statement. The gateway then opens each PostgreSQL connection itself and hands it to its database library through a socket in memory. With PostgreSQL on the same host, that measured about 75 to 160 microseconds more a round trip, and half the statements a second under load. A model request rarely reaches PostgreSQL, so the console and background jobs pay most of it. Behind PgBouncer or another proxy, the timeouts see only the proxy, so they end a connection only when the proxy itself vanishes. Both apply on Linux, where Kaeso's images run; a gateway built for macOS or Windows ignores them.

### Master keys

#### `KAESO_MASTER_KEYS`

`master_keys` · text · secret · required

Master keys as `id:base64,…`, the active key first. `kaeso-instance master-key generate` makes one ([backups and master keys](backups.md)).

#### `KAESO_SETUP_EMAIL`

`setup.email` · text

While no user exists, every start of the gateway emails the one-time setup link to this address, for installs with no shell to run `kaeso-instance setup-link` in. Every link emailed works until set-up is done or `kaeso-instance setup-link` prints a new one, also when several gateways start together; needs `mail.transport` `smtp` ([the first start](how-it-works.md#the-first-start)).

### Email

#### `KAESO_SMTP_HOST`

`smtp.host` · text

SMTP server. Required unless `mail.transport` is `log`.

#### `KAESO_SMTP_PORT`

`smtp.port` · integer · default `587`

SMTP port.

#### `KAESO_SMTP_TLS`

`smtp.tls` · text · default `starttls`

`starttls`, `tls` for implicit TLS (usually port 465), or `none` for a local mail catcher only.

#### `KAESO_SMTP_USER`

`smtp.user` · text

SMTP user name, if the server needs one. The user and the password go together: either one alone stops the gateway at startup.

#### `KAESO_SMTP_PASSWORD`

`smtp.password` · text · secret

SMTP password.

#### `KAESO_SMTP_FROM`

`smtp.from` · text · default `Kaeso <kaeso@localhost>`

Sender of every email. `compose.yaml` sets `Kaeso <kaeso@` and your domain.

#### `KAESO_MAIL_TRANSPORT`

`mail.transport` · text · default `smtp`

`smtp`, or `log` to only log the kind of each email, never its recipient or content.

### Sign-in

These settings turn passwords and sign-in links on or off for the whole install. The console shows them, and a method turned off here can't be turned on there. Single sign-on has no install setting: it works for an organization once its admin connects an identity provider ([sign-in and single sign-on](sign-in.md)).

#### `KAESO_AUTH_PASSWORD`

`auth.password` · bool · default `true`

Allow sign-in with email and password.

#### `KAESO_AUTH_MAGIC_LINK`

`auth.magic_link` · bool · default `true`

Allow sign-in with a link sent by email.

#### `KAESO_AUTH_DEMO_USER`

`auth.demo_user` · text

Turns the install into a public, read-only demo: the email of an existing user that every visitor is signed in as. Each visitor sees only their own session, nothing can be changed, and the model API and MCP are off ([run a public demo](installation.md#run-a-public-demo)).

#### `KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS`

`auth.oidc_allow_private_networks` · bool · default `false`

Allow OIDC requests and SAML metadata reads to private and loopback addresses, for an identity provider on your own network. Turn it on only where organization admins may reach your internal network through the gateway. Link-local and cloud metadata addresses, such as `169.254.169.254`, stay refused.

### Legal pages

Set these when your install is public and the law where you run it asks for a legal notice or a privacy policy. The console links each page that is set on its sign-in pages and in the account menu, in a new tab. Without them, it links none.

#### `KAESO_LEGAL_IMPRINT_URL`

`legal.imprint_url` · text

The `https` address of your legal notice (imprint), such as `https://example.com/imprint`.

#### `KAESO_LEGAL_PRIVACY_URL`

`legal.privacy_url` · text

The `https` address of your privacy policy, such as `https://example.com/privacy`.

### Search engines

The console's server reads this setting too, from its environment, so set `KAESO_SEARCH_ENGINES` for the gateway and the console alike, never the TOML key alone, which reaches only the gateway. `compose.yaml` passes the variable in `.env` to both, the Helm chart takes `searchEngines`, and each platform template sets it in one place ([managed platforms](platforms/index.md#what-every-path-keeps)). [Search engines](domains-and-tls.md#search-engines) shows what crawlers get either way.

#### `KAESO_SEARCH_ENGINES`

`search_engines` · bool · default `false`

Let search engines and AI crawlers index the console's sign-in page, and nothing else. Off, `robots.txt` and an `X-Robots-Tag` on every response ask them to keep the whole install out. Anything but a bool stops the gateway and the console at startup.

### API key failures

#### `KAESO_KEY_FAILURES_PER_ADDRESS`

`key_failures.per_address` · integer · default `100`

Failed lookups of API keys and agents' access tokens allowed per client address and window, on both APIs and the MCP server together. `0` turns the throttle off ([API key throttling](#api-key-throttling)).

#### `KAESO_KEY_FAILURES_WINDOW`

`key_failures.window` · text · default `1m`

The window of `key_failures.per_address`, 1s to 1h. A blocked address waits at most this long.

### KPMR

The gateway keeps its model data current from [KPMR](../kpmr/index.md), the Kaeso Provider & Model Registry.

#### `KAESO_KPMR_SYNC`

`kpmr.sync` · bool · default `true`

Fetch the model data from KPMR, the Kaeso Provider & Model Registry. Off for installs without internet; the built-in snapshot is used.

#### `KAESO_KPMR_URL`

`kpmr.url` · text · default `https://kpmr.kaeso.app/v1/catalogue`

Where the KPMR catalogue is fetched from, KPMR or a mirror: `https`, or `http` on localhost; redirects must stay on its host and `https`, at most 3.

#### `KAESO_KPMR_INTERVAL`

`kpmr.interval` · text · default `auto`

How often KPMR is asked for changes: `auto` follows the catalogue's `refresh_seconds` within 1 minute to 24 hours, or a duration of at least 5 minutes, such as `6h`. A shorter one stops the gateway at startup.

#### `KAESO_KPMR_PUBLIC_KEYS`

`kpmr.public_keys` · text

Comma-separated keys to trust besides KPMR's built-in ones, each `<key id>:<base64 Ed25519 public key>` or `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`; a catalogue needs a valid signature of every algorithm listed under its key id, so KPMR's ML-DSA-87 key added as `kpmr-2026-10:ml-dsa-87:…` makes that signature required.

### Exchange rates

The gateway fetches the European Central Bank's reference rates for [currencies](../concepts/currencies.md) other than US dollars. Instance admins turn the fetch off in the console.

#### `KAESO_EXCHANGE_RATES_URL`

`exchange_rates.url` · text · default `https://www.ecb.europa.eu/stats/eurofxref/`

The folder the ECB's euro reference rates are fetched from, the ECB's own or a mirror holding `eurofxref-daily.xml` and `eurofxref-hist-90d.xml`: `https`, or `http` on localhost, ending in `/`.

### Updates

`updates.channel` and `updates.mode` only seed a new install. After that, instance admins change them under **Settings** › **Instance** › **Updates**, where they also set the update window ([upgrades](upgrades.md)). `updates.check` is read on every check. With `updates.check` off, the gateway talks to no release server and installs nothing by itself.

#### `KAESO_UPDATES_CHECK`

`updates.check` · bool · default `true`

Look for new Kaeso releases every 5 minutes.

#### `KAESO_UPDATES_CHANNEL`

`updates.channel` · text · default `stable`

The releases offered: `stable`, or `prerelease` for pre-releases too.

#### `KAESO_UPDATES_MODE`

`updates.mode` · text · default `automatic`

How a new install takes updates through the updater: `automatic`, in the update window, or `manual`, where nothing installs until an instance admin presses **Update now**.

#### `KAESO_UPDATES_RELEASES_URL`

`updates.releases_url` · text · default `https://update.kaeso.app/v1/releases.json`

Where the list of releases comes from: update.kaeso.app, or a mirror that answers like GitHub's releases API.

#### `KAESO_UPDATES_INSTALLED_WITH`

`updates.installed_with` · text · default `compose`

How Kaeso was installed: `compose`, with the installer or Docker Compose, or `helm`, which the [Helm chart](platforms/kubernetes.md) sets. The console's **Updates** page shows the commands for it.

#### `KAESO_USAGE_REPORT`

`usage_report` · bool

The anonymous [usage report](usage-report.md), once a day after a release check. Unset, nothing is sent until an instance admin agrees in the console; `on` sends it without asking, for installs nobody signs in to; `off` never sends it and doesn't ask. With `updates.check` off, it isn't sent either.

#### `KAESO_ANNOUNCEMENTS`

`announcements` · bool · default `true`

Show each person once, when they open the console, what Kaeso's maintainers announce. The gateway fetches announcements after a release check from the server the release list comes from, checks that Kaeso signed them, and serves their pictures itself, so a browser asks nobody else. Nothing is sent back: nobody learns who saw one. Off fetches none; so does `updates.check` being off. Instance admins also turn them off in the console.

#### `KAESO_FEEDBACK`

`feedback` · bool · default `true`

Offer **Send feedback** in the console's account menu; the gateway forwards each message, signed, to the release server ([feedback from the console](feedback.md)). Off hides it; so does `updates.check` being off. Instance admins also turn it off in the console.

#### `KAESO_UPDATER_URL`

`updater.url` · text · default `http://updater:8081`

Address of the updater.

#### `KAESO_UPDATER_TOKEN`

`updater.token` · text · secret

The token the gateway and the updater share, at least 32 characters. Without it, the gateway never calls the updater.

### Provider calls

#### `KAESO_AWS_AMBIENT_CREDENTIALS`

`aws.ambient_credentials` · bool · default `false`

Let instance admins add Amazon Bedrock keys that sign in as the gateway's own AWS identity: its `AWS_*` environment, web identity token, ECS or EKS container role or EC2 instance role, optionally assuming another role. Off by default, since such a key lets an organization use the gateway's role.

#### `KAESO_UPSTREAM_CONNECT_TIMEOUT`

`upstream.connect_timeout` · text · default `10s`

Time to connect to a provider, TCP and TLS; at most 24h.

#### `KAESO_UPSTREAM_REQUEST_TIMEOUT`

`upstream.request_timeout` · text · default `600s`

Total time of a provider request that doesn't stream; at most 24h.

#### `KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT`

`upstream.first_byte_timeout` · text · default `60s`

Streaming: time to the provider's first byte; at most 24h.

#### `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT`

`upstream.stream_idle_timeout` · text · default `300s`

Streaming: longest silence between two chunks; at most 24h.

A model in a project's catalogue can set its own timeouts ([models and aliases](../console/models-and-aliases.md)), and a request can shorten them with `kaeso-timeout` ([timeouts](../api/model-api.md#timeouts)).

The gateway calls providers through the proxy in `HTTPS_PROXY` (or `HTTP_PROXY` for `http` base URLs, or `ALL_PROXY`) when its environment sets one, except for the hosts in `NO_PROXY`. The proxy sees the provider keys of `http` calls, so use `https` base URLs through it. Custom providers are the exception: the gateway calls them directly ([custom providers](#custom-providers)).

### Provider base URLs

Each provider's API address, as text. Change one to send that provider's requests through a proxy or to a regional endpoint. The TOML key is `providers.<id>.base_url`, such as `providers.openai.base_url`.

| Provider | Variable | Default |
| --- | --- | --- |
| OpenAI | `KAESO_PROVIDERS_OPENAI_BASE_URL` | `https://api.openai.com` |
| Anthropic | `KAESO_PROVIDERS_ANTHROPIC_BASE_URL` | `https://api.anthropic.com` |
| DeepSeek | `KAESO_PROVIDERS_DEEPSEEK_BASE_URL` | `https://api.deepseek.com` |
| SpaceX | `KAESO_PROVIDERS_XAI_BASE_URL` | `https://api.x.ai` |
| Together AI | `KAESO_PROVIDERS_TOGETHERAI_BASE_URL` | `https://api.together.ai` |
| Groq | `KAESO_PROVIDERS_GROQ_BASE_URL` | `https://api.groq.com/openai` |
| OpenRouter | `KAESO_PROVIDERS_OPENROUTER_BASE_URL` | `https://openrouter.ai/api` |
| OrcaRouter | `KAESO_PROVIDERS_ORCAROUTER_BASE_URL` | `https://api.orcarouter.ai` |
| Mistral | `KAESO_PROVIDERS_MISTRAL_BASE_URL` | `https://api.mistral.ai` |
| Vercel | `KAESO_PROVIDERS_VERCEL_BASE_URL` | `https://ai-gateway.vercel.sh` |
| Cohere | `KAESO_PROVIDERS_COHERE_BASE_URL` | `https://api.cohere.ai/compatibility` |
| Ollama Cloud | `KAESO_PROVIDERS_OLLAMA_CLOUD_BASE_URL` | `https://ollama.com` |
| Moonshot | `KAESO_PROVIDERS_MOONSHOTAI_BASE_URL` | `https://api.moonshot.ai` |
| QwenCloud | `KAESO_PROVIDERS_ALIBABA_BASE_URL` | `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode` |
| Cerebras | `KAESO_PROVIDERS_CEREBRAS_BASE_URL` | `https://api.cerebras.ai` |
| Z.ai | `KAESO_PROVIDERS_ZAI_BASE_URL` | `https://api.z.ai/api/anthropic` |
| MiniMax | `KAESO_PROVIDERS_MINIMAX_BASE_URL` | `https://api.minimax.io/anthropic` |
| ElevenLabs | `KAESO_PROVIDERS_ELEVENLABS_BASE_URL` | `https://api.elevenlabs.io` |
| Google AI Studio | `KAESO_PROVIDERS_GOOGLE_BASE_URL` | `https://generativelanguage.googleapis.com` |
| Gemini Enterprise Agent Platform | `KAESO_PROVIDERS_GEMINI_AGENT_PLATFORM_BASE_URL` | `https://aiplatform.googleapis.com` |
| Fireworks AI | `KAESO_PROVIDERS_FIREWORKS_AI_BASE_URL` | `https://api.fireworks.ai/inference` |
| Nebius Token Factory | `KAESO_PROVIDERS_NEBIUS_BASE_URL` | `https://api.tokenfactory.nebius.com` |
| SambaNova | `KAESO_PROVIDERS_SAMBANOVA_BASE_URL` | `https://api.sambanova.ai` |
| Scaleway | `KAESO_PROVIDERS_SCALEWAY_BASE_URL` | `https://api.scaleway.ai` |
| Hugging Face | `KAESO_PROVIDERS_HUGGINGFACE_BASE_URL` | `https://router.huggingface.co` |
| NVIDIA | `KAESO_PROVIDERS_NVIDIA_BASE_URL` | `https://integrate.api.nvidia.com` |
| Baseten | `KAESO_PROVIDERS_BASETEN_BASE_URL` | `https://inference.baseten.co` |
| SiliconFlow | `KAESO_PROVIDERS_SILICONFLOW_BASE_URL` | `https://api.siliconflow.com` |
| Standard Compute | `KAESO_PROVIDERS_STANDARDCOMPUTE_BASE_URL` | `https://api.stdcmpt.com` |
| Cloudflare AI Gateway | `KAESO_PROVIDERS_CLOUDFLARE_AI_GATEWAY_BASE_URL` | `https://api.cloudflare.com` |
| Perplexity | `KAESO_PROVIDERS_PERPLEXITY_BASE_URL` | `https://api.perplexity.ai` |
| TypeSafe | `KAESO_PROVIDERS_TYPESAFE_BASE_URL` | `https://api.typesafe.ai` |
| DeepInfra | `KAESO_PROVIDERS_DEEPINFRA_BASE_URL` | `https://api.deepinfra.com` |
| Upstage | `KAESO_PROVIDERS_UPSTAGE_BASE_URL` | `https://api.upstage.ai` |
| IONOS AI Model Hub | `KAESO_PROVIDERS_IONOS_BASE_URL` | `https://openai.inference.de-txl.ionos.com` |
| Novita AI | `KAESO_PROVIDERS_NOVITA_AI_BASE_URL` | `https://api.novita.ai/openai` |
| Volcengine Ark | `KAESO_PROVIDERS_VOLCENGINE_BASE_URL` | `https://ark.cn-beijing.volces.com/api/v3` |
| OVHcloud AI Endpoints | `KAESO_PROVIDERS_OVHCLOUD_BASE_URL` | `https://oai.endpoints.kepler.ai.cloud.ovh.net` |
| StepFun | `KAESO_PROVIDERS_STEPFUN_AI_BASE_URL` | `https://api.stepfun.ai` |
| Tencent TokenHub | `KAESO_PROVIDERS_TENCENT_TOKENHUB_BASE_URL` | `https://tokenhub.tencentmaas.com` |
| Venice | `KAESO_PROVIDERS_VENICE_BASE_URL` | `https://api.venice.ai/api` |
| Amazon Bedrock | `KAESO_PROVIDERS_AMAZON_BEDROCK_BASE_URL` | `https://bedrock-runtime.us-east-1.amazonaws.com` |
| Azure | `KAESO_PROVIDERS_AZURE_BASE_URL` | `https://openai.azure.com` |
| Voyage AI | `KAESO_PROVIDERS_VOYAGE_BASE_URL` | `https://ai.mongodb.com` |
| Jina AI | `KAESO_PROVIDERS_JINA_BASE_URL` | `https://api.jina.ai` |
| fal | `KAESO_PROVIDERS_FAL_BASE_URL` | `https://queue.fal.run` |
| Replicate | `KAESO_PROVIDERS_REPLICATE_BASE_URL` | `https://api.replicate.com` |
| Deepgram | `KAESO_PROVIDERS_DEEPGRAM_BASE_URL` | `https://api.deepgram.com` |
| Cartesia | `KAESO_PROVIDERS_CARTESIA_BASE_URL` | `https://api.cartesia.ai` |
| Baidu Qianfan | `KAESO_PROVIDERS_QIANFAN_BASE_URL` | `https://qianfan.baidubce.com/v2` |
| AssemblyAI | `KAESO_PROVIDERS_ASSEMBLYAI_BASE_URL` | `https://sync.assemblyai.com` |
| DigitalOcean | `KAESO_PROVIDERS_DIGITALOCEAN_BASE_URL` | `https://inference.do-ai.run` |
| Hetzner | `KAESO_PROVIDERS_HETZNER_BASE_URL` | `https://inference.hetzner.com` |

Azure's base URL works differently: `KAESO_PROVIDERS_AZURE_BASE_URL` is where Kaeso sends every Azure request instead of each key's resource endpoint, such as an API gateway in front of Azure. While it is the default, Kaeso ignores it.

### Custom providers

#### `KAESO_CUSTOM_PROVIDERS_ENABLED`

`custom_providers.enabled` · bool · default `true`

Let organization admins add their own providers, such as a self-hosted vLLM or an internal proxy ([custom providers](../console/custom-providers.md)). `false` refuses requests to the ones they added and keeps them.

#### `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`

`custom_providers.allowed_networks` · text

Comma-separated private, loopback or other non-public networks custom providers may reach, such as `10.0.0.0/8` or `127.0.0.1/32`. Plain `http` reaches only these.

An organization admin chooses a custom provider's base URL, so the gateway guards where it connects. For every connection, it resolves the host's name and checks each address. It refuses private, loopback, link-local and cloud metadata addresses unless `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` lists their network. A name that later resolves to another address is checked again on the next connection. Link-local and cloud metadata addresses, such as `169.254.169.254`, stay refused even when a listed network covers them.

### MCP servers

#### `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`

`mcp_servers.allowed_networks` · text

Comma-separated private, loopback or other non-public networks MCP servers may be reached on, such as `10.0.0.0/8`. Plain `http` reaches only these.

#### `KAESO_MCP_SERVERS_SYNC_INTERVAL`

`mcp_servers.sync_interval` · text · default `15m`

How often the gateway asks each MCP server for its tools, to find new, changed and removed ones. At least a minute: a shorter one stops the gateway at startup.

#### `KAESO_MCP_PORTAL_RESPONSE_LIMIT`

`mcp_portal.response_limit` · text · default `4MiB`

Largest answer to one tool call a project's MCP portal passes on. A larger one ends the call with an error.

#### `KAESO_MCP_PORTAL_CALL_TIMEOUT`

`mcp_portal.call_timeout` · text · default `60s`

How long a project's MCP portal waits for an MCP server to finish a tool call. 1s to 1h.

An organization admin chooses an MCP server's address, so the gateway guards it like a custom provider's: every connection, sign-in and metadata request included, is checked after DNS resolution, and private, loopback, link-local and cloud metadata addresses are refused unless `KAESO_MCP_SERVERS_ALLOWED_NETWORKS` lists their network. Redirects are never followed. Link-local and cloud metadata addresses stay refused even when a listed network covers them.

The gateway also follows no redirects from a custom provider, and calls it without the proxy in `HTTPS_PROXY`, because a proxy would resolve the name past these checks. Allow a network only where every organization admin may reach the servers in it through the gateway. For a vLLM on the same host as the gateway's containers, list the Docker network, such as `172.16.0.0/12`.

### Webhooks

#### `KAESO_WEBHOOKS_ALLOWED_NETWORKS`

`webhooks.allowed_networks` · text

Comma-separated private, loopback or other non-public networks [webhooks](../console/webhooks.md) may deliver to, such as `10.20.0.0/16`, over `http` or `https`. Other webhooks need a public `https` address.

An organization admin chooses a webhook's address, so the gateway guards it like an MCP server's: every connection is checked after DNS resolution, private, loopback, link-local and cloud metadata addresses are refused unless a listed network covers them, and link-local and cloud metadata addresses stay refused even then. Deliveries go without the proxy in `HTTPS_PROXY` and follow no redirects.

### Guardrails

#### `KAESO_GUARDRAILS_ALLOWED_NETWORKS`

`guardrails.allowed_networks` · text

Comma-separated private, loopback or other non-public networks [guardrails](../console/guardrails.md) may be reached on, such as `10.0.0.0/8`. Plain `http` reaches only these.

An organization admin chooses a guardrail's address, so the gateway guards it like an MCP server's: every connection is checked after DNS resolution, private, loopback, link-local and cloud metadata addresses are refused unless `KAESO_GUARDRAILS_ALLOWED_NETWORKS` lists their network, and redirects are never followed.

### Streams to apps

#### `KAESO_STREAMS_KEEPALIVE_INTERVAL`

`streams.keepalive_interval` · text · default `15s`

After this long without output, write a keepalive into an open stream so proxies keep the connection ([long streams](domains-and-tls.md#long-streams)). `0s` turns these off; keepalives in place of content the app's format can't show still come ([streaming](../api/model-api.md#streaming)). Otherwise 1s to 300s.

#### `KAESO_STREAMS_MAX_DURATION`

`streams.max_duration` · text · default `0s`

Longest time a streamed reply may run before the gateway ends it with an error event. `0s` sets no limit.

#### `KAESO_STREAMS_MAX_BYTES`

`streams.max_bytes` · text · default `0`

Most bytes, such as `64MiB`, a streamed reply may write to the app before the gateway ends it with an error event. `0` sets no limit.

### Reasoning continuity

#### `KAESO_CONTINUITY_REASONING_TTL`

`continuity.reasoning_ttl` · text · default `1h`

How long the gateway keeps a model's reasoning before a tool call for an OpenAI Chat Completions or Gemini app whose model speaks another format. For an OpenAI Responses app that doesn't send `store: false`, it keeps the reasoning before a tool call, and the text where the project allows responses stored at the provider. Encrypted under the master key and given back only to requests with the same API key. `0s` turns it off; otherwise 1m to 24h.

[Format translation](../concepts/format-translation.md#chat-completions) explains how the gateway keeps it.

### Alias routes

#### `KAESO_ROUTES_CLASSIFY_CACHE_TTL`

`routes.classify_cache_ttl` · text · default `1h`

How long a request with the same text reuses the label a decision model gave an alias route's [classify step](../concepts/alias-routes.md#classify), without asking again, such as for the tool calls a coding agent sends after one message. Valkey holds the label under a hash of the text, never the text. `0s` asks every time; otherwise 1m to 24h.

### Response cache

#### `KAESO_RESPONSE_CACHE_ENABLED`

`response_cache.enabled` · bool · default `true`

Let projects turn on the [response cache](../console/response-cache.md). `false` keeps it off in every project and stores nothing.

#### `KAESO_RESPONSE_CACHE_MAX_ENTRY_SIZE`

`response_cache.max_entry_size` · text · default `1MiB`

Largest reply the cache keeps. A larger one is still served, but not cached.

#### `KAESO_RESPONSE_CACHE_MEMORY_SHARE`

`response_cache.memory_share` · integer · default `50`

Percent of Valkey's `maxmemory` above which the cache stores no new replies, so limit counters always have room; 1 to 90. Ignored when Valkey sets no `maxmemory`.

Cached replies live in Valkey until their project's time runs out. The packaged Valkey refuses writes when it is full, so give it more memory with `VALKEY_MAXMEMORY` before you raise the share.

### Request and response bodies

#### `KAESO_BODY_LIMITS_MODEL_API`

`body_limits.model_api` · text · default `32MiB`

Largest request body of the model API and of the Playground's chat requests. It matches Anthropic's 32 MB request limit, so long agent conversations with images and documents fit; lower it to keep each request's memory small. A body sent with `Content-Encoding: gzip` or `zstd` counts at its decoded size, against this limit and the image and audio limits alike.

#### `KAESO_BODY_LIMITS_IMAGES`

`body_limits.images` · text · default `64MiB`

Largest request body of the image endpoints and the Playground's image requests, uploads included. OpenAI takes up to 16 images of 50 MB each in one edit; raise it for large uploads, and keep the memory of each request in mind, since an upload is held while it is translated.

#### `KAESO_BODY_LIMITS_AUDIO`

`body_limits.audio` · text · default `26MiB`

Largest request body of the transcription and translation endpoints, the Playground's transcriptions and every upload to the ElevenLabs endpoints, such as speech to text and the voice changer, the upload included. OpenAI takes audio files of up to 25 MB; raise it for providers that take larger files, such as Groq's 100 MB on its paid tier, and keep in mind that an upload is held while it is translated.

#### `KAESO_BODY_LIMITS_DECISIONS`

`body_limits.decisions` · text · default `64MiB`

Largest request body of the decision endpoints, `/v1/decisions`, `/v1/systemone` and `/v1beta/decisions`, images included. Gemini takes up to 100 MB of inline media and TypeSafe 32 MiB; a body is held while it is translated.

#### `KAESO_BODY_LIMITS_IN_FLIGHT`

`body_limits.in_flight` · text · default `512MiB`

Memory the model API and the Playground may use at once to translate requests, estimated from each body as received and from its messages, blocks and tools. A request holds its estimate while it's decoded and encoded, then until it ends only what stays allocated: its decoded request with its messages, blocks, tools and token ids, a second copy of it while the provider may still be asked to count its input tokens, the body sent to the provider until it answers, and, while content is logged, its body's size again for its log entry. One key holds at most a quarter, and a request larger than that takes the quarter. A request that finds no room within 10 seconds gets 503 with `Retry-After: 10`, or 529 in the Anthropic format. Providers' answers have as much again of their own: an answer read whole, or a stream as it arrives, holds four times its size until its request ends. An answer that finds no room within 10 seconds gets 503, and a stream that would hold more than all of it ends with an error event.

#### `KAESO_BODY_LIMITS_PLATFORM_API`

`body_limits.platform_api` · text · default `1MiB`

Largest request body of the Platform API, the Playground's speech, sound, music and video prompts included; its chats, images and transcripts take the model API's limits.

#### `KAESO_BODY_LIMITS_PROVIDER_RESPONSE`

`body_limits.provider_response` · text · default `128MiB`

Largest response body the gateway reads from a provider when it doesn't stream. A larger one fails the request with 502.

### Request logs

#### `KAESO_LOGS_BUFFER_SIZE`

`logs.buffer_size` · text · default `256MiB`

Memory for request log rows that wait for ClickHouse, about 50,000 requests with 2 KB of prompt each. Requests that end while PostgreSQL is away wait there too, since a project's settings say what is logged. Beyond it, the oldest rows are dropped: the gateway's log says so, at most once a minute, and `kaeso_log_rows_dropped_total` counts them.

#### `KAESO_LOGS_FLUSH_INTERVAL`

`logs.flush_interval` · text · default `1s`

How often the gateway writes waiting rows to ClickHouse.

#### `KAESO_LOGS_FLUSH_ROWS`

`logs.flush_rows` · integer · default `5000`

Write waiting rows as soon as this many wait, at least 1.

### Usage spool

#### `KAESO_USAGE_SPOOL_DIR`

`usage.spool_dir` · text · default `/var/lib/kaeso/spool`

Folder where the gateway journals the usage it hasn't written to PostgreSQL yet, for the next gateway that starts after it stopped or was killed: an absolute path, or `off`.

The gateway writes the usage it counted to PostgreSQL every 10 seconds, and every second once it is stopping. Until then, every request's usage also goes to a journal in this folder within 50 milliseconds, synced to disk, in a folder of the gateway's own that it holds locked while it runs. At the end of a stop it keeps trying PostgreSQL for up to 10 seconds, beside the last request log write. Usage PostgreSQL still hasn't taken then, because it is unreachable or a write conflicts, stays in the journal. A gateway that is killed, by `SIGKILL` or for running out of memory, leaves its journal too and loses at most the usage of its last 50 milliseconds. The next gateway that starts with the folder writes what gateways that are gone left there, in the background, and removes their journals; the journal of a gateway that still runs stays its own. PostgreSQL keeps the id of every usage write for 30 days, so usage that two gateways write, or that a gateway wrote just before it stopped, counts once. While PostgreSQL is unreachable, the usage counted meanwhile waits as one write, so the journal grows with the number of projects, keys and models in use, not with the number of requests.

| Template | Spool |
| --- | --- |
| Compose package, Coolify, Dokploy, CapRover | The volume `kaeso_gateway_spool` (CapRover: `<app>-gateway-spool`), shared by every gateway |
| [Kubernetes](platforms/kubernetes.md#usage-spool) | A folder of the pod's own, unless `gateway.usageSpool.existingClaim` names a claim |
| AWS, Google Cloud, Fly.io, Render, Railway, DigitalOcean | `off`: no disk there outlives the instance. Attach a volume and point the folder at it to turn it on |

With the spool off, or a folder the gateway can't write, usage PostgreSQL hasn't taken at the end of a stop is lost, and a gateway that is killed loses the usage of up to its last 10 seconds. The gateway logs how many rows and counts them in `kaeso_usage_rows_dropped_total`, and one that can't write the folder says so in its log at every start ([metrics](monitoring.md#metrics)). Spool files hold usage counts with project, key and member ids, never request content.

### Traces

The gateway can send a trace of each model request and MCP tool call to an OpenTelemetry collector ([traces](monitoring.md#traces)).

#### `KAESO_OTEL_ENDPOINT`

`otel.endpoint` · text

The OTLP/HTTP address of a collector, such as `http://otel-collector:4318`. The gateway sends JSON to its `/v1/traces`, or to the address itself when it ends in `/v1/traces`, through the proxy in `HTTPS_PROXY` when one is set. Unset or empty sends no traces.

#### `KAESO_OTEL_HEADERS`

`otel.headers` · text · secret

Headers for the collector, as `name=value` pairs separated by commas, such as `authorization=Bearer%20<token>`. A value may be percent-encoded, as in `OTEL_EXPORTER_OTLP_HEADERS`.

#### `KAESO_OTEL_SERVICE_NAME`

`otel.service_name` · text · default `kaeso-gateway`

The traces' `service.name`.

#### `KAESO_OTEL_CONTENT`

`otel.content` · bool · default `false`

Adds the prompt and the reply to the trace, only for requests whose content the request log keeps. Images, audio and files are never exported.

#### `KAESO_OTEL_SAMPLE_RATIO`

`otel.sample_ratio` · text · default `1.0`

The share of requests without a `traceparent` that are traced, from `0` to `1`. A request with one follows the app's choice.

#### `KAESO_OTEL_BUFFER_SIZE`

`otel.buffer_size` · integer · default `20000`

Spans that wait for the collector, at least 1. Beyond it, the oldest are dropped.

#### `KAESO_OTEL_FLUSH_INTERVAL`

`otel.flush_interval` · text · default `5s`

How often the gateway sends waiting spans, from `100ms` to `5m`. A full batch of 512 goes at once.

### Instance defaults

These settings only seed a new install. After that, instance admins change them under **Settings** › **Instance** › **General**, the retention under **Settings** › **Instance** › **Logging**, or through the Platform API. The stored values win.

#### `KAESO_INSTANCE_ORG_CREATION`

`instance.org_creation` · text · default `instance_admins`

Who may create organizations: `instance_admins` or `everyone`.

#### `KAESO_INSTANCE_ACCOUNT_CREATION`

`instance.account_creation` · text · default `invitation_only`

Who may create an account without an invitation: `invitation_only` or `everyone`.

#### `KAESO_INSTANCE_METADATA_RETENTION_DAYS`

`instance.metadata_retention_days` · integer · default `90`

Days new organizations keep request log metadata, at least 1 and at most the maximum below.

#### `KAESO_INSTANCE_CONTENT_RETENTION_DAYS`

`instance.content_retention_days` · integer · default `30`

Days new organizations keep request log content, at least 1 and never longer than metadata.

#### `KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS`

`instance.max_metadata_retention_days` · integer · default `3650`

Longest metadata retention an organization may choose, at most 36500 days.

#### `KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS`

`instance.max_content_retention_days` · integer · default `3650`

Longest content retention an organization may choose, at most 36500 days.

#### `KAESO_INSTANCE_ORG_DELETION`

`instance.org_deletion` · bool · default `true`

Whether organizations can be deleted.

#### `KAESO_INSTANCE_ORG_DELETION_GRACE_DAYS`

`instance.org_deletion_grace_days` · integer · default `7`

Days a deleted organization stays restorable and read-only before it is removed for good, 1 to 90.

#### `KAESO_INSTANCE_TIMEZONE`

`instance.timezone` · text · default `UTC`

The IANA time zone of a new install, such as `Europe/Berlin`: the console shows every time in it and the update window follows it. The setup page sets it to the first user's time zone; instance admins change it later in the instance settings.

In the console, instance admins can also allow account and organization creation for some email domains only.

### Logging

#### `KAESO_LOG_LEVEL`

`log.level` · text · default `info,sqlx=warn`

Log level or filter, such as `info` or `info,kaeso_server=debug`.

#### `KAESO_LOG_FORMAT`

`log.format` · text · default `json`

`json` for structured logs, `text` for development.

## Provider settings

Each provider has its own settings, named after its id: the TOML key `providers.<id>.<field>` and the variable `KAESO_PROVIDERS_<ID>_<FIELD>`, with the id in upper case and each `-` as `_`. Every provider Kaeso calls has one field, `base_url` ([provider calls](#provider-calls)). A base URL changes where requests go, not the catalogue: models and prices stay KPMR's for the provider's default region. So the costs and budgets of a provider pointed at another region, such as QwenCloud's China region (`alibaba-cn` in KPMR) or xAI's US endpoint, which costs 10% more, use the default region's prices. Set that region's prices as [overrides](../console/models-and-aliases.md#change-a-models-values) of the models you use. For Gemini Enterprise Agent Platform, the default calls each service account key's location at its own host; any other base URL, such as a Private Service Connect endpoint, serves every location as it is. For Amazon Bedrock, the default calls each key's region at its own runtime host; any other base URL, such as a VPC endpoint, serves every region as it is.

A provider id is lowercase letters and digits with single hyphens between them. A provider variable or table with any other id, or with the id of a provider Kaeso doesn't call, stops the gateway at startup. The message names it and lists the providers.

## API key throttling

The gateway counts failed lookups of API keys and agents' access tokens per client address in Valkey, on both APIs and the [MCP server](../api/mcp.md), so a client that guesses keys can't keep PostgreSQL busy. After `KAESO_KEY_FAILURES_PER_ADDRESS` failures within `KAESO_KEY_FAILURES_WINDOW`, the address is blocked until the window ends. Every key from it that isn't in memory, and every access token, then gets 429 with `Retry-After`, in the API's own format. An [identity provider token](../coding-agents/open-webui.md) counts only when no key of the provider signed it: Open WebUI sends every member's token from one address, so an expired token or a member without access never blocks the others.

- Only well-formed keys that match no key count. A malformed value, a disabled or expired key, and an unknown key repeated within 30 seconds don't.
- Valid keys never count. A key the instance used in the last 30 seconds still works from a blocked address; other valid keys wait for the window to end.
- IPv6 addresses count per /64.
- Behind a proxy, the client address comes from `X-Forwarded-For` only when the proxy is in `KAESO_TRUSTED_PROXIES`. Otherwise every client shares the proxy's allowance.
- Docker Desktop, Colima and rootless Docker pass published ports through a proxy of their own. Caddy then sees every client at one address, and all clients share one allowance. To keep the limit per client, run Kaeso on Docker Engine with rootful networking.
- While Valkey can't be reached, failures aren't counted.

Each block adds to `kaeso_key_failure_blocks_total` and logs `too many failed API key lookups from one address` with the address ([health and metrics](monitoring.md)).
